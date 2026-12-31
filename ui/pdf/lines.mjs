// Puts the pieces of text pdf.js finds on a page together into the lines a person sees: the same baseline, font and
// size, with no wide gap (so the columns of a table stay apart). Places are in the page's own units.
export function lines(content) {
  const pieces = [];
  for (const i of content.items) {
    if (!i.str?.trim()) continue;
    const [a, b, c, d, e, f] = i.transform;
    const size = Math.hypot(c, d);
    const turn = Math.atan2(b, a) * 180 / Math.PI;
    const angle = (Math.round(turn / 90) * 90 + 360) % 360;
    // slanted text (a watermark across the page) is left alone
    if (size < 1 || Math.abs(((turn - angle + 540) % 360) - 180) > 2) continue;
    const cos = Math.round(Math.cos(angle * Math.PI / 180)), sin = Math.round(Math.sin(angle * Math.PI / 180));
    pieces.push({ angle, size, font: i.fontName, text: i.str, along: e * cos + f * sin, up: -e * sin + f * cos, width: i.width, cos, sin });
  }
  pieces.sort((p, q) => p.angle - q.angle || q.up - p.up);
  const rows = [];
  for (const p of pieces) {
    const row = rows[rows.length - 1];
    if (row && row[0].angle === p.angle && Math.abs(row[0].up - p.up) < 0.2 * p.size) row.push(p);
    else rows.push([p]);
  }
  const out = [];
  for (const row of rows) {
    row.sort((p, q) => p.along - q.along);
    let line = null;
    for (const p of row) {
      const gap = line ? p.along - line.end : 0;
      if (line && p.font === line.font && Math.abs(p.size - line.size) < 0.1 * line.size && gap < 1.2 * line.size && gap > -line.size) {
        if (gap > 0.15 * line.size && !/\s$/.test(line.text) && !/^\s/.test(p.text)) line.text += ' ';
        line.text += p.text;
        line.end = Math.max(line.end, p.along + p.width);
      } else {
        line = { ...p, start: p.along, end: p.along + p.width };
        out.push(line);
      }
    }
  }
  return out.map(l => ({
    x: l.start * l.cos - l.up * l.sin,
    y: l.start * l.sin + l.up * l.cos,
    angle: l.angle,
    size: l.size,
    width: l.end - l.start,
    text: l.text.replace(/\s+$/, ''),
    font: l.font,
  }));
}
