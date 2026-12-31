// Tells the browser which logo the page has, for its tab. The browser fetches it itself (src/favicon.rs); only the
// addresses are sent from here.
(() => {
  'use strict';
  if (window.top !== window.self || !/^https?:$/.test(location.protocol) || /^(app|rmpdf)\.localhost$/.test(location.hostname)) return;
  const stringify = JSON.stringify.bind(JSON);
  let last = '';
  let soon = 0;

  // The nearest to 32 pixels that is not smaller is best; an Apple touch icon is large, so it comes after the others.
  const score = (l) => {
    const size = parseInt(l.getAttribute('sizes') || '', 10) || (/svg/i.test(l.type || l.href) ? 32 : 24);
    return (/apple/i.test(l.rel) ? 1000 : 0) + (size >= 32 ? size - 32 : 500 - size);
  };

  const tell = () => {
    soon = 0;
    const links = [...document.querySelectorAll('link[rel~="icon" i][href], link[rel="apple-touch-icon" i][href]')];
    const list = links.sort((a, b) => score(a) - score(b)).map((l) => l.href)
      .filter((h) => /^(https?:|data:image\/)/i.test(h) && h.length < 90000).slice(0, 2);
    list.push(location.origin + '/favicon.ico');
    const message = 'rmico:' + stringify(list);
    if (message === last || message.length > 100000 || !window.ipc) return;
    last = message;
    window.ipc.postMessage(message);
  };
  const later = () => { if (!soon) soon = setTimeout(tell, 1200); };

  const start = () => {
    tell();
    // some pages change their logo while open (a count of unread messages, say)
    if (document.head) new MutationObserver(later).observe(document.head, { childList: true, subtree: true, attributes: true, attributeFilter: ['href', 'rel'] });
    window.addEventListener('load', later);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();
