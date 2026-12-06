// Builds .harness/*.html (one page per card, plus all.html) for checking previews locally,
// and serves the design folder. node design/tools/harness.mjs [--serve]
import { readFileSync, writeFileSync, mkdirSync, readdirSync, existsSync, createReadStream, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';
import { dirname, join, extname } from 'node:path';

const design = join(dirname(fileURLToPath(import.meta.url)), '..');
const comps = join(design, 'project', 'components');
const out = join(design, '.harness');
mkdirSync(out, { recursive: true });

const head = (theme) => `<!doctype html><html lang="en" data-theme="${theme}"><head><meta charset="utf-8">
<link rel="stylesheet" href="tokens.css"><link rel="stylesheet" href="../project/components/bundle.css">
<script src="https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js"></script>
<script src="https://cdn.jsdelivr.net/npm/react-dom@18.3.1/umd/react-dom.production.min.js"></script>
<script src="../project/components/bundle.js"></script>
<script>var t=new URLSearchParams(location.search).get('theme'); if(t) document.documentElement.setAttribute('data-theme',t);</script>
<style>html,body{margin:0;background:var(--bg)} .hx{border-bottom:1px dashed var(--line-strong)} .hx>h3{margin:0;padding:6px 16px;font:600 11px/16px system-ui;color:var(--ink-muted)}</style></head><body>`;

const names = readdirSync(comps).filter((n) => existsSync(join(comps, n, 'preview.html')));
const body = (n) => readFileSync(join(comps, n, 'preview.html'), 'utf8').replace(/^[\s\S]*?<body>/, '').replace(/<\/body>[\s\S]*$/, '');
for (const n of names) writeFileSync(join(out, n + '.html'), head('jin') + body(n) + '</body></html>');
// all.html?theme=x : every non-page card on one sheet
const all = names.filter((n) => !/Screen$|^Cover$/.test(n)).map((n, i) => `<section class="hx"><h3>${n}</h3>` + body(n).replace(/id="root"/, `id="root${i}"`).replace(/getElementById\('root'\)/, `getElementById('root${i}')`).replace('<script>', '<script>(function(){').replace('</script>', '})();</script>') + '</section>').join('\n');
writeFileSync(join(out, 'all.html'), head('jin') + all + '</body></html>');
console.log(`${names.length} harness pages`);

if (process.argv.includes('--serve')) {
  const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml' };
  createServer((req, res) => {
    const p = join(design, decodeURIComponent(new URL(req.url, 'http://x').pathname));
    if (!p.startsWith(design) || !existsSync(p) || statSync(p).isDirectory()) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'content-type': types[extname(p)] || 'application/octet-stream', 'cache-control': 'no-store' });
    createReadStream(p).pipe(res);
  }).listen(4173, () => console.log('http://localhost:4173/.harness/all.html'));
}
