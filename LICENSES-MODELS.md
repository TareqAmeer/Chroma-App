# Bundled model licences

The macOS app ships several machine-learning models so that face detection, subject selection and
natural-language photo search can run **on your own machine** instead of in someone's cloud. They
are not in git (they are ~1.1 GB); the desktop build fetches them from the sources below, and each
`desktop/src-tauri/vendor/<name>/README.md` records the exact URL, download date and byte size.

| Model | What it does | Licence |
|---|---|---|
| **SAM 2.1 Hiera-Tiny** (`vendor/sam2`) | Tap-to-select subject masks | Apache-2.0 |
| **EdgeSAM** (`vendor/sam`) | Faster fallback for the same job | **NTU S-Lab 1.0 — non-commercial / research** (MobileSAM, Apache-2.0, is the commercially clean alternative; see docs/masking-model-bench.md) |
| **face-parsing (SegFormer, `nvidia/mit-b5`)** (`vendor/faceparse`) | Excludes eyes, lips and hair from a skin mask | **NVIDIA SegFormer terms — non-commercial / research**; the fine-tune declares no separate licence |
| **SCRFD-500M** (`vendor/scrfd`) | Finds faces in a photo | InsightFace, research/OSS terms |
| **ArcFace `w600k_r50`** (`vendor/arcface`) | Groups photos of the same person | InsightFace, research/OSS terms |
| **CLIP ViT-B/32** (`vendor/clip`) | Natural-language photo search | MIT (OpenAI) |
| **RawNIND UtNet2** (`vendor/rawdenoise`) | High-quality RAW noise reduction | **GPL-3.0** |
| **NIND U-Net** (`vendor/photodenoise`) | AI noise reduction for JPEG and HEIC photos | **GPL-3.0** |
| **Depth Anything V2 Small** (`vendor/depth`) | Depth Range mask + depth blur/tilt-shift | Apache-2.0 |
| **MODNet** (`vendor/matte/modnet.onnx`) | Auto Subject mask (hair-accurate subject matte) | Apache-2.0 |
| **ISNet general-use** (`vendor/matte/isnet.onnx`, optional download) | Higher-quality Auto Subject tier | MIT |
| **RT-DETR r18vd** (`vendor/rtdetr`) | Finds cats/dogs/birds/horses in a photo (pet detection) | Apache-2.0 |
| **UperNet-ConvNeXt-T, ADE20K** (`vendor/landscape`) | Landscape mask: sky / water / vegetation / mountains / buildings / ground | **MIT** (HF card; ADE20K dataset itself is research-terms — see its README) |
| **ONNX Runtime** (`vendor/onnxruntime`) | Runs all of the above | MIT |
| **Real-ESRGAN `realesr-general-x4v3`** (`vendor/superres`) | Export-time 2x/4x Super Resolution | **BSD-3-Clause** (code; no separate weights terms stated upstream — see its README) |
| **MI-GAN-512 Places2 ONNX Pipeline v2** (optional local AI erase download) | Reviewed object-removal candidates | **MIT**, including explicit upstream `LICENSE-WEIGHTS` |

Two of these — **EdgeSAM** and the **face-parsing** model — carry non-commercial / research terms.
They are included so the app is feature-complete for personal use, and this file exists so that is
stated plainly rather than buried. Chromasmith itself is GPL-3.0 (which the RawNIND and NIND weights also
require); the model files keep their own licences and are not relicensed by being bundled.

If you are redistributing a build, or using it commercially, drop those two model files: SAM 2.1
covers subject selection on its own, and the only feature lost is "auto-exclude face features"
inside a skin mask.

## Spektrafilm LUT presets (`vendor/luts/spektra_*.bin`)

20 built-in "Spektrafilm" look presets are baked from the
[spektrafilm](https://github.com/andreavolpato/spektrafilm) project's film/print profiles, by
Andrea Volpato. `tools/calib/spektrafilm/bake.py` runs a separate checkout of spektrafilm (GPLv3,
run, not vendored) and writes one 33³ table per stock (`<key>_v2.bin`), at native exposure
(sRGB mid-grey on the film's mid-grey). Colour negatives are printed on their profile's own
`target_print`; the 4 slide films are scanned directly, without a print.

The first bake (`<key>.bin`, 16 negatives) used the `spektrafilm-lut` CLI's "auto" exposure, about
1.5 stops over. Those files are kept only so that edits saved with them keep their look. The first
bake of the 4 slide films was a negative picture and has been removed; their old keys load `_v2`.

**Film exposure, development and paper.** `vendor/film/*.bin` hold the measured curves, inhibitor matrices and colour
tables of the same films and papers, written by `tools/calib/spektrafilm/film.py`, under the same CC BY-SA 4.0 terms and
attribution. The JavaScript that uses them (`filmDevelop`) is this app's own, checked against spektrafilm's output.

**Grain and halation.** The "Spektra" style of Grain and Halation is a GLSL rewrite of spektrafilm's
own model (`model/diffusion.py`, `model/grain.py`; GPL-3.0, like this app): `progs.spk*`,
`_spektraHalation`, `FXR.SPK`. Per-stock numbers (`SPEKTRA_STOCKS`,
`tools/calib/spektrafilm/stocks.json`) are measured from, or copied out of, the profiles, so they
carry the CC BY-SA 4.0 attribution below. The app shows the credit in Guide → Credits.

The **profiles and LUTs themselves** (not the CLI code) are licensed **CC BY-SA 4.0** under
[`SPEKTRAFILM_LICENSE.txt`](https://github.com/andreavolpato/spektrafilm/blob/main/SPEKTRAFILM_LICENSE.txt),
a separate licence from the GPLv3 tool. Quantizing a baked cube to this app's Uint8 `.bin` storage
format is a modification under that licence, so the required attribution is the licence's own
"modified" form:

    Derived from spektrafilm by Andrea Volpato
    https://github.com/andreavolpato/spektrafilm
    Licensed CC BY-SA 4.0
    Modified by Chromasmith: baked to a fixed 33³ LUT and quantized to 8-bit for
    vendor/luts/spektra_*.bin.

| Preset key | Film stock | Print/paper stock |
|---|---|---|
| `spektra_fuji_c200_ca` | Fujifilm C200 | Fujifilm Crystal Archive Type II |
| `spektra_fuji_pro_400h_ca` | Fujifilm Pro 400H | Fujifilm Crystal Archive Type II |
| `spektra_fuji_xtra_400_ca` | Fujifilm Xtra 400 | Fujifilm Crystal Archive Type II |
| `spektra_kodak_ektar_100_endura` | Kodak Ektar 100 | Kodak Portra Endura |
| `spektra_kodak_gold_200_endura` | Kodak Gold 200 | Kodak Portra Endura |
| `spektra_kodak_portra_160_endura` | Kodak Portra 160 | Kodak Portra Endura |
| `spektra_kodak_portra_400_endura` | Kodak Portra 400 | Kodak Portra Endura |
| `spektra_kodak_portra_800_endura` | Kodak Portra 800 | Kodak Portra Endura |
| `spektra_kodak_portra_800_push1_endura` | Kodak Portra 800 (push 1) | Kodak Portra Endura |
| `spektra_kodak_portra_800_push2_endura` | Kodak Portra 800 (push 2) | Kodak Portra Endura |
| `spektra_kodak_ultramax_400_endura` | Kodak Ultramax 400 | Kodak Portra Endura |
| `spektra_kodak_verita_200d_2383` | Kodak Vérité 200D | Kodak 2383 (cinema print) |
| `spektra_kodak_vision3_200t_2383` | Kodak Vision3 200T | Kodak 2383 (cinema print) |
| `spektra_kodak_vision3_250d_2383` | Kodak Vision3 250D | Kodak 2383 (cinema print) |
| `spektra_kodak_vision3_500t_2383` | Kodak Vision3 500T | Kodak 2383 (cinema print) |
| `spektra_kodak_vision3_50d_2383` | Kodak Vision3 50D | Kodak 2383 (cinema print) |
| `spektra_fuji_provia_100f` | Fujifilm Provia 100F (reversal) | none (scanned slide) |
| `spektra_fuji_velvia_100` | Fujifilm Velvia 100 (reversal) | none (scanned slide) |
| `spektra_kodak_ektachrome_100` | Kodak Ektachrome 100 (reversal) | none (scanned slide) |
| `spektra_kodak_kodachrome_64` | Kodak Kodachrome 64 (reversal) | none (scanned slide) |

### R4 addendum — native film-stock highlight shoulders (`vendor/luts/spektra_*_shoulder.bin`)

docs/ROADMAP.md's R4 extracts, for the 16 colour-negative stocks above (the 4 reversal stocks are
out of scope — see docs/ROADMAP.md), a real per-channel highlight roll-off shape from spektrafilm's
own density-curve model (not a curve fit or an invented shoulder): each stock's real
film+print pipeline (`spektrafilm.runtime.pipeline.SimulationPipeline`, the same code path
`spektrafilm-lut` itself drives) is run at synthetic exposures from -1 to +4.5 stops above the
model's own documented white anchor (`BundleSpec.stops_above_midgray`'s "auto" resolution for
encoded sRGB input, 4.0 stops — i.e. the same gain R3's `.cube` bake already used), resampled to
a 256-point table per channel, and quantized to 8-bit — the same "modification" this licence's
attribution text already covers for `spektra_*.bin`. The same attribution applies to
`vendor/luts/spektra_*_shoulder.bin`:

    Derived from spektrafilm by Andrea Volpato
    https://github.com/andreavolpato/spektrafilm
    Licensed CC BY-SA 4.0
    Modified by Chromasmith: real film+print highlight response sampled at synthetic exposures
    up to +4 stops above white via spektrafilm's own SimulationPipeline, resampled to a 256x1
    per-channel table and quantized to 8-bit for vendor/luts/spektra_*_shoulder.bin.

`<key>_v2_shoulder.bin` is the same table at the corrected native exposure.

The film/print pairing for each `_shoulder.bin` is identical to its `.bin` counterpart in the
table above (same key, same stock, same print).

## Instant looks (`vendor/luts/fp100c.bin`, `vendor/luts/instax_color.bin`)

Baked by `tools/calib/bake_instant.py` from a separate checkout of
[spectral_film_lut](https://github.com/JanLohse/spectral_film_lut) (MIT, Copyright (c) 2026 Jan Lohse;
run, not vendored). Both films are positives, viewed directly. The first bake printed them on Fujiflex
paper, a negative picture; it has been removed and the old keys load the corrected looks.

## Bundled data: GeoNames cities

`desktop/src-tauri/src/cities.tsv` is derived from GeoNames `cities15000` (https://www.geonames.org), licensed CC BY 4.0. Used offline for reverse-geocoding photo GPS to place names.

## Prospective generative inpainting models (not bundled)

No generative inpainting model is currently approved or bundled. The provisional engineering
decision and research notes for CHR-263 are in [`docs/ai-inpainting-model-decision.md`](docs/ai-inpainting-model-decision.md).
The model-specific statements there are sourced summaries, not legal conclusions or an approval
to use or redistribute an artifact. In particular, an ONNX conversion's stated license does not
by itself settle the provenance or terms of upstream pretrained weights.

## Prospective auto-enhance models (not bundled)

No learned auto-enhance model is bundled: IAT, Image-Adaptive-3DLUT, AdaInt and CSRNet are trained on
MIT-Adobe FiveK (research-only, non-commercial), and Zero-DCE has no licence. See
[`docs/auto-enhance-model-decision.md`](docs/auto-enhance-model-decision.md).
