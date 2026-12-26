#!/usr/bin/env node
// Leaving Masks hides the mask overlay, puts the brush / scribble / eyedropper down and deselects the
// mask, without touching the masks themselves or the saved overlay preference.   node test/mask_leave_tool.mjs
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { startServer } from './editor_state_harness.mjs';

const { server, port } = await startServer();
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const errors = [];
const open = async (query, viewport) => {
  const page = await browser.newPage({ viewport });
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => { localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('chromasmith-first-edit-stage-v1', 'done'); });
  await page.goto(`http://127.0.0.1:${port}/chromasmith-22.html${query}`, { waitUntil: 'load' });
  await page.waitForFunction(() => typeof mskToolLeaveSync === 'function');
  await page.setInputFiles('#in-fx-img', 'test/fixtures/gradient.png');
  await page.waitForFunction(() => fxImages.length && document.getElementById('fx-canvas').width > 0, null, { timeout: 30000 });
  await page.waitForTimeout(600); // the phone opens Looks by itself 300 ms after a photo
  return page;
};
const state = (page) => page.evaluate(() => ({
  sel: mskSel, shown: mskShowSelIdx(), paint: mskPaintMode, scribble: mskAiTapMode, eye: _mskCrEyeActive, solo: mskSolo,
  brushing: document.body.classList.contains('msk-brushing'),
  handles: document.getElementById('fx-mask-overlay').classList.contains('on'),
  pins: document.getElementById('msk-pin-layer').classList.contains('on'),
  masks: fxState.masks.length, preview: mskPreviewMode,
}));
const gone = { sel: -1, shown: -1, paint: false, scribble: false, eye: false, solo: null, brushing: false, handles: false, pins: false };
const left = async (page, masks, how) => {
  await page.waitForTimeout(150);
  assert.deepEqual(await state(page), { ...gone, masks, preview: 'select' }, how);
};
// Does switching the overlay off change the rendered photo? Dither differs by a level or so on every
// frame, so compare the average change per channel, not exact pixels.
const overlayDrawn = async (page) => {
  const d = await page.evaluate(() => {
    const shot = () => { renderPreview(); return FX.getPixels().px; };
    const now = shot(); mskPreviewMode = 'off'; const off = shot(); mskPreviewMode = 'select'; shot();
    let t = 0; for (let i = 0; i < now.length; i++) t += Math.abs(now[i] - off[i]);
    return t / now.length;
  });
  if (process.env.DEBUG) console.log('average change', d);
  return d > 2;
};

try {
  const page = await open('?deskx=1', { width: 1400, height: 900 });
  const rail = (sec) => page.locator(`#fx-toolrail .fx-rail-btn[data-sec="${sec}"]`).click();
  await rail('masks');
  await page.evaluate(() => { mskSetPreviewMode('select'); mskAdd('radial'); });
  assert.equal((await state(page)).shown, 0, 'the overlay is on while Masks is open');
  assert.equal((await state(page)).handles, true);
  assert.equal(await overlayDrawn(page), true, 'the overlay is drawn on the photo');
  await page.waitForTimeout(500); // let the new mask's own undo step land
  const undo = await page.evaluate(() => fxHistory.length);
  await rail('light');
  await left(page, 1, 'radial mask, then Light');
  assert.equal(await overlayDrawn(page), false, 'no overlay left on the photo');
  assert.equal(await page.evaluate(() => fxHistory.length), undo, 'leaving adds no undo step');

  await rail('masks');
  assert.equal((await state(page)).sel, -1, 'nothing is selected on return');
  assert.match(await page.locator('#local-ctl').innerText(), /Select a mask to edit it/);
  await page.locator('#local-list > * > span:not(.msk-li-ctl)').first().click(); // the name: the row's middle can be its mute button
  assert.equal((await state(page)).shown, 0, 'selecting the mask brings the overlay back');

  await page.evaluate(() => mskAdd('brush'));
  assert.equal((await state(page)).brushing, true, 'the brush is armed');
  await page.evaluate(() => csFocusToggle(true));
  assert.equal((await state(page)).brushing, true, 'focus mode keeps the brush');
  await page.evaluate(() => csFocusToggle(false));
  await rail('masks'); // clicking the open tool closes the panel
  await left(page, 2, 'brush, then panel closed');

  await rail('masks');
  await page.evaluate(() => mskAdd('color'));
  assert.equal((await state(page)).eye, true);
  await rail('colour');
  await left(page, 3, 'color eyedropper, then Colour');

  await rail('masks');
  await page.evaluate(() => { mskSel = 0; mskToggleSolo(); mskAiTapMode = true; });
  await rail('look');
  await left(page, 3, 'solo and scribble, then Look');

  // Smart Auto selects its first mask while another tool is open: still no overlay.
  await page.evaluate(() => { mskSel = 0; mskRebuild(); });
  assert.equal((await state(page)).shown, -1, 'a mask selected from another tool shows no overlay');
  await page.close();

  const phone = await open('', { width: 390, height: 844 });
  assert.equal(await phone.evaluate(() => document.body.classList.contains('mobile-fx')), true);
  await phone.evaluate(() => { fxSection('local'); mskSetPreviewMode('select'); mskAdd('brush'); });
  await phone.evaluate(() => fxSheetClose());
  assert.equal((await state(phone)).brushing, true, 'lowering the sheet keeps the brush');
  await phone.evaluate(() => fxToolsOpen());
  await left(phone, 1, 'phone: brush, then Tools');
  await phone.evaluate(() => { fxSection('local'); mskSel = 0; mskRebuild(); fxSection('adjust'); });
  await left(phone, 1, 'phone: mask, then Light');

  assert.deepEqual(errors, []);
  console.log('mask_leave_tool: PASS');
} finally { await browser.close(); server.close(); }
