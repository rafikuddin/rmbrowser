// Languages: runs in every web page (not in frames, not in the browser's own pages).
//  1. navigator.language(s) say the preferred languages, when the person changed the list.
//  2. With spell check off, text fields are marked "do not spell check" when they get focus.
//  3. With Google Translate on, the page looks at its own language once and tells the browser (a short message with the
//     lang tag and the script most of its text is in). The text of the page stays in the page: the browser decides
//     what to do, and ui/pagetr.js only sends text once a translation was asked for (or the language is on the
//     "always translate" list).
// window.__RM_LANG is set by the browser just before this script: { langs: [..] | null, spell: bool, tr: bool }.
(function () {
  'use strict';
  try {
    if (window.top !== window) return;
    var proto = location.protocol, host = (location.hostname || '').toLowerCase();
    if (proto !== 'http:' && proto !== 'https:') return;
    // The browser's own pages are http://app.localhost on Windows.
    if (/^(app|rmpdf)\.localhost$/.test(host)) return;
    var C = window.__RM_LANG || {};
    // The way to the browser, taken now: the phone app lends it to this script only while the script starts.
    var ipc0 = window.ipc;

    if (C.langs && C.langs.length) {
      try {
        var arr = Object.freeze(C.langs.slice(0, 20).map(String));
        Object.defineProperty(Navigator.prototype, 'languages', { configurable: true, enumerable: true, get: function () { return arr; } });
        Object.defineProperty(Navigator.prototype, 'language', { configurable: true, enumerable: true, get: function () { return arr[0]; } });
      } catch (e) {}
    }

    if (C.spell === false) {
      document.addEventListener('focusin', function (e) {
        try {
          var t = e.target;
          if (!t || t.nodeType !== 1) return;
          if (t.tagName === 'TEXTAREA' || t.tagName === 'INPUT' || t.isContentEditable) {
            if (t.spellcheck !== false) t.spellcheck = false;
          }
        } catch (err) {}
      }, true);
    }

    // A page that is already a translation is not looked at.
    if (!C.tr || /\.translate\.goog$/.test(host)) return;

    // The script most of the text is in: "latin", "bengali", "arabic", "han", "japanese", ... or "" when there is too little text.
    function dominant() {
      var b = document.body;
      if (!b) return '';
      var text = String(b.innerText || '').slice(0, 4000), n = {}, total = 0, i, c, k;
      for (i = 0; i < text.length; i++) {
        c = text.charCodeAt(i);
        k = '';
        if (c < 0x80) { if ((c >= 65 && c <= 90) || (c >= 97 && c <= 122)) k = 'latin'; }
        else if (c < 0x250) { if (c >= 0xC0) k = 'latin'; }
        else if (c >= 0x370 && c <= 0x3FF) k = 'greek';
        else if (c >= 0x400 && c <= 0x52F) k = 'cyrillic';
        else if (c >= 0x590 && c <= 0x5FF) k = 'hebrew';
        else if ((c >= 0x600 && c <= 0x6FF) || (c >= 0x750 && c <= 0x77F)) k = 'arabic';
        else if (c >= 0x900 && c <= 0x97F) k = 'devanagari';
        else if (c >= 0x980 && c <= 0x9FF) k = 'bengali';
        else if (c >= 0xA00 && c <= 0xA7F) k = 'gurmukhi';
        else if (c >= 0xA80 && c <= 0xAFF) k = 'gujarati';
        else if (c >= 0xB80 && c <= 0xBFF) k = 'tamil';
        else if (c >= 0xC00 && c <= 0xC7F) k = 'telugu';
        else if (c >= 0xC80 && c <= 0xCFF) k = 'kannada';
        else if (c >= 0xD00 && c <= 0xD7F) k = 'malayalam';
        else if (c >= 0xD80 && c <= 0xDFF) k = 'sinhala';
        else if (c >= 0xE00 && c <= 0xE7F) k = 'thai';
        else if ((c >= 0x1100 && c <= 0x11FF) || (c >= 0xAC00 && c <= 0xD7AF)) k = 'hangul';
        else if (c >= 0x3040 && c <= 0x30FF) k = 'kana';
        else if (c >= 0x4E00 && c <= 0x9FFF) k = 'han';
        if (k) { n[k] = (n[k] || 0) + 1; total++; }
      }
      if (total < 60) return '';
      // Japanese text mixes kana and han: some kana among them means Japanese.
      var kana = n.kana || 0, han = n.han || 0;
      if (kana + han >= total * 0.4 && kana >= (kana + han) * 0.1) return 'japanese';
      var best = '', key;
      for (key in n) { if (Object.prototype.hasOwnProperty.call(n, key) && (!best || n[key] > n[best])) best = key; }
      if (best && n[best] >= total * 0.5) return best === 'kana' ? 'japanese' : best;
      return '';
    }

    var sent = false;
    function report() {
      if (sent) return;
      sent = true;
      var tag = '';
      try {
        tag = String(document.documentElement.getAttribute('lang') || '').trim();
        if (!tag) {
          var m = document.querySelector('meta[http-equiv="content-language" i]');
          if (m) tag = String(m.getAttribute('content') || '').split(',')[0].trim();
        }
      } catch (e) {}
      var sc = '';
      try { sc = dominant(); } catch (e) {}
      try { (ipc0 || window.ipc).postMessage('rmtr:' + JSON.stringify({ tag: tag.slice(0, 20), script: sc })); } catch (e) {}
    }
    function later() { setTimeout(report, 900); }
    if (document.readyState === 'complete') later(); else window.addEventListener('load', later, { once: true });
  } catch (e) {}
})();
