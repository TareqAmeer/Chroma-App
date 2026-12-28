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
fine contrast (0.78x at the 10th percentile). White balance shifts (up to +-40) also came from
a grey-world rule, not from Lightroom, whose Auto leaves white balance alone. `autoKeepContrast()` now sends the
model's Shadows/Highlights to the area-based pair (CHR-289, `drc-sh`/`drc-hl`), closes half of the remaining brightness gap
with exposure, and sets black point, white point and contrast from the histogram. Video has no per-frame area map, so it uses
small tone-curve moves instead. Smart Auto's masks use exposure, not Highlights.
Mean brightness against Lightroom hid all of this: judge Auto by looking at photos, and by contrast kept.

What Adobe publishes: Lightroom's local tone controls come from local Laplacian filters (Paris, Hasinoff, Kautz 2011;
https://impact.ref.ac.uk/casestudies/CaseStudy.aspx?Id=29898), and Auto's slider choice is a neural network whose weights are
not public (https://blog.adobe.com/en/publish/2017/12/12/announcing-december-update-lightroom). Best fit of each method to one
photo with its Lightroom Auto result (mean RGB error, 4 px boxes, exposure/contrast/saturation also fitted): no local tone
7.80, one global curve 7.70, edge-aware guided filter 7.54, local Laplacian 7.45, exposure fusion (HDR+/Mertens) 8.30. The
guided filter was chosen: nearly the same result as local Laplacian and already in the shader. One photo only, and its
original was rebuilt from an export, so treat small gaps as noise.
On 85 training photos the new Auto keeps a median 1.00x of the fine contrast (0.94x at p10).
The brightness errors quoted above were measured before this change.

## Auto tuned on Lightroom exports (2026-12-26)
Tareq exported 20 varied JPEGs with Lightroom's Auto and nothing else. The files carry Lightroom's slider values, so both the
numbers and the resulting pixels are known. What that showed:
- Our sliders can get close to Lightroom's picture (mean error 2.3; untouched photo 9.5; the previous Auto 6.9). The gap was in
  choosing values, mostly exposure. Error = Lab lightness error + half the colour error, on 160 px renders.
- `AUTO_MODEL`'s 563 labels are not a good target for JPEGs: 247 RW2/JPEG pairs share one sidecar (same labels for both).
- Two measurements explain most of Lightroom's exposure: mean log brightness and the 98th percentile. The same rule fitted on
  the 20 predicts 68 other photos with r 0.89, apart from a constant offset.
- White balance was never changed by Lightroom's Auto on any of the 20.

`autoLikeLightroom()` estimates Lightroom's choice from those measurements, then converts it to values for our sliders. The
conversion was fitted on 12 photos (05 left out). On 7 held-out photos: untouched 7.1, previous Auto 6.3, new 3.9, closer on 6
of 7. On the 12: 6.2 -> 5.6, but closer on only some; photos that hardly need a change (03, 20) are now moved slightly more than
Lightroom would. The measurements were chosen while looking at all 20, so the held-out figures are a little optimistic.
Limits: exposure -12..+16, because the plain rule turned a stage scene milky and an overexposed beach grey. Tareq judged
Lightroom's own result on 05 (one spotlit person, +1.25 EV) overexposed, so near-white areas may grow by at most 2% of the photo.
Tareq preferred Lightroom's 13 (overexposed beach): darkening alone made clipped white grey, so washed-out photos now also get
more contrast, deeper mid-tones and vibrance (13: 8.5 -> 4.4, 18: 5.9 -> 4.0; tuned on these two, so not an independent test).

RAW, 6 of the same shots, Lightroom Auto with Camera Standard against our RAW develop plus Auto: untouched 19.0, before this
RAW check 14.4, now 11.8. The errors are larger than for JPEG because the develop itself differs. A dim RAW with nothing bright
in it needed +2 EV, so exposure may pass +16 there. 12 (sun in frame) is not improved by Auto (7.5 -> 9.3). Lightroom brings back
sky colour in 13 from RAW data that our 8-bit develop has already clipped; Auto cannot.
The photos are private and not in the repository.

### Exposure like Lightroom's (2026-12-26)
Tareq still preferred Lightroom on 13 (JPEG and RAW) and the 02 RAW. Measured causes: our Exposure is a plain gain on the finished
picture, so darkening turns white grey, and on a RAW it acts after the camera profile's tone curve while Lightroom's acts before it.
`expToneTable()` (in `look-aware-auto.js.html`) adds two exposure models, saved per edit in the hidden slider `sl-adj-exp-model`:
- 0: the plain gain. Tareq chose "New edits only", so an edit saved without a model stays on 0 and renders exactly as before.
- 1 (JPEG etc.): darkening uses the curve of the Adobe DNG SDK (`dng_function_exposure_tone`, dng_render.cpp), white stays white.
- 2 (RAW): the same behind the profile's tone curve, by undoing one stand-in curve, applying exposure and redoing it.
A new edit gets its model when Exposure leaves 0 (`expModelTouch`) or Auto runs. Both curves act on the largest and smallest channel
in linear ProPhoto (hue-preserving, like the DCP bake). The shader (`expTone`) and `expToneApply` must stay in step; `auto:test` checks it.
Same error measure: 13 JPEG 4.4 -> 2.3, 18 JPEG 4.0 -> 2.3, all 20 JPEGs 5.4 -> 5.2; RAW 13 16.4 -> 13.5, 02 12.8 -> 6.4, all six 11.8 -> 10.2.
12 and 04 RAW did not improve (9.2 -> 9.3, 6.6 -> 7.3). Exposure strength was tuned on these photos, so these are not independent tests; the
rule for bright scenes was also checked on 247 RAW exposure values from Lightroom (mean error 0.21 -> 0.20 stops).
The RAW numbers in this section were measured with the web version's RAW develop, which was wrong then (see below).

### RAW: Auto's exposure at develop time (2026-12-26)
Tareq on the above: "too much pink in 13 raw", the building in the distance too, and Lightroom "manages the blown out sky much better". Two causes:
- Web: libraw-wasm ignores a two-number `gamm`, so its output carries the BT.709 curve. We undid it with a fitted power law that halved the
  shadows and put white at 0.74 with a pink cast. `rec709Linear` is the exact inverse. This changes every RAW in the web version, saved edits too. Tareq chose
  that (2026-12-26): "Yes, correct it for all RAWs".
- Mac: `prepare_raw` whitens every Bayer cell with a channel at the limit after white balance. In 13 that is most of the sky, although the
  sensor recorded its blue (up to 1.6 times white).
So Auto's exposure on a RAW is now taken when the photo is developed, in front of the camera profile, from a "wide" decode that keeps values
up to 2x white and rebuilds clipped channels from the others (the "opposed" method, as in darktable; all clipped = neutral). Pieces:
- `sl-adj-exp-dev` (hidden, saved per edit, absent = 0) holds that part of Exposure. Only Auto sets it, so older edits are not touched.
  Exposure moved by hand afterwards acts on top, after the look. Exposure back at 0 clears it.
- `bakeDcpLUT` with `fit.dev` bakes it into the profile LUT: square-root index, input 0..2, white at 1.5 when darkening (the look table
  sees white there too, else the sky turns turquoise), neutral exactly neutral.
- `rawWideInput` (web) and `RawInput.wide` (Rust) make the input. `canvas._devEv` says how many stops a picture has in it.
- `fxDevelop` develops again in the background and swaps the picture; `expToneUniforms` makes up any difference in the shader in front of
  the look, so the preview is right (without the recovered highlights) at once, in thumbnails, and wherever it can't be done.
- High noise reduction decodes the RAW itself and takes the exposure along (`fxDevHigh`). Its model drifts in colour on bright scenes (on 13:
  dark areas up to 2.6x too light, sky 5% short of red and green), so `match_local_colour` puts the local colour of the undenoised frame back.
  Mean error of 16 px blocks on 13: .029/.034/.006 before, .002/.002/.001 after, with the same noise removed; 0.3 s for 24 MP. It runs on every
  High decode, so High always keeps the colours seen on screen (13 without Auto: .011/.014/.004 before, .002/.002/.001 after). Until 1.1227E a
  Library export on High rendered the Fast decode: its bytes stayed on the canvas as `_rgbaSrc`, which `setImage` prefers. After "Denoise now", a later Auto leaves that picture
  alone (no recovered sky); denoise after Auto instead.
- Not done for: HDR preview, film negatives, photos without a camera profile, the profile inside a DNG.
Error against Lightroom in the real web page: 02 5.4, 04 5.7, 12 6.8, 13 11.3, 16 16.2, 19 8.0, mean 8.9 (with only the decode corrected: 11.8,
13 at 24.6). The Rust decode gives the same sensor values as the web one. 16 stays darker than Lightroom. No offsets were fitted on these six.

### RAW: tuned on 20 more Lightroom exports (2026-12-27)
Tareq exported 20 further RAWs with Lightroom's Auto. The version before this one had never seen them and was closer to Lightroom than the
untouched photo on all 20, but left shaded faces dark. Tareq liked most of Lightroom's results, except where it brightened too much: a
face already lit looked shot with a flash, two dark photos turned noisy, a pale dog's forehead was overexposed. So those are not copied:
- Backlit photos (`open`: wide brightness spread) get deeper blacks and a little local Shadows (`drc-sh`). `autoLiftFaces` opens a RAW face
  that is still in shade with exposure (up to 7 steps of 1/20 stop) and some Shadows. The first version did it with `drc-sh` up to 80:
  Tareq called the faces on 21, 23 and 24 "flat and wierd". Above about 35 it evens out the light on the face itself (24: ratio of its
  lit side to its middle 1.52, Lightroom 1.67; now 1.72). Face brightness alone did not show that: look at faces at full size.
  It needs face boxes, which come from the Mac app; the web version has none.
- A face that is already the lit part of the photo (`autoFaceLit`) reduces the lift. High ISO (from 12800, full at 25600) reduces it only
  slightly now: Tareq found 33 and 35 too dark with a stronger limit. They stay darker than Lightroom's, which looked noisy.
- Two stops up: exposure stops where the brightest details would look overexposed.
- A bright photo with nothing clipped comes down less than half as far.
Error against Lightroom of that first version in the web page with injected face boxes, before -> after: 13 of the 20 closer (backlit 22: 10.5 -> 6.0, 24: 10.7 ->
5.4), three within 0.1, the four above further away on purpose. Of the first six, 04, 12, 16 and 19 are closer, 13 is the same and 02 is
slightly further (5.4 -> 6.1). The rules were chosen while looking at these 26 photos, so this is not an independent test.

Second round, after Tareq asked not to lose anything on the other samples and to go further (2026-12-27). Every slider was moved one step on
all 26 and compared with Lightroom. Two changes helped broadly:
- `dark`: most of the photo is still dark after exposure (median under 0.48) while the brightness spread is wide (a bright sky or window).
  Exposure goes up by up to 6 (0.3 stop) at develop time and Highlights down by up to 20 to hold the bright part. Shadows alone gained
  as much on paper but left grass and skin grey. Leaving one photo out of the fit at a time, 9 improved and 4 got worse with the Shadows
  version. Not at high ISO or around a lit face, and the spread limit (3.2 stops) leaves the approved 21 and 23 as they were.
- Colour: our RAWs were paler than Lightroom's on 25 of 26. Vibrance up by 12, fading out for photos that are colourful already.
  Kaufman et al., "Content-Aware Automatic Photo Enhancement" (CGF 2012), likewise raise saturation by about 20% but leave skin alone;
  Vibrance acts less on saturated colours, and faces were checked at full size.
Tried and dropped: warmer/cooler, tint (no gain); lower Contrast and lighter Blacks (closer on paper, but Tareq asked for blacker blacks);
Highlights down everywhere (as many worse as better). A dark silhouette against the sun (12) comes out a little brighter than Lightroom's.

Third round (2026-12-27): Tareq preferred Lightroom's brighter faces in 21 and 22 and its brighter dogs in 31 and in a new photo, 41, "without
getting the photo to be too noisy". The area map behind Shadows used three scales, the finest 0.25% of the photo's width, so it followed the
light on a face and flattened it above about 35. RAW Auto now sets the hidden `adj-drc-model` to 2: one wide scale (5% of the long side, the
default of darktable's tone equalizer mask), which lifts a face as a unit. Saved edits have no such value and keep the old map. With it:
- a face still in deep shade after the exposure step gets more area Shadows, up to 80, or 95 on model 3;
- 20-35% of the photo near black beside a large bright area lifts area Shadows by up to 35. Not at night (34 went flat), at high ISO or
  around a lit face;
- Model 3 is for the strongest lifts, and happens when the RAW is developed (`rawAreaLift`, `area_lift` in raw_decode.rs): the camera data is
  multiplied in front of the profile, up to 2.4 stops, by one wide map measured against mid grey. Order as in Adobe's DNG SDK (dng_render.cpp:
  exposure, look table, tone curve). It travels with the develop exposure as one number (`fxDevPack`); the shader fills in only while the new
  develop is running, with edits off, or where a RAW can't be developed again. Used when over 45% is near black (41) and for shaded faces,
  except the darkest (75th percentile under 32 of 255 before the lift, as in 21), where it brought out coloured noise.
  Tried first and dropped, both on the finished picture: multiplying after the curve (closed eyes) and undoing the curve around it (eyes open, but
  skin and hair red and purple, face dull: Tareq, "still looks way worse zoomed out and zoomed in"). The profile has bent and clipped those
  colours already. Skin on 22 in Lab a: 19 and 15 with those, 15 now, Lightroom 14, at the same brightness and with a third of the Contrast;
- Color NR goes from 25 up to 75 with the lift, 90 for a face and 60 for the rest on model 3 (100 bleeds colour round beard and teeth) (coloured noise in 21's face: 2.3 -> 1.2, Lightroom 1.7). Only when it is at its default, and
  switching Auto off restores it.
Face brightness, median / 75th percentile: 21 28/48 -> 35/70 (Lightroom 31/57). 22 at full size, 10/25/50/75/90th percentile: 16/29/63/92/104
(Lightroom 15/29/66/96/109). Dogs in 41, median: 21 and 84 (Lightroom 21 and 75). Compare fine detail on full-size renders only: the web
app's quick RAW preview is half size and looks softer than an export.
Tuned while looking at these 27 photos.

### RAW: bringing back burnt lights and black areas (2026-12-28)

Set 3 (24 new RAWs with Lightroom's Auto, never used before) showed three faults on RAW: skies, windows and lamps burnt out, dark streets
went black, and lamp-lit rooms with a shaded face came out too bright. Lightroom takes a photo down and opens it on the RAW data; ours
brightened first and pulled back a finished picture, where the lights were already clipped.

Map model 3 (area Shadows/Highlights in front of the profile's curve) does the same as Lightroom. A search over Exposure, Shadows and Blacks
per photo showed that one setting, Shadows 30 and Highlights 45, is close to the best for nearly all of them. Only Exposure differs, and it
follows from the area Shadows that Auto already chose: `exp = 0.4 * drc-sh - 12.5` (leave-one-out: 0.5 above each photo's own best error).

- Used on photos with very bright areas when Auto would brighten them (the photo or a shaded face), or when they are overexposed already; and
  when an eighth of the photo is black.
- Not used for very bright photos, ISO 25,600 and up, or a face in very deep shade (21), which needs the face lift.
- Night with only a few lights (55) gets half the lift: Lightroom's version is noisy, ours was too dark.
- Faces come out within a few levels of Lightroom's this way, so they get no further lift.
- 21, 22, 23, 24, 31, 33, 35 and 41, which were approved earlier, get the same values as before.
- JPEG of the same kind of scene (62): the sky is held with Highlights and Exposure is left almost alone.

Mean colour error against Lightroom at full render, before and after: 62 12.1 to 3.3, 49 18.9 to 7.9, 50 12.4 to 5.3, 43 10.7 to 6.9,
53 15.5 to 11.9, 56 13.2 to 9.2, 47 11.8 to 9.7. Not solved: 48 (dark dog in front of a sunlit building), 57 (left dark on purpose).

## Smart Auto (2026-12-25)
Turning it off and on reuses the first analysis while the photo, crop, retouching and look are unchanged (last four photos, in memory only).
An analysis in which a model failed is not kept.
`autoSmart()` = overall Auto plus up to three ordinary, editable masks (`smartAuto:true`): the detected person or
animal, the sky, and the background. `autoSmartPlan()` decides from the photo as rendered; an area that looks right
gets no mask. Subject and Background need the desktop models; elsewhere only a clearly blue sky is used.
Tuned by eye on 22 of the training photos. Two rules came from failures seen there: sky that is blown in the
original is never darkened (it turned flat grey), and a subject is lifted mainly with exposure, since Shadows alone
washed out dark fur. Rasters are mapped through crop/rotation before use (`autoSmartRasters`).

## Smart Auto: when the subject mask misses the face (2026-12-28)

Smart Auto used to leave out Auto's face lift whenever it had a subject mask. On a new test photo (a person holding a dog against a bright
sky) the mask held only the dog, so the person came out darker than with plain Auto. `autoFacesIn` now checks that the mask covers the
faces found (faces under half the height of the largest don't count). If it misses one, Auto's own lift stays and the mask adds to it.
The same lift is used when the mask covers the face but the subject as a whole isn't dark enough to need one.
Smart Auto also passes the faces to `mskFocusPick`, so a person with a large face counts as the subject even at the edge of the photo: a selfie
used to be dropped for the smaller people behind.

## Auto follows the look (2026-12-28)

Auto allowed for a look only when the look was picked first. Now `autoMeasure` (the photo, its faces and masks) and `autoFitFor` (values for
the current look) are separate, and `autoFollowLook` runs the second again whenever the look, Strength, a film setting or the print profile
changes while Auto or Smart Auto is on. Tareq chose this over an Auto that ignores the look. It never runs for a saved edit, for Undo, or
after Auto is switched off or the photo is reopened. Sliders and masks changed by hand stay, and a deleted mask stays deleted.
