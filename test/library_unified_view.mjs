import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { skipFirstRunWelcome } from './wireframe_diff_lib.mjs';

const root = process.cwd();
const server = createServer(async (req, res) => {
  try {
    const pathname = decodeURIComponent(new URL(req.url, 'http://localhost').pathname).replace(/^\/+/, '');
    const sourcePath = pathname === 'desktop/dist/library-ui.js' ? 'desktop/library-ui.js' : pathname;
    const body = await readFile(path.join(root, sourcePath));
    const type = sourcePath.endsWith('.html') ? 'text/html' : sourcePath.endsWith('.js') ? 'text/javascript' : 'application/octet-stream';
    res.writeHead(200, { 'Content-Type': type }); res.end(body);
  } catch { res.writeHead(404); res.end(); }
}).listen(0, '127.0.0.1');
await new Promise((resolve) => server.once('listening', resolve));

// .fx-layout animates its columns, so a fixed delay can measure the panes part-way (a slow CI Mac read
// a 23px Library pane 100ms after the switch). Wait until the pane width has held still instead.
const layoutSettled = (page) => page.evaluate(async () => {
  const lib = document.getElementById('lib-overlay');
  let last = -1, still = 0;
  for (const end = performance.now() + 15000; still < 5 && performance.now() < end;) {
    await new Promise((r) => setTimeout(r, 50));
    const w = lib.getBoundingClientRect().width;
    const moving = document.getAnimations().some((a) => a.playState === 'running' && /width|grid-template/.test(a.transitionProperty || ''));
    still = !moving && w === last ? still + 1 : 0; last = w;
  }
});

const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await skipFirstRunWelcome(page);
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=18&deskx=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForTimeout(1400);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.querySelector('#lib-grid .lib-card'));
  const initial = await page.evaluate(() => ({
    unified: document.body.classList.contains('lib-unified-view'),
    full: document.getElementById('lib-overlay').classList.contains('full'),
    previewVisible: getComputedStyle(document.querySelector('.fx-preview-col')).display !== 'none',
    saved: localStorage.getItem('chromasmith_lib_unified_view'),
  }));
  if (initial.unified || initial.previewVisible === false || initial.saved !== null) {
    throw new Error(`default Gallery view changed unexpectedly: ${JSON.stringify(initial)}`);
  }

  // The app opens straight into the full Gallery on launch, so Escape above may or may not have
  // run before that; only press Expand when the Gallery isn't already full-window.
  await page.locator('#lib-expand').evaluate((el) => { if (!document.getElementById('lib-overlay').classList.contains('full')) el.click(); });
  await page.waitForFunction(() => document.getElementById('lib-overlay').classList.contains('full'));
  await page.evaluate(() => window.__libToggleUnifiedView(true));
  await page.waitForFunction(() => document.body.classList.contains('lib-unified-view'));
  await layoutSettled(page);

  const unified = await page.evaluate(() => {
    const overlay = document.getElementById('lib-overlay');
    const preview = document.querySelector('.fx-preview-col');
    const grid = document.querySelector('.fx-layout');
    const lib = overlay.getBoundingClientRect(), editor = preview.getBoundingClientRect();
    return { saved: localStorage.getItem('chromasmith_lib_unified_view'), full: overlay.classList.contains('full'),
      overlayVisible: getComputedStyle(overlay).display !== 'none', topVisible: getComputedStyle(document.getElementById('lib-top')).display !== 'none',
      gridVisible: getComputedStyle(document.getElementById('lib-grid')).display !== 'none', previewVisible: editor.width > 100,
      split: getComputedStyle(grid).gridTemplateColumns, libWidth: lib.width, editorWidth: editor.width,
      resizer: getComputedStyle(document.getElementById('lib-unified-resizer')).display };
  });
  if (unified.saved !== '1' || unified.full || !unified.overlayVisible || !unified.topVisible || !unified.gridVisible || !unified.previewVisible || unified.libWidth < 600 || unified.editorWidth < 300) {
    throw new Error(`unified workspace did not expose both usable panes: ${JSON.stringify(unified)}`);
  }

  const selectedPath = await page.locator('#lib-grid .lib-card').first().getAttribute('data-path');
  await page.locator('#lib-grid .lib-card').first().evaluate((el) => el.dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await page.waitForTimeout(350);
  const opened = await page.evaluate(() => ({ mode: document.body.classList.contains('lib-unified-view'), visible: getComputedStyle(document.getElementById('lib-overlay')).display !== 'none', editorPanelVisible: getComputedStyle(document.querySelector('.fx-preview-col')).display !== 'none', selectedPath: document.getElementById('fx-fname')?.textContent || '', canvas: document.getElementById('fx-canvas')?.getBoundingClientRect().width, count: document.querySelectorAll('#lib-grid .lib-card').length }));
  if (!opened.mode || !opened.visible || !opened.editorPanelVisible || opened.count < 1 || !selectedPath) throw new Error(`opening a photo changed or hid unified mode: ${JSON.stringify(opened)}`);

  const before = await page.locator('#lib-overlay').evaluate((el) => el.getBoundingClientRect().width);
  const separator = page.locator('#lib-unified-resizer');
  const bounds = await separator.boundingBox();
  if (!bounds) throw new Error('unified divider has no visible hit target');
  const dragX = bounds.x + bounds.width / 2;
  const dragY = bounds.y + bounds.height / 2;
  await page.mouse.move(dragX, dragY);
  await page.mouse.down();
  await page.mouse.move(dragX - 24, dragY, { steps: 3 });
  await page.mouse.move(dragX - 48, dragY, { steps: 3 });
  await page.mouse.up();
  await layoutSettled(page);
  const after = await page.locator('#lib-overlay').evaluate((el) => el.getBoundingClientRect().width);
  const savedWidth = Number(await page.evaluate(() => localStorage.getItem('chromasmith_lib_unified_w')));
  if (Math.abs(after - before) < 30 || savedWidth < 300) throw new Error(`unified divider did not resize the Gallery pane: ${before} -> ${after}`);

  await page.reload({ waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => document.body?.classList.contains('lib-unified-view'), null, { timeout: 45000 });
  const persisted = await page.evaluate(() => ({ enabled: localStorage.getItem('chromasmith_lib_unified_view') === '1', width: Number(localStorage.getItem('chromasmith_lib_unified_w')), mode: document.body.classList.contains('lib-unified-view') }));
  if (!persisted.enabled || !persisted.mode || Math.abs(persisted.width - after) > 3) throw new Error(`unified preference/width was not restored after reload: ${JSON.stringify(persisted)}`);
  await page.waitForFunction(() => document.body.classList.contains('lib-unified-view') && document.querySelector('#lib-grid .lib-card'), null, { timeout: 45000 });
  await layoutSettled(page);
  const restored = await page.locator('#lib-overlay').evaluate((el) => el.getBoundingClientRect().width);
  if (Math.abs(restored - after) > 3 || errors.length) throw new Error(`unified preference/width did not restore cleanly; width=${restored}, errors=${errors.join('; ')}`);

  console.log(`PASS: default remains standard; unified mode + width persist; Library (${Math.round(after)}px) and Editor coexist; divider resizes.`);
} finally {
  await browser.close();
  await new Promise((resolve) => server.close(resolve));
}
