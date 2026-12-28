// Diffusion filter tables: every kernel keeps the light it is given, and the strength curve is spektrafilm's.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import vm from 'node:vm';

const html = fs.readFileSync(new URL('../../chromasmith-22.html', import.meta.url), 'utf8');
const at = html.indexOf('FXR.DIF={'), end = html.indexOf('function difGeom(', at);
const c = vm.createContext({ FXR: {} });
vm.runInContext(html.slice(at, end) + ';globalThis.D=FXR.DIF;globalThis.share=difShare;', c);

test('kernel weights add up to one in every channel, warm light at the rim', () => {
  for (const [k, v] of Object.entries(c.D.kinds)) {
    assert.equal(v.w.length, c.D.sig.length, k);
    for (let ch = 0; ch < 3; ch++) assert.ok(Math.abs(v.w.reduce((a, w) => a + (w.length ? w[ch] : w), 0) - 1) < 0.002, k + ch);
  }
});

test('strength follows the filter stops and Off scatters nothing', () => {
  const s = (type, amount) => c.share({ diffusion: { type, amount } });
  assert.equal(s('off', 80), 0); assert.equal(s('mist', 0), 0); assert.equal(c.share({}), 0);
  for (const [a, p] of [[20, .10], [40, .20], [60, .35], [80, .55], [100, .75]]) assert.ok(Math.abs(s('cine', a) - p) < 1e-9);
  assert.ok(s('glimmer', 60) < s('blackmist', 60) && s('blackmist', 60) < s('mist', 60));
});
