// Spektra grain/halation style: switches on with a Spektrafilm look, gives the Classic settings back
// afterwards, never leaks into edits saved before it existed, and renders tiles without seams.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const server = createServer(async (req, res) => {
  try {
    const file = path.join(root, decodeURIComponent(new URL(req.url, 'http://localhost').pathname));
    res.setHeader('Content-Type', { '.html': 'text/html', '.js': 'text/javascript' }[path.extname(file)] || 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1200, height: 800 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (/GLSL|INVALID_/.test(m.text())) errors.push(m.text().slice(0, 200)); });
  await page.addInitScript(() => {
    localStorage.setItem('chromasmith-tour-seen-v1', '1');
    localStorage.setItem('csFavLooks', JSON.stringify(['spektra_kodak_gold_200_endura', 'classic_neg']));
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html?deskx=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => typeof loadTestPhoto === 'function' && typeof FX !== 'undefined' && FX.ok && document.getElementById('sel-lut').options.length > 100);
  await page.evaluate(async () => { await loadTestPhoto(); while (!fxImages.length) await new Promise((r) => setTimeout(r, 30)); });

  const state = () => page.evaluate(() => {
    const on = (id) => document.getElementById(id).classList.contains('on'), v = (id) => document.getElementById(id).value;
    return { grain: on('tg-grain'), grainSpk: on('tg-grain-spk'), g: v('sl-grain-a'), sz: v('sl-grain-sz'), fmt: v('sel-grain-fmt'),
      hal: on('tg-hal'), halSpk: on('tg-hal-spk'), h: v('sl-hal-a'), sh: v('sl-hal-sh'), r: v('sl-hal-r'), bloom: on('tg-bloom'), b: v('sl-bloom-a') };
  });
  const pick = (k) => page.evaluate(async (k) => { const s = document.getElementById('sel-lut'); s.value = k; if (s.value !== k) throw new Error('no option ' + k); await selectLUT(k); }, k);
  const SPK = 'p:spektra_kodak_portra_400_endura_v2';

  // Classic settings of my own, then a Spektrafilm look, then back.
  await page.evaluate(() => {
    toggleFX('grain'); toggleFX('bloom');
    for (const [id, v] of [['sl-grain-a', 22], ['sl-grain-sz', 9], ['sel-grain-fmt', '16mm'], ['sl-hal-a', 33], ['sl-hal-r', 11], ['sl-bloom-a', 44]]) document.getElementById(id).value = v;
    fxUpdate(); fxHistoryPush();
  });
  const mine = await state();
  await pick(SPK);
  let s = await state();
  assert.deepEqual([s.grain, s.grainSpk, s.g, s.fmt, s.hal, s.halSpk, s.h], [true, true, '50', '35mm', true, true, '50'], 'a Spektrafilm look switches both on');
  assert.deepEqual([mine.sh, s.sh], ['0', '50'], 'film sharpness comes with the style');
  assert.deepEqual([s.bloom, s.b], [mine.bloom, mine.b], 'bloom untouched');
  assert.equal(await page.evaluate(() => getComputedStyle(document.getElementById('sl-hal-r').closest('.fx-row')).display), 'none', 'Classic-only controls hidden');
  await page.evaluate(() => { document.getElementById('sl-grain-a').value = 70; fxUpdate(); });
  await pick('p:spektra_fuji_velvia_100_v2');
  assert.equal((await state()).g, '70', 'another Spektrafilm look keeps my Spektra amount');
  await pick('p:classic_neg');
  assert.deepEqual(await state(), mine, 'any other look brings the Classic settings back');

  // By hand, both ways.
  await page.evaluate(() => fxStyleToggle('hal'));
  s = await state(); assert.deepEqual([s.halSpk, s.grainSpk, s.h], [true, false, '50'], 'halation alone');
  await page.evaluate(() => fxStyleToggle('hal'));
  assert.deepEqual(await state(), mine, 'and back');

  // Snapshots: round trip, undo, and edits saved before the switch existed.
  await pick(SPK);
  const back = await page.evaluate(async () => {
    const on = (id) => document.getElementById(id).classList.contains('on');
    const snap = getUISnapshot(), old = JSON.parse(JSON.stringify(snap)); delete old.toggles['grain-spk']; delete old.toggles['hal-spk'];
    const r = {};
    applyUISnapshot(old); r.old = [on('tg-grain-spk'), on('tg-hal-spk')];
    applyUISnapshot(snap); r.snap = [on('tg-grain-spk'), on('tg-hal-spk')];
    r.paste = pasteEditSelectiveApply(getUISnapshot(), old, ['grain', 'halation']).toggles;
    r.paste = [r.paste['grain-spk'], r.paste['hal-spk']];
    const P = getFXParams(); r.P = [P.grain.spektra, P.halation.spektra];
    return r;
  });
  assert.deepEqual(back, { old: [false, false], snap: [true, true], paste: [false, false], P: [true, true] });

  // The menus offer each stock once; a saved edit still loads the first version, and the four slide films are positives.
  const looks = await page.evaluate(async () => {
    const offered = groupedLutKeys().flatMap(([, k]) => k), ends = {};
    for (const k of ['fp100c_fujiflex_new', 'instax_color_fujiflex_new', 'spektra_fuji_provia_100f', 'spektra_fuji_velvia_100', 'spektra_kodak_ektachrome_100', 'spektra_kodak_kodachrome_64']) { const b = await presetBytes(k); ends[k] = b[0] < 50 && b[b.length - 3] > 180; }
    const a = await presetBytes('spektra_kodak_gold_200_endura'), b = await presetBytes('spektra_kodak_gold_200_endura_v2');
    return { spk: offered.filter((k) => k.startsWith('spektra_')), ends, differ: a.some((v, i) => v !== b[i]),
      name: prettyLUT('spektra_kodak_gold_200_endura_v2'), fav: localStorage.getItem('csFavLooks'),
      stocks: offered.filter((k) => k.startsWith('spektra_') && !SPEKTRA_STOCKS[k.replace(/_v2$/, '')]) };
  });
  assert.equal(looks.spk.length, 20); assert(looks.spk.every((k) => k.endsWith('_v2')));
  assert(Object.values(looks.ends).every(Boolean), JSON.stringify(looks.ends)); assert(looks.differ);
  assert.equal(looks.name, 'Spektra Kodak Gold 200 Endura'); assert.deepEqual(looks.stocks, []);
  assert.deepEqual(JSON.parse(looks.fav), ['spektra_kodak_gold_200_endura_v2', 'classic_neg']);

  // Tiled export against the same picture rendered in one piece (same seed), and Fit size against the export shrunk to it.
  await pick('p:spektra_kodak_gold_200_endura_v2');
  const px = await page.evaluate(async () => {
    const W = 2600, H = 1700, c = document.createElement('canvas'); c.width = W; c.height = H;
    const g = c.getContext('2d'), gr = g.createLinearGradient(0, 0, W, H); gr.addColorStop(0, '#223'); gr.addColorStop(1, '#a86'); g.fillStyle = gr; g.fillRect(0, 0, W, H);
    g.fillStyle = '#fff'; for (let i = 0; i < 90; i++) { g.beginPath(); g.arc((i * 977) % W, (i * 613) % H, 8 + (i % 5) * 9, 0, 7); g.fill(); }
    const R = fxPrepareExportRenderer(), P = getFXParams(); P.bloom.enabled = false; P.grain.amount = 50; P.halation.amount = 100;
    const rnd = Math.random; Math.random = () => 0.37;
    const read = (cv) => cv.getContext('2d').getImageData(0, 0, cv.width, cv.height).data;
    const full = (P, src, w, h, o) => { R.setImage(src); R.render(P, w, h, { glowScale: 1, seed: 37, ...fxStillQualityOpts(w, h, false), ...o }); const p = R.getPixels(); return p.px || p; };
    const cmp = (a, b) => { let m = 0, s = 0, n = 0; for (let i = 0; i < a.length; i++) if (i % 4 < 3) { const d = Math.abs(a[i] - b[i]); m = Math.max(m, d); s += d; n++; } return [m, s / n]; };
    const tiled = read(await renderTiled(P, c, W, H, null, R)), one = full(P, c, W, H);
    Math.random = rnd;
    const seam = cmp(tiled, one);
    // grain strength at Fit: std of (with grain - without) against the export box-averaged by 4
    const noG = JSON.parse(JSON.stringify({ ...P, masks: [] })); noG.grain.enabled = false; noG.lut = P.lut;
    const std = (a, b, w, h, k) => { let s = 0, s2 = 0, n = 0; for (let y = 0; y + k <= h; y += k) for (let x = 0; x + k <= w; x += k) { let d = 0; for (let j = 0; j < k; j++) for (let i = 0; i < k; i++) { const q = ((y + j) * w + x + i) * 4 + 1; d += a[q] - b[q]; } d /= k * k; s += d; s2 += d * d; n++; } return Math.sqrt(s2 / n - (s / n) ** 2); };
    const wantG = std(one, full(noG, c, W, H), W, H, 4);
    const sm = document.createElement('canvas'); sm.width = W / 4; sm.height = H / 4; sm.getContext('2d').drawImage(c, 0, 0, W / 4, H / 4);
    const o = { truncRefW: W }, fit = full(P, sm, W / 4, H / 4, o), gotG = std(fit, full(noG, sm, W / 4, H / 4, o), W / 4, H / 4, 1);
    return { seam, wantG, gotG };
  });
  console.log('tiled vs one piece: max', px.seam[0], 'mean', px.seam[1].toFixed(4), '| Fit grain', px.gotG.toFixed(2), 'export at that size', px.wantG.toFixed(2));
  assert(px.seam[0] <= 3, 'tiles are seamless'); // the final dither alone moves a pixel by 1-2
  assert(Math.abs(px.gotG / px.wantG - 1) < 0.12, 'Fit shows the export\'s grain strength');
  assert.deepEqual(errors, []);
  console.log('Spektra style: ok');
} finally { await browser.close(); server.close(); }
