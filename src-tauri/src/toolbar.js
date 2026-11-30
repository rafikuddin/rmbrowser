/* RmBrowser toolbar: injected into every page the app opens.
   Plain DOM calls only (no innerHTML, no <style> tag), so a page's CSP cannot block it. */
(function () {
  'use strict';
  if (window.top !== window.self || window.__rmbrowser) return;

  var HOME = 'https://duckduckgo.com/';
  var SEARCH = HOME + '?q=';
  var NS = 'http://www.w3.org/2000/svg';
  var INK = '#1b1f27', FIELD = '#2b3140', TEXT = '#f2f4f8', HOVER = 'rgba(255,255,255,.12)', RING = '#5ec2b3';
  var SIZE = window.matchMedia && matchMedia('(pointer: coarse)').matches ? 44 : 36;

  var ICONS = {
    back: ['M15 18l-6-6 6-6'],
    forward: ['M9 6l6 6-6 6'],
    reload: ['M23 4v6h-6', 'M20.49 15a9 9 0 1 1-2.12-9.36L23 10'],
    home: ['M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z', 'M9 22V12h6v10'],
    down: ['M6 9l6 6 6-6'],
    up: ['M18 15l-6-6-6 6']
  };

  // What was typed -> a URL: full web address, local address, domain name, or else a search.
  function resolveInput(raw) {
    var t = String(raw == null ? '' : raw).trim();
    if (!t) return null;
    if (/^(https?|file):\/\//i.test(t)) return t;
    if (/^(localhost|\d{1,3}(\.\d{1,3}){3})(:\d+)?([\/?#]|$)/i.test(t)) return 'http://' + t;
    if (!/\s/.test(t) && /^[^\s\/?#]+\.[a-z]{2,}(:\d+)?([\/?#].*)?$/i.test(t)) return 'https://' + t;
    return SEARCH + encodeURIComponent(t);
  }
  window.__rmbrowser = { resolve: resolveInput };

  function style(el, rules) {
    for (var k in rules) el.style.setProperty(k, rules[k], 'important');
  }

  function icon(name) {
    var s = document.createElementNS(NS, 'svg');
    var attrs = { width: '20', height: '20', viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor',
      'stroke-width': '2', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' };
    for (var a in attrs) s.setAttribute(a, attrs[a]);
    ICONS[name].forEach(function (d) {
      var p = document.createElementNS(NS, 'path');
      p.setAttribute('d', d);
      s.appendChild(p);
    });
    style(s, { display: 'block' });
    return s;
  }

  // Visible keyboard focus without a stylesheet.
  function focusRing(el) {
    el.addEventListener('focus', function () {
      var visible = true;
      try { visible = el.matches(':focus-visible'); } catch (e) {}
      if (visible) style(el, { outline: '2px solid ' + RING, 'outline-offset': '1px' });
    });
    el.addEventListener('blur', function () { style(el, { outline: 'none' }); });
  }

  function button(label, name, onClick) {
    var b = document.createElement('button');
    b.type = 'button';
    b.title = label;
    b.setAttribute('aria-label', label);
    style(b, { all: 'initial', display: 'flex', 'align-items': 'center', 'justify-content': 'center',
      width: SIZE + 'px', height: SIZE + 'px', flex: '0 0 auto', color: TEXT, background: 'transparent',
      'border-radius': '10px', cursor: 'pointer', 'box-sizing': 'border-box',
      '-webkit-tap-highlight-color': 'transparent', 'touch-action': 'manipulation' });
    b.appendChild(icon(name));
    b.addEventListener('mouseenter', function () { style(b, { background: HOVER }); });
    b.addEventListener('mouseleave', function () { style(b, { background: 'transparent' }); });
    b.addEventListener('click', function (e) { e.preventDefault(); e.stopPropagation(); onClick(); });
    focusRing(b);
    return b;
  }

  var bar, fab, input;

  function go(text) {
    var url = resolveInput(text);
    if (url) location.href = url;
    else input.blur();
  }

  function field() {
    var i = document.createElement('input');
    i.type = 'text';
    var attrs = { 'aria-label': 'Address or search', placeholder: 'Search or enter address', inputmode: 'url',
      enterkeyhint: 'go', autocapitalize: 'off', autocomplete: 'off', autocorrect: 'off', spellcheck: 'false' };
    for (var a in attrs) i.setAttribute(a, attrs[a]);
    style(i, { all: 'initial', flex: '1 1 auto', 'min-width': '0', height: SIZE + 'px', padding: '0 12px',
      'box-sizing': 'border-box', color: TEXT, background: FIELD, 'border-radius': '10px',
      font: '15px/1 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif', 'caret-color': TEXT, cursor: 'text' });
    function stop(e) { e.stopPropagation(); }   // keep typing away from the page's own shortcuts
    i.addEventListener('keypress', stop);
    i.addEventListener('keyup', stop);
    i.addEventListener('keydown', function (e) {
      e.stopPropagation();
      if (e.key === 'Enter') { e.preventDefault(); go(i.value); }
      else if (e.key === 'Escape') { i.value = location.href; i.blur(); }
    });
    i.addEventListener('focus', function () { setTimeout(function () { i.select(); }, 0); });
    focusRing(i);
    return i;
  }

  function show(on) {
    style(bar, { display: on ? 'flex' : 'none' });
    style(fab, { display: on ? 'none' : 'flex' });
    try { sessionStorage.setItem('rmb-hidden', on ? '' : '1'); } catch (e) {}
  }

  function build() {
    var root = document.documentElement;
    if (!root || !(root instanceof HTMLElement)) return;   // not an HTML page (e.g. an SVG file)

    input = field();
    input.value = location.href;
    bar = document.createElement('div');
    bar.id = 'rmb-bar';
    bar.setAttribute('role', 'toolbar');
    bar.setAttribute('aria-label', 'Browser controls');
    style(bar, { all: 'initial', position: 'fixed', left: '8px', right: '8px', margin: '0 auto', 'max-width': '960px',
      bottom: 'calc(8px + env(safe-area-inset-bottom, 0px))', 'z-index': '2147483647', display: 'flex',
      'align-items': 'center', gap: '4px', padding: '4px', 'box-sizing': 'border-box', background: INK,
      'border-radius': '14px', 'box-shadow': '0 2px 14px rgba(0,0,0,.4)' });
    bar.appendChild(button('Back', 'back', function () { history.back(); }));
    // Narrow screens: skip Forward (phones have a back gesture) so the address field has room.
    var narrow = Math.min((window.screen && screen.width) || 9999, window.innerWidth || 9999) < 460;
    if (!narrow) bar.appendChild(button('Forward', 'forward', function () { history.forward(); }));
    bar.appendChild(button('Reload', 'reload', function () { location.reload(); }));
    bar.appendChild(input);
    bar.appendChild(button('Home', 'home', function () { location.href = HOME; }));
    bar.appendChild(button('Hide toolbar', 'down', function () { show(false); }));

    fab = button('Show toolbar', 'up', function () { show(true); });
    fab.id = 'rmb-fab';
    style(fab, { position: 'fixed', right: 'calc(8px + env(safe-area-inset-right, 0px))',
      bottom: 'calc(8px + env(safe-area-inset-bottom, 0px))', 'z-index': '2147483647', background: INK,
      'border-radius': '50%', 'box-shadow': '0 2px 14px rgba(0,0,0,.4)' });

    root.appendChild(bar);
    root.appendChild(fab);
    var hidden = false;
    try { hidden = sessionStorage.getItem('rmb-hidden') === '1'; } catch (e) {}
    show(!hidden);
    fit();
  }

  // Pages without a viewport tag are laid out ~980px wide and shown zoomed out on phones.
  // Scale the bar back up so its buttons stay a tappable size.
  function fit() {
    var vv = window.visualViewport;
    var s = vv && vv.scale ? vv.scale : 1;
    var z = s < 0.95 ? (1 / s).toFixed(3) : '1';
    if (bar) style(bar, { zoom: z });
    if (fab) style(fab, { zoom: z });
  }

  // The platform may block new windows, so open links and window.open() in this one.
  document.addEventListener('click', function (e) {
    if (e.defaultPrevented || e.button !== 0 || !e.target || !e.target.closest) return;
    var a = e.target.closest('a[href]');
    var target = a ? (a.getAttribute('target') || '').toLowerCase() : '';
    if (target && target !== '_self' && target !== '_top' && target !== '_parent') {
      e.preventDefault();
      location.href = a.href;
    }
  });
  window.open = function (url) {
    if (url) location.href = String(url);
    return null;
  };

  document.addEventListener('keydown', function (e) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === 'l' && input) {
      e.preventDefault();
      show(true);
      input.focus();
    }
  });

  // Pages can rebuild the DOM or change the URL without a reload, so keep the bar in step.
  function tick() {
    if (!document.getElementById('rmb-bar')) build();
    else if (document.activeElement !== input && input.value !== location.href) input.value = location.href;
    fit();
  }
  function start() {
    build();
    setInterval(tick, 700);
    if (window.visualViewport) visualViewport.addEventListener('resize', fit);
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();
