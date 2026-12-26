// The strip of photos beside the open photo must stop when the user stops. Reported 2026-12-25: "the side gallery is
// scrolling weirdly and continues scrolling even after I move the cursor". Its frames have different heights, but they
// were windowed as if all rows were equal: each correction caused the next one.   node test/library_filmstrip_scroll.mjs
import { chromium } from 'playwright';
import { startServer } from './editor_state_harness.mjs';

const { server, port } = await startServer();
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
let failed = false;
const check = (name, ok, detail) => { if (!ok) failed = true; console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${ok ? '' : ' ' + JSON.stringify(detail).slice(0, 600)}`); };
async function run(count) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = []; page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(() => { localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('chromasmith-first-edit-stage-v1', 'done'); });
  // While __hold is set, portrait thumbnails wait for it, as those of RAW files not seen before do.
  await page.addInitScript(() => { const f = OffscreenCanvas.prototype.convertToBlob; OffscreenCanvas.prototype.convertToBlob = async function (...a) { if (this.width < this.height) await window.__hold; return f.apply(this, a); }; });
  // The Mac app's WebKit starts a lazy image only once its own box is in view; Chromium starts it well before that.
  await page.addInitScript(() => {
    const D = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src'), held = new WeakMap();
    const io = new IntersectionObserver((es) => { for (const { target: t, isIntersecting } of es) if (isIntersecting && held.has(t)) { D.set.call(t, held.get(t)); held.delete(t); io.unobserve(t); } });
    Object.defineProperty(HTMLImageElement.prototype, 'src', { configurable: true, get() { return D.get.call(this); }, set(v) { if (this.loading === 'lazy' && this.isConnected && !this.naturalWidth) { held.set(this, v); io.observe(this); } else D.set.call(this, v); } });
  });
  await page.goto(`http://127.0.0.1:${port}/desktop/dist/index.html?libtest=1&deskx=1&libshapes=1&libn=${count}`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => document.querySelectorAll('#lib-grid .lib-card img.loaded').length > 7, null, { timeout: 40000 });
  await page.addStyleTag({ content: '*{overflow-anchor:none!important}' }); // the Mac app's WebKit has no scroll anchoring
  await page.locator('#lib-grid .lib-card[data-path$=".RW2"]').nth(3).dblclick();
  await page.waitForFunction(() => fxImages[0]?.path && !window.chromasmithLibraryBusy && !document.getElementById('lib-overlay').classList.contains('full'), null, { timeout: 40000 });
  await page.waitForTimeout(1200);
  const r = await page.evaluate(async () => {
    const m = document.getElementById('lib-main'), g = document.getElementById('lib-grid');
    const raf = () => new Promise((r) => requestAnimationFrame(r));
    const D = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop'); let mine = false, writes = 0;
    Object.defineProperty(m, 'scrollTop', { configurable: true, get() { return D.get.call(m); }, set(v) { const a = D.get.call(m); D.set.call(m, v); if (!mine && Math.abs(D.get.call(m) - a) > 1) writes++; } });
    const top = () => m.getBoundingClientRect().top;
    const places = () => new Map([...g.querySelectorAll('.lib-card')].map((c) => [c.dataset.path, c.getBoundingClientRect().top - top()]));
    // A frame has its photo's shape once the thumbnail is in and the frame was laid out for it.
    const shaped = (c) => { const i = c.querySelector('.lib-thumb-wrap img'), w = c.querySelector('.lib-thumb-wrap').getBoundingClientRect(); return i.naturalWidth > 1 && Math.abs(w.height / w.width - i.naturalHeight / i.naturalWidth) < 0.03; };
    const inView = (y) => y >= 0 && y < m.clientHeight;
    // Moves the strip by d and returns how far photos in view strayed from exactly that: the one that strayed most.
    // If a blank frame in view took its shape meanwhile it had to push something, so then the one that strayed least;
    // which photos must hold still in that case is checked on its own below (`fill`).
    const step = async (d) => {
      const read = () => new Map([...g.querySelectorAll('.lib-card')].map((c) => [c.dataset.path, { y: c.getBoundingClientRect().top - top(), h: c.offsetHeight }]));
      const a = read(), s = m.scrollTop;
      if (d) { mine = true; m.scrollTop += d; mine = false; }
      const real = m.scrollTop - s; await raf(); await raf();
      const b = read(), seen = [...a].filter(([k, v]) => inView(v.y - real) && b.has(k)).map(([k, v]) => ({ off: b.get(k).y - v.y + real, grew: Math.abs(b.get(k).h - v.h) > 1 }));
      const offs = seen.map((v) => v.off).sort((x, y) => Math.abs(x) - Math.abs(y));
      return offs.length ? offs.at(seen.some((v) => v.grew) ? 0 : -1) : NaN;
    };
    const out = { heights: new Set([...g.querySelectorAll('.lib-card')].map((c) => Math.round(c.offsetHeight))).size, stray: [], idle: [], blank: 0 };
    const roll = async (d, n) => { for (let i = 0; i < n; i++) { const e = await step(d); if (!(Math.abs(e) <= 2)) out.stray.push([d, i, Math.round(e)]); if (![...places().values()].some((y) => y > -60 && y < m.clientHeight / 2)) out.blank++; } };
    const rest = async (ms) => { const s = m.scrollTop, t0 = performance.now(); let worst = 0; while (performance.now() - t0 < ms) { worst = Math.max(worst, Math.abs(await step(0)) || 0, Math.abs(m.scrollTop - s)); } out.idle.push(Math.round(worst)); };
    await roll(90, 60); await rest(1500);
    await roll(-70, 25); await rest(500);
    out.writes = writes;
    mine = true; m.scrollTop = m.scrollHeight * 0.6; mine = false; await rest(900); // drag the scroll bar far away
    await roll(-60, 15); await rest(500);
    // Scroll up onto portraits whose thumbnails have not arrived, then let them arrive: the photos on screen stay put.
    // First with a blank frame at the top of the view, then with one loaded photo above the blank frame.
    if (window.__libState().n > 500) {
      const cards = () => [...g.querySelectorAll('.lib-card')].filter((c) => inView(c.getBoundingClientRect().top - top()));
      const portrait = (c) => +/(\d+)\.\w+$/.exec(c.dataset.path)[1] % 2 === 0; // ?libshapes=1; a blank frame starts out landscape
      out.fill = [];
      for (const at of [0, 1]) {
        let release; window.__hold = new Promise((r) => { release = r; });
        const ready = () => { const c = cards(); return c.length > at + 3 && !shaped(c[at]) && portrait(c[at]) && c.every((x, i) => i === at || shaped(x)); };
        let found = false; for (let i = 0; i < 400 && !found; i++) { await step(-20); found = ready(); }
        const was = places(), c = cards(), blank = c[at], kept = c.slice(at + 1).map((x) => x.dataset.path), h = blank.offsetHeight;
        window.__hold = null; release();
        for (let i = 0; i < 100 && !shaped(blank); i++) await new Promise((r) => setTimeout(r, 50));
        await raf(); await raf();
        const now = places();
        out.fill.push({ found, grew: blank.offsetHeight - h, moved: kept.map((k) => Math.round(now.get(k) - was.get(k))) });
        await rest(500);
      }
    }
    // Rows still take their shape as thumbnails arrive, so go to the end until it holds still (10 s at most).
    const endGap = () => Math.round(m.getBoundingClientRect().bottom - [...g.querySelectorAll('.lib-card')].at(-1).getBoundingClientRect().bottom);
    for (let i = 0, still = 0; i < 80 && (i < 6 || still < 3); i++) { mine = true; m.scrollTop = m.scrollHeight; mine = false; const was = endGap(); await rest(120); still = endGap() === was && Math.abs(was) < 40 ? still + 1 : 0; }
    out.endGap = endGap();
    // Every photo in view gets its picture after a jump, also one cut off by the edge of the view.
    out.noPicture = [];
    for (const f of [0.3, 1, 0.99, 0.5, 1]) {
      mine = true; m.scrollTop = (m.scrollHeight - m.clientHeight) * f; mine = false;
      const empty = () => [...g.querySelectorAll('.lib-card')].filter((c) => { const r = c.getBoundingClientRect(); return r.bottom > top() + 1 && r.top < top() + m.clientHeight - 1 && !shaped(c); }).length;
      for (let i = 0; i < 6 || (i < 46 && empty()); i++) await new Promise((r) => setTimeout(r, 50));
      out.noPicture.push(empty());
    }
    mine = true; m.scrollTop = 0; mine = false; await raf(); await raf(); await raf();
    out.firstTop = Math.round(g.querySelector('.lib-card').getBoundingClientRect().top - top()); out.padAtTop = g.firstElementChild.classList.contains('lib-virt-pad');
    out.mounted = g.querySelectorAll('.lib-card').length;
    // Bringing a far photo into view (what opening it does) lands on it.
    const far = window.__libState().n - 20, p = window.__libNavigationState(far).pathAt; window.__libScrollTo(p); await raf(); await raf();
    const c = g.querySelector(`.lib-card[data-path="${CSS.escape(p)}"]`), q = c && c.getBoundingClientRect(), box = m.getBoundingClientRect();
    out.landed = !!q && q.top >= box.top - 1 && q.bottom <= box.bottom + 1;
    // Making the strip wider keeps the photo at the top of the view.
    await rest(500);
    const before = [...places()].find(([, y]) => y > -60);
    document.querySelector('.fx-layout').style.setProperty('--dock-w-user', '190px'); await new Promise((r) => setTimeout(r, 700));
    out.resize = [before[1], places().get(before[0])].map(Math.round); await rest(400);
    return out;
  });
  const n = `${count} photos`;
  check(`${n}: the strip has frames of different heights`, r.heights > 1, r);
  check(`${n}: photos move exactly as far as the user scrolls`, r.stray.length === 0 && r.blank === 0, r);
  (r.fill || []).forEach((f, i) => check(`${n}: a late thumbnail ${i ? 'below a loaded photo' : 'at the top'} does not move the photos under it`, f.found && f.grew > 40 && f.moved.length > 2 && f.moved.every((v) => Math.abs(v) <= 2), f));
  check(`${n}: nothing moves once the user stops`, r.idle.every((v) => v <= 2), r.idle);
  check(`${n}: no photo in view stays blank after a jump`, r.noPicture.every((v) => v === 0), r.noPicture);
  check(`${n}: the app does not touch the scroll position while scrolling`, r.writes === 0, r.writes);
  check(`${n}: both ends are reachable`, Math.abs(r.endGap) < 40 && r.firstTop < 40 && r.firstTop >= 0 && !r.padAtTop, r);
  check(`${n}: only the photos near the view are mounted`, r.mounted <= 60, r.mounted);
  check(`${n}: a far photo is brought into view`, r.landed, r);
  check(`${n}: resizing keeps the place`, Math.abs(r.resize[0] - r.resize[1]) < 120, r.resize);
  check(`${n}: no page errors`, errors.length === 0, errors);
  await page.close();
}
for (const n of process.env.STRIP_N ? [+process.env.STRIP_N] : [2000, 90]) await run(n);
await browser.close(); server.close();
process.exit(failed ? 1 : 0);
