// Pure part of speed_vs_previous.mjs (test/unit/speed_verdict.test.mjs).

// Two runs of identical code on one shared runner differ by up to about this much.
export const TOLERANCE = 1.25;

export const parseSpeed = (text) => Object.fromEntries(
  [...text.matchAll(/^SPEED (\{.*\})$/gm)].map((m) => { const s = JSON.parse(m[1]); return [s.name, s]; }));

// Other load can only make a run slower, so the best of several runs is the closest to the truth.
export function best(runs) {
  const out = {};
  for (const run of runs) for (const s of Object.values(run)) {
    const have = out[s.name];
    if (!have || (s.better === 'lower' ? s.value < have.value : s.value > have.value)) out[s.name] = s;
  }
  return out;
}

// Compares, and while something looks slower takes another run of each version, up to `extra` times. One timing can
// double by chance, so two runs of each are enough to clear a version but not to call it slower. A version that really
// is slower stays slower however often it runs. (Sampling until the answer is clear: https://github.com/asayers/cbdr)
export function compare(now, before, more, extra) {
  let rows = verdict(best(now), best(before));
  for (let i = 0; i < extra && rows.some((r) => !r.ok && r.before != null); i++) {
    const pair = more();
    now = [...now, pair.now]; before = [...before, pair.before];
    rows = verdict(best(now), best(before));
  }
  return { rows, runs: before.length };
}

export function verdict(now, before) {
  return Object.values(now).flatMap((s) => {
    const lower = s.better === 'lower';
    if (lower ? s.value <= s.limit : s.value >= s.limit) return [];
    const b = before[s.name];
    const ok = !!b && (lower ? s.value <= b.value * TOLERANCE : s.value * TOLERANCE >= b.value);
    const why = !b ? 'nothing to compare with' : ok ? 'no slower than before on this machine' : 'slower than before on this machine';
    return [{ name: s.name, now: s.value, before: b?.value, limit: s.limit, ok, why }];
  });
}
