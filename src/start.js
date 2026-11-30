/* Start page: search box, shortcuts, and a notice when a newer build has been released. */
(function () {
  'use strict';
  var R = window.RMB;
  function $(id) { return document.getElementById(id); }

  $('shortcuts').hidden = !R.getSetting('shortcuts');

  // The toolbar (injected on every page) knows how to turn typed text into a URL; reuse it.
  $('search-form').addEventListener('submit', function (e) {
    e.preventDefault();
    var text = $('q').value.trim();
    if (!text) return;
    var toolbar = window.__rmbrowser;
    window.location.href = toolbar && toolbar.resolve
      ? toolbar.resolve(text)
      : 'https://duckduckgo.com/?q=' + encodeURIComponent(text);
  });

  function showBanner(info, release) {
    if (R.stateFor(info, release.sha) !== 'available' || R.dismissed() === release.sha) return;
    var bits = [];
    if (release.when) bits.push('Built ' + R.fmtDate(release.when) + '.');
    $('banner-detail').textContent = bits.join(' ');
    $('banner').hidden = false;
    $('banner-dismiss').addEventListener('click', function () {
      R.dismiss(release.sha);
      $('banner').hidden = true;
    });
  }

  if (R.getSetting('autoCheck')) {
    R.buildInfo().then(function (info) {
      // At most one GitHub request every few hours; in between, the last answer is reused.
      var answer = R.due() ? R.check(info) : Promise.resolve(R.cached());
      return answer.then(function (result) {
        if (result && result.ok) showBanner(info, result.release);
      });
    });
  }
})();
