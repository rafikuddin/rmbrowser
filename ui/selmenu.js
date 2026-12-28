// A right-click on selected text (computers) asks the browser for its own menu. Only the place of the press is sent: the
// browser reads the selection itself and draws the menu in a view of its own, so a page cannot press anything in it.
(() => {
  'use strict';
  if (window.top !== window.self || location.protocol === 'app:' || location.hostname === 'app.localhost') return;
  // Escape leaves the reading mode the menu opened (ui/reader.js).
  window.addEventListener('keydown', (e) => {
    const r = e.key === 'Escape' && document.getElementById('__rm_reading_mode');
    if (r) r.remove();
  });
  window.addEventListener('contextmenu', (e) => {
    // Shift keeps the usual menu; so do text fields (Paste) and pages that have a menu of their own.
    if (!e.isTrusted || e.defaultPrevented || e.shiftKey) return;
    const t = e.target;
    if (t && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.nodeName))) return;
    const s = window.getSelection();
    if (!s || !s.rangeCount || !String(s).trim()) return;
    // only a press on the selected text: a link or a picture elsewhere keeps its own menu
    const on = [...s.getRangeAt(0).getClientRects()].some(
      (r) => e.clientX >= r.left - 3 && e.clientX <= r.right + 3 && e.clientY >= r.top - 3 && e.clientY <= r.bottom + 3);
    if (!on) return;
    e.preventDefault();
    window.ipc.postMessage('rmsel:' + Math.round(e.clientX) + ',' + Math.round(e.clientY));
  });
})();
