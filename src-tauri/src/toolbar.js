/* RmBrowser toolbar: injected into every page the app opens.
   Plain DOM calls only (no innerHTML, no <style> tag), so a page's CSP cannot block it. */
(function () {
  'use strict';
  if (window.top !== window.self || window.__rmbrowser) return;

  var APP_ORIGIN = '__APP_ORIGIN__'; // where the app's own pages are served; filled in by the Rust side
  var SEARCH = 'https://duckduckgo.com/?q=';
  var PAGES = { start: 'index.html', settings: 'settings.html' };
  var NS = 'http://www.w3.org/2000/svg';
  var INK = '#1b1f27', FIELD = '#2b3140', TEXT = '#f2f4f8', HOVER = 'rgba(255,255,255,.12)', RING = '#5ec2b3';
  var FONT = '15px/1 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif';
  var SIZE = window.matchMedia && matchMedia('(pointer: coarse)').matches ? 44 : 36;

  var ICONS = {
    back: ['M15 18l-6-6 6-6'],
    forward: ['M9 6l6 6-6 6'],
    reload: ['M23 4v6h-6', 'M20.49 15a9 9 0 1 1-2.12-9.36L23 10'],
    home: ['M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z', 'M9 22V12h6v10'],
    down: ['M6 9l6 6 6-6'],
    up: ['M18 15l-6-6-6 6'],
    more: ['M5 12h.01', 'M12 12h.01', 'M19 12h.01'],
    sliders: ['M4 21v-7', 'M4 10V3', 'M12 21v-9', 'M12 8V3', 'M20 21v-5', 'M20 12V3', 'M1 14h6', 'M9 8h6', 'M17 16h6']
  };

  // The app's own pages (start page, settings) live on a local origin. When we are on one of them
  // that origin is exact; from any other page we fall back to the platform's usual address.
  function onAppPage() { return location.protocol === 'tauri:' || location.hostname === 'tauri.localhost'; }
  function appOrigin() { return onAppPage() ? location.origin : APP_ORIGIN; }

  // What was typed -> a URL: rmbrowser:// page, web address, local address, domain name, or else a search.
  function resolveInput(raw) {
    var t = String(raw == null ? '' : raw).trim();
    if (!t) return null;
    var inner = /^rmbrowser:\/\/([a-z]+)(#\S*)?$/i.exec(t);
    if (inner && PAGES[inner[1].toLowerCase()]) return appOrigin() + '/' + PAGES[inner[1].toLowerCase()] + (inner[2] || '');
    if (/^(https?|file):\/\//i.test(t)) return t;
    if (/^(localhost|\d{1,3}(\.\d{1,3}){3})(:\d+)?([\/?#]|$)/i.test(t)) return 'http://' + t;
    if (!/\s/.test(t) && /^[^\s\/?#]+\.[a-z]{2,}(:\d+)?([\/?#].*)?$/i.test(t)) return 'https://' + t;
    return SEARCH + encodeURIComponent(t);
  }
  // What to show in the address field: our own pages get a short rmbrowser:// name.
  function shown() {
    if (!onAppPage()) return location.href;
    var page = location.pathname.replace(/^\/+/, '').replace(/\.html$/, '');
    if (!page || page === 'index') page = 'start';
    return 'rmbrowser://' + page + location.hash;
  }
  window.__rmbrowser = { resolve: resolveInput, shown: shown };

  function style(el, rules) {
    for (var k in rules) el.style.setProperty(k, rules[k], 'important');
  }

  function icon(name) {
    var s = document.createElementNS(NS, 'svg');
    var attrs = { width: '20', height: '20', viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor',
      'stroke-width': name === 'more' ? '3.5' : '2', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' };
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
  function hover(el) {
    el.addEventListener('mouseenter', function () { style(el, { background: HOVER }); });
    el.addEventListener('mouseleave', function () { style(el, { background: 'transparent' }); });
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
    hover(b);
    b.addEventListener('click', function (e) { e.preventDefault(); e.stopPropagation(); onClick(); });
    focusRing(b);
    return b;
  }

  function menuItem(label, name, onClick) {
    var b = document.createElement('button');
    b.type = 'button';
    b.setAttribute('role', 'menuitem');
    style(b, { all: 'initial', display: 'flex', 'align-items': 'center', gap: '12px', width: '100%',
      height: SIZE + 'px', padding: '0 12px', color: TEXT, background: 'transparent', 'border-radius': '10px',
      cursor: 'pointer', 'box-sizing': 'border-box', font: FONT, 'white-space': 'nowrap',
      '-webkit-tap-highlight-color': 'transparent', 'touch-action': 'manipulation' });
    b.appendChild(icon(name));
    var text = document.createElement('span');
    text.textContent = label;
    style(text, { color: TEXT, font: FONT });
    b.appendChild(text);
    hover(b);
    b.addEventListener('click', function (e) { e.preventDefault(); e.stopPropagation(); setMenu(false, false); onClick(); });
    focusRing(b);
    return b;
  }

  var bar, fab, input, menu, menuButton, menuOpen = false;

  function setMenu(open, refocus) {
    if (!menu) return;
    menuOpen = open;
    style(menu, { display: open ? 'block' : 'none' });
    menuButton.setAttribute('aria-expanded', String(open));
    if (open) menu.querySelector('button').focus();
    else if (refocus) menuButton.focus();
  }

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
      font: FONT, 'caret-color': TEXT, cursor: 'text' });
    function stop(e) { e.stopPropagation(); } // keep typing away from the page's own shortcuts
    i.addEventListener('keypress', stop);
    i.addEventListener('keyup', stop);
    i.addEventListener('keydown', function (e) {
      e.stopPropagation();
      if (e.key === 'Enter') { e.preventDefault(); go(i.value); }
      else if (e.key === 'Escape') { i.value = shown(); i.blur(); }
    });
    i.addEventListener('focus', function () { setTimeout(function () { i.select(); }, 0); });
    focusRing(i);
    return i;
  }

  function show(on) {
    setMenu(false, false);
    style(bar, { display: on ? 'flex' : 'none' });
    style(fab, { display: on ? 'none' : 'flex' });
    try { sessionStorage.setItem('rmb-hidden', on ? '' : '1'); } catch (e) {}
  }

  function build() {
    var root = document.documentElement;
    if (!root || !(root instanceof HTMLElement)) return; // not an HTML page (e.g. an SVG file)
    // Narrow screens: Forward moves into the menu (phones have a back gesture) so the address field has room.
    var narrow = Math.min((window.screen && screen.width) || 9999, window.innerWidth || 9999) < 460;

    input = field();
    input.value = shown();
    bar = document.createElement('div');
    bar.id = 'rmb-bar';
    bar.setAttribute('role', 'toolbar');
    bar.setAttribute('aria-label', 'Browser controls');
    style(bar, { all: 'initial', position: 'fixed', left: '8px', right: '8px', margin: '0 auto', 'max-width': '960px',
      bottom: 'calc(8px + env(safe-area-inset-bottom, 0px))', 'z-index': '2147483647', display: 'flex',
      'align-items': 'center', gap: '4px', padding: '4px', 'box-sizing': 'border-box', background: INK,
      'border-radius': '14px', 'box-shadow': '0 2px 14px rgba(0,0,0,.4)' });
    bar.appendChild(button('Back', 'back', function () { history.back(); }));
    if (!narrow) bar.appendChild(button('Forward', 'forward', function () { history.forward(); }));
    bar.appendChild(button('Reload', 'reload', function () { location.reload(); }));
    bar.appendChild(input);
    bar.appendChild(button('Home', 'home', function () { go('rmbrowser://start'); }));
    menuButton = button('More options', 'more', function () { setMenu(!menuOpen, false); });
    menuButton.setAttribute('aria-haspopup', 'menu');
    menuButton.setAttribute('aria-expanded', 'false');
    bar.appendChild(menuButton);

    menu = document.createElement('div');
    menu.id = 'rmb-menu';
    menu.setAttribute('role', 'menu');
    menu.setAttribute('aria-label', 'More options');
    style(menu, { all: 'initial', position: 'absolute', right: '0', bottom: 'calc(100% + 8px)', display: 'none',
      'min-width': '210px', padding: '4px', 'box-sizing': 'border-box', background: INK, 'border-radius': '14px',
      'box-shadow': '0 2px 14px rgba(0,0,0,.4)', font: FONT });
    if (narrow) menu.appendChild(menuItem('Forward', 'forward', function () { history.forward(); }));
    menu.appendChild(menuItem('Settings', 'sliders', function () { go('rmbrowser://settings'); }));
    menu.appendChild(menuItem('Hide toolbar', 'down', function () { show(false); }));
    menu.addEventListener('keydown', function (e) {
      var items = Array.prototype.slice.call(menu.querySelectorAll('button'));
      var at = items.indexOf(document.activeElement);
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setMenu(false, true); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); items[(at + 1) % items.length].focus(); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); items[(at - 1 + items.length) % items.length].focus(); }
    });
    bar.appendChild(menu);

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
  // A tap anywhere else closes the menu.
  document.addEventListener('click', function (e) {
    if (menuOpen && !menu.contains(e.target) && !menuButton.contains(e.target)) setMenu(false, false);
  }, true);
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
    else if (document.activeElement !== input && input.value !== shown()) input.value = shown();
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
