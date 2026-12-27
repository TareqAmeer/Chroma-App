// Switching gallery -> studio -> gallery puts the gallery's own cards back, in place, instead of rebuilding the grid.
// Checks: same card elements, scroll position right in the same task, nothing rebuilt afterwards, a photo flagged or
// opened meanwhile shows its new state, and a list that changed meanwhile is never served from the kept cards.
//   node test/library_switch_keep.mjs
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');

const root = process.cwd();
const server = createServer(async (req, res) => {
  try {
    const file = path.resolve(root, decodeURIComponent(new URL(req.url, 'http://localhost').pathname).replace(/^\/+/, ''));
    if (!file.startsWith(root + path.sep)) throw Error('outside root');
    const mime = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm', '.css': 'text/css' };
    res.setHeader('Content-Type', mime[path.extname(file)] || 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404); res.end(); }
}).listen(0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  for (const count of [2000, 60]) { // windowed and plain grid
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    const errors = []; page.on('pageerror', (e) => errors.push(e.message));
    await page.addInitScript(() => localStorage.setItem('chromasmith-tour-seen-v1', '1'));
    await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=${count}&deskx=1`, { waitUntil: 'domcontentloaded', timeout: 120000 });
    await page.waitForFunction(() => document.querySelectorAll('#lib-grid .lib-card').length > 10 && typeof FX !== 'undefined' && FX && FX.ok, null, { timeout: 60000 });
    const full = () => page.evaluate(() => document.getElementById('lib-overlay').classList.contains('full'));
    const flip = () => page.evaluate(() => { document.getElementById('lib-expand').click(); return document.getElementById('lib-main').scrollTop; });
    if (!await full()) await flip();
    await page.waitForTimeout(1200);
    // The strip only shows beside an open photo.
    await page.evaluate(() => window.chromasmithOpenInEditor(document.querySelector('#lib-grid .lib-card').dataset.path));
    await page.waitForTimeout(1500);
    if (!await full()) await flip();
    await page.waitForTimeout(800);

    const top = await page.evaluate((n) => { const m = document.getElementById('lib-main'); m.scrollTop = n > 1000 ? 6000 : 300; return m.scrollTop; }, count);
    await page.waitForTimeout(900);
    const inView = () => page.evaluate(() => {
      const box = document.getElementById('lib-main').getBoundingClientRect();
      return [...document.querySelectorAll('#lib-grid .lib-card')].filter((c) => { const r = c.getBoundingClientRect(); return r.bottom > box.top && r.top < box.bottom; })
        .map((c) => ({ path: c.dataset.path, mark: c.__mark || 0, y: Math.round(c.getBoundingClientRect().top), flagged: c.classList.contains('lib-flagged') }));
    });
    const seen = await inView();
    assert.ok(seen.length > 6, 'photos in view');
    const mark = () => page.evaluate(() => document.querySelectorAll('#lib-grid .lib-card').forEach((c) => { c.__mark = 1; }));
    await mark();
    await flip(); await page.waitForTimeout(700);
    assert.ok(!await full(), 'studio');
    const strip = await page.evaluate(() => ({ cards: document.querySelectorAll('#lib-grid .lib-card').length, marked: [...document.querySelectorAll('#lib-grid .lib-card')].filter((c) => c.__mark).length }));
    assert.ok(strip.cards > 0 && !strip.marked, 'the strip has its own cards');
    // One photo changes while the gallery is away.
    const changed = seen[2].path;
    await page.evaluate((p) => window.__libSetLabel(p, 'Green'), changed);
    await page.waitForTimeout(200);

    assert.equal(await flip(), top, `${count}: scroll position is right in the same task`);
    for (const wait of [0, 900]) {
      await page.waitForTimeout(wait);
      const now = await inView();
      assert.deepEqual(now.map((c) => [c.path, c.y]), seen.map((c) => [c.path, c.y]), `${count}: same photos in the same places after ${wait} ms`);
      assert.deepEqual(now.filter((c) => !c.mark).map((c) => c.path), [changed], `${count}: only the changed photo is rebuilt (${wait} ms)`);
      assert.equal(now.find((c) => c.path === changed).flagged, true, 'the changed photo shows its flag');
    }

    // The list itself changes while the gallery is away: no kept card may come back.
    await mark(); await flip(); await page.waitForTimeout(500);
    const first = await page.evaluate(() => { const s = document.getElementById('lib-search'); s.value = seenName(); s.dispatchEvent(new Event('input', { bubbles: true })); return s.value;
      function seenName() { return document.querySelector('#lib-grid .lib-card').dataset.path.split('/').pop().replace(/\.\w+$/, ''); } });
    await page.waitForTimeout(900);
    await flip(); await page.waitForTimeout(700);
    const filtered = await page.evaluate(() => [...document.querySelectorAll('#lib-grid .lib-card')].map((c) => c.dataset.path));
    assert.ok(filtered.length > 0 && filtered.every((p) => p.includes(first)), `${count}: the search applies after the switch (${filtered.length} cards)`);
    assert.deepEqual(errors, []);
    await page.close();
  }
  console.log('PASS library_switch_keep');
} finally { await browser.close(); server.close(); }
