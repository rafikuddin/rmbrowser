// The PDF editor of RM Browser (about:pdf). pdf.js draws the pages, what the person adds is kept as a list of items
// per page in the page's own units (points, origin bottom-left), and pdf-lib writes them into a copy of the file.
// The file is read here and nothing is sent anywhere: the page's security policy allows requests to the editor's own
// origin only. A file opened from the computer comes from there by a token, and "Save" hands it back to the browser.
import * as pdfjs from '/pdf/pdf.min.mjs';
import { lines } from '/pdf/lines.mjs';
import { stripText, sweep } from '/pdf/strip.mjs';
import { arrange } from '/pdf/text.mjs';
import { FULL, findPictures, boxOf, upright, turnPicture, within, corners, drawMatrix, cutTo, asItWas } from '/pdf/pictures.mjs';

pdfjs.GlobalWorkerOptions.workerSrc = '/pdf/pdf.worker.min.mjs';

const $ = s => document.querySelector(s);
const NS = 'http://www.w3.org/2000/svg';
const FONT = 'Helvetica, Arial, sans-serif';
const main = $('#main'), list = $('#pages');

let sources = [];   // { bytes, pages: [pdf.js pages], text and pics: [lines and pictures of each page, once asked for] }
let pages = [];     // { key, src, index, rot, items }: plain data, so that Undo can keep copies of it
const images = [];  // data: addresses of pictures and signatures, items point into it
let tool = 'select';
let selected = null;   // { key, id }
let placing = null;    // { img, width, ratio }: a picture that waits for a click on a page
let editing = null;    // the open text box
let cropping = null;   // { key, id }: the picture that waits for the part to keep to be drawn
let replacing = null;  // { key, id }: the picture that waits for another one to be chosen
let undoList = [];
let dirty = false;
let clean = '[]';        // the pages as they were opened or last saved
// the token of the file on this computer that is open, which "Save" writes to (none for a dropped file)
let file = new URLSearchParams(location.search).get('file');
let dialog = !!window.ipc;   // the browser can show the system's window for choosing a file
const tell = what => window.ipc?.postMessage('rmpdf:' + what);
let zoom = 1;
let nextId = 1;
let name = 'document';

const color = { select: '#111111', text: '#111111', hl: '#ffd400', pen: '#1a47c8' };
const size = { text: 14, pen: 2, erase: 16 };
const SIZES = { text: [8, 10, 12, 14, 18, 24, 32, 48, 72], pen: [1, 2, 4, 8, 14], erase: [6, 10, 16, 24, 40] };
const style = { family: 'sans', bold: false, italic: false, underline: false, align: 'left' }; // of the next new text
const FAMILIES = { sans: FONT, serif: '"Times New Roman", Times, serif', mono: '"Courier New", Courier, monospace' };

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

// the drawing steps to leave out: pictures of the page that were picked up and changed
const away = key => (pageOf(key)?.items || []).filter(i => i.from && i.type === 'image' && !asItWas(i)).map(i => i.from.at).sort((a, b) => a - b).join();

async function paintPage(view) {
  if (view.drawn) return;
  view.drawn = true;
  view.task?.cancel();
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  const canvas = document.createElement('canvas'); // the old one stays in sight until the new one is ready
  canvas.width = Math.floor(view.vp.width * ratio);
  canvas.height = Math.floor(view.vp.height * ratio);
  const without = view.without = away(view.key), skip = new Set(without ? without.split(',').map(Number) : []);
  const task = view.task = view.page.render({
    canvasContext: canvas.getContext('2d'),
    canvas,
    viewport: view.vp,
    transform: ratio === 1 ? null : [ratio, 0, 0, ratio, 0, 0],
    operationsFilter: skip.size ? i => !skip.has(i) : null,
  });
  try {
    await task.promise;
    if (view.task !== task) return;
    view.canvas.replaceWith(canvas);
    view.canvas = canvas;
  } catch (e) {
    if (view.task === task && e?.name !== 'RenderingCancelledException') view.drawn = false;
  }
  if (tool === 'edit' && view.drawn) findLines(view.key);
  if (tool === 'img' && view.drawn) findImages(view.key);
}

// The pictures of a page, for "Edit picture".
async function findImages(key) {
  const p = pageOf(key);
  if (!p) return;
  const source = sources[p.src];
  if (!source.pics[p.index]) {
    source.pics[p.index] = source.pages[p.index].getOperatorList().then(list => {
      const found = findPictures(list, pdfjs.OPS).filter(f => f.what && boxOf(f.m));
      source.pics[p.index] = found;
      return found;
    });
  }
  const found = await source.pics[p.index];
  if (sources[p.src] !== source || tool !== 'img') return;
  drawItems(key);
  if (!found.length && pages.length === 1) say('This page has no picture that can be changed.');
}

// The picture itself as pdf.js has read it, as an address the page can show.
async function pictureOf(page, what) {
  const img = typeof what === 'string'
    ? await new Promise((done, fail) => {
      setTimeout(() => fail(new Error('no picture')), 15000);
      (what.startsWith('g_') ? page.commonObjs : page.objs).get(what, done);
    })
    : what;
  const full = document.createElement('canvas');
  full.width = img.width;
  full.height = img.height;
  const ctx = full.getContext('2d');
  if (img.bitmap) ctx.drawImage(img.bitmap, 0, 0);
  else {
    const out = ctx.createImageData(img.width, img.height), data = img.data, row = (img.width + 7) >> 3;
    for (let y = 0, o = 0; y < img.height; y++) {
      for (let x = 0; x < img.width; x++, o += 4) {
        if (img.kind === 1) out.data.fill((data[y * row + (x >> 3)] >> (7 - (x & 7))) & 1 ? 255 : 0, o, o + 3);
        else {
          const at = (y * img.width + x) * (img.kind === 2 ? 3 : 4);
          out.data.set(data.subarray(at, at + 3), o);
        }
        out.data[o + 3] = img.kind === 3 ? data[(y * img.width + x) * 4 + 3] : 255;
      }
    }
    ctx.putImageData(out, 0, 0);
  }
  const k = Math.min(1, 2500 / Math.max(img.width, img.height));
  const c = document.createElement('canvas');
  c.width = Math.max(1, Math.round(img.width * k));
  c.height = Math.max(1, Math.round(img.height * k));
  const small = c.getContext('2d');
  small.drawImage(full, 0, 0, c.width, c.height);
  let clear = false;
  const alpha = small.getImageData(0, 0, c.width, c.height).data;
  for (let i = 3; i < alpha.length && !clear; i += 4) clear = alpha[i] < 255;
  return !clear && c.width * c.height > 250000 ? c.toDataURL('image/jpeg', 0.92) : c.toDataURL('image/png');
}

const isLifted = (p, found) => p.items.some(i => i.type === 'image' && i.from?.at === found.at);

// Picks up a picture of the page: from then on it is an item like the ones that were added.
async function lift(key, n) {
  const view = views.get(key), p = pageOf(key), source = sources[p.src], found = source.pics[p.index][n];
  let url;
  try { url = await pictureOf(source.pages[p.index], found.what); } catch (e) {
    console.warn(e);
    say('This picture could not be opened.');
    return;
  }
  if (views.get(key) !== view || pageOf(key) !== p || isLifted(p, found)) return;
  const it = upright({ id: nextId++, type: 'image', img: images.push(url) - 1, own: true, crop: [...FULL], ...boxOf(found.m) }, view.vp.rotation);
  const { x, y, w, h, angle, turn, flip } = it;
  it.from = { at: found.at, m: found.m, nth: found.nth, box: { x, y, w, h, angle, turn, flip } };
  p.items.push(it);
  select({ key, id: it.id });
}

// a picture that was only picked up and put down again is the page's own once more
function tidyLifted(keep) {
  for (const p of pages) {
    const left = p.items.filter(i => i.id === keep || !asItWas(i));
    if (left.length !== p.items.length) { p.items = left; drawItems(p.key); }
  }
}
const asSaved = list => JSON.stringify(list.map(p => ({ ...p, items: p.items.filter(i => !asItWas(i)) })));

// The lines of text of a page, for "Edit text".
async function findLines(key) {
  const p = pageOf(key);
  if (!p) return;
  const source = sources[p.src];
  if (!source.text[p.index]) {
    source.text[p.index] = source.pages[p.index].getTextContent().then(content => {
      const found = lines(content).map(l => ({ ...l, family: content.styles[l.font]?.fontFamily }));
      source.text[p.index] = found;
      return found;
    });
  }
  const found = await source.text[p.index];
  if (sources[p.src] !== source || tool !== 'edit') return;
  drawItems(key);
  if (!found.length) say('This page has no text that can be changed. It may be a scanned picture.');
}

// a place a little above (or below) the start of a line, in the page's units
const above = (at, d) => {
  const [s, c] = sinCos(at.angle);
  return [at.x - s * d, at.y + c * d];
};

// The three fonts every PDF reader has are written as real text; any other font of this computer as a picture of it.
let ruler;
const widthIn = (font, text) => {
  ruler = ruler || document.createElement('canvas').getContext('2d');
  ruler.font = font;
  return ruler.measureText(text).width;
};
const measurer = it => text => widthIn(fontOf(it, 100), text) * it.size / 100;

const fontOf = (it, px) => `${it.italic ? 'italic ' : ''}${it.bold ? 'bold ' : ''}${px}px ${FAMILIES[it.family] || (it.family ? `"${it.family}", ${FONT}` : FONT)}`;

// how much narrower or wider the look-alike font has to be to take the room the old one took; another font chosen
// for the line keeps its own widths
function narrow(it) {
  if (it.family !== it.start.family) return 1;
  const wide = widthIn(fontOf(it.start, 100), it.from.text) * it.from.size / 100;
  return wide ? Math.min(1.25, Math.max(0.75, it.from.width / wide)) : 1;
}

// a text box as it is shown; a changed line stays one line, in the room of the old one
function arranged(it, measure = measurer(it)) {
  if (it.type !== 'edit') return arrange(it.text, it.align, it.bw || 0, measure, { wraps: !!it.bw });
  const k = narrow(it);
  return arrange(it.text, it.align, it.from.width, t => measure(t) * k, { stretchLast: true });
}

// a place `along` a text and `down` from where it starts, in the page's units
const world = (it, along, down) => {
  const [s, c] = sinCos(it.angle);
  return [it.x + c * along + s * down, it.y + s * along - c * down];
};

const untouched = it => Object.entries(it.start).every(([key, value]) => it[key] === value);

// the paper colour and the ink colour of a line, read from the drawn page
function colours(view, line) {
  const ratio = view.canvas.width / view.vp.width;
  const [s, c] = sinCos(line.angle);
  const corners = [above(line, 0.9 * line.size), above({ ...line, x: line.x + c * line.width, y: line.y + s * line.width }, -0.25 * line.size)]
    .map(q => view.vp.convertToViewportPoint(...q).map(v => Math.round(v * ratio)));
  const x = Math.max(0, Math.min(corners[0][0], corners[1][0])), y = Math.max(0, Math.min(corners[0][1], corners[1][1]));
  const w = Math.max(1, Math.abs(corners[1][0] - corners[0][0])), h = Math.max(1, Math.abs(corners[1][1] - corners[0][1]));
  const [bg, paper, all] = commonest(view, x, y, w, h);
  const far = v => Math.hypot(v[1] - paper[1], v[2] - paper[2], v[3] - paper[3]);
  const most = Math.max(0, ...all.map(far));
  const ink = all.filter(v => far(v) > 0.75 * most);
  const mean = (list, i) => list.reduce((n, v) => n + v[i] * v[0], 0) / list.reduce((n, v) => n + v[0], 0);
  return {
    bg,
    color: most > 40 ? hex([1, 2, 3].map(i => mean(ink, i))) : paper[1] + paper[2] + paper[3] > 380 ? '#000000' : '#ffffff',
  };
}

const hex = rgb => '#' + rgb.map(v => Math.round(v).toString(16).padStart(2, '0')).join('');

// the shades of a part of the drawn page: the commonest as a colour, and every one with how often it occurs
function commonest(view, x, y, w, h) {
  let data = [];
  try { data = view.canvas.getContext('2d').getImageData(Math.max(0, x), Math.max(0, y), w, h).data; } catch (e) { console.warn(e); }
  const shades = new Map();
  for (let i = 0; i < data.length; i += 4) {
    if (!data[i + 3]) continue; // beyond the edge of the page
    const k = (data[i] >> 3) << 10 | (data[i + 1] >> 3) << 5 | data[i + 2] >> 3;
    const v = shades.get(k) || [0, 0, 0, 0];
    v[0]++; v[1] += data[i]; v[2] += data[i + 1]; v[3] += data[i + 2];
    shades.set(k, v);
  }
  const all = [...shades.values()].map(v => [v[0], v[1] / v[0], v[2] / v[0], v[3] / v[0]]);
  const paper = all.sort((a, b) => b[0] - a[0])[0] || [1, 255, 255, 255];
  return [hex([paper[1], paper[2], paper[3]]), paper, all];
}

// a change to a line of the page's own text, begun as the line itself
function editOf(view, line) {
  let font;
  try { font = view.page.commonObjs.get(line.font); } catch { font = null; }
  const full = font?.name || '';
  const family = /mono|courier|consol/i.test(full) || line.family === 'monospace' ? 'mono'
    : /arial|helvetica|calibri|verdana|sans/i.test(full) ? 'sans'
    : /times|roman|georgia|cambria|serif|book/i.test(full) || line.family === 'serif' ? 'serif' : 'sans';
  const { x, y, angle, size, width, text } = line;
  const begun = {
    x, y, size, text, family,
    bold: !!font?.bold || /bold|black|heavy/i.test(full),
    italic: !!font?.italic || /italic|oblique/i.test(full),
    underline: false,
    align: 'left',
  };
  const { bg, color } = colours(view, line);
  return { id: nextId++, type: 'edit', angle, ...begun, color, bg, start: { ...begun, color }, from: { x, y, angle, size, width, text } };
}

// the colour of the paper around a place, which the eraser paints with
function paperAt(view, at, width) {
  const ratio = view.canvas.width / view.vp.width;
  const [x, y] = view.vp.convertToViewportPoint(...at).map(v => v * ratio);
  const half = Math.round(Math.max(24, width * view.scale) * ratio);
  return commonest(view, Math.round(x) - half, Math.round(y) - half, 2 * half, 2 * half)[0];
}

const isEdited = (p, line) => p.items.some(i => i.type === 'edit' && Math.abs(i.from.x - line.x) < 0.5 && Math.abs(i.from.y - line.y) < 0.5);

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
  cropping = null;
  document.body.classList.remove('cropping');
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
    const view = { key: p.key, page: sources[p.src].pages[p.index], sheet, canvas, svg, layer, vp, scale, drawn: false };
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

// the words of a text or of a changed line, with their underlines
function words(it, baseline) {
  const a = arranged(it), k = it.type === 'edit' ? narrow(it) : 1;
  const out = a.pieces.map(p => {
    const text = el('text', { fill: it.color, transform: `translate(${p.x} ${baseline(p.line)}) scale(${k} 1)` });
    text.setAttribute('style', `font:${fontOf(it, it.size)};white-space:pre`);
    text.textContent = p.text;
    return text;
  });
  if (it.underline) out.push(...a.under.map(u => el('rect', { x: u.x, y: baseline(u.line) + 0.1 * it.size, width: u.width, height: it.size / 16, fill: it.color })));
  return out;
}

function itemNode(it, scale) {
  const g = el('g', { 'data-id': it.id });
  const typing = editing && editing.id === it.id;
  if (it.type === 'edit') {
    const from = it.from;
    g.append(el('rect', { x: -0.5, y: -0.95 * from.size, width: from.width + 1, height: 1.25 * from.size, fill: it.bg, transform: placed(from) }));
    if (it.text && !typing) {
      const line = el('g', { transform: placed(it) });
      line.append(...words(it, () => 0));
      g.append(line);
    }
  } else if (it.type === 'text') {
    g.setAttribute('transform', placed(it));
    if (!typing) g.append(...words(it, n => (0.8 + n * 1.2) * it.size));
  } else if (it.type === 'image') {
    g.setAttribute('transform', placed(it));
    if (it.gone) return g;
    if (asItWas(it)) {
      // the page itself still shows it; this only takes the pointer
      g.append(el('rect', { width: it.w, height: it.h, fill: 'transparent' }));
    } else {
      const pic = el('image', { href: images[it.img], width: 100, height: 100, preserveAspectRatio: 'none', transform: `scale(${it.w} ${it.h}) matrix(${within(it).join(' ')}) scale(.01)` });
      g.append(el('svg', { width: it.w, height: it.h, overflow: 'hidden' }, pic));
    }
  } else if (it.type === 'hl' || it.type === 'white') {
    const r = el('rect', { ...box(it), fill: it.type === 'hl' ? it.color : '#fff' });
    if (it.type === 'hl') r.setAttribute('style', 'fill-opacity:.35;mix-blend-mode:multiply');
    g.append(r);
  } else {
    const d = penPath(it.pts);
    if (it.type === 'pen') g.append(el('path', { d, fill: 'none', stroke: 'transparent', 'stroke-width': Math.max(it.w, 10 / scale), 'stroke-linecap': 'round' }));
    g.append(el('path', { d, fill: 'none', stroke: it.color, 'stroke-width': it.w, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }));
  }
  return g;
}

// the page's own pictures first, then changed lines, then everything added (the saved file has the same order)
const rank = it => (it.type === 'image' && it.from ? 0 : it.type === 'edit' ? 1 : 2);
const inOrder = items => [...items].sort((a, b) => rank(a) - rank(b));

function drawItems(key) {
  const view = views.get(key), p = pageOf(key);
  if (!view || !p) return;
  view.layer.replaceChildren();
  if (tool === 'edit') {
    const found = sources[p.src].text[p.index];
    if (Array.isArray(found)) {
      found.forEach((l, i) => {
        if (isEdited(p, l)) return;
        view.layer.append(el('rect', { class: 'line', 'data-line': i, x: 0, y: -0.95 * l.size, width: l.width, height: 1.25 * l.size, transform: placed(l), 'stroke-width': 1 / view.scale, 'stroke-dasharray': 3 / view.scale }));
      });
    }
  }
  if (view.drawn && view.without !== away(key)) { view.drawn = false; paintPage(view); }
  if (tool === 'img' && Array.isArray(sources[p.src].pics[p.index])) {
    sources[p.src].pics[p.index].forEach((found, n) => {
      if (isLifted(p, found)) return;
      const b = boxOf(found.m);
      view.layer.append(el('rect', { class: 'line pic', 'data-pic': n, width: b.w, height: b.h, transform: placed(b), 'stroke-width': 1.5 / view.scale, 'stroke-dasharray': 5 / view.scale }));
    });
  }
  for (const it of inOrder(p.items)) {
    if (it.gone) continue;
    const g = itemNode(it, view.scale);
    view.layer.append(g);
    const picked = selected && selected.id === it.id;
    const typing = editing && editing.id === it.id;
    if (typing || (it.type !== 'text' && !picked)) continue;
    let b;
    if (it.type === 'text') {
      const a = arranged(it);
      b = { x: 0, y: 0, width: a.width, height: a.lines * 1.2 * it.size };
    } else if (it.type === 'image') b = { x: 0, y: 0, width: it.w, height: it.h };
    else b = g.getBBox();
    const around = { x: b.x, y: b.y, width: b.width, height: b.height, fill: 'transparent' };
    // the whole box of a text can be taken hold of, not only the letters
    if (it.type === 'text') g.prepend(el('rect', around));
    if (picked) {
      const dash = 4 / view.scale;
      g.append(el('rect', { ...around, fill: 'none', stroke: '#0b6e5f', 'stroke-width': 1.5 / view.scale, 'stroke-dasharray': dash, 'pointer-events': 'none' }));
      // the dot at the side of a text sets how wide its box is, that of a picture its size
      if (it.type === 'image') g.append(el('circle', { class: 'handle', cx: it.w, cy: it.h, r: 6 / view.scale, fill: '#0b6e5f' }));
      if (it.type === 'text') g.append(el('circle', { class: 'handle wide', cx: b.width, cy: b.height / 2, r: 6 / view.scale, fill: '#0b6e5f' }));
    }
  }
}

function select(next) {
  const was = selected;
  selected = next;
  if (cropping && cropping.id !== next?.id) stopCropping();
  tidyLifted(next?.id);
  if (was) drawItems(was.key);
  if (next) drawItems(next.key);
  const it = itemOf(next);
  if (it && it.color) $('#color').value = it.color;
  if (it && (it.type === 'text' || it.type === 'edit')) sizes('text', it.size);
  if (it && (it.type === 'pen' || it.type === 'erase')) sizes(it.type, it.w);
  buttons();
}

function removeSelected() {
  const it = itemOf(selected);
  if (!it) return;
  remember();
  const p = pageOf(selected.key);
  // a picture of the page has to be remembered as deleted; anything added is simply dropped
  if (it.from && it.type === 'image') it.gone = true;
  else p.items = p.items.filter(i => i !== it);
  select(null);
  drawItems(p.key);
}

function undo() {
  commit();
  const last = undoList.pop();
  if (last === undefined) return;
  pages = JSON.parse(last);
  selected = null;
  pages.forEach(p => { p.items = p.items.filter(i => !asItWas(i)); });
  dirty = asSaved(pages) !== clean;
  layout();
}

// ---------------------------------------------------------------- the pointer
function point(e, view) {
  const r = view.svg.getBoundingClientRect();
  return view.vp.convertToPdfPoint(e.clientX - r.left, e.clientY - r.top);
}

// follows the pointer until it is let go
function follow(view, e, move, done) {
  const svg = view.svg;
  svg.setPointerCapture(e.pointerId);
  const onMove = ev => move(ev);
  const onUp = ev => {
    svg.removeEventListener('pointermove', onMove);
    svg.removeEventListener('pointerup', onUp);
    svg.removeEventListener('pointercancel', onUp);
    done(ev);
  };
  svg.addEventListener('pointermove', onMove);
  svg.addEventListener('pointerup', onUp);
  svg.addEventListener('pointercancel', onUp);
}

// a new text: a click starts one that is as wide as its words, a drag one that wraps in a box of that width
function newText(e, view, p, at, angle) {
  const before = JSON.stringify(pages);
  const [s, c] = sinCos(angle);
  const along = now => c * (now[0] - at[0]) + s * (now[1] - at[1]);
  const guide = el('rect', { x: 0, y: 0, width: 0, height: 1.2 * size.text, fill: 'none', stroke: '#0b6e5f', 'stroke-width': 1 / view.scale, 'stroke-dasharray': 3 / view.scale, transform: placed({ x: at[0], y: at[1], angle }) });
  view.layer.append(guide);
  follow(view, e, ev => {
    const d = along(point(ev, view));
    guide.setAttribute('x', Math.min(0, d));
    guide.setAttribute('width', Math.abs(d));
  }, ev => {
    guide.remove();
    const d = along(point(ev, view));
    const it = { id: nextId++, type: 'text', x: at[0], y: at[1], angle, size: size.text, color: color.text, text: '', ...style };
    if (Math.abs(d) * view.scale > 24) {
      it.bw = Math.abs(d);
      if (d < 0) Object.assign(it, { x: at[0] + c * d, y: at[1] + s * d });
    }
    p.items.push(it);
    // "centre" and the like need a box: without a dragged one, that is the page between its margins
    if (!it.bw && it.align !== 'left') alignText(it, p, it.align);
    write(p.key, it, before);
  });
}

// The eraser: what the person added goes as a whole; on the page itself it paints with the colour of the paper.
function erase(e, view, p, at) {
  const before = JSON.stringify(pages);
  const added = node => {
    const id = Number(node?.closest?.('[data-id]')?.dataset.id);
    return p.items.find(i => i.id === id && i.type !== 'erase');
  };
  const drop = it => { p.items = p.items.filter(i => i !== it); drawItems(p.key); };
  const first = added(e.target);
  const done = () => { if (JSON.stringify(pages) !== before) remember(before); };
  if (first) {
    drop(first);
    follow(view, e, ev => { const it = added(document.elementFromPoint(ev.clientX, ev.clientY)); if (it) drop(it); }, done);
    return;
  }
  const it = { id: nextId++, type: 'erase', pts: [at], color: paperAt(view, at, size.erase), w: size.erase };
  p.items.push(it);
  drawItems(p.key);
  follow(view, e, ev => { it.pts.push(point(ev, view)); drawItems(p.key); }, done);
}

function press(e, key) {
  if (e.button !== 0) return;
  e.preventDefault();
  const view = views.get(key), p = pageOf(key), at = point(e, view), angle = view.vp.rotation;
  // a click somewhere else first finishes the text being typed
  if (editing) { commit(); if (tool === 'text') return; }
  if (cropping) { crop(e, view, p, at); return; }
  if (selected && tool !== 'select' && tool !== 'img') select(null);

  if (placing) {
    const w = Math.min(placing.width, viewport(p, 1).width * 0.8), h = w * placing.ratio, [s, c] = sinCos(angle);
    remember();
    const it = { id: nextId++, type: 'image', img: placing.img, turn: 0, flip: false, crop: [...FULL], w, h, angle, x: at[0] - c * w / 2 - s * h / 2, y: at[1] - s * w / 2 + c * h / 2 };
    p.items.push(it);
    stopPlacing();
    setTool('select');
    select({ key, id: it.id });
    return;
  }

  if (tool === 'erase') { erase(e, view, p, at); return; }

  const node = e.target.closest('[data-id]');
  const hit = node && p.items.find(i => i.id === Number(node.dataset.id));
  const before = JSON.stringify(pages);

  if (tool === 'edit') {
    if (hit && hit.type === 'edit') write(key, hit, before);
    else if (e.target.dataset.line !== undefined) {
      const it = editOf(view, sources[p.src].text[p.index][Number(e.target.dataset.line)]);
      p.items.push(it);
      write(key, it, before);
    }
    return;
  }

  if (tool === 'img' && e.target.dataset.pic !== undefined) { lift(key, Number(e.target.dataset.pic)); return; }
  if (tool === 'img' && hit && hit.type !== 'image') { select(null); return; }

  if (tool === 'text') {
    if (hit && hit.type === 'text') write(key, hit, before);
    else newText(e, view, p, at, angle);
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
        const along = c * (now[0] - start.x) + s * (now[1] - start.y);
        delete hit.home;
        if (start.type === 'text') hit.bw = Math.max(2 * hit.size, along);
        else {
          hit.w = Math.max(12, along);
          hit.h = hit.w * start.h / start.w;
        }
      } else if (start.type === 'pen' || start.type === 'erase') hit.pts = start.pts.map(q => [q[0] + dx, q[1] + dy]);
      else if (start.x1 !== undefined) Object.assign(hit, { x1: start.x1 + dx, x2: start.x2 + dx, y1: start.y1 + dy, y2: start.y2 + dy });
      else {
        delete hit.home;
        Object.assign(hit, { x: start.x + dx, y: start.y + dy });
      }
    };
    done = () => { if (moved) remember(before); };
  }
  drawItems(key);
  follow(view, e, ev => { move(point(ev, view)); drawItems(key); }, () => { done(); drawItems(key); });
}

// Double click on a text, with the Select tool, changes its words.
list.addEventListener('dblclick', e => {
  const sheet = e.target.closest('.sheet');
  if (!sheet || tool !== 'select') return;
  const key = sheet.dataset.key, p = pageOf(key);
  const it = selected && itemOf(selected);
  if (it && (it.type === 'text' || it.type === 'edit') && p.items.includes(it)) write(key, it, JSON.stringify(pages));
});

// ---------------------------------------------------------------- typing
function write(key, it, before) {
  const view = views.get(key);
  const area = document.createElement('textarea');
  area.value = it.text;
  area.spellcheck = false;
  area.setAttribute('aria-label', 'Text');
  editing = { key, id: it.id, area, before };
  selected = null;
  view.sheet.append(area);
  restyle();
  drawItems(key);
  area.addEventListener('input', restyle);
  area.addEventListener('blur', leave);
  area.addEventListener('keydown', e => {
    if (e.key === 'Escape' || (it.type === 'edit' && e.key === 'Enter')) { e.preventDefault(); commit(); }
    else shortcut(e);
  });
  area.focus();
  buttons();
}

// Typing ends when something else is taken up. The font, size and colour boxes are not that (they change the text),
// and neither is another window, such as the one for choosing a colour: the text box then still has the focus.
function leave() {
  setTimeout(() => {
    const now = document.activeElement;
    if (editing && now !== editing.area && !now?.closest('#format')) commit();
  });
}

// the typing box looks as the text will
function restyle() {
  const { key, id, area } = editing;
  const view = views.get(key), it = pageOf(key).items.find(i => i.id === id), s = view.scale;
  const old = it.type === 'edit', measure = measurer(it);
  const typed = area.value.split('\n');
  const longest = Math.max(...typed.map(measure));
  // the box of a changed line hides the whole old line while the new words are typed
  const wide = old ? Math.max(longest + 2 * it.size, it.from.width) : it.bw || longest + 2 * it.size;
  const shift = !old ? 0 : it.align === 'center' ? (it.from.width - wide) / 2 : it.align === 'right' ? it.from.width - wide : 0;
  const [x, y] = view.vp.convertToViewportPoint(...(old ? above(it, 0.95 * it.size) : [it.x, it.y]));
  const rows = !old && it.bw ? arrange(area.value, it.align, it.bw, measure, { wraps: true }).lines : typed.length;
  const leading = old ? 1.25 : 1.2;
  Object.assign(area.style, {
    left: `${x + shift * s}px`,
    top: `${y}px`,
    width: `${wide * s + 2}px`,
    height: `${rows * leading * it.size * s + (old ? 0 : 4)}px`,
    font: fontOf(it, it.size * s),
    lineHeight: String(leading),
    color: it.color,
    background: old ? it.bg : 'transparent',
    textAlign: it.align,
    textDecoration: it.underline ? 'underline' : 'none',
    whiteSpace: it.bw ? 'pre-wrap' : 'pre',
  });
}

function commit() {
  if (!editing) return;
  const { key, id, area, before } = editing;
  editing = null;
  const p = pageOf(key), it = p?.items.find(i => i.id === id);
  const text = area.value.replace(/\t/g, '    ').replace(/\s+$/, '');
  area.remove();
  if (!it) return;
  it.text = it.type === 'edit' ? text.replace(/\n/g, ' ') : text;
  // an empty text is none, and a line that was opened and left as it was is not a change
  if (it.type === 'edit' ? untouched(it) : !text.trim()) p.items = p.items.filter(i => i !== it);
  if (JSON.stringify(pages) !== before) remember(before);
  drawItems(key);
  buttons();
}

// ---------------------------------------------------------------- font, style and alignment
const textual = it => it?.type === 'text' || it?.type === 'edit';
// what the boxes in the second row change: the text being typed, or what is picked up
const target = () => (editing ? pageOf(editing.key)?.items.find(i => i.id === editing.id) : itemOf(selected));

// Puts a change on the current text. True when there was something to change.
function change(apply) {
  const it = target();
  if (!it) return false;
  if (editing) {
    apply(it, pageOf(editing.key));
    restyle();
    editing.area.focus();
  } else {
    remember();
    apply(it, pageOf(selected.key));
    drawItems(selected.key);
  }
  return true;
}

// Left is where the text was put. The others need a box to be in: a text without one gets the page between its margins.
function alignText(it, p, align) {
  it.align = align;
  if (it.type !== 'text') return;
  if (align === 'left') {
    if (it.home) {
      Object.assign(it, { x: it.home.x, y: it.home.y });
      delete it.home;
      delete it.bw;
    }
  } else if (!it.bw) {
    const flat = viewport(p, 1), margin = Math.min(54, flat.width * 0.08);
    const shift = margin - flat.convertToViewportPoint(it.x, it.y)[0];
    const [s, c] = sinCos(it.angle);
    it.home = { x: it.x, y: it.y };
    it.bw = flat.width - 2 * margin;
    if (it.angle === flat.rotation) Object.assign(it, { x: it.x + c * shift, y: it.y + s * shift });
  }
}

function setStyle(name, value) {
  const it = target();
  if (textual(it)) change((now, p) => { if (name === 'align') alignText(now, p, value); else now[name] = value; });
  if (!it || it.type === 'text') style[name] = value;
  buttons();
}
const toggle = name => setStyle(name, !(textual(target()) ? target() : style)[name]);

// Ctrl+B, I and U, as everywhere
function shortcut(e) {
  const name = { b: 'bold', i: 'italic', u: 'underline' }[e.key.toLowerCase()];
  if (!name || !(e.ctrlKey || e.metaKey) || $('#bold').disabled) return;
  e.preventDefault();
  toggle(name);
}

for (const b of document.querySelectorAll('#format > button')) {
  // the text being typed stays open while these are pressed
  b.addEventListener('mousedown', e => e.preventDefault());
  b.addEventListener('pointerdown', e => e.preventDefault());
  b.addEventListener('click', () => (b.dataset.align ? setStyle('align', b.dataset.align) : toggle(b.id)));
}
$('#font').addEventListener('change', e => setStyle('family', e.target.value));
$('#format').addEventListener('focusout', leave);

// Fonts of this computer that can be chosen beside the three of every PDF (those that are not here are not offered).
function offerFonts() {
  const sample = 'mmmmmwwwlli1৫বাং';
  const there = font => ['monospace', 'serif'].some(other => widthIn(`72px "${font}", ${other}`, sample) !== widthIn(`72px ${other}`, sample));
  const here = ['Calibri', 'Cambria', 'Georgia', 'Verdana', 'Tahoma', 'Segoe UI', 'Trebuchet MS', 'Garamond', 'Comic Sans MS', 'Nirmala UI', 'Vrinda', 'SolaimanLipi', 'Kalpurush', 'SutonnyOMJ', 'Noto Sans Bengali'].filter(there);
  $('#font').append(...here.map(f => new Option(f, f)));
}

// shows in the second row how the current text looks, and greys out what does not fit the tool
function showStyle() {
  const it = target(), none = pages.length === 0;
  const words = textual(it) || (!it && (tool === 'text' || tool === 'select'));
  const now = textual(it) ? it : style;
  const kind = it?.type || tool;
  for (const b of document.querySelectorAll('#format > button')) {
    b.disabled = none || !words;
    b.setAttribute('aria-pressed', String(words && (b.dataset.align ? now.align === b.dataset.align : !!now[b.id])));
  }
  $('#font').disabled = none || !words;
  $('#font').value = now.family;
  $('#color').disabled = none || !(words || ['hl', 'pen'].includes(kind));
  $('#size').disabled = none || !(words || ['pen', 'erase'].includes(kind));
}

// ---------------------------------------------------------------- tools
function sizes(kind, value) {
  const s = $('#size');
  const list = SIZES[kind].includes(value) ? SIZES[kind] : [...SIZES[kind], value].sort((a, b) => a - b);
  s.replaceChildren(...list.map(n => new Option(String(Math.round(n * 10) / 10), String(n))));
  s.value = String(value);
}

function setTool(t) {
  commit();
  tool = t;
  document.body.dataset.tool = t;
  document.querySelectorAll('.tool').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.t === t)));
  stopCropping();
  if (t !== 'select' && !(t === 'img' && itemOf(selected)?.type === 'image')) select(null);
  if (color[t]) $('#color').value = color[t];
  if (t === 'pen' || t === 'erase') sizes(t, size[t]);
  else if (t === 'text' || t === 'select' || t === 'edit') sizes('text', size.text);
  pages.forEach(p => {
    drawItems(p.key);
    if (t === 'edit' && views.get(p.key)?.drawn) findLines(p.key);
    if (t === 'img' && views.get(p.key)?.drawn) findImages(p.key);
  });
  if (t === 'img') say('Click a picture to move, resize, turn, cut or delete it.');
  if (t === 'edit') say('Click a line of text to change it. Clear the box to remove the line.');
  if (t === 'erase') say('Click something you added to remove it, or drag on the page to rub out. The page’s own content is hidden, not removed from the file.');
  buttons();
}

function buttons() {
  const none = pages.length === 0;
  document.querySelectorAll('.need').forEach(b => { b.disabled = none; });
  if (!none) {
    $('#undo').disabled = undoList.length === 0;
    $('#del').disabled = !selected;
  }
  // "Save" writes to the file itself, so it is there only for a file of this computer
  $('#write').hidden = !file;
  $('#save').classList.toggle('pri', !file);
  // a picture that is picked up has its own buttons in the second row, in place of those for text
  $('#format').classList.toggle('pic', itemOf(selected)?.type === 'image');
  $('#crop').setAttribute('aria-pressed', String(!!cropping));
  showStyle();
}

function stopPlacing() {
  placing = null;
  document.body.classList.remove('placing');
  say('');
}

document.querySelectorAll('.tool').forEach(b => b.addEventListener('click', () => { stopPlacing(); setTool(b.dataset.t); }));

$('#color').addEventListener('change', e => {
  const it = target(), v = e.target.value;
  const kind = it ? it.type : tool === 'select' ? 'text' : tool;
  if (color[kind]) color[kind] = v;
  if (it?.color && it.type !== 'erase') change(now => { now.color = v; });
});
$('#size').addEventListener('change', e => {
  const it = target(), v = Number(e.target.value);
  const kind = it ? it.type : tool === 'pen' || tool === 'erase' ? tool : 'text';
  if (size[kind] && kind !== 'edit') size[kind] = v;
  if (!it) return;
  if (kind === 'pen' || kind === 'erase') change(now => { now.w = v; });
  else if (textual(it)) change(now => { now.size = v; });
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
  else if (ctrl && k === 's') { e.preventDefault(); if (file && !e.shiftKey) writeBack(); else save(); }
  else if (ctrl && k === 'o') { e.preventDefault(); askOpen(); }
  else if (ctrl && 'biu'.includes(k) && k.length === 1) shortcut(e);
  else if (e.key === 'Delete' || e.key === 'Backspace') { if (selected) { e.preventDefault(); removeSelected(); } }
  else if (e.key === 'Escape') {
    if (cropping) { stopCropping(); say(''); return; }
    stopPlacing();
    select(null);
  }
});

// ---------------------------------------------------------------- opening
async function read(file) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  // the file has to be one that can also be written again: not locked, not broken
  await window.PDFLib.PDFDocument.load(bytes, { updateMetadata: false });
  const doc = await pdfjs.getDocument({ data: bytes.slice(), useWasm: false, wasmUrl: '/pdf/', useSystemFonts: true }).promise;
  const list = [];
  for (let i = 1; i <= doc.numPages; i++) list.push(await doc.getPage(i));
  return { bytes, pages: list, text: [], pics: [] };
}

async function load(files, append, fromComputer) {
  commit();
  say('Opening…', true);
  let failed = false;
  for (const chosen of files) {
    let source;
    try { source = await read(chosen); } catch (e) {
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
      name = chosen.name.replace(/\.pdf$/i, '') || 'document';
      document.title = chosen.name;
      if (file && !fromComputer) {
        file = null;
        tell('forget');
        history.replaceState(null, '', '/pdf');
      }
    } else remember();
    const src = sources.push(source) - 1;
    source.pages.forEach((_, index) => pages.push({ key: `p${nextId++}`, src, index, rot: 0, items: [] }));
    if (!append) clean = asSaved(pages);
    append = true;
  }
  stopPlacing();
  layout();
  say(failed ? 'This PDF is locked or damaged, so it cannot be edited here.' : '');
}

let wanted = null;
// the system's window gives a path, so the file can be saved in place; the page's own file box does not
const choose = () => { if (dialog) tell('open'); else $('#fpdf').click(); };
function askOpen() {
  if (dirty) {
    wanted = null;
    $('#dropbox').showModal();
  } else choose();
}
$('#keep').addEventListener('click', () => $('#dropbox').close());
$('#discard').addEventListener('click', () => {
  $('#dropbox').close();
  if (wanted) load([wanted], false);
  else choose();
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

// ---------------------------------------------------------------- changing a picture
// a change to the picture that is picked up
function reshape(how) {
  const it = itemOf(selected), view = it && views.get(selected.key);
  if (it?.type !== 'image') return;
  stopCropping();
  const before = JSON.stringify(pages);
  how(upright(it, view.vp.rotation));
  remember(before);
  drawItems(selected.key);
}
for (const [id, how] of [['rleft', 'left'], ['rright', 'right'], ['fliph', 'across'], ['flipv', 'over']]) {
  $(`#${id}`).addEventListener('click', () => reshape(it => turnPicture(it, how)));
}

function stopCropping() {
  if (!cropping) return;
  cropping = null;
  document.body.classList.remove('cropping');
  $('#crop').setAttribute('aria-pressed', 'false');
}
$('#crop').addEventListener('click', () => {
  if (cropping) { stopCropping(); say(''); return; }
  if (itemOf(selected)?.type !== 'image') return;
  cropping = { ...selected };
  document.body.classList.add('cropping');
  say('Drag over the part of the picture to keep.', true);
  buttons();
});

// the drag that says which part to keep
function crop(e, view, p, at) {
  const it = cropping.key === p.key && p.items.find(i => i.id === cropping.id);
  if (!it) { stopCropping(); say(''); select(null); return; }
  const guide = el('path', { fill: 'none', stroke: '#0b6e5f', 'stroke-width': 2 / view.scale });
  view.layer.append(guide);
  const outline = to => {
    const [c, s] = [Math.cos(it.angle * Math.PI / 180), Math.sin(it.angle * Math.PI / 180)];
    const u = c * (to[0] - at[0]) + s * (to[1] - at[1]);
    guide.setAttribute('d', `M${at} L${at[0] + c * u} ${at[1] + s * u} L${to} L${to[0] - c * u} ${to[1] - s * u} Z`);
  };
  follow(view, e, ev => outline(point(ev, view)), ev => {
    guide.remove();
    const before = JSON.stringify(pages);
    if (!cutTo(it, at, point(ev, view))) return;
    stopCropping();
    say('');
    remember(before);
    drawItems(p.key);
  });
}

$('#replace').addEventListener('click', () => {
  if (itemOf(selected)?.type !== 'image') return;
  stopCropping();
  replacing = { ...selected };
  $('#fimg').click();
});

// another picture in the room of the old one, with its own shape
function swapPicture(where, url, ratio) {
  const p = pageOf(where.key), it = p?.items.find(i => i.id === where.id);
  if (!it) return;
  upright(it, views.get(where.key).vp.rotation);
  const before = JSON.stringify(pages);
  const w = Math.min(it.w, it.h / ratio), h = w * ratio, [s, c] = sinCos(it.angle);
  const mx = it.x + c * it.w / 2 + s * it.h / 2, my = it.y + s * it.w / 2 - c * it.h / 2;
  Object.assign(it, { img: images.push(url) - 1, own: false, turn: 0, flip: false, crop: [...FULL], w, h, x: mx - c * w / 2 - s * h / 2, y: my - s * w / 2 + c * h / 2 });
  remember(before);
  select(where);
}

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
    const where = replacing;
    replacing = null;
    if (where) swapPicture(where, url, c.height / c.width);
    else hold(url, width || Math.min(c.width * 0.75, 320), c.height / c.width);
  } catch (e) {
    console.warn(e);
    say('This picture could not be opened.');
  }
}

let forSign = false;
$('#pic').addEventListener('click', () => { forSign = false; replacing = null; $('#fimg').click(); });
$('#fimg').addEventListener('cancel', () => { replacing = null; });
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
$('#signfile').addEventListener('click', () => { $('#signbox').close(); forSign = true; replacing = null; $('#fimg').click(); });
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

// Letters the built-in PDF fonts do not have (Bangla, Hindi, Arabic, Chinese…) and the other fonts of the computer
// are drawn into a picture of the text. `left` is where it starts, beside where the text does.
function textPicture(it, a, stretch) {
  const k = 4, c = document.createElement('canvas'), ctx = c.getContext('2d');
  const font = fontOf(it, it.size * k);
  ctx.font = font;
  const left = Math.min(0, ...a.pieces.map(p => p.x));
  const right = Math.max(a.width, ...a.pieces.map(p => p.x + stretch * ctx.measureText(p.text).width / k));
  c.width = Math.ceil((right - left + 0.3 * it.size) * k);
  c.height = Math.ceil((a.lines * 1.2 + 0.3) * it.size * k);
  ctx.font = font;
  ctx.fillStyle = it.color;
  const baseline = line => (0.8 + line * 1.2) * it.size * k;
  for (const p of a.pieces) {
    ctx.setTransform(stretch, 0, 0, 1, (p.x - left) * k, baseline(p.line));
    ctx.fillText(p.text, 0, 0);
  }
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  if (it.underline) for (const u of a.under) ctx.fillRect((u.x - left) * k, baseline(u.line) + 0.1 * it.size * k, u.width * k, it.size * k / 16);
  return { url: c.toDataURL('image/png'), left, w: c.width / k, h: c.height / k };
}

const STANDARD = {
  sans: ['Helvetica', 'HelveticaBold', 'HelveticaOblique', 'HelveticaBoldOblique'],
  serif: ['TimesRoman', 'TimesRomanBold', 'TimesRomanItalic', 'TimesRomanBoldItalic'],
  mono: ['Courier', 'CourierBold', 'CourierOblique', 'CourierBoldOblique'],
};

// Writes a text or a changed line. `baseline` is how far below the item's place each line of it stands.
async function letter(L, out, page, it, baseline, embedded) {
  const stretch = it.type === 'edit' ? narrow(it) : 1;
  const which = STANDARD[it.family || 'sans']?.[(it.bold ? 1 : 0) + (it.italic ? 2 : 0)];
  if (which) {
    if (!embedded.has(which)) embedded.set(which, await out.embedFont(L.StandardFonts[which]));
    const font = embedded.get(which);
    let plain = true;
    try { font.encodeText(it.text.replace(/\n/g, ' ')); } catch { plain = false; }
    if (plain) {
      const a = arranged(it, t => font.widthOfTextAtSize(t, it.size)), ink = rgbOf(L, it.color), turn = L.degrees(it.angle);
      page.pushOperators(L.pushGraphicsState(), L.setCharacterSqueeze(stretch * 100));
      for (const p of a.pieces) {
        const [x, y] = world(it, p.x, baseline(p.line));
        page.drawText(p.text, { x, y, size: it.size, font, color: ink, rotate: turn });
      }
      page.pushOperators(L.popGraphicsState());
      if (!it.underline) return;
      for (const u of a.under) {
        const [x, y] = world(it, u.x, baseline(u.line) + (0.1 + 1 / 16) * it.size);
        page.drawRectangle({ x, y, width: u.width, height: it.size / 16, color: ink, rotate: turn });
      }
      return;
    }
  }
  const pic = textPicture(it, arranged(it), stretch);
  // the picture's top is 0.8 of the size above the first baseline
  const [x, y] = world(it, pic.left, baseline(0) - 0.8 * it.size);
  stamp(L, page, await out.embedPng(pic.url), { ...it, x, y }, pic.w, pic.h);
}

// The new words of a line. `gone` says how the old ones fared: what could not be taken out is painted over.
async function rewrite(L, out, page, it, gone, embedded) {
  const f = it.from, [s, c] = sinCos(f.angle);
  const covered = gone.missed || !gone.visible;
  if (covered) {
    const down = 0.3 * f.size;
    page.drawRectangle({ x: f.x - 0.5 * c + down * s, y: f.y - 0.5 * s - down * c, width: f.width + 1, height: 1.25 * f.size, rotate: L.degrees(f.angle), color: rgbOf(L, it.bg) });
  }
  if (it.text) await letter(L, out, page, it, () => 0, embedded);
  return covered;
}

// A picture item: mirrored, turned and cut inside its box. `named` is the page's name for its own picture when that
// is drawn again, so that it stays as sharp as it was.
async function draw(L, out, page, it, embedded, named) {
  if (!named) {
    if (!embedded.has(it.img)) {
      const url = images[it.img];
      embedded.set(it.img, url.startsWith('data:image/jpeg') ? await out.embedJpg(url) : await out.embedPng(url));
    }
    named = page.node.newXObject('RMpic', embedded.get(it.img).ref);
  }
  const clip = [];
  if (it.crop.some((v, i) => v !== FULL[i])) {
    const [first, ...rest] = corners(it);
    clip.push(L.moveTo(...first), ...rest.map(q => L.lineTo(...q)), L.closePath(), L.clip(), L.endPath());
  }
  page.pushOperators(L.pushGraphicsState(), ...clip, L.concatTransformationMatrix(...drawMatrix(it)), L.drawObject(named), L.popGraphicsState());
}

async function put(L, out, page, it, embedded) {
  if (it.type === 'text') {
    await letter(L, out, page, it, n => (0.8 + n * 1.2) * it.size, embedded);
  } else if (it.type === 'image') {
    await draw(L, out, page, it, embedded);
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
  // first the old words of the changed lines and the changed pictures leave their pages, then everything is drawn
  const gone = new Map(); // item -> how its old words fared
  const moved = new Map(); // picture item -> { removed, named }
  for (let n = 0; n < pages.length; n++) {
    const changed = pages[n].items.filter(i => i.type === 'edit');
    const pics = pages[n].items.filter(i => i.type === 'image' && i.from && !asItWas(i));
    if (!changed.length && !pics.length) continue;
    const page = out.getPage(n), targets = pics.map(i => ({ m: i.from.m, nth: i.from.nth }));
    const got = await stripText(L, out, page, changed.map(i => i.from), targets);
    changed.forEach((it, i) => gone.set(it, got[i]));
    // the picture's own data is given a name before the sweep, or it would be thrown away with the rest
    pics.forEach((it, i) => moved.set(it, { removed: targets[i].removed, named: it.own && !it.gone && targets[i].ref ? page.node.newXObject('RMpic', targets[i].ref) : null }));
  }
  if (gone.size || moved.size) sweep(L, out);
  const embedded = new Map();
  let covered = false;
  for (let n = 0; n < pages.length; n++) {
    const p = pages[n], page = out.getPage(n);
    if (p.rot) page.setRotation(L.degrees((page.getRotation().angle + p.rot) % 360));
    // the page's own pictures, then changed lines, so that what was added stays on top of them
    for (const [it, how] of moved) {
      if (!p.items.includes(it)) continue;
      if (!how.removed) { // it could not be taken out, so its old place is painted white
        const [first, ...rest] = corners({ ...it, ...it.from.box });
        page.pushOperators(L.pushGraphicsState(), L.setFillingRgbColor(1, 1, 1), L.moveTo(...first), ...rest.map(q => L.lineTo(...q)), L.closePath(), L.fill(), L.popGraphicsState());
        covered = true;
      }
      if (!it.gone) await draw(L, out, page, it, embedded, how.named);
    }
    for (const it of p.items) if (it.type === 'edit' && await rewrite(L, out, page, it, gone.get(it), embedded)) covered = true;
    for (const it of p.items) if (it.type !== 'edit' && !(it.type === 'image' && it.from)) await put(L, out, page, it, embedded);
  }
  return { bytes: await out.save(), covered };
}

let last = null, saving = false, written = null;
const COVERED = 'Something old could not be removed, so it was covered.';

async function save() {
  commit();
  if (saving || !pages.length) return;
  saving = true;
  say('Saving…', true);
  try {
    const made = await build();
    const blob = new Blob([made.bytes], { type: 'application/pdf' });
    if (last) URL.revokeObjectURL(last);
    last = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = last;
    a.download = `${name}-edited.pdf`;
    document.body.append(a);
    a.click();
    a.remove();
    if (!file) { dirty = false; clean = asSaved(pages); }
    say(made.covered ? COVERED : 'Your copy goes to Downloads.');
  } catch (e) {
    console.warn(e);
    say('The copy could not be saved.');
  }
  saving = false;
}
$('#save').addEventListener('click', save);

// "Save": the browser puts the new bytes in the place of the file that was opened
const base64 = bytes => new Promise((done, fail) => {
  const reader = new FileReader();
  reader.onload = () => done(reader.result.slice(reader.result.indexOf(',') + 1));
  reader.onerror = () => fail(reader.error);
  reader.readAsDataURL(new Blob([bytes]));
});

async function writeBack() {
  commit();
  if (saving || !file || !pages.length) return;
  if (!dirty) { say('No changes to save.'); return; }
  saving = true;
  say('Saving…', true);
  try {
    const now = asSaved(pages);
    const made = await build();
    written = { now, covered: made.covered };
    tell(`save:${file}:${await base64(made.bytes)}`);
  } catch (e) {
    console.warn(e);
    saving = false;
    say('The file could not be saved. Close it in other programs, or use Save copy.');
  }
}
$('#write').addEventListener('click', writeBack);

// what the browser calls back
window.__rmPdf = {
  saved(how) {
    saving = false;
    if (how === 'ok' && written) {
      clean = written.now;
      dirty = asSaved(pages) !== clean;
      say(written.covered ? COVERED : 'Saved.');
    } else if (how === 'changed') say('The file was changed by another program. Use Save copy.', true);
    else say('The file could not be saved. Close it in other programs, or use Save copy.', true);
  },
  noDialog() {
    dialog = false;
    say('Press Open PDF again.');
  },
};

// a file that was opened with RM Browser, or chosen in the system's window
async function openFromComputer() {
  say('Opening…', true);
  try {
    const got = await fetch(`/pdf/file?t=${encodeURIComponent(file)}`);
    if (!got.ok) throw new Error(`status ${got.status}`);
    const called = new URLSearchParams(location.search).get('name') || 'document.pdf';
    await load([new File([await got.arrayBuffer()], called, { type: 'application/pdf' })], false, true);
  } catch (e) {
    console.warn(e);
    file = null;
    buttons();
    say('This file could not be opened.');
  }
}

offerFonts();
sizes('text', size.text);
buttons();
if (file) openFromComputer();
