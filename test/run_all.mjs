// Runs several test scripts one after another and fails if any failed, but never stops at the first
// failure: with "a && b && c" one broken suite hides whether the later ones still pass.
//   node test/run_all.mjs library_perf.mjs reveal_timing.mjs npm:library:batch-test
import { spawnSync } from 'node:child_process';

const failed = [];
for (const item of process.argv.slice(2)) {
  console.log(`\n── ${item}`);
  const r = item.startsWith('npm:')
    ? spawnSync('npm', ['run', item.slice(4)], { stdio: 'inherit', shell: process.platform === 'win32' })
    : spawnSync(process.execPath, `test/${item}`.split(' '), { stdio: 'inherit' });
  if (r.status !== 0) failed.push(`${item} (${r.status ?? r.signal ?? r.error?.message})`);
}
console.log(failed.length ? `\nFAIL: ${failed.join(', ')}` : '\nAll suites passed.');
process.exitCode = failed.length ? 1 : 0;
