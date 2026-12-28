// CHR-259: Point Colour selection weight — legacy records unchanged, on/off, lightness band.
import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './extract.mjs';

const pc = load(['pcWeight']);
const pt = { h: 0.0, s: 0.6, range: 35, smoothness: 50 };

test('a record without lightness fields selects the same with or without the value argument', () => {
  for (const v of [0, 0.2, 0.5, 0.9, 1]) assert.equal(pc.pcWeight(0.0, 0.6, pt, v), pc.pcWeight(0.0, 0.6, pt));
  assert.ok(pc.pcWeight(0.0, 0.6, pt) > 0.9);
});

test('a switched-off range selects nothing', () => {
  assert.equal(pc.pcWeight(0.0, 0.6, { ...pt, enabled: false }, 0.5), 0);
  assert.ok(pc.pcWeight(0.0, 0.6, { ...pt, enabled: true }, 0.5) > 0.9);
});

test('the lightness band keeps the inside and drops the far outside', () => {
  const band = { ...pt, lumLo: 40, lumHi: 70 };
  assert.ok(pc.pcWeight(0.0, 0.6, band, 0.55) > 0.9, 'inside');
  assert.equal(pc.pcWeight(0.0, 0.6, band, 0.1), 0, 'far below');
  assert.equal(pc.pcWeight(0.0, 0.6, band, 0.95), 0, 'far above');
  const edge = pc.pcWeight(0.0, 0.6, band, 0.39);
  assert.ok(edge > 0 && edge < pc.pcWeight(0.0, 0.6, band, 0.55), 'soft just outside the lower edge');
});

test('a range name is a label only: blank falls back to "Point N", and the selection ignores it', () => {
  const named = load(['pcName']);
  assert.equal(named.pcName({ name: '  Sky  ' }, 0), 'Sky');
  assert.equal(named.pcName({ name: '   ' }, 2), 'Point 3');
  assert.equal(named.pcName({}, 0), 'Point 1');
  assert.equal(pc.pcWeight(0.0, 0.6, { ...pt, name: 'Sky' }, 0.5), pc.pcWeight(0.0, 0.6, pt, 0.5));
});

// Variance: negative evens out the selected colours, positive spreads them; absent or 0 changes nothing.
const va = load(['r2hsv', 'hsv2r', 'pcWeight', 'applyPointColors']);
const hueGap = (rgb, h0) => { let d = va.r2hsv(...rgb)[0] - h0; d -= Math.round(d); return d; };
const luma = c => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
const skin = { h: 0.06, s: 0.45, range: 35, smoothness: 50 };

test('variance 0 or absent leaves every colour exactly as it was', () => {
  for (let i = 0; i <= 8; i++) for (let j = 0; j <= 8; j++) for (let k = 0; k <= 8; k++) {
    const c = [i / 8, j / 8, k / 8], p = { ...skin, hue: 20, sat: -30, lum: 10 };
    assert.deepEqual([...va.applyPointColors(...c, [{ ...p, variance: 0 }])], [...va.applyPointColors(...c, [p])]);
  }
});

test('negative variance pulls nearby hues in, positive pushes them out, and luma holds', () => {
  for (const h of [0.03, 0.045, 0.08, 0.1]) {
    const c = va.hsv2r(h, 0.5, 0.6), was = Math.abs(hueGap(c, skin.h));
    const even = va.applyPointColors(...c, [{ ...skin, variance: -100 }]);
    const wide = va.applyPointColors(...c, [{ ...skin, variance: 100 }]);
    assert.ok(Math.abs(hueGap(even, skin.h)) < was * 0.6, 'more even at ' + h);
    assert.ok(Math.abs(hueGap(wide, skin.h)) > was * 1.1, 'more varied at ' + h);
    assert.ok(Math.abs(luma(even) - luma(c)) < 1e-6 && Math.abs(luma(wide) - luma(c)) < 1e-6, 'luma at ' + h);
  }
  const blue = va.hsv2r(0.6, 0.5, 0.6);
  va.applyPointColors(...blue, [{ ...skin, variance: -100 }]).forEach((v, i) => assert.ok(Math.abs(v - blue[i]) < 1e-9, 'blue is left alone'));
});

test('variance never swaps the order of neighbouring hues, across the red wrap too', () => {
  for (const h0 of [0.06, 0.99]) for (const variance of [-100, -50, 50, 100]) {
    let last = -1;
    for (let d = -0.1; d <= 0.1; d += 0.002) {
      const g = hueGap(va.applyPointColors(...va.hsv2r((h0 + d + 1) % 1, 0.45, 0.6), [{ ...skin, h: h0, variance }]), h0);
      assert.ok(g >= last - 1e-9, `h0 ${h0} variance ${variance} at ${d}`); last = g;
    }
  }
});
