// Film exposure, push/pull and paper: the app's own developing against spektrafilm's output (film_check.json), and
// against the baked looks at the default settings, where the two have to meet.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { load } from './extract.mjs';

const c = load(['filmTable', 'filmTri', 'filmDevelop']);
const root = new URL('../../', import.meta.url), bin = (p) => { const b = fs.readFileSync(new URL(p, root)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.length); };
const PAPERS = ['endura', 'ca', '2383'], paper = PAPERS.map((p) => c.filmTable(bin(`vendor/film/paper_${p}.bin`), true));

test('matches spektrafilm at any exposure, development and paper', () => {
  for (const k of JSON.parse(fs.readFileSync(new URL('test/fixtures/film_check.json', root)))) {
    const i = PAPERS.indexOf(k.paper), f = c.filmDevelop(c.filmTable(bin(`vendor/film/${k.film}.bin`)), paper[i], i, k.ev, k.gamma, true);
    let sum = 0, max = 0;
    k.x.forEach((x, n) => { const y = f(...x, [0, 0, 0]); for (let j = 0; j < 3; j++) { const d = Math.abs(y[j] - k.y[n][j]) * 255; sum += d; max = Math.max(max, d); } });
    const mean = sum / k.x.length / 3;
    if (process.env.SHOW) console.log(k.film, k.paper, k.ev, k.gamma, 'mean', mean.toFixed(2), 'max', max.toFixed(1));
    assert.ok(mean < 1 && max < 6, `${k.film} on ${k.paper}: mean ${mean.toFixed(2)} max ${max.toFixed(1)}`);
  }
});

test('default settings land on the baked look for every film', () => {
  for (const file of fs.readdirSync(new URL('vendor/luts', root)).filter((n) => /^spektra_.*_v2\.bin$/.test(n))) {
    const name = file.slice(8, -7), slide = fs.existsSync(new URL(`vendor/film/${name}.bin`, root)), film = slide ? name : name.replace(/_[^_]+$/, ''), i = slide ? 0 : PAPERS.indexOf(name.split('_').pop());
    const f = c.filmDevelop(c.filmTable(bin(`vendor/film/${film}.bin`)), paper[i], i, 0, 1), b = new Uint8Array(bin('vendor/luts/' + file));
    let sum = 0, n = 0, max = 0;
    for (let q = 0; q < 35937; q += 37) { const B = q / 1089 | 0, G = (q / 33 | 0) % 33, R = q % 33, y = f(R / 32, G / 32, B / 32, [0, 0, 0]); for (let j = 0; j < 3; j++) { const d = Math.abs(y[j] * 255 - b[q * 3 + j]); sum += d; n++; max = Math.max(max, d); } }
    if (process.env.SHOW) console.log(name, (sum / n).toFixed(2), max.toFixed(1));
    assert.ok(sum / n < 1, `${name}: ${(sum / n).toFixed(2)}`);
  }
});

test('a print keeps mid-grey neutral and in place whatever the film went through', () => {
  const F = c.filmTable(bin('vendor/film/kodak_portra_400.bin')), g = 0.466, at = (e, d) => c.filmDevelop(F, paper[0], 0, e, d)(g, g, g, [0, 0, 0]);
  const was = at(0, 1);
  for (const [e, d] of [[-2, 1], [3, 1], [0, 1.34], [0, 0.83], [-1, 1.21]]) at(e, d).forEach((v, k) => assert.ok(Math.abs(v - was[k]) < 0.012, `${e} ${d} ${v} ${was[k]}`));
});
