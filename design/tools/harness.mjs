// Serves the design folder for checking previews locally. node design/tools/harness.mjs --serve
import { existsSync, createReadStream, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';
import { dirname, join, extname, sep } from 'node:path';
const design = join(dirname(fileURLToPath(import.meta.url)), '..');
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml' };
createServer((req, res) => {
  const p = join(design, decodeURIComponent(new URL(req.url, 'http://x').pathname));
  if (!p.startsWith(join(design, sep)) || !existsSync(p) || statSync(p).isDirectory()) { res.writeHead(404); res.end('not found'); return; }
  res.writeHead(200, { 'content-type': types[extname(p)] || 'application/octet-stream', 'cache-control': 'no-store' });
  createReadStream(p).pipe(res);
}).listen(4187, '127.0.0.1', () => console.log('http://localhost:4187/.harness/all.html'));
