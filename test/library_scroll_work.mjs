// Scrolling the Library must stay cheap per frame. Three things made it stutter (found 2026-12-25 by profiling WebKit):
//  - every arriving thumbnail read its own width right after the previous one was painted (a full layout each)
//  - 2560px previews were warmed for cards that were only flying past
//  - only 3 thumbnails per burst were ever upgraded to the sharp size once widths were read together
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
const ROOT = process.cwd(), T = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css' };
const server = createServer(async (q, r) => {
  try { const u = decodeURIComponent(q.url.split('?')[0]); const d = await readFile(path.join(ROOT, u)); r.writeHead(200, { 'Content-Type': T[path.extname(u)] || 'application/octet-stream' }); r.end(d); }
  catch { r.writeHead(404); r.end(); }
}).listen(0, '127.0.0.1');
await new Promise((r) => server.on('listening', r));
const b = await chromium.launch();
const cx = await b.newContext({ viewport: { width: 1440, height: 800 }, deviceScaleFactor: 3, serviceWorkers: 'block' });
const p = await cx.newPage();
await p.addInitScript(() => {
  localStorage.setItem('chromasmith-tour-seen-v1', '1');
  // A width read that follows an image write in the same frame is what forces the extra layout.
  const w = window.__w = { flips: 0, dirty: false };
  const src = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src');
  Object.defineProperty(HTMLImageElement.prototype, 'src', { ...src, set(v) { if (this.closest?.('.lib-card')) w.dirty = true; src.set.call(this, v); } });
  const cw = Object.getOwnPropertyDescriptor(Element.prototype, 'clientWidth');
  Object.defineProperty(Element.prototype, 'clientWidth', { ...cw, get() { if (this.tagName === 'IMG' && w.dirty) { w.flips++; w.dirty = false; } return cw.get.call(this); } });
});
await p.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=2000`, { waitUntil: 'domcontentloaded', timeout: 60000 });
await p.waitForFunction(() => document.querySelectorAll('.lib-card img.loaded').length > 20, null, { timeout: 60000 });
await p.waitForTimeout(1200);
const r = await p.evaluate(async () => {
  const c = document.getElementById('lib-main'), w = window.__w; let frames = 0, on = true;
  const f = () => { frames++; if (on) requestAnimationFrame(f); }; requestAnimationFrame(f);
  const warmed = () => window.__rawPerfLog.filter((e) => e.event === 'display-cache-miss').length;
  // The app takes 260 ms without scrolling as "at rest". A busy machine can stall this loop for longer than that, which
  // is then no continuous scroll: rest and scroll back the other way (at most 8 times).
  let out;
  for (let attempt = 0; attempt < 8; attempt++) {
    window.__rawPerfLog = []; w.flips = 0; frames = 0;
    let gap = 0, last = performance.now();
    for (let i = 0; i < 12; i++) { c.scrollTop += attempt % 2 ? -1500 : 1500; await new Promise((r) => setTimeout(r, 40)); gap = Math.max(gap, performance.now() - last); last = performance.now(); }
    out = { flips: w.flips, frames, warmedMoving: warmed(), longestGap: Math.round(gap), attempt };
    if (gap < 200) break;
    await new Promise((r) => setTimeout(r, 1500));
  }
  on = false;
  await new Promise((r) => setTimeout(r, 1500));
  const box = c.getBoundingClientRect(), large = new Set(window.__libtestLargeThumbCalls || []);
  const seen = [...document.querySelectorAll('.lib-card[data-path]')].filter((k) => { const q = k.getBoundingClientRect(); return q.bottom > box.top && q.top < box.bottom && !k.querySelector('.lib-thumb-video') && k.querySelector('img').clientWidth * devicePixelRatio > 380; });
  return { ...out, warmedRest: warmed(), onScreen: seen.length, sharp: seen.filter((k) => large.has(k.dataset.path)).length };
});
const checks = [
  ['width reads after image writes stay at or below one per frame', r.flips <= r.frames],
  ['no large previews warmed while moving', r.warmedMoving === 0],
  ['large previews warmed once scrolling rests', r.warmedRest > 0],
  ['every photo on screen gets its sharp thumbnail', r.onScreen > 0 && r.sharp === r.onScreen],
];
console.log(JSON.stringify(r));
for (const [n, ok] of checks) console.log(`${ok ? 'PASS' : 'FAIL'} ${n}`);
await b.close(); server.close();
process.exit(checks.every((c) => c[1]) ? 0 : 1);
