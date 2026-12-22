// Reading mode and "Listen to this page" on the phone. The app runs this as ( <this function> )("show" | "text", dark)
// in the page in front, with evaluateJavascript, so no web page can reach it and it adds nothing to a page until asked.
//
//   "show"  puts a clean copy of the page's article over the page (a second call takes it away again). Answers "on",
//           "off" or "none" (no article found).
//   "text"  answers a JSON text {"lang": ..., "title": ..., "text": ...} with the words of the article, for reading aloud,
//           or "none".
//
// It only reads the page and builds new elements with createElement and textContent: nothing from the page is ever
// written back as HTML, and scripts, forms, menus, comments and other pages' parts are left out.
function (MODE, DARK, TOP) {
  'use strict';
  // TOP: pixels at the top that stay free (the Rust phone app draws its address bar there). The other versions
  // leave it out, which is 0.
  TOP = Math.max(0, Math.min(300, Math.round(Number(TOP) || 0)));
  var doc = document;
  var ID = '__rm_reading_mode';
  try {
    if (MODE === 'show') {
      var old = doc.getElementById(ID);
      if (old) { old.remove(); return 'off'; }
    }
    var NEG = /comment|sidebar|footer|nav|menu|promo|related|share|social|advert|banner|cookie|popup|modal|subscribe|newsletter/i;
    var JUNK = 'nav,aside,footer,form,header,button,script,style,noscript,iframe,svg,[role=navigation],[role=complementary],[role=banner],[aria-hidden=true],.comments,#comments';
    var MAX_BLOCKS = 3000, MAX_CHARS = 400000;

    function clean(s) { return (s || '').replace(/\s+/g, ' ').trim(); }
    function shown(el) {
      try { var st = getComputedStyle(el); return st.display !== 'none' && st.visibility !== 'hidden'; } catch (e) { return true; }
    }

    // ---- which part of the page is the article: the one with the most running text
    var ps = doc.getElementsByTagName('p'), scores = new Map(), i, p, t, a, b, sc, best = null, bestScore = 0;
    for (i = 0; i < ps.length && i < 4000; i++) {
      p = ps[i];
      t = clean(p.textContent);
      if (t.length < 40) continue;
      sc = Math.min(t.length, 400);
      a = p.parentElement;
      if (a) scores.set(a, (scores.get(a) || 0) + sc);
      b = a && a.parentElement;
      if (b) scores.set(b, (scores.get(b) || 0) + sc / 2);
    }
    scores.forEach(function (v, el) {
      var tag = (el.className && typeof el.className === 'string' ? el.className : '') + ' ' + (el.id || '');
      if (NEG.test(tag)) v *= 0.3;
      if (el.localName === 'article' || el.localName === 'main' || el.getAttribute('role') === 'main') v *= 1.2;
      if (v > bestScore) { bestScore = v; best = el; }
    });
    if (!best || bestScore < 200) return 'none';
    var art = best.closest ? best.closest('article') : null;
    if (art && clean(art.textContent).length < clean(best.textContent).length * 1.4) best = art;

    // ---- the pieces, in the order they are on the page
    var blocks = [], chars = 0, els = best.querySelectorAll('h1,h2,h3,h4,p,ul,ol,blockquote,pre,img'), el, x, n, k, li, kids;
    function add(kind, text, src) {
      if (blocks.length >= MAX_BLOCKS || chars > MAX_CHARS) return;
      blocks.push({ k: kind, x: text, s: src });
      chars += (text || '').length;
    }
    for (i = 0; i < els.length; i++) {
      el = els[i];
      if (el.closest(JUNK) && !(best.contains(el.closest(JUNK)) && el.closest(JUNK) === best)) {
        if (el.closest(JUNK) !== best && !el.closest(JUNK).contains(best)) continue;
      }
      if (!shown(el)) continue;
      n = el.localName;
      if (n === 'p') {
        if (el.closest('li,blockquote')) continue;      // taken with its list or quote
        x = clean(el.textContent);
        if (x) add('p', x);
      } else if (n === 'h1' || n === 'h2' || n === 'h3' || n === 'h4') {
        x = clean(el.textContent);
        if (x && x.length < 300) add(n, x);
      } else if (n === 'ul' || n === 'ol') {
        if (el.parentElement && el.parentElement.closest('ul,ol')) continue;
        kids = [];
        for (k = 0; k < el.children.length; k++) {
          li = el.children[k];
          if (li.localName !== 'li') continue;
          x = clean(li.textContent);
          if (x) kids.push(x);
        }
        if (kids.length) add(n, kids.join('\n'));
      } else if (n === 'blockquote') {
        x = clean(el.textContent);
        if (x) add('q', x);
      } else if (n === 'pre') {
        x = (el.textContent || '').replace(/\s+$/, '');
        if (x.trim()) add('pre', x.slice(0, 6000));
      } else if (n === 'img') {
        x = el.currentSrc || el.src || '';
        if (MODE === 'show' && /^(https?:|data:image\/)/i.test(x) && x.length < 200000) {
          var w = el.naturalWidth || el.width || 0;
          if (w >= 150) add('img', el.alt || '', x);
        }
      }
    }
    if (!blocks.length) return 'none';

    var title = clean(doc.title);
    if (!title) {
      var h1 = doc.getElementsByTagName('h1')[0];
      title = h1 ? clean(h1.textContent) : '';
    }
    // The page's own first heading is the title again: the overlay already shows it at the top.
    if (MODE === 'show' && blocks.length && blocks[0].k === 'h1' && title) {
      var hl = blocks[0].x.toLowerCase(), tl = title.toLowerCase();
      if (tl === hl || tl.indexOf(hl) === 0 || hl.indexOf(tl) === 0) blocks.shift();
    }

    if (MODE === 'text') {
      var parts = [];
      if (title) parts.push(title);
      for (i = 0; i < blocks.length; i++) if (blocks[i].k !== 'img') parts.push(blocks[i].x);
      return JSON.stringify({ lang: doc.documentElement.getAttribute('lang') || '', title: title, text: parts.join('\n\n') });
    }

    // ---- the clean copy, over the page (in its own shadow tree, so the page's styles cannot reach it)
    var bg = DARK ? '#16191a' : '#fbfaf6', fg = DARK ? '#e8ecea' : '#1d2125', mut = DARK ? '#9aa6a2' : '#5a636b', line = DARK ? '#33403d' : '#ddd8cc';
    var css = ':host{all:initial}' +
      '.wrap{position:fixed;inset:' + TOP + 'px 0 0 0;z-index:2147483647;overflow:auto;-webkit-overflow-scrolling:touch;background:' + bg + ';color:' + fg + ';}' +
      '.col{max-width:680px;margin:0 auto;padding:28px 20px 80px;font:19px/1.7 Georgia,"Noto Serif",serif;word-wrap:break-word;overflow-wrap:anywhere}' +
      'h1{font:700 28px/1.25 system-ui,sans-serif;margin:0 0 6px}' +
      '.site{font:13px system-ui,sans-serif;color:' + mut + ';margin:0 0 22px;padding-bottom:14px;border-bottom:1px solid ' + line + '}' +
      'h2,h3,h4{font-family:system-ui,sans-serif;line-height:1.3;margin:1.6em 0 .5em}h2{font-size:23px}h3{font-size:20px}h4{font-size:18px}' +
      'p{margin:0 0 1em}ul,ol{margin:0 0 1em;padding-left:1.4em}li{margin:.3em 0}' +
      'blockquote{margin:1em 0;padding:.1em 1em;border-left:3px solid ' + line + ';color:' + mut + '}' +
      'pre{font:14px/1.5 ui-monospace,monospace;overflow:auto;background:' + (DARK ? '#202627' : '#f0ede4') + ';padding:12px;border-radius:8px}' +
      'img{display:block;max-width:100%;height:auto;margin:1em auto;border-radius:6px}';

    var host = doc.createElement('div');
    host.id = ID;
    var root = host.attachShadow({ mode: 'closed' });
    var sheet = null;
    try { sheet = new CSSStyleSheet(); sheet.replaceSync(css); root.adoptedStyleSheets = [sheet]; } catch (e) { sheet = null; }
    if (!sheet) { var st = doc.createElement('style'); st.textContent = css; root.appendChild(st); }

    var wrap = doc.createElement('div'); wrap.className = 'wrap';
    var col = doc.createElement('div'); col.className = 'col';
    var h = doc.createElement('h1'); h.textContent = title || doc.location.hostname; col.appendChild(h);
    var site = doc.createElement('div'); site.className = 'site'; site.textContent = doc.location.hostname; col.appendChild(site);
    for (i = 0; i < blocks.length; i++) {
      b = blocks[i];
      var node;
      if (b.k === 'img') {
        node = doc.createElement('img');
        node.setAttribute('src', b.s);
        node.setAttribute('alt', b.x);
        node.setAttribute('referrerpolicy', 'no-referrer');
      } else if (b.k === 'ul' || b.k === 'ol') {
        node = doc.createElement(b.k);
        var items = b.x.split('\n');
        for (k = 0; k < items.length; k++) { var l = doc.createElement('li'); l.textContent = items[k]; node.appendChild(l); }
      } else if (b.k === 'q') {
        node = doc.createElement('blockquote'); node.textContent = b.x;
      } else if (b.k === 'pre') {
        node = doc.createElement('pre'); node.textContent = b.x;
      } else {
        node = doc.createElement(b.k); node.textContent = b.x;
      }
      col.appendChild(node);
    }
    wrap.appendChild(col);
    root.appendChild(wrap);
    doc.documentElement.appendChild(host);
    return 'on';
  } catch (e) {
    return 'none';
  }
}
