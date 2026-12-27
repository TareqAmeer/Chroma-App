#!/usr/bin/env node
// All FX without a saved recipe: photos get halation 50 with shadow protect 10. Videos keep the panel's
// starting values, and amounts changed by hand are never overwritten. Editor button and Gallery button.
const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import assert from 'node:assert/strict';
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
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html?deskx=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof FX !== 'undefined' && FX.ok && _fxPristineDefault, null, { timeout: 60000 });
  const r = await page.evaluate(async () => {
    const open = async name => {
      const c = document.createElement('canvas'); c.width = 600; c.height = 400; const g = c.getContext('2d'); g.fillStyle = '#864'; g.fillRect(0, 0, 600, 400);
      g.fillStyle = '#fff'; g.fillText(name, 50, 50); // identical bytes would bring back the earlier edit
      const blob = await new Promise(res => c.toBlob(res, 'image/png'));
      await loadFXImages([new File([blob], name, { type: 'image/png' })]);
      for (let i = 0; i < 1500 && !(fxImages[0] && fxImages[0].name === name.replace('.png', '')); i++) await new Promise(res => setTimeout(res, 20));
      if (!(fxImages[0] && fxImages[0].name === name.replace('.png', ''))) throw new Error(name + ' did not open');
    };
    const val = () => ({ on: document.getElementById('tg-hal').classList.contains('on'), a: +document.getElementById('sl-hal-a').value, p: +document.getElementById('sl-hal-p').value,
      shown: document.getElementById('vl-hal-a').textContent + ' ' + document.getElementById('vl-hal-p').textContent, render: getFXParams().halation });
    const pick = s => ({ on: s.toggles.hal, a: +s.sliders['hal-a'], p: +s.sliders['hal-p'] });
    const set = (a, p) => { document.getElementById('sl-hal-a').value = a; document.getElementById('sl-hal-p').value = p; fxUpdate(); };
    localStorage.removeItem('chromasmith.allfx.v1');
    const out = {};
    await open('a.png'); out.before = val(); enableAll(); out.photo = val(); fxHistoryPush(); fxUndo(); await new Promise(res => setTimeout(res, 300)); out.undone = val();
    await open('b.png'); set(33, 0); enableAll(); out.custom = val();
    await open('c.png'); fxImages[0].kind = 'video'; enableAll(); out.video = val(); fxImages[0].kind = undefined;
    const base = () => JSON.parse(JSON.stringify(_fxPristineDefault)), mine = base(); mine.sliders['hal-a'] = 33;
    out.gallery = pick(chromasmithAllFxApplyTo(null, false)); out.gallerySaved = pick(chromasmithAllFxApplyTo(base(), false));
    out.galleryCustom = pick(chromasmithAllFxApplyTo(mine, false)); out.galleryVideo = pick(chromasmithAllFxApplyTo(null, true));
    return out;
  });
  const is = (v, on, a, p, what) => assert.deepEqual({ on: v.on, a: v.a, p: v.p }, { on, a, p }, what);
  is(r.before, false, 70, 0, 'a fresh photo');
  is(r.photo, true, 50, 10, 'All FX on a photo');
  assert.match(r.photo.shown, /^50\D* 10\D*$/, 'readouts follow');
  assert.equal(r.photo.render.amount, 50); assert.ok(Math.abs(r.photo.render.protect - 0.015) < 1e-9, 'the render uses the same values');
  is(r.undone, false, 70, 0, 'undo');
  is(r.custom, true, 33, 0, 'an amount set by hand stays');
  is(r.video, true, 70, 0, 'a video keeps the starting values');
  is(r.gallery, true, 50, 10, 'Gallery, unedited photo'); is(r.gallerySaved, true, 50, 10, 'Gallery, edited photo');
  is(r.galleryCustom, true, 33, 0, 'Gallery, amount set by hand'); is(r.galleryVideo, true, 70, 0, 'Gallery, video');
  assert.deepEqual(errors, []);
  console.log('PASS: All FX halation on photos');
} finally { await browser.close(); server.close(); }
