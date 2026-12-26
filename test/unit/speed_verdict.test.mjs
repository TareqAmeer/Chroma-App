import test from 'node:test';
import assert from 'node:assert/strict';
import { best, compare, parseSpeed, verdict } from '../speed_verdict.mjs';

const ms = (value, limit = 1200) => ({ zoom: { name: 'zoom', value, limit, better: 'lower' } });
const frames = (value, limit = 20) => ({ frames: { name: 'frames', value, limit, better: 'higher' } });

test('a slow machine passes when the previous version is as slow', () => {
  assert.equal(verdict(ms(1387), ms(1350))[0].ok, true);
  assert.equal(verdict(frames(18), frames(17))[0].ok, true);
});
test('a real slowdown still fails', () => {
  assert.equal(verdict(ms(1387), ms(900))[0].ok, false);
  assert.equal(verdict(frames(12), frames(35))[0].ok, false);
});
test('nothing to compare with fails', () => assert.equal(verdict(ms(1387), {})[0].ok, false));
test('within the limit needs no comparison', () => assert.deepEqual(verdict(ms(1000), ms(100)), []));
test('the best of several runs counts', () => {
  assert.equal(best([ms(1387), ms(1100)]).zoom.value, 1100);
  assert.equal(best([frames(12), frames(30)]).frames.value, 30);
});
test('one unlucky timing is measured again before it counts as slower', () => {
  // Measured on GitHub's Macs 2026-12-26 for a change that does not touch this code: 146 and 126 against 68.
  let asked = 0;
  const r = compare([ms(146, 100), ms(126, 100)], [ms(68, 100), ms(90, 100)], () => { asked++; return { now: ms(asked === 2 ? 72 : 130, 100), before: ms(95, 100) }; }, 4);
  assert.equal(r.rows.every((x) => x.ok), true);
  assert.equal(asked, 2);
});
test('a real slowdown fails however often it is measured', () => {
  let asked = 0;
  const r = compare([ms(1800), ms(1700)], [ms(1210), ms(1250)], () => { asked++; return { now: ms(1650), before: ms(1220) }; }, 4);
  assert.equal(r.rows[0].ok, false);
  assert.equal(asked, 4);
});
test('no extra runs when nothing looks slower', () => {
  compare([ms(1387)], [ms(1350)], () => assert.fail('measured again'), 4);
});
test('reads the lines a speed test prints', () => {
  assert.deepEqual(parseSpeed('x\nSPEED {"name":"zoom","value":1,"limit":2,"better":"lower"}\ny'), { zoom: { name: 'zoom', value: 1, limit: 2, better: 'lower' } });
});
