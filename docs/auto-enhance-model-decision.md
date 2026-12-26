# Auto-enhance: learned model decision (2026-10-18)

**Decision: no third-party learned model is bundled.** What does ship is `AUTO_MODEL`, a tiny ridge regressor
from histogram features to our Tone sliders, fitted by `tools/autotrain/` on the owner's own photos with
Lightroom's Auto values as labels. `autoEnhanceRules()` is the fallback.
Every candidate that predicts good tone/colour was trained on data that forbids commercial use,
or has no licence at all. Checked 2026-10-18.

| Candidate | Code licence | Training data / weights | Verdict |
|---|---|---|---|
| IAT (cuiziteng/Illumination-Adaptive-Transformer, ~90K params) | Apache-2.0 (repo LICENSE, © Univ. of Tokyo) | Released weights trained on LOL and MIT-Adobe FiveK (README); no separate weights licence | Blocked by data terms |
| Image-Adaptive-3DLUT (HuiZeng) | Apache-2.0 (GitHub API) | Pretrained models are FiveK-trained | Blocked by data terms |
| AdaInt (ImCharlesY) | Apache-2.0 (repo LICENSE) | FiveK-trained | Blocked by data terms |
| CSRNet (sjmoran) | No licence file found | FiveK-trained | Blocked (no licence) |
| Zero-DCE / ++ (Li-Chongyi) | **No licence** (GitHub reports none) | SICE-trained | Blocked (all rights reserved by default) |

MIT-Adobe FiveK terms (data.csail.mit.edu/graphics/fivek/legal/LicenseAdobe.txt, LicenseAdobeMIT.txt):
"You may only exercise these rights ... solely for your own research purposes, and you shall not
exercise any of these rights in any manner that is intended for or directed toward commercial
advantage or monetary compensation." Whether weights derived from such data are bound by that is
unsettled; Chromasmith is a commercial-capable GPL app, so we do not take the risk. LOL is likewise
research-oriented. Not pursued: MAXIM (same data lineage).

## What would unlock a learned model
Expert-retouched before/after pairs under a permissive licence (none known), or a purpose-built set
of CC0/own photos graded by the team. A tiny slider regressor (features -> 9 Basic sliders) could
then be trained and shipped as ONNX following `superres.rs`. Training it on the outputs of
`autoEnhanceParams` itself would only reproduce it, so it is not worth doing.

## Look-aware Auto (2026-12-25)
The model is fitted on photos without a look, but the look runs before the Tone sliders and the print profile
after them. `autoFitLook()` renders what Auto would do to the plain photo, then re-fits exposure, highlights and
vibrance so the photo with its look lands at that brightness. Contrast, blacks, whites and white balance are
left alone so the look keeps its character. `autoLiftFaces()` (desktop, SCRFD boxes) lifts a face only when it is
darker than its scene, after CAPE (Kaufman, Lischinski, Werman 2012).

Measured on 71 of the 563 training photos, mean brightness error against Lightroom's Auto without a look (0-255):
Kodak 5222 28.3 -> 16.4, Ektar 100 Endura Premier 29.3 -> 21.5, Classic Neg 7.4 -> 6.4, A Beach Preset 6.9 -> 6.4.
Sky-heavy photos needed no special case: exposure was already within 0.2 stops of Lightroom's on average.

`autoToneRender()` mirrors `basicAdjust()` in the shader; `npm run auto:test` fails if the two drift apart.

## Auto must not flatten (2026-12-26)
Tareq's verdict on the first version was "terrible": grey clouds, shiny faces. The model reproduces Lightroom's slider
numbers (Highlights about -50 and Shadows about +35 on nearly every photo), but Lightroom's result keeps local contrast while
our Highlights and Shadows are one global tone curve. On 105 of the training photos the old Auto left a median 0.90x of the
fine contrast (0.78x at the 10th percentile); it is now 1.11x (1.01x). White balance shifts (up to +-40) also came from
a grey-world rule, not from Lightroom, whose Auto leaves white balance alone. `autoKeepContrast()` now takes only the
model's brightness and reaches it with exposure and black/white points. Smart Auto's masks use exposure, not Highlights.
Mean brightness against Lightroom hid all of this: judge Auto by looking at photos, and by contrast kept.
A real fix for strong Shadows/Highlights would be a detail-preserving mask, as in darktable's tone equalizer.
The brightness errors quoted above were measured before this change.

## Smart Auto (2026-12-25)
`autoSmart()` = overall Auto plus up to three ordinary, editable masks (`smartAuto:true`): the detected person or
animal, the sky, and the background. `autoSmartPlan()` decides from the photo as rendered; an area that looks right
gets no mask. Subject and Background need the desktop models; elsewhere only a clearly blue sky is used.
Tuned by eye on 22 of the training photos. Two rules came from failures seen there: sky that is blown in the
original is never darkened (it turned flat grey), and a subject is lifted mainly with exposure, since Shadows alone
washed out dark fur. Rasters are mapped through crop/rotation before use (`autoSmartRasters`).
