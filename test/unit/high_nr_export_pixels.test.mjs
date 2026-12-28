// A Library export decodes into its own canvas and leaves the bytes on it (_rgbaSrc) for FXR.setImage, which prefers them to the canvas.
// High noise reduction then replaces the picture: those older bytes must go, or the export silently renders the Fast decode instead.
import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { readFileSync } from 'node:fs';
import { load } from './extract.mjs';

const dv = load(['fxDevPack', 'fxDevSplit', 'fxDevArea', 'fxDevOf', 'fxDrcLeft']);

const native = readFileSync(new URL('../../desktop/desktop-native.js', import.meta.url), 'utf8');
const body = native.match(/^ {2}const shownMode = .*$/m)[0] + '\n' + native.slice(native.indexOf('  window.chromasmithDenoiseHigh = '), native.indexOf('  // Export JPEG encode in Rust'));
const FAST = 60, HIGH = 200;

function setup() {
  const requests = [];
  const canvas = { width: 0, height: 0, px: null, getContext: () => ({ putImageData(d) { canvas.px = d.data; } }) };
  const ctx = vm.createContext({
    window: { __TAURI__: {} }, console, Uint8Array, Uint16Array, Uint32Array, Uint8ClampedArray, Float32Array, Date, Math,
    ImageData: class { constructor(data, width, height) { Object.assign(this, { data, width, height }); } },
    rawProfile: () => 'Standard', fxDevHigh: (it, ev) => ev || 0, fxDevArea: dv.fxDevArea,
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

for (const dev of [0, 0.5, dv.fxDevPack(0.75, 49, 5)]) test(`the renderer gets High's pixels, develop exposure ${dev}`, async () => {
  const { w, it, canvas, uploaded, requests } = setup();
  if (dev) canvas._devEv = dev;
  await w.chromasmithApplyFullCleanup(it, '/a.rw2', { uploadSrc: true });
  assert.equal(uploaded(), FAST);
  await w.chromasmithDenoiseHigh(it, null, null, { devEv: dev });
  assert.equal(uploaded(), HIGH);
  assert.equal(canvas._devEv || 0, dev, 'and knows how much exposure is in them');
  for (const q of requests) { assert.equal(!!q.wide, !!dev); assert.deepEqual(q.area ? [...q.area] : null, dev > 1 ? [0.49, 0.05, 0.75] : null, 'both decodes lift the same areas'); }
});

test('a cleanup decode without the upload shortcut drops older bytes too', async () => {
  const { w, it, canvas, uploaded } = setup();
  canvas._rgbaSrc = { data: new Uint8Array(8).fill(1), w: 2, h: 1 };
  await w.chromasmithApplyFullCleanup(it, '/a.rw2', {});
  assert.equal(uploaded(), FAST);
});

test('the develop state keeps Exposure and the area lift apart; the shader does only what is missing', () => {
  for (const [ev, sh, hl] of [[0, 0, 0], [0.75, 49, 5], [-2.35, 0, 20], [-0.05, 100, 100], [1, 0, 0], [0, 7, 0]]) assert.deepEqual({ ...dv.fxDevSplit(dv.fxDevPack(ev, sh, hl)) }, { ev, sh, hl });
  assert.equal(dv.fxDevOf({ 'exp-dev': '15', 'drc-model': '2', 'drc-sh': '60' }), 0.75, 'other maps stay in the shader');
  assert.equal(dv.fxDevOf(undefined), 0);
  const A = { enabled: true, drc: { shadows: 0.5, highlights: 0, model: 3 } }, left = (a, d) => ({ ...dv.fxDrcLeft(a, d) });
  assert.deepEqual(left(A, 0), { model: 3, sh: 0.5, hl: 0 }, 'not developed yet');
  assert.deepEqual(left(A, dv.fxDevPack(0.75, 50, 0)), { model: 3, sh: 0, hl: 0 }, 'all in the pixels');
  assert.deepEqual(left({ ...A, enabled: false }, dv.fxDevPack(0, 50, 0)), { model: 3, sh: -1, hl: 0 }, 'edits off: taken out again');
  assert.deepEqual(left({ enabled: true, drc: { shadows: 0.6, highlights: 0.1, model: 2 } }, 0.75), { model: 2, sh: 0.6, hl: 0.1 });
});
