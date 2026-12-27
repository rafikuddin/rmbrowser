// RM Browser: a Download button on every video of a web page.
// A video that is one file is saved, and so is one that streams in pieces as an open HLS playlist (.m3u8). One that
// is copy-protected or live, and anything on YouTube, is not, and the button says so.
// The browser sets window.__RM_VID = { ui: interface language or "", phone: true on Android } before this runs.
(function () {
  'use strict';
  var W = window, D = document, L = W.location;
  if (W.__rmVideo || (L.protocol !== 'http:' && L.protocol !== 'https:')) return;
  var host = String(L.hostname || '').toLowerCase();
  if (host === 'app.localhost' || /\.app\.localhost$/.test(host)) return;
  W.__rmVideo = 1;

  var isTop = false;
  try { isTop = W.top === W; } catch (e) { isTop = false; }

  // [button, started, protected, streamed, not playing yet, failed, live]
  var TEXT = {
    en: ['Download video', 'Download started', 'This video is protected, so it can’t be saved.',
      'This video streams in pieces, so it can’t be saved.', 'Play the video first, then tap Download.',
      'This video could not be downloaded.',
      'A live stream can’t be saved.'],
    bn: ['ভিডিও ডাউনলোড করুন', 'ডাউনলোড শুরু হয়েছে', 'ভিডিওটি সুরক্ষিত, তাই সেভ করা যাবে না।',
      'ভিডিওটি টুকরো টুকরো করে স্ট্রিম হয়, তাই সেভ করা যাবে না।', 'আগে ভিডিওটি চালান, তারপর ডাউনলোড চাপুন।',
      'ভিডিওটি ডাউনলোড করা যায়নি।',
      'লাইভ স্ট্রিম সেভ করা যায় না।'],
    hi: ['वीडियो डाउनलोड करें', 'डाउनलोड शुरू हुआ', 'यह वीडियो सुरक्षित है, इसलिए सेव नहीं हो सकता।',
      'यह वीडियो टुकड़ों में स्ट्रीम होता है, इसलिए सेव नहीं हो सकता।', 'पहले वीडियो चलाएँ, फिर डाउनलोड दबाएँ।',
      'यह वीडियो डाउनलोड नहीं हो सका।',
      'लाइव स्ट्रीम सेव नहीं हो सकती।'],
    ar: ['تنزيل الفيديو', 'بدأ التنزيل', 'هذا الفيديو محمي ولا يمكن حفظه.',
      'يُبث هذا الفيديو على أجزاء ولا يمكن حفظه.', 'شغّل الفيديو أولاً ثم اضغط تنزيل.', 'تعذّر تنزيل هذا الفيديو.',
      'لا يمكن حفظ البث المباشر.'],
    es: ['Descargar vídeo', 'Descarga iniciada', 'Este vídeo está protegido y no se puede guardar.',
      'Este vídeo se transmite por partes y no se puede guardar.', 'Primero reproduce el vídeo y luego pulsa Descargar.',
      'No se pudo descargar este vídeo.',
      'Una emisión en directo no se puede guardar.'],
    fr: ['Télécharger la vidéo', 'Téléchargement lancé', 'Cette vidéo est protégée et ne peut pas être enregistrée.',
      'Cette vidéo est diffusée par morceaux et ne peut pas être enregistrée.',
      'Lancez d’abord la vidéo, puis touchez Télécharger.', 'Impossible de télécharger cette vidéo.',
      'Un direct ne peut pas être enregistré.'],
    pt: ['Baixar vídeo', 'Download iniciado', 'Este vídeo é protegido e não pode ser salvo.',
      'Este vídeo é transmitido em partes e não pode ser salvo.', 'Reproduza o vídeo primeiro e depois toque em Baixar.',
      'Não foi possível baixar este vídeo.',
      'Uma transmissão ao vivo não pode ser salva.'],
    ru: ['Скачать видео', 'Загрузка началась', 'Это видео защищено, его нельзя сохранить.',
      'Это видео передаётся по частям, его нельзя сохранить.', 'Сначала запустите видео, затем нажмите «Скачать».',
      'Не удалось скачать это видео.',
      'Прямую трансляцию нельзя сохранить.'],
    zh: ['下载视频', '已开始下载', '此视频受保护，无法保存。', '此视频为分段流式播放，无法保存。',
      '请先播放视频，然后点按下载。', '无法下载此视频。',
      '直播无法保存。']
  };
  var STARTED = 1, PROTECTED = 2, STREAMED = 3, NOT_YET = 4, FAILED = 5, LIVE = 6;
  function cfg() { return W.__RM_VID || {}; }
  function text(i) {
    var code = String(cfg().ui || W.navigator.language || '').slice(0, 2).toLowerCase();
    return (Object.prototype.hasOwnProperty.call(TEXT, code) ? TEXT[code] : TEXT.en)[i];
  }

  // ---------------------------------------------------------------- the layer the buttons are on
  var layer = null, root = null, note = null, noteTimer = 0, buttons = [];
  function css(el, s) { el.style.cssText = s; }
  function makeLayer() {
    if (layer) return;
    layer = D.createElement('rm-video-layer');
    // styles are set from script, which a page's Content-Security-Policy does not stop
    css(layer, 'all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483646;');
    root = layer.attachShadow ? layer.attachShadow({ mode: 'closed' }) : layer;
    note = D.createElement('div');
    note.setAttribute('role', 'status');
    css(note, 'position:fixed;left:50%;bottom:24px;transform:translateX(-50%);max-width:86vw;box-sizing:border-box;' +
      'padding:10px 16px;border-radius:20px;background:#202124;color:#fff;font:14px/1.4 system-ui,sans-serif;' +
      'text-align:center;display:none;');
    root.appendChild(note);
  }
  function say(i) {
    makeLayer();
    mount();
    note.textContent = text(i);
    note.style.display = 'block';
    clearTimeout(noteTimer);
    noteTimer = setTimeout(function () { note.style.display = 'none'; }, 4000);
  }
  // The browser calls this when a download it was asked for cannot be done.
  var SAID = { started: STARTED, protected: PROTECTED, streamed: STREAMED, failed: FAILED, live: LIVE };
  if (isTop) W.__rmVideoSay = function (what) { say(SAID[what] || FAILED); };

  function mount() {
    // in full screen only what is inside the full-screen element is drawn
    var full = D.fullscreenElement || D.webkitFullscreenElement;
    var parent = full && full.tagName !== 'VIDEO' && full.tagName !== 'IFRAME' ? full : D.documentElement;
    if (parent && layer.parentNode !== parent) parent.appendChild(layer);
  }

  // ---------------------------------------------------------------- what a press does
  function send(wanted) {
    var msg = 'rmvid:' + JSON.stringify(wanted);
    // a frame hands it to the page it is in, which is the one that may talk to the browser
    try {
      if (isTop) W.ipc.postMessage(msg);
      else W.top.postMessage({ rmVideo: msg }, '*');
    } catch (e) { say(FAILED); }
  }
  if (isTop) {
    W.addEventListener('message', function (e) {
      var m = e.data && e.data.rmVideo;
      if (typeof m !== 'string' || m.indexOf('rmvid:') !== 0 || m.length > 8000) return;
      // only right after a press
      if (W.navigator.userActivation && !W.navigator.userActivation.isActive) return;
      try { W.ipc.postMessage(m); } catch (x) { /* no bridge */ }
    });
  }

  function address(v) {
    if (v.currentSrc || v.src) return v.currentSrc || v.src;
    var s = v.querySelector('source[src]');
    return s ? s.src : '';
  }

  // YouTube does not allow its videos to be downloaded.
  function isYouTube() { return /(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com)$/.test(host); }

  // The HLS playlists this page has loaded, the newest last. A player that joins the pieces itself (the video's
  // address is then a "blob:") has had to load one.
  var seen = [];
  function looked(url) {
    if (!/^https?:/i.test(url) || !/\.m3u8($|[?#])|[?&=\/.]m3u8($|[&#\/])/i.test(url)) return;
    seen = seen.filter(function (s) { return s.url !== url; });
    seen.push({ url: url, page: L.href });
    if (seen.length > 24) seen.shift();
  }
  try {
    new W.PerformanceObserver(function (list) {
      list.getEntries().forEach(function (e) { looked(e.name); });
    }).observe({ type: 'resource', buffered: true });
  } catch (e) { /* an old web view: only videos with an address of their own */ }

  // Sends the playlists to the browser. False when the page has none.
  function sendStream(own) {
    var here = seen.filter(function (s) { return s.page === L.href; });
    var all = (here.length ? here : seen).map(function (s) { return s.url; }).filter(function (u) { return u !== own; });
    if (own) all.push(own);
    var list = [], room = 6500;
    for (var i = all.length - 1; i >= 0 && list.length < 8; i--) {
      room -= all[i].length;
      if (room < 0) break;
      list.push(all[i]);
    }
    if (!list.length) return false;
    send({ h: list, t: String(D.title || '').slice(0, 120), ua: W.navigator.userAgent, r: L.href });
    return true;
  }
  function stream(own) { if (!sendStream(own)) say(STREAMED); }

  // A video the page holds in memory as a whole can be saved from here; a stream cannot be read this way.
  function saveHeld(url) {
    W.fetch(url).then(function (r) { return r.blob(); }).then(function (b) {
      if (!b.size || (b.type && b.type.indexOf('video/') !== 0)) throw new Error('not a video');
      var ending = { 'video/webm': 'webm', 'video/ogg': 'ogv', 'video/quicktime': 'mov' }[b.type.split(';')[0]] || 'mp4';
      var a = D.createElement('a');
      a.href = W.URL.createObjectURL(b);
      a.download = 'video.' + ending;
      a.style.display = 'none';
      D.documentElement.appendChild(a);
      a.click();
      a.remove();
      setTimeout(function () { W.URL.revokeObjectURL(a.href); }, 60000);
    }).catch(function () { stream(); });
  }

  function press(v) {
    if (v.mediaKeys || v.webkitKeys) return say(PROTECTED);
    if (isYouTube()) return say(STREAMED);
    var url = address(v);
    if (!url) return v.srcObject ? stream() : say(NOT_YET);
    if (/^https?:/i.test(url)) {
      if (/\.mpd([?#]|$)/i.test(url)) return stream();
      if (/\.m3u8([?#]|$)/i.test(url)) return stream(url);
      send({ u: url, ua: W.navigator.userAgent, r: L.href });
      return;
    }
    // Android's download manager cannot read what only the page holds
    if (/^(blob|data):/i.test(url) && !cfg().phone) return saveHeld(url);
    stream();
  }

  // ---------------------------------------------------------------- one button on each video
  function makeButton(v) {
    var b = D.createElement('button');
    b.type = 'button';
    b.title = text(0);
    b.setAttribute('aria-label', text(0));
    css(b, 'position:fixed;width:36px;height:36px;margin:0;padding:0;border:0;border-radius:50%;cursor:pointer;' +
      'background:rgba(20,20,20,.72);box-shadow:0 1px 4px rgba(0,0,0,.4);display:none;align-items:center;' +
      'justify-content:center;');
    var NS = 'http://www.w3.org/2000/svg';
    var svg = D.createElementNS(NS, 'svg'), p = D.createElementNS(NS, 'path');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('width', '20');
    svg.setAttribute('height', '20');
    p.setAttribute('d', 'M12 4v11M7 11l5 5 5-5M5 20h14');
    p.setAttribute('fill', 'none');
    p.setAttribute('stroke', '#fff');
    p.setAttribute('stroke-width', '2.2');
    p.setAttribute('stroke-linecap', 'round');
    p.setAttribute('stroke-linejoin', 'round');
    svg.appendChild(p);
    b.appendChild(svg);
    // the player under the button must not see the press
    ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'touchstart', 'touchend', 'dblclick'].forEach(function (t) {
      b.addEventListener(t, function (e) { e.stopPropagation(); }, { passive: true });
    });
    b.addEventListener('click', function (e) {
      e.preventDefault();
      e.stopPropagation();
      if (e.isTrusted) press(v);
    });
    root.appendChild(b);
    return b;
  }

  function place() {
    var videos = D.getElementsByTagName('video');
    if (!videos.length && !buttons.length) return;
    makeLayer();
    mount();
    buttons = buttons.filter(function (x) {
      if (x.video.isConnected) return true;
      x.button.remove();
      return false;
    });
    for (var i = 0; i < videos.length; i++) {
      var v = videos[i];
      if (!buttons.some(function (x) { return x.video === v; })) buttons.push({ video: v, button: makeButton(v) });
    }
    var vw = D.documentElement.clientWidth || W.innerWidth, vh = W.innerHeight;
    var full = D.fullscreenElement || D.webkitFullscreenElement;
    // the phone's toolbar sits on top of the page, which it pushes down by this much
    var under = (!full && parseFloat(D.documentElement.style.marginTop)) || 0;
    buttons.forEach(function (x) {
      var r = x.video.getBoundingClientRect();
      var show = !x.video.closest('a[href]') && r.width >= 120 && r.height >= 68 && r.bottom > under + 44 && r.top < vh - 8 && r.right > 44 && r.left < vw - 8 &&
        W.getComputedStyle(x.video).visibility !== 'hidden' &&
        (!full || (full !== x.video && full.contains(x.video)));
      x.button.style.display = show ? 'flex' : 'none';
      if (!show) return;
      x.button.style.left = Math.max(4, Math.min(r.right, vw) - 44) + 'px';
      x.button.style.top = Math.max(under + 4, r.top + 8) + 'px';
    });
  }

  var queued = false;
  function soon() {
    if (queued) return;
    queued = true;
    W.requestAnimationFrame(function () {
      queued = false;
      try { place(); } catch (e) { /* the button must never break the page */ }
    });
  }
  D.addEventListener('scroll', soon, { capture: true, passive: true });
  W.addEventListener('resize', soon);
  D.addEventListener('fullscreenchange', soon);
  D.addEventListener('loadedmetadata', soon, true);
  D.addEventListener('DOMContentLoaded', soon);
  // players appear and move without telling
  setInterval(soon, 700);
})();
