// Takes the letters of edited lines out of a page, so the old words are not left underneath the new ones.
//
// The page's drawing instructions are read, the place of every letter is worked out, and each letter inside an edited
// line is replaced by an empty step of the same width, so everything else stays exactly where it was. Nothing else in
// the instructions is touched. A font this cannot measure is left alone, and the caller covers that line instead.

const SPACE = new Set([0, 9, 10, 12, 13, 32]);
const DELIMITER = new Set([...'()<>[]{}/%'].map(c => c.charCodeAt(0)));
const ascii = (bytes, a, b) => String.fromCharCode.apply(null, bytes.subarray(a, b));

// ---------------------------------------------------------------- reading the instructions
function tokens(bytes) {
  let at = 0;
  const n = bytes.length;
  const skip = () => {
    while (at < n) {
      if (SPACE.has(bytes[at])) at++;
      else if (bytes[at] === 37) { while (at < n && bytes[at] !== 10 && bytes[at] !== 13) at++; } // % comment
      else break;
    }
  };
  const word = () => {
    const from = at;
    while (at < n && !SPACE.has(bytes[at]) && !DELIMITER.has(bytes[at])) at++;
    return ascii(bytes, from, at);
  };
  const literal = () => {
    const out = [];
    let depth = 1;
    at++;
    while (at < n) {
      let c = bytes[at++];
      if (c === 92) { // backslash
        c = bytes[at++];
        const plain = { 110: 10, 114: 13, 116: 9, 98: 8, 102: 12 }[c];
        if (plain !== undefined) out.push(plain);
        else if (c >= 48 && c <= 55) {
          let v = c - 48;
          for (let i = 0; i < 2 && bytes[at] >= 48 && bytes[at] <= 55; i++) v = v * 8 + bytes[at++] - 48;
          out.push(v & 255);
        } else if (c === 13) { if (bytes[at] === 10) at++; }
        else if (c !== 10) out.push(c);
        continue;
      }
      if (c === 40) depth++;
      if (c === 41 && --depth === 0) break;
      if (c === 13) { if (bytes[at] === 10) at++; c = 10; }
      out.push(c);
    }
    return Uint8Array.from(out);
  };
  const hex = () => {
    let digits = '';
    at++;
    while (at < n && bytes[at] !== 62) { if (!SPACE.has(bytes[at])) digits += String.fromCharCode(bytes[at]); at++; }
    at++;
    if (digits.length % 2) digits += '0';
    return Uint8Array.from({ length: digits.length / 2 }, (_, i) => parseInt(digits.substr(i * 2, 2), 16) || 0);
  };
  // the next value or operator: { value } or { op }
  const next = () => {
    skip();
    if (at >= n) return null;
    const c = bytes[at];
    if (c === 40) return { value: { text: literal() } };
    if (c === 60) {
      if (bytes[at + 1] === 60) { at += 2; group('>>'); return { value: { dict: true } }; }
      return { value: { text: hex() } };
    }
    if (c === 91) { at++; return { value: group(']') }; }
    if (c === 47) { at++; return { value: { name: word().replace(/#([0-9a-fA-F]{2})/g, (_, h) => String.fromCharCode(parseInt(h, 16))) } }; }
    if (c === 62 && bytes[at + 1] === 62) { at += 2; return { end: '>>' }; }
    if (c === 93) { at++; return { end: ']' }; }
    if (DELIMITER.has(c)) { at++; return next(); }
    const w = word();
    if (/^[+-]?(\d+\.?\d*|\.\d+)$/.test(w)) return { value: Number(w) };
    if (w === 'true' || w === 'false') return { value: w === 'true' };
    if (w === 'null') return { value: null };
    return { op: w };
  };
  const group = end => {
    const out = [];
    for (let t = next(); t && t.end !== end; t = next()) if ('value' in t) out.push(t.value);
    return out;
  };
  // a picture written into the instructions is raw bytes up to "EI"
  const inlineImage = () => {
    for (let t = next(); t && t.op !== 'ID'; t = next());
    at++;
    while (at + 1 < n) {
      if (bytes[at] === 69 && bytes[at + 1] === 73 && SPACE.has(bytes[at - 1]) && (at + 2 >= n || SPACE.has(bytes[at + 2]) || DELIMITER.has(bytes[at + 2]))) break;
      at++;
    }
    at += 2;
  };

  return function* () {
    let args = [], start = -1;
    for (;;) {
      skip();
      const from = at;
      const t = next();
      if (!t) return;
      if ('value' in t) {
        if (start < 0) start = from;
        args.push(t.value);
      } else if (t.op) {
        if (t.op === 'BI') inlineImage();
        yield { op: t.op, args, start: start < 0 ? from : start, end: at };
        args = [];
        start = -1;
      }
    }
  };
}

// ---------------------------------------------------------------- how wide the letters are
const mul = (m, k) => [
  m[0] * k[0] + m[1] * k[2], m[0] * k[1] + m[1] * k[3],
  m[2] * k[0] + m[3] * k[2], m[2] * k[1] + m[3] * k[3],
  m[4] * k[0] + m[5] * k[2] + k[4], m[4] * k[1] + m[5] * k[3] + k[5],
];
const shift = (x, y) => [1, 0, 0, 1, x, y];

const win1252 = new TextDecoder('windows-1252');

// The fonts every PDF reader has may be used without a list of widths.
async function builtInWidths(L) {
  const doc = await L.PDFDocument.create();
  const made = new Map();
  for (const n of ['Helvetica', 'HelveticaBold', 'HelveticaOblique', 'HelveticaBoldOblique',
    'TimesRoman', 'TimesRomanBold', 'TimesRomanItalic', 'TimesRomanBoldItalic']) {
    made.set(n, await doc.embedFont(L.StandardFonts[n]));
  }
  return base => {
    if (/courier|mono/i.test(base)) return () => 600;
    const bold = /bold/i.test(base), slant = /italic|oblique/i.test(base);
    const font = made.get(/times/i.test(base)
      ? `TimesRoman${bold ? 'Bold' : ''}${slant ? 'Italic' : ''}`
      : `Helvetica${bold ? 'Bold' : ''}${slant ? 'Oblique' : ''}`);
    return code => { try { return font.widthOfTextAtSize(win1252.decode(Uint8Array.of(code)), 1000); } catch { return 500; } };
  };
}

// { bytes: bytes per letter, width(code): in thousandths of the size } or null when it cannot be known
function measure(L, dict, standard) {
  const get = (d, k) => d && d.lookup(L.PDFName.of(k));
  const num = (v, or) => (v && v.asNumber ? v.asNumber() : or);
  const name = v => (v && v.decodeText ? v.decodeText() : '');
  const kind = name(get(dict, 'Subtype'));
  if (kind === 'Type0') {
    if (name(get(dict, 'Encoding')) !== 'Identity-H') return null;
    const inner = get(dict, 'DescendantFonts')?.lookup(0);
    if (!inner) return null;
    const wide = new Map(), w = get(inner, 'W');
    for (let i = 0; w && i < w.size();) {
      const first = num(w.lookup(i), 0), second = w.lookup(i + 1);
      if (second && second.size) {
        for (let j = 0; j < second.size(); j++) wide.set(first + j, num(second.lookup(j), 0));
        i += 2;
      } else {
        const value = num(w.lookup(i + 2), 0);
        for (let c = first; c <= num(second, first) && c - first < 70000; c++) wide.set(c, value);
        i += 3;
      }
    }
    const other = num(get(inner, 'DW'), 1000);
    return { bytes: 2, width: c => wide.get(c) ?? other };
  }
  const list = get(dict, 'Widths');
  if (list) {
    const first = num(get(dict, 'FirstChar'), 0);
    const missing = num(get(get(dict, 'FontDescriptor'), 'MissingWidth'), 0);
    // a Type3 font measures in units of its own
    const scale = kind === 'Type3' ? num(get(dict, 'FontMatrix')?.lookup(0), 0.001) * 1000 : 1;
    return { bytes: 1, width: c => (c >= first && c < first + list.size() ? num(list.lookup(c - first), missing) : missing) * scale };
  }
  if (kind === 'Type3') return null;
  return { bytes: 1, width: standard(name(get(dict, 'BaseFont'))) };
}

// ---------------------------------------------------------------- taking letters out
const hexOf = bytes => `<${Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('')}>`;
const tidy = n => String(Math.round(n * 1000) / 1000);

function decode(L, stream) {
  if (stream instanceof L.PDFRawStream) return L.decodePDFRawStream(stream).decode();
  return stream.getUnencodedContents();
}

// Is this drawing of a picture one of those to take out? The n-th one at its place, as the page draws them.
function taken(pictures, ctm, ref) {
  let hit = false;
  for (const t of pictures) {
    if (t.removed || !t.m.every((v, i) => Math.abs(v - ctm[i]) < 0.5)) continue;
    if (t.seen++ === t.nth) { t.removed = hit = true; t.ref = ref; }
  }
  return hit;
}

// Runs through one stream of instructions. Returns its new bytes, or null when nothing in it changed.
function walk(L, ctx, bytes, resources, start, standard, boxes, found, depth, pictures) {
  const stack = [];
  let s = { ...start };
  let tm = shift(0, 0), line = shift(0, 0), lost = false;
  const changes = [];
  const name = k => L.PDFName.of(k);
  const fonts = resources?.lookup(name('Font'));
  let forms = null; // a copy of the resources, made when a form in them has to change
  const kept = new Set(), replaced = new Map(), dropped = new Set();

  const move = (x, y) => { line = mul(shift(x, y), line); tm = line; lost = false; };

  // which edited line a point of the page belongs to
  const inside = (x, y, angle) => boxes.findIndex(b => {
    const turn = Math.abs(((angle - b.angle + 540) % 360) - 180);
    if (turn > 3) return false;
    const c = Math.cos(b.angle * Math.PI / 180), si = Math.sin(b.angle * Math.PI / 180);
    const along = (x - b.x) * c + (y - b.y) * si, off = -(x - b.x) * si + (y - b.y) * c;
    return along > -0.05 * b.size && along < b.width + 0.05 * b.size && Math.abs(off) < 0.3 * b.size;
  });

  function show(parts) {
    const out = [];
    let changed = false, gap = 0;
    const flush = () => { if (gap) { out.push(tidy(gap)); gap = 0; } };
    for (const part of parts) {
      if (typeof part === 'number') {
        tm = mul(shift(-part / 1000 * s.size * s.scale, 0), tm);
        gap += part;
        continue;
      }
      if (!part?.text) continue;
      const font = s.font, step = font ? font.bytes : 1;
      if (!font) {
        const m = mul(tm, s.ctm);
        const hit = inside(m[4], m[5], Math.atan2(m[1], m[0]) * 180 / Math.PI);
        if (hit >= 0) found[hit].missed = true;
        lost = true;
      }
      let run = [];
      const keep = () => { if (run.length) { flush(); out.push(hexOf(run)); run = []; } };
      for (let i = 0; i < part.text.length; i += step) {
        const code = step === 2 ? (part.text[i] << 8) | (part.text[i + 1] || 0) : part.text[i];
        const w = font ? font.width(code) / 1000 : 0.5;
        const advance = (w * s.size + s.char + (step === 1 && code === 32 ? s.word : 0)) * s.scale;
        const m = mul(tm, s.ctm);
        // the middle of the letter, on its baseline
        const mx = advance / 2;
        const hit = font && !lost ? inside(mx * m[0] + s.rise * m[2] + m[4], mx * m[1] + s.rise * m[3] + m[5], Math.atan2(m[1], m[0]) * 180 / Math.PI) : -1;
        if (hit >= 0 && s.size * s.scale !== 0) {
          keep();
          gap -= advance * 1000 / (s.size * s.scale);
          changed = true;
          found[hit].removed++;
          if (s.mode !== 3) found[hit].visible++; // mode 3: unseen text over a scanned page
        } else {
          flush();
          for (let j = 0; j < step; j++) run.push(part.text[i + j] || 0);
        }
        tm = mul(shift(advance, 0), tm);
      }
      keep();
    }
    flush();
    return changed ? `[${out.join(' ')}] TJ` : null;
  }

  for (const { op, args, start: from, end } of tokens(bytes)()) {
    const a = args;
    let text = null;
    if (op === 'q') stack.push({ ...s });
    else if (op === 'Q') s = stack.pop() || s;
    else if (op === 'cm') s.ctm = mul(a, s.ctm);
    else if (op === 'BT') { tm = shift(0, 0); line = tm; lost = false; }
    else if (op === 'Tf') {
      const dict = fonts?.lookup(name(a[0]?.name || ''));
      s.font = dict ? measure(L, dict, standard) : null;
      s.size = a[1];
    } else if (op === 'Tc') s.char = a[0];
    else if (op === 'Tw') s.word = a[0];
    else if (op === 'Tz') s.scale = a[0] / 100;
    else if (op === 'TL') s.lead = a[0];
    else if (op === 'Ts') s.rise = a[0];
    else if (op === 'Tr') s.mode = a[0];
    else if (op === 'Td') move(a[0], a[1]);
    else if (op === 'TD') { s.lead = -a[1]; move(a[0], a[1]); }
    else if (op === 'Tm') { line = a.slice(0, 6); tm = line; lost = false; }
    else if (op === 'T*') move(0, -s.lead);
    else if (op === 'Tj' || op === 'TJ') text = show(op === 'TJ' ? a[0] || [] : [a[0]]);
    else if (op === "'") {
      move(0, -s.lead);
      const t = show([a[0]]);
      if (t) text = `T* ${t}`;
    } else if (op === '"') {
      s.word = a[0];
      s.char = a[1];
      move(0, -s.lead);
      const t = show([a[2]]);
      if (t) text = `${tidy(a[0])} Tw ${tidy(a[1])} Tc T* ${t}`;
    } else if (op === 'Do' && depth < 5) {
      // text kept in a "form" that the page draws: it gets a changed copy of its own
      const key = a[0]?.name || '';
      const xobjects = resources?.lookup(name('XObject'));
      const form = xobjects?.lookup(name(key));
      let changed = null, gone = false;
      if (form?.dict && form.dict.lookup(name('Subtype'))?.decodeText() === 'Image') {
        gone = taken(pictures, s.ctm, xobjects.get(name(key)));
        if (gone) { dropped.add(key); text = ''; }
      }
      if (form?.dict && form.dict.lookup(name('Subtype'))?.decodeText() === 'Form') {
        const matrix = form.dict.lookup(name('Matrix'));
        const ctm = matrix ? mul([0, 1, 2, 3, 4, 5].map(i => matrix.lookup(i).asNumber()), s.ctm) : s.ctm;
        const own = form.dict.lookup(name('Resources')) || resources;
        const got = walk(L, ctx, decode(L, form), own, { ...s, ctm }, standard, boxes, found, depth + 1, pictures);
        if (got) changed = { form, got };
      }
      if (changed) {
        const entries = { ...Object.fromEntries(changed.form.dict.entries().map(([k, v]) => [k.decodeText(), v])) };
        delete entries.Filter;
        delete entries.DecodeParms;
        delete entries.Length;
        if (changed.got.resources) entries.Resources = changed.got.resources;
        const ref = ctx.register(ctx.flateStream(changed.got.bytes, entries));
        if (!forms) {
          forms = resources.clone(ctx);
          forms.set(name('XObject'), xobjects.clone(ctx));
        }
        const fresh = `RMedit${replaced.size}x${depth}`;
        forms.lookup(name('XObject')).set(name(fresh), ref);
        replaced.set(fresh, key);
        text = `/${fresh} Do`;
      } else if (!gone) kept.add(key);
    } else if (op === 'BI') {
      if (taken(pictures, s.ctm, null)) text = '';
    }
    if (text !== null) changes.push({ from, end, text });
  }

  if (!changes.length) return null;
  // the old forms, and the pictures that were taken out, are no longer drawn
  const unused = [...replaced.values(), ...dropped].filter(key => !kept.has(key));
  if (unused.length && !forms) {
    forms = resources.clone(ctx);
    forms.set(name('XObject'), resources.lookup(name('XObject')).clone(ctx));
  }
  for (const key of unused) forms.lookup(name('XObject')).delete(name(key));

  const pieces = [];
  let done = 0;
  const encoder = new TextEncoder();
  for (const c of changes) {
    pieces.push(bytes.subarray(done, c.from), encoder.encode(`${c.text}\n`));
    done = c.end;
  }
  pieces.push(bytes.subarray(done));
  const out = new Uint8Array(pieces.reduce((n, p) => n + p.length, 0));
  pieces.reduce((n, p) => (out.set(p, n), n + p.length), 0);
  return { bytes: out, resources: forms };
}

/**
 * Removes from `page` the letters of the lines in `boxes`: { x, y } where the line starts, its `angle` in degrees,
 * `width` and letter `size`, all in the page's units. Returns for each box how many letters went: { removed, visible,
 * missed }. Call sweep() before saving, so that what was replaced is not kept in the file.
 */
/** `pictures`: [{ m, nth }] of pictures to take out too; each is told `removed`, and `ref` when it is kept apart. */
export async function stripText(L, doc, page, boxes, pictures = []) {
  for (const t of pictures) Object.assign(t, { seen: 0, removed: false, ref: null });
  const found = boxes.map(() => ({ removed: 0, visible: 0, missed: false }));
  const ctx = doc.context;
  try {
    const contents = page.node.Contents();
    if (!contents) return found;
    const streams = contents instanceof L.PDFArray ? Array.from({ length: contents.size() }, (_, i) => contents.lookup(i)) : [contents];
    const parts = streams.map(st => decode(L, st));
    const all = new Uint8Array(parts.reduce((n, p) => n + p.length + 1, 0));
    parts.reduce((n, p) => { all.set(p, n); all[n + p.length] = 10; return n + p.length + 1; }, 0);
    const start = { ctm: shift(0, 0), char: 0, word: 0, scale: 1, lead: 0, rise: 0, mode: 0, size: 0, font: null };
    const got = walk(L, ctx, all, page.node.Resources(), start, await builtInWidths(L), boxes, found, 0, pictures);
    if (got) {
      page.node.set(L.PDFName.of('Contents'), ctx.register(ctx.flateStream(got.bytes)));
      if (got.resources) page.node.set(L.PDFName.of('Resources'), got.resources);
    }
  } catch (e) {
    console.warn(e);
    found.forEach(f => { f.missed = true; });
    pictures.forEach(t => { t.removed = false; t.ref = null; });
  }
  return found;
}

/** Drops everything the document no longer uses, the replaced instructions with the old words among it. */
export function sweep(L, doc) {
  const ctx = doc.context, used = new Set();
  const todo = Object.values(ctx.trailerInfo).filter(Boolean);
  while (todo.length) {
    const v = todo.pop();
    if (v instanceof L.PDFRef) {
      if (used.has(v)) continue;
      used.add(v);
      const target = ctx.lookup(v);
      if (target) todo.push(target);
    } else if (v instanceof L.PDFDict) todo.push(...v.values());
    else if (v instanceof L.PDFArray) todo.push(...v.asArray());
    else if (v instanceof L.PDFStream) todo.push(v.dict);
  }
  for (const [ref] of ctx.enumerateIndirectObjects()) if (!used.has(ref)) ctx.delete(ref);
}
