#!/usr/bin/env python3
"""Bake the two Instant looks from JanLohse/spectral_film_lut (MIT, run, never vendored).

  python tools/calib/bake_instant.py <spectral_film_lut checkout>

Writes `LUT LIBRARY/<key>.cube` and vendor/luts/<key>.bin for fp100c and instax_color.

FP-100C and Instax are positives, so there is no print stock. The first bake printed them on
Fujiflex paper, which gave a negative picture. The tool rates them by ISO, which puts sRGB
mid-grey about a stop bright; here the exposure is set so that mid-grey stays mid-grey, as it
already does for the tool's slide films.
"""
import os
import sys

import numpy as np
from scipy.optimize import brentq

HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 33
OPTS = {'input_colorspace': 'sRGB', 'gamma_func': 'sRGB'}


def luminance(rgb):
    lin = np.where(rgb <= .04045, rgb / 12.92, ((rgb + .055) / 1.055) ** 2.4)
    return float(lin @ [.2126, .7152, .0722])


def main(checkout):
    sys.path.insert(0, os.path.join(checkout, 'src'))
    import spectral_film_lut as sfl
    from spectral_film_lut.core.utils import create_lut, film_conversion
    from spectral_film_lut.film_spectral import FilmSpectral
    grey = np.full((1, 1, 3), .4613561, 'float32')  # sRGB code for linear 0.18
    for key, data in (('fp100c', sfl.FUJI_FP100C), ('instax_color', sfl.FUJI_INSTAX_COLOR)):
        film = data if isinstance(data, FilmSpectral) else FilmSpectral(data)
        stops = brentq(lambda e: luminance(film_conversion(grey, film, exp_comp=e, **OPTS)[0, 0]) - .18, -4, 2)
        # "shift" is the tool's own smoothing for kinks in saturated colours.
        table = create_lut(film, None, SIZE, cube=False, filter_mode='shift', exp_comp=stops, **OPTS)
        table = np.clip(table, 0, 1).transpose(2, 1, 0, 3)  # R fastest, as .cube and the app store it
        with open(os.path.join(HERE, 'LUT LIBRARY', key + '.cube'), 'w') as f:
            f.write(f'TITLE "{key}"\nLUT_3D_SIZE {SIZE}\n')
            np.savetxt(f, table.reshape(-1, 3), fmt='%.7f')
        (table * 255 + .5).astype('uint8').tofile(os.path.join(HERE, '..', '..', 'vendor', 'luts', key + '.bin'))
        print(key, f'{stops:+.2f} stops, black {table[0, 0, 0]}, white {table[-1, -1, -1]}')


if __name__ == '__main__':
    main(sys.argv[1])
