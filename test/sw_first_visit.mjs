// First web visit: the page must reload itself into cross-origin isolation (RAW threads need it) even when the
// worker's "updatefound" event is missed or the worker activates late, and must never reload in a loop.
// Usage: node test/sw_first_visit.mjs [--worker file]   (--worker: test another copy of coi-serviceworker.min.js)
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const wi = process.argv.indexOf('--worker');
const WORKER = readFileSync(wi > 0 ? process.argv[wi + 1] : path.join(ROOT, 'coi-serviceworker.min.js'), 'utf8');
const SLOW_INSTALL = `\nif(typeof window==='undefined')self.addEventListener('install',e=>e.waitUntil(new Promise(r=>setTimeout(r,1500))));`;
// The page is only the script under test: this is about its reload logic, not the app.
const PAGE = '<!DOCTYPE html><title>t</title><script src="coi-serviceworker.min.js"></script>';
const missUpdatefound = () => {
  const add = ServiceWorkerRegistration.prototype.addEventListener;
  ServiceWorkerRegistration.prototype.addEventListener = function (t, ...a) { if (t !== 'updatefound') return add.call(this, t, ...a); };
};
const neverIsolated = () => Object.defineProperty(window, 'crossOriginIsolated', { get: () => false });

const cases = [
  { name: 'normal first visit' },
  { name: 'updatefound missed', init: missUpdatefound },
  { name: 'worker activates late', slow: true },
  { name: 'updatefound missed and worker late', init: missUpdatefound, slow: true },
  { name: 'browser that never isolates does not loop', init: neverIsolated, never: true },
  { name: 'never isolates, updatefound missed, worker late: no loop', init: [missUpdatefound, neverIsolated], slow: true, never: true },
];
const browser = await chromium.launch();
let fails = 0;
await Promise.all(cases.map(async (c) => {
  const server = createServer((req, res) => {
    const js = req.url.startsWith('/coi-serviceworker');
    if (!js && req.url !== '/') { res.writeHead(404); return res.end(); }
    res.writeHead(200, { 'Content-Type': js ? 'text/javascript' : 'text/html' });
    res.end(js ? WORKER + (c.slow ? SLOW_INSTALL : '') : PAGE);
  }).listen(0);
  await new Promise((r) => server.once('listening', r));
  const ctx = await browser.newContext();
  for (const f of [c.init || []].flat()) await ctx.addInitScript(f);
  const page = await ctx.newPage();
  let loads = 0; page.on('domcontentloaded', () => loads++);
  await page.goto(`http://localhost:${server.address().port}/`).catch(() => {}); // a reload can interrupt it
  await page.waitForTimeout(5000);
  const settled = loads;
  await page.waitForTimeout(3000);
  const iso = await page.evaluate(() => crossOriginIsolated);
  const ok = loads === settled && loads <= 4 && (c.never || iso);
  if (!ok) fails++;
  console.log(`${ok ? 'PASS' : 'FAIL'} ${c.name} (${loads} loads, isolated ${iso}${loads === settled ? '' : ', still reloading'})`);
  await ctx.close(); server.close();
}));
await browser.close();
console.log(fails ? `RESULT: FAIL (${fails})` : 'RESULT: PASS');
process.exit(fails ? 1 : 0);
