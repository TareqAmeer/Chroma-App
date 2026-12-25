// The tool panel belongs to the user: switching photos, from the filmstrip or from the Library,
// keeps it open on the same tool and sub-tab (or keeps it closed). Only the first photo after
// launch starts with it closed.   node test/library_tool_panel_persist.mjs
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { startServer } from './editor_state_harness.mjs';

const { server, port } = await startServer();
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = []; page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => { localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('chromasmith-first-edit-stage-v1', 'done'); });
  await page.goto(`http://127.0.0.1:${port}/desktop/dist/index.html?libtest=1&deskx=1&libn=12`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => document.querySelectorAll('#lib-grid .lib-card[data-path]').length > 7, null, { timeout: 30000 });

  // Opens still photo i with a real double-click and waits until that photo is the one in the Editor.
  const open = async (i) => {
    const card = page.locator('#lib-grid .lib-card[data-path$=".RW2"]').nth(i), path = await card.getAttribute('data-path');
    await card.dblclick();
    await page.waitForFunction((p) => fxImages[0]?.path === p && !window.chromasmithLibraryBusy, path, { timeout: 20000 });
    await page.waitForTimeout(400); // panel and dock transitions
  };
  const toLibrary = async () => {
    await page.locator('#cs-tog-lib').click();
    await page.waitForFunction(() => document.getElementById('lib-overlay').classList.contains('full'));
    await page.waitForTimeout(400);
  };
  const panel = () => page.evaluate(() => ({
    open: document.querySelector('.fx-panel').getClientRects().length > 0,
    tool: document.querySelector('#fx-toolrail .fx-rail-btn.on')?.dataset.sec || null,
    unfolded: [...document.querySelectorAll('.fx-ctrl.sec-active:not(.fx-sec-collapsed)')].map((c) => c.dataset.fxsec).join(),
  }));

  await open(0);
  assert.equal((await panel()).open, false, 'the first photo starts with the tool panel closed');

  await page.locator('#fx-toolrail .fx-rail-btn[data-sec="light"]').click();
  await page.locator('#sk2-sub button[data-k="curves"]').click();
  await page.waitForTimeout(400);
  const chosen = await panel();
  assert.deepEqual(chosen, { open: true, tool: 'light', unfolded: 'curves' });

  await open(1);
  assert.deepEqual(await panel(), chosen, 'filmstrip switch keeps the open tool and sub-tab');
  await toLibrary(); await open(3);
  assert.deepEqual(await panel(), chosen, 'opening another photo from the Library keeps the open tool and sub-tab');

  await page.locator('#fx-toolrail .fx-rail-btn[data-sec="light"]').click();
  assert.equal((await panel()).open, false);
  await open(2);
  assert.equal((await panel()).open, false, 'filmstrip switch keeps a closed panel closed');
  await toLibrary(); await open(0);
  assert.equal((await panel()).open, false, 'opening from the Library keeps a closed panel closed');

  assert.deepEqual(errors, []);
  console.log('library_tool_panel_persist: PASS');
} finally { await browser.close(); server.close(); }
