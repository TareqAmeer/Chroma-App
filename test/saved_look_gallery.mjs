// A LUT saved with "Save to library" must show in the Looks gallery under User Looks, apply when
// picked, survive a reload, work as a favourite, redraw when overwritten, and go when deleted.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';

const root = process.cwd();
const server = createServer(async (req, res) => {
  try {
    const file = path.join(root, decodeURIComponent(new URL(req.url, 'http://localhost').pathname));
    const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.otf': 'font/otf', '.png': 'image/png' };
    res.setHeader('Content-Type', types[path.extname(file)] || 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const photo = path.join(root, 'test/fixtures/portrait.png');
// 2-point cubes: "Test Look" keeps only red, the overwrite keeps only blue.
const cube = (ch) => 'LUT_3D_SIZE 2\n' + [0, 1].flatMap((b) => [0, 1].flatMap((g) => [0, 1].map((r) => (ch === 'r' ? `${r} 0 0` : `0 0 ${b}`)))).join('\n') + '\n';
let browser;
try {
  browser = await chromium.launch({ headless: true, args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  page.setDefaultTimeout(60000); // the gallery waits for the GPU to go idle: 11-13 s after a reload in software graphics
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => localStorage.setItem('chromasmith-tour-seen-v1', '1'));
  const url = `http://127.0.0.1:${server.address().port}/chromasmith-22.html`;
  const photoB64 = (await readFile(photo)).toString('base64');
  const open = async () => {
    await page.goto(url, { waitUntil: 'load' });
    await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof buildLookGallery === 'function');
    await page.evaluate(async (b64) => {
      const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      await loadFXImages([new File([bytes], 'portrait.png', { type: 'image/png' })]);
      switchTab('fx'); fxLookCatFilter = 'User Looks'; buildLookGallery();
    }, photoB64);
  };
  const save = async (text) => {
    await page.evaluate((t) => { lastUploadedLUT = null; const inp = [...document.querySelectorAll('input[type=file]')].find((e) => (e.getAttribute('onchange') || '').includes("'fx-lut'"));
      const dt = new DataTransfer(); dt.items.add(new File([t], 'Test Look.cube')); inp.files = dt.files; inp.dispatchEvent(new Event('change')); }, text);
    await page.waitForFunction(() => !!lastUploadedLUT);
    await page.evaluate(() => { window.askTextModal = async () => 'Test Look'; return saveLUTToLibrary(); });
  };
  const cell = page.locator('#fx-looks .look-cell', { has: page.locator('.look-nm', { hasText: /^Test Look$/ }) });
  const thumb = () => cell.locator('canvas').evaluate((c) => { const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let r = 0, b = 0; for (let i = 0; i < d.length; i += 4) { r += d[i]; b += d[i + 2]; } return { r, b }; });
  const thumbIs = async (ch) => { for (let i = 0; i < 100; i++) { await cell.evaluate((e) => e.scrollIntoView({ block: 'center' })).catch(() => {}); const t = await thumb().catch(() => ({ r: 0, b: 0 })); if (ch === 'r' ? t.r > 0 && !t.b : t.b > 0 && !t.r) return; await page.waitForTimeout(50); } assert.fail(`thumbnail never showed the ${ch} look`); };

  await open();
  assert.equal(await cell.count(), 0, 'not there before saving');
  await save(cube('r'));
  await cell.waitFor({ state: 'attached' });
  assert.equal(await cell.count(), 1, 'saved look shows once under User Looks');
  await thumbIs('r');
  await save(cube('b'));
  await thumbIs('b');

  await open();
  await cell.waitFor({ state: 'attached' });
  await cell.evaluate((e) => e.click());
  await page.waitForFunction(() => document.getElementById('sel-lut').value === 'l:Test Look' && !!fxState.lut);

  await cell.locator('.look-fav').evaluate((e) => e.click());
  await page.evaluate(() => { fxLookCatFilter = 'Favourites'; buildLookGallery(); });
  await page.waitForFunction(() => document.querySelectorAll('#fx-looks .look-cell').length === 2);
  assert.equal(await cell.count(), 1, 'a saved look works as a favourite');

  await page.evaluate(async () => { fxLookCatFilter = 'User Looks'; document.getElementById('sel-lut').value = 'l:Test Look'; await deleteLUTFromLibrary(); });
  await cell.waitFor({ state: 'detached' });
  assert.deepEqual(errors, []);
  console.log('PASS saved looks show under User Looks');
} finally { await browser?.close(); server.close(); }
