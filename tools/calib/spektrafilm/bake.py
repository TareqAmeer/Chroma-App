#!/usr/bin/env python3
"""Bake the Spektrafilm looks from andreavolpato/spektrafilm (run, never vendored).

  python tools/calib/spektrafilm/bake.py <spektrafilm checkout> [key ...]

Writes, for every key:
  vendor/luts/<key>_v2.bin           33^3 RGB uint8 look (colour only: no halation, no grain)
  vendor/luts/<key>_v2_shoulder.bin  256x3 uint8, 0..4 stops above white (negatives only)
  tools/calib/spektrafilm/stocks.json  per stock: grain sigma against output level, halation, paper white

Three choices differ from the first bake (the spektrafilm-lut CLI's defaults):
  * exposure is native: sRGB mid-grey lands on the film's mid-grey. The CLI's "auto" puts sRGB
    white 4 stops above mid-grey, which exposes every photo 1.5 stops over.
  * slide films are scanned directly (io.scan_film). Printing a slide on negative paper gives a
    negative picture.
  * the grain table is measured from spektrafilm's own particle model on grey patches at 6 um per
    pixel. Sigma falls as 1/pixel size, so the shader only has to scale it.

Derived from spektrafilm by Andrea Volpato, https://github.com/andreavolpato/spektrafilm
Profiles and LUTs: CC BY-SA 4.0. See LICENSES-MODELS.md.
"""
import json
import os
import sys

import numpy as np

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
LUTS = os.path.join(ROOT, 'vendor', 'luts')
PAPER = {'ca': 'fujifilm_crystal_archive_typeii', 'endura': 'kodak_portra_endura', '2383': 'kodak_2383'}
SLIDES = ('fuji_provia_100f', 'fuji_velvia_100', 'kodak_ektachrome_100', 'kodak_kodachrome_64')
NEGATIVES = (
    'fuji_c200_ca', 'fuji_pro_400h_ca', 'fuji_xtra_400_ca', 'kodak_ektar_100_endura', 'kodak_gold_200_endura',
    'kodak_portra_160_endura', 'kodak_portra_400_endura', 'kodak_portra_800_endura', 'kodak_portra_800_push1_endura',
    'kodak_portra_800_push2_endura', 'kodak_ultramax_400_endura', 'kodak_verita_200d_2383', 'kodak_vision3_200t_2383',
    'kodak_vision3_250d_2383', 'kodak_vision3_500t_2383', 'kodak_vision3_50d_2383')
GRAIN_UM = 6
KNOTS = 17
DEV_LOG = np.linspace(-3.5, .75, 10)


def spec(name):
    slide = name in SLIDES
    film, paper = (name, 'ca' if name.startswith('fuji') else 'endura') if slide else name.rsplit('_', 1)
    return ('fujifilm' + film[4:] if film.startswith('fuji_') else film), PAPER[paper], slide


def params(name, lut_mode):
    from spektrafilm import init_params
    film, paper, slide = spec(name)
    p = init_params(film_profile=film, print_profile=paper)
    p.io.input_color_space = 'sRGB'
    p.io.input_cctf_decoding = False
    p.io.scan_film = slide
    p.camera.auto_exposure = False
    p.debug.lut_mode = lut_mode
    return p


def to_linear(a):
    return np.where(a <= .04045, a / 12.92, ((a + .055) / 1.055) ** 2.4)


def to_u8(a):
    return (np.clip(a, 0, 1) * 255 + .5).astype('uint8')


def bake_look(name):
    from spektrafilm import simulate
    g = np.linspace(0, 1, 33)
    b, gr, r = np.meshgrid(g, g, g, indexing='ij')  # R fastest, as the app stores it
    x = to_linear(np.stack([r, gr, b], -1).reshape(33, 33 * 33, 3))
    y = np.clip(simulate(x, params(name, True)), 0, 1).reshape(33, 33, 33, 3)
    to_u8(y).tofile(os.path.join(LUTS, f'spektra_{name}_v2.bin'))
    if not spec(name)[2]:
        ramp = np.repeat(np.repeat((2.0 ** np.linspace(0, 4, 256))[None, :, None], 3, 2), 4, 0)
        to_u8(simulate(ramp, params(name, True))[0]).tofile(os.path.join(LUTS, f'spektra_{name}_v2_shoulder.bin'))
    return y[-1, -1, -1]


def grain_table(name, n=112):
    """Grain sigma (in 8-bit levels) at KNOTS even output levels per channel, measured on grey patches."""
    from spektrafilm import simulate
    e = np.concatenate([to_linear(np.linspace(0, 1, 27)), 2.0 ** np.array([.5, 1, 1.5, 2, 3, 4])])
    x = np.repeat(np.repeat(np.repeat(e, n)[None, :, None], n, 0), 3, 2)
    p = params(name, False)
    p.camera.film_format_mm = GRAIN_UM * x.shape[1] / 1000
    p.film_render.halation.active = False
    p.film_render.dir_couplers.diffusion_size_um = 0
    p.film_render.dir_couplers.diffusion_tail_weight = 0
    p.scanner.unsharp_mask = (0, 0)
    y = np.asarray(simulate(x, p)).reshape(n, len(e), n, 3).transpose(1, 0, 2, 3)[:, 8:-8, 8:-8].reshape(len(e), -1, 3)
    level, sigma = y.mean(1), y.std(1) * 255
    knots = np.linspace(0, 1, KNOTS)
    out = []
    for c in range(3):
        o = np.argsort(level[:, c])
        out.append(np.interp(knots, level[o, c], sigma[o, c]))
    return np.array(out).T


def coupler_table(name):
    """Developer inhibitors: silver density at 10 even log exposures (DEV_LOG, 0 = mid-grey) per channel, and the
    donor x receiver matrix. The shader diffuses their product to sharpen edges as development does."""
    from spektrafilm.model.couplers import compute_dir_couplers_matrix
    from spektrafilm.runtime.params_builder import digest_params
    p = digest_params(params(name, False))
    d = np.array(p.film.data.density_curves)
    if p.film.is_positive:
        d = np.nanmax(d, 0) - d
    le = np.array(p.film.data.log_exposure)
    c = np.stack([np.interp(DEV_LOG, le, np.nan_to_num(d[:, k])) for k in range(3)], 1)
    m = compute_dir_couplers_matrix(p.film_render.dir_couplers) * p.film_render.dir_couplers.amount
    return {'c': [round(float(v), 2) for v in c.ravel()], 'm': [round(float(v), 3) for v in m.ravel()]}


def main():
    checkout, names = sys.argv[1], [k.replace('spektra_', '') for k in sys.argv[2:]] or list(NEGATIVES + SLIDES)
    sys.path.insert(0, os.path.join(checkout, 'src'))
    from spektrafilm.runtime.params_builder import digest_params
    for name in names:
        white = bake_look(name)
        h = digest_params(params(name, False)).film_render.halation  # the stock's own antihalation class
        rec = {'w': [round(float(v), 3) for v in white],
               'h': [round(float(v), 4) for v in h.halation_strength], 'u': float(h.halation_first_sigma_um[0]),
               'g': [round(float(v), 2) for v in grain_table(name).ravel()], **coupler_table(name)}
        print(json.dumps({f'spektra_{name}': rec}), flush=True)


if __name__ == '__main__':
    main()
