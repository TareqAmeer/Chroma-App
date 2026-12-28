# Render pipeline (`FXR`, tiled export, preview/loupe)

(moved from CLAUDE.md §3, 2026-09-11 — the two shader bug classes stayed in CLAUDE.md)

Everything is in one file. Key pieces:

- **`FXR` class** — the WebGL2 renderer. 5 shader programs: `lut`, `src`, `blur`,
  `blur_hal`, `comp`. Pipeline per frame:
  1. **lut pass** — full grading chain, in order: [optional **V-Log input transform**
     (`useVlog`): analytic inverse V-Log EOTF + exact V-Gamut→Rec.709 matrix, before anything
     else] → sharpen/clarity unsharp mask (on source pixels) → look LUT → [**HSL mixer**
     (`useHsl`): a 2nd 33³ LUT re-baked on the CPU from `applyHSL()` whenever a band slider
     moves] → `basicAdjust()` (exposure/contrast/WB/etc.) → [**local-adjust masks** (`mskN`):
     up to 8 analytic radial/linear masks passed as vec4 uniform arrays (`MSK_MAX=8`), global-uv mapped via
     `uvOffL/uvScaleL` so preview/loupe/export tiles place them identically; per mask
     exp/con/temp/sat/**Texture** + luminance-range gate + **colour-range gate + skin-tone
     uniformity** (docs/skin-tone.md) + **Amount** (`mskE.w`, one master scale over the finished selection;
     muting rides this slot at 0) + invert. Mask **"type 2" is SHAPELESS** — weight 1 everywhere,
     so the range gates alone select; that is the Colour Range / Luminance Range mask, and for it
     `invert` flips the GATES rather than the shape (inverting a full-frame shape gives zero).
     ⚠️ Texture reuses `srcHP`, the source high-pass hoisted to the top of `main()` and shared with
     the global Sharpen/Clarity, gated on `mskAnyTex` so its 4 extra taps are never paid by
     default] → [**tone curves** (`useCurve`):
     256×1 table baked from monotone-cubic point curves, sampled at texel centers so identity
     is byte-identical]. Each optional stage is gated off (and identity-gated in
     `getFXParams`) by default. ⚠️ **Saturation & vibrance are NOT applied here** — they moved
     to the comp pass (see below). ⚠️ GLSL functions must be DECLARED BEFORE USE — `maskAdjust`
     once referenced `s2lp` above its definition and blacked the whole pipeline.
  2. **emit pass** — computes the halation/bloom *emission* map from the graded image.
  3. **blur passes** — per-channel Gaussian blur of the emission (σ_R ≫ σ_G ≫ σ_B).
  4. **comp pass** — screen-blends bloom+halation, then **grain** (value-noise, see tools/calib/CLAUDE.md’s grain model section), then
     **film artifacts** (procedural dust/hairs + wobbling vertical scratches + warm light leak;
     image-relative coords + a stable seed `fxState.artSeed`/Reshuffle so preview==export, and
     tile renders are byte-identical), then (if a Print profile is selected) a 2nd 3D LUT
     `printLut` via `usePrint`/`setPrintLUT`, then **saturation/vibrance** (`adjSat2`/`adjVib2`),
     then vignette. Order mirrors Dehancer:
     negative → halation → **grain** → **artifacts** → **print** → **grade (sat/vib)** → vignette.
     - ⚠️ **Grain is BEFORE print** (it's in the negative; the print stock then modulates it).
       Identity vs after-print when no print profile is selected.
     - ⚠️ **Saturation/vibrance run AFTER print** on purpose: pulling saturation to 0 must
       collapse the PRINTED pixel to its luma (neutral), not re-tint an already-grey pixel. If
       they ran before print (the old order), a print profile re-tinted neutrals and
       0-saturation no longer matched Dehancer (`tools/calib/*lut print 0 sat*.png`: DH grey→neutral).
- **`render(P,w,h,opts)`** — `opts.glowScale` downsamples the blur buffers (cheap preview);
  `opts.scOverride` forces the sigma-scale (= fullWidth/REF) so a tile/crop blurs with the
  *whole image's* radius; `opts.uvOff/uvScale/seed` keep grain continuous across tiles.
- **Tiled export** (`renderTiled`) — processes huge images in overlapping tiles with a
  halo ≥3σ so peak GPU memory stays tiny and seams are mathematically invisible. The 1:1
  loupe reuses the same mechanism.
- **Preview** renders at `devicePixelRatio` (capped 2×) into a ~1800px backing store, then
  CSS-fits it. The **1:1 loupe** instead renders a native-resolution crop with
  `scOverride=fullWidth/REF` so grain & halation appear at *true export* scale.
- **Buffer pool** (`_initBufs` / `_allocTex`) — scratch buffers are pooled by name + size +
  format; a size, glow-scale or resource change parks the current set instead of deleting it, so
  drag draft ↔ settled frame ↔ 1:1 crop stop reallocating. Idle bytes are LRU-capped
  (`_bufPoolBudget`: 256MB desktop, 48MB memory-constrained); a single buffer over 1/6 of that
  (export-size) is never parked, and an export-size frame (>8MP) or `processToCanvas` empties
  the pool first. `FX._bufStats()` reports live/idle bytes.
- **Full-res zoom = cached 1:1 tiles** (`_fxRenderTiles`) — the crisp view at Full res & zoom>1 is
  ~512px tiles on a fixed grid (origins on multiples of 8 source px, scale quantised to 1/8, so
  every tile sits on one global output grid), rendered offscreen (`render(...,{outFb})`) a
  region at a time with renderTiled's halo, cut out with `copyTarget` (blit) and presented with
  `presentTiles`. Keyed by `_fxRecipeKey` (a generation bumped by every non-view-only
  `renderPreview` + a params fingerprint) and the output scale; pan/zoom settles go through
  `fxRenderPreviewViewOnly` so they reuse tiles. A pan settle renders only newly exposed tiles
  (`fxPanTilesTick` fills them during the drag too). Lens/NR/deconv/depth/tilt-shift/tonemap
  fall back to the single-crop render. The coarse 2560px underlay behind it is rebuilt offscreen
  on idle after the crisp frame (`_fxRebuildFullBase`), never synchronously. In the Mac app the still view is a
  separate copy (`fxCrispDraw`) that sits BELOW the zoom wrapper, so every opaque canvas in the wrapper, the underlay
  included, must be transparent while the copy is on (`test/still_zoom_sharpness.mjs`).

## Spektra grain and halation (second style)

Grain and Halation each have a **Spektra** switch (`tg-grain-spk`, `tg-hal-spk`; `P.grain.spektra`,
`P.halation.spektra`). Off is Classic: every Classic pass, constant and golden is byte-identical.

- **Halation** (`_spektraHalation`) runs *before* the look: decode to linear, scatter, three reflections off
  the film base, renormalise, re-encode, and the lut pass reads the result (`lutSrc='spkTmp'`). It is placed
  after the skin/colour gates so masks still select on the photo's own colours. Bloom is unaffected.
- **Grain** stays in the comp pass at the Classic position. Sigma comes from a per-stock table against output
  level, measured from spektrafilm, so it peaks in the midtones and is gone in paper white.
- All lengths are micrometres on the film (`spkGeom`): the Film format select sets the film width for both.
- Tiles must overlap by `spkReach` (used by `renderTiled` and `_fxTileHaloOut`).
- `fxStyleForLook` switches both on with a `spektra_*` look and restores the Classic values afterwards.
- Checked by `test/spektra_style.mjs` and the `spektra` export recipe.
- **Film sharpness** (`_spektraSharp`, `sl-hal-sh`, 50 = the film) follows the halation: the inhibitors development releases
  diffuse 20 um, so edges gain contrast. Tables `c`/`m` in `SPEKTRA_STOCKS`. Default 0, so edits saved earlier are unchanged.
- Not modelled: spektrafilm's scanner unsharp mask.

## Film exposure, development and paper

`sl-film-ev`, `sel-film-dev`, `sel-film-paper` (Looks, only with a `spektra_*_v2` look) rebuild the 33³ look table, so nothing in the
shader changes: `filmDevelop` runs spektrafilm's film and print model over the grid (tables `vendor/film`, 15 to 25 ms). `filmKey` is
`''` at the default settings and the baked look is then used byte for byte. Two choices of ours: the print is always corrected so
mid-grey stays neutral and equally bright (as a lab does), and slides are pushed around mid-grey. Pull is assumed to be the
inverse of the measured push. Grain does not change with push. Checked by `test/unit/film_dev.test.mjs` against spektrafilm
(`test/fixtures/film_check.json`) and by `test/film_development.mjs`.

## Diffusion filter

`sel-diffusion` / `sl-diffusion-a` in Effects (`P.diffusion`, `_diffusion`, tables `FXR.DIF`): spektrafilm's four filters as sums of
Gaussians, in linear light, before the Spektra halation. Scatter wider than 128 um comes from a 512px copy of the whole photo. A crop
or tile can't make that copy itself, so its caller runs `prepDiffusion` on the whole photo first. Clipped light counts as 2 stops
brighter, or lamps would turn grey. Checked by `test/diffusion_filter.mjs`.
