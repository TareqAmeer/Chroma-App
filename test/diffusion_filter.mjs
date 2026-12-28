// Diffusion filter: off changes nothing, lamps stay white while light spreads, whole / tiled / zoomed renders agree,
// and the setting is saved, undone and cleared like any other.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import path from 'node:path';

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const server = createServer(async (req, res) => {
  try {
    const file = path.join(root, decodeURIComponent(new URL(req.url, 'http://localhost').pathname));
    res.setHeader('Content-Type', { '.html': 'text/html', '.js': 'text/javascript' }[path.extname(file)] || 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.writeHead(404); res.end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const browser = await chromium.launch({ args: ['--use-gl=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
try {
  const page = await browser.newPage({ viewport: { width: 1200, height: 800 } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (/GLSL|INVALID_/.test(m.text())) errors.push(m.text().slice(0, 200)); });
  await page.addInitScript(() => {
    localStorage.setItem('chromasmith-tour-seen-v1', '1');
  });
  await page.goto(`http://127.0.0.1:${server.address().port}/chromasmith-22.html?deskx=1`, { waitUntil: 'domcontentloaded' });
  await page.waitForFunction(() => typeof loadTestPhoto === 'function' && typeof FX !== 'undefined' && FX.ok && document.getElementById('sel-lut').options.length > 100);
  await page.evaluate(async () => { await loadTestPhoto(); while (!fxImages.length) await new Promise((r) => setTimeout(r, 30)); });
  const r = await page.evaluate(async () => {
    const W = 2400, H = 1600, c = document.createElement('canvas'); c.width = W; c.height = H;
    const g = c.getContext('2d'), gr = g.createLinearGradient(0, 0, W, H); gr.addColorStop(0, '#101828'); gr.addColorStop(1, '#604830'); g.fillStyle = gr; g.fillRect(0, 0, W, H);
    g.fillStyle = '#fff'; for (let i = 0; i < 20; i++) { g.beginPath(); g.arc((i * 977) % W, (i * 613) % H, 10 + (i % 5) * 12, 0, 7); g.fill(); }
    g.beginPath(); g.arc(1200, 800, 60, 0, 7); g.fill();
    const R = fxPrepareExportRenderer(), P = { ...getFXParams(), lut: null }; for (const k of ['halation', 'bloom', 'grain', 'adjust']) P[k] = { ...P[k], enabled: false };
    const px = (o) => { R.render(P, o.w || W, o.h || H, { glowScale: 1, seed: 37, ...o }); return R.getPixels().px; };
    const cmp = (a, b) => { let m = 0, s = 0, n = 0; for (let i = 0; i < a.length; i++) if (i % 4 < 3) { const d = Math.abs(a[i] - b[i]); m = Math.max(m, d); s += d; n++; } return [m, s / n]; };
    const out = {};
    P.diffusion = undefined; R.setImage(c); const none = px({});
    P.diffusion = { type: 'off', amount: 80 }; out.off = cmp(none, px({}));
    const at = (a, x, y) => a[((y * W) + x) * 4];
    for (const type of ['glimmer', 'blackmist', 'mist', 'cine']) {
      P.diffusion = { type, amount: 60 }; R.setImage(c); const one = px({});
      const tiled = (await renderTiled(P, c, W, H, null, R)).getContext('2d').getImageData(0, 0, W, H).data;
      R.setImage(c); R.prepDiffusion(P, W, H);
      const x = 1000, y = 640, cw = 480, ch = 320, crop = document.createElement('canvas'); crop.width = cw; crop.height = ch; crop.getContext('2d').drawImage(c, x, y, cw, ch, 0, 0, cw, ch);
      R.setImage(crop); const zoom = px({ w: cw, h: ch, scOverride: W / FXR.CAL.refWidth, uvOff: [x / W, (H - y - ch) / H], uvScale: [cw / W, ch / H] });
      const inner = [[], []]; for (let j = 80; j < 240; j++) for (let i = 80; i < 400; i++) for (let k = 0; k < 3; k++) { inner[0].push(zoom[(j * cw + i) * 4 + k]); inner[1].push(one[((j + y) * W + i + x) * 4 + k]); }
      out[type] = { seam: cmp(tiled, one), zoom: cmp(...(() => { const pad = (a) => { const q = []; for (let i = 0; i < a.length; i += 3) q.push(a[i], a[i + 1], a[i + 2], 255); return q; }; return inner.map(pad); })()), lamp: at(one, 1200, 800), near: at(one, 1200, 800 - 66) - at(none, 1200, 800 - 66) };
    }
    // the controls
    const sel = document.getElementById('sel-diffusion'); if (!document.getElementById('tg-vig').classList.contains('on')) toggleFX('vig');
    const clean = getUISnapshot(); sel.value = 'cine'; document.getElementById('sl-diffusion-a').value = 70; fxUpdate(); const snap = getUISnapshot();
    const now = () => { const d = getFXParams().diffusion; return d.type + d.amount; };
    out.ui = [now()]; applyUISnapshot(clean); out.ui.push(now()); applyUISnapshot(snap); out.ui.push(now()); out.ui.push(String(fxCompareParams().diffusion));
    toggleFX('vig'); out.ui.push(now());
    return out;
  });
  console.log(JSON.stringify(r));
  assert.deepEqual(r.off, [0, 0], 'Off is byte-identical');
  for (const k of ['glimmer', 'blackmist', 'mist', 'cine']) {
    assert(r[k].seam[0] <= 4 && r[k].seam[1] < 0.6, k + ' tiles are seamless');
    assert(r[k].zoom[0] <= 4 && r[k].zoom[1] < 0.6, k + ' zoomed in looks as the whole photo does');
    assert(r[k].lamp >= 253, k + ' keeps a lamp white'); assert(r[k].near > 3, k + ' glows around it');
  }
  assert.deepEqual(r.ui, ['cine70', 'off40', 'cine70', 'null', 'off70']);
  assert.deepEqual(errors, []);
  console.log('Diffusion filter: ok');
} finally { await browser.close(); server.close(); }
