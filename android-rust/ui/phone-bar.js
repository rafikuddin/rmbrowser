/* RM Browser for Android (Rust): the address bar, the tab list and the menu.
 *
 * This one script runs in two places.
 *
 *  - In every web page, before the page's own scripts, it draws the toolbar (and does what has to happen inside the page:
 *    Find in page, Listen to this page, Reading mode, Desktop site). A web page shares its JavaScript with this script and
 *    must be taken to be able to read and press everything here. So the app never sends the open tabs, the history, the
 *    bookmarks or the searches here, and accepts only a few harmless commands from here.
 *  - In the panel, a second web view of the app that no web page is ever loaded into (Panel.java; `window.__RM_PANEL` is
 *    set there). The address editor, the tab list, the menu and Translate are drawn there, over the page.
 *
 * Talking to the app from a page: every message carries a secret of this run. Web pages can call window.ipc too, but without
 * the secret the app ignores them.
 *
 * What a web page can still do: draw something over the toolbar or hide it, and press its buttons (Home, the shortcut,
 * opening the panel). A bar drawn inside the page can never be fully safe against the page.
 */
(() => {
  'use strict';
  if (window.top !== window.self) return;
  const PANEL = window.__RM_PANEL === true;
  // In the app the top bar is not drawn into web pages: it is the panel's view, a strip above the page (Panel.java), that
  // grows over the screen when a menu opens. A page's copy of this script then draws only what belongs to the page.
  const NATIVE = window.__RM_NATIVE_BAR === true;
  const TOKEN = '__RM_TOKEN__';
  // Unreplaced (a test page): the tree is open so a test can look inside. In the app it is closed.
  const DEV = TOKEN.indexOf('__RM') === 0;
  const KEY = PANEL ? '__rmBar' : '__rm' + TOKEN.slice(0, 16);
  if (window[KEY]) return;

  const stringify = JSON.stringify.bind(JSON);
  const parse = JSON.parse.bind(JSON);
  const channel = PANEL ? window.rmpanel : window.ipc;
  const ipc = channel && channel.postMessage ? channel.postMessage.bind(channel) : null;
  const doc = document;
  let root = doc.documentElement; // not there yet when the script runs at the very start of a page
  const HEIGHT = 52;
  // ui/reader.js as a function (Reading mode and Listen to this page). The app puts it in; a test page that has none gets
  // null, and then those two rows say they cannot do it.
  const READER = /*__RM_READER__*/ null;
  // ui/i18n.js as a function: the toolbar's words in other languages. Put in by the app, like the reader.
  const I18N = /*__RM_I18N__*/ null;
  const i18n = I18N ? I18N() : null;
  let retranslate = null;

  /** A message for the app. */
  const send = (cmd, extra) => {
    if (!ipc) return;
    let m = '{"cmd":' + stringify(cmd) + ',"tok":' + stringify(TOKEN);
    // Where this page is scrolled to when the person leaves it for another tab (the page is loaded again later and the app
    // scrolls it back).
    if (!PANEL && (cmd === 'openPanel' || cmd === 'newTab')) m += ',"y":' + Math.max(0, Math.round(window.scrollY || window.pageYOffset || 0));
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
    zoom: null, // percent, when the menu has a zoom row for the page
    offerSimple: false, // say when an article has a simplified view
    info: null, // Site controls: what the app says about the site in front
    url: '',
    display: '',
    title: '',
    loading: false,
    bookmarked: false,
    theme: 'System',
    tabs: { active: 0, tabs: [], groups: [] }, // only the panel is told these
    count: 1, // how many tabs of the kind in front are open (all a web page is told)
    open: false, // the panel's view covers the screen (as the top bar it is a strip)
    // what the page said about itself when the menu was opened (used in the panel)
    canBack: false,
    canForward: false,
    reading: false,
    listening: false,
    recents: [],
    pages: [],
    sug: { q: '', list: [] }, // the search engine's suggestions, and what they were asked for
    priv: false, // the tab in front is a private tab
    site: null, // the site the add-ons can be paused on (a web page), else null
    paused: false,
    desktop: false,
    translated: false,
    canDefault: false,
    langs: null, // the list of languages of the Translate panel, once the app has sent it
  };
  let panel = ''; // '', 'editor', 'tabs', 'menu', 'group', 'translate', 'site'
  // Site controls: which part is open, and whether "Delete site data" was pressed once
  let siteOpen = '';
  let siteSure = false;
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
    .bar { transition: transform .2s ease; }
    .bar.bare { background: #ffffff; border-bottom-color: transparent; }
    .t.dark .bar.bare { background: #1b2221; }
    .gap { flex: 1; }
    .away .bar { transform: translateY(-100%); visibility: hidden; transition: transform .2s ease, visibility 0s .2s; }
    @media (prefers-reduced-motion: reduce) { .bar, .away .bar { transition: none; } }
    .pill { flex: 1; min-width: 0; height: 40px; border-radius: 20px; background: var(--soft); display: flex; align-items: center; gap: 6px; padding: 0 12px; text-align: left; }
    .pill svg { width: 18px; height: 18px; color: var(--muted); flex: none; }
    .pill .txt { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 15px; }
    .pill .txt b { font-weight: 600; }
    .pill .txt i { font-style: normal; color: var(--muted); }
    .pill .ph { color: var(--muted); }
    .pill .sitebtn { flex: none; width: 36px; height: 40px; margin-left: -8px; display: grid; place-items: center; }
    .pill .addr { flex: 1; min-width: 0; height: 100%; display: flex; align-items: center; text-align: left; }
    .pill input { flex: 1; min-width: 0; border: 0; outline: 0; background: transparent; font: inherit; font-size: 16px; color: var(--fg); height: 100%; }
    .ib { width: 44px; height: 44px; border-radius: 22px; display: flex; align-items: center; justify-content: center; flex: none; color: var(--fg); }
    .ib:active { background: var(--soft); }
    .count { width: 26px; height: 26px; border: 2px solid currentColor; border-radius: 6px; font-size: 13px; font-weight: 700; display: flex; align-items: center; justify-content: center; }
    .prog { position: absolute; left: 0; bottom: -1px; height: 2px; width: 100%; background: var(--accent); transform-origin: left; animation: go 2.5s ease-out forwards; }
    @keyframes go { from { transform: scaleX(0.05); } to { transform: scaleX(0.9); } }
    .rl { position: relative; }
    .rl span { position: absolute; transition: transform .22s ease, opacity .16s ease; }
    .rl .st { opacity: 0; transform: rotate(-90deg) scale(.5); }
    .rl.busy .st { opacity: 1; transform: none; }
    .rl.busy .re { opacity: 0; transform: rotate(90deg) scale(.5); }
    .rl.spin .re { animation: turn .5s ease; }
    @keyframes turn { to { transform: rotate(360deg); } }
    @media (prefers-reduced-motion: reduce) { .rl span { transition: none; } .rl.spin .re { animation: none; } }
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
    .card .top .fav { width: 16px; height: 16px; object-fit: contain; flex: none; margin-right: 2px; }
    .card .top .ib { width: 36px; height: 36px; }
    .card .body { padding: 6px 12px 14px; font-size: 12px; color: var(--muted); height: 74px; overflow: hidden; word-break: break-all; }
    .menu { position: fixed; top: ${HEIGHT - 6}px; right: 6px; width: 280px; max-width: calc(var(--rm-vw, 100vw) - 12px); max-height: calc(var(--rm-vh, 100vh) - ${HEIGHT + 6}px); overflow-y: auto; -webkit-overflow-scrolling: touch; background: var(--bg); border-radius: 12px; box-shadow: var(--shadow); padding: 6px 0; border: 1px solid var(--line); }
    .menu .row { min-height: 48px; padding-right: 16px; }
    .menu .row .col { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .menu .row.dim .col, .menu .row.dim svg { opacity: .55; }
    .menu hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
    .qrow { display: flex; padding: 0 6px; }
    .qb { flex: 1; height: 48px; display: flex; align-items: center; justify-content: center; border-radius: 24px; color: var(--fg); }
    .qb:active { background: var(--soft); }
    .qb[disabled] { opacity: .38; }
    .chk { width: 20px; height: 20px; border: 2px solid var(--muted); border-radius: 4px; flex: none; display: flex; align-items: center; justify-content: center; }
    .chk svg { width: 16px; height: 16px; color: var(--bg); }
    .chk.on { background: var(--accent); border-color: var(--accent); }
    .fcount { flex: none; font-size: 13px; color: var(--muted); white-space: nowrap; }
    .strip { display: flex; align-items: center; gap: 8px; height: 44px; padding: 0 8px 0 16px; background: var(--card); border-bottom: 1px solid var(--line); font-size: 14px; }
    .strip svg { width: 20px; height: 20px; color: var(--accent); flex: none; }
    .strip .sl { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .sb { border-radius: 16px; padding: 6px 12px; font-size: 14px; color: var(--accent); }
    .sb:active { background: var(--soft); }
    .card.priv { background: #202124; color: #e8eaed; border-color: #3c4043; }
    .card.priv.on { border-color: #8ab4f8; }
    .card.priv .body { color: #9aa0a6; }
    .card.g { border-top: 5px solid var(--gc); }
    .ghead { display: flex; align-items: center; gap: 10px; width: 100%; padding: 10px 16px 0; text-align: left; }
    .ghead .gn { flex: 1; min-width: 0; font-size: 15px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .ghead .gc { font-size: 13px; color: var(--muted); }
    .dot { width: 14px; height: 14px; border-radius: 7px; flex: none; background: var(--gc); }
    .form { padding: 16px; display: flex; flex-direction: column; gap: 14px; }
    .form label { font-size: 13px; color: var(--muted); }
    .form input[type=text] { width: 100%; height: 44px; border: 1px solid var(--line); border-radius: 8px; padding: 0 12px; background: var(--bg); color: var(--fg); font: inherit; outline: none; }
    .form input[type=text]:focus { border-color: var(--accent); }
    .swatches { display: flex; flex-wrap: wrap; gap: 10px; }
    .sw { width: 36px; height: 36px; border-radius: 18px; background: var(--gc); border: 3px solid transparent; display: flex; align-items: center; justify-content: center; }
    .sw.on { border-color: var(--fg); }
    .sw svg { width: 18px; height: 18px; color: #fff; display: none; }
    .sw.on svg { display: block; }
    .note { color: var(--muted); font-size: 13px; padding: 4px 16px 10px; margin: 0; }
    .ok { color: var(--accent); }
    .scrim { position: fixed; inset: ${HEIGHT}px 0 0 0; }
    .scrim.full { inset: 0; background: rgba(0,0,0,.4); }
    .sheet { position: fixed; top: 0; left: 0; right: 0; max-height: calc(var(--rm-vh, 100vh) - 24px); overflow-y: auto; background: var(--bg); color: var(--fg); border-radius: 0 0 20px 20px; box-shadow: var(--shadow); padding-bottom: 8px; }
    .sheet:empty { display: none; }
    .sheet .shead { display: flex; align-items: center; justify-content: center; gap: 10px; padding: 16px 16px 12px; font-size: 17px; }
    .sheet .shead img, .sheet .shead svg { width: 22px; height: 22px; flex: none; }
    .sheet .shead span { display: flex; }
    .sheet .shead .host { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .sheet .row { display: flex; align-items: center; gap: 18px; width: 100%; min-height: 56px; padding: 8px 20px; text-align: left; border-top: 1px solid var(--line); }
    .sheet .row > span { display: flex; flex: none; }
    .sheet .row svg { width: 22px; height: 22px; color: var(--fg); }
    .sheet .row .l1 { font-size: 16px; white-space: normal; }
    .sheet .row .l2 { font-size: 13px; color: var(--muted); white-space: normal; }
    .sheet .say { margin: 0; padding: 0 20px 10px 60px; font-size: 14px; color: var(--muted); }
    .sheet .say.bad { color: #d93025; }
    .sheet .acts { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; padding: 0 20px 12px; }
    .sheet .act { min-height: 40px; padding: 0 16px; border-radius: 20px; border: 1px solid var(--line); color: var(--accent); font-size: 14px; }
    .sheet .act.warn { border-color: #d93025; color: #d93025; }
    .menu .zoomrow .col { flex: 1; }
    .zoomrow .zb { flex: none; width: 36px; height: 36px; border-radius: 18px; border: 1px solid var(--line); font-size: 20px; line-height: 1; display: grid; place-items: center; }
    .zoomrow .zv { flex: none; min-width: 44px; text-align: center; font-size: 14px; }
    .offer { position: fixed; left: 10px; right: 10px; bottom: 16px; display: flex; align-items: center; gap: 10px; min-height: 56px; padding: 4px 4px 4px 16px; background: var(--bg); color: var(--fg); border: 1px solid var(--line); border-radius: 14px; box-shadow: var(--shadow); font-size: 14px; }
    .offer .col { flex: 1; min-width: 0; }
    .offer > span { display: flex; flex: none; }
    .offer svg { width: 22px; height: 22px; color: var(--accent); }
    .offer .obtn { flex: none; color: var(--accent); font-weight: 600; padding: 0 10px; min-height: 44px; }
    .offer .ib svg { color: var(--muted); }
    .toast { position: fixed; left: 50%; bottom: 28px; transform: translateX(-50%); background: #323232; color: #fff; padding: 10px 16px; border-radius: 8px; font-size: 14px; max-width: calc(var(--rm-vw, 100vw) * 0.85); }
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
  if (i18n) {
    const again = i18n.watch(shadow);
    // another language was chosen: say everything again, and read it in that language's direction
    retranslate = () => {
      again();
      wrap.dir = i18n.rtl() ? 'rtl' : 'ltr';
    };
    wrap.dir = i18n.rtl() ? 'rtl' : 'ltr';
  }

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
    tune: '<svg viewBox="0 0 24 24"><path d="M3 6h2.2a3 3 0 0 1 5.6 0H21v2H10.800a3 3 0 0 1-5.600 0H3zM8 8a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM3 16h10.200a3 3 0 0 1 5.600 0H21v2h-2.200a3 3 0 0 1-5.600 0H3zm13 2a1 1 0 1 0 0-2 1 1 0 0 0 0 2z" fill-rule="evenodd"/></svg>',
    cookie: '<svg viewBox="0 0 24 24"><path fill-rule="evenodd" d="M12 2a10 10 0 1 0 10 10 4 4 0 0 1-5-5 4 4 0 0 1-5-5zM7 9.500a1.500 1.500 0 1 0 3 0 1.500 1.500 0 0 0-3 0zm1 6a1.500 1.500 0 1 0 3 0 1.500 1.500 0 0 0-3 0zm6-1a1.500 1.500 0 1 0 3 0 1.500 1.500 0 0 0-3 0z"/></svg>',
    info: '<svg viewBox="0 0 24 24"><path d="M11 7h2v2h-2zm0 4h2v6h-2zm1-9a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 18a8 8 0 1 1 0-16 8 8 0 0 1 0 16z"/></svg>',
    warn: '<svg viewBox="0 0 24 24"><path d="M1 21h22L12 2 1 21zm12-3h-2v-2h2v2zm0-4h-2v-4h2v4z"/></svg>',
    download: '<svg viewBox="0 0 24 24"><path d="M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z"/></svg>',
    help: '<svg viewBox="0 0 24 24"><path d="M11 18h2v-2h-2v2zm1-16C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 18c-4.41 0-8-3.59-8-8s3.59-8 8-8 8 3.59 8 8-3.59 8-8 8zm0-14c-2.21 0-4 1.79-4 4h2c0-1.1.9-2 2-2s2 .9 2 2c0 2-3 1.75-3 5h2c0-2.25 3-2.5 3-5 0-2.21-1.79-4-4-4z"/></svg>',
    gear: '<svg viewBox="0 0 24 24"><path d="M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.5.5 0 0 0 .12-.61l-1.92-3.32a.5.5 0 0 0-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54a.48.48 0 0 0-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96a.48.48 0 0 0-.59.22L2.74 8.87a.47.47 0 0 0 .12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58a.5.5 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6A3.6 3.6 0 1 1 12 8.4a3.6 3.6 0 0 1 0 7.2z"/></svg>',
    plus: '<svg viewBox="0 0 24 24"><path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"/></svg>',
    back: '<svg viewBox="0 0 24 24"><path d="M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z"/></svg>',
    forward: '<svg viewBox="0 0 24 24"><path d="M12 4l-1.41 1.41L16.17 11H4v2h12.17l-5.58 5.59L12 20l8-8z"/></svg>',
    up: '<svg viewBox="0 0 24 24"><path d="M7.41 15.41 12 10.83l4.59 4.58L18 14l-6-6-6 6z"/></svg>',
    down: '<svg viewBox="0 0 24 24"><path d="M7.41 8.59 12 13.17l4.59-4.58L18 10l-6 6-6-6z"/></svg>',
    find: '<svg viewBox="0 0 24 24"><path d="M20 19.59V8l-6-6H6c-1.1 0-1.99.9-1.99 2L4 20c0 1.1.89 2 1.99 2H18c.45 0 .85-.15 1.19-.4l-4.43-4.43c-.8.52-1.74.83-2.76.83-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5c0 1.02-.31 1.96-.83 2.75L20 19.59zM9 13c0 1.66 1.34 3 3 3s3-1.34 3-3-1.34-3-3-3-3 1.34-3 3z"/></svg>',
    translate: '<svg viewBox="0 0 24 24"><path d="M12.87 15.07l-2.54-2.51.03-.03A17.52 17.52 0 0 0 14.07 6H17V4h-7V2H8v2H1v1.99h11.17C11.5 7.92 10.44 9.75 9 11.35 8.07 10.32 7.3 9.19 6.69 8h-2c.73 1.63 1.73 3.17 2.98 4.56l-5.09 5.02L4 19l5-5 3.11 3.11.76-2.04zM18.5 10h-2L12 22h2l1.12-3h4.75L21 22h2l-4.5-12zm-2.62 7l1.62-4.33L19.12 17h-3.24z"/></svg>',
    mic: '<svg viewBox="0 0 24 24"><path d="M12 14c1.66 0 3-1.34 3-3V5c0-1.66-1.34-3-3-3S9 3.34 9 5v6c0 1.66 1.34 3 3 3zm5.3-3c0 3-2.54 5.1-5.3 5.1S6.7 14 6.7 11H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c3.28-.48 6-3.3 6-6.72h-1.7z"/></svg>',
    listen: '<svg viewBox="0 0 24 24"><path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z"/></svg>',
    stop: '<svg viewBox="0 0 24 24"><path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 18c-4.41 0-8-3.59-8-8s3.59-8 8-8 8 3.59 8 8-3.59 8-8 8zm-4-4h8V8H8v8z"/></svg>',
    reader: '<svg viewBox="0 0 24 24"><path d="M13 12h7v1.5h-7zm0-2.5h7V11h-7zm0 5h7V16h-7zM21 4H3c-1.1 0-2 .9-2 2v13c0 1.1.9 2 2 2h18c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2zm0 15h-9V6h9v13z"/></svg>',
    desktop: '<svg viewBox="0 0 24 24"><path d="M21 2H3c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h7v2H8v2h8v-2h-2v-2h7c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm0 14H3V4h18v12z"/></svg>',
    extension: '<svg viewBox="0 0 24 24"><path d="M20.5 11H19V7c0-1.1-.9-2-2-2h-4V3.5C13 2.12 11.88 1 10.5 1S8 2.12 8 3.5V5H4c-1.1 0-1.99.9-1.99 2v3.8H3.5c1.49 0 2.7 1.21 2.7 2.7s-1.21 2.7-2.7 2.7H2V20c0 1.1.9 2 2 2h3.8v-1.5c0-1.49 1.21-2.7 2.7-2.7 1.49 0 2.7 1.21 2.7 2.7V22H17c1.1 0 2-.9 2-2v-4h1.5c1.38 0 2.5-1.12 2.5-2.5S21.88 11 20.5 11z"/></svg>',
    pause: '<svg viewBox="0 0 24 24"><path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z"/></svg>',
    play: '<svg viewBox="0 0 24 24"><path d="M8 5v14l11-7z"/></svg>',
    trash: '<svg viewBox="0 0 24 24"><path d="M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z"/></svg>',
    groups: '<svg viewBox="0 0 24 24"><path d="M13 13v8h8v-8h-8zM3 21h8v-8H3v8zM3 3v8h8V3H3zm13.66-1.31L11 7.34 16.66 13l5.66-5.66-5.66-5.65z"/></svg>',
    house: '<svg viewBox="0 0 24 24"><path d="M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z"/></svg>',
    home: '<svg viewBox="0 0 24 24"><path d="M18 1.01 8 1c-1.1 0-2 .9-2 2v3h2V5h10v14H8v-1H6v3c0 1.1.9 2 2 2h10c1.1 0 2-.9 2-2V3c0-1.1-.9-1.99-2-1.99zM10 15h2V8H5v2h3.59L3 15.59 4.41 17 10 11.41z"/></svg>',
    check: '<svg viewBox="0 0 24 24"><path d="M9 16.17 4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/></svg>',
    incognito: '<svg viewBox="0 0 24 24" fill-rule="evenodd"><path d="M8,3h8l2,6h4v2H2V9h4z M3.9,17a3.6,3.6 0 1,0 7.2,0a3.6,3.6 0 1,0 -7.2,0z M5.7,17a1.8,1.8 0 1,0 3.6,0a1.8,1.8 0 1,0 -3.6,0z M12.9,17a3.6,3.6 0 1,0 7.2,0a3.6,3.6 0 1,0 -7.2,0z M14.7,17a1.8,1.8 0 1,0 3.6,0a1.8,1.8 0 1,0 -3.6,0z M11.1,16h1.8v1.6h-1.8z"/></svg>',
    share: '<svg viewBox="0 0 24 24"><path d="M18 16.08c-.76 0-1.44.3-1.96.77L8.91 12.7c.05-.23.09-.46.09-.7s-.04-.47-.09-.7l7.05-4.11c.54.5 1.25.81 2.04.81 1.66 0 3-1.34 3-3s-1.34-3-3-3-3 1.34-3 3c0 .24.04.47.09.7L8.04 9.81C7.5 9.31 6.79 9 6 9c-1.66 0-3 1.34-3 3s1.34 3 3 3c.79 0 1.5-.31 2.04-.81l7.12 4.16c-.05.21-.08.43-.08.65 0 1.61 1.31 2.92 2.92 2.92s2.92-1.31 2.92-2.92-1.31-2.92-2.92-2.92z"/></svg>',
  };

  /** Element with attributes, text and children. Text is always set as text, never as markup. */
  // The icons are built piece by piece. A site may allow no HTML made from text (YouTube does not, "Trusted Types"):
  // innerHTML threw there, and the whole bar stayed away.
  const drawIcon = text => {
    const out = doc.createDocumentFragment();
    let top = null;
    for (const tag of text.matchAll(/<(svg|path)\b([^>]*?)\/?>/g)) {
      const e = doc.createElementNS('http://www.w3.org/2000/svg', tag[1]);
      for (const a of tag[2].matchAll(/([a-zA-Z-]+)="([^"]*)"/g)) e.setAttribute(a[1], a[2]);
      if (tag[1] === 'svg') {
        top = e;
        out.append(e);
      } else if (top) top.append(e);
    }
    return out;
  };
  const el = (tag, attrs, ...kids) => {
    const e = doc.createElement(tag);
    if (attrs) {
      for (const k of Object.keys(attrs)) {
        if (k === 'text') {
          e.textContent = attrs[k];
        } else if (k === 'html') {
          e.append(drawIcon(attrs[k])); // only the constant icons above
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

  // ---------------------------------------------------------------- Reload, like Chrome
  // The arrow turns once when it is tapped, then is a cross (Stop) for as long as the page is loading. The bar is drawn
  // again while that goes on, so there is one button that is moved into each new bar.
  const TURN = 500;
  let spunAt = 0;
  let spinTimer = 0;
  let loadingSince = 0;
  let loadTimer = 0;
  const arrow = el('span', { class: 're', html: ICON.reload });
  const reload = iconBtn('', 'Reload', () => reloadOrStop(), 'rl');
  reload.append(arrow, el('span', { class: 'st', html: ICON.close }));
  const showReload = () => {
    const t = Date.now() - spunAt;
    const spinning = t < TURN;
    reload.classList.toggle('spin', spinning);
    arrow.style.animationDelay = spinning ? -t + 'ms' : ''; // carries on where it was
    reload.classList.toggle('busy', S.loading && !spinning);
    reload.setAttribute('aria-label', S.loading ? 'Stop' : 'Reload');
    clearTimeout(spinTimer);
    if (spinning) spinTimer = setTimeout(showReload, TURN - t);
  };
  const setLoading = on => {
    if (on === S.loading) return;
    S.loading = on;
    clearTimeout(loadTimer);
    if (!on) return;
    loadingSince = Date.now();
    // a web view that never says the page has finished must not leave the cross there for good
    loadTimer = setTimeout(() => { S.loading = false; draw(); }, 60000);
  };
  // this page is the result of a reload: the new button turns too
  try {
    const nav = window.performance.getEntriesByType('navigation')[0];
    if (nav && nav.type === 'reload') spunAt = Date.now();
  } catch (e) {
    /* an old web view: no turn on the new page */
  }

  const hostOf = u => {
    const m = /^[a-z][a-z0-9+.-]*:\/\/([^/?#]*)/i.exec(u);
    return m ? m[1].toLowerCase().replace(/^www\./, '') : '';
  };
  /** The address without the scheme and the closing slash. */
  const shorten = u => u.replace(/^https?:\/\//i, '').replace(/^www\./i, '').replace(/\/$/, '');

  /** The browser's own pages (the app serves them at this exact address). */
  const isOwn = u => /^http:\/\/app\.localhost(?:[/?#]|$)/.test(u);

  const dark = () => S.priv || S.theme === 'Dark' || (S.theme !== 'Light' && window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);

  // ---------------------------------------------------------------- the page makes room for the bar
  // With "Desktop site" the page is shown zoomed out, and the bar with it: the bar is drawn that much bigger.
  const barScale = () => {
    if (PANEL || !S.desktop || !isWeb()) return 1;
    const wide = window.screen && window.screen.width;
    const k = wide ? window.innerWidth / wide : 1;
    return k > 1.05 ? Math.min(k, 5) : 1;
  };
  // Screen-sized limits: "vw" and "vh" are not divided by the zoom, so they are given to the bar in its own pixels.
  const sizeBar = () => {
    const k = barScale();
    if (k === 1) {
      for (const p of ['zoom', '--rm-vw', '--rm-vh']) host.style.removeProperty(p);
      return;
    }
    host.style.setProperty('zoom', String(k));
    host.style.setProperty('--rm-vw', window.innerWidth / k + 'px');
    host.style.setProperty('--rm-vh', window.innerHeight / k + 'px');
  };
  // Like Chrome, the bar is put away by sliding up and comes back by sliding down.
  let away = false;
  // The site has a header of its own pinned to the top (YouTube): the bar must not lie over it, so it waits to be asked for.
  let pinned = false;
  const roomWanted = () => (NATIVE ? F.on : !doc.fullscreenElement && !pinned); // the app's bar takes no room of the page
  let applied = 0;
  const makeRoom = on => {
    if (PANEL) return;
    const px = on ? Math.round(HEIGHT * barScale()) : 0;
    if (!root || px === applied) return;
    applied = px;
    if (px) root.style.setProperty('margin-top', px + 'px', 'important');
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

  // ---- the toolbar shortcut (Settings, Toolbar shortcut)
  const shortcutButton = () => {
    const web = isWeb();
    const pick = {
      newtab: () => [ICON.plus, 'New tab', () => send('newTab')],
      voice: () => [ICON.mic, 'Voice search', () => send('voice')],
      share: () => web && [ICON.share, 'Share this page', () => send('share')],
      translate: () => web && [ICON.translate, 'Translate', openTranslate],
      // (in the panel, "listening" is the page's, not the panel's own)
      bookmark: () => web && [S.bookmarked ? ICON.star : ICON.starOff, S.bookmarked ? 'Remove bookmark' : 'Add bookmark', () => send('toggleBookmark')],
      listen: () => web && [isListening() ? ICON.stop : ICON.listen, isListening() ? 'Stop listening' : 'Listen to this page',
        () => (PANEL ? inPage(isListening() ? 'listenStop' : 'listen') : L.on ? listenStop() : listenStart())],
    };
    const [icon, label, fn] = (Object.prototype.hasOwnProperty.call(pick, S.shortcut) && pick[S.shortcut]()) || [];
    return fn ? iconBtn(icon, label, () => { panel = ''; fn(); draw(); }, 'sc') : null;
  };

  const draw = () => {
    if (!root) return;
    if (panel || F.on) away = false; // something of the bar's is open
    wrap.className = 't' + (dark() ? ' dark' : '') + (away ? ' away' : '');
    // the menu is drawn again when something on it changes (the zoom row): it stays where it was read to
    const oldMenu = panel === 'menu' && wrap.querySelector('.menu');
    const menuAt = oldMenu ? oldMenu.scrollTop : 0;
    wrap.textContent = '';
    const insecure = /^http:\/\//i.test(S.url) && !isOwn(S.url);
    const secure = /^https:\/\//i.test(S.url);
    const editing = panel === 'editor';
    // the start page has its own search box, so the bar above it has no address box (as in Chrome)
    const bare = NATIVE && PANEL && !editing && /^http:\/\/app\.localhost\/(newtab)?(?:[?#]|$)/.test(S.url);

    const bar = el('div', { class: bare ? 'bar bare' : 'bar' });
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
        askSuggestions();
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
      if (editorText) bar.append(iconBtn(ICON.close, 'Clear', () => { editorText = ''; input.value = ''; drawEditorList(); askSuggestions(); input.focus(); }));
    } else if (F.on) {
      bar.append(iconBtn(ICON.close, 'Close find in page', () => findClose()));
      const input = el('input', {
        type: 'text', enterkeyhint: 'search', autocomplete: 'off', autocapitalize: 'off', autocorrect: 'off',
        spellcheck: 'false', 'aria-label': 'Find in page', placeholder: 'Find in page',
      });
      input.value = F.q;
      input.addEventListener('input', () => {
        F.q = input.value;
        clearTimeout(F.timer);
        F.timer = setTimeout(() => findRun(F.q), 150);
      });
      input.addEventListener('keydown', e => {
        if (e.key === 'Enter') {
          e.preventDefault();
          clearTimeout(F.timer);
          if (F.ran !== F.q) findRun(F.q);
          else findStep(e.shiftKey ? -1 : 1);
        } else if (e.key === 'Escape') {
          findClose();
        }
      });
      F.input = input;
      F.label = el('span', { class: 'fcount', text: findText() });
      bar.append(el('div', { class: 'pill' }, el('span', { html: ICON.search }), input, F.label));
      bar.append(iconBtn(ICON.up, 'Previous match', () => findStep(-1)), iconBtn(ICON.down, 'Next match', () => findStep(1)));
    } else {
      let pill;
      if (isWeb()) {
        // on a web page the picture in front of the address is a button of its own: Site controls, as in Chrome
        // (a tap on the box beside the two buttons opens the address bar too)
        pill = el('div', { class: 'pill', on: { click: e => { if (e.target === pill) openEditor(); } } },
          el('button', { class: 'sitebtn', 'aria-label': 'Site controls', html: S.priv ? ICON.incognito : insecure ? ICON.warn : ICON.tune, on: { click: () => setPanel(panel === 'site' ? '' : 'site') } }),
          el('button', { class: 'addr', 'aria-label': 'Address bar', on: { click: () => openEditor() } }, addressText()));
      } else {
        pill = el('button', { class: 'pill', 'aria-label': 'Address bar', on: { click: () => openEditor() } });
        pill.append(el('span', { html: S.priv ? ICON.incognito : insecure ? ICON.warn : secure ? ICON.lock : ICON.search }), addressText());
      }
      if (S.home) bar.append(iconBtn(ICON.house, 'Home', () => { panel = ''; send('home'); draw(); }));
      if (bare) bar.append(el('div', { class: 'gap' }));
      else {
        bar.append(pill);
        bar.append(reload);
        const extra = shortcutButton();
        if (extra) bar.append(extra);
      }
      const tabsButton = iconBtn('', 'Tabs', () => setPanel(panel === 'tabs' ? '' : 'tabs'));
      tabsButton.append(el('div', { class: 'count' }));
      bar.append(tabsButton);
      bar.append(iconBtn(ICON.more, 'Menu', () => setPanel(panel === 'menu' ? '' : 'menu')));
      const c = bar.querySelector('.count');
      // the number of tabs of the kind in front (private tabs are counted apart)
      const n = PANEL && !NATIVE ? S.tabs.tabs.filter(t => !!t.p === S.priv).length : S.count;
      if (c) c.textContent = n > 99 ? ':D' : String(n || 1);
    }
    if (S.loading && !editing) {
      const prog = el('div', { class: 'prog' });
      prog.style.animationDelay = loadingSince - Date.now() + 'ms'; // not from the start again each time the bar is drawn
      bar.append(prog);
    }
    if (!NATIVE || PANEL || F.on) wrap.append(bar);
    if (reload.parentNode === bar && bar.parentNode) {
      void reload.offsetWidth; // so that the change of picture is seen as a change
      showReload();
    }
    if (L.on && (panel === '' || panel === 'menu') && !editing) wrap.append(listenStrip());

    if (panel === 'editor') {
      editorList = el('div', { class: 'panel' });
      wrap.append(editorList);
      drawEditorList();
    } else if (panel === 'tabs') {
      wrap.append(tabsPanel());
    } else if (panel === 'group') {
      wrap.append(groupPanel());
    } else if (panel === 'translate') {
      wrap.append(translatePanel());
    } else if (panel === 'ask') {
      wrap.append(askClaudePanel());
    } else if (panel === 'site') {
      wrap.append(el('div', { class: 'scrim full', on: { click: () => setPanel('') } }), sitePanel());
    } else if (panel === 'menu') {
      wrap.append(el('div', { class: 'scrim', on: { click: () => setPanel('') } }), menuPanel());
    }
    if (editing && editorInput) {
      editorInput.focus();
      const n = editorInput.value.length;
      editorInput.setSelectionRange(n, n);
    } else if (F.on && F.input) {
      F.input.focus();
      const n = F.input.value.length;
      F.input.setSelectionRange(n, n);
    }
    host.style.setProperty('bottom', panel && panel !== 'menu' ? '0' : 'auto');
    host.style.setProperty('pointer-events', away ? 'none' : 'auto');
    sizeBar();
    makeRoom(roomWanted());
    if (offer && !panel && !F.on) wrap.append(offerNote());
    if (toastText) wrap.append(el('div', { class: 'toast', text: toastText }));
    if (menuAt) { const menu = wrap.querySelector('.menu'); if (menu) menu.scrollTop = menuAt; }
    if (PANEL) closeIfEmpty();
  };

  // ---- the panel
  // Once nothing is open any more the app takes the panel away. A moment later, so that one panel can open another.
  let wasOpen = false;
  const closeIfEmpty = () => {
    if (panel) {
      wasOpen = true;
    } else if (wasOpen) {
      wasOpen = false;
      setTimeout(() => {
        if (panel) return;
        S.open = false;
        send('panelClosed');
      }, 0);
    }
  };
  /** In a page: asks for the panel. What it says about the page decides which rows of the menu work. */
  const askPanel = what => {
    if (F.on) findClose();
    // from the top bar the app fills in whether there is a page to go back or forward to
    send('openPanel', PANEL ? { panel: what, reading: S.reading, listening: S.listening }
      : { panel: what, back: canBack(), forward: canForward(), reading: reading(), listening: L.on });
  };
  /** Is this the top bar, with nothing open? Then whatever opens needs the whole screen first. */
  const docked = () => PANEL && NATIVE && !S.open;
  /** In the panel: something that has to be done by the page itself. */
  const inPage = what => {
    panel = '';
    send('pageDo', { what });
    draw();
  };
  const isListening = () => (PANEL ? S.listening : L.on);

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
        on: { click: e => { e.stopPropagation(); editorText = fillText; draw(); askSuggestions(); } },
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

  /** Tells the app what is in the address bar, once the typing pauses. The app decides whether anything is asked. */
  let askTimer = 0;
  const askSuggestions = () => {
    clearTimeout(askTimer);
    askTimer = setTimeout(() => { if (panel === 'editor') send('typed', { text: editorText }); }, 150);
  };

  /** The suggestions that still belong to what is typed: while an answer is on its way, the last one is narrowed down. */
  const suggestionsFor = q => {
    const now = q.toLowerCase();
    const asked = S.sug.q.toLowerCase();
    if (S.priv || !asked || !now.startsWith(asked)) return [];
    const seen = new Set([now]);
    return S.sug.list.filter(s => {
      const l = s.toLowerCase();
      if (seen.has(l) || (asked !== now && !l.startsWith(now))) return false;
      seen.add(l);
      return true;
    }).slice(0, 6);
  };

  /** What the person typed, saved or opened is theirs: it is never translated. */
  const theirs = e => {
    e.setAttribute('translate', 'no');
    return e;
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
        editorList.append(theirs(rowButton(ICON.history, r, '', () => go(r, true), r)));
      }
      return;
    }
    editorList.append(theirs(rowButton(ICON.search, q, '', () => go(q, !looksLikeSite(q)), q)));
    for (const p of sitesFor(q)) {
      editorList.append(theirs(rowButton(p.b ? ICON.star : ICON.globe, p.t || shorten(p.u), shorten(p.u), () => go(p.u), shorten(p.u))));
    }
    for (const s of suggestionsFor(q)) {
      editorList.append(theirs(rowButton(ICON.search, s, '', () => go(s, true), s)));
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
    if (!PANEL || docked()) {
      askPanel('editor');
      return;
    }
    panel = 'editor';
    S.sug = { q: '', list: [] };
    editorText = S.display && !/^about:/i.test(S.display) ? S.display : '';
    send('editor');
    draw();
    makeRoom(true);
    if (editorInput) editorInput.select();
  }

  // ---- the tab list
  const GCOL = ['#5f6368', '#1a73e8', '#d93025', '#f9ab00', '#1e8e3e', '#d01884', '#9334e6', '#007b83', '#e8710a'];
  const GNAME = ['Grey', 'Blue', 'Red', 'Yellow', 'Green', 'Pink', 'Purple', 'Cyan', 'Orange'];
  const groupById = id => S.tabs.groups.find(g => g.id === id) || null;
  const gcolor = g => GCOL[g && g.color >= 0 && g.color < GCOL.length ? g.color : 0];

  const tabCard = t => {
    const isInternal = isOwn(t.url);
    const name = t.title || (isInternal ? (t.p ? 'New Incognito tab' : 'New tab') : hostOf(t.url) || t.url);
    const g = t.g ? groupById(t.g) : null;
    const attrs = {
      class: 'card' + (t.id === S.tabs.active ? ' on' : '') + (t.p ? ' priv' : '') + (g ? ' g' : ''),
      role: 'button', tabindex: '0',
      on: { click: () => { panel = ''; send('tab', { id: t.id }); draw(); } },
    };
    if (g) attrs.style = '--gc:' + gcolor(g);
    const card = el('div', attrs);
    card.append(el('div', { class: 'top' },
      t.icon ? el('img', { class: 'fav', src: t.icon, alt: '' }) : null,
      el('span', Object.assign({ class: 'ti', text: name }, t.title && !isInternal ? { translate: 'no' } : {})),
      iconBtn(ICON.close, 'Close ' + name, e => { e.stopPropagation(); send('closeTab', { id: t.id }); }),
    ));
    card.append(el('div', { class: 'body', text: isInternal ? '' : shorten(t.url) }));
    return card;
  };

  const groupHead = (g, count) => {
    const b = el('button', { class: 'ghead', 'aria-label': 'Edit group ' + (g.name || 'without a name'), style: '--gc:' + gcolor(g), on: { click: () => openGroupEditor(g) } });
    b.append(el('span', { class: 'dot' }), el('span', Object.assign({ class: 'gn', text: g.name || 'Group without a name' }, g.name ? { translate: 'no' } : {})), el('span', { class: 'gc', text: count === 1 ? '1 tab' : count + ' tabs' }));
    return b;
  };

  const tabsPanel = () => {
    const p = el('div', { class: 'panel' });
    const normal = S.tabs.tabs.filter(t => !t.p);
    const priv = S.tabs.tabs.filter(t => t.p);
    p.append(el('div', { class: 'head' }, el('span', { text: normal.length === 1 ? '1 tab' : normal.length + ' tabs' })));
    p.append(el('div', { class: 'acts' },
      el('button', { class: 'btn main', text: 'New tab', on: { click: () => { panel = ''; send('newTab'); draw(); } } }),
      el('button', { class: 'btn', text: 'New Incognito tab', on: { click: () => { panel = ''; send('newPrivateTab'); draw(); } } }),
    ));
    p.append(el('div', { class: 'acts' },
      el('button', { class: 'btn', text: 'Close all tabs', on: { click: () => { panel = ''; send('closeAll'); draw(); } } }),
    ));
    // the tabs of one group sit side by side in the list: each run of them gets its heading
    let grid = null;
    let run = -1;
    for (const t of normal) {
      const gid = t.g && groupById(t.g) ? t.g : 0;
      if (!grid || gid !== run) {
        run = gid;
        if (gid) p.append(groupHead(groupById(gid), normal.filter(x => x.g === gid).length));
        grid = el('div', { class: 'grid' });
        p.append(grid);
      }
      grid.append(tabCard(t));
    }
    if (priv.length) {
      p.append(el('div', { class: 'head' }, el('span', { text: 'Incognito tabs (' + priv.length + ')' })));
      const pg = el('div', { class: 'grid' });
      for (const t of priv) pg.append(tabCard(t));
      p.append(pg);
    }
    return p;
  };

  // ---- tab groups
  let G = { mode: '', group: 0, name: '', color: 1 }; // mode: 'pick' (choose a group), 'new' or 'edit' (name and colour)

  function openGroupEditor(g) {
    G = g ? { mode: 'edit', group: g.id, name: g.name || '', color: g.color || 0 } : { mode: 'new', group: 0, name: '', color: 1 };
    setPanel('group');
  }

  const groupPanel = () => {
    const p = el('div', { class: 'panel' });
    if (G.mode === 'pick') {
      p.append(el('div', { class: 'head' }, el('span', { text: 'Add tab to group' })));
      for (const g of S.tabs.groups) {
        const n = S.tabs.tabs.filter(t => t.g === g.id).length;
        const r = el('button', { class: 'row', style: '--gc:' + gcolor(g), on: { click: () => { send('groupAdd', { group: g.id }); toast('Tab added to ' + (g.name || 'the group')); setPanel(''); } } });
        r.append(el('span', { class: 'dot' }), el('div', Object.assign({ class: 'col l1', text: g.name || 'Group without a name' }, g.name ? { translate: 'no' } : {})), el('span', { class: 'gc', text: n === 1 ? '1 tab' : n + ' tabs' }));
        p.append(r);
      }
      p.append(el('button', { class: 'row', on: { click: () => openGroupEditor(null) } }, el('span', { html: ICON.plus }), el('div', { class: 'col', text: 'New group' })));
      return p;
    }
    const editing = G.mode === 'edit';
    p.append(el('div', { class: 'head' }, el('span', { text: editing ? 'Edit group' : 'New tab group' })));
    const form = el('div', { class: 'form' });
    const input = el('input', { type: 'text', id: 'gname', maxlength: '30', autocomplete: 'off', placeholder: 'Name (you can leave it empty)', 'aria-label': 'Group name' });
    input.value = G.name;
    input.addEventListener('input', () => { G.name = input.value; });
    form.append(el('label', { for: 'gname', text: 'Name' }), input);
    form.append(el('label', { text: 'Colour' }));
    const sw = el('div', { class: 'swatches', role: 'radiogroup', 'aria-label': 'Colour' });
    const swatches = GCOL.map((c, i) => {
      const b = el('button', { class: 'sw' + (i === G.color ? ' on' : ''), style: '--gc:' + c, role: 'radio', 'aria-label': GNAME[i], 'aria-checked': i === G.color ? 'true' : 'false', html: ICON.check });
      b.addEventListener('click', () => {
        G.color = i;
        swatches.forEach((x, j) => { x.className = 'sw' + (j === i ? ' on' : ''); x.setAttribute('aria-checked', j === i ? 'true' : 'false'); });
      });
      return b;
    });
    swatches.forEach(b => sw.append(b));
    form.append(sw);
    const acts = el('div', { class: 'acts', style: 'padding:0' });
    acts.append(el('button', { class: 'btn main', text: 'Done', on: { click: () => {
      if (editing) {
        send('groupEdit', { group: G.group, name: G.name, color: G.color });
        setPanel('tabs');
      } else {
        send('groupNew', { name: G.name, color: G.color });
        toast('Tab added to a new group');
        setPanel('');
      }
    } } }));
    acts.append(el('button', { class: 'btn', text: 'Cancel', on: { click: () => setPanel(editing ? 'tabs' : '') } }));
    if (editing) acts.append(el('button', { class: 'btn', text: 'Ungroup', on: { click: () => { send('groupUngroup', { group: G.group }); setPanel('tabs'); } } }));
    form.append(acts);
    p.append(form);
    return p;
  };

  /** The menu row for the group: take the tab out, pick a group, or make the first one. */
  const groupRow = () => {
    const t = S.tabs.tabs.find(x => x.id === S.tabs.active);
    if (t && t.g && groupById(t.g)) return menuRow(ICON.groups, 'Remove tab from group', () => send('groupRemove'));
    if (S.tabs.groups.length) return menuRow(ICON.groups, 'Add tab to group', () => { G = { mode: 'pick', group: 0, name: '', color: 1 }; setPanel('group'); });
    return menuRow(ICON.groups, 'Add tab to new group', () => openGroupEditor(null));
  };

  // ---- Translate (the page is opened through Google's translation service: the app makes the address)
  const translatePanel = () => {
    const p = el('div', { class: 'panel' });
    p.append(el('div', { class: 'head' }, el('span', { text: 'Translate this page to' })));
    p.append(el('p', { class: 'note', text: 'The text of the page is sent to Google to be translated. The page stays at its own address.' }));
    if (S.translated) {
      p.append(el('button', { class: 'row', on: { click: () => { panel = ''; send('showOriginal'); draw(); } } }, el('span', { html: ICON.translate }), el('div', { class: 'col', text: 'Show original' })));
    }
    if (!S.langs) {
      p.append(el('div', { class: 'empty', text: 'One moment\u2026' }));
      return p;
    }
    const row = l => el('button', { class: 'row', on: { click: () => { panel = ''; send('translate', { code: l.c }); draw(); } } },
      el('span', { html: l.c === S.langs.target ? ICON.check : '' }), el('div', { class: 'col', text: l.n }));
    if (S.langs.mine.length) {
      p.append(el('div', { class: 'head' }, el('span', { text: 'Your languages' })));
      for (const l of S.langs.mine) p.append(row(l));
    }
    p.append(el('div', { class: 'head' }, el('span', { text: 'All languages' })));
    for (const l of S.langs.all) p.append(row(l));
    return p;
  };

  function openTranslate() {
    if (!PANEL || docked()) {
      askPanel('translate');
      return;
    }
    send('translatePanel');
    setPanel('translate');
  }

  // ---- Ask Claude (a button copies the page's text and opens claude.ai in a new tab)
  const askClaudePanel = () => {
    const p = el('div', { class: 'panel' });
    p.append(el('div', { class: 'head' }, el('span', { text: 'Ask Claude' })));
    p.append(el('p', { class: 'note', text: 'The text is copied and claude.ai opens. Press and hold in its box, paste, then send.' }));
    for (const [kind, name] of [['summarise', 'Summarise this page'], ['question', 'Ask about this page'], ['explain', 'Explain'], ['translate', 'Translate'], ['rewrite', 'Rewrite'], ['open', 'New chat']]) {
      p.append(el('button', { class: 'row', on: { click: () => { panel = ''; send('askClaude', { kind }); draw(); } } }, el('div', { class: 'col', text: name })));
    }
    return p;
  };

  // ---- Find in page
  // The matches are found in the text of the page and painted with the page's highlight list (CSS.highlights), which
  // changes nothing in the page and stays while the cursor is in the box. Without it the match is selected instead.
  const F = { on: false, url: '', q: '', ran: null, ranges: [], i: 0, timer: 0, input: null, label: null, sheet: null };

  const findText = () => (F.ran === null || F.ran === '' ? '' : F.ranges.length ? (F.i + 1) + '/' + F.ranges.length : 'No matches');

  const escapeRe = t => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

  const textNodes = () => {
    const out = [];
    const body = doc.body;
    if (!body || !doc.createTreeWalker) return out;
    const skip = /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|OPTION|TEMPLATE|HEAD|TITLE)$/;
    const w = doc.createTreeWalker(body, 4 /* NodeFilter.SHOW_TEXT */, null);
    let n;
    let seen = 0;
    while ((n = w.nextNode()) && seen < 60000) {
      seen++;
      const v = n.nodeValue;
      const p = n.parentElement;
      if (!v || !p || !v.trim() || skip.test(p.tagName)) continue;
      if (p.closest && p.closest('#__rm_reading_mode')) continue;
      let shown = true;
      try {
        shown = typeof p.checkVisibility === 'function' ? p.checkVisibility() : !!(p.offsetWidth || p.offsetHeight || p.getClientRects().length);
      } catch (e) {
        shown = true;
      }
      if (shown) out.push(n);
    }
    return out;
  };

  const hasHighlights = () => typeof Highlight === 'function' && window.CSS && CSS.highlights && typeof CSSStyleSheet === 'function';

  const findPaint = () => {
    if (hasHighlights()) {
      try {
        if (!F.sheet) {
          F.sheet = new CSSStyleSheet();
          F.sheet.replaceSync('::highlight(rmfind){background-color:#ffe066;color:#000}::highlight(rmfindcur){background-color:#ff9632;color:#000}');
          doc.adoptedStyleSheets = [...doc.adoptedStyleSheets, F.sheet];
        }
        CSS.highlights.delete('rmfind');
        CSS.highlights.delete('rmfindcur');
        if (F.ranges.length) {
          CSS.highlights.set('rmfind', new Highlight(...F.ranges));
          CSS.highlights.set('rmfindcur', new Highlight(F.ranges[F.i]));
        }
        return;
      } catch (e) {
        /* fall through to the selection */
      }
    }
    try {
      const sel = window.getSelection();
      sel.removeAllRanges();
      if (F.ranges.length) sel.addRange(F.ranges[F.i]);
    } catch (e) {
      /* no selection: the scrolling still shows the match */
    }
  };

  const findUnpaint = () => {
    try {
      if (hasHighlights()) {
        CSS.highlights.delete('rmfind');
        CSS.highlights.delete('rmfindcur');
        if (F.sheet) doc.adoptedStyleSheets = doc.adoptedStyleSheets.filter(x => x !== F.sheet);
        F.sheet = null;
      } else if (F.ranges.length) {
        window.getSelection().removeAllRanges();
      }
    } catch (e) {
      /* nothing was painted */
    }
  };

  const findShow = () => {
    const r = F.ranges[F.i];
    if (r) {
      let rect = null;
      try {
        rect = r.getBoundingClientRect();
      } catch (e) {
        rect = null;
      }
      if (rect && (rect.width || rect.height)) {
        const top = HEIGHT * barScale() + 24;
        const bottom = (window.innerHeight || 600) - 80;
        if (rect.top < top || rect.bottom > bottom) window.scrollBy(0, rect.top - (window.innerHeight || 600) / 3);
      } else if (r.startContainer && r.startContainer.parentElement) {
        r.startContainer.parentElement.scrollIntoView({ block: 'center' });
      }
    }
    findPaint();
    if (F.label) F.label.textContent = findText();
  };

  /** Looks for the words again (the first match is shown). */
  function findRun(q) {
    F.ran = q;
    F.ranges = [];
    F.i = 0;
    const needle = q.trim() === '' ? '' : q;
    if (needle) {
      const re = new RegExp(escapeRe(needle), 'gi');
      for (const n of textNodes()) {
        const v = n.nodeValue;
        re.lastIndex = 0;
        let m;
        while ((m = re.exec(v)) && F.ranges.length < 3000) {
          if (m[0].length === 0) {
            re.lastIndex++;
            continue;
          }
          try {
            const r = doc.createRange();
            r.setStart(n, m.index);
            r.setEnd(n, m.index + m[0].length);
            F.ranges.push(r);
          } catch (e) {
            /* the text changed under us: skip it */
          }
        }
        if (F.ranges.length >= 3000) break;
      }
    }
    // start at the first match that is on the screen or below it
    if (F.ranges.length) {
      const k = F.ranges.findIndex(r => {
        try {
          return r.getBoundingClientRect().top >= HEIGHT * barScale();
        } catch (e) {
          return false;
        }
      });
      F.i = k > 0 ? k : 0;
    }
    findShow();
  }

  function findStep(dir) {
    if (!F.ranges.length) {
      if (F.label) F.label.textContent = findText();
      return;
    }
    F.i = (F.i + dir + F.ranges.length) % F.ranges.length;
    findShow();
  }

  function findOpen() {
    F.on = true;
    F.q = '';
    F.ran = null;
    F.ranges = [];
    F.i = 0;
    panel = '';
    draw();
  }

  function findClose() {
    if (!F.on) return;
    F.on = false;
    findUnpaint();
    F.ranges = [];
    F.ran = null;
    F.q = '';
    if (NATIVE && !PANEL) send('findDone'); // the top bar comes back
    draw();
  }

  // ---- Reading mode and Listen to this page (ui/reader.js)
  const readerRun = mode => {
    if (typeof READER !== 'function') return 'none';
    try {
      return READER(mode, dark(), NATIVE ? 0 : Math.round(HEIGHT * barScale())); // the app's bar is above the page
    } catch (e) {
      return 'none';
    }
  };
  const reading = () => !!doc.getElementById('__rm_reading_mode');

  /** The bar goes back on top of anything the page or the reading view added after it. */
  const onTop = () => {
    if (root && host.nextSibling) root.append(host);
  };

  const toggleReading = () => {
    const r = readerRun('show');
    if (r === 'on') {
      onTop();
    } else if (r === 'none') {
      toast('There is no article on this page to show in Reading mode.');
    }
    draw();
  };

  /** Cuts the text into pieces for the voice: each at most `max` characters, at a line end or a sentence end where it can. */
  const chunks = (text, max) => {
    const out = [];
    if (typeof text !== 'string' || max < 20) return out;
    const t = text.length > 200000 ? text.slice(0, 200000) : text;
    const pieces = [];
    const cutPoint = s => {
      let best = -1;
      for (let i = max - 1; i >= Math.floor(max / 2); i--) {
        if ('.!?\u3002\u0964\u06d4\uff01\uff1f'.indexOf(s[i]) >= 0) {
          best = i + 1;
          break;
        }
      }
      if (best < 0) {
        for (let i = max - 1; i >= Math.floor(max / 2); i--) {
          if (/\s/.test(s[i])) {
            best = i;
            break;
          }
        }
      }
      if (best < 0) {
        best = max;
        const c = s.charCodeAt(best - 1);
        if (c >= 0xd800 && c <= 0xdbff) best--;
      }
      return Math.max(1, best);
    };
    for (const line of t.split(/\r?\n/)) {
      let s = line.trim();
      while (s.length > max) {
        const cut = cutPoint(s);
        const head = s.slice(0, cut).trim();
        if (head) pieces.push(head);
        s = s.slice(cut).trim();
      }
      if (s) pieces.push(s);
    }
    let cur = '';
    for (const p of pieces) {
      if (cur && cur.length + 1 + p.length > max) {
        out.push(cur);
        cur = '';
      }
      cur = cur ? cur + '\n' + p : p;
    }
    if (cur) out.push(cur);
    return out;
  };

  /** A page's lang ("en", "en_US", "pt-BR") as a language tag, or "" when it is not one the voice could use. */
  const speechTag = lang => {
    const t = String(lang || '').trim().replace(/_/g, '-');
    return /^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8}){0,3}$/.test(t) ? t : '';
  };

  // The web view has no voice of its own (no speechSynthesis): the app says the pieces with the phone's text-to-speech.
  // A new number for every piece, so that the end of one that was stopped is not taken for the end of the one after it.
  const L = { on: false, paused: false, parts: [], i: 0, gen: Math.floor(Math.random() * 1e9), lang: '' };

  function listenStop() {
    const was = L.on;
    L.on = false;
    L.paused = false;
    L.gen++;
    if (was) {
      send('speakStop');
      draw();
    }
  }

  function speakPart() {
    send('speak', { id: ++L.gen, text: L.parts[L.i], lang: speechTag(L.lang) });
  }

  /** The app says how a piece went. */
  function spoken(m) {
    if (m.id !== L.gen || !L.on || L.paused) return;
    if (m.result === 'done') {
      L.i++;
      if (L.i >= L.parts.length) listenStop();
      else speakPart();
      return;
    }
    listenStop();
    toast(m.result === 'novoice'
      ? 'The phone has no voice for this language. Add one in the phone\u2019s Text-to-speech settings.'
      : 'The phone could not read this page aloud.');
  }

  function listenStart() {
    let o = null;
    try {
      const r = readerRun('text');
      o = typeof r === 'string' ? parse(r) : null;
    } catch (e) {
      o = null;
    }
    const text = o && typeof o.text === 'string' ? o.text.trim() : '';
    if (!text) {
      toast('There is nothing on this page to read aloud.');
      return;
    }
    L.on = true;
    L.paused = false;
    send('listened');
    L.parts = chunks(text, 600); // short pieces: Resume starts again at the piece it stopped in
    L.i = 0;
    L.lang = o.lang || '';
    draw();
    speakPart();
  }

  function listenPause() {
    if (!L.on) return;
    if (L.paused) {
      L.paused = false;
      speakPart(); // starts the piece it stopped in again
    } else {
      L.paused = true;
      L.gen++;
      send('speakStop');
    }
    draw();
  }

  const listenStrip = () => el('div', { class: 'strip' },
    el('span', { html: ICON.listen }),
    el('span', { class: 'sl', text: L.paused ? 'Paused' : 'Listening to this page' }),
    el('button', { class: 'sb', text: L.paused ? 'Resume' : 'Pause', on: { click: listenPause } }),
    el('button', { class: 'sb', text: 'Stop', on: { click: listenStop } }),
  );

  // ---- Desktop site
  // The app has told the web view to ask for the computer version of sites (see Bridge.java). What this does: the page is
  // laid out 1024 pixels wide, as a computer would, and the scripts of the page are told they run on a computer.
  const desktopAgent = ua => String(ua || '').replace(/\(Linux; Android[^)]*\)/, '(X11; Linux x86_64)').replace(' Mobile Safari', ' Safari');
  let deskTold = false;
  const applyDesktop = () => {
    if (PANEL || !S.desktop || !isWeb()) return;
    try {
      let m = doc.querySelector('meta[name=viewport]');
      if (!m) {
        m = doc.createElement('meta');
        m.name = 'viewport';
        (doc.head || root).appendChild(m);
      }
      const wide = window.screen && window.screen.width;
      const want = 'width=1024' + (wide && wide < 1024 ? ', initial-scale=' + (wide / 1024).toFixed(3) : '');
      if (m.getAttribute('content') !== want) m.setAttribute('content', want);
    } catch (e) {
      /* the page has no place for it yet: it is tried again when the page has loaded */
    }
    if (deskTold) return;
    deskTold = true;
    const ua = desktopAgent(navigator.userAgent);
    const fake = (name, value) => {
      try {
        Object.defineProperty(navigator, name, { get: () => value, configurable: true });
      } catch (e) {
        /* this web view does not let it be changed */
      }
    };
    fake('userAgent', ua);
    fake('appVersion', ua.replace(/^Mozilla\//, ''));
    fake('platform', 'Linux x86_64');
    fake('maxTouchPoints', 0);
    fake('userAgentData', undefined);
  };

  // ---- the menu
  /** Zoom of this site (Settings, Accessibility, "Show zoom option in main menu"). The menu stays open. */
  const zoomRow = () => {
    if (S.zoom === null) return null;
    const step = (by, label, sign) => el('button', { class: 'zb', 'aria-label': label, text: sign, on: { click: () => send('zoomSite', { step: by }) } });
    return el('div', { class: 'row zoomrow' }, el('span', { html: ICON.search }), el('div', { class: 'col', text: 'Zoom' }),
      step(-1, 'Zoom out', '\u2212'), el('span', { class: 'zv', text: S.zoom + '%', translate: 'no' }), step(1, 'Zoom in', '+'));
  };
  const menuRow = (icon, label, fn, cls) => el('button', { class: 'row' + (cls ? ' ' + cls : ''), role: 'menuitem', on: { click: () => { panel = ''; draw(); fn(); } } }, el('span', { html: icon }), el('div', { class: 'col', text: label }));

  const isWeb = () => /^https?:\/\//i.test(S.url) && !isOwn(S.url);

  const canBack = () => {
    try {
      if (window.navigation && typeof window.navigation.canGoBack === 'boolean') return window.navigation.canGoBack;
    } catch (e) {
      /* fall through */
    }
    return window.history.length > 1;
  };
  const canForward = () => {
    try {
      if (window.navigation && typeof window.navigation.canGoForward === 'boolean') return window.navigation.canGoForward;
    } catch (e) {
      /* fall through */
    }
    return true;
  };
  const reloadOrStop = () => {
    if (PANEL) {
      inPage('reload');
      return;
    }
    if (S.loading) {
      window.stop();
      setLoading(false);
      draw();
      return;
    }
    spunAt = Date.now();
    reload.classList.remove('spin');
    void reload.offsetWidth; // a second tap starts the turn again
    showReload();
    window.location.reload();
  };

  const menuPanel = () => {
    const m = el('div', { class: 'menu', role: 'menu' });
    const web = isWeb();
    const quick = (icon, label, enabled, fn) => {
      const a = { class: 'qb', 'aria-label': label, html: icon, on: { click: () => { panel = ''; draw(); fn(); } } };
      if (!enabled) a.disabled = '';
      return el('button', a);
    };
    m.append(el('div', { class: 'qrow' },
      quick(ICON.back, 'Back', PANEL ? S.canBack : canBack(), () => (PANEL ? inPage('back') : window.history.back())),
      quick(ICON.forward, 'Forward', PANEL ? S.canForward : canForward(), () => (PANEL ? inPage('forward') : window.history.forward())),
      quick(S.bookmarked ? ICON.star : ICON.starOff, S.bookmarked ? 'Remove bookmark' : 'Add bookmark', web, () => send('toggleBookmark')),
      quick(S.loading ? ICON.close : ICON.reload, S.loading ? 'Stop loading' : 'Reload', true, reloadOrStop),
    ));
    const section = (...rows) => {
      const r = rows.filter(Boolean);
      if (!r.length) return;
      m.append(el('hr'));
      for (const x of r) m.append(x);
    };
    section(
      menuRow(ICON.house, 'Home', () => send('home')),
      menuRow(ICON.plus, 'New tab', () => send('newTab')),
      menuRow(ICON.incognito, 'New Incognito tab', () => send('newPrivateTab')),
      S.priv ? null : groupRow(),
    );
    section(
      menuRow(ICON.history, 'History', () => send('openPage', { page: 'history' })),
      menuRow(ICON.star, 'Bookmarks', () => send('openPage', { page: 'bookmarks' })),
      menuRow(ICON.download, 'Downloads', () => send('openPage', { page: 'downloads' })),
      web ? menuRow(ICON.tune, 'Site controls', () => setPanel('site')) : null,
    );
    if (web) {
      const desk = menuRow(ICON.desktop, 'Desktop site', () => send('toggleDesktop'));
      desk.append(el('span', { class: 'chk' + (S.desktop ? ' on' : ''), html: S.desktop ? ICON.check : '', role: 'checkbox', 'aria-checked': S.desktop ? 'true' : 'false' }));
      section(
        menuRow(ICON.share, 'Share\u2026', () => send('share')),
        menuRow(ICON.find, 'Find in page', () => inPage('find')),
        S.translated ? menuRow(ICON.translate, 'Show original', () => send('showOriginal')) : menuRow(ICON.translate, 'Translate\u2026', openTranslate),
        isListening() ? menuRow(ICON.stop, 'Stop listening', () => inPage('listenStop')) : menuRow(ICON.listen, 'Listen to this page', () => inPage('listen')),
        menuRow(ICON.reader, S.reading ? 'Exit Reading mode' : 'Show Reading mode', () => inPage('reading')),
        menuRow(ICON.share, 'Ask Claude', () => setPanel('ask')),
        menuRow(ICON.home, 'Add to Home screen', () => toast('Adding to the home screen is not in the Rust version yet.'), 'dim'),
        desk,
        zoomRow(),
      );
    }
    section(
      menuRow(ICON.extension, 'Extensions', () => send('openPage', { page: 'settings#extensions' })),
      S.site ? menuRow(S.paused ? ICON.play : ICON.pause, S.paused ? 'Turn add-ons back on for ' + S.site : 'Pause add-ons on ' + S.site, () => send('toggleSite')) : null,
    );
    section(
      menuRow(ICON.trash, 'Delete browsing data', () => send('openPage', { page: 'settings#privacy' })),
      menuRow(ICON.gear, 'Settings', () => send('openPage', { page: 'settings' })),
      S.canDefault ? menuRow(ICON.help, 'Make RM Browser default', () => send('makeDefault')) : null,
      menuRow(ICON.help, 'Help and About', () => send('openPage', { page: 'help' })),
    );
    // the first line of the menu is the round buttons, which need no line above them
    return m;
  };

  // ---- Site controls: a sheet at the top, about the site in front
  const CONNECTION = {
    secure: ['Connection is secure', 'This page was loaded over HTTPS, so what you send to it, such as passwords, is encrypted on the way. That does not say who runs the site.'],
    insecure: ['Connection is not secure', 'This page uses HTTP. Don\u2019t type passwords or card numbers here: others on the network could read them.'],
  };
  const lastVisit = days => (days === 0 ? 'Last visited today' : days === 1 ? 'Last visited yesterday' : 'Last visited ' + days + ' days ago');

  const sitePanel = () => {
    const sheet = el('div', { class: 'sheet', role: 'dialog', 'aria-label': 'Site controls' });
    const i = S.info;
    if (!i || i.url !== S.url) return sheet; // the app's answer is on its way
    const head = el('div', { class: 'shead' });
    if (/^data:image\//.test(i.icon)) head.append(el('img', { src: i.icon, alt: '' }));
    else head.append(el('span', { html: ICON.globe }));
    head.append(el('span', { class: 'host', text: i.host, translate: 'no' }));
    sheet.append(head);
    const row = (icon, label, fn, more) => {
      const col = el('div', { class: 'col' }, el('div', { class: 'l1', text: label }));
      if (more) col.append(el('div', { class: 'l2', text: more }));
      const b = el('button', { class: 'row', on: { click: fn } }, el('span', { html: icon }), col);
      sheet.append(b);
      return b;
    };
    const unfold = part => () => { siteOpen = siteOpen === part ? '' : part; siteSure = false; draw(); };
    const [title, about] = CONNECTION[i.secure ? 'secure' : 'insecure'];
    row(i.secure ? ICON.lock : ICON.warn, title, unfold('conn')).setAttribute('aria-expanded', String(siteOpen === 'conn'));
    if (siteOpen === 'conn') sheet.append(el('p', { class: 'say' + (i.secure ? '' : ' bad'), text: about }));
    row(ICON.cookie, 'Cookies and site data', unfold('cookies')).setAttribute('aria-expanded', String(siteOpen === 'cookies'));
    if (siteOpen === 'cookies') {
      if (typeof i.cookies === 'number') sheet.append(el('p', { class: 'say', text: 'Cookies on this site: ' + i.cookies }));
      sheet.append(el('p', { class: 'say', text: siteSure ? 'This signs you out of the site and removes what it saved on this phone.' : 'Sites use cookies and saved data to keep you signed in and to remember your choices.' }));
      const acts = el('div', { class: 'acts' });
      if (siteSure) {
        acts.append(el('button', { class: 'act', text: 'Cancel', on: { click: () => { siteSure = false; draw(); } } }));
        acts.append(el('button', { class: 'act warn', text: 'Delete and sign out', on: { click: () => { panel = ''; send('siteClear'); draw(); } } }));
      } else {
        acts.append(el('button', { class: 'act', text: 'Delete site data', on: { click: () => { siteSure = true; draw(); } } }));
      }
      sheet.append(acts);
    }
    const page = name => () => { panel = ''; send('openPage', { page: name }); draw(); };
    row(ICON.gear, 'Site settings', page('settings#sites'));
    if (typeof i.visited === 'number') row(ICON.history, lastVisit(i.visited), page('history#' + encodeURIComponent(i.host.replace(/:\d+$/, ''))));
    row(ICON.info, 'About this page', () => { panel = ''; send('siteAbout'); draw(); }, 'Search for its source and topic');
    return sheet;
  };

  // ---- "Simplified view for web pages": a note at the bottom when the page in front is an article
  let offer = false;
  let offerFor = '';
  let offerTimer = 0;
  const lookForArticle = () => {
    const url = window.location.href;
    if (offerFor === url) return;
    clearTimeout(offerTimer);
    offerTimer = setTimeout(() => {
      if (!S.offerSimple || window.location.href !== url || reading()) return;
      offerFor = url; // said once for a page
      const words = readerRun('text');
      if (typeof words !== 'string' || words === 'none') return;
      offer = true;
      onTop();
      draw();
    }, 1200); // a page is still filling itself in for a moment after it has loaded
  };
  const offerNote = () => el('div', { class: 'offer', role: 'status' },
    el('span', { html: ICON.reader }),
    el('div', { class: 'col', text: 'This page has a simplified view' }),
    el('button', { class: 'obtn', text: 'Show', on: { click: () => { offer = false; toggleReading(); draw(); } } }),
    el('button', { class: 'ib', 'aria-label': 'Close', html: ICON.close, on: { click: () => { offer = false; draw(); } } }));

  /** "Delete site data", the part only the page itself can do: what it has stored, then it is loaded again. */
  const clearSite = () => {
    const jobs = [];
    const attempt = fn => { try { const p = fn(); if (p) jobs.push(p.catch(() => {})); } catch (e) { /* the page has none, or may not */ } };
    attempt(() => { window.localStorage.clear(); });
    attempt(() => { window.sessionStorage.clear(); });
    attempt(() => window.indexedDB.databases().then(list => Promise.all(list.map(d => new Promise(done => {
      const q = window.indexedDB.deleteDatabase(d.name);
      q.onsuccess = q.onerror = q.onblocked = done;
    })))));
    attempt(() => window.caches.keys().then(keys => Promise.all(keys.map(k => window.caches.delete(k)))));
    attempt(() => window.navigator.serviceWorker.getRegistrations().then(list => Promise.all(list.map(r => r.unregister()))));
    const again = () => window.location.reload();
    Promise.race([Promise.all(jobs), new Promise(done => setTimeout(done, 1500))]).then(again, again);
  };

  // ---------------------------------------------------------------- state
  let toastText = '';
  function toast(msg) {
    if (PANEL) {
      send('panelToast', { msg: String(msg || '') }); // the page shows it: the panel is usually gone by then
      return;
    }
    toastText = String(msg || '').slice(0, 160);
    draw();
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => { toastText = ''; draw(); }, 2600);
  }

  function setPanel(p) {
    if (p && (!PANEL || docked())) {
      askPanel(p);
      return;
    }
    if (p && F.on) findClose();
    if (p === 'site') {
      siteOpen = '';
      siteSure = false;
      S.info = null;
      send('siteInfo');
    }
    panel = p;
    if (p) onTop(); // a reading view or the page may have added something after the bar
    draw();
  }

  /** The app's answers. */
  const receive = m => {
    if (!m || typeof m !== 'object') return;
    switch (m.type) {
      case 'bar': {
        if (i18n && typeof m.uiLang === 'string' && i18n.use(m.uiLang) && retranslate) retranslate();
        if (typeof m.url === 'string') S.url = m.url;
        if (typeof m.display === 'string') S.display = m.display;
        if (typeof m.title === 'string') S.title = m.title;
        setLoading(!!m.loading);
        S.bookmarked = !!m.bookmarked;
        if (typeof m.theme === 'string') S.theme = m.theme;
        S.priv = !!m.private;
        S.home = !!m.home; // the Home button of the toolbar (Settings, Appearance)
        S.shortcut = typeof m.shortcut === 'string' ? m.shortcut : '';
        S.site = typeof m.site === 'string' ? m.site : null;
        S.paused = !!m.paused;
        S.desktop = !!m.desktop;
        S.translated = !!m.translated;
        S.canDefault = !!m.canDefault;
        S.zoom = typeof m.zoom === 'number' ? m.zoom : null;
        S.offerSimple = !!m.offerSimple;
        if (!S.offerSimple || (F.url && F.url !== S.url)) offer = false;
        if (!PANEL && S.offerSimple && !m.loading) lookForArticle();
        S.count = typeof m.count === 'number' ? m.count : 1;
        if (PANEL && m.tabs && Array.isArray(m.tabs.tabs)) {
          S.tabs = { active: m.tabs.active, tabs: m.tabs.tabs, groups: Array.isArray(m.tabs.groups) ? m.tabs.groups : [] };
        }
        // another page: what was being looked for is not on it
        if (F.on && F.url && F.url !== S.url) findClose();
        F.url = S.url;
        applyDesktop();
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
      case 'suggest': {
        S.sug = {
          q: typeof m.q === 'string' ? m.q : '',
          list: Array.isArray(m.list) ? m.list.filter(x => typeof x === 'string' && x).slice(0, 8) : [],
        };
        if (panel === 'editor') drawEditorList();
        break;
      }
      case 'langs': {
        const list = a => (Array.isArray(a) ? a.filter(x => x && typeof x.c === 'string' && typeof x.n === 'string').slice(0, 200).map(x => ({ c: x.c, n: x.n })) : []);
        S.langs = { target: typeof m.target === 'string' ? m.target : '', mine: list(m.mine), all: list(m.all) };
        if (panel === 'translate') draw();
        break;
      }
      case 'open': // the panel: show what the person asked for
        if (!PANEL) break;
        S.open = true;
        S.canBack = !!m.back;
        S.canForward = !!m.forward;
        S.reading = !!m.reading;
        S.listening = !!m.listening;
        if (m.panel === 'editor') openEditor();
        else if (m.panel === 'translate') openTranslate();
        else if (m.panel === 'tabs' || m.panel === 'menu' || m.panel === 'site') setPanel(m.panel);
        break;
      case 'site': // what Site controls says
        if (!PANEL || typeof m.url !== 'string') break;
        S.info = {
          url: m.url, host: String(m.host || ''), secure: !!m.secure, icon: typeof m.icon === 'string' ? m.icon : '',
          visited: typeof m.visited === 'number' ? m.visited : null, cookies: null,
        };
        if (panel === 'site') draw();
        break;
      case 'siteCookies':
        if (!PANEL || !S.info) break;
        S.info.cookies = Number(m.n) || 0;
        if (panel === 'site') draw();
        break;
      case 'reset': // the panel was taken away
        if (!PANEL) break;
        S.open = false;
        wasOpen = false;
        panel = '';
        draw();
        break;
      case 'do': // the page: something chosen in the panel
        if (PANEL) break;
        if (m.what === 'back') window.history.back();
        else if (m.what === 'forward') window.history.forward();
        else if (m.what === 'reload') reloadOrStop();
        else if (m.what === 'find') findOpen();
        else if (m.what === 'listen') listenStart();
        else if (m.what === 'listenStop') listenStop();
        else if (m.what === 'reading') toggleReading();
        else if (m.what === 'clearSite') clearSite();
        break;
      case 'spoken':
        spoken(m);
        break;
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
  if (!PANEL) {
    wrapHistory('pushState');
    wrapHistory('replaceState');
    window.addEventListener('popstate', reportPage);
    window.addEventListener('hashchange', reportPage);
  }

  const attach = () => {
    root = doc.documentElement;
    if (!root) return;
    if (!host.isConnected) root.append(host);
    makeRoom(roomWanted());
    host.style.setProperty('display', doc.fullscreenElement ? 'none' : 'block');
  };
  // ---------------------------------------------------------------- sliding the bar away and back
  const setAway = on => {
    if (on === away || panel || F.on) return;
    away = on;
    wrap.classList.toggle('away', on);
    host.style.setProperty('pointer-events', on ? 'none' : 'auto');
  };
  // The finger is followed, not the page's position: some sites scroll a box of their own, and some (short videos) do
  // not scroll at all.
  let from = null;
  let touched = false;
  const watchSlides = () => {
    const how = { capture: true, passive: true };
    const begin = e => {
      touched = true;
      const t = e.touches.length === 1 && e.target !== host ? e.touches[0] : null;
      from = t ? { x: t.clientX, y: t.clientY } : null;
    };
    window.addEventListener('touchstart', begin, how);
    window.addEventListener('touchmove', e => {
      if (!from || e.touches.length !== 1) {
        from = null; // two fingers: the page is being zoomed
        return;
      }
      const t = e.touches[0];
      const down = t.clientY - from.y;
      if (Math.abs(down) < 40 * barScale() || Math.abs(down) < 1.5 * Math.abs(t.clientX - from.x)) return;
      setAway(down < 0);
      from = { x: t.clientX, y: t.clientY };
    }, how);
  };
  /** Is there a header that stays at the top of the screen? */
  const hasPinnedHeader = () => {
    if (!doc.elementsFromPoint) return false;
    for (const e of doc.elementsFromPoint(window.innerWidth / 2, 8)) {
      if (e === host) continue;
      for (let n = e; n && n !== root && n !== doc.body; n = n.parentElement) {
        if (window.getComputedStyle(n).position !== 'fixed') continue;
        const r = n.getBoundingClientRect();
        if (r.top <= 1 && r.height > 20 && r.height < window.innerHeight / 3 && r.width > window.innerWidth * 0.8) return true;
      }
    }
    return false;
  };
  const lookForHeader = () => {
    if (pinned || isOwn(window.location.href) || !hasPinnedHeader()) return;
    pinned = true;
    makeRoom(roomWanted());
    if (!touched) setAway(true);
  };
  const watchForHeader = () => {
    // such a header is often put there by a script, a little after the page
    for (const ms of [300, 1200, 3000]) setTimeout(lookForHeader, ms);
    window.addEventListener('load', lookForHeader);
  };

  const start = () => {
    root = doc.documentElement;
    new MutationObserver(() => {
      if (!host.isConnected) attach();
    }).observe(root, { childList: true });
    attach();
    draw();
    if (!PANEL && !NATIVE) {
      watchSlides();
      watchForHeader();
    }
    lastHref = window.location.href;
    if (!PANEL) send('barInit', { url: window.location.href, title: doc.title || '' });
  };
  window.addEventListener('pagehide', () => {
    if (L.on) send('speakStop');
  });
  window.addEventListener('load', applyDesktop);
  // the page was laid out wider (or the phone turned): the bar is sized again
  let seenWidth = 0;
  window.addEventListener('resize', () => {
    if (!S.desktop) return;
    sizeBar(); // the height alone changes when the keyboard comes and goes
    if (window.innerWidth === seenWidth) return;
    seenWidth = window.innerWidth;
    draw();
  });
  doc.addEventListener('DOMContentLoaded', applyDesktop);
  doc.addEventListener('fullscreenchange', attach);
  doc.addEventListener('webkitfullscreenchange', attach);
  if (window.matchMedia) {
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    if (mq.addEventListener) mq.addEventListener('change', draw);
  }
  doc.addEventListener('DOMContentLoaded', () => { if (!PANEL) send('barInit', { url: window.location.href, title: doc.title || '' }); });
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
