// Library keyboard + small-window layout: things a user hits on the main journey that no other gate
// exercised. Runs in WebKit (the desktop app's engine family) at the app's minimum window size.
//   node test/library_keys_layout.mjs
import assert from 'node:assert/strict';
import { webkit } from 'playwright';
import { startServer } from './editor_state_harness.mjs';

const { server, port } = await startServer();
const browser = await webkit.launch();
const open = async (width, height, extra = '') => {
  const page = await browser.newPage({ viewport: { width, height } });
  await page.addInitScript(`localStorage.setItem('chromasmith-tour-seen-v1','1');${extra}`);
  await page.goto(`http://127.0.0.1:${port}/desktop/dist/index.html?libtest=1&deskx=1&libn=40`, { waitUntil: 'domcontentloaded' });
  // The isolation service worker reloads a first visit once; performance.now() restarts with it.
  await page.waitForFunction(() => performance.now() > 2000 && document.querySelectorAll('#lib-grid .lib-card[data-path]').length > 5, null, { timeout: 30000 });
  return page;
};
const thumb = (page, i) => page.locator('#lib-grid .lib-card .lib-thumb-wrap').nth(i);
const box = (page, sel) => page.evaluate((s) => { const r = document.querySelector(s).getBoundingClientRect(); return { l: r.left, t: r.top, r: r.right, b: r.bottom }; }, sel);
const overlaps = (a, b) => a.l < b.r - 1 && b.l < a.r - 1 && a.t < b.b - 1 && b.t < a.b - 1;
const overlayFull = (page) => page.evaluate(() => document.getElementById('lib-overlay').classList.contains('full'));

try {
  const page = await open(900, 600);

  // A clicked photo takes focus as role="button"; Space must still be Quick Look, not a page scroll.
  await thumb(page, 0).click();
  await page.keyboard.press(' ');
  await page.waitForFunction(() => document.getElementById('lib-quicklook')?.getClientRects().length, null, { timeout: 3000 });
  assert.equal(await page.evaluate(() => document.getElementById('lib-main').scrollTop), 0, 'Space scrolled the grid');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.getElementById('lib-quicklook')?.getClientRects().length);

  // Escape closes the photo menu only; the Library stays where it is. Submenus stay on screen.
  await thumb(page, 1).click({ button: 'right' });
  for (const label of ['Edits', 'File', 'Export']) {
    await page.locator('.cs-ctx-sub', { hasText: label }).first().hover();
    const bottom = await page.evaluate(() => Math.max(...[...document.querySelectorAll('.cs-ctx-pop')].filter((e) => e.getClientRects().length).map((e) => e.getBoundingClientRect().bottom)));
    assert.ok(bottom <= 600, `${label} submenu runs off the window (${bottom}px)`);
  }
  await page.keyboard.press('Escape');
  assert.equal(await page.locator('.cs-ctx').count(), 0, 'Escape left the photo menu open');
  assert.ok(await overlayFull(page), 'Escape on the menu also left the Library');

  // Title and filters are complete at the minimum window size, with a photo selected.
  const h = await page.evaluate(() => { const e = document.querySelector('#lib-grid-title .lgt-h'); return [e.scrollWidth, e.clientWidth]; });
  assert.ok(h[0] <= h[1] + 1, `title cut off: ${h}`);
  await page.locator('#lib-filters-btn').click();
  const row = await box(page, '#lib-filter-row'), first = await box(page, '#lib-filter-row .lib-flabel'), last = await box(page, '#lib-more-filters');
  assert.ok(first.l >= row.l && last.r <= row.r, 'filter row is clipped');
  await page.keyboard.press('Escape');
  const mark = await page.evaluate(() => { const c = document.querySelector('#lib-grid .lib-card:is(.sel,.multi) .lib-type-r').getBoundingClientRect(), w = document.querySelector('#lib-grid .lib-card:is(.sel,.multi) .lib-thumb-wrap').getBoundingClientRect(); return w.right - c.right; });
  assert.ok(mark >= 16, `RAW badge sits under the selection marker (${mark}px)`);

  // Compare: the floating selection bar never covers a pane's flag buttons.
  await thumb(page, 0).click(); await thumb(page, 1).click({ modifiers: ['Meta'] });
  await page.keyboard.press('c');
  await page.locator('#lib-compare.on .lib-cmp-chrome').first().waitFor();
  assert.ok(!overlaps(await box(page, '#lib-batchbar'), await box(page, '#lib-compare .lib-cmp-chrome')), 'selection bar covers the Compare flags');
  await page.keyboard.press('Escape');

  // The menu never follows you into the Editor.
  await thumb(page, 1).click();
  await thumb(page, 1).click({ button: 'right' });
  await thumb(page, 1).evaluate((el) => el.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await page.waitForFunction(() => !document.getElementById('lib-overlay').classList.contains('full'));
  assert.equal(await page.locator('.cs-ctx').count(), 0, 'photo menu stayed open in the Editor');
  await page.close();

  // A narrow or hidden filmstrip must not squeeze the sidebar on the way back to the Library.
  const wide = await open(1440, 900, "localStorage.setItem('chromasmith_lib_side_w','240');");
  const before = await box(wide, '#lib-side');
  await thumb(wide, 0).evaluate((el) => el.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await wide.waitForFunction(() => !document.getElementById('lib-overlay').classList.contains('full'));
  await wide.waitForTimeout(400);
  await wide.locator('#cs-tog-lib').click();
  await wide.waitForFunction(() => document.getElementById('lib-overlay').classList.contains('full'));
  await wide.waitForTimeout(600);
  const after = await box(wide, '#lib-side');
  assert.ok(Math.abs((after.r - after.l) - (before.r - before.l)) <= 1, `sidebar width changed ${before.r - before.l} -> ${after.r - after.l}`);

  // Coming back to the gallery slides the top bar in; measuring it mid-slide must not leave it folded
  // (search squeezed to an icon, sort/filters/zoom gone). Hidden filmstrip = full width from the first frame.
  const folded = () => wide.evaluate(() => [...document.getElementById('lib-top').classList].filter((c) => /tight|compact|overflow/.test(c)).join(' '));
  for (const hidden of [false, true]) {
    await wide.locator('#cs-tog-studio').click();
    await wide.waitForFunction(() => !document.getElementById('lib-overlay').classList.contains('full'));
    await wide.evaluate((h) => document.body.classList.toggle('lib-dock-collapsed', h), hidden);
    await wide.waitForTimeout(400);
    await wide.locator('#cs-tog-lib').click();
    await wide.waitForFunction(() => document.getElementById('lib-overlay').classList.contains('full'));
    await wide.waitForTimeout(900);
    assert.equal(await folded(), '', `top bar stayed folded at 1440px (filmstrip ${hidden ? 'hidden' : 'shown'})`);
  }
  await wide.close();
  console.log('library_keys_layout: PASS');
} finally { await browser.close(); server.close(); }
