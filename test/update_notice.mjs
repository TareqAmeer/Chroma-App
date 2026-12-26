// Update notices in the installed apps: silent until the user agrees, one request a day after that, never the older release.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
// Served over http: with file:// Chromium sometimes hands a relaunched page an older copy of localStorage.
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json' };
const server = createServer(async (req, res) => {
  const file = path.join(ROOT, path.normalize(decodeURIComponent(req.url.split('?')[0])));
  try { const body = await readFile(file); res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream' }); res.end(body); }
  catch { res.writeHead(404); res.end(); }
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const url = `http://127.0.0.1:${server.address().port}/chromasmith-22.html`;
const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });

async function app({ shell = 'android', tag = 'v99.0.0', store = {}, storeInstall = false, offline = false } = {}) {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  await context.addInitScript(({ shell, store, storeInstall }) => {
    if (!sessionStorage.getItem('seeded')) { sessionStorage.setItem('seeded', '1'); for (const [k, v] of Object.entries({ 'chromasmith-tour-seen-v1': '1', cs_install_seen: '1', ...store })) localStorage.setItem(k, v); }
    if (shell !== 'web') window.Capacitor = { isNativePlatform: () => true, getPlatform: () => shell, Plugins: {} };
    // Flag when the launch check has finished: a fixed wait is too short on a slow machine.
    const later = window.setTimeout.bind(window);
    window.setTimeout = (fn, ms, ...args) => fn?.name === 'csUpdateLaunch' ? later(async () => { await fn(); window.__launchChecked = true; }, ms) : later(fn, ms, ...args);
    if (storeInstall) window.CS_PLATFORM = { storeInstall: true };
  }, { shell, store, storeInstall });
  const calls = [];
  await context.route(u => u.hostname !== '127.0.0.1' && /^https?:$/.test(u.protocol), r => {
    calls.push(r.request().url());
    return offline ? r.abort() : r.fulfill({ json: { tag_name: tag, assets: [] }, headers: { 'access-control-allow-origin': '*' } });
  });
  const page = await context.newPage();
  const launch = async () => { await page.goto(url, { waitUntil: 'load', timeout: 90000 }); await page.waitForFunction(() => window.__launchChecked, null, { timeout: 90000 }); };
  await launch();
  return { page, calls, launch, bar: page.locator('#cs-update'), done: () => context.close() };
}
async function check(name, fn) { await fn(); console.log('PASS ' + name); }

try {
  await Promise.all([
    check('asks first, sends nothing before the answer, and No sticks', async () => {
      const a = await app();
      assert.match(await a.bar.textContent(), /Check for new versions/);
      assert.deepEqual(a.calls, []);
      await a.bar.getByText('No thanks').click(); await a.launch();
      assert.equal(await a.bar.count(), 0); assert.deepEqual(a.calls, []); await a.done();
    }),
    check('Yes checks once a day and offers a newer release until dismissed', async () => {
      const a = await app();
      await a.bar.getByText('Check', { exact: true }).click();
      await a.bar.getByText('99.0.0 is available').waitFor();
      await a.launch();
      assert.equal(await a.bar.getByText('99.0.0 is available').count(), 1, 'still offered on the next launch');
      assert.equal(a.calls.length, 1, 'no second request the same day');
      await a.bar.getByLabel('Dismiss').click(); await a.launch();
      assert.equal(await a.bar.count(), 0);
      await a.page.evaluate(() => { const f = JSON.parse(localStorage.getItem('cs-update-found')); f.at -= 25 * 36e5; localStorage.setItem('cs-update-found', JSON.stringify(f)); });
      await a.launch(); assert.equal(a.calls.length, 2, 'asks again after a day'); await a.done();
    }),
    check('a build newer than the latest release shows nothing', async () => {
      const a = await app({ tag: 'v1.2.11', store: { 'cs-update-check': 'on' } });
      assert.equal(a.calls.length, 1); assert.equal(await a.bar.count(), 0); await a.done();
    }),
    check('offline: no notice, no error', async () => {
      const a = await app({ offline: true, store: { 'cs-update-check': 'on' } });
      assert.equal(await a.bar.count(), 0); await a.done();
    }),
    check('first run stays quiet until the welcome is done', async () => {
      const a = await app({ store: { 'chromasmith-tour-seen-v1': '' } });
      assert.equal(await a.bar.count(), 0); assert.deepEqual(a.calls, []); await a.done();
    }),
    check('the website and Microsoft Store installs never ask', async () => {
      const w = await app({ shell: 'web' }), s = await app({ storeInstall: true, store: { 'cs-update-check': 'on' } });
      for (const a of [w, s]) { assert.equal(await a.bar.count(), 0); assert.deepEqual(a.calls.filter(u => /api\.github/.test(u)), []); await a.done(); }
    }),
    check('the setting in About switches the check off', async () => {
      const a = await app({ tag: 'v1.0.0', store: { 'cs-update-check': 'on' } });
      await a.page.evaluate(() => csAbout()); await a.page.locator('#cs-modal-ov [data-updates]').uncheck();
      assert.equal(await a.page.evaluate(() => localStorage.getItem('cs-update-check')), 'off');
      const before = [...a.calls]; await a.launch(); assert.deepEqual(a.calls, before); await a.done();
    }),
  ]);
} finally { await browser.close(); server.close(); }
