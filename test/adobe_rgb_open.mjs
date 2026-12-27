#!/usr/bin/env node
// A camera Adobe RGB JPEG (EXIF marker, no ICC profile) must open and export with its real colours.
//   node test/adobe_rgb_open.mjs
const { chromium } = await import(process.env.CHROMASMITH_PLAYWRIGHT_MODULE || 'playwright');
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.png': 'image/png', '.jpg': 'image/jpeg', '.json': 'application/json', '.css': 'text/css' };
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
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html`, { waitUntil: 'load' });
  await page.waitForFunction(() => typeof loadFXImages === 'function');
  // Six flat patches; expected values are the Adobe RGB to sRGB conversion done by LittleCMS.
  const b64 = (await readFile(path.join(ROOT, 'test/fixtures/adobe-rgb/marker-only.jpg'))).toString('base64');
  const want = [[232, 57, 57], [0, 201, 36], [59, 57, 205], [217, 152, 120], [129, 129, 129], [0, 161, 203]];
  const got = await page.evaluate(async b64 => {
    const patches = src => {
      const c = document.createElement('canvas'); c.width = 1200; c.height = 200;
      const g = c.getContext('2d'); g.drawImage(src, 0, 0);
      return [c, [0, 1, 2, 3, 4, 5].map(i => [...g.getImageData(i * 200 + 100, 100, 1, 1).data].slice(0, 3))];
    };
    const file = new File([Uint8Array.from(atob(b64), c => c.charCodeAt(0))], 'marker.jpg', { type: 'image/jpeg' });
    const [item] = await loadFXImages([file], { privateEntries: true });
    const [canvas, opened] = patches(item.img);
    const jpg = new Uint8Array(await (await new Promise(r => canvas.toBlob(r, 'image/jpeg', 1))).arrayBuffer());
    const [, exported] = patches(await createImageBitmap(new Blob([injectMetadata(jpg, item.bytes, 'jpg')], { type: 'image/jpeg' })));
    // The same picture with its profile embedded, as Chromium and (by its vendor string) as WebKit would load it.
    const tagged = new File([await colorTaggedFile(file)], 'tagged.jpg', { type: 'image/jpeg' }), load = async () => (await loadFXImages([tagged], { privateEntries: true }))[0].img;
    const here = await load(); Object.defineProperty(navigator, 'vendor', { value: 'Apple Computer, Inc.', configurable: true });
    const webkit = await load(); delete navigator.vendor;
    const embedded = { here: here instanceof HTMLImageElement, webkit: webkit instanceof HTMLCanvasElement, colours: patches(webkit)[1] };
    return { embedded, opened, exported, sameBytes: item.bytes.length === file.size, canvas: item.img instanceof HTMLCanvasElement };
  }, b64);
  const off = p => Math.max(...p.flatMap((v, i) => v.map((x, k) => Math.abs(x - want[i][k]))));
  check(off(got.opened) <= 3, 'opens with its Adobe RGB colours', `largest difference ${off(got.opened)} of 255`);
  check(off(got.exported) <= 4, 'the export reopens with the same colours', `largest difference ${off(got.exported)} of 255`);
  // WebKit drops the profile of an <img> uploaded straight to WebGL; this suite runs in Chromium, so check the route instead.
  check(got.canvas, 'the renderer gets already converted pixels');
  check(got.embedded.here && got.embedded.webkit, 'an embedded profile takes that route in WebKit only');
  check(off(got.embedded.colours) <= 3, 'and keeps its colours', `largest difference ${off(got.embedded.colours)} of 255`);
  check(got.sameBytes, 'the original bytes are kept as they were');
  check(!errors.length, 'no page errors', errors.join(' | '));
} finally { await browser.close(); server.close(); }
console.log(failed ? `${failed} FAILED` : 'all passed'); process.exit(failed ? 1 : 0);
