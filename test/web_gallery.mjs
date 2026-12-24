#!/usr/bin/env node
// Browser gallery: a refresh keeps photos and edits, the gallery buttons work, pasting opens a photo, and phones,
// tablets and computers each get exactly one layout. Run: node test/web_gallery.mjs [--webkit] [--shots dir]
import { chromium, webkit, devices } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const useWebkit = process.argv.includes('--webkit'), shots = process.argv.includes('--shots') ? process.argv[process.argv.indexOf('--shots') + 1] : '';
const mime = { '.html': 'text/html', '.js': 'text/javascript', '.png': 'image/png', '.css': 'text/css', '.webp': 'image/webp', '.svg': 'image/svg+xml' };
const server = createServer(async (req, res) => {
  try {
    const f = path.resolve(root, '.' + decodeURIComponent(new URL(req.url, 'http://127.0.0.1').pathname));
    const body = await readFile(f);
    res.writeHead(200, { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'require-corp', 'Content-Type': mime[path.extname(f)] || 'application/octet-stream' }).end(body);
  } catch { res.writeHead(404).end(); }
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const url = `http://127.0.0.1:${server.address().port}/chromasmith-22.html`;
const browser = useWebkit ? await webkit.launch() : await chromium.launch({ args: ['--use-gl=swiftshader', '--enable-unsafe-swiftshader'] });
const fx = n => path.join(root, 'test/fixtures', n);
const pick = ({ defaultBrowserType, ...d }) => d;
const DESK = { viewport: { width: 1440, height: 900 } }, PHONE = pick(devices['iPhone 13']), PAD = pick(devices['iPad (gen 7)']);

async function boot(opts, { fresh = false, query = '' } = {}) {
  const ctx = await browser.newContext(opts);
  if (!fresh) await ctx.addInitScript(() => { localStorage.setItem('chromasmith-tour-seen-v1', '1'); localStorage.setItem('cs_install_seen', '1'); });
  const page = await ctx.newPage(); page.errs = [];
  // WebKit reports downloads cut short by a refresh as errors.
  page.on('pageerror', e => /due to access control checks/.test(String(e)) || page.errs.push(String(e)));
  await page.goto(url + query, { waitUntil: 'load' }); await ready(page);
  return page;
}
const ready = p => p.waitForFunction(() => typeof loadFXImages === 'function' && _fxPristineDefault && FX.ok && window.MobileLibrary, null, { timeout: 30000 });
const stored = p => p.waitForFunction(() => !!MobileLibrary.currentId, null, { timeout: 45000 });
const open = async (p, ...names) => { await p.setInputFiles('#in-fx-img', names.map(fx)); await p.waitForFunction(n => fxImages.length === n, names.length, { timeout: 45000 }); await stored(p); };
const slide = (p, id, v) => p.evaluate(([id, v]) => { const s = document.getElementById(id); s.value = v; s.dispatchEvent(new Event('input', { bubbles: true })); s.dispatchEvent(new Event('change', { bubbles: true })); }, [id, String(v)]);
const val = (p, id) => p.evaluate(id => document.getElementById(id).value, id);
const settle = async p => { await p.waitForTimeout(700); await p.evaluate(() => MobileLibrary.flush()); };
const reload = async (p, n) => { await p.reload({ waitUntil: 'load' }); await ready(p); await p.waitForFunction(n => fxImages.length === n && !!MobileLibrary.currentId && !MobileLibrary.isOpening, n, { timeout: 45000 }); };
const shot = (p, n) => shots ? p.screenshot({ path: path.join(shots, n + '.png'), scale: 'css' }) : null;

const tests = {
  async 'refresh keeps one photo with its edits'() {
    const p = await boot(DESK); await open(p, 'portrait.png');
    await slide(p, 'sl-adj-exp', 35); await p.waitForFunction(() => document.querySelector('#sel-lut option[value="p:astia"]')); await p.selectOption('#sel-lut', 'p:astia', { force: true }); await p.waitForFunction(() => fxState.lut); await p.evaluate(() => { geomRotate(90); });
    await settle(p); await reload(p, 1);
    assert.equal(await val(p, 'sl-adj-exp'), '35');
    assert.deepEqual(await p.evaluate(() => [document.getElementById('sel-lut').value, !!fxState.lut, curGeom().rot, fxImages[0].name]), ['p:astia', true, 90, 'portrait']);
    await slide(p, 'sl-adj-con', 12); await settle(p); await reload(p, 1);
    assert.deepEqual([await val(p, 'sl-adj-exp'), await val(p, 'sl-adj-con')], ['35', '12'], 'edits made after a refresh are kept too');
    return p;
  },
  async 'opening the same file again brings its edit back; another photo starts clean'() {
    const p = await boot(DESK); await open(p, 'portrait.png'); await slide(p, 'sl-adj-exp', 40); await settle(p);
    await open(p, 'gradient.png'); assert.equal(await val(p, 'sl-adj-exp'), '0');
    await open(p, 'portrait.png'); assert.equal(await val(p, 'sl-adj-exp'), '40');
    assert.equal(await p.evaluate(async () => (await MobileLibrary.allPhotos()).length), 2, 'the same file is stored once');
    return p;
  },
  async 'refresh keeps a batch: shared edits, own crop, own masks, own values'() {
    const p = await boot(DESK); await open(p, 'portrait.png', 'gradient.png', 'chart.png');
    await slide(p, 'sl-adj-exp', 22);
    await p.evaluate(() => { fxSelectImage(1); fxImages[1].geom = { ...defGeom(), flipH: true, rot: 180 }; updateWork(); renderPreview(); fxHistoryPush(); });
    await p.evaluate(() => { fxSelectImage(2); adjToggleScope(); }); await slide(p, 'sl-adj-exp', -30);
    await p.waitForTimeout(700); await p.evaluate(() => MobileLibrary.flush()); await reload(p, 3);
    const s = await p.evaluate(() => { const o = { cur: fxCurIdx, own: [], rot: fxImages.map(i => i.geom?.rot || 0) }; for (const k of [0, 1, 2]) { fxSelectImage(k); o.own.push(document.getElementById('sl-adj-exp').value); } return o; });
    assert.deepEqual(s, { cur: 2, rot: [0, 180, 0], own: ['22', '22', '-30'] });
    return p;
  },
  async 'a photo reused in another batch keeps its earlier edit as a version'() {
    const p = await boot(DESK); await open(p, 'portrait.png'); await slide(p, 'sl-adj-exp', 40); await settle(p);
    await open(p, 'portrait.png', 'gradient.png'); assert.equal(await val(p, 'sl-adj-exp'), '0');
    await slide(p, 'sl-adj-con', 10); await settle(p);
    const v = await p.evaluate(async () => (await MobileLibrary.allPhotos()).find(x => x.name === 'portrait.png').versions.map(v => [v.name, JSON.parse(decodeURIComponent(escape(atob(v.recipe)))).sliders['adj-exp']]));
    assert.deepEqual(v, [['Before batch edit', '40']]);
    return p;
  },
  async 'a new visit starts on the home screen and offers the last photo'() {
    const p = await boot(DESK); await open(p, 'portrait.png'); await slide(p, 'sl-adj-exp', 18); await settle(p);
    const q = await p.context().newPage(); q.errs = []; await q.goto(url, { waitUntil: 'load' }); await ready(q);
    await q.locator('#ni-continue').waitFor({ timeout: 8000 }); assert.equal(await q.evaluate(() => fxImages.length), 0); await shot(q, 'home-continue');
    await q.locator('#ni-continue').click(); await q.waitForFunction(() => fxImages.length === 1 && !MobileLibrary.isOpening); assert.equal(await val(q, 'sl-adj-exp'), '18');
    return q;
  },
  async 'photos are not kept when that is switched off'() {
    const p = await boot(DESK); await p.evaluate(() => MobileUI.setPref('keepPhotos', false));
    await p.setInputFiles('#in-fx-img', fx('portrait.png')); await p.waitForFunction(() => fxImages.length === 1); await p.waitForTimeout(800);
    assert.equal(await p.evaluate(async () => (await MobileLibrary.allPhotos()).length), 0);
    await p.reload({ waitUntil: 'load' }); await ready(p); await p.waitForTimeout(1000); assert.equal(await p.evaluate(() => fxImages.length), 0);
    return p;
  },
  async 'a file that cannot be read leaves the open photo and its edit alone'() {
    const p = await boot(DESK); await open(p, 'portrait.png'); await slide(p, 'sl-adj-exp', 27); await settle(p);
    await p.setInputFiles('#in-fx-img', { name: 'broken.png', mimeType: 'image/png', buffer: Buffer.from('nope') }); await p.waitForTimeout(1500);
    assert.deepEqual([await val(p, 'sl-adj-exp'), await p.evaluate(() => fxImages[0].name)], ['27', 'portrait']);
    await slide(p, 'sl-adj-con', 9); await settle(p); await reload(p, 1); assert.deepEqual([await val(p, 'sl-adj-exp'), await val(p, 'sl-adj-con')], ['27', '9']);
    return p;
  },
  async 'gallery button on a computer; Escape and shortcuts stay in the gallery'() {
    const p = await boot(DESK); await open(p, 'portrait.png', 'gradient.png'); await slide(p, 'sl-adj-exp', 15); await settle(p); await shot(p, 'desk-editor');
    await p.locator('#cs-tog-lib').click(); await p.locator('#mlib.open .cell').first().waitFor(); assert.equal(await p.locator('#mlib .cell').count(), 2); await p.waitForTimeout(600); await shot(p, 'desk-gallery');
    const before = await p.evaluate(() => JSON.stringify(getUISnapshot())); await p.keyboard.press('ControlOrMeta+z'); await p.keyboard.press('r'); await p.waitForTimeout(300);
    assert.equal(await p.evaluate(() => JSON.stringify(getUISnapshot())), before, 'editor shortcuts do nothing behind the gallery');
    await p.locator('#mlib [data-a=settings]').click(); await p.locator('[data-keep]').waitFor(); await shot(p, 'desk-gallery-settings'); await p.keyboard.press('Escape');
    await p.keyboard.press('Escape'); await p.waitForFunction(() => !MobileLibrary.isOpen());
    await p.locator('#cs-tog-lib').click(); await p.locator('#mlib .cell[aria-label^="gradient"]').click(); await p.waitForFunction(() => !MobileLibrary.isOpen() && fxImages.length === 1 && fxImages[0].name === 'gradient');
    assert.equal(await val(p, 'sl-adj-exp'), '15', 'the batch edit reached the photo that was not on screen');
    return p;
  },
  async 'export several photos from the gallery'() {
    const p = await boot(DESK); await open(p, 'portrait.png'); await slide(p, 'sl-adj-exp', 15); await settle(p); await open(p, 'gradient.png');
    const got = []; p.on('download', d => got.push(d.suggestedFilename()));
    await p.locator('#cs-tog-lib').click(); await p.locator('#mlib [data-a=select]').click(); for (const c of await p.locator('#mlib .cell').all()) await c.click();
    await p.locator('#mlib [data-a=more]').click(); await p.locator('[data-k=export]').click(); await p.locator('[data-answer=yes]').click();
    for (let i = 0; i < 450 && got.length < 2; i++) await p.waitForTimeout(200); // software rendering on a busy machine is slow
    assert.equal(got.length, 2, 'downloads: ' + got); assert.equal(await p.evaluate(() => window.saveFiles === saveFiles && !/items\.push\(\.\.\.list/.test(String(saveFiles))), true);
    await p.waitForTimeout(500); await shot(p, 'desk-queue'); return p;
  },
  async 'paste opens a photo, but not while typing'() {
    const p = await boot(DESK); const b64 = (await readFile(fx('portrait.png'))).toString('base64');
    const paste = sel => p.evaluate(([b, sel]) => { const dt = new DataTransfer(); dt.items.add(new File([Uint8Array.from(atob(b), c => c.charCodeAt(0))], 'image.png', { type: 'image/png' })); const e = new Event('paste', { bubbles: true, cancelable: true }); Object.defineProperty(e, 'clipboardData', { value: dt }); (sel ? document.querySelector(sel) : document.body).dispatchEvent(e); }, [b64, sel]);
    await paste('#fx-fname'); await p.waitForTimeout(500); assert.equal(await p.evaluate(() => fxImages.length), 0);
    await paste(); await p.waitForFunction(() => fxImages.length === 1); assert.match(await p.evaluate(() => fxImages[0].name), /^Pasted \d{4}-\d\d-\d\d/); await stored(p);
    return p;
  },
  async 'phone: refresh, gallery button, export sheet'() {
    const p = await boot(PHONE); await open(p, 'portrait.png'); await slide(p, 'sl-adj-exp', 33); await settle(p); await reload(p, 1); assert.equal(await val(p, 'sl-adj-exp'), '33');
    await p.waitForTimeout(600); await shot(p, 'phone-editor'); await p.evaluate(() => fxMobileExportSheet());
    const t = await p.locator('.phone-dialog').innerText(); assert.doesNotMatch(t, /album|Documents|Destination/); await p.waitForTimeout(200); await shot(p, 'phone-export');
    const go = await p.locator('[data-go]').evaluate(e => ({ w: e.offsetWidth, h: e.offsetHeight, p: e.parentElement.clientWidth })); assert(go.w >= go.p - 2 && go.h >= 48, JSON.stringify(go));
    await p.locator('.phone-close').click();
    for (let i = 0; i < 3 && !await p.evaluate(() => MobileLibrary.isOpen()); i++) { await p.locator('#fx-actionbar .vtog button').first().click(); await p.waitForTimeout(500); }
    await p.locator('#mlib.open .cell').waitFor(); await shot(p, 'phone-gallery');
    await p.locator('#mlib [data-a=settings]').click(); await p.locator('.phone-dialog [data-level=standard]').click(); assert.equal(await p.evaluate(() => document.body.dataset.level), 'standard'); await shot(p, 'phone-settings'); return p;
  },
  async 'a touch tablet gets one layout'() {
    for (const o of [PAD, { ...PAD, viewport: { width: 1080, height: 810 } }]) {
      const p = await boot(o); await open(p, 'portrait.png'); await p.waitForTimeout(700); await shot(p, 'pad-' + o.viewport.width);
      assert.deepEqual(await p.evaluate(() => [document.body.classList.contains('mobile-fx'), document.body.classList.contains('deskx')]), [true, false]);
      assert.equal(await p.evaluate(() => [...document.querySelectorAll('button')].filter(b => /^\s*export\s*$/i.test(b.textContent) && b.offsetParent).length), 1);
      assert.equal(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true); assert.deepEqual(p.errs, []); await p.context().close();
    }
  },
  async 'first visit: two choices; install message clear of Export'() {
    const p = await boot(PHONE, { fresh: true }); await p.locator('[data-tour-action=open]').waitFor(); await shot(p, 'phone-welcome');
    assert.equal(await p.locator('#cs-modal-ov .cs-modal button:visible').count(), 3, 'two choices and close');
    await p.locator('[data-tour-action=sample]').click(); await p.waitForFunction(() => fxImages.length === 1); await p.locator('[data-guide-skip]').click();
    await p.evaluate(() => { document.getElementById('cs-install')?.remove(); localStorage.removeItem('cs_install_seen'); csInstallHint(); });
    const hit = await p.evaluate(() => { const a = document.getElementById('cs-install')?.getBoundingClientRect(); if (!a) return null; return [...document.querySelectorAll('#fx-mobile-nav,#fx-actionbar')].filter(e => e.offsetParent).some(e => { const b = e.getBoundingClientRect(); return a.bottom > b.top && a.top < b.bottom; }); });
    assert.equal(hit, false); await shot(p, 'phone-install'); return p;
  },
};
const only = process.argv.find(a => a.startsWith('--only='))?.slice(7), names = Object.keys(tests).filter(n => !only || n.includes(only)); let failed = 0;
// Three at a time: software rendering makes more than that slower, not faster.
await Promise.all([0, 1, 2].map(async () => { for (let n; (n = names.shift());) { const t0 = Date.now(); try { const p = await tests[n](); if (p) { assert.deepEqual(p.errs, []); await p.context().close(); } console.log('ok   ' + n + ' (' + (Date.now() - t0) + ' ms)'); } catch (e) { failed++; console.log('FAIL ' + n + '\n     ' + String(e.message).split('\n').slice(0, 12).join('\n     ')); } } }));
await browser.close(); server.close(); console.log(failed ? failed + ' failed' : 'web gallery: all passed'); process.exit(failed ? 1 : 0);
