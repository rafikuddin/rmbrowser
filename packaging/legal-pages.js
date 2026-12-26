// Writes docs/terms.html and docs/privacy.html from the same text the browser shows in
// Settings > Legal information (ui/pages.html). Run after changing that text:  node packaging/legal-pages.js
const fs = require('fs');
const path = require('path');
const root = path.join(__dirname, '..');
const page = fs.readFileSync(path.join(root, 'ui', 'pages.html'), 'utf8');
const part = page.slice(page.indexOf('/* legal-text:start'), page.indexOf('/* legal-text:end */'));
const { LEGAL, LEGAL_DATE, LEGAL_CONTACT } = new Function(part + 'return { LEGAL, LEGAL_DATE, LEGAL_CONTACT };')();
const esc = t => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

for (const [name, title] of [['terms', 'Terms of Service'], ['privacy', 'Privacy Policy']]) {
  const body = LEGAL[name].map(([h, ps]) => (h ? `<h2>${esc(h)}</h2>\n` : '') + ps.map(t => `<p>${esc(t)}</p>\n`).join('')).join('');
  fs.writeFileSync(path.join(root, 'docs', name + '.html'), `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} - RM Browser</title>
<style>
:root{color-scheme:light dark}
body{font:16px/1.6 system-ui,sans-serif;max-width:40rem;margin:0 auto;padding:24px 20px;overflow-wrap:anywhere}
h1{font-size:1.6rem}h2{font-size:1.1rem;margin-top:1.6rem}.date{opacity:.7}
</style>
</head>
<body>
<p><a href="./">RM Browser</a></p>
<h1>${title}</h1>
<p class="date">Last updated ${LEGAL_DATE}</p>
${body}<p><a href="${LEGAL_CONTACT}">Ask a question on GitHub</a> (what you write there is public).</p>
</body>
</html>
`);
}
