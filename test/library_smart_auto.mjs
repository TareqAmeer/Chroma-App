// Smart Auto on a Gallery selection: each photo gets its own result, keeps its other edits, one undo takes the run back, a photo that
// can't be read doesn't stop the rest, Stop keeps what is done, and the photo open in the Editor is not written to.
import { chromium } from 'playwright';
import { startServer } from './editor_state_harness.mjs';

const { server, port } = await startServer();
let failed = 0;
const check = (ok, name, extra = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${extra ? ' — ' + extra : ''}`); if (!ok) failed++; };
const browser = await chromium.launch({ ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {}), args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  await page.addInitScript(() => localStorage.setItem('chromasmith-tour-seen-v1', '1'));
  await page.goto(`http://127.0.0.1:${port}/desktop/dist/index.html?libtest=1&libn=6&deskx=1`, { waitUntil: 'load', timeout: 60000 });
  await page.waitForSelector('#lib-grid .lib-card[data-path]'); await page.waitForTimeout(1500);
  const cards = page.locator('#lib-grid .lib-card[data-path]'), paths = [];
  for (let i = 0; i < 5; i++) paths.push(await cards.nth(i).getAttribute('data-path'));
  await page.evaluate(async paths => {
    document.getElementById('cs-modal-ov')?.remove();
    const draw = async (sky, ground, sky2) => {
      const c = document.createElement('canvas'); c.width = 360; c.height = 240; const g = c.getContext('2d');
      const s = g.createLinearGradient(0, 0, 0, 110); s.addColorStop(0, sky); s.addColorStop(1, sky2 || sky); g.fillStyle = s; g.fillRect(0, 0, 360, 110); g.fillStyle = ground; g.fillRect(0, 110, 360, 130);
      for (let i = 0; i < 40; i++) { g.fillStyle = `rgba(${i * 6},${i * 5},${i * 4},.25)`; g.fillRect(i * 9, 120 + i % 7 * 14, 8, 22); }
      return (await new Promise(r => c.toBlob(r, 'image/png'))).arrayBuffer();
    };
    window.__libtestFileBytes = { [paths[0]]: await draw('#2f6fd8', '#1c1a16', '#5a96ee'), [paths[1]]: await draw('#b8b8b8', '#d8d4cc'), [paths[2]]: new Uint8Array([1, 2, 3]).buffer, [paths[3]]: await draw('#4a7cc0', '#3a3a30'), [paths[4]]: await draw('#808080', '#606060') };
    window.__dec = b => JSON.parse(decodeURIComponent(escape(atob(b))));
    window.__enc = s => btoa(unescape(encodeURIComponent(JSON.stringify(s))));
    const base = getUISnapshot(), user = { ..._mskAdjustDefaults(), type: 'radial', id: 'mine', name: 'Mine', cx: .5, cy: .5, rx: .2, ry: .2, feather: .5, exp: .3 };
    window.__libtestSeedSidecar(paths[0], { edited: true, recipe: __enc({ ...base, sliders: { ...base.sliders, 'grain-a': 41 }, geom: { ...defGeom(), flipV: true }, masks: [user] }) });
    window.__libtestSeedSidecar(paths[4], { edited: true, recipe: __enc({ ...base, sliders: { ...base.sliders, 'grain-a': 77 } }) });
    window.__side = p => window.libtestRecipeBatchInvoke('get_sidecar', { path: p });
    window.__batches = () => window.libtestRecipeBatchInvoke('recipe_batch_list', {});
  }, paths);
  const before = await page.evaluate(async paths => Promise.all(paths.map(async p => (await __side(p)).recipe || '')), paths);
  // The fifth photo is open in the Editor before the run.
  await cards.nth(4).dblclick(); await page.waitForFunction(p => window.chromasmithSourcePath === p, paths[4]); await page.waitForTimeout(1500);
  await page.evaluate(async () => { if (!document.querySelector('#lib-overlay').classList.contains('full')) document.dispatchEvent(new KeyboardEvent('keydown', { key: 'g', bubbles: true })); }); await page.waitForTimeout(600);
  const gallery = () => page.evaluate(() => document.querySelector('#lib-overlay').classList.contains('full'));
  const wasGallery = await gallery();

  // Counts finished runs: a short one can be over before its dialog is seen.
  let runs = 0; await page.evaluate(() => new MutationObserver(l => { if (l.some(m => [...m.removedNodes].some(n => n.id === 'lib-smart-auto'))) window.__runs = (window.__runs || 0) + 1; }).observe(document.body, { childList: true }));
  const run = async idx => {
    const n = (await page.evaluate(() => __batches())).length;
    for (let k = 0; k < idx.length; k++) await cards.nth(idx[k]).click({ modifiers: k ? ['Control'] : [] });
    await cards.nth(idx[0]).click({ button: 'right' });
    await page.getByText(/^Edits( \(\d+\))?$/).first().hover(); await page.getByText('Smart Auto', { exact: true }).filter({ visible: true }).click({ timeout: 6000 });
    await page.waitForFunction(k => (window.__runs || 0) > k, runs, { timeout: 60000 }); runs++; await page.waitForTimeout(800);
    const all = await page.evaluate(() => __batches()); return all.length > n ? all : null;
  };
  await run([0, 1, 2]);
  let r = await page.evaluate(async paths => {
    const S = await Promise.all(paths.map(__side)), R = S.map(s => s.recipe ? __dec(s.recipe) : null), auto = x => _AE_IDS.map(id => +x.sliders[id.replace(/^sl-/, '')]);
    return { a: R[0] && { auto: auto(R[0]), grain: R[0].sliders['grain-a'], flip: R[0].geom.flipV, masks: R[0].masks.map(m => [m.name, !!m.pxb64]) }, b: R[1] && { auto: auto(R[1]), grain: R[1].sliders['grain-a'], flip: R[1].geom?.flipV, masks: R[1].masks.map(m => m.name) }, bad: S[2].recipe || '', list: await __batches(), open: S[4].recipe };
  }, paths);
  check(r.a && r.b && r.a.auto.some(v => v) && r.a.auto.join() !== r.b.auto.join(), 'Each photo gets its own values', JSON.stringify([r.a?.auto, r.b?.auto]));
  check(r.a.masks[0][0] === 'Mine' && r.a.masks.some(m => m[0] === 'Auto Sky' && m[1]) && !r.b.masks.includes('Auto Sky') && !r.b.masks.includes('Mine'), 'Masks are its own too, and yours stay', JSON.stringify([r.a.masks, r.b.masks]));
  check(+r.a.grain === 41 && r.a.flip === true && +r.b.grain !== 41 && !r.b.flip, 'Other edits stay with their photo', JSON.stringify([r.a.grain, r.a.flip, r.b.grain, r.b.flip]));
  check(r.bad === before[2], 'A photo that cannot be read is skipped and the rest go on');
  check(r.open === before[4], 'The photo open in the Editor is not written to');
  check(await page.evaluate(p => window.chromasmithSourcePath === p && +document.getElementById('sl-grain-a').value === 77, paths[4]), 'and is back in the Editor afterwards');
  check(await gallery() === wasGallery, 'You stay in the Gallery');
  check(r.list.length === 1 && r.list[0].label === 'Smart Auto', 'One entry in Batch edit history', JSON.stringify(r.list));
  await page.evaluate(id => window.libtestRecipeBatchInvoke('recipe_batch_undo', { id }), r.list[0].id);
  const undone = await page.evaluate(async paths => Promise.all(paths.map(async p => (await __side(p)).recipe || '')), paths);
  check(undone[0] === before[0] && undone[1] === before[1], 'Undoing it restores both photos exactly');

  // Pressed as soon as the dialog is up, while the first photo is being worked on.
  await page.evaluate(() => new MutationObserver((l, o) => { const b = document.querySelector('#lib-smart-auto button'); if (b) { o.disconnect(); setTimeout(() => b.click(), 0); } }).observe(document.body, { childList: true }));
  await run([0, 1, 3]);
  const stopped = await page.evaluate(async paths => Promise.all(paths.map(async p => (await __side(p)).recipe || '')), paths);
  check(stopped[0] !== before[0] && stopped[3] === before[3], 'Stop keeps the finished photo and leaves the rest alone');
  check(!errors.length, 'No page errors', errors.join(' | '));
} finally { await browser.close(); server.close(); }
process.exitCode = failed ? 1 : 0;
