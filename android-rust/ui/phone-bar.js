/* RM Browser for Android (Rust): the address bar, the tab list and the menu.
 *
 * The Rust app has only one web view, so the browser's own controls are drawn over every page by this script, which is
 * added to every page before the page's own scripts run. It lives in a closed shadow tree so page styles cannot reach it.
 *
 * Talking to the app: every message carries a secret that only this script knows (the app puts it in below; it is
 * different on every start). Web pages can call window.ipc too, but without the secret the app ignores them. The
 * functions of the page that this script needs (JSON.stringify, the ipc function, ...) are taken at start-up, before any
 * page script runs, so a page cannot swap them later. The app sends its answers to a function whose name contains the
 * secret as well.
 *
 * What a web page can still do: draw something over this bar or hide it. A bar drawn inside the page can never be fully
 * safe against the page; the README says so.
 */
(() => {
  'use strict';
  if (window.top !== window.self) return;
  const TOKEN = '__RM_TOKEN__';
  // Unreplaced (a test page): the tree is open so a test can look inside. In the app it is closed.
  const DEV = TOKEN.indexOf('__RM') === 0;
  const KEY = '__rm' + TOKEN.slice(0, 16);
  if (window[KEY]) return;

  const stringify = JSON.stringify.bind(JSON);
  const parse = JSON.parse.bind(JSON);
  const ipc = window.ipc && window.ipc.postMessage ? window.ipc.postMessage.bind(window.ipc) : null;
  const doc = document;
  let root = doc.documentElement; // not there yet when the script runs at the very start of a page
  const HEIGHT = 52;

  /** A message for the app. */
  const send = (cmd, extra) => {
    if (!ipc) return;
    let m = '{"cmd":' + stringify(cmd) + ',"tok":' + stringify(TOKEN);
    // Where this page is scrolled to when the person leaves it for another tab (the page is loaded again later and the app
    // scrolls it back).
    if (cmd === 'tab' || cmd === 'newTab') m += ',"y":' + Math.max(0, Math.round(window.scrollY || window.pageYOffset || 0));
    if (extra) {
      for (const k of Object.keys(extra)) m += ',' + stringify(k) + ':' + stringify(extra[k]);
    }
    try {
      ipc(m + '}');
    } catch (e) {
      /* the app is not listening: nothing to do */
    }
  };

  const S = {
    url: '',
    display: '',
    title: '',
    loading: false,
    bookmarked: false,
    theme: 'System',
    tabs: { active: 0, tabs: [] },
    recents: [],
    pages: [],
  };
  let panel = ''; // '', 'editor', 'tabs', 'menu'
  let toastTimer = 0;

  // ---------------------------------------------------------------- the shadow tree
  const host = doc.createElement('div');
  host.setAttribute('style', 'all:initial;position:fixed;top:0;left:0;right:0;z-index:2147483647;');
  const shadow = host.attachShadow({ mode: DEV ? 'open' : 'closed' });

  const css = `
    :host { all: initial; }
    * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
    .t { --bg:#ffffff; --fg:#1f1f1f; --muted:#5f6368; --line:#dadce0; --soft:#f1f3f4; --accent:#1a73e8; --card:#f8f9fa; --shadow:0 2px 10px rgba(0,0,0,.25);
         font: 16px/1.35 system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif; color: var(--fg); }
    .t.dark { --bg:#202124; --fg:#e8eaed; --muted:#9aa0a6; --line:#3c4043; --soft:#303134; --accent:#8ab4f8; --card:#2b2c2f; --shadow:0 2px 10px rgba(0,0,0,.6); }
    button { font: inherit; color: inherit; background: none; border: 0; padding: 0; cursor: pointer; }
    svg { width: 24px; height: 24px; fill: currentColor; display: block; }
    .bar { height: ${HEIGHT}px; display: flex; align-items: center; gap: 2px; padding: 0 4px 0 8px; background: var(--bg); border-bottom: 1px solid var(--line); position: relative; }
    .pill { flex: 1; min-width: 0; height: 40px; border-radius: 20px; background: var(--soft); display: flex; align-items: center; gap: 6px; padding: 0 12px; text-align: left; }
    .pill svg { width: 18px; height: 18px; color: var(--muted); flex: none; }
    .pill .txt { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 15px; }
    .pill .txt b { font-weight: 600; }
    .pill .txt i { font-style: normal; color: var(--muted); }
    .pill .ph { color: var(--muted); }
    .pill input { flex: 1; min-width: 0; border: 0; outline: 0; background: transparent; font: inherit; font-size: 16px; color: var(--fg); height: 100%; }
    .ib { width: 44px; height: 44px; border-radius: 22px; display: flex; align-items: center; justify-content: center; flex: none; color: var(--fg); }
    .ib:active { background: var(--soft); }
    .count { width: 26px; height: 26px; border: 2px solid currentColor; border-radius: 6px; font-size: 13px; font-weight: 700; display: flex; align-items: center; justify-content: center; }
    .prog { position: absolute; left: 0; bottom: -1px; height: 2px; width: 100%; background: var(--accent); transform-origin: left; animation: go 2.5s ease-out forwards; }
    @keyframes go { from { transform: scaleX(0.05); } to { transform: scaleX(0.9); } }
    .panel { position: fixed; left: 0; right: 0; top: ${HEIGHT}px; bottom: 0; background: var(--bg); overflow-y: auto; -webkit-overflow-scrolling: touch; }
    .row { display: flex; align-items: center; min-height: 52px; padding: 0 4px 0 16px; gap: 14px; width: 100%; text-align: left; }
    .row:active { background: var(--soft); }
    .row svg { color: var(--muted); flex: none; }
    .row .col { flex: 1; min-width: 0; }
    .row .l1 { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .row .l2 { font-size: 13px; color: var(--accent); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .head { display: flex; align-items: center; justify-content: space-between; padding: 8px 16px 4px; color: var(--muted); font-size: 13px; }
    .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; padding: 12px; }
    .card { background: var(--card); border: 2px solid var(--line); border-radius: 12px; overflow: hidden; text-align: left; min-width: 0; }
    .card.on { border-color: var(--accent); }
    .card .top { display: flex; align-items: center; padding: 6px 4px 6px 12px; gap: 4px; }
    .card .top .ti { flex: 1; min-width: 0; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .card .top .ib { width: 36px; height: 36px; }
    .card .body { padding: 6px 12px 14px; font-size: 12px; color: var(--muted); height: 74px; overflow: hidden; word-break: break-all; }
    .menu { position: fixed; top: ${HEIGHT - 6}px; right: 6px; min-width: 230px; max-width: calc(100vw - 12px); background: var(--bg); border-radius: 12px; box-shadow: var(--shadow); padding: 6px 0; border: 1px solid var(--line); }
    .menu .row { min-height: 48px; padding-right: 16px; }
    .menu hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
    .scrim { position: fixed; inset: ${HEIGHT}px 0 0 0; }
    .toast { position: fixed; left: 50%; bottom: 28px; transform: translateX(-50%); background: #323232; color: #fff; padding: 10px 16px; border-radius: 8px; font-size: 14px; max-width: 85vw; }
    .empty { color: var(--muted); padding: 24px 16px; text-align: center; }
    .acts { display: flex; gap: 8px; padding: 10px 12px 0; }
    .btn { border: 1px solid var(--line); border-radius: 18px; padding: 8px 14px; font-size: 14px; }
    .btn.main { background: var(--accent); border-color: var(--accent); color: var(--bg); }
  `;
  const style = doc.createElement('style');
  style.textContent = css;
  const wrap = doc.createElement('div');
  wrap.className = 't';
  shadow.append(style, wrap);

  // ---------------------------------------------------------------- small helpers
  const ICON = {
    search: '<svg viewBox="0 0 24 24"><path d="M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg>',
    history: '<svg viewBox="0 0 24 24"><path d="M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6c0-3.87 3.13-7 7-7s7 3.13 7 7-3.13 7-7 7c-1.93 0-3.68-.79-4.94-2.06l-1.42 1.42A8.954 8.954 0 0 0 13 21a9 9 0 0 0 0-18zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12z"/></svg>',
    arrow: '<svg viewBox="0 0 24 24"><path d="M5 15h2V8.41L18.59 20 20 18.59 8.41 7H15V5H5z"/></svg>',
    globe: '<svg viewBox="0 0 24 24"><path d="M11.99 2C6.47 2 2 6.48 2 12s4.47 10 9.99 10C17.52 22 22 17.52 22 12S17.52 2 11.99 2zm6.93 6h-2.95a15.65 15.65 0 0 0-1.38-3.56A8.03 8.03 0 0 1 18.92 8zM12 4.04c.83 1.2 1.48 2.53 1.91 3.96h-3.82c.43-1.43 1.08-2.76 1.91-3.96zM4.26 14C4.1 13.36 4 12.69 4 12s.1-1.36.26-2h3.38c-.08.66-.14 1.32-.14 2s.06 1.34.14 2H4.26zm.82 2h2.95c.32 1.25.78 2.45 1.38 3.56A7.987 7.987 0 0 1 5.08 16zm2.95-8H5.08a7.987 7.987 0 0 1 4.33-3.56A15.65 15.65 0 0 0 8.03 8zM12 19.96c-.83-1.2-1.48-2.53-1.91-3.96h3.82c-.43 1.43-1.08 2.76-1.91 3.96zM14.34 14H9.66c-.09-.66-.16-1.32-.16-2s.07-1.35.16-2h4.68c.09.65.16 1.32.16 2s-.07 1.34-.16 2zm.25 5.56c.6-1.11 1.06-2.31 1.38-3.56h2.95a8.03 8.03 0 0 1-4.33 3.56zM16.36 14c.08-.66.14-1.32.14-2s-.06-1.34-.14-2h3.38c.16.64.26 1.31.26 2s-.1 1.36-.26 2h-3.38z"/></svg>',
    star: '<svg viewBox="0 0 24 24"><path d="M12 17.27 18.18 21l-1.64-7.03L22 9.24l-7.19-.61L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21z"/></svg>',
    starOff: '<svg viewBox="0 0 24 24"><path d="m22 9.24-7.19-.62L12 2 9.19 8.63 2 9.24l5.46 4.73L5.82 21 12 17.27 18.18 21l-1.63-7.03L22 9.24zM12 15.4l-3.76 2.27 1-4.28-3.32-2.88 4.38-.38L12 6.1l1.71 4.04 4.38.38-3.32 2.88 1 4.28L12 15.4z"/></svg>',
    reload: '<svg viewBox="0 0 24 24"><path d="M17.65 6.35A7.958 7.958 0 0 0 12 4a8 8 0 1 0 7.73 10h-2.08A5.99 5.99 0 0 1 12 18a6 6 0 1 1 0-12c1.66 0 3.14.69 4.22 1.78L13 11h7V4l-2.35 2.35z"/></svg>',
    close: '<svg viewBox="0 0 24 24"><path d="M19 6.41 17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"/></svg>',
    more: '<svg viewBox="0 0 24 24"><path d="M12 8c1.1 0 2-.9 2-2s-.9-2-2-2-2 .9-2 2 .9 2 2 2zm0 2c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2zm0 6c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2z"/></svg>',
    lock: '<svg viewBox="0 0 24 24"><path d="M18 8h-1V6c0-2.76-2.24-5-5-5S7 3.24 7 6v2H6c-1.1 0-2 .9-2 2v10c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V10c0-1.1-.9-2-2-2zm-6 9c-1.1 0-2-.9-2-2s.9-2 2-2 2 .9 2 2-.9 2-2 2zm3.1-9H8.9V6c0-1.71 1.39-3.1 3.1-3.1 1.71 0 3.1 1.39 3.1 3.1v2z"/></svg>',
    warn: '<svg viewBox="0 0 24 24"><path d="M1 21h22L12 2 1 21zm12-3h-2v-2h2v2zm0-4h-2v-4h2v4z"/></svg>',
    download: '<svg viewBox="0 0 24 24"><path d="M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z"/></svg>',
    help: '<svg viewBox="0 0 24 24"><path d="M11 18h2v-2h-2v2zm1-16C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 18c-4.41 0-8-3.59-8-8s3.59-8 8-8 8 3.59 8 8-3.59 8-8 8zm0-14c-2.21 0-4 1.79-4 4h2c0-1.1.9-2 2-2s2 .9 2 2c0 2-3 1.75-3 5h2c0-2.25 3-2.5 3-5 0-2.21-1.79-4-4-4z"/></svg>',
    gear: '<svg viewBox="0 0 24 24"><path d="M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.5.5 0 0 0 .12-.61l-1.92-3.32a.5.5 0 0 0-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96a.48.48 0 0 0-.59.22L2.74 8.87a.47.47 0 0 0 .12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58a.5.5 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2z"/></svg>',
    plus: '<svg viewBox="0 0 24 24"><path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"/></svg>',
    back: '<svg viewBox="0 0 24 24"><path d="M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z"/></svg>',
    share: '<svg viewBox="0 0 24 24"><path d="M18 16.08c-.76 0-1.44.3-1.96.77L8.91 12.7c.05-.23.09-.46.09-.7s-.04-.47-.09-.7l7.05-4.11c.54.5 1.25.81 2.04.81 1.66 0 3-1.34 3-3s-1.34-3-3-3-3 1.34-3 3c0 .24.04.47.09.7L8.04 9.81C7.5 9.31 6.79 9 6 9c-1.66 0-3 1.34-3 3s1.34 3 3 3c.79 0 1.5-.31 2.04-.81l7.12 4.16c-.05.21-.08.43-.08.65 0 1.61 1.31 2.92 2.92 2.92s2.92-1.31 2.92-2.92-1.31-2.92-2.92-2.92z"/></svg>',
  };

  /** Element with attributes, text and children. Text is always set as text, never as markup. */
  const el = (tag, attrs, ...kids) => {
    const e = doc.createElement(tag);
    if (attrs) {
      for (const k of Object.keys(attrs)) {
        if (k === 'text') {
          e.textContent = attrs[k];
        } else if (k === 'html') {
          e.innerHTML = attrs[k]; // only the constant icons above
        } else if (k === 'on') {
          for (const ev of Object.keys(attrs.on)) e.addEventListener(ev, attrs.on[ev]);
        } else {
          e.setAttribute(k, attrs[k]);
        }
      }
    }
    for (const c of kids) if (c) e.append(c);
    return e;
  };
  const iconBtn = (icon, label, fn, cls) => el('button', { class: 'ib' + (cls ? ' ' + cls : ''), 'aria-label': label, html: icon, on: { click: fn } });

  const hostOf = u => {
    const m = /^[a-z][a-z0-9+.-]*:\/\/([^/?#]*)/i.exec(u);
    return m ? m[1].toLowerCase().replace(/^www\./, '') : '';
  };
  /** The address without the scheme and the closing slash. */
  const shorten = u => u.replace(/^https?:\/\//i, '').replace(/^www\./i, '').replace(/\/$/, '');

  /** The browser's own pages (the app serves them at this exact address). */
  const isOwn = u => /^http:\/\/app\.localhost(?:[/?#]|$)/.test(u);

  const dark = () => S.theme === 'Dark' || (S.theme !== 'Light' && window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);

  // ---------------------------------------------------------------- the page makes room for the bar
  let applied = false;
  const makeRoom = on => {
    if (!root || on === applied) return;
    applied = on;
    if (on) root.style.setProperty('margin-top', HEIGHT + 'px', 'important');
    else root.style.removeProperty('margin-top');
  };

  // ---------------------------------------------------------------- drawing
  const addressText = () => {
    const shown = S.display;
    if (!shown) return el('span', { class: 'txt ph', text: 'Search or type web address' });
    const t = el('span', { class: 'txt' });
    if (/^https?:\/\//i.test(shown)) {
      const short = shorten(shown);
      const h = hostOf(shown);
      const i = short.toLowerCase().indexOf(h);
      if (i === 0) {
        t.append(el('b', { text: h }), el('i', { text: short.slice(h.length) }));
        return t;
      }
      t.textContent = short;
      return t;
    }
    t.textContent = shown;
    return t;
  };

  const draw = () => {
    if (!root) return;
    wrap.className = 't' + (dark() ? ' dark' : '');
    wrap.textContent = '';
    const insecure = /^http:\/\//i.test(S.url) && !isOwn(S.url);
    const secure = /^https:\/\//i.test(S.url);
    const editing = panel === 'editor';

    const bar = el('div', { class: 'bar' });
    if (editing) {
      bar.append(iconBtn(ICON.back, 'Close the address bar', () => setPanel('')));
      const input = el('input', {
        type: 'text', inputmode: 'url', enterkeyhint: 'go', autocomplete: 'off', autocapitalize: 'off', autocorrect: 'off',
        spellcheck: 'false', 'aria-label': 'Search or type web address', placeholder: 'Search or type web address',
      });
      input.value = editorText;
      input.addEventListener('input', () => {
        editorText = input.value;
        drawEditorList();
      });
      input.addEventListener('keydown', e => {
        if (e.key === 'Enter') {
          e.preventDefault();
          go(input.value);
        } else if (e.key === 'Escape') {
          setPanel('');
        }
      });
      editorInput = input;
      bar.append(el('div', { class: 'pill' }, el('span', { html: ICON.search }), input));
      if (editorText) bar.append(iconBtn(ICON.close, 'Clear', () => { editorText = ''; input.value = ''; drawEditorList(); input.focus(); }));
    } else {
      const pill = el('button', { class: 'pill', 'aria-label': 'Address bar', on: { click: () => openEditor() } });
      pill.append(el('span', { html: insecure ? ICON.warn : secure ? ICON.lock : ICON.search }), addressText());
      bar.append(pill);
      bar.append(iconBtn(ICON.reload, S.loading ? 'Stop' : 'Reload', () => (S.loading ? window.stop() : window.location.reload())));
      bar.append(iconBtn('<div class="count"></div>', 'Tabs', () => setPanel(panel === 'tabs' ? '' : 'tabs')));
      bar.append(iconBtn(ICON.more, 'Menu', () => setPanel(panel === 'menu' ? '' : 'menu')));
      const c = bar.querySelector('.count');
      if (c) c.textContent = S.tabs.tabs.length > 99 ? ':D' : String(S.tabs.tabs.length || 1);
    }
    if (S.loading && !editing) bar.append(el('div', { class: 'prog' }));
    wrap.append(bar);

    if (panel === 'editor') {
      editorList = el('div', { class: 'panel' });
      wrap.append(editorList);
      drawEditorList();
    } else if (panel === 'tabs') {
      wrap.append(tabsPanel());
    } else if (panel === 'menu') {
      wrap.append(el('div', { class: 'scrim', on: { click: () => setPanel('') } }), menuPanel());
    }
    if (editing && editorInput) {
      editorInput.focus();
      const n = editorInput.value.length;
      editorInput.setSelectionRange(n, n);
    }
    host.style.setProperty('bottom', panel && panel !== 'menu' ? '0' : 'auto');
    host.style.setProperty('pointer-events', 'auto');
    if (toastText) wrap.append(el('div', { class: 'toast', text: toastText }));
  };

  // ---- the address editor
  let editorText = '';
  let editorInput = null;
  let editorList = null;

  const rowButton = (icon, l1, l2, fn, fillText) => {
    const r = el('div', { class: 'row', role: 'button', tabindex: '0', on: { click: fn } });
    r.append(el('span', { html: icon }));
    const col = el('div', { class: 'col' }, el('div', { class: 'l1', text: l1 }));
    if (l2) col.append(el('div', { class: 'l2', text: l2 }));
    r.append(col);
    if (fillText !== undefined) {
      r.append(el('button', {
        class: 'ib', 'aria-label': 'Put ' + fillText + ' in the address bar', html: ICON.arrow,
        on: { click: e => { e.stopPropagation(); editorText = fillText; draw(); } },
      }));
    }
    return r;
  };

  /** The sites that match what was typed: the address start counts most, then words of the title. */
  const sitesFor = q => {
    const needle = q.trim().toLowerCase();
    if (!needle) return [];
    const scored = [];
    S.pages.forEach((p, i) => {
      const addr = shorten(p.u).toLowerCase();
      const host = hostOf(p.u);
      const title = (p.t || '').toLowerCase();
      let score = 0;
      if (host.startsWith(needle) || addr.startsWith(needle)) score = 100;
      else if (title.startsWith(needle)) score = 70;
      else if (title.split(/[\s\-–|:,]+/).some(w => w.startsWith(needle))) score = 50;
      else if (addr.split('?')[0].split(/[/\-_.]+/).some(w => w.startsWith(needle))) score = 40;
      if (score) scored.push({ p, score: score + (p.b ? 5 : 0), i });
    });
    scored.sort((a, b) => b.score - a.score || a.i - b.i);
    return scored.slice(0, 4).map(x => x.p);
  };

  function drawEditorList() {
    if (!editorList) return;
    editorList.textContent = '';
    const q = editorText.trim();
    if (!q) {
      if (!S.recents.length) {
        editorList.append(el('div', { class: 'empty', text: 'Type a web address or something to search for.' }));
        return;
      }
      for (const r of S.recents) {
        editorList.append(rowButton(ICON.history, r, '', () => go(r, true), r));
      }
      return;
    }
    editorList.append(rowButton(ICON.search, q, '', () => go(q, !looksLikeSite(q)), q));
    for (const p of sitesFor(q)) {
      editorList.append(rowButton(p.b ? ICON.star : ICON.globe, p.t || shorten(p.u), shorten(p.u), () => go(p.u), shorten(p.u)));
    }
  }

  const looksLikeSite = q => /^[a-z][a-z0-9+.-]*:/i.test(q) || (!/\s/.test(q) && q.includes('.') && !q.endsWith('.'));

  const go = (text, asSearch) => {
    const t = String(text || '').trim();
    if (!t) return;
    panel = '';
    send('go', asSearch ? { text: t, search: true } : { text: t });
    draw();
  };

  function openEditor() {
    panel = 'editor';
    editorText = S.display && !/^about:/i.test(S.display) ? S.display : '';
    send('editor');
    draw();
    makeRoom(true);
    if (editorInput) editorInput.select();
  }

  // ---- the tab list
  const tabsPanel = () => {
    const p = el('div', { class: 'panel' });
    const n = S.tabs.tabs.length;
    p.append(el('div', { class: 'head' }, el('span', { text: n === 1 ? '1 tab' : n + ' tabs' })));
    p.append(el('div', { class: 'acts' },
      el('button', { class: 'btn main', text: 'New tab', on: { click: () => { panel = ''; send('newTab'); draw(); } } }),
      el('button', { class: 'btn', text: 'Close all tabs', on: { click: () => { panel = ''; send('closeAll'); draw(); } } }),
    ));
    const grid = el('div', { class: 'grid' });
    for (const t of S.tabs.tabs) {
      const isInternal = isOwn(t.url);
      const name = t.title || (isInternal ? 'New tab' : hostOf(t.url) || t.url);
      const card = el('div', { class: 'card' + (t.id === S.tabs.active ? ' on' : ''), role: 'button', tabindex: '0', on: { click: () => { panel = ''; send('tab', { id: t.id }); draw(); } } });
      card.append(el('div', { class: 'top' },
        el('span', { class: 'ti', text: name }),
        iconBtn(ICON.close, 'Close ' + name, e => { e.stopPropagation(); send('closeTab', { id: t.id }); }),
      ));
      card.append(el('div', { class: 'body', text: isInternal ? '' : shorten(t.url) }));
      grid.append(card);
    }
    p.append(grid);
    return p;
  };

  // ---- the menu
  const menuRow = (icon, label, fn) => el('button', { class: 'row', on: { click: () => { panel = ''; draw(); fn(); } } }, el('span', { html: icon }), el('div', { class: 'col', text: label }));

  const menuPanel = () => {
    const m = el('div', { class: 'menu' });
    m.append(menuRow(ICON.plus, 'New tab', () => send('newTab')));
    const web = /^https?:\/\//i.test(S.url) && !isOwn(S.url);
    if (web) {
      m.append(menuRow(S.bookmarked ? ICON.star : ICON.starOff, S.bookmarked ? 'Remove bookmark' : 'Add bookmark', () => send('toggleBookmark')));
      m.append(menuRow(ICON.share, 'Share', share));
    }
    m.append(el('hr'));
    m.append(menuRow(ICON.star, 'Bookmarks', () => send('openPage', { page: 'bookmarks' })));
    m.append(menuRow(ICON.history, 'History', () => send('openPage', { page: 'history' })));
    m.append(menuRow(ICON.download, 'Downloads', () => send('openPage', { page: 'downloads' })));
    m.append(el('hr'));
    m.append(menuRow(ICON.gear, 'Settings', () => send('openPage', { page: 'settings' })));
    m.append(menuRow(ICON.help, 'Help', () => send('openPage', { page: 'help' })));
    return m;
  };

  const share = () => {
    const data = { title: S.title || '', url: S.url };
    if (navigator.share) {
      navigator.share(data).catch(() => {});
      return;
    }
    // no share sheet in this web view: copy the address instead
    const ta = doc.createElement('textarea');
    ta.value = S.url;
    ta.setAttribute('style', 'position:fixed;opacity:0;top:0;left:0');
    (doc.body || root).append(ta);
    ta.select();
    let ok = false;
    try {
      ok = doc.execCommand('copy');
    } catch (e) {
      ok = false;
    }
    ta.remove();
    toast(ok ? 'Address copied' : 'Could not copy the address');
  };

  // ---------------------------------------------------------------- state
  let toastText = '';
  function toast(msg) {
    toastText = String(msg || '').slice(0, 160);
    draw();
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastText = ''; draw(); }, 2600);
  }

  function setPanel(p) {
    panel = p;
    draw();
  }

  /** The app's answers. */
  const receive = m => {
    if (!m || typeof m !== 'object') return;
    switch (m.type) {
      case 'bar': {
        if (typeof m.url === 'string') S.url = m.url;
        if (typeof m.display === 'string') S.display = m.display;
        if (typeof m.title === 'string') S.title = m.title;
        S.loading = !!m.loading;
        S.bookmarked = !!m.bookmarked;
        if (typeof m.theme === 'string') S.theme = m.theme;
        if (m.tabs && Array.isArray(m.tabs.tabs)) S.tabs = m.tabs;
        // the editor keeps what is being typed
        if (panel === 'editor') {
          const keep = editorText;
          draw();
          editorText = keep;
        } else {
          draw();
        }
        break;
      }
      case 'editor': {
        S.recents = Array.isArray(m.recents) ? m.recents.filter(x => typeof x === 'string').slice(0, 8) : [];
        S.pages = Array.isArray(m.pages)
          ? m.pages.filter(p => p && typeof p.u === 'string').slice(0, 300).map(p => ({ t: String(p.t || ''), u: p.u, b: !!p.b }))
          : [];
        if (m.open && panel !== 'editor') openEditor();
        else drawEditorList();
        break;
      }
      case 'toast':
        toast(m.msg);
        break;
      default:
    }
  };

  Object.defineProperty(window, KEY, { value: receive, enumerable: false, configurable: false, writable: false });

  // ---------------------------------------------------------------- keeping up with the page
  let lastHref = '';
  const reportPage = () => {
    const href = window.location.href;
    if (href === lastHref) return;
    lastHref = href;
    send('page', { url: href });
  };
  const wrapHistory = name => {
    const orig = window.history[name];
    if (typeof orig !== 'function') return;
    window.history[name] = function (...args) {
      const r = orig.apply(this, args);
      setTimeout(reportPage, 0);
      return r;
    };
  };
  wrapHistory('pushState');
  wrapHistory('replaceState');
  window.addEventListener('popstate', reportPage);
  window.addEventListener('hashchange', reportPage);

  const attach = () => {
    root = doc.documentElement;
    if (!root) return;
    if (!host.isConnected) root.append(host);
    makeRoom(!doc.fullscreenElement);
    host.style.setProperty('display', doc.fullscreenElement ? 'none' : 'block');
  };
  const start = () => {
    root = doc.documentElement;
    new MutationObserver(() => {
      if (!host.isConnected) attach();
    }).observe(root, { childList: true });
    attach();
    draw();
    lastHref = window.location.href;
    send('barInit', { url: window.location.href, title: doc.title || '' });
  };
  doc.addEventListener('fullscreenchange', attach);
  doc.addEventListener('webkitfullscreenchange', attach);
  if (window.matchMedia) {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    if (mq.addEventListener) mq.addEventListener('change', draw);
  }
  doc.addEventListener('DOMContentLoaded', () => send('barInit', { url: window.location.href, title: doc.title || '' }));
  if (root) {
    start();
  } else {
    // wait for the page's <html> element
    const wait = new MutationObserver(() => {
      if (doc.documentElement) {
        wait.disconnect();
        start();
      }
    });
    wait.observe(doc, { childList: true });
  }
})();
