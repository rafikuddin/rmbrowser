// Pictures for the PDF editor: where the pictures of a page are, and how a picture that was picked up is turned,
// mirrored, cut and put back. Plain sums only, no page and no files.
//
// A matrix [a b c d e f] takes (x, y) to (ax + cy + e, bx + dy + f), and mul(m, k) does m first, then k.
// An item shows its picture in a box: top left corner (x, y), w by h, turned by `angle` on the page. Inside the box
// the picture is mirrored (`flip`), then turned `turn` quarters clockwise, and `crop` is the part of it that is kept.

export const mul = (m, k) => [
  m[0] * k[0] + m[1] * k[2], m[0] * k[1] + m[1] * k[3],
  m[2] * k[0] + m[3] * k[2], m[2] * k[1] + m[3] * k[3],
  m[4] * k[0] + m[5] * k[2] + k[4], m[4] * k[1] + m[5] * k[3] + k[5],
];
export const invert = m => {
  const d = m[0] * m[3] - m[1] * m[2];
  return [m[3] / d, -m[1] / d, -m[2] / d, m[0] / d, (m[2] * m[5] - m[3] * m[4]) / d, (m[1] * m[4] - m[0] * m[5]) / d];
};
export const apply = (m, x, y) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
export const same = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 0.5);
export const FULL = [0, 0, 1, 1];

const cosSin = angle => [Math.round(Math.cos(angle * Math.PI / 180)), Math.round(Math.sin(angle * Math.PI / 180))];
const quarters = n => ((Math.round(n) % 4) + 4) % 4;

// Every picture the page draws, from pdf.js's list of drawing steps: which step it is, what it draws and where.
export function findPictures(list, OPS) {
  const out = [], stack = [];
  let m = [1, 0, 0, 1, 0, 0], notes = 0;
  list.fnArray.forEach((fn, at) => {
    const args = list.argsArray[at];
    if (fn === OPS.save) stack.push(m);
    else if (fn === OPS.restore) m = stack.pop() || m;
    else if (fn === OPS.transform) m = mul(Array.from(args), m);
    else if (fn === OPS.paintFormXObjectBegin) {
      stack.push(m);
      if (args?.[0]) m = mul(Array.from(args[0]), m);
    } else if (fn === OPS.paintFormXObjectEnd) m = stack.pop() || m;
    else if (fn === OPS.beginAnnotation) notes++;
    else if (fn === OPS.endAnnotation) notes--;
    else if (!notes && (fn === OPS.paintImageXObject || fn === OPS.paintInlineImageXObject || fn === OPS.paintImageMaskXObject)) {
      // a "mask" is painted in the colour of the moment: it is counted but cannot be picked up
      out.push({ at, what: fn === OPS.paintImageMaskXObject ? null : args[0], m, nth: out.filter(o => same(o.m, m)).length });
    }
  });
  return out;
}

// The box that takes the room a drawing step gives its picture, or null for a slanted or very small one.
export function boxOf(m) {
  const [a, b, c, d, e, f] = m;
  const w = Math.hypot(a, b), h = Math.hypot(c, d);
  if (w < 4 || h < 4 || Math.abs(a * c + b * d) > 0.01 * w * h) return null;
  const flip = a * d - b * c < 0;
  const angle = Math.atan2(flip ? -b : b, flip ? -a : a) * 180 / Math.PI;
  if (Math.abs(angle - 90 * Math.round(angle / 90)) > 0.5) return null;
  const [x, y] = flip ? [a + c + e, b + d + f] : [c + e, d + f];
  return { x, y, w, h, angle: (90 * Math.round(angle / 90) + 360) % 360, turn: 0, flip };
}

// the middle of the box
const middle = it => {
  const [c, s] = cosSin(it.angle);
  return [it.x + c * it.w / 2 + s * it.h / 2, it.y + s * it.w / 2 - c * it.h / 2];
};
const around = ([mx, my], w, h, angle) => {
  const [c, s] = cosSin(angle);
  return { x: mx - c * w / 2 - s * h / 2, y: my - s * w / 2 + c * h / 2, w, h, angle };
};

// The same picture in the same place, with the box standing upright for someone who sees the page turned by `angle`.
export function upright(it, angle) {
  const off = quarters((it.angle - angle) / 90);
  if (!off) return it;
  const swap = off % 2;
  Object.assign(it, around(middle(it), swap ? it.h : it.w, swap ? it.w : it.h, angle), { turn: quarters(it.turn - off) });
  return it;
}

// 'right', 'left', 'across' (mirrored left to right) and 'over' (top to bottom), as the person sees it
export function turnPicture(it, how) {
  if (how === 'right' || how === 'left') {
    const q = how === 'right' ? 1 : 3;
    Object.assign(it, around(middle(it), it.h, it.w, it.angle), { turn: quarters(it.turn + q) });
  } else {
    it.turn = quarters((how === 'across' ? 4 : 2) - it.turn);
    it.flip = !it.flip;
  }
  return it;
}

const TURNS = [[1, 0, 0, 1, 0, 0], [0, 1, -1, 0, 1, 0], [-1, 0, 0, -1, 1, 1], [0, -1, 1, 0, 0, 1]];

// From the whole picture (a square of one by one, counted from its top left) to the box (also one by one).
export function within(it) {
  const [x0, y0, x1, y1] = it.crop;
  const cut = [1 / (x1 - x0), 0, 0, 1 / (y1 - y0), -x0 / (x1 - x0), -y0 / (y1 - y0)];
  return mul(cut, mul(it.flip ? [-1, 0, 0, 1, 1, 0] : [1, 0, 0, 1, 0, 0], TURNS[it.turn]));
}

// from the box (one by one) to the page
const onPage = it => {
  const [c, s] = cosSin(it.angle);
  return [c * it.w, s * it.w, s * it.h, -c * it.h, it.x, it.y];
};
export const corners = it => [[0, 0], [1, 0], [1, 1], [0, 1]].map(([u, v]) => apply(onPage(it), u, v));
// what a PDF needs before it draws the picture: it counts the picture from the bottom left
export const drawMatrix = it => mul(mul([1, 0, 0, -1, 0, 1], within(it)), onPage(it));

// Keeps the part of the box between two points of the page. False when that part is too small to mean anything.
export function cutTo(it, from, to) {
  const back = invert(onPage(it));
  const [a, b] = [from, to].map(p => apply(back, ...p).map(v => Math.min(1, Math.max(0, v))));
  const u0 = Math.min(a[0], b[0]), u1 = Math.max(a[0], b[0]), v0 = Math.min(a[1], b[1]), v1 = Math.max(a[1], b[1]);
  if ((u1 - u0) * it.w < 6 || (v1 - v0) * it.h < 6) return false;
  const whole = invert(within(it));
  const p = apply(whole, u0, v0), q = apply(whole, u1, v1);
  const [x, y] = apply(onPage(it), u0, v0);
  Object.assign(it, { x, y, w: (u1 - u0) * it.w, h: (v1 - v0) * it.h, crop: [Math.min(p[0], q[0]), Math.min(p[1], q[1]), Math.max(p[0], q[0]), Math.max(p[1], q[1])] });
  return true;
}

const PLACE = ['x', 'y', 'w', 'h', 'angle', 'turn'];
// A picture of the page that was picked up and left as it was.
export const asItWas = it => !!it.from && it.own && !it.gone && it.flip === it.from.box.flip
  && PLACE.every(k => Math.abs(it[k] - it.from.box[k]) < 0.01) && it.crop.every((v, i) => v === FULL[i]);
