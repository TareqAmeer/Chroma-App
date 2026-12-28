// The screen-size copy a large JPG opens with must be as sharp as the photo scaled down with care. WebKit (the Mac app) decodes a
// JPG drawn small at a reduced size and enlarges it, which passed every size and colour check but looked soft. So this measures the
// contrast left in fine stripes, against a careful reference, upright and turned by EXIF.
// Runs in WebKit where it is installed (CI, and there on a Mac with Apple's decoder), and always in Chromium.
//   node test/library_jpg_screen_sharp.mjs
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE || 'playwright');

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

// asWebKit: Chromium taking the app's WebKit path, so that this path is also run where WebKit is not installed.
async function check(name, browser, asWebKit) {
  try {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await page.addInitScript((spoof) => {
      localStorage.setItem('chromasmith-tour-seen-v1', '1');
      if (spoof) Object.defineProperty(Navigator.prototype, 'vendor', { get: () => 'Apple Computer, Inc.' });
    }, asWebKit);
    await page.goto(`http://127.0.0.1:${server.address().port}/desktop/dist/index.html?libtest=1&libn=1&deskx=1`, { waitUntil: 'domcontentloaded', timeout: 120000 });
    await page.waitForFunction(() => typeof fxLoadScreenFirst === 'function' && typeof FX !== 'undefined', null, { timeout: 60000 });
    const { rows, colour } = await page.evaluate(async () => {
      const widths = [2.3, 3, 4, 8]; // stripe widths in photo pixels
      const make = async (W, H, orientation) => {
        const c = document.createElement('canvas'); c.width = W; c.height = H; const g = c.getContext('2d');
        const px = g.createImageData(W, H);
        for (let y = 0; y < H; y++) {
          const w = widths[Math.min(3, Math.floor(y / H * 4))];
          for (let x = 0; x < W; x++) { const v = Math.round(127.5 + 90 * Math.sin(Math.PI * x / w)), i = (y * W + x) * 4; px.data[i] = px.data[i + 1] = px.data[i + 2] = v; px.data[i + 3] = 255; }
        }
        g.putImageData(px, 0, 0);
        const reference = document.createElement('canvas'); reference.width = Math.round(W * 2560 / Math.max(W, H)); reference.height = Math.round(H * 2560 / Math.max(W, H));
        const rg = reference.getContext('2d'); rg.imageSmoothingQuality = 'high'; rg.drawImage(c, 0, 0, reference.width, reference.height); // from a canvas: nothing is decoded small
        let jpg = new Uint8Array(await (await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.95))).arrayBuffer());
        if (orientation) {
          const exif = [0xff, 0xe1, 0, 34, 0x45, 0x78, 0x69, 0x66, 0, 0, 0x4d, 0x4d, 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation, 0, 0, 0, 0, 0, 0];
          const out = new Uint8Array(jpg.length + exif.length); out.set(jpg.subarray(0, 2)); out.set(exif, 2); out.set(jpg.subarray(2), 2 + exif.length); jpg = out;
        }
        return { reference, file: new File([jpg], 'stripes.jpg', { type: 'image/jpeg' }), bytes: jpg.buffer };
      };
      // Half the spread of the brightness along the stripes, in each of the four bands.
      const contrast = (canvas, turned) => {
        const W = canvas.width, H = canvas.height, d = canvas.getContext('2d').getImageData(0, 0, W, H).data;
        return widths.map((_, b) => {
          let sum = 0, sq = 0, n = 0;
          for (let k = 0; k < 20; k++) {
            const across = Math.floor((b + 0.3 + k * 0.02) / 4 * (turned ? W : H));
            for (let a = 200; a < 1200; a++) { const x = turned ? W - 1 - across : a, y = turned ? a : across, v = d[(y * W + x) * 4]; sum += v; sq += v * v; n++; }
          }
          return Math.round(Math.sqrt(sq / n - (sum / n) ** 2));
        });
      };
      const rows = [];
      for (const [W, H, orientation] of [[6000, 4000, 0], [6000, 4000, 6], [4200, 2800, 0]]) {
        const { reference, file, bytes } = await make(W, H, orientation);
        const { img, work } = await fxLoadScreenFirst(file, bytes), turned = orientation === 6;
        rows.push({ what: `${W}x${H}${turned ? ' turned' : ''}`, full: [img.naturalWidth || img.width, img.naturalHeight || img.height], work: [work.width, work.height], fullW: work._csFullW,
          want: contrast(reference, false), got: contrast(work, turned), fallback: contrast(fxDisplayTierCanvas(img), turned) });
      }
      // A photo with its own colour profile (as iPhone photos have; here Adobe RGB) opens without being converted at full size
      // on the page, and its colours are right in the copy, and on the graphics chip when the original itself is sent there.
      const c = document.createElement('canvas'); c.width = 4200; c.height = 2800;
      const cg = c.getContext('2d'); cg.fillStyle = 'rgb(153 102 77)'; cg.fillRect(0, 0, 4200, 2800);
      const jpg = new Uint8Array(await (await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.95))).arrayBuffer());
      const icc = Uint8Array.from(atob(ADOBE_RGB_ICC), (x) => x.charCodeAt(0)), head = new Uint8Array(18), len = 16 + icc.length;
      head.set([0xff, 0xe2, len >> 8, len & 255]); head.set(new TextEncoder().encode('ICC_PROFILE\0'), 4); head[16] = head[17] = 1;
      const file = new File([jpg.slice(0, 2), head, icc, jpg.slice(2)], 'profile.jpg', { type: 'image/jpeg' });
      const profiled = imageCarriesProfile(new Uint8Array(await file.arrayBuffer()));
      const plain = window.colorPlainCanvas; let converted = 0; window.colorPlainCanvas = (i) => { converted++; return plain(i); };
      const { img, work } = await fxLoadScreenFirst(file, await file.arrayBuffer()), onOpen = converted;
      const s = document.createElement('canvas'); s.width = s.height = 1; const sg = s.getContext('2d'); sg.fillStyle = 'color(a98-rgb 0.6 0.4 0.302)'; sg.fillRect(0, 0, 1, 1);
      const gl = FX.gl, chip = (im) => { FX.setImage(im); const fb = gl.createFramebuffer(), px = new Uint8Array(4); gl.bindFramebuffer(gl.FRAMEBUFFER, fb); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, FX.imgTx, 0);
        gl.readPixels(100, 100, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, px); gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.deleteFramebuffer(fb); return [...px].slice(0, 3); };
      const colour = { profiled, onOpen, want: [...sg.getImageData(0, 0, 1, 1).data].slice(0, 3), copy: [...work.getContext('2d').getImageData(100, 100, 1, 1).data].slice(0, 3), chip: chip(img), again: chip(img), times: converted };
      window.colorPlainCanvas = plain;
      return { rows, colour };
    });
    console.log(`${name} colour profile: ${JSON.stringify(colour)}`);
    assert.ok(colour.profiled);
    assert.equal(colour.onOpen, 0, 'opening does not convert the full-size photo on the page'); assert.ok(colour.times <= 1, 'it is converted once at most');
    for (const k of ['copy', 'chip', 'again']) assert.ok(colour[k].every((v, i) => Math.abs(v - colour.want[i]) <= 4), `${name}: wrong colour in the ${k}, ${colour[k]} instead of ${colour.want}`);
    for (const r of rows) {
      console.log(`${name} ${r.what}: contrast ${r.got.join('/')}, fallback ${r.fallback.join('/')}, reference ${r.want.join('/')}`);
      const turned = / turned/.test(r.what), [W, H] = r.what.split(' ')[0].split('x').map(Number);
      assert.deepEqual(r.full, turned ? [H, W] : [W, H]); assert.equal(r.fullW, r.full[0]);
      assert.equal(Math.max(...r.work), 2560); assert.equal(r.work[0] < r.work[1], turned, 'the copy is turned like the photo');
      for (const [kind, got] of [['copy', r.got], ['fallback copy', r.fallback]]) got.forEach((v, i) => assert.ok(v >= r.want[i] * 0.75, `${name} ${r.what}: the ${kind} is too soft, ${got} against ${r.want}`));
    }
  } finally { await browser.close(); }
}

try {
  const args = ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'];
  await check('chromium', await chromium.launch({ args }), false);
  await check('chromium on the WebKit path', await chromium.launch({ args }), true);
  const wk = await webkit.launch().catch(() => null);
  if (wk) await check('webkit', wk, false); else console.log('webkit is not installed here: skipped');
  console.log('PASS library_jpg_screen_sharp');
} finally { server.close(); }
