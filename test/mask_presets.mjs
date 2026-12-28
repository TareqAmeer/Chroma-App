#!/usr/bin/env node
// One-click mask presets in the real page: finds the area, adds one editable mask, Strength, toggle-off, undo,
// cropped/flipped photos, faces, and the web version (Richer sky only). Native models are replaced by known shapes.
const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import { createServer } from 'node:http';
import { readFile, mkdir } from 'node:fs/promises';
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
  await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof mskPresetToggle === 'function');
  // Blue sky over the top 40%, grey ground, a dark "person" on the left half of the ground.
  await page.evaluate(async () => {
    document.querySelector('[data-tour-action="close"]')?.click(); document.getElementById('cs-modal-ov')?.remove();
    const c = document.createElement('canvas'); c.width = 600; c.height = 400; const g = c.getContext('2d');
    const s = g.createLinearGradient(0, 0, 0, 160); s.addColorStop(0, '#3f78c8'); s.addColorStop(1, '#86b2e6'); g.fillStyle = s; g.fillRect(0, 0, 600, 160);
    g.fillStyle = '#7c7668'; g.fillRect(0, 160, 600, 240); g.fillStyle = '#4a3a30'; g.fillRect(60, 120, 120, 260);
    const b = await new Promise(r => c.toBlob(r, 'image/png'));
    await loadFXImages([new File([b], 'scene.png', { type: 'image/png' })]);
  });
  await page.waitForFunction(() => fxImages.length === 1 && (fxWork || fxImg));
  await page.evaluate(() => {
    fxSection('local', true); mskRebuild();
    window.__tiles = () => [...document.querySelectorAll('#msk-presets [data-preset]')].map(b => b.dataset.preset + (b.classList.contains('on') ? '*' : ''));
    window.__at = (m, nx, ny) => m.px[Math.min(m.mtH - 1, ny * m.mtH | 0) * m.mtW + Math.min(m.mtW - 1, nx * m.mtW | 0)];
  });
  check((await page.evaluate(() => __tiles())).join() === 'sky', 'Web version offers Richer sky only');

  let r = await page.evaluate(async () => {
    await mskPresetToggle('sky'); const m = fxState.masks[0];
    return { n: fxState.masks.length, name: m?.name, exp: m?.exp, sat: m?.sat, amount: m?.amount, sky: __at(m, .8, .1), ground: __at(m, .8, .8), tiles: __tiles(), row: document.getElementById('row-msk-preset-str').style.display, on: document.getElementById('tg-local').classList.contains('on') };
  });
  check(r.n === 1 && r.name === 'Richer sky' && r.exp < 0 && r.sat > 0 && r.amount === 50 && r.sky > 200 && r.ground < 40 && r.tiles[0] === 'sky*' && r.row === '' && r.on, 'Richer sky adds one adjusted sky mask at Strength 50', JSON.stringify(r));

  r = await page.evaluate(() => {
    const e = document.getElementById('sl-msk-preset-str'); e.value = 80; e.dispatchEvent(new Event('input', { bubbles: true }));
    const a = document.querySelector('#local-ctl input[data-k="amount"]'), both = [fxState.masks[0].amount, a && +a.value];
    a.value = 30; a.dispatchEvent(new Event('input', { bubbles: true })); return [...both, +e.value];
  });
  check(r.join() === '80,80,30', 'Strength and the mask Amount stay in step', r.join());
  r = await page.evaluate(() => { const m = _mskFromSnap(JSON.parse(JSON.stringify(_mskToSnap(fxState.masks[0])))); return [m.preset, m.amount, m.px?.length || !!m.pxb64]; });
  check(r[0] === 'sky' && r[1] === 30 && !!r[2], 'A saved preset mask comes back as one', JSON.stringify(r));
  await page.waitForTimeout(700);
  r = await page.evaluate(async () => { await mskPresetToggle('sky'); return [fxState.masks.length, __tiles().join()]; });
  check(r.join() === '0,sky', 'Second click removes it', r.join());
  await page.waitForTimeout(700);
  r = await page.evaluate(async () => { await fxUndo(); return [fxState.masks.length, fxState.masks[0]?.preset]; });
  check(r.join() === '1,sky', 'Undo brings it back', r.join());

  r = await page.evaluate(async () => {
    await mskPresetToggle('sky'); fxHistoryFlush(); const it = curItem(), old = it.geom;
    it.geom = { ...(old || {}), flipV: true }; await mskPresetToggle('sky'); const m = fxState.masks[0], v = [__at(m, .8, .1), __at(m, .8, .9)];
    await mskPresetToggle('sky'); it.geom = old; return v;
  });
  check(r[0] < 40 && r[1] > 200, 'On a flipped photo the mask follows the picture on screen', r.join());

  // Desktop: stand-ins for the native models.
  r = await page.evaluate(async () => {
    const frame = (hd, bodies) => { const h = new TextEncoder().encode(JSON.stringify(hd)), n = bodies.reduce((a, b) => a + b.length, 0), b = new Uint8Array(4 + h.length + n); new DataView(b.buffer).setUint32(0, h.length, true); b.set(h, 4); let o = 4 + h.length; for (const x of bodies) { b.set(x, o); o += x.length; } return b.buffer; };
    window.__faces = [{ x0: .13, y0: .32, x1: .27, y1: .5 }];
    window.__TAURI__ = { core: { invoke: async (cmd, arg) => {
      const hd = arg && arg.buffer ? JSON.parse(new TextDecoder().decode(arg.slice(4, 4 + new DataView(arg.buffer, arg.byteOffset).getUint32(0, true)))) : null;
      if (cmd === 'matte_models') return ['modnet'];
      if (cmd === 'scene_detect') return [];
      if (cmd === 'matte_run') { const o = new Uint8Array(hd.width * hd.height); for (let y = 0; y < hd.height; y++) for (let x = 0; x < hd.width; x++) if (x > hd.width * .1 && x < hd.width * .3 && y > hd.height * .3 && y < hd.height * .95) o[y * hd.width + x] = 255; return frame({ width: hd.width, height: hd.height, model: hd.model }, [o]); }
      if (cmd === 'scrfd_detect') return __faces.map(f => ({ x0: f.x0 * hd.width, y0: f.y0 * hd.height, x1: f.x1 * hd.width, y1: f.y1 * hd.height, score: .9, kps: [] }));
      if (cmd === 'faceparse_run') { const n = hd.width, z = () => new Uint8Array(n * n), skin = z(); for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (Math.hypot(x / n - .5, y / n - .5) < .28) skin[y * n + x] = 255; return frame({ width: n, height: n }, [z(), z(), z(), z(), skin]); }
      throw new Error('missing ' + cmd);
    } } };
    mskRebuild(); const tiles = __tiles();
    for (const k of ['subject', 'face', 'background']) await mskPresetToggle(k);
    const by = k => fxState.masks.find(m => m.preset === k), S = by('subject'), F = by('face'), B = by('background');
    return { tiles, n: fxState.masks.length, S: S && [__at(S, .2, .6), __at(S, .8, .6), S.exp], F: F && [__at(F, .2, .41), __at(F, .2, .8), F.exp, F.aiSelectionMode], B: B && [__at(B, .2, .6), __at(B, .8, .6), B.exp, B.sat], after: __tiles(), again: F && _mskIsOneShotAI(F) };
  });
  check(r.tiles.join() === 'subject,face,sky,background', 'Desktop offers all four', r.tiles.join());
  check(r.n === 3 && r.after.join() === 'subject*,face*,sky,background*', 'Presets add up, one mask each', JSON.stringify(r.after));
  check(r.S && r.S[0] > 200 && r.S[1] < 40 && r.S[2] > 0, 'Brighten subject covers the subject and brightens it', JSON.stringify(r.S));
  check(r.F && r.F[0] > 200 && r.F[1] < 40 && r.F[2] > 0 && r.again, 'Brighten face covers the face only, and can be found again on another photo', JSON.stringify(r.F));
  check(r.B && r.B[0] < 40 && r.B[1] > 200 && r.B[2] < 0 && r.B[3] < 0, 'Calmer background leaves the subject alone', JSON.stringify(r.B));
  // The faces reach the subject choice on every route, or a sharper passer-by wins over the person in front (Auto test photos 04 and 07).
  r = await page.evaluate(async () => {
    const it = curItem(), old = mskFocusPick, was = __faces; let got; mskFocusPick = (l, sharp, f) => { got = f; return []; };
    __faces = [{ x0: .3, y0: .3, x1: .4, y1: .5 }];
    try { await _mskSubjectFromDetections(it, [{ group: 'people', kind: 'person', box: { x0: .2, y0: .2, x1: .6, y1: 1 } }]); } finally { mskFocusPick = old; __faces = was; }
    return got && got.length === 1 && Math.abs(got[0].x0 - .3) < .01;
  });
  check(r === true, 'The subject finder is told where the faces are', JSON.stringify(r));
  r = await page.evaluate(async () => { await mskPresetToggle('face'); __faces = []; const n = fxState.masks.length; await mskPresetToggle('face'); return [n, fxState.masks.length, document.querySelector('[data-preset="face"]').disabled]; });
  check(r.join() === '2,2,false', 'No face: says so and adds nothing', r.join());
  if (process.env.SHOT) { await mkdir(path.dirname(process.env.SHOT), { recursive: true }); await page.evaluate(() => { mskSel = 0; mskRebuild(); }); await page.waitForTimeout(900); await page.screenshot({ path: process.env.SHOT }); }

  r = await page.evaluate(() => {
    const d = (r, g, b) => { const o = new Uint8ClampedArray(400); for (let i = 0; i < 100; i++) o.set([r, g, b, 255], i * 4); return o; }, all = new Uint8ClampedArray(100).fill(255), half = all.map((v, i) => i < 50 ? 255 : 0);
    return { dark: mskPresetPlan('subject', d(60, 50, 45), half, 0).exp, light: mskPresetPlan('subject', d(225, 220, 215), half, 0).exp, blown: mskPresetPlan('sky', d(255, 255, 255), half, 0), pushed: mskPresetPlan('sky', d(200, 200, 205), half, 1.5), none: mskPresetPlan('sky', d(90, 130, 200), new Uint8ClampedArray(100), 0) };
  });
  check(r.dark === 1 && r.light < .7, 'A bright subject is lifted less, so it does not clip', `${r.dark} / ${r.light}`);
  check(!r.blown.exp && !r.blown.dehaze && !r.pushed.exp, 'Blown sky is never darkened to grey', JSON.stringify([r.blown, r.pushed]));
  check(r.none === null, 'No area, no mask');
  check(!errors.length, 'No page errors', errors.join(' | '));
} finally { await browser.close(); server.close(); }
process.exitCode = failed ? 1 : 0;
