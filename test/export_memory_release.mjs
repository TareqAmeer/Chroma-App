// Regression: repeated full-size exports grew the Mac app's page to 5.5 GB, where macOS closes it. The export renderer
// kept every full-size buffer of the last photo (~1.5 GB for 24 MP with Classic halation/bloom), and each readback
// allocated a new full-size array. Checks: nothing photo-sized is left after an export, repeat exports are the same
// file, the strip-wise readback gives the same pixels as getPixels(), and canvases made for crop/rotate are emptied.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright';
const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.json': 'application/json' };
const server = createServer(async (q, a) => { try { const p = path.join(ROOT, decodeURIComponent(q.url.split('?')[0])); const d = await readFile(p); a.setHeader('Content-Type', MIME[path.extname(p)] || 'application/octet-stream'); a.end(d); } catch { a.statusCode = 404; a.end(); } });
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const br = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--disable-gpu-sandbox', '--enable-unsafe-swiftshader'] });
const pg = await br.newPage({ viewport: { width: 1200, height: 900 } });
const fails = [], check = (ok, msg) => { console.log((ok ? 'PASS ' : 'FAIL ') + msg); if (!ok) fails.push(msg); };
pg.on('pageerror', (e) => fails.push('pageerror ' + e.message));
pg.on('console', (m) => { if (/GLSL|INVALID_|export renderer release/.test(m.text())) { console.log(m.text()); fails.push(m.text()); } });
await pg.addInitScript(() => {
  Object.defineProperty(Navigator.prototype, 'vendor', { get: () => 'Apple Computer, Inc.' }); // take the WebKit readback path
  const ce = Document.prototype.createElement; window.__cv = [];
  Document.prototype.createElement = function (t, ...r) { const e = ce.call(this, t, ...r); if (String(t).toLowerCase() === 'canvas') window.__cv.push(e); return e; };
});
await pg.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html`, { waitUntil: 'load' });
await pg.waitForFunction(() => typeof loadFXImages === 'function' && typeof exportFX === 'function', null, { timeout: 60000 });
const r = await pg.evaluate(async () => {
  const out = {}, hash = async (u) => Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', u))).slice(0, 8).join('.');
  const W = 2600, H = 1100, files = []; // more than one 8 MB strip, more than one export tile
  for (let n = 0; n < 2; n++) {
    const c = document.createElement('canvas'); c.width = W; c.height = H; const x = c.getContext('2d');
    for (let k = 0; k < 3000; k++) { x.fillStyle = `hsl(${k * 7 + n * 90},60%,${20 + k % 60}%)`; x.fillRect((k * 97) % W, (k * 53) % H, 60, 60); }
    files.push(new File([await new Promise((q) => c.toBlob(q, 'image/png'))], `P${n}.png`, { type: 'image/png' })); c.width = c.height = 0;
  }
  // 1. strip readback against getPixels, whole frame and an off-centre part
  const R = new FXR(document.createElement('canvas')), src = await createImageBitmap(files[0]); R.resetTextureSnapshotFrom(FX); R.setImage(src);
  const P = getFXParams(); R.render(P, W, H, { glowScale: 1, seed: 1 });
  const part = async (sx, sy, w, h) => {
    const { px } = R.getPixels(), a = document.createElement('canvas'), b = document.createElement('canvas'); a.width = b.width = w + 5; a.height = b.height = h + 7;
    a.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(px.buffer), W, H), 5 - sx, 7 - sy, sx, sy, w, h);
    await R.drawPixelsTo(b.getContext('2d'), 5, 7, sx, sy, w, h);
    return await hash(a.getContext('2d').getImageData(0, 0, w + 5, h + 7).data) === await hash(b.getContext('2d').getImageData(0, 0, w + 5, h + 7).data);
  };
  out.whole = await part(0, 0, W, H); out.part = await part(301, 57, 2101, 1003);
  // 2. repeated single exports, crop + rotate + straighten, glow on
  window.tauriNative = () => true; const saved = []; window.saveFilesNative = async (its) => { for (const i of its) saved.push(await hash(i.content)); return its.map((i) => ({ ok: true, path: '/o/' + i.fname })); };
  const gp = getFXParams; window.getFXParams = (...a) => { const p = gp(...a); p.halation = { ...p.halation, enabled: true, amount: 60, spektra: !!window._spk, sharp: 50 }; p.bloom = { ...p.bloom, enabled: true, amount: 40 }; return p; };
  const st = shouldTile, rnd = Math.random; Math.random = () => 0.37;
  // live GL bytes of the export renderer when its picture is read back, and its largest live set
  const dp = FXR.prototype.drawPixelsTo, ib = FXR.prototype._initBufs; out.atRead = 0; out.peak = 0;
  FXR.prototype.drawPixelsTo = function (...a) { if (this === FXExport && !out.skip) out.atRead = Math.max(out.atRead, this._bufStats().totalBytes, this.imgTx ? 1 : 0); return dp.apply(this, a); };
  // (spkQ*: downsampled at real export sizes, full size only on a picture as small as this one)
  FXR.prototype._initBufs = function (...a) { const q = ib.apply(this, a); if (this === FXExport && this.w * this.h > 1e6) out.peak = Math.max(out.peak, Object.entries(this._bufLive).reduce((t, [n, e]) => t + (/^spkQ/.test(n) ? 0 : e.bytes), 0) / (this.w * this.h)); return q; };
  await loadFXImages(files); const g = { ...defGeom(), rot: 180, angle: 2, crop: { x: 0.05, y: 0.05, w: 0.9, h: 0.9 } };
  fxImages.forEach((i) => { i.geom = g; }); updateWork();
  const big = () => __cv.filter((c) => c.width * c.height > 1e6 && c !== fxWork).length; __cv.length = 0; window._w0 = fxWork;
  setExportScope('current'); await exportFX(); await exportFX();
  out.same = saved[0] === saved[1]; out.stats = FXExport._bufStats().totalBytes; out.cv = [FXExport.cv.width, FXExport.cv.height]; out.tex = !!FXExport.imgTx; out.big1 = big(); out.work = window._w0 === fxWork;
  window._spk = true; out.classic = out.peak; out.peak = 0; await exportFX(); out.spektra = out.peak; window._spk = false; saved.length = 2;
  out.skip = true; window.shouldTile = () => true; await exportFX(); await exportFX(); out.tiled = saved[2] === saved[3]; out.big2 = big();
  window.shouldTile = st; setExportScope('all'); await exportFX(); out.batch = saved.length === 6 && saved[4] === saved[0]; out.big3 = big(); out.stats2 = FXExport._bufStats().totalBytes;
  Math.random = rnd; return out;
});
check(r.whole && r.part, 'strip-wise readback equals getPixels, whole frame and part');
check(r.stats === 0 && r.stats2 === 0 && !r.tex && r.cv.join() === '1,1', `export renderer holds nothing photo-sized after an export (${JSON.stringify([r.stats, r.stats2, r.cv, r.tex])})`);
check(r.atRead === 0, `scratch buffers are gone before the picture is read back (${r.atRead})`);
check(r.classic > 0 && r.classic < 45 && r.spektra > 0 && r.spektra < 45, `glow needs at most five full-size half-float buffers, Classic and Spektra with bloom (${r.classic.toFixed(1)} and ${r.spektra.toFixed(1)} bytes per pixel)`);
check(r.same && r.tiled, 'a repeated export writes the same file, single pass and tiled');
check(r.batch, 'a batch writes every photo, the first identical to its single export');
check(r.big1 === 0 && r.big2 === 0 && r.big3 === 0, `no full-size canvas left filled after exports (${[r.big1, r.big2, r.big3]})`);
await br.close(); server.close();
if (fails.length) { console.error('export_memory_release FAILED\n' + fails.join('\n')); process.exit(1); }
console.log('export_memory_release passed');
