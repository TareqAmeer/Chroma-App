// Quick Look flag buttons: Reject / Pick / Favorite under the preview are clickable toggles.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';

const root = process.cwd();
const server = createServer(async (req, res) => {
  try {
    const pathname = decodeURIComponent(new URL(req.url, 'http://localhost').pathname).replace(/^\/+/, '');
    if (pathname.endsWith('/favicon.ico')) { res.writeHead(204); res.end(); return; }
    const sourcePath = pathname === 'desktop/dist/library-ui.js' ? 'desktop/library-ui.js' : pathname;
    const body = await readFile(path.join(root, sourcePath));
    const type = sourcePath.endsWith('.html') ? 'text/html' : /\.(?:m?js)$/.test(sourcePath) ? 'text/javascript' : 'application/octet-stream';
    res.writeHead(200, { 'Content-Type': type }); res.end(body);
  } catch { res.writeHead(404); res.end(); }
}).listen(0, '127.0.0.1');
await new Promise(resolve => server.once('listening', resolve));
const browser = await chromium.launch({ ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {}), args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.addInitScript(() => {
    localStorage.setItem('chromasmith-tour-seen-v1', '1');
    if (!localStorage.getItem('chromasmith_color_test_initialized')) {
      localStorage.removeItem('chromasmith_color_labels_enabled');
      localStorage.setItem('chromasmith_color_test_initialized', '1');
    }
    localStorage.removeItem('chromasmith_lib_cull_auto_advance');
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=5`, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.waitForFunction(() => typeof window.__libOpenFolder === 'function' && typeof window.chromasmithShortcutRegistry === 'object', { timeout: 30000 });
  await page.evaluate(async () => { if (!window.chromasmithLibraryIsOpen()) await window.chromasmithToggleLibrary(); });
  await page.evaluate(() => window.__libOpenFolder('/test/Photos'));
  await page.waitForFunction(() => document.querySelectorAll('#lib-grid .lib-card').length >= 4, { timeout: 30000 });
  await page.locator('#lib-grid .lib-card').first().click();
  const p = await page.locator('#lib-grid .lib-card').first().getAttribute('data-path');
  await page.evaluate(path => (window.__libShowQuickLook || window.libtestShowQuickLook)(path), p);
  await page.waitForSelector('#lib-quicklook.on #lib-ql-badges [data-ql-act="pick"]', { timeout: 15000 });
  const pressed = act => page.locator(`#lib-ql-badges [data-ql-act="${act}"]`).getAttribute('aria-pressed');
  await page.locator('#lib-ql-badges [data-ql-act="pick"]').click();
  await page.waitForFunction(() => document.querySelector('#lib-ql-badges [data-ql-act="pick"]')?.getAttribute('aria-pressed') === 'true');
  assert.equal(await pressed('reject'), 'false', 'pick clears reject');
  assert.ok(await page.locator('#lib-quicklook.on').count(), 'clicking a flag button keeps Quick Look open');
  await page.locator('#lib-ql-badges [data-ql-act="reject"]').click();
  await page.waitForFunction(() => document.querySelector('#lib-ql-badges [data-ql-act="reject"]')?.getAttribute('aria-pressed') === 'true');
  assert.equal(await pressed('pick'), 'false', 'reject replaces pick');
  await page.locator('#lib-ql-badges [data-ql-act="reject"]').click();
  await page.waitForFunction(() => document.querySelector('#lib-ql-badges [data-ql-act="reject"]')?.getAttribute('aria-pressed') === 'false');
  await page.locator('#lib-ql-badges [data-ql-act="fav"]').click();
  await page.waitForFunction(() => document.querySelector('#lib-ql-badges [data-ql-act="fav"]')?.getAttribute('aria-pressed') === 'true');
  await page.keyboard.press('p');
  await page.waitForFunction(() => document.querySelector('#lib-ql-badges [data-ql-act="pick"]')?.getAttribute('aria-pressed') === 'true');
  assert.deepEqual(errors, [], `browser errors: ${errors.join('; ')}`);
  console.log('PASS: Quick Look Reject/Pick/Favorite buttons toggle, stay in Quick Look, and track the P key');
} finally {
  await browser.close();
  await new Promise(resolve => server.close(resolve));
}
