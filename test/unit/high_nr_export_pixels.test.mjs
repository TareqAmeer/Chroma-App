// A Library export decodes into its own canvas and leaves the bytes on it (_rgbaSrc) for FXR.setImage, which prefers them to the canvas.
// High noise reduction then replaces the picture: those older bytes must go, or the export silently renders the Fast decode instead.
import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { readFileSync } from 'node:fs';

const native = readFileSync(new URL('../../desktop/desktop-native.js', import.meta.url), 'utf8');
const body = native.slice(native.indexOf('  window.chromasmithDenoiseHigh = '), native.indexOf('  // Export JPEG encode in Rust'));
const FAST = 60, HIGH = 200;

function setup() {
  const requests = [];
  const canvas = { width: 0, height: 0, px: null, getContext: () => ({ putImageData(d) { canvas.px = d.data; } }) };
  const ctx = vm.createContext({
    window: { __TAURI__: {} }, console, Uint8Array, Uint16Array, Uint32Array, Uint8ClampedArray, Float32Array, Date, Math,
    ImageData: class { constructor(data, width, height) { Object.assign(this, { data, width, height }); } },
    rawProfile: () => 'Standard', fxDevHigh: (it, ev) => ev || 0,
    resolveRawLut: async (id, profile, src, dev) => ({ mode: 'lut', lutKey: 'k', dev }),
    framedInvoke: async (cmd, req) => {
      requests.push({ cmd, ...req });
      const b = new ArrayBuffer(24 + 8); new Uint32Array(b, 0, 6).set([2, 1, 100, 1, 0, 0]);
      new Uint8Array(b, 24).fill(cmd === 'denoise_raw_high' ? HIGH : FAST); return b;
    },
  });
  vm.runInContext(body, ctx);
  const it = { img: canvas, exif: {}, rawFile: { __csSourcePath: '/a.rw2', arrayBuffer: async () => new ArrayBuffer(4) } };
  // What FXR.setImage uploads.
  const uploaded = () => (canvas._rgbaSrc ? canvas._rgbaSrc.data : canvas.px)[0];
  return { w: ctx.window, it, canvas, uploaded, requests };
}

for (const dev of [0, 0.5]) test(`the renderer gets High's pixels, develop exposure ${dev}`, async () => {
  const { w, it, canvas, uploaded, requests } = setup();
  if (dev) canvas._devEv = dev;
  await w.chromasmithApplyFullCleanup(it, '/a.rw2', { uploadSrc: true });
  assert.equal(uploaded(), FAST);
  await w.chromasmithDenoiseHigh(it, null, null, { devEv: dev });
  assert.equal(uploaded(), HIGH);
  assert.equal(canvas._devEv || 0, dev, 'and knows how much exposure is in them');
  assert.equal(requests.at(-1).wide, !!dev);
});

test('a cleanup decode without the upload shortcut drops older bytes too', async () => {
  const { w, it, canvas, uploaded } = setup();
  canvas._rgbaSrc = { data: new Uint8Array(8).fill(1), w: 2, h: 1 };
  await w.chromasmithApplyFullCleanup(it, '/a.rw2', {});
  assert.equal(uploaded(), FAST);
});
