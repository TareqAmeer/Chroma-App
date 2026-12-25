#!/usr/bin/env node
// Auto-enhance in the real page: look-aware result, Amount slider, toggle-off, undo, photo switch, faces.
//   node test/auto_enhance_ui.mjs
const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.jpg': 'image/jpeg', '.json': 'application/json', '.css': 'text/css' };
const server = createServer(async (req, res) => {
  const f = path.join(ROOT, decodeURIComponent(req.url.split('?')[0]));
  if (!f.startsWith(ROOT)) { res.writeHead(403); res.end(); return; }
  try { const d = await readFile(f); res.writeHead(200, { 'Content-Type': MIME[path.extname(f)] || 'application/octet-stream' }); res.end(d); } catch { res.writeHead(404); res.end(); }
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const browser = await chromium.launch({
  ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {}),
  args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--disable-dev-shm-usage'],
});
let failed = 0;
const check = (ok, name, extra = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${extra ? ' — ' + extra : ''}`); if (!ok) failed++; };
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 950 } });
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html`, { waitUntil: 'load' });
  await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof autoEnhance === 'function');
  const files = ['woman-crossing.jpg', 'power-lines.jpg'];
  const b64 = await Promise.all(files.map(async f => (await readFile(path.join(ROOT, 'test/fixtures/chr246-real', f))).toString('base64')));
  await page.evaluate(async ({ files, b64 }) => {
    await loadFXImages(files.map((n, i) => new File([Uint8Array.from(atob(b64[i]), c => c.charCodeAt(0))], n, { type: 'image/jpeg' })));
  }, { files, b64 });
  await page.waitForFunction(() => fxImages.length === 2 && (fxWork || fxImg));
  await page.evaluate(() => {
    window.__v = () => _AE_IDS.map(id => +document.getElementById(id).value);
    window.__row = () => document.getElementById('row-auto-amt').style.display !== 'none';
    window.__btn = () => document.querySelector('[onclick="autoEnhance()"]').classList.contains('on');
  });
  const state = () => page.evaluate(() => ({ v: __v(), row: __row(), btn: __btn(), adj: document.getElementById('tg-adjust').classList.contains('on') }));

  let s = await state(); check(!s.row && !s.btn, 'Amount is hidden before Auto');
  await page.evaluate(() => autoEnhance()); s = await state(); const plain = s.v;
  check(s.v.some(v => v) && s.row && s.btn && s.adj, 'Auto sets sliders, shows Amount, turns Tone on', JSON.stringify(s.v));
  const amount = v => page.evaluate(v => { const e = document.getElementById('sl-auto-amt'); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); }, v);
  await amount(50); s = await state();
  check(s.v.every((v, i) => Math.abs(v - plain[i] / 2) <= 0.5) && s.row && s.btn, 'Amount 50 halves every slider', JSON.stringify(s.v));
  await amount(0); s = await state(); check(s.v.every(v => v === 0) && s.row, 'Amount 0 is no change, and the row stays');
  await amount(100); s = await state(); check(JSON.stringify(s.v) === JSON.stringify(plain), 'Amount 100 restores Auto exactly');
  await page.evaluate(() => { const e = document.getElementById('sl-adj-con'); e.value = 33; e.dispatchEvent(new Event('input', { bubbles: true })); });
  await amount(50); s = await state(); check(s.v[7] === 33 && !s.btn && s.row, 'A slider you moved yourself is left alone');
  await page.evaluate(() => autoEnhance()); s = await state(); check(JSON.stringify(s.v) === JSON.stringify(plain) && s.btn, 'Auto runs again after a manual change');
  await page.evaluate(() => autoEnhance()); s = await state(); check(s.v.every(v => v === 0) && !s.row && !s.btn, 'Second click turns Auto off');

  await page.waitForTimeout(600); await page.evaluate(() => autoEnhance()); await page.waitForTimeout(700);
  await page.evaluate(() => fxUndoBtnClick(new MouseEvent("click"))); await page.waitForTimeout(300); s = await state();
  check(s.v.every(v => v === 0) && !s.row, 'Undo removes Auto and hides Amount', JSON.stringify(s));

  await page.evaluate(() => autoEnhance());
  await page.evaluate(() => fxSelectImage(1)); await page.waitForTimeout(500); s = await state(); check(!s.row && !s.btn, 'Amount hides on another photo');
  await page.evaluate(() => fxSelectImage(0)); await page.waitForTimeout(500); s = await state(); check(s.row && s.btn, 'and returns with the photo');
  await page.evaluate(() => autoEnhance());

  // A dark look needs more exposure; the measured brightness must land nearer the plain result.
  const look = await page.evaluate(async () => {
    const plain = await autoEnhanceFor(fxWork || fxImg);
    fxState.lut = identLUT().map(v => v * 0.7);
    const dark = await autoEnhanceFor(fxWork || fxImg); fxState.lutMix = 0;
    const off = await autoEnhanceFor(fxWork || fxImg); fxState.lutMix = 1; fxState.lut = null;
    return { plain, dark, off };
  });
  check(look.dark.exp > look.plain.exp + 3, 'A darkening look gets more exposure', `${look.plain.exp} -> ${look.dark.exp}`);
  check(JSON.stringify(look.off) === JSON.stringify(look.plain), 'A look at 0% changes nothing');
  const print = await page.evaluate(async () => { const k = Object.keys(PRINT_PRESETS)[0]; fxState.print = k; const p = await autoEnhanceFor(fxWork || fxImg); fxState.print = null; return p; });
  check(Object.values(print).every(Number.isFinite), 'Works with a print profile', JSON.stringify(print));

  // The JS copy of the Tone maths must agree with the shader it predicts.
  const diff = await page.evaluate(async P => {
    const src = fxWork || fxImg, w = 128, h = Math.round(128 * (src.naturalHeight || src.height) / (src.naturalWidth || src.width));
    const c = document.createElement('canvas'); c.width = w; c.height = h; c.getContext('2d').drawImage(src, 0, 0, w, h);
    const d = c.getContext('2d').getImageData(0, 0, w, h).data, p = getFXParams({ ...domAdjustVals(), ...P });
    p.adjust.enabled = true; p.masks = []; for (const k of ['grain', 'halation', 'bloom', 'artifacts']) p[k].enabled = false; p.vignette = 0;
    const o = await processToCanvas(p, c, w, h, () => {}), g = o.getContext('2d').getImageData(0, 0, w, h).data, e = autoToneRender(d, P);
    let s = 0; for (let i = 0; i < d.length; i += 4) for (let k = 0; k < 3; k++) s += Math.abs(g[i + k] - e[i + k]);
    return s / (w * h * 3);
  }, look.plain);
  check(diff < 1.5, 'Predicted tones match the real renderer', diff.toFixed(2) + ' of 255');

  const face = await page.evaluate(async () => {
    const had = window.__TAURI__; let asked = null;
    window.__TAURI__ = { core: { invoke: async (cmd) => { asked = cmd; throw new Error('no detector'); } } };
    const r = await autoEnhanceFor(fxWork || fxImg); if (had) window.__TAURI__ = had; else delete window.__TAURI__;
    return { asked, ok: Number.isFinite(r.exp), same: JSON.stringify(r) };
  });
  check(face.asked === 'scrfd_detect' && face.same === JSON.stringify(look.plain), 'A failed face detector falls back to the whole photo');
  check(!errors.length, 'No page errors', errors.join(' | '));
  await page.evaluate(() => autoEnhance()); await page.waitForTimeout(400);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
} finally { await browser.close(); server.close(); }
console.log(failed ? `${failed} FAILED` : 'all passed'); process.exit(failed ? 1 : 0);
