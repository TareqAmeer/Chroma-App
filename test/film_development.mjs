// Film exposure, development and paper: untouched controls keep the look byte for byte, moving them changes the picture,
// and the setting survives undo, saving and older edits that never had it.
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
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html?deskx=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => typeof loadTestPhoto === 'function' && typeof FX !== 'undefined' && FX.ok && document.getElementById('sel-lut').options.length > 100);
  await page.evaluate(async () => { await loadTestPhoto(); while (!fxImages.length) await new Promise((r) => setTimeout(r, 30)); });
  const r = await page.evaluate(async () => {
    const sleep = (ms) => new Promise((f) => setTimeout(f, ms)), el = (id) => document.getElementById(id), out = {};
    const settle = async () => { for (let i = 0; i < 400; i++) { await sleep(10); if (!_filmBusy && _lutLoaded === _lutWanted && filmKey(_lutWanted) === _filmShown) return; } throw new Error('film did not settle'); };
    const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i]), diff = (a, b) => { let s = 0; for (let i = 0; i < a.length; i++) s += Math.abs(a[i] - b[i]); return s / a.length * 255; };
    const pick = async (k) => { el('sel-lut').value = 'p:' + k; await selectLUT('p:' + k); await settle(); };
    const set = async (id, v) => { el(id).value = v; el(id).dispatchEvent(new Event(el(id).tagName === 'SELECT' ? 'change' : 'input', { bubbles: true })); await settle(); };
    const shown = (id) => el(id).style.display !== 'none', base = async (k) => lutFromBytes(await presetBytes(k));
    await pick('kodak_portra_400'); out.otherLook = shown('film-dev');
    await pick('spektra_kodak_portra_400_endura_v2'); out.neg = [shown('film-dev'), shown('row-film-paper')];
    const portra = await base('spektra_kodak_portra_400_endura_v2'), clean = getUISnapshot(); out.untouched = same(fxState.lut, portra);
    await set('sel-film-paper', 'endura'); out.ownPaper = same(fxState.lut, portra);
    await set('sel-film-paper', ''); const times = [];
    for (const v of [5, 10, 15, 20, 25]) { const t = performance.now(); await filmLut(['kodak_portra_400', 'endura', v / 10 + .01, 0].join('|')); times.push(performance.now() - t); } out.ms = times.map(Math.round);
    await set('sl-film-ev', 30); out.ev = diff(fxState.lut, portra); out.label = el('vl-film-ev').textContent;
    await set('sel-film-dev', '2'); out.push = diff(fxState.lut, portra);
    await set('sel-film-paper', '2383'); out.paper = diff(fxState.lut, portra);
    const saved = JSON.parse(JSON.stringify(getUISnapshot())), graded = fxState.lut.slice();
    for (const v of [0, 5, -10, 25, -20, 10]) { el('sl-film-ev').value = v; fxUpdate(); await sleep(3); } await settle();
    out.lastWins = same(fxState.lut, await filmLut(filmKey(_lutWanted)));
    await applyUISnapshot(clean); await settle(); out.undo = same(fxState.lut, portra);
    await applyUISnapshot(saved); await settle(); out.redo = same(fxState.lut, graded);
    const old = JSON.parse(JSON.stringify(clean)); delete old.sliders['film-ev']; delete old.selects['sel-film-dev']; delete old.selects['sel-film-paper'];
    await applyUISnapshot(old); await settle(); out.oldEdit = same(fxState.lut, portra);
    out.pasteOld = filmKey('p:spektra_kodak_portra_400_endura_v2', pasteEditSelectiveApply(JSON.parse(JSON.stringify(saved)), old, ['lut']));
    await applyUISnapshot(saved); await settle();
    await pick('spektra_fuji_velvia_100_v2'); out.slide = [shown('film-dev'), shown('row-film-paper')]; out.slideMoved = diff(fxState.lut, await base('spektra_fuji_velvia_100_v2'));
    renderSnapshotTo(document.createElement('canvas'), clean, 200, 130); await sleep(50); await settle(); out.afterCompare = filmKey(_lutWanted);
    await pick('kodak_portra_400'); out.left = [shown('film-dev'), same(fxState.lut, await base('kodak_portra_400'))];
    return out;
  });
  // With the Look panel open, the film controls sit in one block with Strength, right under it, and stay in view.
  await page.evaluate(async () => { document.getElementById('sel-lut').value = 'p:spektra_kodak_portra_400_endura_v2'; await selectLUT('p:spektra_kodak_portra_400_endura_v2'); });
  const look = page.locator('#fx-toolrail .fx-rail-btn', { hasText: /Look/ }).first();
  await look.click(); await page.waitForTimeout(600);
  if (!await page.locator('#row-lut-mix').isVisible()) await look.click(); // the first click closes a panel that was already on Look
  await page.locator('#row-lut-mix').waitFor({ state: 'visible' });
  await page.waitForFunction(() => {
    const a = document.getElementById('row-lut-mix').getBoundingClientRect(), b = document.getElementById('film-dev').getBoundingClientRect();
    return b.height > 0 && b.top >= a.bottom - 1 && b.top - a.bottom < 24 && b.bottom <= innerHeight + 1;
  }, null, { timeout: 5000 });
  console.log(JSON.stringify(r));
  assert.deepEqual(errors, []);
  assert.equal(r.otherLook, false); assert.deepEqual(r.neg, [true, true]); assert.deepEqual(r.slide, [true, false]); assert.deepEqual(r.left, [false, true]);
  for (const k of ['untouched', 'ownPaper', 'lastWins', 'undo', 'redo', 'oldEdit']) assert.equal(r[k], true, k);
  assert.equal(r.pasteOld, ''); assert.equal(r.label, '+3.0 EV'); assert.match(r.afterCompare, /^fuji_velvia_100\|\|/);
  for (const k of ['ev', 'push', 'paper', 'slideMoved']) assert.ok(r[k] > 0.3, k + ' ' + r[k]);
  if (process.env.SHOT) { await page.evaluate(async () => { document.getElementById('sel-lut').value = 'p:spektra_kodak_portra_400_endura_v2'; await selectLUT('p:spektra_kodak_portra_400_endura_v2'); document.getElementById('film-dev').scrollIntoView({ block: 'center' }); }); await page.screenshot({ path: process.env.SHOT }); }
  console.log('film development ok');
} finally { await browser.close(); server.close(); }
