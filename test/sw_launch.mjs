// Repeat web launches: the service worker must open the saved copy fast, keep cross-origin isolation (RAW),
// work offline, and offer a reload when a new version is deployed. Drives the real coi-serviceworker.min.js
// against a server that, like GitHub Pages, sends no COOP/COEP and here waits 3s before every file.
// Usage: node test/sw_launch.mjs [--shot file.png] [--raw file]   (--raw: decode this RAW instead of the synthetic DNG)
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const arg = (n) => { const i = process.argv.indexOf(n); return i > 0 ? process.argv[i + 1] : null; };
const TYPES = { '.css': 'text/css', '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png', '.json': 'application/json' };
const SLOW = 3000, BUDGET = 1000;
let delay = 0, version = 'A', down = false, broken = null;
const server = createServer((req, res) => {
  if (down) return req.socket.destroy();
  setTimeout(() => {
    const p = decodeURIComponent(req.url.split('?')[0]);
    if (broken && p.endsWith(broken)) { res.writeHead(503); return res.end(); }
    let body;
    try { body = readFileSync(path.join(ROOT, p)); } catch { res.writeHead(404); return res.end(); }
    if (p === '/chromasmith-22.html' || p === '/mobile/mobile-export.js') {
      const stamp = p.endsWith('.js') ? `\nwindow.__js='${version}';` : `<script>window.__html='${version}'</script>`;
      body = Buffer.concat([body, Buffer.from(stamp)]);
    }
    const etag = `"${createHash('md5').update(body).digest('hex')}"`;
    const head = { 'Content-Type': TYPES[path.extname(p)] || 'application/octet-stream', ETag: etag, 'Cache-Control': 'max-age=600' };
    if (req.headers['if-none-match'] === etag) { res.writeHead(304, head); return res.end(); }
    res.writeHead(200, head); res.end(body);
  }, delay);
}).listen(0);
await new Promise((r) => server.once('listening', r));
const URL_ = `http://localhost:${server.address().port}/chromasmith-22.html`;

const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const ctx = await browser.newContext({ viewport: { width: 1300, height: 800 } });
let fails = 0;
const check = (name, ok, info = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${info !== '' ? ` (${info})` : ''}`); if (!ok) fails++; };
const PROMPT = '#cs-update';
const state = (p) => p.evaluate(() => ({ html: window.__html, js: window.__js, iso: crossOriginIsolated }));
async function launch(url = URL_) {
  const page = await ctx.newPage();
  page.on('pageerror', (e) => check('no page error', false, e.message));
  const t = Date.now();
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 40000 });
  return { page, ms: Date.now() - t, ...(await state(page)) };
}
const prompted = (p, timeout) => p.waitForSelector(PROMPT, { timeout }).then(() => true, () => false);

try {
  let r = await launch(); // first visit: registers, reloads itself once
  await r.page.waitForFunction(() => window.crossOriginIsolated && window.__html, null, { timeout: 20000 });
  await r.page.waitForLoadState('load');
  check('first visit shows no update prompt', !(await prompted(r.page, 1500)));
  await r.page.close();
  await (await launch()).page.close(); // everything saved

  delay = SLOW;
  for (let i = 1; i <= 3; i++) {
    r = await launch(i === 3 ? `${URL_}?source=x` : URL_);
    check(`repeat launch ${i}${i === 3 ? ' with a query string' : ''} under ${BUDGET}ms on a slow network`, r.ms < BUDGET, `${r.ms}ms`);
    check('isolated', r.iso);
    if (i === 2) check('unchanged version shows no prompt', !(await prompted(r.page, SLOW + 2000)));
    await r.page.close();
  }

  version = 'B'; broken = 'mobile-export.js'; delay = 0;
  r = await launch();
  check('half-finished deploy: no prompt', !(await prompted(r.page, 3000)));
  await r.page.close();
  r = await launch(); check('half-finished deploy: still the complete old version', r.html === 'A' && r.js === 'A', `${r.html}/${r.js}`);
  await r.page.close();

  broken = null; delay = SLOW;
  r = await launch();
  check('after a deploy: opens fast on the saved version', r.ms < BUDGET && r.html === 'A', `${r.ms}ms, ${r.html}`);
  check('after a deploy: prompts to reload', await prompted(r.page, 20000));
  if (arg('--shot')) await r.page.screenshot({ path: arg('--shot') });
  const t = Date.now();
  await r.page.click(`${PROMPT} button`);
  await r.page.waitForFunction(() => window.__html === 'B' && window.__js, null, { timeout: 20000 }).catch(() => {});
  const s = await state(r.page);
  check('Reload opens the new version with its own scripts', s.html === 'B' && s.js === 'B' && s.iso, `${s.html}/${s.js}, ${Date.now() - t}ms`);
  check('no second prompt after reloading', !(await prompted(r.page, SLOW + 2000)));
  await r.page.close();

  version = 'C'; delay = 0; // update can finish before the page is listening
  r = await launch(); check('fast network: prompts too', await prompted(r.page, 10000));
  await r.page.reload(); await r.page.waitForFunction(() => window.__html, null, { timeout: 20000 });
  check('browser refresh gives the new version', (await state(r.page)).html === 'C');

  const dir = mkdtempSync(path.join(tmpdir(), 'sw-raw-'));
  const raw = arg('--raw') || path.join(dir, 'x.dng');
  if (!arg('--raw')) execFileSync('python3', [path.join(ROOT, 'test/fixtures/make_dng.py'), raw]);
  const decode = (page) => page.evaluate(async ({ b64, name }) => {
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const out = await loadRw2(new File([bytes], name));
    const c = out && (out.canvas || out);
    return { w: c && (c.width || c.w), h: c && (c.height || c.h), shared: rawSharedMemoryOk() };
  }, { b64: readFileSync(raw).toString('base64'), name: path.basename(raw) }).catch((e) => ({ err: e.message.split('\n')[0] }));
  let d = await decode(r.page); check('RAW decodes online', d.w > 0 && d.shared, JSON.stringify(d));
  await r.page.close();

  down = true;
  r = await launch(); check('offline launch', r.html === 'C' && r.iso, `${r.ms}ms, ${r.html}`);
  d = await decode(r.page); check('RAW decodes offline', d.w > 0 && d.shared, JSON.stringify(d));
} catch (e) { check('completed', false, e.stack); }
await browser.close(); server.closeAllConnections(); server.close();
console.log(fails ? `RESULT: FAIL (${fails})` : 'RESULT: PASS');
process.exit(fails ? 1 : 0);
