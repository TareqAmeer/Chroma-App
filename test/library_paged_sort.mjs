// The gallery must never scroll on its own while more photos load. Reported 2026-12-25: with any order other than
// "Newest first", each page (always sent newest first) was slotted in above or between the photos on screen. That moved
// the scroll position back to near the end, which loaded the next page, and so on through the whole library.
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
const ROOT = process.cwd(), T = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css' };
const server = createServer(async (q, r) => {
  try { const u = decodeURIComponent(q.url.split('?')[0]).replace(/^\/+/, ''); const d = await readFile(path.join(ROOT, u === 'desktop/dist/library-ui.js' ? 'desktop/library-ui.js' : u)); r.writeHead(200, { 'Content-Type': T[path.extname(u)] || 'application/octet-stream' }); r.end(d); }
  catch { r.writeHead(404); r.end(); }
}).listen(0, '127.0.0.1');
await new Promise((r) => server.on('listening', r));
const browser = await chromium.launch();
let failed = false;
const check = (name, ok, detail) => { if (!ok) failed = true; console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${ok ? '' : ' ' + JSON.stringify(detail)}`); };
async function run([by, dir]) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  await page.addInitScript(([by, dir]) => {
    localStorage.setItem('chromasmith-tour-seen-v1', '1');
    localStorage.setItem('chromasmith_lib_sort', by); localStorage.setItem('chromasmith_lib_sortdir', dir);
  }, [by, dir]);
  await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=4000&libpage=500`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await page.waitForFunction(() => window.__libState?.()?.on && document.querySelectorAll('#lib-grid .lib-card img.loaded').length > 10, null, { timeout: 30000 });
  await page.addStyleTag({ content: '*{overflow-anchor:none!important}' }); // the Mac app's WebKit has no scroll anchoring
  await page.waitForTimeout(800);
  const r = await page.evaluate(async () => {
    const m = document.getElementById('lib-main'), raf = () => new Promise((r) => requestAnimationFrame(r));
    const order = () => [...document.querySelectorAll('#lib-grid .lib-card[data-path]')].map((c) => c.dataset.path);
    const startTop = m.scrollTop, first = order()[0], startN = window.__libState().n, own = [];
    // Watch every write the app makes to the scroll position, not just where it ends up.
    const D = Object.getOwnPropertyDescriptor(Element.prototype, 'scrollTop');
    let mine = false, appWrites = 0;
    Object.defineProperty(m, 'scrollTop', { configurable: true, get() { return D.get.call(m); }, set(v) { const a = D.get.call(m); D.set.call(m, v); if (!mine && Math.abs(D.get.call(m) - a) > 0.5) appWrites++; } });
    let expected = m.scrollTop; const t0 = performance.now();
    // At least 4.5s of scrolling, and on a slow machine (few frames, so little distance) until the next page loads.
    let scrolledUntil = 0;
    while (!scrolledUntil || performance.now() - scrolledUntil < 1500) {
      if (Math.abs(m.scrollTop - expected) > 1) own.push([Math.round(expected), Math.round(m.scrollTop), window.__libState().n]);
      const t = performance.now() - t0;
      if (!scrolledUntil && (t < 4500 || (t < 25000 && window.__libState().n === startN))) { mine = true; m.scrollTop += 150; mine = false; }
      else if (!scrolledUntil) scrolledUntil = performance.now();
      expected = m.scrollTop; await raf();
    }
    // A background refresh must not write to the scroll position either.
    const before = m.scrollTop; appWrites = 0;
    for (let i = 0; i < 3; i++) { window.__libRenderGrid(); await raf(); }
    return { startTop, first, startN, endN: window.__libState().n, own, refreshMoved: m.scrollTop - before, appWrites, queries: window.__libtestPageQueries.slice(-3) };
  });
  const name = `${by} ${dir}`;
  check(`${name}: opens at the first photo`, r.startTop < 300 && r.startN === 500, r);
  check(`${name}: more photos load while scrolling`, r.endN > r.startN, r);
  check(`${name}: nothing but the user moves the gallery`, r.own.length === 0, r.own);
  check(`${name}: a refresh leaves the scroll position alone`, r.refreshMoved === 0 && r.appWrites === 0, r);
  check(`${name}: pages are asked for in the grid's order`, r.queries.every((q) => q.sort === by && q.sortDir === dir), r.queries);
  if (by === 'name') { // changing the order re-asks from the start and goes to the top
    await page.evaluate(() => { document.querySelector('.opt[data-sortdir="desc"]').click(); });
    await page.waitForFunction(() => window.__libtestPageQueries.at(-1).sortDir === 'desc' && window.__libState().n === 500, null, { timeout: 5000 }).catch(() => {});
    const s = await page.evaluate(() => ({ top: document.getElementById('lib-main').scrollTop, q: window.__libtestPageQueries.at(-1), first: document.querySelector('#lib-grid .lib-card').dataset.path }));
    check('changing the order starts again at the top', s.top < 300 && s.q.offset === 0 && /P_TM9996/.test(s.first), s);
  }
  await page.close();
}
await Promise.all([['date', 'asc'], ['date', 'desc'], ['name', 'asc']].map(run));
await browser.close(); server.close();
process.exit(failed ? 1 : 0);
