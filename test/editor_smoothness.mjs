// Smoothness contract for the desktop app: what must NOT happen while a panel moves, a photo opens, or the user zooms, pans or
// undoes. Counts and states only, no timings, so it holds on a machine without a GPU. The Mac app's display path (the still copy
// from crisp-view-webkit) is forced on.
//   node test/editor_smoothness.mjs
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');

const root = process.cwd();
const server = createServer(async (req, res) => {
  try {
    const rel = decodeURIComponent(new URL(req.url, 'http://localhost').pathname).replace(/^\/+/, '');
    const file = path.resolve(root, rel);
    if (!file.startsWith(root + path.sep)) throw Error('outside root');
    const mime = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json', '.wasm': 'application/wasm', '.css': 'text/css' };
    res.setHeader('Content-Type', mime[path.extname(file)] || 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404); res.end(); }
}).listen(0, '127.0.0.1');
await new Promise((r) => server.once('listening', r));
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
const failures = [];
const check = (cond, msg, detail) => { if (cond) console.log(`  ✓ ${msg}`); else { failures.push(msg); console.error(`  ✗ ${msg}: ${JSON.stringify(detail)}`); } };
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => {
    window.__fxCrispForce = true;
    localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('chromasmithAutoPreviews', '0'); localStorage.setItem('chromasmithPhotoTransitions', '1');
    const jpg = (w, h) => new Promise((r) => { const go = () => {
      const c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d');
      const l = g.createLinearGradient(0, 0, w, h); l.addColorStop(0, '#4a6fa5'); l.addColorStop(1, '#d4a373'); g.fillStyle = l; g.fillRect(0, 0, w, h);
      c.toBlob(async (b) => r(await b.arrayBuffer()), 'image/jpeg', 0.9); }; if (document.readyState === 'loading') addEventListener('DOMContentLoaded', go); else go(); });
    const full = jpg(2400, 1600), small = jpg(900, 600);
    window.__decodeDelay = 0;
    window.__libtestCatalogInvoke = (cmd, A) => {
      const ok = (v) => ({ __libtestHandled: true, result: Promise.resolve(v) });
      if (cmd === 'read_file_bytes') return ok(new Promise((r) => setTimeout(async () => r((await full).slice(0)), window.__decodeDelay)));
      if (cmd === 'get_quicklook_preview') return ok(small.then((b) => b.slice(0)));
      if (cmd === 'get_sidecar') return ok({ rating: 0, label: '', edited: false, recipe: '' });
      if (cmd === 'set_sidecar') return ok(null);
    };
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=6&deskx=1`, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.waitForFunction(() => typeof window.chromasmithOpenInEditor === 'function' && typeof FX !== 'undefined' && FX && FX.ok && _fxPristineDefault, null, { timeout: 60000 });
  const settle = () => page.waitForFunction(() => _fxCrispOn && !_lfRaf && !_fxPreviewInteracting, null, { timeout: 60000 }).then(() => page.waitForTimeout(400));

  console.log('1. Opening a photo');
  await page.evaluate(() => window.chromasmithOpenInEditor('/test/smooth/A.JPG'));
  await page.waitForFunction(() => window.__chromasmithReveal.phase() === 'idle', null, { timeout: 60000 });
  await page.waitForTimeout(1700); // opens within 1.5 s of each other skip the transition on purpose
  const opened = await page.evaluate(async () => {
    window.__rawPerfLog = []; window.__decodeDelay = 2500;
    const done = window.chromasmithOpenInEditor('/test/smooth/B.JPG');
    await new Promise((r) => setTimeout(r, 1200));
    const s = document.querySelector('.fx-reveal-stand'), b = s && s.getBoundingClientRect(), w = document.getElementById('fx-wrap').getBoundingClientRect();
    const early = { on: !!(s && s.classList.contains('on')), w: b && b.width, h: b && b.height, inside: !!b && b.width > 100 && b.right <= w.right + 1 && b.bottom <= w.bottom + 1, phase: window.__chromasmithReveal.phase() };
    // The panel animation resizing the wrap right when the pixels land used to lose them until a 15 s timeout.
    await done; window.dispatchEvent(new Event('resize')); window.__decodeDelay = 0;
    return early;
  });
  check(opened.on && opened.inside && opened.phase === 'waiting', 'the preview fills the frame while the full photo still loads', opened);
  await page.waitForFunction(() => window.__chromasmithReveal.phase() === 'idle', null, { timeout: 60000 });
  const after = await page.evaluate(() => ({ stand: !!document.querySelector('.fx-reveal-stand.on'), hold: document.body.classList.contains('lib-reveal-hold'), watchdog: __rawPerfLog.some((e) => e.event === 'reveal-watchdog') }));
  check(!after.stand && !after.hold && !after.watchdog, 'then the real photo takes over and nothing is left behind', after);

  const stuck = await page.evaluate(async () => {
    const r = window.__chromasmithReveal, wrap = document.getElementById('fx-wrap');
    r.begin('/test/smooth/resize.JPG', 1.5); while (r.phase() !== 'waiting') await new Promise(requestAnimationFrame);
    r.pixels('/test/smooth/resize.JPG'); wrap.style.marginRight = '120px'; // the frame has to be predicted again
    const t = performance.now(); while (r.phase() !== 'idle' && performance.now() - t < 6000) await new Promise(requestAnimationFrame);
    const phase = r.phase(); wrap.style.marginRight = ''; r.cancel(); return phase;
  });
  check(stuck === 'idle', 'a resize while the pixels land does not leave the frame waiting', stuck);

  console.log('2. Side panel');
  await page.evaluate(() => { if (document.body.classList.contains('panel-closed')) document.querySelector('#fx-toolrail .fx-rail-btn').click(); });
  await page.waitForTimeout(700); await settle();
  for (const name of ['close', 'open']) {
    const r = await page.evaluate(async () => {
      const b = document.querySelector('#fx-toolrail .fx-rail-btn.on') || document.querySelector('#fx-toolrail .fx-rail-btn');
      let distort = 1; const n = window.__fxRPseq | 0, t = performance.now(); b.click();
      while (performance.now() - t < 1500) {
        await new Promise(requestAnimationFrame);
        const c = document.getElementById('fx-canvas-crisp');
        if (c && c.style.display !== 'none') { const q = c.getBoundingClientRect(), k = q.width / c.width / (q.height / c.height); distort = Math.max(distort, k, 1 / k); }
      }
      return { distort: +distort.toFixed(3), renders: (window.__fxRPseq | 0) - n };
    });
    check(r.distort < 1.01, `${name}: the photo keeps its shape`, r);
    check(r.renders <= 1, `${name}: one render once it has settled`, r);
    await settle();
  }
  const h = await page.locator('#fx-panel-resizer').boundingBox();
  await page.mouse.move(h.x + h.width / 2, h.y + 200); await page.mouse.down();
  await page.evaluate(() => { window.__bodyStyle = 0; window.__mo = new MutationObserver((m) => { window.__bodyStyle += m.length; }); __mo.observe(document.body, { attributes: true, attributeFilter: ['style'] }); });
  for (let i = 1; i <= 10; i++) await page.mouse.move(h.x + h.width / 2 - i * 6, h.y + 200);
  await page.waitForTimeout(80);
  const mid = await page.evaluate(() => ({ writes: window.__bodyStyle, w: Math.round(document.querySelector('.fx-panel').getBoundingClientRect().width) }));
  await page.mouse.up();
  const end = await page.evaluate(() => { __mo.disconnect(); return { w: Math.round(document.querySelector('.fx-panel').getBoundingClientRect().width), saved: +localStorage.getItem('cs_panelw'), inline: document.querySelector('.fx-layout').style.gridTemplateColumns, v: document.body.style.getPropertyValue('--panel-w-user') }; });
  check(mid.writes === 0 && mid.w > 320, 'resizing does not restyle the whole page on each move', mid);
  check(end.w === mid.w && end.saved === mid.w && end.v === `${mid.w}px` && !end.inline, 'the new width is kept on release', { mid, end });
  await page.waitForTimeout(500); await settle();

  console.log('3. Zoom and pan');
  const box = await page.locator('#fx-wrap').boundingBox(), cx = box.x + box.width / 2, cy = box.y + box.height / 2;
  const click = await page.evaluate(async ([x, y]) => {
    const z = document.getElementById('fx-zoom-wrap'), n = window.__fxRPseq | 0, ev = (t, b) => z.dispatchEvent(new PointerEvent(t, { bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, pointerType: 'mouse', button: 0, buttons: b, isPrimary: true }));
    const cap = z.setPointerCapture; z.setPointerCapture = () => {}; ev('pointerdown', 1); ev('pointerup', 0); z.setPointerCapture = cap;
    const during = (window.__fxRPseq | 0) - n, moving = z.style.transition !== '';
    await new Promise((r) => setTimeout(r, 1500));
    return { during, moving, after: (window.__fxRPseq | 0) - n, pct: Math.round(_fxZoomToPct(fxZoom)) };
  }, [cx, cy]);
  check(click.moving && click.during === 0 && click.after >= 1 && click.pct === 100, 'a click zooms first and renders after', click);
  await settle();
  await page.mouse.move(cx, cy); await page.mouse.down(); await page.mouse.move(cx + 8, cy); await page.mouse.move(cx + 16, cy);
  const pan = await page.evaluate(() => ({ still: _fxCrispOn, x: fxPanX }));
  await page.mouse.up();
  check(!pan.still && pan.x !== 0, 'the photo moves with the first drag, not when the GPU is idle', pan);
  await settle();
  const wheel = await page.evaluate(([x, y]) => {
    const w = document.getElementById('fx-wrap'), send = (o) => w.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, clientX: x, clientY: y, ...o }));
    const z0 = fxZoom; send({ deltaX: 40, deltaY: 0 }); const side = fxZoom / z0; send({ deltaY: -4 }); const slow = fxZoom / z0, still = _fxCrispOn; send({ deltaY: -40 }); return { side, slow, fast: fxZoom / z0 / slow, still };
  }, [cx, cy]);
  check(wheel.side === 1, 'a sideways scroll does not zoom', wheel);
  check(wheel.slow > 1 && wheel.fast > wheel.slow && wheel.fast < 1.07 && !wheel.still, 'zoom speed follows the scroll', wheel);
  await settle();
  const pinch = await page.evaluate(([x, y]) => {
    const w = document.getElementById('fx-wrap'), send = (t, scale) => { const e = new Event(t, { bubbles: true, cancelable: true }); Object.assign(e, { scale, clientX: x, clientY: y }); w.dispatchEvent(e); return e.defaultPrevented; };
    const z0 = fxZoom, stopped = send('gesturestart', 1); send('gesturechange', 1.2); send('gesturechange', 1.5); const ratio = fxZoom / z0; send('gestureend', 1.5); return { stopped, ratio, busy: _fxPreviewInteracting };
  }, [cx, cy]);
  check(pinch.stopped && Math.abs(pinch.ratio - 1.5) < 0.01 && !pinch.busy, 'a trackpad pinch zooms by the pinched amount', pinch);
  await page.evaluate(() => zoom100()); await page.waitForTimeout(400);
  const pct = await page.evaluate(() => Math.round(_fxZoomToPct(fxZoom)));
  check(pct === 100, 'the 100% command goes to 100%', pct);
  await page.evaluate(() => _resetZoom()); await settle();

  console.log('4. Undo');
  const undo = await page.evaluate(async () => {
    const wait = (ms) => new Promise((r) => setTimeout(r, ms)), e = document.getElementById('sl-adj-exp');
    const set = async (v) => { e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); await wait(900); };
    let uploads = 0; const s = FX.setImage; FX.setImage = function () { uploads++; return s.apply(this, arguments); };
    await set(5); await set(20); uploads = 0; await fxUndo(); await wait(300);
    const slider = { uploads, v: +e.value, label: document.getElementById('vl-adj-exp').textContent };
    const w0 = fxWork.width || fxWork.naturalWidth; geomRotate(90); await wait(900); const w1 = fxWork.width; uploads = 0; await fxUndo(); await wait(300);
    const rot = { uploads, back: (fxWork.width || fxWork.naturalWidth) === w0, turned: w1 !== w0 };
    FX.setImage = s; return { slider, rot };
  });
  check(undo.slider.uploads === 0 && undo.slider.v === 5 && undo.slider.label === '+0.25 EV', 'undoing a slider does not reload the photo', undo.slider);
  check(undo.rot.uploads >= 1 && undo.rot.back && undo.rot.turned, 'undoing a rotation still does', undo.rot);
  check(!errors.length, 'no page errors', errors);
} finally { await browser.close(); server.close(); }
if (failures.length) { console.error(`FAIL: ${failures.length} smoothness check(s)`); process.exit(1); }
console.log('PASS editor_smoothness');
