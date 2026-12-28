// Look-aware Auto-enhance: fitting the sliders to the photo as seen through its look. Run: node --test test/unit/
import test from 'node:test';
import assert from 'node:assert/strict';
import { load } from './extract.mjs';

const ae = load(['autoEnhanceRules', 'autoEnhanceFeatures', 'AUTO_FEATURE_NAMES', 'AUTO_MODEL', 'autoEnhanceParams',
  'EXP_RAW_CURVE','expToneTable','expToneApply','autoDevPx', 'autoToneRender', 'autoToneStats', 'autoLocalTone', 'drcSceneTables', 'drcSceneLight', 'rawAreaMap', 'drcSceneTone', '_drcScene', 'drcBoxMean', 'drcGuided', 'drcRetinexBase', 'drcBuildMap', 'autoLikeLightroom', 'autoFacesIn', 'AUTO_HL', 'autoKeepContrast', 'autoFitLook', 'autoFaceStats', 'autoFaceLit', 'autoLiftFaces', 'autoSmartPlan', 'autoCoverAt', 'autoBlownFn'], { Uint8ClampedArray, Uint32Array, Float32Array });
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

// The old Auto turned clouds grey and skin shiny: Highlights -40 with Shadows +36 squash everything between them.
test('Auto never flattens a photo: neighbouring tones stay as far apart as they were', () => {
  const scenes = {
    clouds: img((x, y) => { const v = y < 60 ? 155 + 40 * Math.sin(x / 5) : 60 + 50 * Math.sin(x / 7); return [v, v, v]; }),
    dim: img((x, y) => { const v = 60 + 45 * Math.sin(x / 6 + y / 9); return [v, v * 0.95, v * 0.9]; }),
  };
  const detail = d => { let t = 0; for (let i = 0; i < d.length - 4; i += 4) if ((i / 4) % W < W - 1) t += Math.abs(d[i + 1] - d[i + 5]); return t; };
  for (const [name, d] of Object.entries(scenes)) {
    const model = ae.autoEnhanceParams(d), own = detail(d);
    for (const local of [true, false]) {
    const Q = ae.autoKeepContrast(d, W, H, model, local), out = ae.autoToneRender(ae.autoLocalTone(d, W, H, Q), Q);
    assert.ok(detail(out) >= own * 0.98, `${name} ${local}: ${JSON.stringify(Q)}`);
    assert.equal(Q.temp, 0); assert.equal(Q.tint, 0);
    if (!local) assert.ok(!Q['drc-sh'] && !Q['drc-hl'], 'video has no area map');
    }
    if (name === 'clouds') assert.ok(detail(ae.autoToneRender(d, { ...model, hi: -40, sh: 36, wh: 17, bl: -8 })) < own * 0.9, 'the check sees the flattening it is for');
  }
});

// Lightroom's Auto on Tareq's photos: dark photos go up by up to a stop, well-exposed ones barely move, washed-out ones come down.
test('Auto picks brightness like Lightroom does, inside safe limits', () => {
  const ramp = (lo, hi) => img(x => { const v = lo + (hi - lo) * x / (W - 1); return [v, v * 0.97, v * 0.93]; });
  const exp = d => ae.autoKeepContrast(d, W, H, ae.autoEnhanceParams(d)).exp;
  const dusk = exp(ramp(5, 130)), normal = exp(ramp(10, 235)), washed = exp(ramp(150, 253));
  assert.ok(dusk >= 8 && dusk <= 32, `dusk ${dusk}`); // 20 = one stop; two stops is the most any photo gets
  assert.ok(Math.abs(normal) <= 5, `normal ${normal}`); assert.ok(washed <= -6 && washed >= -40, `washed out ${washed}`);
});

// Tareq preferred Lightroom's beach photo to an Auto that only darkened it: clipped white went grey and colours faded.
test('a washed-out photo gets deeper tones and colour while white stays near white', () => {
  const beach = img((x, y) => y < 30 ? [255, 255, 255] : [235 - (y - 30) * 0.6, 222 - (y - 30) * 0.9, 205 - (y - 30) * 1.2]);
  const Q = ae.autoKeepContrast(beach, W, H, ae.autoEnhanceParams(beach)), out = ae.autoToneRender(ae.autoLocalTone(beach, W, H, Q), Q), at = (d, y) => d.slice(y * W * 4, y * W * 4 + 3);
  const sat = c => Math.max(...c) - Math.min(...c);
  assert.ok(at(out, 5)[1] >= 235, `white ${at(out, 5)}`); assert.ok(at(out, 70)[1] < at(beach, 70)[1] - 10); assert.ok(sat(at(out, 70)) > sat(at(beach, 70)), JSON.stringify(Q));
});

test('a lit subject in a dark scene does not burn out', () => {
  const stage = img((x, y) => { const v = x > 35 && x < 65 && y > 20 ? 190 + 25 * Math.sin(x / 2) : 6; return [v, v, v]; });
  const white = d => { let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] >= 235) n++; return n / N; };
  const Q = ae.autoKeepContrast(stage, W, H, ae.autoEnhanceParams(stage));
  assert.ok(Q.exp > 0); assert.ok(white(ae.autoToneRender(ae.autoLocalTone(stage, W, H, Q), Q)) <= white(stage) + 0.025, JSON.stringify(Q));
});

// The map follows strong shapes, so contrast inside a dark area may drop slightly, but not by more than 15%.
test('Auto lifts a dark area without greying the fine texture inside it', () => {
  const d = img((x, y) => { const v = y < 40 ? 200 : 40 + 5 * Math.sin(x / 3); return [v, v, v]; });
  const lit = ae.autoLocalTone(d, W, H, { 'drc-sh': 40, 'drc-hl': 0 });
  const row = (p, y) => { const v = []; for (let x = 0; x < W; x++) v.push(p[(y * W + x) * 4]); return [v.reduce((a, b) => a + b) / W, Math.max(...v) - Math.min(...v)]; };
  const [m0, r0] = row(d, 65), [m1, r1] = row(lit, 65);
  assert.ok(m1 > m0 + 8, `lifted ${m0} -> ${m1}`); assert.ok(r1 >= r0 * 0.85, `texture ${r0} -> ${r1}`);
  assert.equal(ae.autoLocalTone(d, W, H, zero), d, 'off means untouched');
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

test('RAW: a backlit face is opened with exposure; the older area map (it flattens faces) gets no more Shadows, the wide one lifts deep shade', () => {
  const box = [{ x0: 0.4, y0: 0.4, x1: 0.6, y1: 0.8 }], inBox = (x, y) => x >= 40 && x < 60 && y >= 32 && y < 64;
  const back = img((x, y) => inBox(x, y) ? [40, 32, 26] : [190, 190, 190]), P = { ...zero, 'exp-dev': 0, 'exp-model': 2, 'drc-sh': 20 };
  const grade = q => ae.autoLocalTone(ae.expToneApply(back, q['exp-dev'] / 20, 2), W, H, q), Q = ae.autoLiftFaces(grade(P), W, H, P, box, null, grade);
  assert.equal(Q['drc-sh'], P['drc-sh']);
  assert.ok(Q.exp > P.exp && Q.exp === Q['exp-dev'] && Q.exp <= 7 && Q.sh <= 24);
  const P2 = { ...P, 'drc-model': 2 }, R = ae.autoLiftFaces(grade(P2), W, H, P2, box, null, grade), p75 = q => ae.autoToneStats(ae.autoToneRender(grade(q), q), p => inBox(p % W, (p / W) | 0)).p75;
  assert.ok(R['drc-sh'] > P2['drc-sh'] && R['drc-sh'] <= 80 && p75(R) > p75({ ...Q, 'drc-model': 2 }), JSON.stringify(R));
  assert.ok(R['drc-model'] === 3 && R.bl < P.bl && R.con > P.con && R.vib <= P.vib && R['nr-col'] === 90, 'the lift on the RAW data: a little more contrast, no extra Vibrance');
  const dim = img((x, y) => inBox(x, y) ? [14, 11, 9] : [190, 190, 190]), g3 = q => ae.autoLocalTone(ae.expToneApply(dim, q['exp-dev'] / 20, 2), W, H, q), D = ae.autoLiftFaces(g3(P2), W, H, P2, box, null, g3);
  assert.ok(D['drc-model'] === 2 && D.con === P.con && D['drc-sh'] <= 80, 'the darkest faces get the gentler lift (noise): ' + JSON.stringify(D));
  const mild = img((x, y) => inBox(x, y) ? [75, 60, 50] : [85, 85, 85]), g2 = () => mild;
  assert.deepEqual(ae.autoLiftFaces(mild, W, H, P, box, null, g2), P, 'a face in the same shade as its scene stays');
});

test('RAW: noise, an already lit face and unclipped bright scenes hold Auto back', () => {
  const box = [{ x0: 0.4, y0: 0.2, x1: 0.7, y1: 0.8 }], inBox = (x, y) => x >= 40 && x < 70 && y >= 16 && y < 64;
  const auto = (d, iso, b) => ae.autoKeepContrast(d, W, H, {}, true, 2, iso, b);
  const flash = img((x, y) => inBox(x, y) ? [170, 135, 115] : [30 + x % 20, 30 + x % 20, 30]), free = auto(flash, 100, []), lit = auto(flash, 100, box);
  assert.ok(lit.exp < free.exp && lit['drc-sh'] < free['drc-sh'] && lit.bl < free.bl, 'lit subject');
  const night = img((x, y) => { const v = y < 20 ? 200 : 25 + (x * 7 + y * 3) % 30; return [v, v, v]; }), low = auto(night, 400, []), high = auto(night, 51200, []);
  assert.ok(high['drc-sh'] < low['drc-sh'] && high.exp <= low.exp + 5, 'high ISO: area Shadows held back, little extra exposure');
  const pastel = white => img((x, y) => y < 45 ? (white && y < 15 ? [255, 255, 255] : [215, 225, 238]) : [150, 165, 190]);
  assert.ok(auto(pastel(false), 100, []).exp > auto(pastel(true), 100, []).exp, 'a pastel scene is darkened less than a clipped one');
});

test('RAW: a dark scene under a bright sky is brightened while Highlights hold the sky; muted photos get more colour', () => {
  const auto = (d, iso = 100) => ae.autoKeepContrast(d, W, H, {}, true, 2, iso, []), sky = (y, a, b) => y < 28 ? a : b;
  const meadow = auto(img((x, y) => sky(y, [205, 208, 212], [38 + x % 12, 46 + x % 12, 30]))), even = auto(img((x, y) => sky(y, [140, 143, 147], [104 + x % 12, 112 + x % 12, 98])));
  assert.ok(meadow.hi <= -10, JSON.stringify(meadow)); assert.equal(even.hi, 0);
  assert.equal(auto(img((x, y) => sky(y, [205, 208, 212], [38 + x % 12, 46 + x % 12, 30])), 25600).hi, 0, 'not where it would only show noise');
  const vivid = auto(img((x, y) => sky(y, [20, 120, 235], [200, 140, 30])));
  assert.ok(even.vib > 14 && even.vib <= 26 && vivid.vib <= 14, `${even.vib} ${vivid.vib}`);
});

test('RAW: a large near-black part against a bright area is lifted; night lights, noise and a small dark part are not', () => {
  const auto = (d, iso = 100) => ae.autoKeepContrast(d, W, H, {}, true, 2, iso, []), v = (x, y) => 6 + (x * 7 + y * 3) % 10;
  const split = (from, light) => img((x, y) => y < from ? light : [v(x, y), v(x, y), v(x, y)]), day = [190, 205, 235];
  const dog = auto(split(45, day)), most = auto(split(28, day)), night = auto(split(8, [240, 240, 240])), small = auto(split(72, day)), noisy = auto(split(45, day), 51200);
  assert.equal(dog['drc-model'], 2);
  assert.ok(dog['drc-sh'] > small['drc-sh'] + 15 && dog['drc-sh'] <= 80, `${dog['drc-sh']} ${small['drc-sh']}`);
  assert.ok(dog['drc-model'] === 2 && most['drc-model'] === 3 && most.bl < dog.bl && most.sh === dog.sh && most['drc-hl'] > dog['drc-hl'], 'most of the photo: stronger map, deeper Blacks, no grey veil from Shadows');
  assert.ok(night['drc-sh'] < dog['drc-sh'] - 15 && noisy['drc-sh'] < dog['drc-sh'] - 15, `${night['drc-sh']} ${noisy['drc-sh']}`);
});

// Smart Auto: which areas get a mask, and with what.
const cover = f => { const m = new Uint8ClampedArray(N); for (let i = 0; i < N; i++) m[i] = f(i % W, (i / W) | 0) ? 255 : 0; return m; };
const top = (x, y) => y < 30, mid = (x, y) => x >= 40 && x < 60 && y >= 40 && y < 75;
const shot = (sky, subj, rest) => img((x, y) => top(x, y) ? sky : mid(x, y) ? subj : rest);
const plan = (d, s = cover(mid), k = cover(top)) => ae.autoSmartPlan(d, s, k, ae.autoBlownFn(d, d, zero));

test('RAW: a clipped sky over a black street is recovered on the RAW data; the same photo without one is not', () => {
  // a tenth sky, the rest nearly black
  const w = 60, h = 40, make = sky => { const d = new Uint8ClampedArray(w * h * 4); for (let i = 0; i < w * h; i++) { const y = i / w | 0, v = y < 4 ? sky : 3 + (i * 7) % 6; d.set([v, v, v, 255], i * 4); } return d; };
  const Q = ae.autoKeepContrast(make(250), w, h, null, true, 2);
  assert.equal(Q['drc-model'], 3); assert.ok(Q['drc-hl'] >= 45); assert.ok(Q.exp < 10); assert.equal(Q['exp-dev'], Q.exp);
  const noisy = ae.autoKeepContrast(make(250), w, h, null, true, 2, 51200);
  assert.ok(!(noisy['drc-hl'] >= 45));
  const flat = new Uint8ClampedArray(w * h * 4); for (let i = 0; i < w * h; i++) { const v = 70 + (i * 7) % 60; flat.set([v, v, v, 255], i * 4); }
  assert.ok(!(ae.autoKeepContrast(flat, w, h, null, true, 2)['drc-hl'] >= 45));
});
test('JPEG: a street at sunset keeps its sky instead of being brightened', () => {
  const w = 60, h = 40, d = new Uint8ClampedArray(w * h * 4); for (let i = 0; i < w * h; i++) { const y = i / w | 0, v = y < 6 ? 235 : 6 + (i * 7) % 12; d.set([v, v, v, 255], i * 4); }
  const Q = ae.autoKeepContrast(d, w, h, null); assert.ok(Q.hi <= -40); assert.ok(Q.exp <= 4);
});
test('Smart Auto lifts a shaded subject, by no more than one stop', () => {
  const p = plan(shot([90, 130, 190], [30, 25, 20], [150, 150, 140]));
  assert.ok(p.subject.exp > 0.3 && p.subject.exp + p.subject.sh <= 1.01);
});
test('Smart Auto leaves a well-lit subject and a dark subject in a dark scene alone', () => {
  assert.equal(plan(shot([90, 130, 190], [170, 140, 120], [150, 150, 140])).subject, undefined);
  assert.equal(plan(shot([40, 60, 90], [70, 55, 45], [40, 40, 40])).subject, undefined);
});
test('Smart Auto recovers a bright blue sky, calms a vivid one, enriches a pale one', () => {
  const s = c => plan(shot(c, [150, 130, 120], [150, 150, 140])).sky;
  assert.ok(s([190, 210, 235]).exp < 0 && s([190, 210, 235]).sat > 0);
  assert.ok(s([0, 140, 240]).sat < 0);
});
test('Smart Auto never darkens blown sky and never touches a sunset', () => {
  assert.equal(plan(shot([255, 255, 255], [150, 130, 120], [150, 150, 140])).sky, undefined);
  assert.equal(plan(shot([240, 150, 80], [150, 130, 120], [150, 150, 140])).sky, undefined);
});
test('sky that Auto itself pushed over the top counts as blown', () => {
  const d = shot([200, 210, 225], [30, 25, 20], [90, 90, 90]), P = { ...zero, exp: 30 }, o = ae.autoToneRender(d, P);
  const sky = ae.autoSmartPlan(o, cover(mid), cover(top), ae.autoBlownFn(d, d, P)).sky;
  assert.ok(!sky || sky.exp === 0);
});
test('Smart Auto dims the background only when it outshines the subject', () => {
  assert.ok(plan(shot([90, 130, 190], [120, 100, 90], [220, 220, 215])).background.exp < 0);
  assert.equal(plan(shot([90, 130, 190], [160, 150, 140], [120, 120, 120])).background, undefined);
});
test('Smart Auto with no subject and no sky plans nothing', () => assert.equal(Object.keys(ae.autoSmartPlan(photo, null, null)).length, 0));
test('coverage is averaged down, so thin areas survive', () => {
  const o = ae.autoCoverAt(new Uint8ClampedArray(64).map((_, i) => i % 8 === 0 ? 255 : 0), 8, 8, 2, 2);
  assert.deepEqual([...o], [64, 0, 64, 0]);
});

// Tareq chose "New edits only": an edit saved without an exposure model must keep the plain gain it was made with.
test('exposure models: old edits keep the plain gain, new ones keep white white', () => {
  for (const ev of [-3, -1, 1, 3]) for (const m of [undefined, 0]) assert.equal(ae.expToneTable(ev, m), null);
  assert.equal(ae.expToneTable(1, 1), null, 'brightening a JPEG is still the plain gain'); assert.equal(ae.expToneTable(0, 2), null);
  const px = v => Uint8ClampedArray.from([...v, 255]), go = (v, ev, m) => [...ae.expToneApply(px(v), ev, m)].slice(0, 3);
  for (const m of [1, 2]) for (const ev of [-5, -2, -0.5, ...(m === 2 ? [0.5, 2, 5] : [])]) {
    assert.ok(Math.min(...go([255, 255, 255], ev, m)) >= 254, `white ${ev} ${m} ${go([255, 255, 255], ev, m)}`); assert.deepEqual(go([0, 0, 0], ev, m), [0, 0, 0]);
    let last = -1; for (let v = 0; v < 256; v++) { const [r, g, b] = go([v, v, v], ev, m); assert.ok(Math.max(r, g, b) - Math.min(r, g, b) <= 1, 'grey stays grey'); assert.ok(g >= last, `rises ${ev} ${m} at ${v}`); last = g; if (v > 40 && v < 215) assert.ok(ev < 0 ? g < v : g > v, `${ev} ${m} ${v}->${g}`); }
  }
  assert.ok(go([150, 200, 235], -1, 1)[2] - go([150, 200, 235], -1, 1)[0] > 85, 'a pale sky gets its colour back');
  const old = ae.autoToneRender(px([128, 128, 128]), { ...zero, exp: 20 }); assert.ok(Math.abs(old[0] - 175) <= 1, `one stop ${old[0]}`);
});

test('area Shadows of map model 3 lift the light in front of the camera curve', () => {
  const near = (a, b, e, m) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) <= e, `${m}: ${a} vs ${b}`));
  for (const c of [[0.01, 0.01, 0.01], [0.3, 0.12, 0.05], [0.02, 0.1, 0.3], [0.9, 0.9, 0.9]]) near([...ae.drcSceneTone(...c, 1)], c, 0.004, 'no gain changes nothing');
  near([...ae.drcSceneTone(1, 1, 1, 1)], [1, 1, 1], 0.001, 'white stays');
  const deep = ae.drcSceneTone(0.004, 0.004, 0.004, 3)[0], mid = ae.drcSceneTone(0.2, 0.2, 0.2, 3)[0];
  assert.ok(deep > 0.004 * 3 && mid < 0.2 * 3, `the deepest tones open more than a plain gain, midtones less: ${deep} ${mid}`);
  let last = -1; for (let v = 0; v <= 1; v += 0.01) { const y = ae.drcSceneTone(v, v, v, 2)[0]; assert.ok(y >= last); last = y; }
});

test('a subject mask replaces the face lift only when it holds the faces', () => {
  const mask = (x0, y0, x1, y1) => { const px = new Uint8ClampedArray(100 * 100); for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) px[y * 100 + x] = 255; return { px, w: 100, h: 100 }; };
  const face = { x0: 0.4, y0: 0.1, x1: 0.6, y1: 0.4 }, other = { x0: 0.7, y0: 0.1, x1: 0.9, y1: 0.35 }, far = { x0: 0.05, y0: 0.1, x1: 0.09, y1: 0.16 };
  assert.equal(ae.autoFacesIn(mask(30, 5, 70, 100), [face]), true, 'the person is masked');
  assert.equal(ae.autoFacesIn(mask(30, 60, 70, 100), [face]), false, 'only the dog in front is masked');
  assert.equal(ae.autoFacesIn(mask(30, 5, 65, 100), [face, other]), false, 'one of two people is masked');
  assert.equal(ae.autoFacesIn(mask(30, 5, 70, 100), [face, far]), true, 'a small face far away does not count');
  assert.equal(ae.autoFacesIn(mask(30, 60, 70, 100), []), true, 'no faces, nothing to lift');
});
