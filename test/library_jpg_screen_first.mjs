// A large JPG opened from the Library shows at screen size first (like a RAW), so opening is light. Everything that needs
// the full-size photo must still get it: zooming in, the first edit, crop and export, also after the full frame was
// dropped from memory, and with the pixels exactly as when the photo was used at full size from the start.
//   node test/library_jpg_screen_first.mjs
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
      const c = document.createElement('canvas'); const w = 4200, h = 2800; c.width = w; c.height = h; const g = c.getContext('2d');
      for (let i = 0; i < 300; i++) { g.fillStyle = `hsl(${i * 47} 60% 50%)`; g.fillRect((i * 311) % w, (i * 173) % h, 420, 330); }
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

  const F = (n) => `/test/first/${n}.JPG`;
  const open = (p) => page.evaluate((path) => window.chromasmithOpenInEditor(path), p);
  const state = () => page.evaluate(() => { const it = curItem(); return { shown: it.img.naturalWidth || it.img.width, gpu: FX.imgW, full: it.fullImg && it.fullImg.naturalWidth, dims: fxFullDimsText(it), ready: window.chromasmithFullQualityReady }; });
  const light = { shown: 2560, gpu: 2560, full: 4200, dims: '4200×2800', ready: false };
  // Long wait: the first zoom also compiles the shader for the coarse panning copy, which blocks a machine without a GPU for
  // 13-17 s here and longer on a CI Mac. The full size arrives after that.
  const fullSize = (why) => page.waitForFunction(() => window.chromasmithFullQualityReady && curItem().img.naturalWidth === 4200 && FX.imgW === 4200, null, { timeout: 90000 }).catch(() => { throw new Error(`no full-size photo after ${why}`); });
  // What the graphics chip holds, compared with sending the original there directly.
  const sameAsOriginal = () => page.evaluate(async () => {
    const read = () => { const gl = FX.gl, fb = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, fb); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, FX.imgTx, 0);
      const px = new Uint8Array(600 * 600 * 4); gl.readPixels(1500, 900, 600, 600, gl.RGBA, gl.UNSIGNED_BYTE, px); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.deleteFramebuffer(fb); return px; };
    const a = read(), it = curItem(), plain = await loadImg(new File([it.bytes], 'x.jpg', { type: 'image/jpeg' }));
    FX.setImage(plain); const b = read(); updateWork();
    let max = 0; for (let i = 0; i < a.length; i++) max = Math.max(max, Math.abs(a[i] - b[i])); return max;
  });

  // First open, and again from memory.
  await open(F('A')); assert.deepEqual(await state(), light, 'first open is at screen size');
  await open(F('B')); await open(F('A')); assert.deepEqual(await state(), light, 'and so is reopening');
  await page.waitForFunction((p) => window.__csFullPrepared?.path === p && window.__csFullPrepared.img._preTx, F('A'), { timeout: 30000 }); // made ready in the background
  assert.deepEqual(await state(), light, 'preparing the full size does not change what is shown');

  await page.evaluate(() => { const s = document.getElementById('sl-adj-exp'); s.value = 6; s.dispatchEvent(new Event('input', { bubbles: true })); });
  await fullSize('an edit');
  assert.ok(await sameAsOriginal() <= 1, 'the full-size pixels are the original\'s');
  assert.equal(await page.evaluate(() => !!(curItem().fullImg._rgbaSrc || curItem().fullImg._preTx)), false, 'the temporary copy is freed');

  await open(F('C')); assert.deepEqual(await state(), light);
  await page.evaluate(() => _fxClickZoom(innerWidth / 2, innerHeight / 2));
  await fullSize('zooming in'); // before the background preparation had a chance to start
  assert.ok(await sameAsOriginal() <= 1);

  // The oldest photos keep only their small copy in memory; the full size then comes from the file again.
  for (const n of ['D', 'E', 'G']) await open(F(n));
  await open(F('B'));
  assert.equal((await state()).full, undefined, 'B lost its full frame'); assert.equal((await state()).shown, 2560);
  await page.evaluate(() => fxEnsureFullQuality('crop'));
  await fullSize('cropping');
  assert.ok(await sameAsOriginal() <= 1);

  // Export right after opening writes the full size.
  const size = await page.evaluate(async (p) => {
    document.getElementById('sel-exp-size').value = 'full'; if (!document.getElementById('sel-exp-size').value) document.getElementById('sel-exp-size').selectedIndex = 0;
    window.chromasmithOpenInEditor(p); const sizes = [], real = FXR.prototype.setImage;
    FXR.prototype.setImage = function (i) { sizes.push(i.naturalWidth || i.width); return real.call(this, i); };
    try { await exportFX(); } finally { FXR.prototype.setImage = real; }
    return { sizes, item: curItem().img.naturalWidth, fails: (window._expFail || []).length };
  }, F('H'));
  assert.equal(size.item, 4200, 'export works on the full-size photo'); assert.equal(size.sizes.at(-1), 4200);

  // The photo left before its full size was swapped in frees that copy.
  await open(F('A')); await page.waitForFunction((p) => window.__csFullPrepared?.path === p, F('A'), { timeout: 30000 });
  const left = await page.evaluateHandle(() => window.__csFullPrepared.img);
  await open(F('B'));
  assert.equal(await left.evaluate((i) => !!(i._preTx || i._rgbaSrc)), false, 'prepared copy freed on leaving');
  console.log('PASS library_jpg_screen_first');
} finally { await browser.close(); server.close(); }
