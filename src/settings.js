/* Settings page: sections, search, switches, and "About" with the update check. */
(function () {
  'use strict';
  var R = window.RMB;
  var NS = 'http://www.w3.org/2000/svg';
  var info = { version: '', commit: '', repo: '' };
  var found = null; // the release found by the last successful check

  function $(id) { return document.getElementById(id); }
  function all(sel) { return Array.prototype.slice.call(document.querySelectorAll(sel)); }

  // ---------- sections and search ----------
  var sections = all('main > section');
  var navLinks = all('.nav a');
  var search = $('search');

  function currentId() {
    var id = location.hash.replace(/^#/, '');
    for (var i = 0; i < sections.length; i++) if (sections[i].id === id) return id;
    return sections[0].id;
  }
  function renderSections(forceId) {
    var q = search.value.trim().toLowerCase();
    var id = forceId || currentId();
    navLinks.forEach(function (a) {
      if (!q && a.getAttribute('href') === '#' + id) a.setAttribute('aria-current', 'page');
      else a.removeAttribute('aria-current');
    });
    var any = false;
    sections.forEach(function (s) {
      var rows = all('#' + s.id + ' .row');
      if (!q) {
        s.hidden = s.id !== id;
        rows.forEach(function (r) { r.hidden = false; });
        any = true;
        return;
      }
      var hit = false;
      rows.forEach(function (r) {
        var text = (r.textContent + ' ' + (r.getAttribute('data-keywords') || '')).toLowerCase();
        var match = text.indexOf(q) !== -1;
        r.hidden = !match;
        hit = hit || match;
      });
      s.hidden = !hit;
      any = any || hit;
    });
    $('no-results').hidden = !q || any;
  }
  search.addEventListener('input', function () { renderSections(); });
  window.addEventListener('hashchange', function () { search.value = ''; renderSections(); });
  navLinks.forEach(function (a) {
    a.addEventListener('click', function () {
      search.value = '';
      renderSections(a.getAttribute('href').replace(/^#/, '')); // right away; the hash catches up after
    });
  });
  renderSections();

  // ---------- switches ----------
  all('[role="switch"][data-setting]').forEach(function (sw) {
    var name = sw.getAttribute('data-setting');
    sw.setAttribute('aria-checked', String(!!R.getSetting(name)));
    sw.addEventListener('click', function () {
      var on = sw.getAttribute('aria-checked') !== 'true';
      sw.setAttribute('aria-checked', String(on));
      R.setSetting(name, on);
      if (name === 'autoCheck' && on) runCheck();
    });
  });

  // ---------- links that leave the app go to the system browser ----------
  document.addEventListener('click', function (e) {
    var a = e.target && e.target.closest ? e.target.closest('a[data-external]') : null;
    if (!a) return;
    e.preventDefault();
    R.openExternal(a.href);
  });

  // ---------- update status ----------
  function svgEl(name, attrs) {
    var el = document.createElementNS(NS, name);
    for (var k in attrs) el.setAttribute(k, attrs[k]);
    return el;
  }
  var GLYPHS = {
    check: 'M7 12.5l3.2 3.2L17 9',
    down: 'M12 6.5v9M8 12l4 4 4-4',
    warn: 'M12 7v6M12 16.5h.01',
    info: 'M12 11v5M12 7.5h.01'
  };
  function setIcon(kind) {
    var holder = $('status-icon');
    holder.className = 'status-icon' + (kind === 'down' ? ' accent' : kind === 'warn' ? ' warn' : '');
    while (holder.firstChild) holder.removeChild(holder.firstChild);
    var svg = svgEl('svg', { viewBox: '0 0 24 24' });
    if (kind === 'spin') {
      svg.appendChild(svgEl('circle', { 'class': 'track', cx: 12, cy: 12, r: 9 }));
      svg.appendChild(svgEl('path', { 'class': 'arc', d: 'M12 3a9 9 0 0 1 9 9' }));
    } else {
      svg.appendChild(svgEl('circle', { 'class': 'disc', cx: 12, cy: 12, r: 12 }));
      svg.appendChild(svgEl('path', { 'class': 'glyph', d: GLYPHS[kind] }));
    }
    holder.appendChild(svg);
  }
  function setStatus(kind, title, detail) {
    setIcon(kind);
    $('status-title').textContent = title;
    $('status-detail').textContent = detail || '';
    $('status-detail').hidden = !detail;
  }
  function versionLine() {
    var v = info.version ? 'Version ' + info.version : 'Version unknown';
    if (info.commit) v += ' (build ' + info.commit.slice(0, 7) + ')';
    return v;
  }
  function resetActions() {
    found = null;
    $('btn-download').hidden = true;
    $('link-changes').hidden = true;
    $('metered-note').hidden = true;
    $('after-download').hidden = true;
  }
  function failure(r) {
    if (r.reason === 'offline') return ['Couldn\u2019t check for updates.', 'Check your internet connection and try again.'];
    if (r.reason === 'none') return ['No update has been published yet.', 'There is no \u201clatest\u201d release in ' + info.repo + ' yet.'];
    if (r.reason === 'rate') {
      return ['GitHub is limiting update checks right now.',
        r.resetAt ? 'Try again after ' + R.fmtTime(r.resetAt) + '.' : 'Try again in a little while.'];
    }
    return ['Couldn\u2019t check for updates.', 'GitHub answered with an error' + (r.status ? ' (' + r.status + ')' : '') + '. Try again later.'];
  }

  function showResult(result) {
    $('btn-check').disabled = false;
    resetActions();
    if (!result.ok) {
      var m = failure(result);
      setStatus('warn', m[0], m[1]);
      return;
    }
    var rel = result.release;
    var state = R.stateFor(info, rel.sha);
    if (state === 'current') {
      setStatus('check', 'RmBrowser is up to date.', '');
      return;
    }
    found = rel;
    var bits = [];
    if (rel.when) bits.push('Built ' + R.fmtDate(rel.when));
    if (rel.sha) bits.push('commit ' + rel.sha.slice(0, 7));
    if (rel.asset) bits.push(rel.asset.name + (rel.asset.size ? ' (' + R.fmtSize(rel.asset.size) + ')' : ''));
    var detail = bits.join(' \u00b7 ');
    if (state === 'available') {
      setStatus('down', 'A new version of RmBrowser is available.',
        detail + (rel.asset ? '' : '. There is no download for this device in that release'));
      if (rel.sha) {
        $('link-changes').href = 'https://github.com/' + info.repo + '/commit/' + rel.sha;
        $('link-changes').hidden = false;
      }
    } else {
      setStatus('info', 'Couldn\u2019t tell if this is the latest version.',
        'The newest build: ' + detail + '. This build doesn\u2019t record which commit it was made from.');
    }
    $('btn-download').hidden = !rel.asset;
  }

  function runCheck() {
    $('btn-check').disabled = true;
    resetActions();
    setStatus('spin', 'Checking for updates\u2026', '');
    return R.check(info).then(showResult);
  }
  $('btn-check').addEventListener('click', runCheck);

  function startDownload() {
    if (!found || !found.asset) return;
    $('metered-note').hidden = true;
    R.openExternal(found.asset.url);
    $('after-download').textContent = R.platform() === 'android'
      ? 'The download opens in your browser. When it finishes, open the file to install the update. Android may ask you to allow installs from your browser.'
      : 'The download opens in your browser. When it finishes, run ' + found.asset.name + '. It replaces this version.';
    $('after-download').hidden = false;
  }
  $('btn-download').addEventListener('click', function () {
    if (!found || !found.asset) return;
    if (R.isMetered() && !R.getSetting('metered')) {
      var size = R.fmtSize(found.asset.size);
      $('metered-text').textContent = 'You\u2019re on mobile data. Downloading this update' +
        (size ? ' (' + size + ')' : '') + ' may cost money.';
      $('metered-note').hidden = false;
      return;
    }
    startDownload();
  });
  $('metered-go').addEventListener('click', startDownload);
  $('metered-cancel').addEventListener('click', function () { $('metered-note').hidden = true; });

  // ---------- start ----------
  setIcon('spin');
  R.buildInfo().then(function (i) {
    info = i;
    $('version').textContent = versionLine();
    var home = 'https://github.com/' + info.repo;
    $('link-source').href = home;
    $('link-releases').href = home + '/releases';
    if (R.getSetting('autoCheck')) {
      runCheck();
    } else {
      var last = R.cached();
      if (last && last.ok) showResult(last);
      else setStatus('info', 'Automatic update checks are off.', 'Select \u201cCheck for updates\u201d to look for a new version.');
    }
  });
})();
