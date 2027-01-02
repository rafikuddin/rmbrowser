// RM Browser add-ons. This runs at the start of every web page (never on the browser's own pages).
// The browser sets two things before it: window.__RM_CFG (which add-ons are on) and window.__RM_LIST (ui/blocklist.txt).
//   ads      Ad blocker              trk      Tracker blocker        pop      Pop-up blocker
//   cookies  Hide cookie pop-ups     dark     Dark pages             off      sites where every add-on is paused
// Each part is wrapped so that one failing part cannot stop the others, and none of them may break the page.
// The phone app written in Rust sets live:true in the settings. Its web view takes one start-up script that can never be
// changed, so in that mode every part is installed and every switch is read each time it is used. The app sends the
// current switches with window.__rmCfg({...}) whenever a page starts and whenever a setting changes.
(function () {
  'use strict';
  var W = window, D = document, L = W.location;
  if (W.__rmAddons) return;
  if (L.protocol !== 'http:' && L.protocol !== 'https:') return;
  var host = String(L.hostname || '').toLowerCase();
  // The browser's own pages (app.localhost on Windows) are never touched.
  if (/^(app|rmpdf)\.localhost$/.test(host) || /\.app\.localhost$/.test(host)) return;
  W.__rmAddons = 1;
  var C = W.__RM_CFG || {};
  var LIVE = C.live === true;

  function endsWith(s, t) { return s.length >= t.length && s.lastIndexOf(t) === s.length - t.length; }

  // Sites where the add-ons are paused.
  function paused() {
    var off = C.off || [];
    for (var oi = 0; oi < off.length; oi++) {
      var o = String(off[oi]).toLowerCase();
      if (host === o || endsWith(host, '.' + o)) return true;
    }
    return false;
  }
  // Do nothing at all there (in live mode the switches are read again each time, so the page can be un-paused).
  if (!LIVE && paused()) return;
  // Whether a part is switched on right now.
  function on(k) { return !!C[k] && (!LIVE || !paused()); }

  function safe(fn) { try { fn(); } catch (e) { /* an add-on must never break the page */ } }

  // ---------------------------------------------------------------- counting what was blocked
  var count = 0, timer = 0, isTop = false;
  try { isTop = W.top === W; } catch (e) { isTop = false; }
  W.__rmBlocked = function () { return count; };
  function report() {
    if (!isTop) return;
    clearTimeout(timer);
    timer = setTimeout(function () {
      try { W.ipc.postMessage('{"cmd":"blocked","n":' + Math.min(count, 99999) + '}'); } catch (e) { /* no bridge */ }
    }, 400);
  }
  function hit() { count++; report(); }
  if (isTop) {
    D.addEventListener('DOMContentLoaded', report);
    W.addEventListener('load', report);
  }

  // ---------------------------------------------------------------- the block list
  var AD = {}, TR = {}, ADP = [], TRP = [];
  safe(function () {
    var sec = 'ads';
    String(W.__RM_LIST || '').split(/\r?\n/).forEach(function (raw) {
      var ln = raw.trim();
      if (!ln || ln.charAt(0) === '#') return;
      if (ln.charAt(0) === '[') { sec = ln.slice(1, -1).toLowerCase(); return; }
      var slash = ln.indexOf('/');
      var set = sec === 'trackers' ? TR : AD, paths = sec === 'trackers' ? TRP : ADP;
      if (slash < 0) set[ln.toLowerCase()] = 1;
      else paths.push([ln.slice(0, slash).toLowerCase(), ln.slice(slash)]);
    });
  });

  function suffixHit(set, h) {
    for (;;) {
      if (set[h] === 1) return true;
      var i = h.indexOf('.');
      if (i < 0) return false;
      h = h.slice(i + 1);
    }
  }
  function pathHit(rules, h, p) {
    for (var i = 0; i < rules.length; i++) {
      var r = rules[i];
      if (h !== r[0] && !endsWith(h, '.' + r[0])) continue;
      var pre = r[1].charAt(r[1].length - 1) === '/' ? r[1] : r[1] + '/';
      if (p === r[1] || p.indexOf(pre) === 0) return true;
    }
    return false;
  }
  function parseUrl(u) { try { return new URL(String(u), L.href); } catch (e) { return null; } }

  // True when this address is on the block list (and counts it).
  function block(u) {
    if (!(on('ads') || on('trk'))) return false;
    var a = parseUrl(u);
    if (!a) return false;
    var pr = a.protocol;
    if (pr !== 'http:' && pr !== 'https:' && pr !== 'ws:' && pr !== 'wss:') return false;
    var h = a.hostname.toLowerCase(), p = a.pathname;
    // Things from the same site as the page are the page's own business.
    var third = !(h === host || endsWith(h, '.' + host) || endsWith(host, '.' + h));
    var bad = false;
    if (on('ads')) bad = (third && suffixHit(AD, h)) || pathHit(ADP, h, p);
    if (!bad && on('trk')) bad = (third && suffixHit(TR, h)) || pathHit(TRP, h, p);
    if (bad) hit();
    return bad;
  }

  // ---------------------------------------------------------------- blocking requests
  var SRCATTR = { SCRIPT: 'src', IFRAME: 'src', IMG: 'src', LINK: 'href', EMBED: 'src', OBJECT: 'data', SOURCE: 'src', VIDEO: 'src', AUDIO: 'src' };
  var SA = Element.prototype.setAttribute;
  function fail(el) {
    setTimeout(function () { safe(function () { el.dispatchEvent(new Event('error')); }); }, 0);
  }

  if (LIVE || on('ads') || on('trk')) {
    safe(function () {
      var f0 = W.fetch;
      if (!f0) return;
      W.fetch = function (input) {
        try {
          var u = typeof input === 'string' ? input : (input && input.url) || String(input);
          if (block(u)) return Promise.reject(new TypeError('Failed to fetch'));
        } catch (e) { /* fall through to the real fetch */ }
        return f0.apply(this, arguments);
      };
    });
    safe(function () {
      var P = XMLHttpRequest.prototype, open0 = P.open, send0 = P.send;
      P.open = function (m, u) { try { this.__rmB = block(u); } catch (e) { /* ignore */ } return open0.apply(this, arguments); };
      P.send = function () {
        if (this.__rmB) {
          var x = this;
          setTimeout(function () {
            safe(function () { x.dispatchEvent(new ProgressEvent('error')); });
            safe(function () { x.dispatchEvent(new ProgressEvent('loadend')); });
          }, 0);
          return;
        }
        return send0.apply(this, arguments);
      };
    });
    safe(function () {
      var b0 = navigator.sendBeacon;
      if (!b0) return;
      navigator.sendBeacon = function (u) {
        try { if (block(u)) return true; } catch (e) { /* ignore */ }
        return b0.apply(navigator, arguments);
      };
    });
    // el.src = "..." and new Image().src = "..." for the usual elements
    [[W.HTMLScriptElement, 'src'], [W.HTMLImageElement, 'src'], [W.HTMLIFrameElement, 'src'], [W.HTMLLinkElement, 'href'],
     [W.HTMLEmbedElement, 'src'], [W.HTMLSourceElement, 'src'], [W.HTMLMediaElement, 'src'], [W.HTMLObjectElement, 'data']].forEach(function (pair) {
      safe(function () {
        var proto = pair[0] && pair[0].prototype;
        var d = proto && Object.getOwnPropertyDescriptor(proto, pair[1]);
        if (!d || !d.set || !d.configurable) return;
        Object.defineProperty(proto, pair[1], {
          configurable: true, enumerable: d.enumerable, get: d.get,
          set: function (v) {
            var stop = false;
            try { stop = block(v); } catch (e) { stop = false; }
            if (stop) {
              var el = this;
              safe(function () { SA.call(el, 'data-rm-blocked', '1'); });
              fail(el);
              return;
            }
            d.set.call(this, v);
          }
        });
      });
    });
    // el.setAttribute("src", "...")
    safe(function () {
      Element.prototype.setAttribute = function (n, v) {
        try {
          var a = SRCATTR[this.tagName];
          if (a && String(n).toLowerCase() === a && block(v)) { SA.call(this, 'data-rm-blocked', '1'); fail(this); return; }
        } catch (e) { /* fall through */ }
        return SA.apply(this, arguments);
      };
    });
    // Elements that arrive with the page itself, or through innerHTML
    safe(function () {
      var SEL = 'script[src],iframe[src],img[src],link[href],embed[src],object[data],source[src]';
      function sweep(n) {
        if (n.nodeType !== 1) return;
        var list = [];
        if (n.matches && n.matches(SEL)) list.push(n);
        if (n.querySelectorAll) { var q = n.querySelectorAll(SEL); for (var i = 0; i < q.length; i++) list.push(q[i]); }
        for (var j = 0; j < list.length; j++) {
          var el = list[j], attr = SRCATTR[el.tagName];
          if (!attr) continue;
          var v = el.getAttribute(attr);
          if (v && block(v) && el.parentNode) el.parentNode.removeChild(el);
        }
      }
      new MutationObserver(function (recs) {
        for (var i = 0; i < recs.length; i++) {
          var add = recs[i].addedNodes;
          for (var j = 0; j < add.length; j++) safe(function () { sweep(add[j]); });
        }
      }).observe(D, { childList: true, subtree: true });
    });
  }

  // Ad code calls into googletag even when its script is gone. Give it something harmless to call.
  if (on('ads')) {
    safe(function () {
      if (W.googletag) return;
      var p;
      var noop = function () { return p; };
      p = new Proxy(noop, {
        get: function (t, k) { return k === 'then' ? undefined : (k === Symbol.toPrimitive ? function () { return ''; } : p); },
        apply: function () { return p; },
        construct: function () { return p; }
      });
      W.googletag = {
        apiReady: true, cmd: { push: function (fn) { try { if (typeof fn === 'function') fn(); } catch (e) { /* ignore */ } return 1; } },
        pubads: noop, defineSlot: noop, defineOutOfPageSlot: noop, enableServices: function () {}, display: function () {},
        destroySlots: function () { return true; }, sizeMapping: noop, companionAds: noop, content: noop
      };
    });
  }

  // ---------------------------------------------------------------- pop-ups: window.open without a click
  if (LIVE || on('pop')) {
    safe(function () {
      var open0 = W.open;
      W.open = function () {
        var ua = navigator.userActivation;
        if (on('pop') && ua && !ua.isActive) { hit(); return null; }
        return open0.apply(this, arguments);
      };
    });
  }

  // ---------------------------------------------------------------- hiding things
  var AD_CSS = [
    'ins.adsbygoogle', '.adsbygoogle', 'amp-ad', 'amp-embed', 'amp-sticky-ad',
    '[id^="google_ads_iframe"]', '[id^="google_ads_frame"]', '[id^="div-gpt-ad"]',
    'iframe[src*="doubleclick.net"]', 'iframe[src*="googlesyndication.com"]', 'iframe[src*="adnxs.com"]', 'iframe[id^="google_ads"]',
    'a[href*="//ad.doubleclick.net/"]', 'a[href*="//www.googleadservices.com/"]',
    '.taboola', '[id^="taboola-"]', '.trc_rbox_container', '.trc_related_container', '.OUTBRAIN', '.ob-smartfeed-wrapper', '.mgid',
    '.ad-banner', '.ad-container', '.ad-slot', '.ad-unit', '.ad-wrapper', '.ad-leaderboard', '.advertisement', '.advertisements', '.advert',
    '#ad-banner', '#ad-container', '#ad_banner', '#adBanner', '.google-auto-placed', '.gpt-ad', '.dfp-ad',
    '#carbonads', '.carbon-wrap', '#buysellads',
    '[data-ad-slot]', '[data-ad-client]', '[data-ad-unit]', '[data-adunit]', '[id^="ad-slot"]', '.ads-container', '.adsbox', '.ad-box',
    '.ad-placeholder', '.ad_unit', '.ad_wrapper', '.ad_container', '.ad-area', 'iframe[src*="amazon-adsystem.com"]'
  ].join(',') + '{display:none!important}';
  var YT_CSS = [
    '.video-ads', '.ytp-ad-module', '.ytp-ad-overlay-container', '#player-ads', '#masthead-ad',
    'ytd-ad-slot-renderer', 'ytd-in-feed-ad-layout-renderer', 'ytd-promoted-sparkles-web-renderer', 'ytd-promoted-video-renderer',
    'ytd-display-ad-renderer', 'ytd-banner-promo-renderer', 'ytd-statement-banner-renderer', 'ytd-companion-slot-renderer',
    'ytd-action-companion-ad-renderer', 'ytd-player-legacy-desktop-watch-ads-renderer',
    // the phone site (m.youtube.com) has its own names
    'ad-slot-renderer', 'ytm-ad-slot-renderer', 'ytm-companion-ad-renderer', 'ytm-companion-slot', 'ytm-promoted-video-renderer',
    'ytm-promoted-sparkles-web-renderer', 'ytm-promoted-sparkles-text-search-renderer'
  ].join(',') + '{display:none!important}';
  var COOKIE_CSS = [
    '#onetrust-consent-sdk', '#onetrust-banner-sdk', '.onetrust-pc-dark-filter', '#CybotCookiebotDialog', '#CybotCookiebotDialogBodyUnderlay',
    '#cookiebanner', '#cookie-banner', '#cookie-notice', '#cookieNotice', '#cookie-law-info-bar', '#cookie-consent', '#cookieconsent',
    '.cookie-consent', '.cookie-notice', '.cookie-banner', '.cookiebanner', '.cookie-bar', '#cookie-bar', '.cc-window', '.cc-banner',
    '#cmpbox', '#cmpbox2', '#cmpwrapper', '.qc-cmp2-container', '[id^="sp_message_container"]', '.sp_veil', '.fc-consent-root',
    '#usercentrics-root', '.truste_overlay', '.truste_box_overlay', '#truste-consent-track', '#consent_blackbar', '.evidon-banner',
    '#_evidon_banner', '#hs-eu-cookie-confirmation', '.osano-cm-window', '.osano-cm-dialog', '.cky-consent-container', '.cky-overlay',
    '#didomi-host', '.didomi-popup-backdrop', '#iubenda-cs-banner', '#tarteaucitronRoot', '#tarteaucitronAlertBig', '#gdpr-cookie-message',
    '[role="dialog"][aria-label*="cookie" i]', '[role="dialog"][aria-label*="consent" i]'
  ].join(',') + '{display:none!important}' +
    'html.sp-message-open,body.sp-message-open{overflow:auto!important;position:static!important}';
  // Not a full invert: white becomes a soft dark grey and black text a light grey.
  var DARK_CSS = 'html{filter:invert(.91) hue-rotate(180deg)!important}' +
    'img,picture,video,canvas,iframe,embed,object,svg image,[style*="background-image"]{filter:invert(1) hue-rotate(180deg)!important}';

  function whenRoot(fn) {
    if (D.documentElement) { safe(fn); return; }
    var mo = new MutationObserver(function () {
      if (D.documentElement) { mo.disconnect(); safe(fn); }
    });
    mo.observe(D, { childList: true });
  }
  function addStyle(css) {
    var s = D.createElement('style');
    SA.call(s, 'data-rm', '1');
    s.textContent = css;
    (D.head || D.documentElement).appendChild(s);
    return s;
  }

  var isYT = host === 'youtube.com' || endsWith(host, '.youtube.com');
  // In live mode the style sheets stay in the page and are switched on and off through their media attribute.
  var styleAds = null, styleCookies = null, styleZoom = null;
  function media(el, yes) { if (el) el.media = yes ? '' : 'not all'; }
  if (LIVE) {
    whenRoot(function () {
      styleAds = addStyle(AD_CSS + (isYT ? YT_CSS : ''));
      styleCookies = addStyle(COOKIE_CSS);
      media(styleAds, on('ads'));
      media(styleCookies, on('cookies'));
    });
  } else {
    var cosmetic = [];
    if (on('ads')) cosmetic.push(AD_CSS + (isYT ? YT_CSS : ''));
    if (on('cookies')) cosmetic.push(COOKIE_CSS);
    if (cosmetic.length) whenRoot(function () { addStyle(cosmetic.join('\n')); });
  }

  // ---------------------------------------------------------------- advert boxes that say so themselves
  // Traffic Factory puts its adverts into the page from the page's own site, so no address gives them away. Each box
  // carries the words "Ads by TrafficFactory": the box around those words is hidden.
  var LABEL = /ads\s+by\s+traffic\s*factory/i;
  function boxOf(el) {
    // up to the line that holds the whole label
    for (var i = 0; el && i < 3 && !LABEL.test(el.textContent || ''); i++) el = el.parentElement;
    if (!el || !LABEL.test(el.textContent || '')) return null;
    // then up to what also holds the adverts, without ever taking a large part of the page
    for (var j = 0; el && j < 6; j++, el = el.parentElement) {
      if (el === D.body || el === D.documentElement || (el.textContent || '').length > 300) return null;
      var media = el.querySelectorAll('img,video,iframe').length;
      if (media > 8) return null;
      if (media) return el;
    }
    return null;
  }
  var WORD = /traffic\s*factory/i;
  // Only what has arrived since the last look is read: walking the whole page again and again made busy pages stutter.
  var fresh = [], known = [];
  function read(root, found) {
    if (root.nodeType === 3) {
      if (WORD.test(root.nodeValue) && root.parentElement) found.push(root.parentElement);
      return;
    }
    var walk = D.createTreeWalker(root, 4), node;
    while ((node = walk.nextNode())) {
      if (WORD.test(node.nodeValue) && node.parentElement) found.push(node.parentElement);
    }
  }
  function hideLabelled(all) {
    var roots = fresh;
    fresh = [];
    if (!on('ads') || !D.body) return;
    var found = [];
    // too much at once to tell apart: the whole page is as quick
    if (all || roots.length > 400) read(D.body, found);
    else for (var i = 0; i < roots.length; i++) if (roots[i].isConnected) read(roots[i], found);
    // a label whose advert had not arrived yet is looked at again
    known = known.filter(function (el) { return el.isConnected; });
    found.forEach(function (el) { if (known.length < 40 && known.indexOf(el) < 0) known.push(el); });
    known.forEach(function (el) {
      var box = boxOf(el);
      if (box && box.style.display !== 'none') {
        box.style.setProperty('display', 'none', 'important');
        hit();
      }
    });
  }
  if (LIVE || on('ads')) {
    var labelWait = 0, whole = true;
    var lookSoon = function () {
      if (!labelWait) labelWait = setTimeout(function () {
        var all = whole;
        labelWait = 0;
        whole = false;
        safe(function () { hideLabelled(all); });
      }, 600);
    };
    whenRoot(function () {
      new MutationObserver(function (recs) {
        for (var i = 0; i < recs.length; i++) {
          var add = recs[i].addedNodes;
          for (var j = 0; j < add.length; j++) {
            if (fresh.length <= 400 && (add[j].nodeType === 1 || add[j].nodeType === 3)) fresh.push(add[j]);
          }
        }
        lookSoon();
      }).observe(D.documentElement, { childList: true, subtree: true });
      // once the page is all there, one look at the whole of it
      var again = function () { whole = true; lookSoon(); };
      D.addEventListener('DOMContentLoaded', again);
      W.addEventListener('load', again);
      lookSoon();
    });
  }

  // ---------------------------------------------------------------- page zoom (live mode: the phone app's text size)
  // On the <body>, not the <html> element, because the phone app draws its own bar on the <html> element.
  function zoomCss() {
    // a site can have a zoom of its own (the zoom row of the menu)
    var host = String((W.location && W.location.hostname) || '').replace(/^www\./, '');
    var own = C.sites && Object.prototype.hasOwnProperty.call(C.sites, host);
    var z = Math.round(+(own ? C.sites[host] : C.zoom));
    return z >= 25 && z <= 300 && z !== 100 ? 'body{zoom:' + (z / 100) + '!important}' : '';
  }
  // "Force enable zoom": what a page says about its width may not forbid pinching.
  function freeZoom() {
    if (!C.force) return;
    safe(function () {
      var metas = D.querySelectorAll('meta[name="viewport" i]');
      for (var i = 0; i < metas.length; i++) {
        var said = metas[i].getAttribute('content') || '';
        var kept = said.split(/[,;]/).map(function (x) { return x.trim(); })
          .filter(function (x) { return x && !/^(user-scalable|maximum-scale)\b/i.test(x); });
        var free = kept.concat('user-scalable=yes', 'maximum-scale=10').join(', ');
        if (free !== said) metas[i].setAttribute('content', free);
      }
    });
  }
  var headWatched = false;
  function watchViewport() {
    freeZoom();
    if (headWatched || !D.head) return;
    headWatched = true;
    // some sites write their own back
    new MutationObserver(freeZoom).observe(D.head, { childList: true, subtree: true, attributes: true, attributeFilter: ['content'] });
  }
  if (LIVE) {
    whenRoot(function () { styleZoom = addStyle(zoomCss()); });
    D.addEventListener('DOMContentLoaded', watchViewport);
    W.addEventListener('load', watchViewport);
  }

  // ---------------------------------------------------------------- dark pages
  // The phone app's bar sits on the <html> element, which the filter turns over too: it gets the opposite filter.
  var BAR_CSS = LIVE ? 'html>div[style*="2147483647"]{filter:invert(1) hue-rotate(180deg)!important}' : '';
  var darkEl = null, darkWait = false;
  function lum(css) {
    var m = /rgba?\(\s*(\d+)[,\s]+(\d+)[,\s]+(\d+)(?:[,\s/]+([\d.]+%?))?/.exec(css || '');
    if (!m) return null;
    var a = m[4] === undefined ? 1 : (m[4].indexOf('%') > 0 ? parseFloat(m[4]) / 100 : parseFloat(m[4]));
    if (a < 0.5) return null;
    return (0.2126 * +m[1] + 0.7152 * +m[2] + 0.0722 * +m[3]) / 255;
  }
  // A page that is already dark is left alone: inverting it would make it light.
  function judge() {
    if (!darkEl || !darkEl.parentNode) return;
    safe(function () {
      var meta = D.querySelector('meta[name="color-scheme"]');
      var darkOnly = !!(meta && /dark/i.test(meta.content || '') && !/light/i.test(meta.content || ''));
      if (darkEl.sheet) darkEl.sheet.disabled = true;
      var l = null, els = [D.body, D.documentElement];
      for (var i = 0; i < els.length && l === null; i++) if (els[i]) l = lum(getComputedStyle(els[i]).backgroundColor);
      if (darkOnly || (l !== null && l < 0.4)) darkEl.parentNode.removeChild(darkEl);
      else if (darkEl.sheet) darkEl.sheet.disabled = false;
    });
  }
  function darkOn() {
    if ((darkEl && darkEl.parentNode) || darkWait) return;
    darkWait = true;
    whenRoot(function () {
      darkWait = false;
      darkEl = addStyle(DARK_CSS + BAR_CSS);
      if (D.readyState !== 'loading') judge();
    });
  }
  function darkOff() {
    if (darkEl && darkEl.parentNode) darkEl.parentNode.removeChild(darkEl);
    darkEl = null;
  }
  if (LIVE || on('dark')) {
    if (on('dark')) darkOn();
    D.addEventListener('DOMContentLoaded', judge);
    W.addEventListener('load', judge);
  }

  // ---------------------------------------------------------------- the phone app sends the switches as they are now
  if (LIVE) {
    W.__rmCfg = function (n) {
      safe(function () {
        if (!n || typeof n !== 'object') return;
        ['ads', 'trk', 'pop', 'cookies', 'dark', 'claude'].forEach(function (k) { C[k] = n[k] === true; });
        if (Array.isArray(n.off)) C.off = n.off.map(String);
        C.zoom = +n.zoom || 100;
        C.sites = n.sites && typeof n.sites === 'object' ? n.sites : {};
        C.force = n.force === true;
        freeZoom();
        media(styleAds, on('ads'));
        media(styleCookies, on('cookies'));
        if (styleZoom) styleZoom.textContent = zoomCss();
        if (on('dark')) darkOn(); else darkOff();
      });
    };
  }

  // ---------------------------------------------------------------- YouTube: take the ads out of what the player is told
  // The video ads come from the same servers as the video, so no block list can stop them. The player learns about them
  // from the data of the video: without those parts it has no ad to play.
  if ((LIVE || on('ads')) && isYT) {
    var AD_PARTS = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
    var drop = function (o) {
      if (!o || typeof o !== 'object') return;
      for (var i = 0; i < AD_PARTS.length; i++) if (AD_PARTS[i] in o) delete o[AD_PARTS[i]];
    };
    var prune = function (o) {
      safe(function () { if (on('ads') && o && typeof o === 'object') { drop(o); drop(o.playerResponse); } });
      return o;
    };
    safe(function () {
      var parse0 = JSON.parse;
      JSON.parse = function () { return prune(parse0.apply(this, arguments)); };
    });
    safe(function () {
      var json0 = W.Response.prototype.json;
      W.Response.prototype.json = function () { return json0.apply(this, arguments).then(prune); };
    });
    // the first video's data is written into the page itself
    safe(function () {
      var first;
      Object.defineProperty(W, 'ytInitialPlayerResponse', {
        configurable: true, enumerable: true,
        get: function () { return first; },
        set: function (v) { first = prune(v); }
      });
    });
  }

  // ---------------------------------------------------------------- YouTube video ads that still show
  // Best effort: click "Skip" when it shows, otherwise jump to the end of the ad. YouTube changes often.
  if ((LIVE || on('ads')) && isYT) {
    var muted = false, wasMuted = false;
    setInterval(function () {
      safe(function () {
        var active = on('ads');
        if (!active && !muted) return;
        var player = D.querySelector('#movie_player.ad-showing, .html5-video-player.ad-showing');
        var video = D.querySelector('.html5-main-video, #movie_player video');
        if (active && player && video) {
          if (!muted) { wasMuted = video.muted; muted = true; }
          video.muted = true;
          var skip = D.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-container button');
          if (skip) { skip.click(); hit(); }
          else if (isFinite(video.duration) && video.duration > 0 && video.currentTime < video.duration - 0.2) { video.currentTime = video.duration; hit(); }
        } else if (muted) {
          muted = false;
          if (video) video.muted = wasMuted;
        }
      });
    }, 300);
  }
})();
