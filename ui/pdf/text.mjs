// How the words of a text sit in their box: where each line breaks and where each piece starts. Used for what is
// shown and for what is saved, so that the two agree. `measure` gives the width of a string.

const letters = s => [...new Intl.Segmenter().segment(s)].map(p => p.segment);

// the lines a paragraph takes in a box this wide
function wrap(paragraph, width, measure) {
  const out = [];
  let line = '';
  for (const part of paragraph.match(/\s*\S+|\s+$/g) || ['']) {
    if (!line || measure((line + part).trimEnd()) <= width) line += part;
    else {
      out.push(line.trimEnd());
      line = part.trimStart();
    }
    // a word longer than the box is cut
    while (measure(line.trimEnd()) > width) {
      const all = letters(line);
      if (all.length < 2) break;
      let n = all.length - 1;
      while (n > 1 && measure(all.slice(0, n).join('')) > width) n--;
      out.push(all.slice(0, n).join(''));
      line = all.slice(n).join('');
    }
  }
  out.push(line.trimEnd());
  return out;
}

// align: left, center, right or justify. width: that of the box (0: as wide as the longest line). wraps: lines are
// broken to fit. stretchLast: "justify" also fills the last line of a paragraph (a line that is edited on its own).
export function arrange(text, align, width, measure, { wraps = false, stretchLast = false } = {}) {
  const rows = [];
  for (const paragraph of text.split('\n')) {
    const broken = wraps && width ? wrap(paragraph, width, measure) : [paragraph];
    broken.forEach((t, i) => rows.push({ text: t, last: i === broken.length - 1 }));
  }
  const box = width || Math.max(0, ...rows.map(r => measure(r.text)));
  const pieces = [], under = [];
  rows.forEach((row, line) => {
    if (!row.text) return;
    const wide = measure(row.text);
    const words = row.text.split(' ');
    if (align === 'justify' && (!row.last || stretchLast) && words.length > 1 && box > wide) {
      const extra = (box - wide) / (words.length - 1);
      words.forEach((word, i) => {
        if (word) pieces.push({ text: word, x: (i ? measure(words.slice(0, i).join(' ') + ' ') : 0) + i * extra, line });
      });
      under.push({ x: 0, width: box, line });
    } else {
      const x = align === 'center' ? (box - wide) / 2 : align === 'right' ? box - wide : 0;
      pieces.push({ text: row.text, x, line });
      under.push({ x, width: wide, line });
    }
  });
  return { pieces, under, width: box, lines: rows.length };
}
