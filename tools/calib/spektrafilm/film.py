#!/usr/bin/env python3
"""Tables that let the app develop a Spektrafilm look itself: film exposure, push/pull and paper.

  python tools/calib/spektrafilm/film.py <spektrafilm checkout> [film ...]

Writes vendor/film/<film>.bin (film) and vendor/film/paper_<paper>.bin (print paper). The app's default settings never
use them: there the baked look in vendor/luts is the answer. filmDevelop (src/app, built-in-preset-bytes-inline-core-looks) reads them and
test/unit/film_dev.test.mjs compares the result with spektrafilm itself (film_check.json, also written here).

Every step below is spektrafilm's own function, sampled:
  light -> film exposure   homogeneous (twice the light, twice the exposure), so three faces of the colour cube are enough
  film exposure -> density the film's curves and inhibitor matrix, unchanged
  film density -> paper exposure   smooth: 17^3 per paper, colour filtration of that film and paper pair included
  paper exposure -> density -> sRGB   the paper's curves, then 33^3 of its densities

Derived from spektrafilm by Andrea Volpato, https://github.com/andreavolpato/spektrafilm. Data: CC BY-SA 4.0.
"""
import json
import os
import sys

import numpy as np

import bake

OUT = os.path.join(bake.ROOT, 'vendor', 'film')
PAPERS = ('endura', 'ca', '2383')
FACE, INK, CUBE = 17, 17, 33


def setup(film, paper, **kw):
    from spektrafilm import init_params
    from spektrafilm.runtime.params_builder import digest_params
    from spektrafilm.runtime.pipeline import SimulationPipeline
    slide = film in bake.SLIDES
    full = 'fujifilm' + film[4:] if film.startswith('fuji_') else film
    p = init_params(film_profile=full, print_profile=bake.PAPER[paper])
    p.io.input_color_space = 'sRGB'
    p.io.input_cctf_decoding = False
    p.io.scan_film = slide
    p.camera.auto_exposure = False
    p.debug.lut_mode = True
    p.film_render.density_curve_gamma = kw.get('gamma', 1)
    p = digest_params(p)
    p.camera.exposure_compensation_ev = kw.get('ev', 0)  # after digest: lut_mode switches these off
    p.enlarger.print_exposure_compensation = True
    if kw.get('flat'):
        p.enlarger.normalize_print_exposure = p.enlarger.print_exposure_compensation = False
    p.settings.use_enlarger_lut = p.settings.use_scanner_lut = False
    return p, SimulationPipeline(p)


def grid(lo, hi, n):
    return np.stack(np.meshgrid(*[np.linspace(lo[c], hi[c], n) for c in range(3)], indexing='ij'), -1).reshape(n, n * n, 3)


def u16(a):
    lo, hi = float(a.min()), float(a.max())
    return np.array([lo, hi], '<f4').tobytes(), np.round((a - lo) / (hi - lo) * 65535).astype('<u2').tobytes()


def film_table(film):
    from spektrafilm.model.couplers import compute_dir_couplers_matrix
    from spektrafilm.runtime.topology import Tap
    slide = film in bake.SLIDES
    p, pipe = setup(film, 'endura', flat=True)
    s = np.linspace(0, 1, FACE) ** 2
    u, v = np.meshgrid(s, s, indexing='ij')
    one = np.ones_like(u)
    faces = np.concatenate([np.stack(f, -1) for f in ((one, u, v), (u, one, v), (u, v, one))], 0)
    raw = 10 ** pipe.process(faces, collect=Tap.LOG_E_FILM)
    twice = 10 ** pipe.process(faces * .1, collect=Tap.LOG_E_FILM)
    assert np.abs(twice * 10 / raw - 1)[raw > 1e-3].max() < 1e-2, 'not homogeneous'
    d, le = np.array(p.film.data.density_curves), np.array(p.film.data.log_exposure)
    assert np.allclose(np.diff(le), (le[-1] - le[0]) / 255) and not np.isnan(d).any()
    m = compute_dir_couplers_matrix(p.film_render.dir_couplers) * p.film_render.dir_couplers.amount
    lo, hi = np.full(3, -.03), (d - d.min(0)).max(0)
    head = np.concatenate([[float(slide), le[0], le[-1]], d.min(0), hi, m.ravel(), raw.ravel(), (d - d.min(0)).ravel()])
    out = [head.astype('<f4').tobytes()]
    ink = grid(lo, hi, CUBE if slide else INK)
    if slide:
        out += u16(np.clip(pipe.process(ink, inject=Tap.CMY_FILM), 0, 1))
    else:
        for paper in PAPERS:
            out += u16(setup(film, paper, flat=True)[1].process(ink, inject=Tap.CMY_FILM, collect=Tap.LOG_E_PRINT))
    return b''.join(out)


def paper_table(paper):
    from spektrafilm.runtime.topology import Tap
    p, pipe = setup('kodak_portra_400', paper)
    le = np.array(p.print.data.log_exposure)
    d = pipe.process(np.repeat(le[None, :, None], 3, 2), inject=Tap.LOG_E_PRINT, collect=Tap.CMY_PRINT)[0]
    lo, hi = d.min(0), d.max(0)
    head = np.concatenate([[len(le), le[0], le[-1]], lo, hi, d.ravel()])
    return b''.join([head.astype('<f4').tobytes(), *u16(np.clip(pipe.process(grid(lo, hi, CUBE), inject=Tap.CMY_PRINT), 0, 1))])


def main():
    sys.path.insert(0, os.path.join(sys.argv[1], 'src'))
    os.makedirs(OUT, exist_ok=True)
    films = sys.argv[2:] or [k if k in bake.SLIDES else k.rsplit('_', 1)[0] for k in bake.NEGATIVES + bake.SLIDES]
    for film in films:
        open(os.path.join(OUT, f'{film}.bin'), 'wb').write(film_table(film))
        print(film, flush=True)
    if len(sys.argv) > 2:
        return
    for paper in PAPERS:
        open(os.path.join(OUT, f'paper_{paper}.bin'), 'wb').write(paper_table(paper))
    rng, checks = np.random.default_rng(3), []
    for film, paper, ev, gamma in (('kodak_portra_400', 'endura', 0, 1), ('kodak_portra_400', 'ca', 2, 1), ('fuji_c200', 'ca', -1, 1.21),
                                   ('kodak_vision3_500t', '2383', 1, 1.34), ('kodak_gold_200', '2383', 0, .83), ('kodak_ektachrome_100', 'endura', .5, 1.21)):
        x = rng.uniform(0, 1, (40, 3))
        x[:10] = x[:10, :1]
        y = np.clip(setup(film, paper, ev=ev, gamma=gamma)[1].process(bake.to_linear(x)[None]), 0, 1)[0]
        checks.append({'film': film, 'paper': paper, 'ev': ev, 'gamma': gamma, 'x': x.round(4).tolist(), 'y': y.round(4).tolist()})
    json.dump(checks, open(os.path.join(bake.ROOT, 'test', 'fixtures', 'film_check.json'), 'w'), separators=(',', ':'))


if __name__ == '__main__':
    main()
