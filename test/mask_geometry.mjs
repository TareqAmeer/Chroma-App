#!/usr/bin/env node
// AI masks on flipped, rotated, straightened and cropped photos: the models read the original photo, masks live in the frame on
// screen. Every tool must land on the object as shown, and prompts must reach the model in the original's frame.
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
  await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof _mskShown === 'function');
  // Original photo: blue sky over the top 40%, grey ground, one red object at x .15-.35, y .55-.85.
  await page.evaluate(async () => {
    document.querySelector('[data-tour-action="close"]')?.click(); document.getElementById('cs-modal-ov')?.remove();
    const c = document.createElement('canvas'); c.width = 600; c.height = 400; const g = c.getContext('2d');
    const s = g.createLinearGradient(0, 0, 0, 160); s.addColorStop(0, '#3f78c8'); s.addColorStop(1, '#86b2e6'); g.fillStyle = s; g.fillRect(0, 0, 600, 160);
    g.fillStyle = '#7c7668'; g.fillRect(0, 160, 600, 240); g.fillStyle = '#d02010'; g.fillRect(90, 220, 120, 120);
    await loadFXImages([new File([await new Promise(r => c.toBlob(r, 'image/png'))], 'scene.png', { type: 'image/png' })]);
  });
  await page.waitForFunction(() => fxImages.length === 1 && fxWork);
  await page.evaluate(() => {
    window.__calls = [];
    const frame = (h, body) => { const j = new TextEncoder().encode(JSON.stringify(h)), o = new Uint8Array(4 + j.length + body.length); new DataView(o.buffer).setUint32(0, j.length, true); o.set(j, 4); o.set(body, 4 + j.length); return o.buffer; };
    const object = (w, h) => { const o = new Uint8Array(w * h); for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (x >= w * .15 && x < w * .35 && y >= h * .55 && y < h * .85) o[y * w + x] = 255; return o; };
    window.__TAURI__ = { core: { invoke: async (cmd, a) => {
      if (a instanceof Uint8Array) { const n = new DataView(a.buffer).getUint32(0, true); a = { ...JSON.parse(new TextDecoder().decode(a.subarray(4, 4 + n))), body: a.slice(4 + n) }; }
      __calls.push({ cmd, a });
      if (/^sam2?_(points|box)$/.test(cmd)) { const d = samInputDims(); return frame({ width: d.w, height: d.h }, object(d.w, d.h)); }
      if (cmd === 'subject_learn') return { id: a.id, name: a.name, refs: [] };
      if (cmd === 'subject_list') return [];
      throw new Error('missing ' + cmd);
    } } };
    // The photo counts as already encoded, so only the prompt itself reaches the fake model.
    samEnsureEncoded = async () => { _samToken = 'tok'; _sam2Token = null; };
    window.__shown = () => { const w = 90, h = 60, c = document.createElement('canvas'); c.width = w; c.height = h; const x = c.getContext('2d', { willReadFrequently: true }); x.drawImage(fxWork, 0, 0, w, h); const d = x.getImageData(0, 0, w, h).data; return { w, h, red: (i) => d[i * 4] > 150 && d[i * 4 + 1] < 90, blue: i => d[i * 4 + 2] > d[i * 4] + 45 }; };
    // Overlap (IoU) of a mask with the pixels of that colour in the photo as displayed.
    window.__iou = (m, kind) => { const s = __shown(); let a = 0, b = 0; for (let y = 0; y < s.h; y++) for (let x = 0; x < s.w; x++) { const p = m.px[((y + .5) / s.h * m.mtH | 0) * m.mtW + ((x + .5) / s.w * m.mtW | 0)] > 127, q = s[kind](y * s.w + x); if (p && q) a++; if (p || q) b++; } return b ? +(a / b).toFixed(3) : 0; };
  });
  const cases = [
    ['unedited', {}],
    ['flipped upside down', { flipV: true }],
    ['mirrored', { flipH: true }],
    ['turned 90°', { rot: 90 }],
    ['turned 270° and mirrored', { rot: 270, flipH: true }],
    ['cropped', { crop: { x: .1, y: .2, w: .5, h: .75 } }],
    ['straightened, cropped and turned', { angle: 6, rot: 90, crop: { x: .05, y: .05, w: .8, h: .7 } }],
  ];
  for (const [name, geom] of cases) {
    const r = await page.evaluate(async geom => {
      const it = curItem(), g = curGeom(); Object.assign(g, { rot: 0, flipH: false, flipV: false, angle: 0, crop: null }, geom);
      fxState.masks = []; mskSel = -1; updateWork(); await new Promise(r => setTimeout(r, 300)); __calls.length = 0;
      const out = {};
      const sky = { type: 'brush', origin: 'sky' }; mskGenerateSky(sky); out.sky = __iou(sky, 'blue');
      // A tap in the middle of the object as displayed.
      const s = __shown(); let n = 0, sx = 0, sy = 0; for (let i = 0; i < s.w * s.h; i++) if (s.red(i)) { n++; sx += i % s.w + .5; sy += (i / s.w | 0) + .5; }
      const tap = _uvToSource(sx / n / s.w, sy / n / s.h);
      const m = mskAdd('ai') || fxState.masks[mskSel]; m.aiPoints = [{ ...tap, positive: true }];
      const res = await samRunPoints(m, { silent: true, preferredBackend: 'sam_points' });
      out.res = res; out.point = __calls.find(c => c.cmd === 'sam_points')?.a.points[0]; out.object = __iou(m, 'red');
      const back = _healFwd(tap.nx, tap.ny); out.round = Math.hypot(back.nx - sx / n / s.w, back.ny - sy / n / s.h);
      // Teaching a subject hands the model its own frame and size back.
      const t = _mskModelRaster(m), d = samInputDims(); let ok = t.w === d.w && t.h === d.h, hit = 0, all = 0;
      for (let y = 0; y < t.h; y++) for (let x = 0; x < t.w; x++) { const q = x >= t.w * .15 && x < t.w * .35 && y >= t.h * .55 && y < t.h * .85, p = t.px[y * t.w + x] > 127; if (p && q) hit++; if (p || q) all++; }
      out.teach = ok ? +(hit / all).toFixed(3) : 0;
      const u = _mskUnstretched(m); out.dims = [u.mtW / u.mtH, fxWork.width / fxWork.height];
      out.eyes = __iou(u, 'red');
      return out;
    }, geom);
    const inObject = r.point && r.point.x > .15 && r.point.x < .35 && r.point.y > .55 && r.point.y < .85;
    check(r.sky > .9, `${name}: Sky covers the sky as shown`, String(r.sky));
    check(r.object > .85 && inObject && r.round < .01, `${name}: AI Select sends the original's point and lands on the object`, JSON.stringify([r.object, r.point, r.res]));
    check(r.teach > .85, `${name}: teaching a subject uses the original's frame`, String(r.teach));
    check(Math.abs(r.dims[0] / r.dims[1] - 1) < .03 && r.eyes > .85, `${name}: face and eye search see the mask in the photo's proportions`, r.dims.map(v => v.toFixed(3)).join(' / '));
  }

  // Real mouse: scribble, then a rectangle, over the object on an upside-down photo.
  for (const mode of ['scribble', 'box']) {
    const box = await page.evaluate(async mode => {
      Object.assign(curGeom(), { rot: 0, flipH: false, flipV: true, angle: 0, crop: null }); updateWork(); renderPreview(); await new Promise(r => setTimeout(r, 500));
      fxSection('local', true); document.getElementById('tg-local').classList.contains('on') || toggleFX('local');
      fxState.masks = []; const m = mskAdd('ai') || fxState.masks[mskSel]; mskSel = fxState.masks.indexOf(m); mskRebuild(); m.aiPoints = []; delete m.aiBox;
      mskAiPromptMode = mode; mskAiTapMode = true; _mskAiToolApply(); __calls.length = 0;
      const r = document.getElementById('fx-canvas').getBoundingClientRect(); return { l: r.left, t: r.top, w: r.width, h: r.height };
    }, mode);
    await page.evaluate(() => document.getElementById('cs-modal-ov')?.remove()); // a first-run dialog can open late, over the photo
    // Upside down, the object shows at x .15-.35, y .15-.45.
    const at = (x, y) => [box.l + box.w * x, box.t + box.h * y];
    await page.mouse.move(...at(.17, .18)); await page.mouse.down(); await page.mouse.move(...at(.25, .3), { steps: 4 }); await page.mouse.move(...at(.33, .42), { steps: 4 }); await page.mouse.up();
    await page.waitForFunction(() => __calls.some(c => /^sam2?_(points|box)$/.test(c.cmd)), null, { timeout: 5000 }).catch(() => {});
    await page.waitForTimeout(500);
    const g = await page.evaluate(() => { const c = __calls.find(c => /^sam2?_(points|box)$/.test(c.cmd)), m = fxState.masks[0]; return { points: c?.a.points, rect: c?.a.rect, iou: m?.px ? __iou(m, 'red') : 0 }; });
    const near = (v, w) => Math.abs(v - w) < .02;
    const sent = mode === 'box' ? g.rect && near(g.rect.x1, .17) && near(g.rect.x2, .33) && near(g.rect.y1, .58) && near(g.rect.y2, .82)
      : g.points?.length && g.points.every(q => q.x > .15 && q.x < .35 && q.y > .55 && q.y < .85);
    check(sent && g.iou > .85, `flipped upside down: a mouse ${mode} selects the object under it`, JSON.stringify(g).slice(0, 220));
  }

  // Flipping after a selection was touched up by hand, then selecting again, keeps the touch-up in place.
  const k = await page.evaluate(async () => {
    const it = curItem(), g = curGeom(); Object.assign(g, { rot: 0, flipH: false, flipV: false, angle: 0, crop: null }); updateWork(); await new Promise(r => setTimeout(r, 300));
    fxState.masks = []; const m = mskAdd('ai') || fxState.masks[mskSel]; m.aiPoints = [{ nx: .25, ny: .7, positive: true }];
    await samRunPoints(m, { silent: true, preferredBackend: 'sam_points' });
    const at = (x, y) => m.px[(y * m.mtH | 0) * m.mtW + (x * m.mtW | 0)];
    for (let y = m.mtH * .1 | 0; y < m.mtH * .2; y++) for (let x = m.mtW * .8 | 0; x < m.mtW * .9; x++) m.px[y * m.mtW + x] = 255;
    geomFlip('h'); await new Promise(r => setTimeout(r, 900));
    await samRunPoints(m, { silent: true, preferredBackend: 'sam_points' });
    return [at(.15, .15), at(.85, .15), at(.75, .7), at(.25, .7)];
  });
  check(k[0] > 200 && k[1] < 40 && k[2] > 200 && k[3] < 40, 'Hand touch-ups follow a flip and survive the next selection', k.join());
  check(!errors.length, 'No page errors', errors.join(' | '));
} finally { await browser.close(); server.close(); }
process.exitCode = failed ? 1 : 0;
