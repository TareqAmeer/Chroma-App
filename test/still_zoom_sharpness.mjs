#!/usr/bin/env node
// A zoomed photo must be at least as sharp standing still as while it is being dragged.
// The Mac app shows a sharp device-pixel copy ("crisp view") once the photo stops. The coarse pan underlay sits above that copy, and
// when it was left visible the still photo was ~2.7x softer than the moving one. Chromium runs the same path with __fxCrispForce;
// WKWebView's own layer scaling is NOT covered here (tools/diagnostics/parity_bench.mjs measures that in the real app).
const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const server = createServer(async (req, res) => {
  try {
    const file = path.resolve(root, '.' + decodeURIComponent(new URL(req.url, 'http://127.0.0.1').pathname));
    res.setHeader('Cross-Origin-Opener-Policy', 'same-origin'); res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    res.setHeader('Content-Type', file.endsWith('.html') ? 'text/html' : file.endsWith('.js') ? 'text/javascript' : 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404).end('nf'); }
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const browser = await chromium.launch({ ...(process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH } : {}),
  args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--disable-gpu-sandbox', '--disable-dev-shm-usage', '--enable-unsafe-swiftshader'] });
let ok = true;
try {
  const page = await browser.newPage({ viewport: { width: 1300, height: 760 }, deviceScaleFactor: 2 });
  await page.addInitScript(() => { window.__fxCrispForce = true;
    localStorage.setItem('chromasmith-tour-seen-v1', '1'); }); // no first-run tip over the photo
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html?deskx=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof FX !== 'undefined' && FX.ok, null, { timeout: 60000 });
  await page.evaluate(async () => {
    // Seeded noise, repeated: every part of the photo has the same fine detail, so sharpness does not depend on the pan position.
    const n = 600, t = document.createElement('canvas'); t.width = t.height = n; const tg = t.getContext('2d'), d = tg.createImageData(n, n); let s = 7;
    for (let i = 0; i < d.data.length; i += 4) { s = (s * 1103515245 + 12345) & 0x7fffffff; d.data[i] = d.data[i + 1] = d.data[i + 2] = 64 + (s >> 16) % 128; d.data[i + 3] = 255; }
    tg.putImageData(d, 0, 0);
    const c = document.createElement('canvas'); c.width = 4800; c.height = 3200; const g = c.getContext('2d');
    for (let y = 0; y < c.height; y += n) for (let x = 0; x < c.width; x += n) g.drawImage(t, x, y);
    const blob = await new Promise(r => c.toBlob(r, 'image/png'));
    await loadFXImages([new File([blob], 'a.png', { type: 'image/png' })]);
  });
  await page.waitForFunction(() => fxImages.length && fxWork, null, { timeout: 30000 });
  const at = await page.evaluate(() => { const r = document.getElementById('fx-wrap').getBoundingClientRect(); return [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2)]; });
  const sharpness = async () => {
    const shot = await page.screenshot({ clip: { x: at[0] - 100, y: at[1] - 75, width: 200, height: 150 } });
    return page.evaluate(async b64 => {
      const i = new Image(); i.src = 'data:image/png;base64,' + b64; await i.decode();
      const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const g = c.getContext('2d'); g.drawImage(i, 0, 0);
      const D = g.getImageData(0, 0, c.width, c.height).data, w = c.width; let sum = 0, n = 0;
      for (let y = 1; y < c.height - 1; y++) for (let x = 1; x < w - 1; x++) { const k = (y * w + x) * 4; sum += Math.abs(4 * D[k] - D[k - 4] - D[k + 4] - D[k - w * 4] - D[k + w * 4]); n++; }
      return sum / n;
    }, shot.toString('base64'));
  };
  const settled = () => page.waitForFunction(() => _fxCrispOn && !_fxPreviewInteracting && (!_fxCropShown || (_fxFullBase.canvas && !_fxFullBase.timer)), null, { timeout: 30000 }).catch(() => {})
    .then(() => page.waitForTimeout(1500)); // the underlay is rebuilt on idle, after the sharp copy
  for (const borders of [false, true]) {
    await page.evaluate(b => {
      if (b) document.getElementById('tg-borders').click();
      if (!!getFXParams().bordersEnabled !== b) throw new Error('borders toggle did not apply');
      _resetZoom(false); renderPreview();
    }, borders);
    await page.waitForTimeout(1000);
    await page.evaluate(() => { fxZoom = _fxPctToZoom(100); _applyZoom(); });
    await settled();
    await page.mouse.move(...at); await page.mouse.down();
    for (let i = 1; i <= 6; i++) await page.mouse.move(at[0] + i * 3.4, at[1] + i * 2.6);
    await page.waitForFunction(() => !_fxCrispOn, null, { timeout: 15000 }).catch(() => {}); // the copy steps aside once the GPU is idle
    await page.waitForTimeout(100);
    const moving = await sharpness(), copyWhileMoving = await page.evaluate(() => _fxCrispOn);
    await page.mouse.up(); await settled();
    const still = await sharpness(), pass = !copyWhileMoving && moving > 1 && still >= moving * 0.98;
    ok = ok && pass;
    console.log(`${pass ? 'PASS' : 'FAIL'} 100% ${borders ? 'with borders' : 'no borders'}: still ${still.toFixed(1)}, moving ${moving.toFixed(1)}`);
  }
} finally { await browser.close(); server.close(); }
process.exit(ok ? 0 : 1);
