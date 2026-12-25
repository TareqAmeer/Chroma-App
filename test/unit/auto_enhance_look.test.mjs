// Look-aware Auto-enhance: fitting the sliders to the photo as seen through its look. Run: node --test test/unit/
import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './extract.mjs';

const ae = load(['autoEnhanceRules', 'autoEnhanceFeatures', 'AUTO_FEATURE_NAMES', 'AUTO_MODEL', 'autoEnhanceParams',
  'autoToneRender', 'autoToneStats', 'autoFitLook', 'autoLiftFaces'], { Uint8ClampedArray, Uint32Array });
const W = 100, H = 80, N = W * H;
const img = f => { const d = new Uint8ClampedArray(N * 4); for (let i = 0; i < N; i++) d.set([...f(i % W, (i / W) | 0), 255], i * 4); return d; };
const map = (d, f) => { const o = Uint8ClampedArray.from(d); for (let i = 0; i < d.length; i += 4) [o[i], o[i + 1], o[i + 2]] = f(d[i], d[i + 1], d[i + 2]); return o; };
const zero = { exp: 0, con: 0, hi: 0, sh: 0, wh: 0, bl: 0, temp: 0, tint: 0, vib: 0 };
const photo = img((x, y) => [40 + x * 1.6, 50 + x * 1.4, 70 + y * 1.5]);
const key = (d, P) => ae.autoToneStats(ae.autoToneRender(d, P)).key;

test('all sliders at zero leave the pixels unchanged', () => {
  const o = ae.autoToneRender(photo, zero);
  for (let i = 0; i < photo.length; i++) assert.ok(Math.abs(o[i] - photo[i]) <= 1, `byte ${i}: ${photo[i]} -> ${o[i]}`);
});

test('a neutral look keeps the plain Auto exposure, highlights and vibrance', () => {
  const P = ae.autoEnhanceParams(photo), Q = ae.autoFitLook(photo, photo, P);
  assert.ok(Math.abs(Q.exp - P.exp) <= 1); assert.equal(Q.hi, P.hi); assert.ok(P.vib - Q.vib <= 2);
});

test('a darkening look gets more exposure, a brightening look gets less, both nearer the plain result', () => {
  const P = ae.autoEnhanceParams(photo), ref = key(photo, P);
  const dark = map(photo, (...c) => c.map(v => v * 0.7)), light = map(photo, (...c) => c.map(v => 255 * (v / 255) ** 0.75));
  for (const [g, sign] of [[dark, 1], [light, -1]]) {
    const Q = ae.autoFitLook(photo, g, P);
    assert.equal(Math.sign(Q.exp - P.exp), sign);
    assert.ok(Math.abs(key(g, Q) - ref) < Math.abs(key(g, P) - ref));
    assert.ok(Math.abs(Q.exp - P.exp) <= 20);
  }
});

test('contrast, blacks, whites and white balance never change, so the look keeps its character', () => {
  const P = ae.autoEnhanceParams(photo), Q = ae.autoFitLook(photo, map(photo, r => [r * 0.6, r * 0.6, r * 0.6]), P);
  for (const k of ['con', 'bl', 'wh', 'temp', 'tint', 'sh']) assert.equal(Q[k], P[k], k);
});

test('a saturated look cuts added vibrance but never below zero', () => {
  const P = { ...zero, vib: 20 }, sat = map(photo, (r, g, b) => { const l = 0.2126 * r + 0.7152 * g + 0.0722 * b; return [r, g, b].map(v => l + (v - l) * 2); });
  const Q = ae.autoFitLook(photo, sat, P);
  assert.ok(Q.vib < 20 && Q.vib >= 0);
});

test('the print profile is part of what is measured', () => {
  const P = ae.autoEnhanceParams(photo), Q = ae.autoFitLook(photo, photo, P, d => map(d, (...c) => c.map(v => v * 0.7)));
  assert.ok(Q.exp > P.exp);
});

test('faces: only a face darker than its scene is lifted', () => {
  const box = [{ x0: 0.4, y0: 0.4, x1: 0.6, y1: 0.8 }], inBox = (x, y) => x >= 40 && x < 60 && y >= 32 && y < 64;
  const scene = (face, bg) => img((x, y) => inBox(x, y) ? [face, face * 0.8, face * 0.65] : [bg, bg, bg]);
  const face = (d, P) => ae.autoToneStats(ae.autoToneRender(d, P), p => inBox(p % W, (p / W) | 0)).p75;
  const back = scene(60, 190), Q = ae.autoLiftFaces(back, W, H, zero, box);
  assert.ok(Q.sh > 0 && face(back, Q) > face(back, zero) + 8);
  assert.ok(Q.exp <= 8 && Q.sh <= 40);
  assert.deepEqual(ae.autoLiftFaces(scene(60, 40), W, H, zero, box), zero, 'dark skin in an evenly lit or darker scene stays');
  assert.deepEqual(ae.autoLiftFaces(scene(200, 220), W, H, zero, box), zero, 'bright face stays');
  assert.deepEqual(ae.autoLiftFaces(back, W, H, zero, []), zero, 'no faces, no change');
});
