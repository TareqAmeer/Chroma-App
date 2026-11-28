#!/usr/bin/env node
// Probe: video geometry on the GPU (FXR.geomUvXf + srcUvXf in the lut pass) vs the old per-frame 2D-canvas applyGeomTo path.
// Renders an asymmetric synthetic frame both ways for several geometries; mean abs diff must be < 1 level and a marker block must
// land in the expected corner (orientation check, independent of the 2D path). Run: node test/probe_video_geom_gpu.mjs
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json', '.mp4': 'video/mp4', '.png': 'image/png', '.webp': 'image/webp' };
const server = createServer(async (req, res) => {
  try { const p = path.join(ROOT, decodeURIComponent(req.url.split('?')[0]) === '/' ? '/index.html' : decodeURIComponent(req.url.split('?')[0]));
    const d = await readFile(p); res.setHeader('Cross-Origin-Opener-Policy', 'same-origin'); res.setHeader('Cross-Origin-Embedder-Policy', 'require-corp');
    res.writeHead(200, { 'Content-Type': MIME[path.extname(p)] || 'application/octet-stream' }); res.end(d);
  } catch { res.writeHead(404); res.end(); }
}).listen(0, '127.0.0.1');
await new Promise(r => server.on('listening', r));
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--disable-gpu-sandbox', '--enable-unsafe-swiftshader'] });
let fail = 0; const check = (l, c, d) => { if (c) console.log('  ok   ' + l); else { fail++; console.error('  FAIL ' + l + (d ? ' - ' + d : '')); } };
try {
  const page = await browser.newPage({ viewport: { width: 1400, height: 1000 } });
  page.on('pageerror', e => { fail++; console.error('  [pageerror]', e.message); });
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html`, { waitUntil: 'load' });
  await page.waitForFunction(() => typeof window.loadFXImages === 'function', null, { timeout: 30000 });
  const rs = await page.evaluate(async () => {
    const blob = await (await fetch('/test/fixtures/video_tiny.mp4')).blob();
    await window.loadFXImages([new File([blob], 'video_tiny.mp4', { type: 'video/mp4' })]);
    await new Promise(r => setTimeout(r, 300));
    const SW = 192, SH = 108;
    const src = document.createElement('canvas'); src.width = SW; src.height = SH;
    const x = src.getContext('2d');
    const gr = x.createLinearGradient(0, 0, SW, SH); gr.addColorStop(0, '#203060'); gr.addColorStop(0.5, '#60a070'); gr.addColorStop(1, '#e0c040');
    x.fillStyle = gr; x.fillRect(0, 0, SW, SH);
    x.fillStyle = '#ff0000'; x.fillRect(0, 0, 24, 24);            // marker: top-left
    x.fillStyle = '#0000ff'; x.fillRect(SW - 12, SH - 18, 12, 18); // marker: bottom-right (different size)
    x.fillStyle = '#ffffff'; x.beginPath(); x.arc(SW * 0.62, SH * 0.35, 14, 0, 7); x.fill();
    const P = getFXParams();
    const grade = (g, gpu) => {
      let frame = src, srcGeo = null, ow, oh;
      if (gpu) { srcGeo = FXR.geomUvXf(g, SW, SH); ow = srcGeo.w; oh = srcGeo.h; }
      else { frame = applyGeomTo(src, g); ow = frame.width; oh = frame.height; }
      FX.setVideoFrame(frame, frame.width, frame.height);
      FX.render(P, ow, oh, { glowScale: 1, seed: 7, hdrIntermediate: true, dither: false, srcGeo });
      const c = document.createElement('canvas'); c.width = ow; c.height = oh;
      const cx = c.getContext('2d'); cx.drawImage(FX.cv, 0, 0);
      return { w: ow, h: oh, d: cx.getImageData(0, 0, ow, oh).data };
    };
    const cases = [
      ['identity-ish flipV twice', { rot: 0, flipH: false, flipV: false, angle: 0, crop: { x: 0, y: 0, w: 1, h: 1 } }, null],
      ['rot90', { rot: 90 }, 'TR'], ['rot180', { rot: 180 }, 'BR'], ['rot270', { rot: 270 }, 'BL'],
      ['flipH', { flipH: true }, 'TR'], ['flipV', { flipV: true }, 'BL'],
      ['angle5', { angle: 5 }, null], ['crop', { crop: { x: 0.1, y: 0.2, w: 0.5, h: 0.6 } }, null],
      ['combined', { rot: 90, flipH: true, angle: 3, crop: { x: 0.05, y: 0.1, w: 0.7, h: 0.8 } }, null],
    ];
    const out = [];
    for (const [name, g0, corner] of cases) {
      const g = Object.assign(defGeom(), g0);
      const a = grade(g, false), b = grade(g, true);
      let sum = 0, n = 0;
      if (a.w === b.w && a.h === b.h) for (let i = 0; i < a.d.length; i += 4) { sum += Math.abs(a.d[i] - b.d[i]) + Math.abs(a.d[i + 1] - b.d[i + 1]) + Math.abs(a.d[i + 2] - b.d[i + 2]); n += 3; }
      const at = (r, px, py) => { const i = (py * r.w + px) * 4; return [r.d[i], r.d[i + 1], r.d[i + 2]]; };
      let ok = null;
      if (corner) { // red marker block (source top-left) must sit in the expected corner of the GPU output
        const m = 6, px = corner[1] === 'R' ? b.w - 1 - m : m, py = corner[0] === 'B' ? b.h - 1 - m : m;
        const p = at(b, px, py); ok = p[0] > 150 && p[1] < 90 && p[2] < 90;
      }
      out.push({ name, wa: a.w, ha: a.h, wb: b.w, hb: b.h, mad: n ? sum / n : -1, orient: ok });
    }
    // playback eligibility: geometry no longer rejects the element path
    window.__fxVeForce = true;
    const it = curItem(), eg = it.geom; const el = {};
    it.geom = Object.assign(defGeom(), { rot: 90, flipH: true, angle: 4, crop: { x: 0.1, y: 0.1, w: 0.6, h: 0.6 } });
    el.geomEligible = _fxVeEligible(it);
    it.geom = eg;
    // export with geometry (GPU path) completes and produces an MP4
    document.getElementById('vid-trim-in').value = 2; document.getElementById('vid-trim-out').value = 4; fxVideoTrimChanged();
    it.geom = Object.assign(defGeom(), { rot: 90, angle: 3, crop: { x: 0.1, y: 0.1, w: 0.7, h: 0.7 } });
    let saved = null, err = null; const orig = window.saveFile;
    window.saveFile = async (c, f) => { saved = { size: c.size ?? c.byteLength, fname: f }; };
    try { await fxVideoExportSmall(it); } catch (e) { err = String(e && e.message || e); }
    window.saveFile = orig; it.geom = eg;
    el.exportErr = err; el.exportSize = saved && saved.size;
    out.push({ name: 'eligibility', el });
    return out;
  });
  const el = rs.pop();
  check('_fxVeEligible accepts crop+rotate+flip+straighten', el.el.geomEligible === true, String(el.el.geomEligible));
  check('video export with rot+straighten+crop completes', el.el.exportErr === null && el.el.exportSize > 200, JSON.stringify(el.el));
  for (const r of rs) {
    check(`${r.name}: same output size (${r.wa}x${r.ha} vs ${r.wb}x${r.hb})`, r.wa === r.wb && r.ha === r.hb);
    check(`${r.name}: mean abs diff ${r.mad.toFixed(3)} < 1`, r.mad >= 0 && r.mad < 1);
    if (r.orient !== null) check(`${r.name}: marker in expected corner`, r.orient === true);
  }
} finally { await browser.close(); server.close(); }
process.exit(fail ? 1 : 0);
