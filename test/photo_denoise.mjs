// AI noise reduction of JPEG/HEIC photos (photodenoise.rs): the switch, Denoise now, undo and exports, with the native model stubbed
// by one that turns every pixel green. An edit saved before the feature existed must export exactly as before.
import { chromium } from 'playwright';
import { createServer } from 'node:http';
import path from 'node:path';
import fs from 'node:fs';
const root = path.resolve(import.meta.dirname, '..');
const type = p => p.endsWith('.html') ? 'text/html' : p.endsWith('.js') ? 'text/javascript' : p.endsWith('.wasm') ? 'application/wasm' : 'application/octet-stream';
const server = createServer((req, res) => { try { const p = path.resolve(root, '.' + decodeURIComponent(req.url.split('?')[0])); res.setHeader('Content-Type', type(p)); res.end(fs.readFileSync(p)); } catch { res.statusCode = 404; res.end(); } });
await new Promise(r => server.listen(0, '127.0.0.1', r));
const native = fs.readFileSync(path.join(root, 'desktop/desktop-native.js'), 'utf8');
const denoiser = native.slice(native.indexOf('  window.chromasmithDenoisePhoto = '), native.indexOf('  window.chromasmithCancelDenoiseHigh = '));
const fails = []; const check = (ok, m, d) => { console.log((ok ? 'PASS ' : 'FAIL ') + m + (d === undefined ? '' : ' — ' + JSON.stringify(d))); if (!ok) fails.push(m); };
const browser = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--disable-gpu-sandbox'] });
try {
  const page = await browser.newPage({ viewport: { width: 1366, height: 900 } });
  page.on('pageerror', e => fails.push(String(e)) && console.log('[pageerror]', String(e)));
  await page.goto('http://127.0.0.1:' + server.address().port + '/chromasmith-22.html');
  await page.waitForFunction(() => typeof exportFX === 'function' && typeof _fxPristineDefault !== 'undefined' && _fxPristineDefault, null, { timeout: 120000 });
  const r = await page.evaluate(async denoiser => {
    const out = {}, shown = id => document.getElementById(id).style.display !== 'none', btn = document.getElementById('btn-denoise-now'), tg = document.getElementById('tg-photo-nr');
    document.getElementById('cs-modal-ov')?.remove();
    const blob = await (await fetch('/test/fixtures/orientation_panorama.png')).blob();
    await loadFXImages([new File([blob], 'Base.png', { type: 'image/png' })]);
    for (let t = 0; !curItem()?.img?.width && t < 1200; t++) await new Promise(r => setTimeout(r, 25));
    out.web = shown('row-photo-nr');
    const files = [], runs = [], cancelled = []; let hold = null;
    window.__TAURI__ = { core: { invoke: async (cmd, args, opts) => {
      if (cmd === 'photo_denoise_available') return true;
      if (cmd === 'cancel_denoise_high') { cancelled.push(args.token); return; }
      if (cmd === 'set_export_dir') return args.path;
      if (cmd !== 'save_export_file_raw') return undefined;
      const bmp = await createImageBitmap(new Blob([args])), c = document.createElement('canvas'); c.width = bmp.width; c.height = bmp.height;
      const x = c.getContext('2d'); x.drawImage(bmp, 0, 0); const p = x.getImageData(bmp.width >> 1, bmp.height >> 1, 1, 1).data;
      const all = x.getImageData(0, 0, c.width, c.height).data; let hash = 7; for (let i = 0; i < all.length; i++) hash = (hash * 31 + all[i]) >>> 0;
      files.push({ name: atob(opts.headers['x-filename']), green: p[1] > 180 && p[0] < 60 && p[2] < 60, hash });
      return { path: '/out/' + files.length, bytes: 1 };
    } } };
    const framedInvoke = async (cmd, req, rgb) => {
      runs.push({ cmd, w: req.width, h: req.height, strength: req.strength, len: rgb.length });
      if (hold) await hold(req.token);
      const o = new Uint8Array(rgb.length); for (let i = 1; i < o.length; i += 3) o[i] = 230; return o.buffer;
    };
    new Function('framedInvoke', denoiser)(framedInvoke);
    window.chromasmithCancelDenoiseHigh = token => window.__TAURI__.core.invoke('cancel_denoise_high', { token });
    window.chromasmithDenoiseHigh = async () => { runs.push({ cmd: 'raw' }); };
    window.chromasmithRawNrHighStrength = 70; localStorage.setItem('cs-export-dir', '/out');
    document.getElementById('sel-exp-fmt').value = 'png'; document.getElementById('sel-exp-size').value = '1080';
    const it = curItem(), original = it.img, W = original.naturalWidth || original.width, H = original.naturalHeight || original.height;
    const exp = async items => { files.length = 0; runs.length = 0; const rnd = Math.random; let n = 0; Math.random = () => (++n * 0.6180339887) % 1; /* grain is seeded at random */ try { await exportFX(items ? { items } : undefined); } finally { Math.random = rnd; } return { files: files.map(f => ({ ...f })), runs: runs.map(r => ({ ...r })) }; };
    await fxPhotoNrInit();
    out.desktop = { row: shown('row-photo-nr'), button: shown('row-nr-high'), on: tg.classList.contains('on') };
    const before = await exp(); out.before = before; out.repeat = (await exp()).files[0].hash === before.files[0].hash;
    // An edit from before the feature: no photoNr in it.
    const old = getUISnapshot(); delete old.photoNr; await applyUISnapshot(old); out.old = (await exp()).files[0].hash === before.files[0].hash && !getUISnapshot().photoNr;
    tg.click();
    out.on = { button: shown('row-nr-high'), strength: shown('row-nr-high-strength'), text: btn.textContent, off: btn.disabled, saved: getUISnapshot().photoNr, ran: runs.length > 1, same: it.img === original };
    runs.length = 0; await fxDenoiseNowClicked();
    out.now = { runs: [...runs], size: [W, H], shown: it.img !== original && it.img._nrOf === original, text: btn.textContent, current: fxImg === it.img };
    out.reuse = await exp();
    const slider = document.getElementById('sl-nr-high-strength'); slider.value = 40; fxRawNrHighStrengthChanged('40');
    out.strength = { back: it.img === original && fxImg === original, text: btn.textContent };
    out.exported = await exp(); out.kept = it.img._nrOf === original && it.img._nrStrength === 40;
    tg.click(); out.offAgain = { back: it.img === original, button: shown('row-nr-high'), same: (await exp()).files[0].hash === before.files[0].hash };
    // Undo and redo of the switch.
    fxHistoryFlush(); await fxUndo(); out.undo = getUISnapshot().photoNr; await fxRedo(); out.redo = getUISnapshot().photoNr;
    // A Library batch follows each photo's own saved switch, whatever the open photo says; a RAW is never touched by it.
    window.chromasmithPhotoNr = true; window.chromasmithRawNr = 'fast';
    const item = (name, more) => ({ img: original, name, ext: 'png', dpi: 240, bytes: null, _srcPath: '/lib/' + name, geom: defGeom(), ...more });
    out.batch = await exp([item('A', { _photoNr: true, _rawNrHighStrength: 55 }), item('B', { _photoNr: false }), item('C', { ext: 'rw2', rawFile: new File([new Uint8Array(4)], 'C.rw2') })]);
    out.batchOpen = it.img === original;
    // A failed run exports the photo without it; Cancel stops the export and writes nothing for that photo.
    hold = async () => { throw new Error('no memory'); }; out.failed = (await exp([item('F', { _photoNr: true })])).files.map(f => [f.name, f.green]);
    hold = async token => { fxExportCancel = true; await window.chromasmithCancelDenoiseHigh(token); throw new Error('cancelled'); };
    out.cancel = (await exp([item('X', { _photoNr: true }), item('Y', { _photoNr: true })])).files.length; out.cancelled = cancelled.length; hold = null;
    // The photo changed while Denoise now was running: the result is dropped.
    window.chromasmithPhotoNr = true; hold = async () => { window.chromasmithPhotoNr = false; }; await fxDenoiseNowClicked(); hold = null; out.dropped = it.img === original;
    return out;
  }, denoiser);
  check(!r.web, 'No switch in the web version');
  check(r.desktop.row && !r.desktop.button && !r.desktop.on, 'On the desktop a JPEG gets the switch, off at first', r.desktop);
  check(r.before.files.length === 1 && !r.before.files[0].green && !r.before.runs.length, 'Off: exported as it is');
  check(r.repeat, 'Two exports of the same edit are identical, so the comparisons below mean something');
  check(r.old, 'An older edit exports exactly as before');
  check(r.on.button && r.on.strength && r.on.text === 'Denoise now' && !r.on.off && r.on.saved && !r.on.ran && r.on.same, 'Switching on runs nothing yet and is saved with the photo', r.on);
  check(r.now.runs.length === 1 && r.now.runs[0].w === r.now.size[0] && r.now.runs[0].h === r.now.size[1] && r.now.runs[0].strength === 70 && r.now.shown && r.now.current && r.now.text === 'Denoised ✓', 'Denoise now shows the result at full size', r.now);
  check(!r.reuse.runs.length && r.reuse.files[0].green, 'Exporting then reuses it');
  check(r.strength.back && r.strength.text === 'Denoise now', 'A new strength goes back to the original first', r.strength);
  check(r.exported.runs.length === 1 && r.exported.runs[0].strength === 40 && r.exported.files[0].green && r.kept, 'Export runs it when it has not run');
  check(r.offAgain.back && !r.offAgain.button && r.offAgain.same, 'Switching off gives the original back', r.offAgain);
  check(r.undo === true && r.redo === false, 'Undo and redo follow the switch', [r.undo, r.redo]);
  check(r.batch.files.map(f => f.green).join() === 'true,false,false' && r.batch.runs.length === 1 && r.batch.runs[0].strength === 55 && r.batchOpen, 'A Library batch uses each photo\'s own setting', r.batch);
  check(JSON.stringify(r.failed.map(f => f[1])) === '[false]', 'If it fails the photo is still exported', r.failed);
  check(r.cancel === 0 && r.cancelled >= 1, 'Cancel stops the export', [r.cancel, r.cancelled]);
  check(r.dropped, 'A result that no longer fits is dropped');
} finally { await browser.close(); server.close(); }
if (fails.length) { console.log('FAILED', fails.length); process.exit(1); }
console.log('ALL PASS');
