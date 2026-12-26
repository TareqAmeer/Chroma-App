#!/usr/bin/env node
// The corrected red-eye picture and its outlines must sit exactly on the photo. It used to be placed below the photo,
// so the correction was exported but never seen in the preview.
//   node test/redeye_preview.mjs
import { chromium } from 'playwright';
import { startServer } from './editor_state_harness.mjs';
import { skipFirstRunWelcome } from './wireframe_diff_lib.mjs';

const { server, port } = await startServer();
const browser = await chromium.launch();
let failed = false;
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await skipFirstRunWelcome(page);
  await page.goto(`http://127.0.0.1:${port}/desktop/dist/index.html?libtest=1&deskx=1`, { waitUntil: 'load', timeout: 60000 });
  await page.waitForFunction(() => typeof loadFXImages === 'function' && !document.getElementById('boot-splash'), null, { timeout: 30000 });
  await page.evaluate(async () => {
    const blob = await (await fetch('/test/fixtures/portrait.png')).blob();
    await loadFXImages([new File([blob], 'portrait.png', { type: 'image/png' })]);
    curItem().redeye = [{ x: 0.5, y: 0.5, rx: 0.05, ry: 0.04, pupilSize: 60, darken: 75, mode: 'human', enabled: true }];
    fxSection('redeye'); renderPreview(); redeyeSyncUI();
  });
  const aligned = () => {
    const [photo, ...layers] = ['fx-canvas', 'fx-canvas-redeye', 'fx-redeye-overlay'].map((id) => document.getElementById(id).getBoundingClientRect());
    return photo.width > 1 && layers.every((b) => ['x', 'y', 'width', 'height'].every((k) => Math.abs(b[k] - photo[k]) <= 1));
  };
  const check = async (name) => {
    const ok = await page.waitForFunction(aligned, null, { timeout: 60000 }).then(() => true, () => false);
    const where = await page.evaluate(() => ['fx-canvas', 'fx-canvas-redeye', 'fx-redeye-overlay'].map((id) => { const b = document.getElementById(id).getBoundingClientRect(); return `${id} ${[b.x, b.y, b.width, b.height].map(Math.round)}`; }).join(' | '));
    if (!ok) failed = true;
    console.log(`${ok ? 'PASS' : 'FAIL'} ${name} — ${where}`);
  };
  await check('the red-eye layers cover the photo');
  await page.setViewportSize({ width: 1000, height: 640 });
  await check('and still do after the window is resized');
} finally { await browser.close(); server.close(); }
process.exitCode = failed ? 1 : 0;
