// Translating a page in place, like Chrome: the text of the page is replaced, the address stays.
// Runs in every web page (not in frames, not in the browser's own pages). It does nothing until the browser calls
// window.__rmTr.start(run, "en"), which only happens when the person asked for a translation (or has the
// language on the "always translate" list).
//
//   page -> browser   "rmts:{...}"   what the page is doing ("fresh": a new page began; "idle": nothing left to send)
//                     "rmtx:{...}"   a batch of text lines to translate: {pid, run, id, q: ["line", ...]}
//   browser -> page   __rmTr.start(run, target) / restore(run) / done(run, id, [translated lines])
//                     / fail(run) / skip(run, id)
//
// Only text nodes and four attributes (title, placeholder, alt, aria-label) are changed, and only by setting their
// value: nothing is ever written as HTML. The original of everything changed is kept, so the page can be shown as it
// was. The browser decides what is sent to Google; this script cannot send anything the browser did not ask for,
// because the browser refuses batches while no translation is going on.
//
// On the phone there is no ipc: the app wraps this script as (function (RM_PHONE) { ... })(true) and runs it when a
// translation is asked for. The messages that would be posted are then kept in a list, and the app collects them with
// __rmTr.take() (a JSON list of the same "rmts:" and "rmtx:" texts). No web page can call the app, and the app never
// accepts anything a page sends: it only reads this list from the page it asked.
(function () {
  'use strict';
  try {
    if (window.top !== window) return;
    var proto = location.protocol, host = (location.hostname || '').toLowerCase();
    if (proto !== 'http:' && proto !== 'https:') return;
    // The browser's own pages are http://app.localhost on Windows.
    if (/^(app|rmpdf)\.localhost$/.test(host)) return;
    if (window.__rmTr) return;

    var pid = (Math.random().toString(36).slice(2, 12) || 'p') + Date.now().toString(36);
    // RM_PHONE is a parameter of the function the phone app wraps this script in, so a page cannot set it.
    var PHONE = (typeof RM_PHONE !== 'undefined' && RM_PHONE === true);
    var ipc = PHONE ? null : window.ipc;
    var out = [];
    function post(text) {
      if (PHONE) {
        if (out.length < 400) out.push(text);
        return;
      }
      try { (ipc || window.ipc).postMessage(text); } catch (e) {}
    }
    // The phone app collects what the script has to say.
    function take() {
      var t = JSON.stringify(out);
      out = [];
      return t;
    }
    function status(o) {
      o.pid = pid;
      post('rmts:' + JSON.stringify(o));
    }

    var ATTRS = ['title', 'placeholder', 'alt', 'aria-label'];
    var OPTS = { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATTRS };
    // Elements whose text is not for reading: code, scripts, text the person is typing, pictures made of text.
    var SKIP = { script: 1, style: 1, noscript: 1, textarea: 1, code: 1, pre: 1, kbd: 1, samp: 1, 'var': 1, svg: 1,
      iframe: 1, object: 1, canvas: 1, template: 1, math: 1 };
    var LETTER;
    try { LETTER = new RegExp('\\p{L}', 'u'); } catch (e) { LETTER = /[A-Za-zÀ-￿]/; }

    var LIM = 2800;     // longest piece of text, as it is written in a web address (%XX counts 3)
    var BATCH = 3000;   // most text in one batch, counted the same way
    var MAXLINES = 60;  // most lines in one batch
    var FLIGHT = 3;     // batches asked for at once
    var DEBOUNCE = 150; // text that appears later is collected for this many milliseconds before it is sent
    var MAXAPPLIED = 300000; // a page that keeps rewriting its text is left alone after this many changes

    var run = 0, tl = '', cacheTl = '', active = false, stopped = false, idleSent = false, applied = 0;
    var recs = [], byNode = new WeakMap(), byAttr = new WeakMap(), cache = new Map(), waiting = new Map();
    var queue = [], qi = 0, inflight = new Map(), nextId = 1;
    var observer = null, watched = new WeakSet(), pumpT = 0, idleT = 0, origLang = null, langSet = false;

    // ---- text

    function enc(s) {
      try { return encodeURIComponent(s).length; } catch (e) { return s.length * 9; }
    }

    // A very long sentence is cut where the text allows, and anywhere when it does not.
    function hardCut(s) {
      var out = [], cur = '', n = 0, e, ch;
      for (ch of s) {
        e = enc(ch);
        if (n + e > LIM && cur) { out.push(cur); cur = ''; n = 0; }
        cur += ch;
        n += e;
      }
      if (cur) out.push(cur);
      return out;
    }

    // The pieces a text is sent in: the text itself when it is short, else groups of sentences.
    function split(core) {
      if (enc(core) <= LIM) return [core];
      var sents = core.replace(/([.!?।。！？]+\s*)/g, '$1\u0001').split('\u0001');
      var out = [], cur = '', n = 0, i, s, e, cuts, j;
      for (i = 0; i < sents.length; i++) {
        s = sents[i];
        if (!s) continue;
        e = enc(s);
        if (e > LIM) {
          if (cur) { out.push(cur); cur = ''; n = 0; }
          cuts = hardCut(s);
          for (j = 0; j < cuts.length; j++) out.push(cuts[j]);
          continue;
        }
        if (n + e > LIM && cur) { out.push(cur); cur = ''; n = 0; }
        cur += s;
        n += e;
      }
      if (cur) out.push(cur);
      return out;
    }

    // The words of a text without the white space round them (which stays as it was), or null when there are no letters.
    function analyze(text) {
      var core = text.trim();
      if (!core || !LETTER.test(core)) return null;
      var lead = text.slice(0, text.indexOf(core));
      return { lead: lead, core: core, trail: text.slice(lead.length + core.length) };
    }

    // ---- finding the text

    function skipEl(el) {
      if (SKIP[el.localName] === 1) return true;
      var ce = el.getAttribute('contenteditable');
      if (ce !== null && String(ce).toLowerCase() !== 'false') return true;
      var t = el.getAttribute('translate');
      if (t && String(t).toLowerCase() === 'no') return true;
      var cl = el.classList;
      return !!(cl && cl.contains('notranslate'));
    }

    function insideSkipped(n) {
      var depth = 0;
      while (n && depth++ < 300) {
        if (n.nodeType === 1 && skipEl(n)) return true;
        n = n.parentNode || n.host || null;
      }
      return false;
    }

    function addText(n, out) {
      var v = n.nodeValue, old = byNode.get(n);
      if (old && !old.dead) {
        if (v === old.t || (old.t === null && v === old.o)) return; // our own change, or still waiting
        old.dead = true;                                            // the page wrote something else
      }
      var a = analyze(v);
      if (!a) { byNode['delete'](n); return; }
      var r = { n: n, a: null, o: v, lead: a.lead, core: a.core, trail: a.trail, t: null, dead: false };
      byNode.set(n, r);
      recs.push(r);
      out.push(r);
    }

    function addAttr(el, name, out) {
      var v = el.getAttribute(name);
      if (!v) return;
      var m = byAttr.get(el);
      if (!m) { m = {}; byAttr.set(el, m); }
      var old = m[name];
      if (old && !old.dead) {
        if (v === old.t || (old.t === null && v === old.o)) return;
        old.dead = true;
      }
      var a = analyze(v);
      if (!a) { delete m[name]; return; }
      var r = { n: el, a: name, o: v, lead: a.lead, core: a.core, trail: a.trail, t: null, dead: false };
      m[name] = r;
      recs.push(r);
      out.push(r);
    }

    function watch(root) {
      if (!observer || watched.has(root)) return;
      watched.add(root);
      try { observer.observe(root, OPTS); } catch (e) {}
    }

    // Everything under `root` that has text to translate. Open shadow roots are looked into.
    function collect(root, out) {
      var stack = [root], n, i, kids, k, titles;
      while (stack.length) {
        n = stack.pop();
        if (n.nodeType === 3) { addText(n, out); continue; }
        if (n.nodeType !== 1 && n.nodeType !== 9 && n.nodeType !== 11) continue;
        if (n.nodeType === 1) {
          if (skipEl(n)) continue;
          if (n.localName === 'head') {
            titles = n.getElementsByTagName('title');
            for (k = 0; k < titles.length; k++) stack.push(titles[k]);
            continue;
          }
          for (k = 0; k < ATTRS.length; k++) addAttr(n, ATTRS[k], out);
          if (n.shadowRoot) { watch(n.shadowRoot); stack.push(n.shadowRoot); }
        }
        kids = n.childNodes;
        for (i = kids.length - 1; i >= 0; i--) stack.push(kids[i]);
      }
    }

    // What is on screen (or just below it) goes first.
    function prioritize(list) {
      var vh = window.innerHeight || 800, near = [], far = [], i, r, el, rc;
      for (i = 0; i < list.length; i++) {
        r = list[i];
        el = r.a ? r.n : (r.n.parentElement || (r.n.parentNode && r.n.parentNode.host) || null);
        rc = null;
        try { rc = el && el.getBoundingClientRect(); } catch (e) {}
        if (el && el.localName === 'title') near.push(r);
        else if (rc && (rc.width || rc.height) && rc.bottom > -100 && rc.top < vh * 2) near.push(r);
        else far.push(r);
      }
      return near.concat(far);
    }

    // ---- sending and putting back

    function fill(r, j, t) {
      if (r.dead) return;
      r.res[j] = t;
      if (--r.left === 0) apply(r);
    }

    function apply(r) {
      if (r.dead || !active) return;
      if (++applied > MAXAPPLIED) { stopped = true; return; }
      r.t = r.lead + r.res.join(' ') + r.trail;
      try {
        if (r.a) r.n.setAttribute(r.a, r.t);
        else r.n.nodeValue = r.t;
      } catch (e) {}
    }

    function enqueue(list, soon) {
      var i, j, r, p;
      for (i = 0; i < list.length; i++) {
        r = list[i];
        r.parts = split(r.core.replace(/\s+/g, ' '));
        r.res = [];
        r.left = r.parts.length;
        for (j = 0; j < r.parts.length; j++) {
          p = r.parts[j].trim();
          r.parts[j] = p;
          if (!p || !LETTER.test(p)) { fill(r, j, p); continue; }
          if (cache.has(p)) { fill(r, j, cache.get(p)); continue; }
          if (waiting.has(p)) waiting.get(p).push([r, j]);
          else { waiting.set(p, [[r, j]]); queue.push(p); }
        }
      }
      if (soon) later(); else pump();
    }

    function later() {
      if (!pumpT) pumpT = setTimeout(pump, DEBOUNCE);
    }

    function pump() {
      pumpT = 0;
      if (!active || stopped) return;
      var batch, bytes, p, e, id;
      while (inflight.size < FLIGHT && qi < queue.length) {
        batch = [];
        bytes = 0;
        while (qi < queue.length && batch.length < MAXLINES) {
          p = queue[qi];
          e = enc(p) + 3;
          if (batch.length && bytes + e > BATCH) break;
          qi++;
          batch.push(p);
          bytes += e;
        }
        id = nextId++;
        inflight.set(id, batch);
        post('rmtx:' + JSON.stringify({ pid: pid, run: run, id: id, q: batch }));
      }
      if (qi > 2000 && qi >= queue.length) { queue = []; qi = 0; }
      maybeIdle();
    }

    // Tells the browser once that the text found so far has been translated.
    function maybeIdle() {
      if (!active || idleSent || qi < queue.length || inflight.size) return;
      clearTimeout(idleT);
      idleT = setTimeout(function () {
        if (active && !idleSent && qi >= queue.length && !inflight.size) {
          idleSent = true;
          status({ s: 'idle', run: run });
        }
      }, 200);
    }

    // Puts the original text back and forgets everything.
    function teardown() {
      if (observer) observer.disconnect();
      clearTimeout(pumpT);
      clearTimeout(idleT);
      pumpT = 0;
      var i, r;
      for (i = 0; i < recs.length; i++) {
        r = recs[i];
        if (r.dead || r.t === null) continue;
        try {
          if (r.a) { if (r.n.getAttribute(r.a) === r.t) r.n.setAttribute(r.a, r.o); }
          else if (r.n.nodeValue === r.t) r.n.nodeValue = r.o;
        } catch (e) {}
      }
      recs = [];
      byNode = new WeakMap();
      byAttr = new WeakMap();
      waiting = new Map();
      queue = [];
      qi = 0;
      inflight = new Map();
      if (langSet) {
        try {
          if (origLang === null) document.documentElement.removeAttribute('lang');
          else document.documentElement.setAttribute('lang', origLang);
        } catch (e) {}
        langSet = false;
      }
      active = false;
      stopped = false;
      idleSent = false;
    }

    // Text that appears later (pages that load more as they are read) is translated too.
    function onMut(list) {
      if (!active || stopped) return;
      var out = [], i, j, m, nodes;
      for (i = 0; i < list.length; i++) {
        m = list[i];
        if (m.type === 'childList') {
          if (insideSkipped(m.target)) continue;
          nodes = m.addedNodes;
          for (j = 0; j < nodes.length; j++) collect(nodes[j], out);
        } else if (m.type === 'characterData') {
          if (!insideSkipped(m.target.parentNode)) addText(m.target, out);
        } else if (m.type === 'attributes') {
          if (!insideSkipped(m.target)) addAttr(m.target, m.attributeName, out);
        }
      }
      if (out.length) enqueue(out, true);
    }

    // ---- what the browser calls

    function start(rn, to) {
      if (typeof rn !== 'number' || typeof to !== 'string' || !document.documentElement) return;
      if (active) teardown();
      run = rn;
      tl = to.slice(0, 12);
      if (tl !== cacheTl) { cache = new Map(); cacheTl = tl; }
      active = true;
      stopped = false;
      idleSent = false;
      applied = 0;
      origLang = document.documentElement.getAttribute('lang');
      langSet = true;
      try { document.documentElement.setAttribute('lang', tl); } catch (e) {}
      if (!observer) observer = new MutationObserver(onMut);
      watched = new WeakSet();
      try { observer.observe(document.documentElement, OPTS); } catch (e) {}
      var found = [];
      collect(document.documentElement, found);
      enqueue(prioritize(found), false);
      maybeIdle();
    }

    function restore(rn) {
      if (typeof rn !== 'number') return;
      run = rn;
      teardown();
    }

    function done(rn, id, arr) {
      if (rn !== run || !active) return;
      var batch = inflight.get(id);
      if (!batch) return;
      inflight['delete'](id);
      var i, k, p, t, w;
      for (i = 0; i < batch.length; i++) {
        p = batch[i];
        t = (arr && typeof arr[i] === 'string' && arr[i]) ? arr[i] : p;
        cache.set(p, t);
        w = waiting.get(p);
        waiting['delete'](p);
        if (w) for (k = 0; k < w.length; k++) fill(w[k][0], w[k][1], t);
      }
      pump();
    }

    // Translating did not work: the page goes back to the way it was.
    function fail(rn) {
      if (rn !== run) return;
      teardown();
    }

    // The browser will not translate more of this page (it has too much text): what is translated stays.
    function skip(rn) {
      if (rn !== run || !active) return;
      stopped = true;
      inflight = new Map();
      queue = [];
      qi = 0;
      waiting = new Map();
      if (!idleSent) { idleSent = true; status({ s: 'idle', run: run }); }
    }

    Object.defineProperty(window, '__rmTr', {
      value: Object.freeze({ start: start, restore: restore, done: done, fail: fail, skip: skip, take: take,
        active: function () { return active; } }),
      writable: false, configurable: false, enumerable: false
    });

    // A new page began. (Sent again when the page is ready, in case the first one was too early; the browser
    // knows the page by its id and takes the second as the same page.)
    status({ s: 'fresh' });
    document.addEventListener('DOMContentLoaded', function () { status({ s: 'fresh' }); }, { once: true });
  } catch (e) {}
})();
