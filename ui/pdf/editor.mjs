// The PDF editor of RM Browser (about:pdf). pdf.js draws the pages, what the person adds is kept as a list of items
// per page in the page's own units (points, origin bottom-left), and pdf-lib writes them into a copy of the file.
// The file is read here and nothing is sent anywhere: the page's security policy does not allow any request.
import * as pdfjs from '/pdf/pdf.min.mjs';

pdfjs.GlobalWorkerOptions.workerSrc = '/pdf/pdf.worker.min.mjs';

const $ = s => document.querySelector(s);
const NS = 'http://www.w3.org/2000/svg';
const FONT = 'Helvetica, Arial, sans-serif';
const main = $('#main'), list = $('#pages');

let sources = [];   // { bytes, pages: [pdf.js pages] }
let pages = [];     // { key, src, index, rot, items }: plain data, so that Undo can keep copies of it
const images = [];  // data: addresses of pictures and signatures, items point into it
let tool = 'select';
let selected = null;   // { key, id }
let placing = null;    // { img, width, ratio }: a picture that waits for a click on a page
let editing = null;    // the open text box
let undoList = [];
let dirty = false;
let zoom = 1;
let nextId = 1;
let name = 'document';

const color = { select: '#111111', text: '#111111', hl: '#ffd400', pen: '#1a47c8' };
const size = { text: 14, pen: 2 };
const SIZES = { text: [8, 10, 12, 14, 18, 24, 32, 48, 72], pen: [1, 2, 4, 8, 14] };

// ---------------------------------------------------------------- small helpers
let msgTimer;
function say(text, keep) {
  const m = $('#msg');
  m.textContent = text;
  m.hidden = !text;
  clearTimeout(msgTimer);
  if (text && !keep) msgTimer = setTimeout(() => { m.hidden = true; }, 6000);
}

const el = (tag, attrs = {}, ...kids) => {
  const n = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, v);
  n.append(...kids);
  return n;
};

const pageOf = key => pages.find(p => p.key === key);
const itemOf = sel => sel && pageOf(sel.key)?.items.find(i => i.id === sel.id);
const sinCos = a => [Math.round(Math.sin(a * Math.PI / 180)), Math.round(Math.cos(a * Math.PI / 180))];

function remember(before = JSON.stringify(pages)) {
  undoList.push(before);
  if (undoList.length > 100) undoList.shift();
  dirty = true;
  buttons();
}

// ---------------------------------------------------------------- showing the pages
const views = new Map(); // key -> { page, sheet, canvas, svg, layer, vp, drawn }

function viewport(p, scale) {
  const page = sources[p.src].pages[p.index];
  return page.getViewport({ scale, rotation: (page.rotate + p.rot) % 360 });
}

function fit() {
  const widest = Math.max(...pages.map(p => viewport(p, 1).width));
  return Math.max(0.1, Math.min(1.5, (main.clientWidth - 36) / widest));
}

const watcher = new IntersectionObserver(seen => {
  for (const s of seen) {
    const view = views.get(s.target.dataset.key);
    if (!view) continue;
    if (s.isIntersecting) paintPage(view);
    else { view.task?.cancel(); view.canvas.width = view.canvas.height = 0; view.drawn = false; }
  }
}, { root: main, rootMargin: '600px' });

async function paintPage(view) {
  if (view.drawn) return;
  view.drawn = true;
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  view.canvas.width = Math.floor(view.vp.width * ratio);
  view.canvas.height = Math.floor(view.vp.height * ratio);
  view.task = view.page.render({
    canvasContext: view.canvas.getContext('2d'),
    canvas: view.canvas,
    viewport: view.vp,
    transform: ratio === 1 ? null : [ratio, 0, 0, ratio, 0, 0],
  });
  try { await view.task.promise; } catch (e) { if (e?.name !== 'RenderingCancelledException') view.drawn = false; }
}

const PAGE_BUTTONS = [
  ['rotate', 'Rotate page', 'M20 11a8 8 0 10-2 6M20 5v6h-6'],
  ['up', 'Move page up', 'M12 19V5M6 11l6-6 6 6'],
  ['down', 'Move page down', 'M12 5v14M6 13l6 6 6-6'],
  ['remove', 'Delete page', 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13'],
];

// Builds the whole column of pages again: after opening, zooming and every change to the pages themselves.
function layout() {
  const top = main.scrollTop;
  watcher.disconnect();
  views.forEach(v => v.task?.cancel());
  views.clear();
  editing = null;
  const scale = pages.length ? fit() * zoom : 1;
  list.replaceChildren(...pages.map((p, n) => {
    const vp = viewport(p, scale);
    const section = document.createElement('section');
    section.className = 'pg';
    const bar = document.createElement('div');
    bar.className = 'bar';
    const label = document.createElement('span');
    label.textContent = `${n + 1} / ${pages.length}`;
    bar.append(label, ...PAGE_BUTTONS.map(([op, title, path]) => {
      const b = document.createElement('button');
      b.className = 'tb';
      b.title = title;
      b.setAttribute('aria-label', title);
      b.disabled = (op === 'up' && n === 0) || (op === 'down' && n === pages.length - 1) || (op === 'remove' && pages.length === 1);
      b.append(el('svg', { class: 'ic', viewBox: '0 0 24 24' }, el('path', { d: path })));
      b.addEventListener('click', () => pageOp(op, p.key));
      return b;
    }));
    const sheet = document.createElement('div');
    sheet.className = 'sheet';
    sheet.style.width = `${vp.width}px`;
    sheet.style.height = `${vp.height}px`;
    sheet.dataset.key = p.key;
    const canvas = document.createElement('canvas');
    const layer = el('g', { transform: `matrix(${vp.transform.join(' ')})` });
    // the person's own words on a page are never translated
    const svg = el('svg', { width: vp.width, height: vp.height, translate: 'no' }, layer);
    sheet.append(canvas, svg);
    section.append(bar, sheet);
    const view = { page: sources[p.src].pages[p.index], sheet, canvas, svg, layer, vp, scale, drawn: false };
    views.set(p.key, view);
    svg.addEventListener('pointerdown', e => press(e, p.key));
    return section;
  }));
  pages.forEach(p => { drawItems(p.key); watcher.observe(views.get(p.key).sheet); });
  $('#empty').hidden = pages.length > 0;
  main.scrollTop = top;
  buttons();
}

function pageOp(op, key) {
  commit();
  const at = pages.findIndex(p => p.key === key);
  if (at < 0) return;
  remember();
  if (op === 'rotate') pages[at].rot = (pages[at].rot + 90) % 360;
  else if (op === 'remove') pages.splice(at, 1);
  else {
    const to = at + (op === 'up' ? -1 : 1);
    [pages[at], pages[to]] = [pages[to], pages[at]];
  }
  selected = null;
  layout();
}

// ---------------------------------------------------------------- what was added to a page
const placed = it => `translate(${it.x} ${it.y}) rotate(${it.angle}) scale(1 -1)`;
const box = it => ({ x: Math.min(it.x1, it.x2), y: Math.min(it.y1, it.y2), width: Math.abs(it.x2 - it.x1), height: Math.abs(it.y2 - it.y1) });
const penPath = pts => 'M' + pts.map(p => `${p[0]} ${p[1]}`).join(' L') + (pts.length === 1 ? ` L${pts[0][0]} ${pts[0][1]}` : '');

function itemNode(it, scale) {
  const g = el('g', { 'data-id': it.id });
  if (it.type === 'text') {
    g.setAttribute('transform', placed(it));
    const text = el('text', { 'font-size': it.size, 'font-family': FONT, fill: it.color });
    text.setAttribute('style', 'white-space:pre');
    it.text.split('\n').forEach((line, i) => {
      const span = el('tspan', { x: 0, y: (0.8 + i * 1.2) * it.size });
      span.textContent = line;
      text.append(span);
    });
    g.append(text);
  } else if (it.type === 'image') {
    g.setAttribute('transform', placed(it));
    g.append(el('image', { href: images[it.img], width: it.w, height: it.h, preserveAspectRatio: 'none' }));
  } else if (it.type === 'hl' || it.type === 'white') {
    const r = el('rect', { ...box(it), fill: it.type === 'hl' ? it.color : '#fff' });
    if (it.type === 'hl') r.setAttribute('style', 'fill-opacity:.35;mix-blend-mode:multiply');
    g.append(r);
  } else {
    const d = penPath(it.pts);
    g.append(
      el('path', { d, fill: 'none', stroke: 'transparent', 'stroke-width': Math.max(it.w, 10 / scale), 'stroke-linecap': 'round' }),
      el('path', { d, fill: 'none', stroke: it.color, 'stroke-width': it.w, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }),
    );
  }
  return g;
}

function drawItems(key) {
  const view = views.get(key), p = pageOf(key);
  if (!view || !p) return;
  view.layer.replaceChildren();
  for (const it of p.items) {
    if (editing && editing.id === it.id) continue;
    const g = itemNode(it, view.scale);
    view.layer.append(g);
    const picked = selected && selected.id === it.id;
    if (it.type !== 'text' && !picked) continue;
    const b = g.getBBox();
    const around = { x: b.x, y: b.y, width: b.width, height: b.height, fill: 'transparent' };
    // the whole box of a text can be taken hold of, not only the letters
    if (it.type === 'text') g.prepend(el('rect', around));
    if (picked) {
      const dash = 4 / view.scale;
      g.append(el('rect', { ...around, fill: 'none', stroke: '#0b6e5f', 'stroke-width': 1.5 / view.scale, 'stroke-dasharray': dash, 'pointer-events': 'none' }));
      if (it.type === 'image') g.append(el('circle', { class: 'handle', cx: it.w, cy: it.h, r: 6 / view.scale, fill: '#0b6e5f' }));
    }
  }
}

function select(next) {
  const was = selected;
  selected = next;
  if (was) drawItems(was.key);
  if (next) drawItems(next.key);
  const it = itemOf(next);
  if (it && it.color) $('#color').value = it.color;
  if (it && (it.type === 'text' || it.type === 'pen')) sizes(it.type, it.type === 'text' ? it.size : it.w);
  buttons();
}

function removeSelected() {
  const it = itemOf(selected);
  if (!it) return;
  remember();
  const p = pageOf(selected.key);
  p.items = p.items.filter(i => i !== it);
  select(null);
  drawItems(p.key);
}

function undo() {
  commit();
  const last = undoList.pop();
  if (last === undefined) return;
  pages = JSON.parse(last);
  selected = null;
  dirty = undoList.length > 0;
  layout();
}

// ---------------------------------------------------------------- the pointer
function point(e, view) {
  const r = view.svg.getBoundingClientRect();
  return view.vp.convertToPdfPoint(e.clientX - r.left, e.clientY - r.top);
}

function press(e, key) {
  if (e.button !== 0) return;
  e.preventDefault();
  const view = views.get(key), p = pageOf(key), at = point(e, view), angle = view.vp.rotation;
  // a click somewhere else first finishes the text being typed
  if (editing) { commit(); if (tool === 'text') return; }

  if (placing) {
    const w = Math.min(placing.width, viewport(p, 1).width * 0.8), h = w * placing.ratio, [s, c] = sinCos(angle);
    remember();
    const it = { id: nextId++, type: 'image', img: placing.img, w, h, angle, x: at[0] - c * w / 2 - s * h / 2, y: at[1] - s * w / 2 + c * h / 2 };
    p.items.push(it);
    stopPlacing();
    setTool('select');
    select({ key, id: it.id });
    return;
  }

  const node = e.target.closest('[data-id]');
  const hit = node && p.items.find(i => i.id === Number(node.dataset.id));
  const before = JSON.stringify(pages);

  if (tool === 'text') {
    if (hit && hit.type === 'text') write(key, hit, before);
    else {
      const it = { id: nextId++, type: 'text', x: at[0], y: at[1], angle, size: size.text, color: color.text, text: '' };
      p.items.push(it);
      write(key, it, before);
    }
    return;
  }

  let move;
  let done = () => {};
  if (tool === 'hl' || tool === 'white') {
    const it = { id: nextId++, type: tool, x1: at[0], y1: at[1], x2: at[0], y2: at[1] };
    if (tool === 'hl') it.color = color.hl;
    p.items.push(it);
    move = now => { it.x2 = now[0]; it.y2 = now[1]; };
    done = () => {
      const b = box(it);
      if (b.width < 3 || b.height < 3) p.items.splice(p.items.indexOf(it), 1);
      else {
        remember(before);
        if (it.type === 'white') say('Cover hides text but does not remove it from the file.');
      }
    };
  } else if (tool === 'pen') {
    const it = { id: nextId++, type: 'pen', pts: [at], color: color.pen, w: size.pen };
    p.items.push(it);
    move = now => { it.pts.push(now); };
    done = () => remember(before);
  } else {
    if (!hit) { select(null); return; }
    const resize = e.target.classList.contains('handle');
    const start = structuredClone(hit);
    select({ key, id: hit.id });
    let moved = false;
    move = now => {
      const dx = now[0] - at[0], dy = now[1] - at[1];
      if (!moved && Math.hypot(dx, dy) * view.scale < 3) return;
      moved = true;
      if (resize) {
        const [s, c] = sinCos(start.angle);
        hit.w = Math.max(12, c * (now[0] - start.x) + s * (now[1] - start.y));
        hit.h = hit.w * start.h / start.w;
      } else if (start.type === 'pen') hit.pts = start.pts.map(q => [q[0] + dx, q[1] + dy]);
      else if (start.x1 !== undefined) Object.assign(hit, { x1: start.x1 + dx, x2: start.x2 + dx, y1: start.y1 + dy, y2: start.y2 + dy });
      else Object.assign(hit, { x: start.x + dx, y: start.y + dy });
    };
    done = () => { if (moved) remember(before); };
  }
  drawItems(key);

  const svg = view.svg;
  svg.setPointerCapture(e.pointerId);
  const onMove = ev => { move(point(ev, view)); drawItems(key); };
  const onUp = () => {
    svg.removeEventListener('pointermove', onMove);
    svg.removeEventListener('pointerup', onUp);
    svg.removeEventListener('pointercancel', onUp);
    done();
    drawItems(key);
  };
  svg.addEventListener('pointermove', onMove);
  svg.addEventListener('pointerup', onUp);
  svg.addEventListener('pointercancel', onUp);
}

// Double click on a text, with the Select tool, changes its words.
list.addEventListener('dblclick', e => {
  const sheet = e.target.closest('.sheet');
  if (!sheet || tool !== 'select') return;
  const key = sheet.dataset.key, p = pageOf(key);
  const it = selected && itemOf(selected);
  if (it && it.type === 'text' && p.items.includes(it)) write(key, it, JSON.stringify(pages));
});

// ---------------------------------------------------------------- typing
function write(key, it, before) {
  const view = views.get(key);
  const area = document.createElement('textarea');
  area.value = it.text;
  area.spellcheck = false;
  area.setAttribute('aria-label', 'Text');
  const [x, y] = view.vp.convertToViewportPoint(it.x, it.y);
  Object.assign(area.style, { left: `${x}px`, top: `${y}px`, fontSize: `${it.size * view.scale}px`, color: it.color });
  const grow = () => {
    const lines = area.value.split('\n');
    const ctx = view.canvas.getContext('2d');
    ctx.save();
    ctx.font = `${it.size * view.scale}px ${FONT}`;
    const wide = Math.max(...lines.map(l => ctx.measureText(l).width));
    ctx.restore();
    area.style.width = `${wide + it.size * view.scale * 2}px`;
    area.style.height = `${lines.length * 1.2 * it.size * view.scale + 4}px`;
  };
  editing = { key, id: it.id, area, before, was: it.text };
  selected = null;
  view.sheet.append(area);
  grow();
  drawItems(key);
  area.addEventListener('input', grow);
  area.addEventListener('blur', e => {
    const to = e.relatedTarget?.id;
    commit();
    // going to the colour or size box: they then change the text just typed
    if ((to === 'color' || to === 'size') && itemOf({ key, id: it.id })) select({ key, id: it.id });
  });
  area.addEventListener('keydown', e => { if (e.key === 'Escape') { e.preventDefault(); commit(); } });
  area.focus();
  buttons();
}

function commit() {
  if (!editing) return;
  const { key, id, area, before, was } = editing;
  editing = null;
  const p = pageOf(key), it = p?.items.find(i => i.id === id);
  const text = area.value.replace(/\t/g, '    ').replace(/\s+$/, '');
  area.remove();
  if (!it) return;
  if (!text.trim()) p.items = p.items.filter(i => i !== it);
  else it.text = text;
  if (text !== was && (was || text.trim())) remember(before);
  drawItems(key);
  buttons();
}

// ---------------------------------------------------------------- tools
function sizes(kind, value) {
  const s = $('#size');
  s.replaceChildren(...SIZES[kind].map(n => new Option(String(n), String(n))));
  s.value = String(value);
}

function setTool(t) {
  commit();
  tool = t;
  document.body.dataset.tool = t;
  document.querySelectorAll('.tool').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.t === t)));
  if (t !== 'select') select(null);
  if (color[t]) $('#color').value = color[t];
  if (t === 'pen') sizes('pen', size.pen);
  else if (t === 'text' || t === 'select') sizes('text', size.text);
  buttons();
}

function buttons() {
  const none = pages.length === 0;
  document.querySelectorAll('.need').forEach(b => { b.disabled = none; });
  if (!none) {
    $('#undo').disabled = undoList.length === 0;
    $('#del').disabled = !selected;
  }
}

function stopPlacing() {
  placing = null;
  document.body.classList.remove('placing');
  say('');
}

document.querySelectorAll('.tool').forEach(b => b.addEventListener('click', () => { stopPlacing(); setTool(b.dataset.t); }));

$('#color').addEventListener('change', e => {
  const it = itemOf(selected), v = e.target.value;
  const kind = it ? it.type : tool === 'select' ? 'text' : tool;
  if (color[kind]) color[kind] = v;
  if (!it || !it.color) return;
  remember();
  it.color = v;
  drawItems(selected.key);
});
$('#size').addEventListener('change', e => {
  const it = itemOf(selected), v = Number(e.target.value);
  const kind = it ? it.type : tool === 'pen' ? 'pen' : 'text';
  if (!size[kind]) return;
  size[kind] = v;
  if (!it) return;
  remember();
  if (kind === 'pen') it.w = v;
  else it.size = v;
  drawItems(selected.key);
});

$('#undo').addEventListener('click', undo);
$('#del').addEventListener('click', removeSelected);
$('#zin').addEventListener('click', () => { commit(); zoom = Math.min(4, zoom * 1.25); layout(); });
$('#zout').addEventListener('click', () => { commit(); zoom = Math.max(0.3, zoom / 1.25); layout(); });

let resizeTimer;
window.addEventListener('resize', () => { clearTimeout(resizeTimer); resizeTimer = setTimeout(() => { commit(); if (pages.length) layout(); }, 200); });

document.addEventListener('keydown', e => {
  if (e.target.closest('textarea,input,select,dialog')) return;
  const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
  if (ctrl && k === 'z') { e.preventDefault(); undo(); }
  else if (ctrl && k === 's') { e.preventDefault(); save(); }
  else if (ctrl && k === 'o') { e.preventDefault(); askOpen(); }
  else if (e.key === 'Delete' || e.key === 'Backspace') { if (selected) { e.preventDefault(); removeSelected(); } }
  else if (e.key === 'Escape') { stopPlacing(); select(null); }
});

// ---------------------------------------------------------------- opening
async function read(file) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  // the file has to be one that can also be written again: not locked, not broken
  await window.PDFLib.PDFDocument.load(bytes, { updateMetadata: false });
  const doc = await pdfjs.getDocument({ data: bytes.slice(), useWasm: false, wasmUrl: '/pdf/', useSystemFonts: true }).promise;
  const list = [];
  for (let i = 1; i <= doc.numPages; i++) list.push(await doc.getPage(i));
  return { bytes, pages: list };
}

async function load(files, append) {
  commit();
  say('Opening…', true);
  let failed = false;
  for (const file of files) {
    let source;
    try { source = await read(file); } catch (e) {
      console.warn(e);
      failed = true;
      continue;
    }
    if (!append) {
      sources = [];
      pages = [];
      undoList = [];
      selected = null;
      dirty = false;
      zoom = 1;
      main.scrollTop = 0;
      name = file.name.replace(/\.pdf$/i, '') || 'document';
      document.title = file.name;
    } else remember();
    const src = sources.push(source) - 1;
    source.pages.forEach((_, index) => pages.push({ key: `p${nextId++}`, src, index, rot: 0, items: [] }));
    append = true;
  }
  stopPlacing();
  layout();
  say(failed ? 'This PDF is locked or damaged, so it cannot be edited here.' : '');
}

let wanted = null;
function askOpen() {
  if (dirty) {
    wanted = null;
    $('#dropbox').showModal();
  } else $('#fpdf').click();
}
$('#keep').addEventListener('click', () => $('#dropbox').close());
$('#discard').addEventListener('click', () => {
  $('#dropbox').close();
  if (wanted) load([wanted], false);
  else $('#fpdf').click();
});
$('#open').addEventListener('click', askOpen);
$('#open2').addEventListener('click', askOpen);
$('#add').addEventListener('click', () => $('#fadd').click());
$('#fpdf').addEventListener('change', e => { const f = [...e.target.files]; e.target.value = ''; if (f.length) load(f, false); });
$('#fadd').addEventListener('change', e => { const f = [...e.target.files]; e.target.value = ''; if (f.length) load(f, true); });

window.addEventListener('dragover', e => e.preventDefault());
window.addEventListener('drop', e => {
  e.preventDefault();
  const files = [...(e.dataTransfer?.files || [])];
  const pdfs = files.filter(f => f.type === 'application/pdf' || /\.pdf$/i.test(f.name));
  if (pdfs.length) {
    if (dirty) { wanted = pdfs[0]; $('#dropbox').showModal(); }
    else load(pdfs, false);
  } else if (pages.length && files[0]?.type.startsWith('image/')) picture(files[0]);
});

// ---------------------------------------------------------------- pictures and signatures
function hold(url, width, ratio) {
  commit();
  setTool('select');
  placing = { img: images.push(url) - 1, width, ratio };
  document.body.classList.add('placing');
  say('Click the page to place it.', true);
}

async function picture(file, width) {
  try {
    const bmp = await createImageBitmap(file);
    const k = Math.min(1, 2000 / Math.max(bmp.width, bmp.height));
    const c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(bmp.width * k));
    c.height = Math.max(1, Math.round(bmp.height * k));
    c.getContext('2d').drawImage(bmp, 0, 0, c.width, c.height);
    const url = file.type === 'image/jpeg' ? c.toDataURL('image/jpeg', 0.92) : c.toDataURL('image/png');
    hold(url, width || Math.min(c.width * 0.75, 320), c.height / c.width);
  } catch (e) {
    console.warn(e);
    say('This picture could not be opened.');
  }
}

let forSign = false;
$('#pic').addEventListener('click', () => { forSign = false; $('#fimg').click(); });
$('#fimg').addEventListener('change', e => { const f = e.target.files[0]; e.target.value = ''; if (f) picture(f, forSign ? 160 : 0); });

const pad = $('#pad'), ink = pad.getContext('2d');
let drawnBox = null;
function clearPad() {
  ink.clearRect(0, 0, pad.width, pad.height);
  drawnBox = null;
}
pad.addEventListener('pointerdown', e => {
  e.preventDefault();
  const at = ev => {
    const r = pad.getBoundingClientRect();
    return [(ev.clientX - r.left) * pad.width / r.width, (ev.clientY - r.top) * pad.height / r.height];
  };
  const grow = ([x, y]) => {
    drawnBox = drawnBox || [x, y, x, y];
    drawnBox = [Math.min(drawnBox[0], x), Math.min(drawnBox[1], y), Math.max(drawnBox[2], x), Math.max(drawnBox[3], y)];
  };
  let last = at(e);
  const line = next => {
    ink.strokeStyle = '#14214f';
    ink.lineWidth = 6;
    ink.lineCap = ink.lineJoin = 'round';
    ink.beginPath();
    ink.moveTo(...last);
    ink.lineTo(...next);
    ink.stroke();
    grow(next);
    last = next;
  };
  grow(last);
  line(last);
  pad.setPointerCapture(e.pointerId);
  const move = ev => line(at(ev));
  const up = () => { pad.removeEventListener('pointermove', move); pad.removeEventListener('pointerup', up); pad.removeEventListener('pointercancel', up); };
  pad.addEventListener('pointermove', move);
  pad.addEventListener('pointerup', up);
  pad.addEventListener('pointercancel', up);
});
$('#sign').addEventListener('click', () => { commit(); clearPad(); $('#signbox').showModal(); });
$('#signclear').addEventListener('click', clearPad);
$('#signno').addEventListener('click', () => $('#signbox').close());
$('#signfile').addEventListener('click', () => { $('#signbox').close(); forSign = true; $('#fimg').click(); });
$('#signok').addEventListener('click', () => {
  if (!drawnBox) return;
  const x = Math.max(0, drawnBox[0] - 8), y = Math.max(0, drawnBox[1] - 8);
  const w = Math.min(pad.width, drawnBox[2] + 8) - x, h = Math.min(pad.height, drawnBox[3] + 8) - y;
  const c = document.createElement('canvas');
  c.width = Math.round(w);
  c.height = Math.round(h);
  c.getContext('2d').drawImage(pad, x, y, w, h, 0, 0, c.width, c.height);
  $('#signbox').close();
  hold(c.toDataURL('image/png'), Math.min(180, Math.max(40, w * 0.3)), h / w);
});

// ---------------------------------------------------------------- saving
const rgbOf = (L, hex) => L.rgb(...[1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255));

// A picture at its place: pdf-lib turns it around its lower left corner.
function stamp(L, page, img, it, w, h) {
  const [s, c] = sinCos(it.angle);
  page.drawImage(img, { x: it.x + h * s, y: it.y - h * c, width: w, height: h, rotate: L.degrees(it.angle) });
}

// Letters the built-in PDF font does not have (Bangla, Hindi, Arabic, Chinese…) are drawn by the computer's own
// fonts into a picture of the text.
function textPicture(it, lines) {
  const k = 4, c = document.createElement('canvas'), ctx = c.getContext('2d');
  const font = `${it.size * k}px ${FONT}`;
  ctx.font = font;
  c.width = Math.ceil(Math.max(...lines.map(l => ctx.measureText(l).width)) + it.size * k * 0.3);
  c.height = Math.ceil((lines.length * 1.2 + 0.3) * it.size * k);
  ctx.font = font;
  ctx.fillStyle = it.color;
  lines.forEach((l, i) => ctx.fillText(l, 0, (0.8 + i * 1.2) * it.size * k));
  return { url: c.toDataURL('image/png'), w: c.width / k, h: c.height / k };
}

async function put(L, out, page, it, font, embedded) {
  if (it.type === 'text') {
    const lines = it.text.split('\n');
    const plain = lines.every(l => { try { font.encodeText(l); return true; } catch { return false; } });
    if (!plain) {
      const pic = textPicture(it, lines);
      stamp(L, page, await out.embedPng(pic.url), it, pic.w, pic.h);
      return;
    }
    const [s, c] = sinCos(it.angle);
    lines.forEach((line, i) => {
      const down = (0.8 + i * 1.2) * it.size;
      if (line) page.drawText(line, { x: it.x + down * s, y: it.y - down * c, size: it.size, font, color: rgbOf(L, it.color), rotate: L.degrees(it.angle) });
    });
  } else if (it.type === 'image') {
    if (!embedded.has(it.img)) {
      const url = images[it.img];
      embedded.set(it.img, url.startsWith('data:image/jpeg') ? await out.embedJpg(url) : await out.embedPng(url));
    }
    stamp(L, page, embedded.get(it.img), it, it.w, it.h);
  } else if (it.type === 'hl') {
    page.drawRectangle({ ...box(it), color: rgbOf(L, it.color), opacity: 0.35, blendMode: L.BlendMode.Multiply });
  } else if (it.type === 'white') {
    page.drawRectangle({ ...box(it), color: L.rgb(1, 1, 1) });
  } else {
    page.pushOperators(L.pushGraphicsState(), L.setLineJoin(L.LineJoinStyle.Round));
    // an SVG path counts downwards, so the heights are turned around
    page.drawSvgPath(penPath(it.pts.map(p => [p[0], -p[1]])), { x: 0, y: 0, borderColor: rgbOf(L, it.color), borderWidth: it.w, borderLineCap: L.LineCapStyle.Round });
    page.pushOperators(L.popGraphicsState());
  }
}

async function build() {
  const L = window.PDFLib;
  // the first file with all its pages in their places is changed directly, which keeps its form fields and bookmarks
  const asOpened = pages.length === sources[0].pages.length && pages.every((p, i) => p.src === 0 && p.index === i);
  let out;
  if (asOpened) out = await L.PDFDocument.load(sources[0].bytes);
  else {
    out = await L.PDFDocument.create();
    const copies = new Map();
    for (let s = 0; s < sources.length; s++) {
      const mine = pages.filter(p => p.src === s);
      if (!mine.length) continue;
      const from = await L.PDFDocument.load(sources[s].bytes);
      const got = await out.copyPages(from, mine.map(p => p.index));
      mine.forEach((p, i) => copies.set(p.key, got[i]));
    }
    pages.forEach(p => out.addPage(copies.get(p.key)));
  }
  const font = await out.embedFont(L.StandardFonts.Helvetica);
  const embedded = new Map();
  for (let n = 0; n < pages.length; n++) {
    const p = pages[n], page = out.getPage(n);
    if (p.rot) page.setRotation(L.degrees((page.getRotation().angle + p.rot) % 360));
    for (const it of p.items) await put(L, out, page, it, font, embedded);
  }
  return out.save();
}

let last = null, saving = false;
async function save() {
  commit();
  if (saving || !pages.length) return;
  saving = true;
  say('Saving…', true);
  try {
    const blob = new Blob([await build()], { type: 'application/pdf' });
    if (last) URL.revokeObjectURL(last);
    last = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = last;
    a.download = `${name}-edited.pdf`;
    document.body.append(a);
    a.click();
    a.remove();
    dirty = false;
    say('Your copy goes to Downloads.');
  } catch (e) {
    console.warn(e);
    say('The copy could not be saved.');
  }
  saving = false;
}
$('#save').addEventListener('click', save);

sizes('text', size.text);
buttons();
