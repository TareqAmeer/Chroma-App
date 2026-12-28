# AI noise reduction for developed photos (JPEG, HEIC, PNG, TIFF)

`model.onnx`: 59,138,823 bytes, SHA-256 `5d615c5026a3c579455b9082f72b91e109adb54f4125b5b5cde45983bd6776b2`.

- Source: darktable 5.6's `denoise-nind.dtmodel`
  (https://github.com/darktable-org/darktable-ai/releases/download/release-5.6.0/denoise-nind.dtmodel, a ZIP; SHA-256
  `825b3657cbb5193a67432a2f0b44ab86531cc7337f89e8e6c17d93db9665708a`), extracted as it is.
- Model: U-Net trained on the Natural Image Noise Dataset, real photo pairs from Wikimedia Commons. Benoit Brummer (UCLouvain),
  https://github.com/trougnouf/nind-denoise, paper https://arxiv.org/abs/1906.00270.
- **License: GPL-3.0** (weights), training data CC BY 4.0 / CC0. Same terms as `vendor/rawdenoise`.
- Not in git. `node tools/scripts/fetch-models.mjs` downloads it and stops if either checksum differs.
- Optional: a build without it works, and the app then hides the switch and exports without this step (`tauri.conf.json` bundles
  the folder, so a missing file does not stop the build).
- Contract: input `input` and output `output`, float32 `[1, 3, 768, 768]`, displayed (gamma-encoded) RGB in 0..1.

## Why this one (2026-12-28)

Compared at 4 threads, against an ISO 100 frame of the same scene (Canon R7 JPEGs from darktable-ai's samples, 900 x 900 crop),
PSNR / SSIM after giving each result the photo's own broad colour:

| Model | Licence | ISO 6400 | ISO 25600 | 24 MP on 4 cores |
|---|---|---|---|---|
| the noisy photo | | 24.5 / 0.640 | 19.0 / 0.351 | |
| **NIND U-Net** | GPL-3.0 | 35.1 / 0.929 | 33.0 / 0.898 | 1.0 min |
| SCUNet (real, PSNR) | Apache-2.0 | 35.1 / 0.921 | 33.2 / 0.896 | 11 min |
| NAFNet SIDD width 32 | MIT | 34.9 / 0.919 | 32.7 / 0.884 | 1.4 min |
| RawNIND linear, already bundled for RAW | GPL-3.0 | 34.6 / 0.926 | 32.0 / 0.882 | 0.4 min |

SCUNet was clearly cleaner on small web images and on simulated noise, but it is far too slow for a full-size photo on a 4-core
Intel Mac. RawNIND linear also did worse than the noisy photo itself on the simulated ones. The times are worked out from the time
for one tile with 4 threads on a Linux machine, not measured on a Mac. One scene is a
small sample, and it may be among the photos NIND was trained on.

The network shifts colour (up to 2 dB at ISO 25600) and leaves a dark band on the outer edge of a tile. `photodenoise.rs` takes
back the photo's own average colour per 64 px block and discards a 32 px margin around every tile.
