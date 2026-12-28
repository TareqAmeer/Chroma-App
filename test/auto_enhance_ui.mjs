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

  // No waiting: an edit is recorded a moment after the last change, and Undo inside that moment must still take back that edit only.
  s = await page.evaluate(async () => { await autoEnhance(); const on = __v(); await autoEnhance(); await autoEnhance(); await fxUndo(); const undone = __v(); await fxUndo(); return { on, undone, before: __v() }; });
  check(s.undone.every(v => v === 0) && JSON.stringify(s.before) === JSON.stringify(s.on), 'Undo straight after quick clicks goes back one click at a time', JSON.stringify(s));
  s = await page.evaluate(async () => { await fxRedo(); return __v(); }); check(s.every(v => v === 0), 'Redo steps forward again', JSON.stringify(s));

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
    const o = await processToCanvas(p, c, w, h, () => {}), g = o.getContext('2d').getImageData(0, 0, w, h).data, e = autoToneRender(autoLocalTone(d, w, h, P), P);
    let s = 0; for (let i = 0; i < d.length; i += 4) for (let k = 0; k < 3; k++) s += Math.abs(g[i + k] - e[i + k]);
    return s / (w * h * 3);
  }, look.plain);
  // Exposure models (New edits only): the shader must match the JS curve, and an older edit must keep its plain gain.
  const model = await page.evaluate(async () => {
    const w = 64, h = 64, c = document.createElement('canvas'); c.width = w; c.height = h; const x = c.getContext('2d'), im = x.createImageData(w, h);
    for (let i = 0; i < w * h; i++) { im.data[i * 4] = (i % 64) * 4; im.data[i * 4 + 1] = (i >> 6) * 4; im.data[i * 4 + 2] = (i * 7) % 256; im.data[i * 4 + 3] = 255; } x.putImageData(im, 0, 0);
    const out = async (exp, m) => { const v = Object.fromEntries(ADJ_FIELDS.map(f => [f, ADJ_DEFAULTS[f] || 0])); v.exp = exp; v['exp-model'] = m; const p = getFXParams(v); p.adjust.enabled = true; p.masks = []; for (const k of ['grain', 'halation', 'bloom', 'artifacts']) p[k].enabled = false; p.vignette = 0;
      return (await processToCanvas(p, c, w, h, () => {})).getContext('2d').getImageData(0, 0, w, h).data; };
    const far = (a, b) => { let m = 0; for (let i = 0; i < a.length; i++) m = Math.max(m, Math.abs(a[i] - b[i])); return m; }, off = [];
    for (const [e, m] of [[-60, 1], [-20, 1], [20, 1], [-40, 2], [30, 2], [40, 2]]) off.push([e, m, far(await out(e, m), autoToneRender(im.data, { exp: e, 'exp-model': m }))]);
    return { off, old: far(await out(-20, 0), autoToneRender(im.data, { exp: -20 })), differs: far(await out(-20, 0), await out(-20, 1)) };
  });
  check(model.off.every(v => v[2] <= 3), 'Both exposure curves match the real renderer', JSON.stringify(model.off));
  check(model.old <= 2 && model.differs > 20, 'An edit without a model still gets the plain gain', JSON.stringify([model.old, model.differs]));
  const saved = await page.evaluate(async () => {
    const e = document.getElementById('sl-adj-exp'), m = document.getElementById('sl-adj-exp-model'), it = curItem(), ext = it.ext, drag = v => { e.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new PointerEvent('pointerup', { bubbles: true })); }, r = {}, keep = getUISnapshot();
    fxResetSection('adjust'); drag(-20); r.fresh = m.value; const now = getUISnapshot(); drag(-30); r.again = m.value;
    e.value = 0; e.dispatchEvent(new Event('input', { bubbles: true })); r.zero = m.value; e.value = 15; e.dispatchEvent(new Event('input', { bubbles: true })); r.through = m.value;
    const old = structuredClone(now); delete old.sliders['adj-exp-model']; delete old.sliders['adj-exp-dev']; await applyUISnapshot(old); r.oldEdit = [m.value, e.value]; drag(-25); r.oldDragged = m.value;
    await applyUISnapshot(now); r.newEdit = m.value; fxResetSection('adjust'); r.reset = [e.value, m.value];
    it.ext = 'rw2'; drag(10); r.raw = m.value; it.ext = ext; fxResetSection('adjust'); await applyUISnapshot(keep); fxUpdate(); return r;
  });
  check(JSON.stringify(saved) === JSON.stringify({ fresh: '1', again: '1', zero: '0', through: '1', oldEdit: ['0', '-20'], oldDragged: '0', newEdit: '1', reset: ['0', '0'], raw: '2' }), 'New edits get the new exposure, saved edits keep theirs', JSON.stringify(saved));
  // RAW: Auto's exposure is taken at develop time. The decoder is replaced by one that reports what it was asked for.
  const dev = await page.evaluate(async () => {
    const it = curItem(), ext = it.ext, img = it.img, real = loadRw2, asked = [], keep = getUISnapshot(), wait = async f => { for (let i = 0; i < 100 && !f(); i++) await new Promise(r => setTimeout(r, 50)); return !!f(); };
    const copy = (ev = 0) => { const c = document.createElement('canvas'); c.width = img.naturalWidth || img.width; c.height = img.naturalHeight || img.height; const x = c.getContext('2d'); x.drawImage(img, 0, 0); if (ev) { const d = x.getImageData(0, 0, c.width, c.height); d.data.set(expToneApply(d.data, ev, 2)); x.putImageData(d, 0, 0); c._devEv = ev; } return c; };
    const shot = async () => { const p = getFXParams(); for (const k of ['grain', 'halation', 'bloom', 'artifacts']) p[k].enabled = false; const o = await processToCanvas(p, it.img, 160, 120, () => {}); return o.getContext('2d').getImageData(0, 0, 160, 120).data; };
    const far = (a, b) => { let s = 0; for (let i = 0; i < a.length; i++) s += Math.abs(a[i] - b[i]); return s / a.length; }, r = {};
    loadRw2 = async (f, o) => { asked.push(o.devEv || 0); return { canvas: copy(o.devEv) }; };
    try {
      it.ext = 'rw2'; it.rawFile = new File([], 'x.rw2'); it.img = fxImg = copy(); fxResetSection('adjust'); updateWork();
      const P = getFXParams({ ...domAdjustVals(), exp: 20, 'exp-model': 2, 'exp-dev': 20 }); P.adjust.enabled = true;
      document.getElementById('sl-adj-exp').value = 20; document.getElementById('sl-adj-exp-model').value = 2; document.getElementById('sl-adj-exp-dev').value = 20; if (!document.getElementById('tg-adjust').classList.contains('on')) document.getElementById('tg-adjust').click();
      const before = await shot(); fxUpdate(); r.swapped = await wait(() => fxDevHave(it) === 1 && !it._devBusy); r.same = far(before, await shot());
      const first = await autoEnhanceFor(it.img); it.img = fxImg = copy(); const second = await autoEnhanceFor(it.img); r.stable = Math.abs(first.exp - second.exp); r.baked = first['exp-dev'] != null;
      it.img = fxImg = copy(1); document.getElementById('sl-adj-exp').value = 0; document.getElementById('sl-adj-exp').dispatchEvent(new Event('input', { bubbles: true })); r.back = await wait(() => fxDevHave(it) === 0 && !it._devBusy); r.asked = asked.slice();
      loadRw2 = async () => ({ canvas: copy() }); document.getElementById('sl-adj-exp').value = 20; document.getElementById('sl-adj-exp-model').value = 2; document.getElementById('sl-adj-exp-dev').value = 20; fxUpdate(); r.gaveUp = await wait(() => it._devNo && !it._devBusy); r.fallback = far(before, await shot());
    } finally { loadRw2 = real; it.ext = ext; delete it.rawFile; delete it._devNo; it.img = fxImg = img; fxResetSection('adjust'); await applyUISnapshot(keep); updateWork(); fxUpdate(); }
    return r;
  });
  // The area lift of map model 3 is part of the develop too; Auto analyses the photo without it.
  const lift = await page.evaluate(async () => {
    const it = curItem(), ext = it.ext, img = it.img, real = loadRw2, asked = [], keep = getUISnapshot(), r = {}, wait = async f => { for (let i = 0; i < 100 && !f(); i++) await new Promise(q => setTimeout(q, 50)); return !!f(); };
    const copy = d => { const c = document.createElement('canvas'); c.width = img.naturalWidth || img.width; c.height = img.naturalHeight || img.height; c.getContext('2d').drawImage(img, 0, 0); if (d) c._devEv = d; return c; };
    loadRw2 = async (f, o) => { asked.push(o.devEv || 0); return { canvas: copy(o.devEv) }; };
    const set = (k, v) => { document.getElementById('sl-adj-' + k).value = v; };
    try {
      it.ext = 'rw2'; it.rawFile = new File([], 'x.rw2'); it.img = fxImg = copy(); fxResetSection('adjust'); updateWork();
      set('exp', 10); set('exp-model', 2); set('exp-dev', 10); set('drc-model', 3); set('drc-sh', 40); if (!document.getElementById('tg-adjust').classList.contains('on')) document.getElementById('tg-adjust').click();
      r.before = fxDrcActive(getFXParams()); fxUpdate(); r.landed = await wait(() => fxDevHave(it) === fxDevPack(0.5, 40, 0) && !it._devBusy); r.after = fxDrcActive(getFXParams());
      const n = asked.length, P = await autoEnhanceFor(it.img); r.plain = asked[n]; r.exp = P.exp;
    } finally { loadRw2 = real; it.ext = ext; delete it.rawFile; delete it._devNo; it.img = fxImg = img; fxResetSection('adjust'); await applyUISnapshot(keep); updateWork(); fxUpdate(); }
    return r;
  });
  check(lift.before && lift.landed && !lift.after && lift.plain === 0.5, 'The area lift moves into the RAW develop, and Auto looks at the photo without it', JSON.stringify(lift));
  check(dev.swapped && dev.back && dev.asked[0] === 1 && dev.asked.at(-1) === 0, 'A RAW is developed again with the exposure in it, and back without it', JSON.stringify(dev));
  check(dev.same < 3 && dev.gaveUp && dev.fallback < 0.5, 'It looks the same before that lands, and when it cannot be done');
  check(dev.baked && dev.stable <= 1, 'Auto gives the same answer on either picture');
  check(look.plain['drc-sh'] > 0, 'Auto lifts shadows by area', JSON.stringify(look.plain));
  check(diff < 1.5, 'Predicted tones match the real renderer', diff.toFixed(2) + ' of 255');

  const face = await page.evaluate(async () => {
    const had = window.__TAURI__, plain = JSON.stringify(await autoEnhanceFor(fxWork || fxImg)); let asked = null;
    window.__TAURI__ = { core: { invoke: async (cmd) => { if (cmd === 'scrfd_detect') asked = cmd; throw new Error('no detector'); } } };
    const r = await autoEnhanceFor(fxWork || fxImg); if (had) window.__TAURI__ = had; else delete window.__TAURI__;
    return { asked, ok: Number.isFinite(r.exp), same: JSON.stringify(r), plain };
  });
  check(face.asked === 'scrfd_detect' && face.same === face.plain, 'A failed face detector falls back to the whole photo', JSON.stringify({ ...face, first: look.plain }));
  // Smart Auto. The native models are replaced by known rasters; everything after them is the real code.
  await page.evaluate(() => fxSelectImage(1)); await page.waitForTimeout(500);
  await page.evaluate(() => {
    window.__set = (rect, val) => { const { w, h } = samInputDims(), px = new Uint8ClampedArray(w * h); for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (x / w >= rect[0] && x / w < rect[2] && y / h >= rect[1] && y / h < rect[3]) px[y * w + x] = 255; return { px, w, h, ...val }; };
    window.__real = { sky: _skyBuild, det: _mskSubjectFromDetections, scene: mskSceneEnsure, plan: autoSmartPlan };
    window.__stub = () => { window.__TAURI__ = { core: { invoke: async () => { throw new Error('stub'); } } };
      mskSceneEnsure = async () => {}; _mskSubjectFromDetections = async () => __set([0.6, 0.5, 0.9, 1], { label: 'Dog', backend: 'sam2_box' });
      _skyBuild = async () => __set([0, 0, 1, 0.4], { backend: 'landscape:sky' });
      autoSmartPlan = () => ({ subject: { exp: 0.5, sh: 0.1 }, sky: { exp: -0.2, hi: -0.2, sat: 0.1 }, background: { exp: -0.2, sat: -0.06 } }); };
    window.__unstub = () => { delete window.__TAURI__; _skyBuild = __real.sky; _mskSubjectFromDetections = __real.det; mskSceneEnsure = __real.scene; autoSmartPlan = __real.plan; };
    window.__m = () => ({ names: fxState.masks.map(m => m.name), amt: fxState.masks.map(m => m.amount == null ? 100 : m.amount), on: document.querySelector('[onclick="autoSmart()"]').classList.contains('on'), auto: document.querySelector('[onclick="autoEnhance()"]').classList.contains('on'), row: __row(), local: document.getElementById('tg-local').classList.contains('on') });
    // mean coverage of mask i inside a displayed-frame rectangle (0..1, top-down)
    window.__cov = (i, r) => { const m = fxState.masks[i]; let s = 0, n = 0; for (let y = Math.ceil(r[1] * m.mtH); y < r[3] * m.mtH; y++) for (let x = Math.ceil(r[0] * m.mtW); x < r[2] * m.mtW; x++) { s += m.px[y * m.mtW + x]; n++; } return s / n / 255; };
    fxState.masks = [{ ..._mskAdjustDefaults(), ..._mskSkinDefaults(), type: 'linear', x0: .5, y0: .9, x1: .5, y1: .4, feather: .5, name: 'Mine', id: 'mine' }]; mskSel = 0; mskRebuild(); fxUpdate();
  });
  await page.waitForTimeout(600);
  const web = await page.evaluate(async () => { await autoSmart(); return { ...__m(), v: __v() }; });
  check(web.names.every(n => n === 'Mine' || n === 'Auto Sky') && web.on && web.v.some(v => v), 'Smart Auto runs without the desktop models', JSON.stringify(web.names));
  await page.evaluate(() => autoSmart()); await page.waitForTimeout(600);
  await page.evaluate(() => __stub());
  let m = await page.evaluate(async () => { await autoSmart(); return __m(); });
  check(JSON.stringify(m.names) === JSON.stringify(['Mine', 'Auto Dog', 'Auto Sky', 'Auto Background']) && m.on && !m.auto && m.row && m.local, 'Smart Auto adds its masks after yours', JSON.stringify(m));
  const cov = await page.evaluate(() => [__cov(1, [.65, .55, .85, .95]), __cov(1, [0, 0, .5, 1]), __cov(2, [.05, .05, .95, .35]), __cov(3, [.65, .55, .85, .95]), __cov(3, [.05, .05, .95, .35]), __cov(3, [.05, .5, .5, .95])]);
  check(cov[0] > .95 && cov[1] < .05 && cov[2] > .95 && cov[3] < .05 && cov[4] < .05 && cov[5] > .95, 'Background excludes both the subject and the sky', cov.map(v => v.toFixed(2)).join(' '));
  await page.waitForTimeout(600);
  await amount(40); m = await page.evaluate(() => __m()); check(JSON.stringify(m.amt) === '[100,40,40,40]' && m.on, 'Amount scales only the automatic masks', JSON.stringify(m.amt));
  await amount(150); m = await page.evaluate(() => __m()); check(JSON.stringify(m.amt) === '[100,100,100,100]', 'Mask strength stops at its own maximum');
  await page.evaluate(() => { fxState.masks[1].exp = 0.9; autoSync(); }); m = await page.evaluate(() => __m()); check(!m.on, 'Editing an automatic mask makes Smart Auto run fresh, not undo');
  m = await page.evaluate(async () => { await autoSmart(); return __m(); }); check(m.names.length === 4 && m.on, 'Running again replaces its masks instead of stacking them', m.names.length + ' masks');
  await page.waitForTimeout(600);
  m = await page.evaluate(async () => { await autoSmart(); return { ...__m(), v: __v() }; }); check(JSON.stringify(m.names) === '["Mine"]' && m.v.every(v => v === 0) && !m.row, 'Second click removes only what Smart Auto added');
  await page.waitForTimeout(600); await page.evaluate(() => autoSmart()); await page.waitForTimeout(900);
  await page.evaluate(() => fxUndoBtnClick(new MouseEvent('click'))); await page.waitForTimeout(400);
  m = await page.evaluate(() => ({ ...__m(), v: __v() })); check(JSON.stringify(m.names) === '["Mine"]' && m.v.every(v => v === 0) && !m.on, 'One undo takes all of it back', JSON.stringify(m.names));
  // Off and on again reuses the analysis; a new crop, or an analysis with a failed model, runs it again.
  const reuse = await page.evaluate(async () => { const real = autoSmartRasters; let n = 0; autoSmartRasters = async it => { n++; return real(it); }; _smartMemo.clear();
    const snap = () => JSON.stringify([__v(), fxState.masks.map(q => [q.name, q.exp, q.px && q.px.reduce((a, b) => a + b, 0)])]), ids = () => fxState.masks.map(q => q.id).join();
    await autoSmart(); const a = snap(), ia = ids(); fxState.masks[1].px.fill(0); await autoSmart(); await autoSmart(); const b = snap(), ib = ids(), once = n;
    await autoSmart(); const it = curItem(); it.geom = { ...(it.geom || defGeom()), crop: { x: .2, y: 0, w: .8, h: 1 } }; updateWork(); await autoSmart(); const cropped = n; await autoSmart(); it.geom = defGeom(); updateWork();
    const sky = _skyBuild; _smartMemo.clear(); _skyBuild = async () => { throw new Error('down'); }; await autoSmart(); await autoSmart(); _skyBuild = sky; const f = n; await autoSmart(); const retried = n - f; await autoSmart(); autoSmartRasters = real;
    return { same: a === b, fresh: ia !== ib, once, cropped, retried }; });
  check(reuse.same && reuse.fresh && reuse.once === 1 && reuse.cropped === 2 && reuse.retried === 1, 'Smart Auto off and on again reuses its analysis', JSON.stringify(reuse));
  // The face lift stands in for a subject mask that lifts nothing, and a mask model that never ran is reported, not passed off as "nothing to mask".
  const alone = await page.evaluate(async () => { const plan = autoSmartPlan, auto = autoFitFor, det = _mskSubjectFromDetections, scene = _mskSceneOf, say = toast, runs = [], said = [];
    autoFitFor = (src, o) => { runs.push(!!(o && o.subject)); return auto(src, o); }; toast = t => { said.push(t); };
    _smartMemo.clear(); await autoSmart(); await autoSmart(); const withMask = runs.splice(0).join();
    autoSmartPlan = () => ({}); _smartMemo.clear(); await autoSmart(); const nothing = runs.splice(0).join(), quiet = said.at(-1); await autoSmart();
    _mskSubjectFromDetections = async () => null; _mskSceneOf = () => ({ state: 'done', list: [{ group: 'people', box: { x0: .1, y0: .1, x1: .5, y1: .9 } }] }); _smartMemo.clear(); await autoSmart(); const down = said.at(-1); await autoSmart();
    autoSmartPlan = plan; autoFitFor = auto; _mskSubjectFromDetections = det; _mskSceneOf = scene; toast = say; _smartMemo.clear();
    return { withMask, nothing, quiet, down }; });
  check(alone.withMask === 'true' && alone.nothing === 'true,false' && /no area needed/.test(alone.quiet), 'Auto lifts the face itself when the subject mask lifts nothing', JSON.stringify(alone));
  check(/could not be made/.test(alone.down), 'Smart Auto says when its masks could not be made', alone.down);
  const oldMap = await page.evaluate(async () => { const m = document.getElementById('sl-adj-drc-model'), sh = document.getElementById('sl-adj-drc-sh'), keep = getUISnapshot(), r = []; m.value = 2; sh.value = 60; const now = getUISnapshot();
    const old = structuredClone(now); delete old.sliders['adj-drc-model']; await applyUISnapshot(old); r.push(sh.value, m.value); await applyUISnapshot(now); r.push(m.value); await applyUISnapshot(keep); return r.join(); });
  check(oldMap === '60,0,2', 'Saved edits keep the area Shadows they were made with', oldMap);
  // The shader's area Shadows against the copy Auto measures with (autoLocalTone), on a dark photo.
  const area = await page.evaluate(async () => {
    const c = document.createElement('canvas'); c.width = 320; c.height = 240; const x = c.getContext('2d'), d = x.createImageData(320, 240);
    for (let i = 0; i < 320 * 240; i++) { const X = i % 320, y = (i / 320) | 0, lit = X > 220; d.data.set(lit ? [190, 205, 225] : [18 + X / 6, 14 + X / 9, 10 + y / 12], i * 4); d.data[i * 4 + 3] = 255; } x.putImageData(d, 0, 0);
    const set = (k, v) => { document.getElementById('sl-adj-' + k).value = v; }, keep = getUISnapshot(), out = {};
    const shot = async () => { const p = getFXParams(); for (const k of ['grain', 'halation', 'bloom', 'artifacts']) p[k].enabled = false; p.adjust.enabled = true; const o = await processToCanvas(p, c, 320, 240, () => {}); return o.getContext('2d').getImageData(0, 0, 320, 240).data; };
    const far = (a, b) => { let s = 0; for (let i = 0; i < a.length; i++) s += Math.abs(a[i] - b[i]); return +(s / a.length * 4 / 3).toFixed(2); };
    fxResetSection('adjust'); const base = await shot();
    for (const m of [2, 3]) { set('drc-model', m); set('drc-sh', 60); const got = await shot(), js = autoLocalTone(base, 320, 240, { 'drc-sh': 60, 'drc-hl': 0, 'drc-model': m }); out[m] = [far(got, js), far(got, base)]; }
    fxResetSection('adjust'); await applyUISnapshot(keep); return out;
  });
  check([2, 3].every(m => area[m][0] < 1.5 && area[m][1] > 6), 'Area Shadows on screen match what Auto measures, on both maps', JSON.stringify(area));
  // Noise in an area Smart Auto brightens is smoothed there, unless the whole photo gets High anyway.
  const spot = await page.evaluate(() => {
    const dn = window.chromasmithDenoiseHigh, raw = window.chromasmithRawNr, P = { exp: 0 }, up = { exp: 0.6, sh: 0.1 }, jpg = iso => ({ exif: { iso: 'ISO ' + iso } }), rw = iso => ({ ...jpg(iso), rawFile: 1 });
    try {
      window.chromasmithRawNr = 'fast'; window.chromasmithDenoiseHigh = () => {};
      return { low: autoAreaNr(jpg(200), P, up), high: autoAreaNr(jpg(3200), P, up), higher: autoAreaNr(jpg(25600), P, up), noIso: autoAreaNr({}, P, up), darker: autoAreaNr(jpg(6400), P, { exp: -0.3 }), raw: autoAreaNr(rw(12800), P, up), rawMid: autoAreaNr(rw(3200), P, up) };
    } finally { window.chromasmithRawNr = raw; if (dn) window.chromasmithDenoiseHigh = dn; else delete window.chromasmithDenoiseHigh; }
  });
  check(spot.low === 0 && spot.high > 40 && spot.higher === 80 && !spot.noIso && !spot.darker && !spot.raw && spot.rawMid === spot.high, 'Smart Auto smooths noise only in areas it brightens', JSON.stringify(spot));

  // High noise reduction for noisy or strongly brightened RAWs, chosen for this photo only and run at export.
  const hi = await page.evaluate(async () => {
    const it = curItem(), keep = getUISnapshot(), exif = it.exif, dn = window.chromasmithDenoiseHigh, rl = window.chromasmithReloadCurrentPhoto, ls = localStorage.getItem('chromasmithRawNr');
    let ran = 0, reloads = 0; const out = {}, T = () => window.chromasmithRawNr;
    window.chromasmithReloadCurrentPhoto = () => { reloads++; };
    const P = { exp: 0, 'exp-model': 2, 'exp-dev': 0 }, go = (iso, p, from = 'fast') => { _autoEnh = null; window.chromasmithRawNr = from; it.exif = { iso: 'ISO ' + iso }; _autoApply({ ...P, ...p }); return T(); };
    try {
      it.rawFile = new File([], 'x.rw2'); delete window.chromasmithDenoiseHigh; out.web = go(25600, {});
      window.chromasmithDenoiseHigh = async () => { ran++; };
      out.high = go(12800, {}); _autoNrHigh(); out.off = T();
      out.low = go(200, { exp: 20 }); out.lifted = go(1600, { exp: 40, 'exp-dev': 40 }); out.shade = go(3200, { 'drc-model': 3, 'drc-sh': 50 });
      _autoApply({ ...P }); out.less = T();
      out.mineOff = go(25600, {}, 'off'); out.mineHigh = go(25600, {}, 'high'); _autoNrHigh(); out.mineHighAfter = T();
      go(25600, {}); const saved = getUISnapshot().rawNr; reloads = 0; await applyUISnapshot({ ...keep, rawNr: 'fast' }); out.undo = [saved, T(), reloads];
      await applyUISnapshot({ ...keep, rawNr: 'off' }); out.toOff = reloads;
      delete it.rawFile; out.jpeg = go(25600, {});
    } finally { delete it.rawFile; it.exif = exif; window.chromasmithDenoiseHigh = dn; if (!dn) delete window.chromasmithDenoiseHigh; window.chromasmithReloadCurrentPhoto = rl; if (!rl) delete window.chromasmithReloadCurrentPhoto; _autoEnh = null; await applyUISnapshot(keep); fxResetSection('adjust'); }
    return { ...out, ran, ls: localStorage.getItem('chromasmithRawNr') === ls };
  });
  check(hi.high === 'high' && hi.lifted === 'high' && hi.shade === 'high' && hi.low === 'fast', 'Auto picks High noise reduction for high ISO and for strongly brightened RAWs', JSON.stringify(hi));
  check(hi.off === 'fast' && hi.less === 'fast' && hi.mineOff === 'off' && hi.mineHigh === 'high' && hi.mineHighAfter === 'high', 'It goes back to Fast with Auto, and leaves your own choice alone');
  check(hi.web === 'fast' && hi.jpeg === 'fast' && hi.ran === 0 && hi.ls, 'Desktop RAWs only; nothing runs now and the app default is unchanged');
  check(hi.undo.join() === 'high,fast,0' && hi.toOff === 1, 'Undo takes it back without opening the photo again', JSON.stringify([hi.undo, hi.toOff]));

  const nr = await page.evaluate(() => { const e = document.getElementById('sl-nr-col'), was = e.value, P = { exp: 5, 'exp-model': 2, 'exp-dev': 0, 'drc-sh': 60, 'drc-model': 2, 'nr-col': 75 }, r = []; _autoEnh = null;
    e.value = 25; _autoApply(P); r.push(e.value, document.getElementById('sl-adj-drc-model').value); _autoNr(); r.push(e.value); e.value = 40; _autoEnh = null; _autoApply(P); r.push(e.value); _autoNr(); r.push(e.value); e.value = was; _autoEnh = null; fxResetSection('adjust'); r.push(document.getElementById('sl-adj-drc-model').value); return r.join(); });
  check(nr === '75,2,25,40,40,0', 'Auto raises Color NR only from its default, and puts it back', nr);
  // Auto and Smart Auto follow the look, so the order of the clicks doesn't matter.
  const follow = await page.evaluate(async () => {
    const vals = () => _AE_IDS.map(id => +document.getElementById(id).value).join(), wait = ms => new Promise(r => setTimeout(r, ms)), out = {};
    const masks = () => fxState.masks.filter(m => m.smartAuto).map(m => m.name + _autoMaskSig(m)).join('|');
    const off = async () => { _autoEnh = null; _autoSetMasks([]); fxResetSection('adjust'); await selectLUT(''); await selectPrint(''); await wait(500); };
    const looks = Object.keys(LUT_META), dark = 'p:' + (looks.find(k => /trix_400/.test(k)) || looks[0]), other = 'p:' + looks.find(k => /velvia/.test(k)), pr = Object.keys(PRINT_PRESETS)[0];
    const pick = async v => { document.getElementById('sel-lut').value = v; await selectLUT(v); };
    for (const [name, run] of [['auto', autoEnhance], ['smart', autoSmart]]) {
      await off(); await run(); out[name + 'None'] = vals(); await pick(dark); out[name + 'After'] = vals() + masks();
      await pick(other); selectPrint(pr); out[name + 'Print'] = vals() + masks(); selectPrint(''); await pick(''); out[name + 'Back'] = vals() === out[name + 'None'];
      await off(); await pick(dark); await run(); out[name + 'First'] = vals() + masks();
      await pick(other); selectPrint(pr); await off(); await pick(other); selectPrint(pr); await run(); out[name + 'PrintFirst'] = vals() + masks();
    }
    // Your own slider stays, Strength counts, and one Undo takes back the look together with what it changed.
    await off(); await autoEnhance(); await wait(500); const before = vals(), con = document.getElementById('sl-adj-con'); con.value = 41; fxUpdate(); await wait(500);
    await pick(dark); await wait(500); out.con = +con.value; out.moved = vals() !== before; out.exp = _aeVal('sl-adj-exp');
    const mix = document.getElementById('sl-lut-mix'); mix.value = 0; fxUpdate(); await wait(600); out.mix0 = _aeVal('sl-adj-exp'); await fxUndo(); out.mixUndo = _aeVal('sl-adj-exp'); await fxUndo(); await wait(300); out.undo = vals(); con.value = +before.split(',')[7]; out.undone = vals() === before;
    await pick(dark); out.again = _aeVal('sl-adj-exp'); out.exp0 = +before.split(',')[0];
    // An edited mask and a deleted one are yours.
    await off(); await autoSmart(); const n = fxState.masks.length; fxState.masks[0].exp = 1.23; await pick(dark); out.mask = fxState.masks[0].exp;
    await off(); await autoSmart(); _autoSetMasks([]); await pick(dark); out.gone = fxState.masks.length; out.n = n;
    // Without Auto, a look moves nothing.
    await off(); const z = vals(); await pick(dark); out.idle = vals() === z; await off(); mix.value = 100; fxUpdate(); return out;
  });
  check(follow.autoAfter === follow.autoFirst && follow.autoPrint === follow.autoPrintFirst && follow.autoAfter !== follow.autoNone && follow.autoBack, 'Auto then look = look then Auto', JSON.stringify([follow.autoNone, follow.autoAfter, follow.autoFirst]));
  check(follow.smartAfter === follow.smartFirst && follow.smartPrint === follow.smartPrintFirst && follow.smartBack, 'Smart Auto then look = look then Smart Auto, masks included', JSON.stringify([follow.smartAfter, follow.smartFirst]));
  check(follow.con === 41 && follow.moved, 'A slider you moved stays when the look changes');
  check(follow.mix0 === follow.exp0 && follow.mixUndo === follow.exp && follow.undone && follow.again === follow.exp, 'Strength counts too, and Undo takes back the look with its values', JSON.stringify([follow.exp0, follow.exp, follow.mix0, follow.mixUndo, follow.undo, follow.again]));
  check(follow.n > 0 && follow.mask === 1.23 && follow.gone === 0, 'Edited and deleted masks stay yours', JSON.stringify([follow.n, follow.mask, follow.gone]));
  check(follow.idle, 'Without Auto a look moves no slider');
  // The photo is cropped to its right half: masks must follow the displayed frame.
  const geo = await page.evaluate(async () => { const it = curItem(); it.geom = { ...(it.geom || defGeom()), crop: { x: .5, y: 0, w: .5, h: 1 } }; updateWork(); await autoSmart(); const i = fxState.masks.findIndex(q => q.name === 'Auto Dog'); const r = [__cov(i, [.25, .55, .75, .95]), __cov(i, [0, .55, .15, .95])]; await autoSmart(); it.geom = defGeom(); updateWork(); return r; });
  check(geo[0] > .95 && geo[1] < .05, 'Masks line up on a cropped photo', geo.map(v => v.toFixed(2)).join(' '));
  const full = await page.evaluate(async () => { const mine = fxState.masks[0]; fxState.masks = Array.from({ length: MSK_MAX - 1 }, (_, i) => ({ ...mine, id: 'u' + i })); await autoSmart(); return fxState.masks.map(q => q.name).slice(-1)[0] + fxState.masks.length + '/' + MSK_MAX; });
  check(full === 'Auto Dog8/8', 'At the mask limit the subject wins', full);
  await page.evaluate(() => __unstub());

  check(!errors.length, 'No page errors', errors.join(' | '));
  await page.evaluate(() => autoEnhance()); await page.waitForTimeout(400);
  if (process.env.SHOT) await page.screenshot({ path: process.env.SHOT });
} finally { await browser.close(); server.close(); }
console.log(failed ? `${failed} FAILED` : 'all passed'); process.exit(failed ? 1 : 0);
