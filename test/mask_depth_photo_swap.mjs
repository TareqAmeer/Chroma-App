#!/usr/bin/env node
// A RAW's full-size picture replaces its quick preview while the depth estimate runs. The mask panel must wait for it, not
// rebuild in an endless loop (froze the Mac app on "Brighten subject"). The native depth model is replaced by a slow stub.
const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = process.env.CHROMASMITH_ROOT || path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json', '.css': 'text/css' };
const server = createServer(async (req, res) => {
  const f = path.join(ROOT, decodeURIComponent(req.url.split('?')[0]));
  if (!f.startsWith(ROOT)) { res.writeHead(403); res.end(); return; }
  try { const d = await readFile(f); res.writeHead(200, { 'Content-Type': MIME[path.extname(f)] || 'application/octet-stream' }); res.end(d); } catch { res.writeHead(404); res.end(); }
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const browser = await chromium.launch({
  ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {}),
  args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--disable-dev-shm-usage'],
});
let failed = 0;
const check = (ok, name, extra = '') => { console.log(`${ok ? 'PASS' : 'FAIL'} ${name}${extra ? ' — ' + extra : ''}`); if (!ok) failed++; };
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 950 } });
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html`, { waitUntil: 'load' });
  await page.waitForFunction(() => typeof loadFXImages === 'function' && typeof fxEnsureDepthMap === 'function');
  await page.evaluate(async () => {
    window.__pic = async (w, h) => { const c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d'); g.fillStyle = '#867'; g.fillRect(0, 0, w, h); return c; };
    const b = await new Promise(async r => (await __pic(600, 400)).toBlob(r, 'image/png'));
    await loadFXImages([new File([b], 'scene.png', { type: 'image/png' })]);
  });
  await page.waitForFunction(() => fxImages.length === 1 && (fxWork || fxImg));
  const cdp = await page.context().newCDPSession(page); await cdp.send('Debugger.enable');
  const step = []; page.on('console', m => { if (m.text().startsWith('swap:')) step.push(m.text()); });
  const run = page.evaluate(async () => {
    mskAdd('radial');
    window.__TAURI__ = { core: { invoke: async () => null }, event: { listen: async () => () => {} } };
    let runs = 0, rebuilds = 0;
    _samFramedInvoke = async (cmd, head) => {
      if (cmd !== 'depth_run') throw new Error('not stubbed: ' + cmd);
      runs++; console.log('swap: estimate ' + runs); await new Promise(r => setTimeout(r, 400));
      const j = new TextEncoder().encode(JSON.stringify(head)), n = head.width * head.height, out = new Uint8Array(4 + j.length + n);
      new DataView(out.buffer).setUint32(0, j.length, true); out.set(j, 4); out.fill(128, 4 + j.length); return out.buffer;
    };
    const real = mskRebuild; mskRebuild = function () { if (++rebuilds % 50 === 1) console.log('swap: rebuild ' + rebuilds); return real.apply(this, arguments); };
    const it = curItem();
    const first = fxEnsureDepthMap();                 // quick preview's estimate starts
    it.img = await __pic(1200, 800);                  // the full picture takes its place
    for (let i = 0; i < 5; i++) mskRebuild();         // the panel redraws meanwhile
    const second = fxEnsureDepthMap();                // and a tool asks for the map
    await first; const map = await second;
    await new Promise(r => setTimeout(r, 300));
    return { runs, rebuilds, map: !!map, onNew: !!it.img._depthMap, enabled: !document.querySelector('#local-ctl input[onchange^="mskDepToggle"]')?.disabled };
  });
  run.catch(() => {});
  const r = await Promise.race([run, new Promise(res => setTimeout(() => res(null), 15000))]);
  if (!r) { // say where it is stuck: three stack samples of the page
    for (let i = 0; i < 3; i++) {
      const paused = new Promise(res => cdp.once('Debugger.paused', res)); cdp.send('Debugger.pause').catch(() => {});
      const p = await Promise.race([paused, new Promise(res => setTimeout(() => res(null), 2000))]);
      console.log('  stack ' + i + ': ' + (p ? p.callFrames.slice(0, 12).map(f => (f.functionName || '(anon)') + ':' + (f.location.lineNumber + 1)).join(' < ') : 'page idle or stuck outside script'));
      if (p) await cdp.send('Debugger.resume').catch(() => {});
    }
    console.log('  ' + step.slice(-8).join(' | '));
  }
  check(!!r, 'The page keeps responding when the picture changes during an estimate');
  if (r) {
    check(r.map && r.onNew, 'The new picture gets its own depth map', JSON.stringify(r));
    check(r.runs === 2 && r.rebuilds < 15, 'One estimate per picture and only a few panel rebuilds', JSON.stringify(r));
    check(r.enabled, 'Depth range is available once the map is there');
  }
} finally {
  await Promise.race([browser.close(), new Promise(r => setTimeout(r, 3000))]);
  server.close(); server.closeAllConnections?.();
}
process.exit(failed ? 1 : 0);
