// Opening a photo must end on that photo, decoded with its own RAW settings. Putting the controls back to their
// defaults during an open used to look like a changed noise reduction or demosaic setting (whenever the user had picked
// another default since the app started), and asked for a reload of the "current" photo: still the previous one. So the
// app went back to the previous photo by itself, and the export saved that one.
//   node test/library_open_stays.mjs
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
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await page.addInitScript(() => {
    localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('chromasmithAutoPreviews', '0');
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
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=6&deskx=1`, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.waitForFunction(() => typeof window.chromasmithOpenInEditor === 'function' && typeof FX !== 'undefined' && FX && FX.ok && _fxPristineDefault, null, { timeout: 60000 });

  const sourcePath = () => page.evaluate(() => window.chromasmithSourcePath);
  const settings = () => page.evaluate(() => ({ nr: window.chromasmithRawNr, strength: window.chromasmithRawNrHighStrength, demosaic: window.chromasmithDemosaicAlgo, shown: document.getElementById('sel-raw-nr').value }));
  const open = async (p) => { await page.evaluate((path) => window.chromasmithOpenInEditor(path), p); await page.waitForTimeout(2500); };
  const [A, B, C, D, E] = ['A', 'B', 'C', 'D', 'E'].map((n) => `/test/stays/${n}.JPG`);
  await open(A);
  assert.equal(await sourcePath(), A);

  // The user picks other RAW settings than the app started with; they are the default for photos without edits.
  await page.evaluate(() => {
    localStorage.setItem('chromasmithRawNr', 'high'); localStorage.setItem('chromasmithRawNrHighStrength', '55'); localStorage.setItem('chromasmithDemosaicAlgo', 'ahd');
  });
  const chosen = { nr: 'high', strength: 55, demosaic: 'ahd', shown: 'high' };
  await open(B);
  assert.equal(await sourcePath(), B, 'a first open stays on the photo that was opened');
  assert.deepEqual(await settings(), chosen, 'a photo without edits keeps the settings it was decoded with');
  await open(A);
  assert.equal(await sourcePath(), A, 'reopening from memory stays too');
  assert.deepEqual(await settings(), chosen);

  // A saved edit brings its own settings, without a second decode, and they don't leak into the next photo.
  await page.evaluate((p) => {
    const recipe = btoa(unescape(encodeURIComponent(JSON.stringify({ ver: 2, sliders: {}, toggles: {}, selects: {}, colors: {}, rawNr: 'off', rawNrHighStrength: 20, demosaicAlgo: 'vng' }))));
    window.__saved[p] = { rating: 0, label: '', edited: true, recipe }; window.__reads.length = 0;
  }, C);
  await open(C);
  assert.equal(await sourcePath(), C);
  assert.deepEqual(await settings(), { nr: 'off', strength: 20, demosaic: 'vng', shown: 'off' });
  assert.deepEqual((await page.evaluate(() => window.__reads)).filter((p) => p !== C), [], 'no other photo is read');
  await open(D);
  assert.equal(await sourcePath(), D);
  assert.deepEqual(await settings(), chosen, 'the next photo is back on the chosen defaults');

  // Asking for a reload while a photo is opening reloads that photo, not the one before it.
  await page.evaluate((p) => { window.chromasmithOpenInEditor(p); setTimeout(() => window.chromasmithReloadCurrentPhoto(), 5); }, E);
  await page.waitForTimeout(4000);
  assert.equal(await sourcePath(), E, 'a reload during an open keeps the photo that was opened');
  assert.ok((await page.evaluate((p) => window.__reads.filter((x) => x === p).length, E)) >= 2, 'and it is read again');

  // Export pressed while a photo is opening waits for it, instead of saving the one before it.
  const exported = await page.evaluate(async (p) => {
    const names = [], real = fxEnsureFullQuality;
    fxEnsureFullQuality = async () => { names.push(curItem().name); window.chromasmithFullQualityReady = false; }; // stop before the file is written
    try { window.chromasmithOpenInEditor(p); await exportFX(); } finally { fxEnsureFullQuality = real; }
    return names;
  }, '/test/stays/F.JPG');
  assert.equal(exported.length, 1);
  assert.match(exported[0], /^F\b/, 'export takes the photo being opened');
  console.log('PASS library_open_stays');
} finally { await browser.close(); server.close(); }
