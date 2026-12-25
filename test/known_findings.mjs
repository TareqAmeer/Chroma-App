// Runs a design check and fails only on findings that are not already recorded for it.
//
//   node test/known_findings.mjs <gate> [--update] -- node test/some_check.mjs --strict
//
// The app has deliberately moved past the wireframes, so these checks report a large, known set of
// differences. Same idea as ESLint's bulk suppressions
// (https://eslint.org/blog/2025/04/introducing-bulk-suppressions/): record today's findings, keep
// the check strict for everything else. Findings are the check's own "  [zone] ..." (or "  MISSING  #id ...") lines, compared
// exactly and with multiplicity, so a second copy of a known finding is still new.
//
// A check that exits non-zero WITHOUT printing a finding has crashed or timed out, and always fails:
// a broken check must never read as "no new differences".
// --update rewrites the gate's list; review that diff like code.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync, mkdirSync, mkdtempSync, openSync, closeSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DIR = fileURLToPath(new URL('./baselines/known-findings/', import.meta.url));
export const extractFindings = (out) => out.replace(/\x1b\[[0-9;]*m/g, '').split(/\r?\n/)
  .filter((l) => /^\s+(\[|(MISSING|COVERS_HIDES_SURFACE|NOT_CAPTURED)\s+#)/.test(l))
  .map((l) => l.trim().replace(/\(\d+x\d+, seen in/, '(seen in')); // which region is unlisted matters, not its size
export function compareFindings(current, known) {
  const left = new Map();
  known.forEach((k) => left.set(k, (left.get(k) || 0) + 1));
  const added = current.filter((c) => { const n = left.get(c) || 0; if (n) left.set(c, n - 1); return !n; });
  return { added, gone: [...left].flatMap(([k, n]) => Array(n).fill(k)) };
}
export function verdict({ status, out, known }) {
  const current = extractFindings(out);
  if (status !== 0 && !current.length) return { ok: false, crashed: true, current, added: [], gone: [] };
  const cmp = compareFindings(current, known);
  return { ok: cmp.added.length === 0, crashed: false, current, ...cmp };
}

// The check writes to a file, not a pipe: pipe writes are asynchronous on macOS, so a check that ends
// with process.exit() would lose everything past the first buffer and its list would be cut short.
export function runCaptured(cmd) {
  const dir = mkdtempSync(path.join(tmpdir(), 'known-findings-')), log = path.join(dir, 'out.log'), fd = openSync(log, 'w');
  try {
    const r = spawnSync(cmd[0] === 'node' ? process.execPath : cmd[0], cmd.slice(1), { stdio: ['ignore', fd, fd] });
    return { r, out: readFileSync(log, 'utf8') };
  } finally { closeSync(fd); rmSync(dir, { recursive: true, force: true }); }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const sep = process.argv.indexOf('--');
  const gate = process.argv[2], update = process.argv.slice(3, sep).includes('--update'), cmd = process.argv.slice(sep + 1);
  if (sep < 3 || !cmd.length || !/^[\w-]+$/.test(gate)) { console.error('usage: known_findings.mjs <gate> [--update] -- <command>'); process.exit(2); }
  const file = path.join(DIR, `${gate}.txt`);
  const known = existsSync(file) ? readFileSync(file, 'utf8').split(/\r?\n/).filter(Boolean) : [];
  const { r, out } = runCaptured(cmd);
  const v = verdict({ status: r.status, out, known });
  // Always leave the full current list where CI uploads it: font names and text metrics differ per OS,
  // and the recorded lists are the macOS runner's.
  mkdirSync('test/output/known-findings', { recursive: true });
  writeFileSync(`test/output/known-findings/${gate}.txt`, v.current.map((l) => l + '\n').join(''));
  // exitCode, not process.exit(): this output may itself be going down a pipe (see runCaptured).
  if (v.crashed) {
    console.log(out); console.log(`${gate}: FAIL — the check exited ${r.status ?? r.signal} without reporting a finding (crash or timeout).`);
    process.exitCode = 1;
  } else if (update) {
    mkdirSync(DIR, { recursive: true }); writeFileSync(file, v.current.map((l) => l + '\n').join(''));
    console.log(`${gate}: recorded ${v.current.length} known finding(s).`);
  } else {
    v.added.forEach((l) => console.log(`  NEW ${l}`));
    if (v.gone.length) { console.log(`  ${v.gone.length} known finding(s) no longer occur; drop them with --update:`); v.gone.slice(0, 20).forEach((l) => console.log(`    gone ${l}`)); }
    console.log(`${gate}: ${v.ok ? 'PASS' : 'FAIL'} — ${v.current.length} finding(s), ${v.added.length} new, ${known.length} known.`);
    process.exitCode = v.ok ? 0 : 1;
  }
}
