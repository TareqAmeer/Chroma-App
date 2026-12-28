// Exposure taken when a RAW is developed: the wide decode, the LUT with exposure baked in, and what is left for the shader.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { load } from './extract.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const a = load(['rec709Linear', 'rawWideInput', 'XYZ2PP', 'PP2SRGB', 'srgbG', 'dcpFit', 'bakeDcpLUT', 'hrByteForHeadroom', 'applyDcpLUT', 'parseDCP', 'EXP_RAW_CURVE', 'expToneTable', 'expToneUniforms', 'fxDevSplit'],
  { Uint8ClampedArray, Uint16Array, Uint8Array, DataView, TextDecoder });
const raw = fs.readFileSync(path.join(root, 'vendor/dcp/Panasonic DC-S9 Camera Standard.dcp'));
const dcp = a.parseDCP(raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.length)), fit = a.dcpFit(200, 'Panasonic DC-S9');
const luts = new Map(), lut = dev => { if (!luts.has(dev)) luts.set(dev, a.bakeDcpLUT(dcp, dev == null ? fit : { ...fit, dev }, 33)); return luts.get(dev); };
const wide = v => Uint16Array.from(v, x => Math.round(Math.sqrt(Math.min(1, x / 2)) * 65535));
const show = (px, dev) => { const o = a.applyDcpLUT(wide(px), px.length / 3, 1, lut(dev)); return Array.from({ length: px.length / 3 }, (_, i) => [...o.slice(i * 4, i * 4 + 3)]); };
const grey = (x, dev) => show([x, x, x], dev)[0];

test('the web decoder output is made linear with the exact inverse of the BT.709 curve', () => {
  for (const L of [0, 0.001, 0.01, 0.018, 0.05, 0.18, 0.5, 1]) {
    const v = L < 0.018 ? 4.5 * L : 1.099 * Math.pow(L, 0.45) - 0.099;
    assert.ok(Math.abs(a.rec709Linear(v) - L) < 2e-4, `${L} -> ${a.rec709Linear(v)}`);
  }
});

test('the wide decode keeps values above white and makes clipped areas neutral, not pink', () => {
  const wb = [2, 1, 1.6], S = 2, go = v => { const d = Uint16Array.from(v, x => Math.round(x / S * 65535)); a.rawWideInput(d, S, wb); return [...d].map(x => (x / 65535) ** 2 * 2); };
  const near = (g, w) => g.forEach((v, i) => assert.ok(Math.abs(v - w[i]) < 0.01, `${g} vs ${w}`));
  near(go([0.6, 0.9, 1.4]), [0.6, 0.9, 1.4]);                       // blue sky above white, nothing clipped
  const pink = go([1.7, 1, 1.5]); assert.ok(pink[1] > 1.55, `clipped green is rebuilt: ${pink}`);
  near(go([2, 1, 1.6]), [2, 2, 2]);                                 // all three at the limit
});

test('no exposure baked in gives the same picture as the ordinary develop, below white', () => {
  const px = [0.12, 0.14, 0.17, 0.2, 0.18, 0.15, 0.4, 0.5, 0.7], n = a.applyDcpLUT(Uint16Array.from(px, x => Math.round(x * 65535)), 3, 1, lut(null));
  show(px, 1e-9).forEach((p, i) => p.forEach((v, c) => assert.ok(Math.abs(v - n[i * 4 + c]) <= 6, `${p} vs ${[...n.slice(i * 4, i * 4 + 3)]}`)));
});

test('baked exposure: greys stay grey, brightness follows, and darkening brings back what was above white', () => {
  for (const dev of [-2, -1, 1]) for (const x of [0.05, 0.2, 0.5, 0.8]) { const g = grey(x, dev); assert.ok(Math.max(...g) - Math.min(...g) <= 6, `${dev} ${x}: ${g}`); }
  for (const x of [0.05, 0.2]) assert.ok(grey(x, 1)[1] > grey(x, 1e-9)[1] + 15 && grey(x, -1)[1] < grey(x, 1e-9)[1] - 10);
  assert.ok(Math.abs(grey(0.05, 1)[1] - grey(0.1, 1e-9)[1]) <= 3, 'one stop is one stop');
  const steps = [0.6, 0.9, 1.2, 1.45].map(x => grey(x, -2)[1]);
  assert.ok(steps.every((v, i) => !i || v > steps[i - 1] + 4), `still separate: ${steps}`);
  assert.equal(grey(1.6, -2)[1], 255, 'the brightest stays white');
});

test('the shader makes up exactly what is not in the pixels', () => {
  const A = { enabled: true, exposure: -2, expModel: 2, expDev: -2 };
  let u = a.expToneUniforms(A, -2); assert.deepEqual([u.adjExp, u.adjExpMode, u.preExpMode], [0, 0, 0], 'all of it is baked in');
  u = a.expToneUniforms(A, 0); assert.deepEqual([u.adjExpMode, u.preExpMode], [0, 1], 'not developed yet: before the look');
  u = a.expToneUniforms({ ...A, exposure: -1.5 }, -2); assert.deepEqual([u.adjExp, u.adjExpMode, u.preExpMode], [0.5, 1, 0], 'moved by hand afterwards');
  u = a.expToneUniforms({ ...A, enabled: false }, -2); assert.equal(u.preExpMode, 1, 'edits off: taken out again');
  u = a.expToneUniforms({ enabled: true, exposure: 1.2, expModel: 0 }, 0); assert.deepEqual([u.adjExp, u.adjExpMode, u.preExpMode], [1.2, 0, 0], 'older edits: untouched');
});
