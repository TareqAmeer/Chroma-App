// RAW defaults (Sharpen 40, Color NR 25) belong to RAW photos only. Reopening a JPG from the
// Editor's memory applied them and autosaved the photo as edited; reopening an edited JPG replaced its saved
// Sharpen 0 / Color NR 0 the same way. A RAW must still get them.
//   node test/library_jpg_reopen_defaults.mjs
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
    const saved = window.__saved = {};
    const jpg = new Promise((r) => addEventListener('DOMContentLoaded', () => {
      const c = document.createElement('canvas'); c.width = 900; c.height = 600; const g = c.getContext('2d');
      g.fillStyle = '#4a6fa5'; g.fillRect(0, 0, 900, 600); g.fillStyle = '#d4a373'; g.fillRect(100, 100, 400, 300);
      c.toBlob(async (b) => r(await b.arrayBuffer()), 'image/jpeg', 0.9);
    }));
    window.__libtestCatalogInvoke = (cmd, A) => {
      const ok = (v) => ({ __libtestHandled: true, result: Promise.resolve(v) });
      if (cmd === 'read_file_bytes') return ok(jpg.then((b) => b.slice(0)));
      if (cmd === 'get_sidecar') return ok(saved[A.path] || { rating: 0, label: '', edited: false, recipe: '' });
      if (cmd === 'set_sidecar') { saved[A.path] = { rating: A.rating, label: A.label, edited: A.edited, recipe: A.recipe }; return ok(null); }
    };
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=6&deskx=1`, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.waitForFunction(() => typeof window.chromasmithOpenInEditor === 'function' && typeof FX !== 'undefined' && FX && FX.ok && _fxPristineDefault, null, { timeout: 60000 });

  const open = (p) => page.evaluate(async (path) => {
    await window.chromasmithOpenInEditor(path);
    await new Promise((r) => setTimeout(r, 400));
    return { sharp: +document.getElementById('sl-adj-sharp').value, nr: +document.getElementById('sl-nr-col').value };
  }, p);
  const A = '/test/reopen/A.JPG', B = '/test/reopen/B.JPG', none = { sharp: 0, nr: 0 };

  assert.deepEqual(await open(A), none, 'JPG, first open');
  await open(B);
  assert.deepEqual(await open(A), none, 'unedited JPG reopened from memory');
  await page.waitForTimeout(2600); // autosave is debounced 2 s
  await open(B);
  assert.ok(!(await page.evaluate((p) => window.__saved[p]?.edited, A)), 'reopening must not mark the JPG as edited');

  // A saved edit that leaves both sliders at 0 comes back exactly as saved.
  await page.evaluate((p) => {
    const recipe = btoa(unescape(encodeURIComponent(JSON.stringify({ ver: 2, sliders: { 'sl-adj-sharp': '0', 'sl-nr-col': '0' }, toggles: {}, selects: {}, colors: {} }))));
    window.__saved[p] = { rating: 0, label: '', edited: true, recipe };
  }, A);
  assert.deepEqual(await open(A), none, 'edited JPG reopened');

  // The defaults themselves are still there for RAW photos.
  const raw = await page.evaluate(() => { applyRawDefaults(); return { sharp: +document.getElementById('sl-adj-sharp').value, nr: +document.getElementById('sl-nr-col').value }; });
  assert.deepEqual(raw, { sharp: 40, nr: 25 });
  console.log('PASS library_jpg_reopen_defaults');
} finally { await browser.close(); server.close(); }
