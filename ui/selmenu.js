// A right-click on a page (computers) asks the browser for its own menu: one for selected text, one for the page. Only
// the place of the press is sent: the browser reads the selection itself and draws the menu in a view of its own, so a
// page cannot press anything in it. Links, pictures, videos and text fields keep the system's menu.
(() => {
  'use strict';
  if (window.top !== window.self || location.protocol === 'app:' || /^(app|rmpdf)\.localhost$/.test(location.hostname)) return;
  if (!/^(https?|file):$/.test(location.protocol)) return;
  const typing = (t) => t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.nodeName));
  window.addEventListener('keydown', (e) => {
    // Escape leaves the reading mode the menu opened (ui/reader.js).
    const r = e.key === 'Escape' && document.getElementById('__rm_reading_mode');
    if (r) r.remove();
    // Ctrl+U: view page source
    if (e.isTrusted && !e.defaultPrevented && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey &&
        (e.key === 'u' || e.key === 'U') && !typing(e.target)) {
      e.preventDefault();
      window.ipc.postMessage('rmsel:u');
    }
  });
  window.addEventListener('contextmenu', (e) => {
    // Shift keeps the usual menu; so do text fields (Paste) and pages that have a menu of their own.
    if (!e.isTrusted || e.defaultPrevented || e.shiftKey) return;
    const t = e.target;
    if (typing(t)) return;
    const s = window.getSelection();
    const onText = s && s.rangeCount && String(s).trim() && [...s.getRangeAt(0).getClientRects()].some(
      (r) => e.clientX >= r.left - 3 && e.clientX <= r.right + 3 && e.clientY >= r.top - 3 && e.clientY <= r.bottom + 3);
    if (!onText && t && t.closest && t.closest('a[href],area[href],img,picture,video,audio,canvas,iframe,embed,object')) return;
    e.preventDefault();
    window.ipc.postMessage('rmsel:' + Math.round(e.clientX) + ',' + Math.round(e.clientY) + (onText ? '' : ',p'));
  });
})();
