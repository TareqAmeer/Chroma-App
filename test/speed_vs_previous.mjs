#!/usr/bin/env node
// Runs a speed test. If it only misses speed limits, decides whether the code or the machine is slow by timing the
// previous version on the same machine.
//   node test/speed_vs_previous.mjs perf_bench.mjs
// GitHub's Macs differ by a factor of two, so a fixed limit alone fails at random. Comparing two commits in one job is
// the method that works on such machines (https://labs.quansight.org/blog/github-actions-benchmarks). It applies only
// where SPEED_BASE names the previous commit (CI); anywhere else the fixed limits decide.
//
// The test prints `SPEED {"name","value","limit","better":"lower"|"higher"}` per timing and exits 0 (all fine), 2 (only
// speed limits missed) or anything else (a real failure, never excused here).
import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { compare, parseSpeed } from './speed_verdict.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const script = process.argv[2];
const base = process.env.SPEED_BASE;
const git = (...args) => spawnSync('git', args, { cwd: ROOT, encoding: 'utf8' });

function run(cwd, show) {
  const r = spawnSync(process.execPath, [`test/${script}`], { cwd, encoding: 'utf8', maxBuffer: 1 << 28 });
  if (show || ![0, 2].includes(r.status)) process.stdout.write(r.stdout + r.stderr);
  return { status: r.status, speed: parseSpeed(r.stdout) };
}

const first = run(ROOT, true);
if (first.status !== 2 || !base) process.exit(first.status === 0 ? 0 : 1);

console.log(`\nOver a speed limit. Timing the previous version (${base}) on this machine…`);
const dir = mkdtempSync(path.join(tmpdir(), 'speed-base-'));
let ok = false;
try {
  const added = git('worktree', 'add', '--detach', '--force', dir, base);
  if (added.status !== 0) throw new Error(added.stderr);
  symlinkSync(path.join(ROOT, 'node_modules'), path.join(dir, 'node_modules'), 'junction');
  rmSync(path.join(dir, 'test'), { recursive: true, force: true });
  cpSync(path.join(ROOT, 'test'), path.join(dir, 'test'), { recursive: true }); // the same test for both versions
  const built = spawnSync(process.execPath, ['tools/scripts/build-desktop.mjs'], { cwd: dir, encoding: 'utf8' });
  if (built.status !== 0) throw new Error(built.stdout + built.stderr);

  // Previous, this, previous: alternating spreads other load on the machine over both.
  const timed = (cwd) => { const r = run(cwd); if (![0, 2].includes(r.status)) throw new Error('a run failed for a reason other than speed'); return r.speed; };
  const before = [timed(dir)], now = [first.speed, timed(ROOT)];
  before.push(timed(dir));
  const { rows, runs } = compare(now, before, () => ({ now: timed(ROOT), before: timed(dir) }), 4);
  console.log(`${runs} runs of each version, best of each compared:`);
  for (const r of rows) console.log(`${r.ok ? 'PASS' : 'FAIL'} ${r.name}: now ${r.now}, previous version ${r.before ?? 'not measured'}, limit ${r.limit} — ${r.why}`);
  ok = rows.every((r) => r.ok);
} catch (e) {
  console.log(`FAIL could not compare with the previous version: ${e.message}`);
} finally {
  git('worktree', 'remove', '--force', dir);
  rmSync(dir, { recursive: true, force: true });
}
console.log(ok ? 'RESULT: PASS (this machine is slow, the code is not slower)' : 'RESULT: FAIL');
process.exitCode = ok ? 0 : 1;
