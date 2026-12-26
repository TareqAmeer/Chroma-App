import test from 'node:test';
import assert from 'node:assert/strict';
import { runCaptured, verdict } from '../known_findings.mjs';

const run = (out, known, status = 1) => verdict({ status, out, known });
test('known findings pass, a new one fails', () => {
  assert.equal(run('1 finding\n\n  [bar] a\n', ['[bar] a']).ok, true);
  const v = run('  [bar] a\n  [bar] b\n', ['[bar] a']);
  assert.equal(v.ok, false); assert.deepEqual(v.added, ['[bar] b']);
});
test('a second copy of a known finding is new', () => {
  assert.deepEqual(run('  [bar] a\n  [bar] a\n', ['[bar] a']).added, ['[bar] a']);
});
test('a check that fails without findings is a crash, never a pass', () => {
  const v = run('TypeError: boom\n    at x.mjs:1', ['[bar] a']);
  assert.equal(v.ok, false); assert.equal(v.crashed, true);
});
test('fixed findings are listed and do not fail', () => {
  const v = run('clean\n', ['[bar] a'], 0);
  assert.equal(v.ok, true); assert.deepEqual(v.gone, ['[bar] a']);
});
test('output larger than a pipe buffer survives process.exit()', () => {
  const { r, out } = runCaptured(['node', '-e', "for (let i = 0; i < 20000; i++) console.log('  [bar] finding ' + i); process.exit(1)"]);
  assert.equal(r.status, 1); assert.equal(out.trimEnd().split('\n').length, 20000);
});
