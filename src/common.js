/* Shared by the start page and the settings page:
   saved settings, this build's identity, and the GitHub update check. */
(function (global) {
  'use strict';

  var FALLBACK_REPO = 'rafikuddin/rmbrowser'; // only used if the build did not record its own repository
  var CHECK_EVERY_MS = 6 * 60 * 60 * 1000;
  var DEFAULTS = { autoCheck: true, metered: false, shortcuts: true };

  // ---- saved values (localStorage of the app's own origin; they survive restarts) ----
  function read(key, fallback) {
    try {
      var raw = localStorage.getItem('rmb.' + key);
      return raw === null ? fallback : JSON.parse(raw);
    } catch (e) {
      return fallback;
    }
  }
  function write(key, value) {
    try { localStorage.setItem('rmb.' + key, JSON.stringify(value)); } catch (e) {}
  }
  function getSetting(name) { return read('setting.' + name, DEFAULTS[name]); }
  function setSetting(name, value) { write('setting.' + name, !!value); }

  // ---- where we are running ----
  function platform() {
    var ua = navigator.userAgent || '';
    if (/Android/i.test(ua)) return 'android';
    if (/Windows/i.test(ua)) return 'windows';
    return 'other';
  }
  // Mobile data (Android reports "cellular") or the "data saver" mode counts as metered.
  function isMetered() {
    var c = navigator.connection;
    return !!c && (c.type === 'cellular' || c.saveData === true);
  }

  // ---- talking to the Rust side (only works on the app's own pages) ----
  function invoke(cmd, args) {
    var t = global.__TAURI__;
    if (t && t.core && typeof t.core.invoke === 'function') return t.core.invoke(cmd, args);
    return Promise.reject(new Error('not running inside RmBrowser'));
  }
  // Rust answers [version, commit, repository] for the running build.
  function buildInfo() {
    return invoke('build_info').then(function (r) {
      return { version: String(r[0] || ''), commit: String(r[1] || ''), repo: String(r[2] || FALLBACK_REPO) };
    }, function () {
      return { version: '', commit: '', repo: FALLBACK_REPO };
    });
  }
  function openExternal(url) {
    return invoke('plugin:opener|open_url', { url: url }).catch(function () { global.location.href = url; });
  }

  // ---- formatting ----
  function fmtDate(iso) {
    var d = new Date(iso);
    return isNaN(d.getTime()) ? '' : d.toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
  }
  function fmtTime(ms) {
    var d = new Date(ms);
    return isNaN(d.getTime()) ? '' : d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
  }
  function fmtSize(bytes) {
    return bytes > 0 ? Math.max(1, Math.round(bytes / 1048576)) + ' MB' : '';
  }

  // ---- the update check ----
  // The build workflow publishes every successful build as the release tagged "latest", made from
  // the commit that was built. This build knows its own commit, so a different commit means newer.
  function sameCommit(a, b) {
    a = String(a).toLowerCase();
    b = String(b).toLowerCase();
    var n = Math.min(a.length, b.length, 40);
    return n >= 7 && a.slice(0, n) === b.slice(0, n);
  }
  function stateFor(info, sha) {
    if (!sha || !info.commit) return 'unknown';
    return sameCommit(info.commit, sha) ? 'current' : 'available';
  }
  function pickAsset(assets, plat) {
    function by(re) {
      for (var i = 0; i < assets.length; i++) if (re.test(assets[i].name)) return assets[i];
      return null;
    }
    if (plat === 'android') return by(/^RmBrowser\.apk$/i) || by(/\.apk$/i);
    if (plat === 'windows') return by(/setup.*\.exe$/i) || by(/^RmBrowser\.exe$/i) || by(/\.exe$/i);
    return null;
  }
  function describe(release, plat) {
    var sha = /^[0-9a-f]{40}$/i.test(release.target_commitish || '') ? release.target_commitish : '';
    if (!sha) {
      var m = /commit\s+([0-9a-f]{7,40})/i.exec(release.body || '');
      if (m) sha = m[1];
    }
    var asset = pickAsset(release.assets || [], plat);
    return {
      sha: sha.toLowerCase(),
      when: release.published_at || release.created_at || '',
      pageUrl: release.html_url || '',
      asset: asset ? { name: asset.name, url: asset.browser_download_url, size: asset.size || 0 } : null
    };
  }

  function fetchLatest(repo) {
    var ctl = new AbortController();
    var timer = setTimeout(function () { ctl.abort(); }, 15000);
    return fetch('https://api.github.com/repos/' + repo + '/releases/tags/latest', {
      headers: { Accept: 'application/vnd.github+json' },
      cache: 'no-store',
      signal: ctl.signal
    }).then(function (res) {
      clearTimeout(timer);
      if (res.status === 404) return { ok: false, reason: 'none' };
      if (res.status === 403 || res.status === 429) {
        var reset = Number(res.headers.get('x-ratelimit-reset')) * 1000;
        return { ok: false, reason: 'rate', resetAt: reset > 0 ? reset : 0 };
      }
      if (!res.ok) return { ok: false, reason: 'error', status: res.status };
      return res.json().then(function (release) { return { ok: true, release: release }; });
    }, function () {
      clearTimeout(timer);
      return { ok: false, reason: 'offline' };
    });
  }

  // Look at GitHub now. Successful answers are remembered so the start page can skip the request.
  function check(info) {
    return fetchLatest(info.repo).then(function (r) {
      var result = r.ok ? { ok: true, release: describe(r.release, platform()) } : r;
      result.at = Date.now();
      if (result.ok) write('lastCheck', result);
      return result;
    });
  }
  function cached() { return read('lastCheck', null); }
  function due() {
    var c = cached();
    return !c || !c.at || Date.now() - c.at > CHECK_EVERY_MS;
  }
  function dismiss(sha) { write('dismissed', sha); }
  function dismissed() { return read('dismissed', ''); }

  global.RMB = {
    getSetting: getSetting, setSetting: setSetting,
    platform: platform, isMetered: isMetered,
    buildInfo: buildInfo, openExternal: openExternal,
    fmtDate: fmtDate, fmtTime: fmtTime, fmtSize: fmtSize,
    stateFor: stateFor, check: check, cached: cached, due: due,
    dismiss: dismiss, dismissed: dismissed
  };
})(window);
