// RM Browser add-on: Claude usage tracker. It runs on claude.ai only and shows
//   under the chat's title:   Length: ~N tokens | Compactions: N | Cached for: Nm
//   in the reply box:         Session: N% [bar] Reset in: Nh Nm   (and the weekly figure)
// It asks claude.ai, with the sign-in the page already has, for what claude.ai itself knows about this account and
// this chat, and it reads the limit report that comes at the end of a reply. Nothing is sent anywhere else.
// These addresses are claude.ai's own and are not a published interface: if Claude changes them, the lines stay empty.
// The browser sets window.__RM_CFG before this: claude (the switch), off (sites where add-ons are paused) and,
// on the phone, live (the switches can change while the page is open).
(function () {
  'use strict';
  var W = window, D = document, L = W.location;
  if (W.__rmClaudeUsage) return;
  if (L.protocol !== 'https:' || String(L.hostname).toLowerCase() !== 'claude.ai') return;
  try { if (W.top !== W) return; } catch (e) { return; }
  var C = W.__RM_CFG || {};
  var LIVE = C.live === true;
  function paused() {
    return (C.off || []).some(function (o) { o = String(o).toLowerCase(); return o === 'claude.ai'; });
  }
  function on() { return !!C.claude && !paused(); }
  if (!LIVE && !on()) return;
  if (typeof W.fetch !== 'function') return;
  W.__rmClaudeUsage = 1;

  var UUID = '[0-9a-fA-F]{8}-[0-9a-fA-F-]{27}';
  var COMPLETION = new RegExp('^/api/organizations/(' + UUID + ')/chat_conversations/(' + UUID + ')/(retry_)?completion$');
  var ORG_IN_PATH = new RegExp('^/api/organizations/(' + UUID + ')/');
  var CHAT_PAGE = new RegExp('^/chat/(' + UUID + ')');
  var HOUR = 3600000, SESSION = 5 * HOUR, STORE = 'rm_claude_usage';

  var realFetch = W.fetch;
  var seenOrg = '';
  var use = { org: '', session: null, week: null };
  var chat = null; // { id, tokens, compactions, last }
  var loading = '', usageAt = 0, usageAsked = false;

  function org() {
    var m = /(?:^|;\s*)lastActiveOrg=([0-9a-fA-F-]{36})/.exec(D.cookie || '');
    return m ? m[1] : seenOrg;
  }
  function chatId() { var m = CHAT_PAGE.exec(L.pathname); return m ? m[1] : ''; }

  // ---------------------------------------------------------------- the account's limits
  function live(w) { return w && w.r > Date.now() ? w : null; }
  // what was last known is kept in this site's own storage: a free account is told its figures only after a reply
  function load() {
    try {
      var s = JSON.parse(W.localStorage.getItem(STORE));
      if (s && s.org === org()) { use.org = s.org; use.session = live(s.session); use.week = live(s.week); }
    } catch (e) { /* nothing stored */ }
  }
  function save() {
    try { W.localStorage.setItem(STORE, JSON.stringify(use)); } catch (e) { /* storage is off */ }
  }
  function forOrg(o) {
    if (use.org !== o) { use = { org: o, session: null, week: null }; load(); use.org = o; }
  }
  function win(percent, resets) {
    var p = Number(percent), r = typeof resets === 'number' ? resets * 1000 : Date.parse(resets);
    return isFinite(p) && isFinite(r) && percent !== null ? { p: Math.max(0, Math.min(100, Math.round(p))), r: r } : null;
  }
  // /usage: a list of limits, or (older) five_hour and seven_day. A free account often gets neither.
  function fromUsage(u) {
    var s = null, w = null;
    if (u && Array.isArray(u.limits)) {
      u.limits.forEach(function (x) {
        if (!x) return;
        if (x.kind === 'session') s = win(x.percent, x.resets_at);
        else if (x.kind === 'weekly_all' || x.kind === 'weekly') w = win(x.percent, x.resets_at);
      });
    }
    if (u && !s && u.five_hour) s = win(u.five_hour.utilization, u.five_hour.resets_at);
    if (u && !w && u.seven_day) w = win(u.seven_day.utilization, u.seven_day.resets_at);
    return { session: s, week: w };
  }
  // The report at the end of a reply: windows 5h and 7d, used part from 0 to 1, reset time in seconds.
  function fromLimit(m) {
    function one(x) {
      if (!x || typeof x.utilization !== 'number' || !x.resets_at) return null;
      return win(x.status === 'exceeded_limit' ? 100 : x.utilization * 100, x.resets_at);
    }
    var w = m && m.windows;
    return { session: one(w && w['5h']), week: one(w && w['7d']) };
  }
  function take(o, got) {
    forOrg(o);
    ['session', 'week'].forEach(function (k) {
      if (got[k]) use[k] = got[k];
      else use[k] = live(use[k]);
    });
    save();
    draw();
  }
  function json(path) {
    return realFetch.call(W, path, { headers: { 'Content-Type': 'application/json' } })
      .then(function (r) { return r.ok ? r.json() : null; });
  }
  function askUsage() {
    var o = org();
    if (!o || !on()) return;
    usageAt = Date.now();
    usageAsked = true;
    json('/api/organizations/' + o + '/usage').then(function (u) { if (u) take(o, fromUsage(u)); }).catch(function () {});
  }

  // ---------------------------------------------------------------- the length of the chat
  // About four Latin letters to a token; other scripts (Bangla, Chinese, ...) need about one token a letter.
  function tokens(s) {
    if (!s) return 0;
    var wide = 0;
    for (var i = 0; i < s.length; i++) if (s.charCodeAt(i) > 0x24F) wide++;
    return (s.length - wide) / 4 + wide;
  }
  function textOf(b) {
    if (!b) return '';
    if (typeof b === 'string') return b;
    if (Array.isArray(b)) return b.map(textOf).join('\n');
    var t = '';
    if (typeof b.text === 'string') t += b.text;
    if (b.type === 'tool_use' && b.input) t += JSON.stringify(b.input);
    if (b.type === 'tool_result' && b.content) t += textOf(b.content);
    return t;
  }
  function measure(id, data) {
    var all = {}, list = (data && data.chat_messages) || [];
    list.forEach(function (m) { if (m && m.uuid) all[m.uuid] = m; });
    // the branch that is shown: from the last message back to the first
    var line = [], at = all[data.current_leaf_message_uuid] || list[list.length - 1];
    while (at && line.length <= list.length) { line.unshift(at); at = all[at.parent_message_uuid]; }
    var count = 0, total = 0, last = 0;
    line.forEach(function (m, i) {
      var summary = m.compaction_summary && m.compaction_summary.length;
      var divider = m.sender === 'assistant' && !(m.content || []).length && i > 0 && line[i - 1].sender === 'assistant';
      // after a compaction the chat starts again from its summary
      if (summary || divider) { count++; total = summary ? tokens(textOf(m.compaction_summary)) : 0; }
      total += tokens(textOf(m.content && m.content.length ? m.content : m.text));
      (m.attachments || []).forEach(function (a) { total += tokens(a && a.extracted_content); });
      var t = Date.parse(m.updated_at || m.created_at);
      if (t > last) last = t;
    });
    return { id: id, tokens: Math.round(total / 100) * 100 || Math.round(total), compactions: count, last: last };
  }
  function askChat() {
    var o = org(), id = chatId();
    if (!o || !id || !on() || loading === id) return;
    loading = id;
    json('/api/organizations/' + o + '/chat_conversations/' + id + '?tree=True&rendering_mode=messages&render_all_tools=true')
      .then(function (d) {
        loading = '';
        if (d && chatId() === id) { chat = measure(id, d); draw(); }
      })
      .catch(function () { loading = ''; });
  }

  // ---------------------------------------------------------------- watching the page's own requests
  function after() {
    setTimeout(function () { loading = ''; askChat(); askUsage(); }, 1200);
  }
  function readStream(res, o) {
    var reader = res.body.getReader(), dec = new TextDecoder(), rest = '';
    function line(s) {
      if (s.indexOf('data:') !== 0 || s.indexOf('"message_limit"') < 0) return;
      try {
        var d = JSON.parse(s.slice(5));
        if (d && d.message_limit) take(o, fromLimit(d.message_limit));
      } catch (e) { /* not the report */ }
    }
    function step() {
      return reader.read().then(function (x) {
        if (x.done) { line(rest); after(); return; }
        var parts = (rest + dec.decode(x.value, { stream: true })).split('\n');
        rest = parts.pop();
        if (rest.length > 2000000) rest = '';
        parts.forEach(line);
        return step();
      });
    }
    step().catch(after);
  }
  function watch(input, res) {
    var path = new URL(typeof input === 'string' ? input : (input && (input.url || input.href)) || '', L.href).pathname;
    var o = ORG_IN_PATH.exec(path);
    if (o) seenOrg = o[1];
    var m = COMPLETION.exec(path);
    if (!m || !on()) return;
    if (res.ok && res.body) { readStream(res.clone(), m[1]); return; }
    // a message refused at the limit says so in the error
    res.clone().json().then(function (b) {
      var inner = b && b.error && b.error.message;
      if (typeof inner === 'string') take(m[1], fromLimit(JSON.parse(inner)));
    }).catch(function () {});
  }
  W.fetch = function (input) {
    var p = realFetch.apply(this, arguments);
    // the page gets the very same promise: nothing here can change or delay its answer
    p.then(function (res) { try { watch(input, res); } catch (e) { /* never break the page */ } }, function () {});
    return p;
  };

  // ---------------------------------------------------------------- what is shown
  var top, low;
  function el(tag, css, text) {
    var e = D.createElement(tag);
    if (css) e.style.cssText = css;
    if (text) e.textContent = text;
    return e;
  }
  function left(ms) {
    var m = Math.max(0, Math.ceil(ms / 60000));
    if (m >= 1440) return Math.floor(m / 1440) + 'd ' + Math.floor(m % 1440 / 60) + 'h';
    return m >= 60 ? Math.floor(m / 60) + 'h ' + (m % 60) + 'm' : m + 'm';
  }
  function chatLine() {
    if (!chat || chat.id !== chatId()) return '';
    var s = 'Length: ~' + chat.tokens.toLocaleString('en-US') + ' tokens';
    if (chat.compactions) s += '  |  Compactions: ' + chat.compactions;
    var cache = chat.last + HOUR - Date.now();
    if (chat.last) s += '  |  ' + (cache > 0 ? 'Cached for: ' + left(cache) : 'Not cached');
    return s;
  }
  function visible(sel) {
    var all = D.querySelectorAll(sel);
    for (var i = 0; i < all.length; i++) if (all[i].getBoundingClientRect().height) return all[i];
    return null;
  }
  // the reply box: the nearest rounded box around the text field
  function composer() {
    var field = visible('[data-testid="chat-input"]') || visible('div[contenteditable="true"].ProseMirror') ||
      visible('fieldset [contenteditable="true"]');
    for (var e = field && field.parentElement, i = 0; e && e !== D.body && i < 8; e = e.parentElement, i++) {
      var st = W.getComputedStyle(e);
      if (parseFloat(st.borderTopLeftRadius) >= 12 && e.offsetWidth >= 240) return e;
    }
    return null;
  }
  function title() {
    return visible('[data-testid="chat-title-button"]') || visible('[data-testid="chat-title-split"]') ||
      visible('[data-testid="session-title-split"]') || visible('[data-testid="chat-header"] h2');
  }
  function limitRow() {
    var row = el('div', 'display:flex;align-items:center;gap:8px;white-space:nowrap');
    var s = live(use.session), w = live(use.week);
    if (!s) {
      row.appendChild(el('span', '', usageAsked ? 'Session: shows after your next message' : 'Session: …'));
    } else {
      row.appendChild(el('span', '', 'Session: ' + s.p + '%'));
      var bar = el('div', 'position:relative;flex:1;min-width:40px;height:6px;border-radius:3px;background:rgba(127,127,127,.3)');
      bar.appendChild(el('div', 'position:absolute;left:0;top:0;bottom:0;border-radius:3px;width:' + s.p + '%;background:' +
        (s.p >= 90 ? '#d93025' : '#e8710a')));
      // the mark: how much of the five hours has gone by
      var gone = Math.max(0, Math.min(100, 100 - (s.r - Date.now()) / SESSION * 100));
      bar.appendChild(el('div', 'position:absolute;top:-3px;bottom:-3px;width:2px;background:currentColor;left:' + gone + '%'));
      bar.title = 'Used: ' + s.p + '%. The mark shows how much of the 5 hours has passed.';
      row.appendChild(bar);
      row.appendChild(el('span', '', 'Reset in: ' + left(s.r - Date.now())));
    }
    if (w) {
      var wk = el('span', '', '|  Week: ' + w.p + '%');
      wk.title = 'Weekly limit resets in ' + left(w.r - Date.now());
      row.appendChild(wk);
    }
    return row;
  }
  function remove(e) { if (e && e.parentNode) e.parentNode.removeChild(e); }
  function draw() {
    if (!D.body) return;
    var box = on() ? composer() : null;
    var head = on() ? title() : null;
    var line = on() ? chatLine() : '';

    // under the title, laid over the page so that nothing of Claude's own layout moves
    if (line && head) {
      var r = head.getBoundingClientRect(), page = W.getComputedStyle(D.body);
      if (!top) {
        top = el('div');
        top.setAttribute('data-rm-claude', 'chat');
        top.title = 'Estimate from the messages and attached text. Claude\'s own instructions and thinking are not counted.';
      }
      top.style.cssText = 'position:fixed;z-index:30;font:12px/16px system-ui,sans-serif;white-space:nowrap;overflow:hidden;' +
        'text-overflow:ellipsis;padding:0 6px;border-radius:6px;opacity:.85';
      top.style.left = Math.max(4, r.left) + 'px';
      top.style.top = (r.bottom + 1) + 'px';
      top.style.maxWidth = (W.innerWidth - Math.max(4, r.left) - 8) + 'px';
      top.style.color = page.color;
      top.style.background = /rgba\(0, 0, 0, 0\)|transparent/.test(page.backgroundColor) ? 'rgba(127,127,127,.12)' : page.backgroundColor;
      top.textContent = line;
      if (top.parentNode !== D.body) D.body.appendChild(top);
    } else remove(top);

    if (!on() || (!box && !/^\/(new|chat|project)/.test(L.pathname))) { remove(low); return; }
    if (!low) { low = el('div'); low.setAttribute('data-rm-claude', 'limit'); }
    // with no title to sit under, the chat's figures go above the session bar
    var next = el('div');
    if (line && !head) next.appendChild(el('div', 'white-space:nowrap;overflow:hidden;text-overflow:ellipsis', line));
    next.appendChild(limitRow());
    // replaced only when a figure changed, so that a tooltip stays up
    if (next.innerHTML !== low.innerHTML) low.replaceChildren.apply(low, Array.prototype.slice.call(next.childNodes));
    var base = 'box-sizing:border-box;font:12px/18px system-ui,sans-serif;opacity:.85;';
    if (box) {
      low.style.cssText = base + 'width:100%;padding:2px 14px 6px;flex:none';
      var st = W.getComputedStyle(box);
      // inside the box; under it where the box lays its children side by side
      if (/flex/.test(st.display) && /^row/.test(st.flexDirection)) {
        if (box.nextSibling !== low) box.parentNode.insertBefore(low, box.nextSibling);
      } else if (low.parentNode !== box) box.appendChild(low);
    } else {
      var body = W.getComputedStyle(D.body);
      low.style.cssText = base + 'position:fixed;z-index:30;right:8px;bottom:8px;width:min(340px,calc(100% - 16px));' +
        'padding:6px 10px;border:1px solid rgba(127,127,127,.4);border-radius:10px';
      low.style.color = body.color;
      low.style.background = /rgba\(0, 0, 0, 0\)|transparent/.test(body.backgroundColor) ? '#fff' : body.backgroundColor;
      if (low.parentNode !== D.body) D.body.appendChild(low);
    }
  }

  // ---------------------------------------------------------------- keeping it up to date
  var shown = null;
  function tick() {
    try {
      if (!D.body || D.hidden) return;
      var id = chatId();
      if (on()) {
        if (id !== shown) { shown = id; chat = null; loading = ''; forOrg(org()); askChat(); askUsage(); }
        else if (Date.now() - usageAt > 120000) askUsage();
      } else shown = null;
      // every second: the page redraws itself as it likes, and the clocks move
      draw();
    } catch (e) { /* never break the page */ }
  }
  setInterval(tick, 1000);
  W.addEventListener('resize', function () { try { draw(); } catch (e) { /* later */ } });
  D.addEventListener('visibilitychange', tick);
  if (D.readyState === 'loading') D.addEventListener('DOMContentLoaded', tick);
  else tick();
})();
