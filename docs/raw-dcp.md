# RW2/RAW + DCP camera-profile pipeline

Deep-dive on RAW decoding and the DCP colour pipeline. Load this when touching `loadRw2`, `bakeDcpLUT`, or anything under `desktop/src-tauri/src/raw_decode.rs`.

## 7. RW2 / RAW + DCP camera-profile pipeline

- Decoder: `libraw-wasm@1.6.0` (LibRaw 0.22.1; vendored, sha512-verified, see `vendor/libraw/README.md`). Lazy `import()` on first RW2
  load. `.RAW` extension also accepted (some Panasonic modes write RW2 data as `.RAW`).
- `loadRw2()` → `raw.imageData()` returns an **object** `{width,height,colors,bits,data}`,
  not a flat array (was an all-black bug). Orientation honored (`userFlip:-1`).
- **DCP profiles**: a "RAW profile" dropdown (default Camera Standard) applies Adobe DCPs
  from `vendor/dcp/` so RW2 colour ≈ Lightroom. Decode switches to linear 16-bit camera RGB;
  a 65³ LUT baked from the DCP is applied per pixel.
- **The DCP bake follows the Adobe DNG-SDK/RawTherapee structure exactly** (verified against
  RT's `rtengine/dcp.cc`/`curves.h` source): FM1 → XYZ(D50) → linear ProPhoto →
  2^(ev+BaselineExposureOffset) → LookTable (TABLE-INDEX clamps only, values extended-range)
  → **hue-preserving Adobe RGBTone tone curve** (curve on max+min channel, median
  interpolated — NEVER per-channel, which crushes/over-saturates shadows) → ProPhoto→sRGB.
  **NO black subtraction and no early [0,1] ceilings anywhere** — the S9 DCPs carry
  `DefaultBlackRender=None` (renderer black subtraction is spec-forbidden) and the
  ProfileToneCurve has its own shadow toe.
- Correction constants are near-identity and **not ISO-dependent**: `dcpFit` returns
  `{ev:0.0, gr:0.9860, gb:0.9783}` — fitted in `tools/calib/dcp_native_fit.py` against 5 LR
  reference TIFFs on the NATIVE (rawler) decode, with shadow-skin patches in the loss/gate.
- A final **hue/sat/value-gated residual lift** closes the last LR gap (bright saturated COOL
  regions — blue sky — rendered ~7/255 darker; skin/water/shadows sit outside the gates and
  are untouched). Fitted in `tools/calib/dcp_residual_tone.py` → `tools/calib/dcp_sky_gate.json`, baked
  as constants at the end of `bakeDcpLUT` in final sRGB-gamma space (the measurement space).
  ⚠️ A 1D tone curve CANNOT express this residual — sky and water share hue AND luma; only
  saturation separates them (0.30 vs 0.13). Don't refit it as a tone/exposure tweak.
  ⚠️ The old ISO-dependent fudges (`ev=-0.819-0.17x`, `black=0.04`, native
  `WHITE_LEVEL_MATCH=2.334`) existed only to bend a **mis-linearized libraw-wasm decode**
  (it carries LibRaw's BT.709 curve) toward LR at midtones — they crushed
  shadows by design. Never reintroduce a "black" term: fix linearity instead.
- The desktop shell decodes natively (`desktop/src-tauri/src/raw_decode.rs`): rawler
  `apply_scaling` (per-CFA black/white) + `PPGDemosaic` + libraw WB convention (min mult = 1).
  The browser/wasm path undoes libraw-wasm's BT.709 output curve exactly (`rec709Linear`) before
  the DCP LUT; until 2026-12-26 a fitted power law stood there and was wrong at both ends.
- Auto's exposure on a RAW is baked into the LUT over a `wide` decode: see "RAW: Auto's exposure at
  develop time" in `auto-enhance-model-decision.md`. The same develop can lift dark areas first (`rawAreaLift` / `area_lift`; keep the two alike).
- ⚠️ DNG/DCP gotchas: LookTable layout is `[val][hue][sat]`; V axis is sRGB-encoded when
  `LookTableEncoding=1`; rawpy 0.21 mis-decodes the DC-S9 (wrong white level) — the Python
  harness reads dumps from `desktop/src-tauri/examples/dump_rw2.rs` (native pipeline,
  `cargo run --release --example dump_rw2 -- in.RW2 out.bin 8`).
- ⚠️ Memory: terminate the libraw worker after each decode (it leaked ~0.5–1GB shared wasm
  memory per file). Per-file try/catch + readable error strings already in place.
- Web libraw decoding has a 180-second deadline per worker (`withRawDecodeTimeout`), covering
  open, metadata, and imageData. A stalled worker is terminated and the import reports a browser-decoder timeout
  with a desktop-app alternative. Native desktop decoding is not subject to this deadline.
- Browser path with no bundled DCP (CHR-250): `loadRw2` reads make/model from the file header
  (`rawSniffMakeModel`) and decodes ONCE, straight to the LibRaw sRGB fallback, with no
  throw-away linear decode first. libraw-wasm 1.1.2's `open()` freed its copy of the file while
  LibRaw still read from it in `imageData()` (use-after-free: IIQ edge noise, call-order-dependent
  pixels). Fixed by the upgrade to 1.6.0. Its linear output is bit-identical to 1.1.2's for every
  non-IIQ sample, so the `GAIN`/`PW` linearisation still holds. Details: raw-camera-coverage.md,
  notes 2, 4 and 5.
- **When the user says "doesn't match Lightroom", FIRST ask what's rendering the comparison
  image** — macOS Preview of a `.RAW` shows the camera's embedded JPEG (warmer/darker), not
  the real RAW render.

---

