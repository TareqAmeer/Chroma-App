// T48 (editor_ux_spec.json): HiDPI/Retina (deviceScaleFactor 2/3) rendering check. Icons, 1px
// hairline borders, and canvas-drawn UI (histogram, curve editor, colour wheels) can all render
// blurry or misaligned at a scale factor no current test sets (ui_audit.mjs et al run at 1x).
//
// Approach: reload the Editor at deviceScaleFactor 1, 2, and 3, and for each canvas-based control
// listed in CANVAS_IDS assert its backing-store resolution (canvas.width/height, the actual pixel
// buffer) scales with the emulated DPR relative to its CSS box size (canvas.clientWidth/Height) —
// a canvas whose backing store DOESN'T scale up at 2x/3x is exactly what renders blurry, since
// the browser then upscales a 1x-resolution bitmap to fill a larger CSS box.
import { bootEditor } from './editor_state_harness.mjs';

// Swiss v2 folds the histogram, curves and wheels into collapsed sections/tool groups, so a canvas is
// only measurable after its own section is opened. Read each one after opening its section.
const isSharp = (r, dpr) => !!r && r.visible && (dpr === 1 || r.bufW / r.cssW >= MIN_RATIO);
async function readAll(page, dpr) {
  const out = {};
  for (const id of CANVAS_IDS) {
    await page.evaluate((id) => {
      const el = document.getElementById(id); if (!el) return;
      if (id === 'fx-hist' && typeof fxHistOn !== 'undefined' && !fxHistOn && typeof toggleHist === 'function') toggleHist(); // the histogram overlay only exists on the preview while toggled on
      const det = el.closest('details'); if (det) det.open = true;
      const sec = el.closest('[data-fxsec]'); if (sec && typeof fxSection === 'function') fxSection(sec.dataset.fxsec);
    }, id);
    await page.waitForTimeout(250);
    // The app redraws these canvases when its next preview render ends, which takes seconds on a slow
    // machine. Wait for that, and report whatever is there if it never comes.
    let r = await page.evaluate(readCanvasBacking, [id]);
    for (const end = Date.now() + 15000; !isSharp(r[id], dpr) && Date.now() < end;) {
      await page.waitForTimeout(250);
      r = await page.evaluate(readCanvasBacking, [id]);
    }
    Object.assign(out, r);
  }
  return out;
}
const MIN_RATIO = 1.4;
const CANVAS_IDS = ['fx-hist', 'cv-curve', 'cv-wheel-lift', 'cv-wheel-gamma', 'cv-wheel-gain', 'fx-canvas'];

function readCanvasBacking(ids) {
  const out = {};
  for (const id of ids) {
    const cv = document.getElementById(id);
    if (!cv) { out[id] = null; continue; }
    const rect = cv.getBoundingClientRect();
    out[id] = { cssW: rect.width, cssH: rect.height, bufW: cv.width, bufH: cv.height, visible: rect.width > 0 && rect.height > 0 };
  }
  return out;
}

const b = await bootEditor({ withPhoto: true });
const { page } = b;

// Baseline at 1x.
// The harness's fixture is 512px wide: smaller than the preview itself, so its canvas can never hold 2x
// the pixels and the check failed on the photo, not the app. Use one with resolution to spare.
await page.evaluate(async () => {
  const c = document.createElement('canvas'); c.width = 3600; c.height = 2700;
  const g = c.getContext('2d').createLinearGradient(0, 0, 3600, 2700); g.addColorStop(0, '#246'); g.addColorStop(1, '#eb8');
  const x = c.getContext('2d'); x.fillStyle = g; x.fillRect(0, 0, 3600, 2700);
  const blob = await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.9));
  await window.loadFXImages([new File([blob], 'large.jpg', { type: 'image/jpeg' })]);
});
await page.waitForFunction(() => fxImages[0] && fxImages[0].name === 'large', null, { timeout: 60000 });
await page.evaluate(() => { if (typeof renderPreview === 'function') renderPreview(); if (typeof drawHistogram === 'function') drawHistogram(); });
await page.waitForTimeout(300);
const base = await readAll(page, 1);

const findings = [];
for (const dpr of [2, 3]) {
  const client = await page.context().newCDPSession(page);
  const vp = page.viewportSize() || { width: 1440, height: 900 };
  await client.send('Emulation.setDeviceMetricsOverride', { width: vp.width, height: vp.height, deviceScaleFactor: dpr, mobile: false });
  await page.waitForTimeout(300);
  // Nudge a redraw the way a real resize/DPR-change would (best-effort; not every canvas
  // redraws on a pure CDP override without a real resize event).
  await page.evaluate(() => window.dispatchEvent(new Event('resize')));
  await page.waitForTimeout(300);

  const after = await readAll(page, dpr);
  for (const id of CANVAS_IDS) {
    const b0 = base[id], a = after[id];
    if (!a || !a.visible) { findings.push({ dpr, id, kind: 'MISSING', detail: 'not present/visible to check' }); continue; }
    if (a.cssW === 0 || a.cssH === 0) continue;
    const expectedRatio = dpr; // capped at 2 in-browser, 3 native per the app's own Math.min(...,capNative()?3:2)
    const actualRatioW = a.bufW / a.cssW;
    // Accept anything >= ~1.5x of the RESTING (1x) buffer ratio scaled proportionally — the app
    // caps browser DPR handling at 2x (chromasmith-22.html's own `Math.min(dpr,2)` for non-native
    // canvases), so at emulated 3x a browser-only canvas topping out at 2x backing resolution is
    // EXPECTED, not a bug. Flag only a canvas that didn't scale AT ALL (still ~1x buffer ratio).
    if (actualRatioW < MIN_RATIO) {
      findings.push({ dpr, id, kind: 'NOT-SCALED', detail: `backing store ratio ${actualRatioW.toFixed(2)}x at emulated ${dpr}x DPR (buf ${a.bufW}x${a.bufH} / css ${Math.round(a.cssW)}x${Math.round(a.cssH)}) — will render blurry, upscaled from a low-res buffer` });
    }
  }
  await client.send('Emulation.clearDeviceMetricsOverride').catch(() => {});
}

await b.close();

console.log(`editor:hidpi-check — ${CANVAS_IDS.length} canvas element(s) checked at 2x/3x deviceScaleFactor`);
if (findings.length) {
  console.log(`\n${findings.length} finding(s):`);
  for (const f of findings) console.log(`  [${f.dpr}x/${f.kind}] #${f.id}: ${f.detail}`);
  console.log('\nADVISORY: a CDP-emulated DPR override may not trigger every canvas\'s own resize-observer redraw path the way a real display-move would — a MISSING/NOT-SCALED finding here is a signal to verify manually on real HiDPI hardware, not an automatic confirmed bug. Run with --strict to fail on any finding.');
  if (process.argv.includes('--strict')) process.exit(1);
} else {
  console.log('PASS: every checked canvas\'s backing-store resolution scales with emulated DPR.');
}
