// A look belongs to the photo it was chosen for. The look of the last session is loaded at start; it used to stay on every
// photo opened afterwards (exports included) while the menu said "None", because the menu was still empty when the photo's
// own settings were compared with it. A look that finishes loading late, or a hover preview that ends late, did the same.
//   node test/library_look_no_leak.mjs
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');

const root = process.cwd();
const server = createServer(async (req, res) => {
  try {
    const rel = decodeURIComponent(new URL(req.url, 'http://localhost').pathname).replace(/^\/+/, '');
    const file = path.resolve(root, rel);
    if (!file.startsWith(root + path.sep)) throw Error('outside root');
    const mime = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm', '.css': 'text/css' };
    res.setHeader('Content-Type', mime[path.extname(file)] || 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404); res.end(); }
}).listen(0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const LOOK = 'p:adox_color_implosion_100', OTHER = 'p:agfa_agfacolor_100';
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await page.addInitScript((LOOK) => {
    localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('chromasmith-session-v1', JSON.stringify({ _ver: 2, 'sel-lut': LOOK, 'sel-print': '' })); localStorage.setItem('chromasmithAutoPreviews', '0');
    const saved = window.__saved = {}; window.__reads = [];
    const jpg = new Promise((r) => addEventListener('DOMContentLoaded', () => {
      const c = document.createElement('canvas'); c.width = 900; c.height = 600; const g = c.getContext('2d');
      g.fillStyle = '#4a6fa5'; g.fillRect(0, 0, 900, 600); g.fillStyle = '#d4a373'; g.fillRect(100, 100, 400, 300);
      c.toBlob(async (b) => r(await b.arrayBuffer()), 'image/jpeg', 0.9);
    }));
    window.__libtestCatalogInvoke = (cmd, A) => {
      const ok = (v) => ({ __libtestHandled: true, result: Promise.resolve(v) });
      if (cmd === 'read_file_bytes') { window.__reads.push(A.path); return ok(jpg.then((b) => b.slice(0))); }
      if (cmd === 'get_sidecar') return ok(saved[A.path] || { rating: 0, label: '', edited: false, recipe: '' });
      if (cmd === 'set_sidecar') { saved[A.path] = { rating: A.rating, label: A.label, edited: A.edited, recipe: A.recipe }; return ok(null); }
    };
  }, LOOK);
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=6&deskx=1`, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.waitForFunction(() => typeof window.chromasmithOpenInEditor === 'function' && typeof FX !== 'undefined' && FX && FX.ok && _fxPristineDefault, null, { timeout: 60000 });

  const look = () => page.evaluate(() => ({ menu: document.getElementById('sel-lut').value, on: !!fxState.lut }));
  const open = async (p) => { await page.evaluate((path) => window.chromasmithOpenInEditor(path), p); await page.waitForTimeout(900); };
  const none = { menu: '', on: false };
  const [A, B, C, D] = ['A', 'B', 'C', 'D'].map((n) => `/test/look/${n}.JPG`);

  await page.waitForFunction(() => document.getElementById('sel-lut').options.length > 1 && fxState.lut, null, { timeout: 30000 });
  assert.equal((await look()).menu, LOOK, 'the menu names the look restored from the last session');
  await open(A);
  assert.deepEqual(await look(), none, 'a photo without edits has no look, whatever the last session ended with');

  // A photo with a look, left before the look has loaded.
  await page.evaluate(([p, v]) => {
    const recipe = btoa(unescape(encodeURIComponent(JSON.stringify({ ver: 2, sliders: {}, toggles: {}, selects: { 'sel-lut': v }, colors: {} }))));
    window.__saved[p] = { rating: 0, label: '', edited: true, recipe };
    const real = window.fetch; window.fetch = async (u, ...a) => { if (/agfacolor_100/.test(String(u))) await new Promise((r) => setTimeout(r, 1500)); return real(u, ...a); };
  }, [B, OTHER]);
  await open(B); await open(C);
  await page.waitForTimeout(2000);
  assert.deepEqual(await look(), none, 'a look that arrives late stays off the next photo');
  await open(B);
  assert.deepEqual(await look(), { menu: OTHER, on: true }, 'and is still there on its own photo');

  // Hovering a look on one photo, then moving on.
  await page.evaluate((v) => { const c = document.createElement('div'); c._lookJob = { val: v }; window.sk2PeekLook(c); }, LOOK);
  await page.waitForTimeout(500);
  await open(D);
  await page.evaluate(() => window.sk2PeekEnd());
  assert.deepEqual(await look(), none, 'ending a hover preview does not bring back the previous photo\'s look');
  // On the same photo it does.
  await open(B);
  const before = await page.evaluate(() => { window.__lut = fxState.lut; const c = document.createElement('div'); c._lookJob = { val: '' }; window.sk2PeekLook(c); return new Promise((r) => setTimeout(() => r(!!fxState.lut), 300)); });
  assert.equal(before, false);
  assert.equal(await page.evaluate(() => { window.sk2PeekEnd(); return fxState.lut === window.__lut; }), true);
  console.log('PASS library_look_no_leak');
} finally { await browser.close(); server.close(); }
