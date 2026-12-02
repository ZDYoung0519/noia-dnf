const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(process.argv[2] || 'target/wardrobe-ui-investigation/missing-atlases');
const server = http.createServer((req, res) => {
  const name = new URL(req.url, 'http://127.0.0.1').pathname.slice(1);
  if (req.method !== 'GET' && req.method !== 'HEAD') { res.writeHead(405); return res.end(); }
  const file = !name || name === 'index.html' ? path.join(__dirname, 'index.html')
    : /^(report\.json|(?:(?:partial|retained)-\d+|default-[a-z]+|icon-\d+)\.png)$/.test(name) ? path.join(root, name) : null;
  if (!file || !fs.existsSync(file)) { res.writeHead(404); return res.end(); }
  res.setHeader('Content-Type', file.endsWith('.html') ? 'text/html; charset=utf-8' : file.endsWith('.json') ? 'application/json; charset=utf-8' : 'image/png');
  res.setHeader('Cache-Control', 'no-store');
  if (req.method === 'HEAD') return res.end();
  fs.createReadStream(file).on('error', () => res.destroy()).pipe(res);
});
server.listen(Number(process.argv[3] || 0), '127.0.0.1', () => console.log(`http://127.0.0.1:${server.address().port}/`));
