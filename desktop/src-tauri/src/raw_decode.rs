// Native RW2 decode for the desktop shell: rawler gives us raw (un-demosaiced) Bayer sensor
// data + metadata; we use rawler's OWN maintained ops for the physically-calibrated steps —
// apply_scaling() (per-CFA black/white-level normalization, the same code dnglab/RapidRAW
// ship on) and PPGDemosaic (Pattern-Pixel-Grouping, far better edge behaviour than the old
// hand-rolled 3x3 bilinear) — then apply camera white balance with LibRaw's documented
// convention and hand linear 16-bit interleaved RGB to the JS DCP pipeline
// (chromasmith-22.html's bakeDcpLUT/applyDcpLUT).
//
// LibRaw scale convention replicated here (dcraw scale_colors, stable for decades):
//   pre_mul normalized so its MINIMUM element is 1.0 (green for Panasonic),
//   scale_mul[c] = pre_mul[c] * 65535/(white - black)
// rawler's apply_scaling gives exactly (v-black)/(white-black) in 0..1 (≡ the 65535 scale),
// so multiplying by min-normalized WB afterwards reproduces libraw's absolute levels with
// no fudge factor. (The old WHITE_LEVEL_MATCH=2.334 eyeball constant is gone; any remaining
// GLOBAL exposure offset vs Lightroom is a fitted constant in the JS dcpFit, refitted against
// this decode — see tools/calib/dcp_dual_fit.py.)
use rawler::decoders::RawDecodeParams;
use rawler::imgop::sensor::bayer::ppg::PPGDemosaic;
use rawler::imgop::sensor::bayer::Demosaic;
use rawler::pixarray::PixF32;
use rawler::rawimage::RawPhotometricInterpretation;
use rawler::rawsource::RawSource;
use rayon::prelude::*;
use serde::Serialize;

use crate::rawdenoise;

#[derive(Serialize)]
pub struct DecodedRaw {
    pub width: u32,
    pub height: u32,
    pub iso: u32,
    /// EXIF camera make (e.g. "Panasonic") — used by main.rs to decide whether a requested
    /// DCP LUT is even applicable (the bundled profiles are Panasonic DC-S9 only; applying
    /// them to a different sensor's data would silently produce wrong colors, not an error).
    pub make: String,
    /// Whether auto lens-profile distortion correction was ACTUALLY applied on this decode
    /// (ground truth from lens_correct::correct_distortion's return value) — not merely
    /// requested. False whenever auto_lens was off, or on but no profile matched.
    pub lens_applied: bool,
    /// interleaved RGB, u16 per channel, linear (no gamma), camera-white-balanced — same shape
    /// as libraw-wasm's imageData().data under dcpSettings.
    #[serde(skip)]
    pub rgb16: Vec<u16>,
    /// This shot's XYZ(D65)->camera-RGB matrix (see `DemosaicOut::xyz_to_cam`'s doc comment for
    /// where it comes from) — carried through to here so `srgb_rgba` (docs/ROADMAP.md's R8) can
    /// render un-DCP'd cameras in real per-camera colour instead of raw camera-native primaries.
    /// All-zero when unavailable, same sentinel the High-tier denoiser already checks for.
    #[serde(skip)]
    pub xyz_to_cam: rawdenoise::Mat3,
}

/// Output of the expensive, parameter-independent half of the decode (steps 1-4: black/white
/// scaling, WB, clip-to-white, demosaic, u16 pack — everything BEFORE orientation and the
/// quality passes). Only `demosaic_algo` affects these pixels, so the two-phase decode's
/// refine (fast=false) can reuse the fast pass's result instead of re-running the whole
/// demosaic — previously refine() redid scaling+WB+full PPG on the identical bytes purely to
/// add the NR passes, doubling the demosaic cost of every RAW open.
struct DemosaicOut {
    rgb16: Vec<u16>, // pre-orientation, pre-cleanup interleaved u16 RGB
    w: usize,
    h: usize,
    iso: u32,
    make: String,
    model: String,
    orientation: u16,
    lens_model_meta: Option<String>, // rawler's own lens fields, resolved at demosaic time
    focal_meta: Option<f32>,         // (the byte-level EXIF fallback still runs later if these are None)
    /// This shot's resolved XYZ(D50)->camera-RGB matrix (rawler's `RawImage.xyz_to_cam`, rows
    /// 0..3 — the 4th RGBE row is unused on this 3-channel Bayer sensor). Captured here
    /// (post-decode, pre-scaling) rather than re-derived later — it's per-file metadata, not
    /// something that can be recomputed from the pixel data. Used only by the High-tier
    /// denoiser (rawdenoise::camera_rec2020_matrices) to convert into/out of the linear
    /// Rec.2020 space that model expects; the existing JS DCP colour pipeline is untouched.
    xyz_to_cam: rawdenoise::Mat3,
}

/// Native (Rust) RAW noise-reduction tier, replacing the old `native_nr: bool`. `Off` and `Fast`
/// are UNCHANGED from every prior release (Fast = today's shadow + chroma-wavelet passes, byte-
/// identical); `High` additionally runs the RawNIND UtNet2 neural denoiser
/// (rawdenoise::denoise_frame_high) — 25-90s at 24MP on an Intel Mac (measured; see
/// examples/denoise_probe.rs), so it is NEVER selected automatically by the two-phase fast/
/// refine decode (see decode_rw2_bytes's `fast` handling below) — only by an explicit user
/// action or at export. See the denoiser design doc's §A4 for the full two-tier UX rationale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NrTier {
    Off,
    Fast,
    /// Interactive-open tier: only the chroma-wavelet pass runs (the visually dominant, always-on
    /// colour-noise cleanup, like Lightroom's default colour NR). Shadow NR, false-colour
    /// suppression and hue defringe are DEFERRED to export / the manual "Full cleanup" toggle —
    /// callers that want the complete result (export, batch cache, thumbnails) pass Fast.
    Chroma,
    High
}

impl NrTier {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "fast" => Some(Self::Fast),
            "chroma" => Some(Self::Chroma),
            "high" => Some(Self::High),
            _ => None
        }
    }

    /// True for the interactive chroma-only tier: shadow NR, false-colour suppression and hue
    /// defringe are skipped (deferred to export / the manual toggle).
    fn defers_cleanup(self) -> bool {
        self == Self::Chroma
    }

    /// CS_NR_TIER overrides whatever the caller requested — the same diagnostic-escape-hatch
    /// pattern as CS_DEMOSAIC/CS_NO_CHROMA_NR, so the calib harness (dump_rw2.rs) can force a
    /// tier without every call site needing its own env-var plumbing. Unset in normal use, so
    /// default behavior (whatever the caller requested) is unchanged.
    fn resolve(requested: Self) -> Self {
        std::env::var("CS_NR_TIER").ok().and_then(|v| Self::parse(&v)).unwrap_or(requested)
    }
}

/// Single-slot cache handing the fast pass's demosaic to the immediately-following refine.
/// Keyed on a full hash of the RAW bytes + the demosaic algorithm; the refine TAKES the slot
/// (no second full-frame copy), so a cache entry serves exactly one refine.
static DEMOSAIC_CACHE: std::sync::Mutex<Option<(u64, DemosaicOut)>> = std::sync::Mutex::new(None);

/// Full-bytes hash of a RAW file (tens of ms on a 30MB RW2). Computed ONCE per request: main.rs's
/// decode_raw_v2 needs it for its own decode-memo key too, and hands it down via `RawInput`
/// instead of letting every cache layer re-hash the same 30MB.
pub fn raw_bytes_hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    // Identity of a file for the IN-PROCESS decode caches only (never persisted, never compared across runs). Hashing every
    // byte of a 60-90MB RAW cost 50-150ms on every open and bought nothing a length + head + tail + 256 evenly spaced 4KB
    // samples does not: two different RAW frames that agree on all of those (sensor noise included) do not exist in practice,
    // and an edited-in-place file changes length or the header/tail it carries.
    const SAMPLE: usize = 4096;
    bytes.len().hash(&mut h);
    if bytes.len() <= 512 * SAMPLE {
        bytes.hash(&mut h);
    } else {
        bytes[..64 * SAMPLE].hash(&mut h);
        bytes[bytes.len() - 64 * SAMPLE..].hash(&mut h);
        let span = bytes.len() - 128 * SAMPLE;
        for i in 0..256usize {
            let at = 64 * SAMPLE + span / 256 * i;
            bytes[at..at + SAMPLE].hash(&mut h);
        }
    }
    h.finish()
}

fn demosaic_cache_key(bytes_hash: u64, demosaic_algo: &str, film_source: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes_hash.hash(&mut h);
    demosaic_algo.hash(&mut h);
    film_source.hash(&mut h);
    h.finish()
}

fn prepared_cache_key(bytes_hash: u64, film_source: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    "prepared".hash(&mut h);
    bytes_hash.hash(&mut h);
    film_source.hash(&mut h);
    h.finish()
}

/// The RAW bytes of one request plus what the caller already knows about them: `hash` is
/// `raw_bytes_hash(bytes)` (computed once by the caller), `shared` lets rawler read an
/// already-owned buffer (a Library open's `std::fs::read`) instead of copying the whole file
/// again inside `RawSource::new_from_slice`.
pub struct RawInput<'a> {
    pub bytes: &'a [u8],
    pub shared: Option<&'a std::sync::Arc<Vec<u8>>>,
    pub hash: u64,
    /// Keep what the sensor recorded above white, for a LUT that has Exposure baked in: clipped sites are rebuilt from
    /// their neighbours instead of whitened, and everything is scaled by `WIDE_SCALE` to fit. The caller must give
    /// `hash` a different value than for the ordinary decode of the same file (see `wide_hash`).
    pub wide: bool,
}

/// 1.0 (white) lands here in a `wide` decode.
pub const WIDE_SCALE: f32 = 0.5;
/// Every decode cache keys on `RawInput.hash`, so this alone keeps the two kinds of decode apart.
pub fn wide_hash(hash: u64) -> u64 { hash ^ 0x5769_6465_4465_7600 }

impl<'a> RawInput<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, shared: None, hash: raw_bytes_hash(bytes), wide: false }
    }
}

/// Parameter-independent first half of a decode (rawler parse, black/white scaling, WB,
/// clip-to-white) — everything both the half-resolution first picture and the full demosaic
/// start from. Bayer data stays un-demosaiced here.
enum PreparedPixels {
    Cfa { pixels: Vec<f32>, cfa_config: rawler::rawimage::CFAConfig },
    /// Already full RGB per pixel (LinearRaw DNG): interleaved, WB applied.
    Linear { pixels: Vec<f32> },
}

struct Prepared {
    px: PreparedPixels,
    w: usize,
    h: usize,
    crop_rect: Option<rawler::imgop::Rect>,
    iso: u32,
    make: String,
    model: String,
    orientation: u16,
    lens_model_meta: Option<String>,
    focal_meta: Option<f32>,
    xyz_to_cam: rawdenoise::Mat3,
}

/// Single-slot hand-off from a half-resolution first picture (`decode_rw2_half`) to the full
/// decode JS requests right after it: the full pass TAKES the prepared Bayer data instead of
/// re-running rawler's parse + scaling + WB. Moved, never cloned.
static PREPARED_CACHE: std::sync::Mutex<Option<(u64, Prepared)>> = std::sync::Mutex::new(None);

/// Translate the explicit alternate-method selection into the algorithms supported by the
/// pinned `demosaic` crate. PPG stays on rawler's existing default path; this deliberately does
/// not accept RawTherapee methods that the pinned backend does not implement.
fn alternate_demosaic_algorithm(choice: &str) -> Option<demosaic::Algorithm> {
    use demosaic::Algorithm;
    match choice {
        "ahd" => Some(Algorithm::Ahd),
        "vng" => Some(Algorithm::Vng),
        "mhc" => Some(Algorithm::Mhc),
        "markesteijn1" => Some(Algorithm::Markesteijn1),
        "markesteijn3" => Some(Algorithm::Markesteijn3),
        _ => None,
    }
}

/// Reject algorithms on unsupported CFA families before invoking the crate, so a user-selected
/// method produces an actionable error rather than a backend-specific failure.
fn validate_demosaic_cfa(choice: &str, cfa: &rawler::CFA) -> Result<(), String> {
    let supported = match choice {
        "ahd" | "vng" | "mhc" => (cfa.width, cfa.height) == (2, 2),
        "markesteijn1" | "markesteijn3" => is_xtrans_cfa(cfa),
        _ => true,
    };
    if supported {
        Ok(())
    } else {
        let family = if choice.starts_with("markesteijn") {
            "X-Trans"
        } else {
            "Bayer"
        };
        Err(format!(
            "{choice} demosaic supports {family} CFA only; this file uses {}x{} CFA",
            cfa.width, cfa.height
        ))
    }
}

/// Rawler represents CFA identity as a repeating color tile, not a sensor-family enum. Accept
/// the Fuji X-Trans tiles in its pinned camera database under phase shifts and
/// rotations/reflections; dimensions alone also admit unrelated 6x6 layouts that Markesteijn
/// does not promise to support.
fn is_xtrans_cfa(cfa: &rawler::CFA) -> bool {
    const XTRANS_TILES: [&str; 5] = [
        "RBGBRGGGRGGBGGBGGRBRGRBGGGBGGRGGRGGB",
        "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG",
        "GGRGGBGGBGGRBRGRGBGGBGGRGGRGGBRBGBRG",
        "GRBGBRBGGRGGRGGBGGGBRGRBRGGBGGBGGRGG",
        "GBGGRGRGRBGBGBGGRGGRGGBGBGBRGRGRGGBG",
    ];
    if (cfa.width, cfa.height) != (6, 6) {
        return false;
    }
    for tile in XTRANS_TILES {
        for mirror in [false, true] {
            for turns in 0..4 {
                for row_phase in 0..6 {
                    for col_phase in 0..6 {
                        let mut matches = true;
                        'cells: for row in 0..6 {
                            for col in 0..6 {
                                let (mut r, mut c) =
                                    ((row + row_phase) % 6, (col + col_phase) % 6);
                                if mirror {
                                    c = 5 - c;
                                }
                                for _ in 0..turns {
                                    (r, c) = (c, 5 - r);
                                }
                                let expected = match tile.as_bytes()[r * 6 + c] {
                                    b'R' => 0,
                                    b'G' => 1,
                                    b'B' => 2,
                                    _ => unreachable!("Rawler X-Trans tiles use RGB channels"),
                                };
                                if cfa.color_at(row, col) != expected {
                                    matches = false;
                                    break 'cells;
                                }
                            }
                        }
                        if matches {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Map rawler's decoded CFA into the pinned demosaicer's CFA descriptor. Keep the existing
/// explicit Bayer name mapping, and translate X-Trans from rawler's actual 6x6 color indices;
/// guessing a generic Fuji pattern would produce wrong colors for shifted/variant CFAs.
fn alternate_demosaic_cfa(cfa: &rawler::CFA, choice: &str) -> Result<demosaic::CfaPattern, String> {
    use demosaic::{CfaPattern, Channel};
    match (cfa.width, cfa.height) {
        (2, 2) => match cfa.name.as_str() {
            "RGGB" => Ok(CfaPattern::bayer_rggb()),
            "BGGR" => Ok(CfaPattern::bayer_bggr()),
            "GRBG" => Ok(CfaPattern::bayer_grbg()),
            "GBRG" => Ok(CfaPattern::bayer_gbrg()),
            other => Err(format!("unsupported Bayer CFA pattern '{other}' for {choice}")),
        },
        (6, 6) => {
            let mut pattern = [Channel::Green; 36];
            for row in 0..6 {
                for col in 0..6 {
                    pattern[row * 6 + col] = match cfa.color_at(row, col) {
                        0 => Channel::Red,
                        1 => Channel::Green,
                        2 => Channel::Blue,
                        other => return Err(format!(
                            "unsupported X-Trans CFA color index {other} at ({row},{col}) for {choice}"
                        )),
                    };
                }
            }
            Ok(CfaPattern::xtrans(pattern))
        }
        _ => Err(format!(
            "{choice} supports only 2x2 Bayer or 6x6 X-Trans CFA, got {}x{}",
            cfa.width, cfa.height
        )),
    }
}

#[cfg(test)]
mod alternate_demosaic_backend_tests {
    use super::{alternate_demosaic_algorithm, alternate_demosaic_cfa, validate_demosaic_cfa};
    use demosaic::{Algorithm, CfaPattern, Channel};

    #[test]
    fn only_backend_implemented_choices_are_accepted() {
        for (name, expected) in [
            ("ahd", Algorithm::Ahd),
            ("vng", Algorithm::Vng),
            ("mhc", Algorithm::Mhc),
            ("markesteijn1", Algorithm::Markesteijn1),
            ("markesteijn3", Algorithm::Markesteijn3),
        ] {
            assert_eq!(alternate_demosaic_algorithm(name), Some(expected));
        }
        for unsupported in ["amaze", "rcd", "dcb", "lmmse", "vng4", "bilinear", ""] {
            assert_eq!(alternate_demosaic_algorithm(unsupported), None, "{unsupported}");
        }
    }

    #[test]
    fn cfa_mapping_preserves_rawlers_6x6_color_indices() {
        // rawler concatenates rows, rather than repeating the first six characters.
        // Distinct rows also catch swapped row/column indices in our mapping.
        let rawler_cfa = rawler::CFA::new(concat!(
            "RGBGGR", "BGGGRG", "BGGRGB", "GGRGBG", "GRGBGG", "RGBGGR"
        ));
        let expected = [
            Channel::Red, Channel::Green, Channel::Blue, Channel::Green, Channel::Green, Channel::Red,
            Channel::Blue, Channel::Green, Channel::Green, Channel::Green, Channel::Red, Channel::Green,
            Channel::Blue, Channel::Green, Channel::Green, Channel::Red, Channel::Green, Channel::Blue,
            Channel::Green, Channel::Green, Channel::Red, Channel::Green, Channel::Blue, Channel::Green,
            Channel::Green, Channel::Red, Channel::Green, Channel::Blue, Channel::Green, Channel::Green,
            Channel::Red, Channel::Green, Channel::Blue, Channel::Green, Channel::Green, Channel::Red,
        ];
        assert_eq!(
            alternate_demosaic_cfa(&rawler_cfa, "markesteijn3"),
            Ok(CfaPattern::xtrans(expected))
        );
    }

    #[test]
    fn alternate_algorithms_report_cfa_family_mismatch() {
        let bayer = rawler::CFA::new("RGGB");
        let xtrans = rawler::CFA::new(concat!(
            "RBGBRG", "GGRGGB", "GGBGGR", "BRGRBG", "GGBGGR", "GGRGGB"
        ));
        let arbitrary_six_by_six = rawler::CFA::new(concat!(
            "RGBGGR", "BGGGRG", "BGGRGB", "GGRGBG", "GRGBGG", "RGBGGR"
        ));
        assert!(validate_demosaic_cfa("ahd", &bayer).is_ok());
        assert!(validate_demosaic_cfa("vng", &bayer).is_ok());
        assert!(validate_demosaic_cfa("mhc", &bayer).is_ok());
        assert!(validate_demosaic_cfa("markesteijn1", &xtrans).is_ok());
        assert!(validate_demosaic_cfa("markesteijn3", &xtrans).is_ok());
        assert!(validate_demosaic_cfa("markesteijn1", &arbitrary_six_by_six)
            .unwrap_err()
            .contains("X-Trans CFA only"));
        assert!(validate_demosaic_cfa("markesteijn3", &bayer)
            .unwrap_err()
            .contains("X-Trans CFA only"));
        assert!(validate_demosaic_cfa("ahd", &xtrans)
            .unwrap_err()
            .contains("Bayer CFA only"));
    }

    #[test]
    fn rawler_fuji_xtrans_tiles_are_recognized_without_accepting_arbitrary_six_by_six() {
        for tile in [
            "RBGBRGGGRGGBGGBGGRBRGRBGGGBGGRGGRGGB",
            "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG",
            "GGRGGBGGBGGRBRGRGBGGBGGRGGRGGBRBGBRG",
            "GRBGBRBGGRGGRGGBGGGBRGRBRGGBGGBGGRGG",
            "GBGGRGRGRBGBGBGGRGGRGGBGBGBRGRGRGGBG",
        ] {
            let cfa = rawler::CFA::new(tile);
            assert!(validate_demosaic_cfa("markesteijn1", &cfa).is_ok(), "{tile}");
        }
        let arbitrary = rawler::CFA::new(concat!(
            "RGBGGR", "BGGGRG", "BGGRGB", "GGRGBG", "GRGBGG", "RGBGGR"
        ));
        assert!(validate_demosaic_cfa("markesteijn1", &arbitrary).is_err());
    }

    #[test]
    fn markesteijn_algorithms_render_xtrans_input() {
        let cfa = CfaPattern::xtrans_default();
        // The pinned Markesteijn implementation needs at least 64x64 input pixels.
        let (width, height) = (64, 64);
        let input = vec![0.5f32; width * height];
        for algorithm in [Algorithm::Markesteijn1, Algorithm::Markesteijn3] {
            let mut output = vec![0.0f32; 3 * width * height];
            demosaic::demosaic(&input, width, height, &cfa, algorithm, &mut output)
                .expect("supported X-Trans Markesteijn algorithm");
            assert_eq!(output.len(), 3 * width * height);
            assert!(output.iter().all(|value| value.is_finite()));
        }
    }
}

fn decode_and_demosaic(input: &RawInput, demosaic_algo: &str, film_source: bool) -> Result<DemosaicOut, String> {
    demosaic_prepared(prepare_raw(input, film_source)?, demosaic_algo)
}

/// Sub-stage timing for the decode internals (CS_DIAG_RAW_STAGES, same switch as the outer
/// stage lines in decode_rw2_bytes_film).
fn sub_stage(name: &str, started: &mut std::time::Instant) {
    if std::env::var_os("CS_DIAG_RAW_STAGES").is_some() {
        crate::diag::log("info", format!("RAW_DIAG stage={} duration_ms={}", name, started.elapsed().as_millis()));
    }
    *started = std::time::Instant::now();
}

/// Raises a channel that hit the sensor's limit (white balance `wb`, smallest 1) to at least the cube-root mean of the other two
/// ("opposed" reconstruction, as in darktable), so clipped cloud is neutral instead of pink. All three at the limit: neutral.
/// Mirrors rawWideInput() in chromasmith-22.html.
fn rebuild_clipped(v: [f32; 3], wb: [f32; 3]) -> [f32; 3] {
    let clipped: [bool; 3] = std::array::from_fn(|c| v[c] >= 0.97 * wb[c]);
    if clipped == [false; 3] {
        return v;
    }
    if clipped == [true; 3] {
        return [v[0].max(v[1]).max(v[2]); 3];
    }
    std::array::from_fn(|c| {
        if !clipped[c] {
            return v[c];
        }
        let m = (v[(c + 1) % 3].cbrt() + v[(c + 2) % 3].cbrt()) / 2.0;
        v[c].max(m * m * m)
    })
}

/// `rebuild_clipped` over a mosaic, one 2x2 cell at a time (the greens are averaged for the estimate), then `WIDE_SCALE`.
/// A mosaic that isn't 2x2 (X-Trans) keeps the ordinary clip at white.
fn rebuild_clipped_wide(pixels: &mut [f32], w: usize, cfa: &rawler::cfa::CFA, wb: [f32; 3]) {
    let site: [usize; 4] = std::array::from_fn(|k| match cfa.color_at(k / 2, k % 2) { 3 => 1, c => c });
    let bayer = (cfa.width, cfa.height) == (2, 2) && site.iter().filter(|&&c| c == 1).count() == 2 && site.contains(&0) && site.contains(&2);
    if !bayer {
        pixels.par_iter_mut().for_each(|v| *v = v.min(1.0) * WIDE_SCALE);
        return;
    }
    pixels.par_chunks_mut(2 * w).for_each(|rows| {
        if rows.len() == 2 * w {
            let (top, bot) = rows.split_at_mut(w);
            for x in (0..w - w % 2).step_by(2) {
                let cell = [top[x], top[x + 1], bot[x], bot[x + 1]];
                if !(0..4).any(|k| cell[k] >= 0.97 * wb[site[k]]) {
                    continue;
                }
                let mut v = [0f32; 3];
                for k in 0..4 {
                    v[site[k]] += cell[k] * if site[k] == 1 { 0.5 } else { 1.0 };
                }
                let r = rebuild_clipped(v, wb);
                let all = r[0] == r[1] && r[1] == r[2];
                let put = |k: usize| {
                    let c = site[k];
                    if all || cell[k] >= 0.97 * wb[c] { cell[k].max(r[c]) } else { cell[k] }
                };
                (top[x], top[x + 1], bot[x], bot[x + 1]) = (put(0), put(1), put(2), put(3));
            }
        }
        for v in rows {
            *v *= WIDE_SCALE;
        }
    });
}

/// Gives a denoised frame the local colour of the frame it came from. The High model drifts on bright scenes (on a hazy beach: dark areas up
/// to 2.6x too light, blue sky 5% short of red and green); one gain per channel can't undo that. This is a fast guided filter (He & Sun
/// 2015) of the difference, guided by the clean frame: per channel, a line fitted over about 72 px says how far off a value is there. Edges and
/// the removed noise stay as they are, because only averages of the noisy frame are used.
fn match_local_colour(noisy: &[u16], clean: &mut [u16], w: usize) {
    const S: usize = 8; // statistics on 8x8 block means
    const R: usize = 4; // window radius in blocks
    const EPS: f32 = 1e-5;
    let h = if w == 0 { 0 } else { clean.len() / (3 * w) };
    if h == 0 || noisy.len() != clean.len() {
        return;
    }
    let (bw, bh) = (w.div_ceil(S), h.div_ceil(S));
    let blocks = |px: &[u16]| -> Vec<[f32; 3]> {
        let mut out = vec![[0f32; 3]; bw * bh];
        out.par_chunks_mut(bw).enumerate().for_each(|(by, row)| {
            for (bx, o) in row.iter_mut().enumerate() {
                let (mut sum, mut n) = ([0u64; 3], 0u64);
                for y in by * S..((by + 1) * S).min(h) {
                    for x in bx * S..((bx + 1) * S).min(w) {
                        for c in 0..3 {
                            sum[c] += px[(y * w + x) * 3 + c] as u64;
                        }
                        n += 1;
                    }
                }
                *o = std::array::from_fn(|c| (sum[c] as f64 / n as f64 / 65535.0) as f32);
            }
        });
        out
    };
    // Mean over the (2R+1)^2 window, smaller at the frame's edges.
    let blur = |v: &[[f32; 3]]| -> Vec<[f32; 3]> {
        let pass = |v: &[[f32; 3]], across: bool| -> Vec<[f32; 3]> {
            let mut out = vec![[0f32; 3]; bw * bh];
            out.par_chunks_mut(bw).enumerate().for_each(|(y, row)| {
                for (x, o) in row.iter_mut().enumerate() {
                    let (at, len) = if across { (x, bw) } else { (y, bh) };
                    let (lo, hi) = (at.saturating_sub(R), (at + R).min(len - 1));
                    for k in lo..=hi {
                        let s = if across { v[y * bw + k] } else { v[k * bw + x] };
                        for c in 0..3 {
                            o[c] += s[c];
                        }
                    }
                    *o = o.map(|t| t / (hi - lo + 1) as f32);
                }
            });
            out
        };
        pass(&pass(v, true), false)
    };
    let zip = |a: &[[f32; 3]], b: &[[f32; 3]], f: fn(f32, f32) -> f32| -> Vec<[f32; 3]> {
        a.iter().zip(b).map(|(a, b)| std::array::from_fn(|c| f(a[c], b[c]))).collect()
    };
    let g = blocks(clean);
    let d = zip(&blocks(noisy), &g, |n, g| n - g);
    let (mg, md, gg, gd) = (blur(&g), blur(&d), blur(&zip(&g, &g, |a, b| a * b)), blur(&zip(&g, &d, |a, b| a * b)));
    let slope: Vec<[f32; 3]> = (0..bw * bh)
        .map(|i| std::array::from_fn(|c| (gd[i][c] - mg[i][c] * md[i][c]) / ((gg[i][c] - mg[i][c] * mg[i][c]).max(0.0) + EPS)))
        .collect();
    let offset: Vec<[f32; 3]> = (0..bw * bh).map(|i| std::array::from_fn(|c| md[i][c] - slope[i][c] * mg[i][c])).collect();
    let (slope, offset) = (blur(&slope), blur(&offset));
    // Block centres to pixels, bilinear.
    let place = |p: usize, n: usize| {
        let t = ((p as f32 + 0.5) / S as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let i = t as usize;
        (i, (i + 1).min(n - 1), t - i as f32)
    };
    clean.par_chunks_mut(3 * w).enumerate().for_each(|(y, row)| {
        let (y0, y1, fy) = place(y, bh);
        for (x, px) in row.chunks_exact_mut(3).enumerate() {
            let (x0, x1, fx) = place(x, bw);
            let at = |m: &[[f32; 3]], c: usize| {
                let top = m[y0 * bw + x0][c] * (1.0 - fx) + m[y0 * bw + x1][c] * fx;
                let bot = m[y1 * bw + x0][c] * (1.0 - fx) + m[y1 * bw + x1][c] * fx;
                top * (1.0 - fy) + bot * fy
            };
            for c in 0..3 {
                let v = px[c] as f32 / 65535.0;
                px[c] = ((v + at(&slope, c) * v + at(&offset, c)).clamp(0.0, 1.0) * 65535.0).round() as u16;
            }
        }
    });
}

fn prepare_raw(input: &RawInput, film_source: bool) -> Result<Prepared, String> {
    let mut st = std::time::Instant::now();
    // An already-owned buffer is shared with rawler as-is; only a borrowed slice is copied.
    let source = match input.shared {
        Some(arc) => RawSource::new_from_shared_vec(arc.clone()),
        None => RawSource::new_from_slice(input.bytes),
    };
    // Widening formats.rs::RAW_EXTS made this reachable in practice (bay/k25/ptx/some
    // srf-sr2 variants aren't in rawler's decoder table at all — supported_extensions() is
    // advertising, not a guarantee, see formats.rs's covers_rawler_supported test). Named and
    // actionable rather than a bare "no decoder", since a user hitting this has no way to tell
    // "corrupt file" from "format not implemented" otherwise.
    let decoder = rawler::get_decoder(&source).map_err(|e| {
        format!(
            "the RAW decoder doesn't recognise this file ({e}). If it's a valid RAW, converting \
             it to DNG with Adobe DNG Converter will open it."
        )
    })?;
    let params = RawDecodeParams::default();
    let metadata = decoder
        .raw_metadata(&source, &params)
        .map_err(|e| format!("metadata: {e}"))?;
    let mut raw_image = decoder
        .raw_image(&source, &params, false)
        .map_err(|e| format!("decode: {e}"))?;
    drop(source);
    sub_stage("prep_rawler_decode", &mut st);

    // Captured before apply_scaling()/demosaic touch the pixels — this is per-file metadata
    // (rawler resolves it from the RAW's embedded calibration tags), not derived from the pixel
    // data, so where in the pipeline it's read doesn't matter.
    //
    // ⚠️ `raw_image.xyz_to_cam` (the field this originally read) is rawler's OWN acknowledged-
    // deprecated field (its doc comment literally says `// TODO: deprecated, use color_matrix`)
    // and came back all-zeros for a real DC-S9 RW2 — silently, no error, which fed a zero matrix
    // into mat3_inv (determinant 0) and produced NaN everywhere downstream (found via a real
    // decode of __TM5624.RW2 going fully black; see the denoiser design doc's process notes).
    // `camera.color_matrix: HashMap<Illuminant, FlatColorMatrix>` is the maintained field; the
    // D65-preferred-else-first selection and row-major `matrix[i*3+j]` unpacking below exactly
    // mirrors rawler's OWN reference usage in imgop/develop.rs's `Calibrate` step (the one place
    // in rawler itself that actually consumes color_matrix), not a guessed convention.
    let color_matrix_flat = raw_image
        .camera
        .color_matrix
        .iter()
        .find(|(illuminant, _m)| **illuminant == rawler::imgop::xyz::Illuminant::D65)
        .or_else(|| raw_image.camera.color_matrix.iter().next())
        .map(|(_illuminant, m)| m.clone());
    let xyz_to_cam: rawdenoise::Mat3 = match color_matrix_flat {
        Some(flat) if flat.len() % 3 == 0 && flat.len() / 3 >= 3 => {
            let mut m: rawdenoise::Mat3 = [[0.0; 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] = flat[i * 3 + j];
                }
            }
            m
        }
        _ => {
            eprintln!(
                "raw_decode: no usable camera.color_matrix for {:?} — High-tier neural NR will skip this file (falls back to Fast)",
                metadata.model
            );
            [[0.0; 3]; 3] // all-zero is a valid, detectable sentinel: mat3_inv's determinant is 0,
                          // rawdenoise::denoise_frame_high's caller (below) checks for this and
                          // skips the High-tier pass entirely rather than feeding NaN through it.
        }
    };

    // iso_speed_ratings is the standard EXIF ISO tag (what this file actually carries);
    // iso_speed (a different EXIF tag) is absent on the S9 and used to silently default
    // everything to 200, flattening dcpFit's ISO dependence on the native path.
    let iso = metadata
        .exif
        .iso_speed_ratings
        .map(|v| v as u32)
        .or(metadata.exif.iso_speed)
        .unwrap_or_else(|| {
            eprintln!("raw_decode: no ISO tag in metadata — defaulting to 200 (dcpFit's ISO dependence will be flattened)");
            200
        });

    // 1) Per-CFA black/white-level normalization → f32 in 0..1 (rawler-maintained math).
    raw_image
        .apply_scaling()
        .map_err(|e| format!("black/white scaling: {e}"))?;
    sub_stage("prep_scaling", &mut st);

    let w = raw_image.width;
    let h = raw_image.height;

    // Sony ARW (and any other body carrying real crop/active-area metadata) ships masked
    // optical-black columns/rows around the usable frame. Left in, they demosaic and grade like
    // real image data — a solid coloured band along the sensor edge (measured: a vertical
    // purple line down the left of the photo on a real ARW). rawler exposes exactly where the
    // usable area is (`crop_area`, preferring it over the wider `active_area` — DNG's own
    // "recommended" vs "all non-black" distinction), but nothing in this file read either field
    // before Pass 1's format widening (RW2 never carries one, so it went unnoticed).
    // Captured now (before `raw_image` is consumed below) and applied to the final RGB16 buffer
    // AFTER demosaic — cropping the raw Bayer buffer first would change PPG's edge interpolation
    // and would need to re-derive the CFA pattern for the new origin (real bodies do shift phase:
    // rawler's own `sony/a500.toml` ships `crop_area = [8, 7, 8, 3]`, an odd top/bottom border).
    // Post-demosaic the buffer is plain interleaved RGB, so no such phase concern applies.
    let crop_rect = raw_image.crop_area.or(raw_image.active_area).filter(|r| {
        r.d.w > 0 && r.d.h > 0 && r.p.x + r.d.w <= w && r.p.y + r.d.h <= h && (r.p.x, r.p.y, r.d.w, r.d.h) != (0, 0, w, h)
    });

    // docs/ROADMAP.md F5: branch on the file's real photometric interpretation instead of assuming
    // every RAW is a Bayer mosaic. `RawPhotometricInterpretation::LinearRaw` (rawler's real enum
    // variant — verified in the vendored rawler-0.7.2 source, not guessed) is what DNG's own
    // PhotometricInterpretation=34892 decodes to: iPhone ProRAW, a Foveon→DNG conversion, and
    // (per rawler's own decoders) the "compressed" mode-3 variant some Sony ARW/Nikon NEF/Canon
    // CR2 files use, plus X3F/Foveon natively. All of these carry full per-pixel RGB already —
    // there's no Bayer grid left to demosaic — so this produces (out_w, out_h, rgb16_f32)
    // directly instead of running PPG/CS_DEMOSAIC, and skips the Bayer-cell clip-to-white
    // heuristic below (that trick is specifically about a 2x2 CFA cell; it has no meaning once
    // channels are already separated per pixel).
    let px: PreparedPixels = match &raw_image.photometric {
        RawPhotometricInterpretation::Cfa(config) => {
    let cfa_config = config.clone();
    if !cfa_config.cfa.is_rgb() {
        // Foveon (X3F, layered-not-mosaiced) and monochrome-sensor cameras both fail this check.
        return Err(format!(
            "Foveon/monochrome sensors aren't supported by the demosaic pipeline (CFA pattern '{}' is not RGB)",
            cfa_config.cfa
        ));
    }

    // 2) Camera white balance in Bayer space, LibRaw pre_mul convention: normalize the RGB
    //    multipliers so the smallest is exactly 1.0 (values >1 can push highlights past 1.0 —
    //    that's correct; libraw clips at 65535 and we clip at the final u16 pack, same place).
    let mut wb = raw_image.wb_coeffs; // [R, G, B, G2], may contain NaN
    if wb[0].is_nan() {
        eprintln!("raw_decode: NaN white-balance coefficients from decoder — falling back to [1,1,1,1] (no WB applied)");
        wb = [1.0, 1.0, 1.0, 1.0];
    }
    if wb[3].is_nan() || wb[3] <= 0.0 {
        wb[3] = wb[1]; // G2 follows G when absent
    }
    let dmin = wb[..3].iter().copied().filter(|v| *v > 0.0).fold(f32::MAX, f32::min);
    if dmin > 0.0 && dmin.is_finite() {
        for c in wb.iter_mut() {
            *c /= dmin;
        }
    }

    // apply_scaling() left the data as f32: take the buffer instead of cloning ~97MB of it.
    let mut pixels: Vec<f32> = match std::mem::replace(&mut raw_image.data, rawler::rawimage::RawImageData::Float(Vec::new())) {
        rawler::rawimage::RawImageData::Float(v) => v,
        other => other.as_f32().into_owned(),
    };
    let cfa = cfa_config.cfa.clone();
    pixels
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(row, line)| {
            for (col, v) in line.iter_mut().enumerate() {
                *v = (*v * wb[cfa.color_at(row, col)]).max(0.0);
            }
        });

    // 2.5) Pre-demosaic clip-to-white highlight neutralization (DEFAULT ON; CS_NO_CLIP_WHITE=1
    // is the diagnostic escape hatch reproducing the old decode). Measured on __TM8159's
    // sunlit-water sparkle patch: 12.6% of pixels were PARTIALLY clipped after WB (some
    // channels pinned, others not — sensor clipping on specular sparkles, then min-normalized
    // WB pushes R past full scale first), and those pixels carry strong false chroma (mean
    // Cb -0.066 / Cr +0.087) that the NR passes then smear into the surrounding dark water —
    // the user-reported "green mush on wave reflections" regression, which no NR tuning could
    // fix because NR was spreading the artifact, not creating it. The classic raw-converter
    // fix: when ANY site in a 2x2 Bayer cell reaches clip, whiten the whole cell so demosaic
    // sees neutral white instead of a false color. Validated 2026-07-13: full nr_validate
    // suite PASSes all 7 LR-referenced ISO sets (100-12800) with this on, including the
    // gold-tag saturation gate (0.86, unchanged — the tag is bright but NOT clipped, so the
    // cell test never fires on it); sparkle-patch chroma smear (mean |chroma|) drops 26% with
    // NR on, and luma gradient energy slightly IMPROVES (whitened cells demosaic crisper).
    if input.wide {
        rebuild_clipped_wide(&mut pixels, w, &cfa, [wb[0], wb[1], wb[2]]);
    } else if !film_source && std::env::var_os("CS_NO_CLIP_WHITE").is_none() {
        const CLIP: f32 = 0.995; // post-WB clip threshold (pack clamps at 1.0)
        pixels.par_chunks_mut(2 * w).for_each(|rows| {
            // On an ODD image height, the final chunk from par_chunks_mut(2*w) is only `w`
            // elements long (a single row, not a top+bottom pair) — split_at_mut(w) then makes
            // `bot` empty, and bot[i0]/bot[i0+1] below would panic. Skip the clip-whitening for
            // that short tail row; it's a single unpaired row with no CFA-cell partner anyway.
            if rows.len() < 2 * w {
                return;
            }
            let (top, bot) = rows.split_at_mut(w);
            for cx in 0..w / 2 {
                let i0 = 2 * cx;
                let cell = [top[i0], top[i0 + 1], bot[i0], bot[i0 + 1]];
                if cell.iter().any(|v| *v >= CLIP) {
                    top[i0] = 1.0;
                    top[i0 + 1] = 1.0;
                    bot[i0] = 1.0;
                    bot[i0 + 1] = 1.0;
                }
            }
        });
    }

    sub_stage("prep_scale_wb_clip", &mut st);
    PreparedPixels::Cfa { pixels, cfa_config }
        }
        RawPhotometricInterpretation::LinearRaw => {
            // Already full-resolution RGB per DNG's own definition of this photometric
            // interpretation (and rawler's `cpp` field for it) — no CFA, no demosaic.
            if raw_image.cpp != 3 {
                return Err(format!(
                    "this linear RAW has {} components per pixel — only 3-channel (RGB) linear \
                     RAW is supported",
                    raw_image.cpp
                ));
            }
            // White balance: same LibRaw pre_mul convention/normalization as the CFA path
            // above, applied by channel POSITION (interleaved R,G,B,R,G,B,...) instead of
            // `cfa.color_at(row,col)` — there's no CFA object for this variant.
            let mut wb = raw_image.wb_coeffs; // [R, G, B, G2], may contain NaN
            if wb[0].is_nan() {
                eprintln!("raw_decode: NaN white-balance coefficients from decoder — falling back to [1,1,1,1] (no WB applied)");
                wb = [1.0, 1.0, 1.0, 1.0];
            }
            let dmin = wb[..3].iter().copied().filter(|v| *v > 0.0).fold(f32::MAX, f32::min);
            if dmin > 0.0 && dmin.is_finite() {
                for c in wb.iter_mut() {
                    *c /= dmin;
                }
            }
            let mut pixels: Vec<f32> = raw_image.data.as_f32().into_owned();
            pixels.par_chunks_mut(3).for_each(|px| {
                px[0] = (px[0] * wb[0]).max(0.0);
                px[1] = (px[1] * wb[1]).max(0.0);
                px[2] = (px[2] * wb[2]).max(0.0);
                if input.wide {
                    let v = rebuild_clipped([px[0], px[1], px[2]], [wb[0], wb[1], wb[2]]);
                    for c in 0..3 {
                        px[c] = v[c] * WIDE_SCALE;
                    }
                }
            });
            PreparedPixels::Linear { pixels }
        }
        other => {
            return Err(format!(
                "this RAW's photometric interpretation ({other:?}) isn't supported by \
                 Chromasmith's decode pipeline"
            ))
        }
    };

    let ratio = |r: &rawler::formats::tiff::Rational| if r.d != 0 { r.n as f32 / r.d as f32 } else { 0.0 };
    Ok(Prepared {
        px,
        w,
        h,
        crop_rect,
        iso,
        make: metadata.make.clone(),
        model: metadata.model.clone(),
        // rawler hardcodes raw_image.orientation to Normal (TODO upstream) — read the EXIF tag.
        orientation: metadata.exif.orientation.unwrap_or(1),
        lens_model_meta: metadata
            .exif
            .lens_model
            .clone()
            .or_else(|| metadata.lens.as_ref().map(|l| l.lens_model.clone())),
        focal_meta: metadata.exif.focal_length.as_ref().map(ratio).filter(|f| *f > 0.0),
        xyz_to_cam,
    })
}

/// Pack demosaiced f32 RGB (any layout, read through `get(i)` for source pixel i of a `sw`x`sh`
/// frame) into interleaved linear u16, dropping the masked optical-black border (`crop`) in the
/// same pass. Floor already applied upstream; the ceiling (1.0) is only here — the one hard
/// clip, mirroring libraw's CLIP at 65535 after scale_colors.
///
/// The crop happens post-demosaic, never on the raw Bayer buffer: cropping first would change
/// PPG's edge interpolation and would need to re-derive the CFA pattern for the new origin (real
/// bodies do shift phase: rawler's own `sony/a500.toml` ships `crop_area = [8, 7, 8, 3]`). `crop`
/// is in the pre-demosaic sensor's coordinate space, which is exactly (sw, sh) here — PPG and
/// the CS_DEMOSAIC alt path both preserve dimensions.
fn pack_rgb16<F: Fn(usize) -> [f32; 3] + Sync>(sw: usize, sh: usize, crop: Option<rawler::imgop::Rect>, get: F) -> (Vec<u16>, usize, usize) {
    let (x0, y0, ow, oh) = match crop {
        Some(r) if r.d.w < sw || r.d.h < sh => (r.p.x, r.p.y, r.d.w, r.d.h),
        _ => (0, 0, sw, sh),
    };
    let mut rgb16 = vec![0u16; ow * oh * 3];
    rgb16.par_chunks_mut(ow * 3).enumerate().for_each(|(row, dst)| {
        let base = (y0 + row) * sw + x0;
        for (col, d) in dst.chunks_exact_mut(3).enumerate() {
            let px = get(base + col);
            d[0] = (px[0].clamp(0.0, 1.0) * 65535.0).round() as u16;
            d[1] = (px[1].clamp(0.0, 1.0) * 65535.0).round() as u16;
            d[2] = (px[2].clamp(0.0, 1.0) * 65535.0).round() as u16;
        }
    });
    (rgb16, ow, oh)
}

/// PPG demosaic + u16 pack (+ crop) in horizontal bands instead of one full frame. PPG expands the
/// whole sensor to f32 RGB (~290MB at 24MP) before anything is packed to u16; running it per band
/// of rows (each with BAND_OVERLAP extra rows above and below, then trimmed) caps that transient
/// at one band and keeps the working set cache-sized. A pixel's PPG value depends only on sensor
/// samples within 4 rows/columns (green: 2, red/blue at green: +1, red/blue at non-green: +1, plus
/// the 3-row border bilinear pass, which only the real top/bottom image edge triggers: bands that
/// touch it start/end exactly there), so with 8 rows of overlap every kept pixel sees the same
/// inputs through the same arithmetic as in the full-frame run: output is byte-identical (checked
/// by hashing dump_rw2 output, and by the unit test below).
fn demosaic_ppg_banded(pix: &PixF32, cfa_config: &rawler::rawimage::CFAConfig, crop: Option<rawler::imgop::Rect>) -> (Vec<u16>, usize, usize) {
    use rawler::imgop::{Dim2, Point, Rect};
    const BAND_ROWS: usize = 256;
    const BAND_OVERLAP: usize = 8;
    let (sw, sh) = (pix.width, pix.height);
    let (x0, y0, ow, oh) = match crop {
        Some(r) if r.d.w < sw || r.d.h < sh => (r.p.x, r.p.y, r.d.w, r.d.h),
        _ => (0, 0, sw, sh),
    };
    let mut rgb16 = vec![0u16; ow * oh * 3];
    let mut row = 0;
    while row < oh {
        let n = BAND_ROWS.min(oh - row);
        let (ya, yb) = (y0 + row, y0 + row + n);
        let lo = ya.saturating_sub(BAND_OVERLAP);
        let hi = (yb + BAND_OVERLAP).min(sh);
        let roi = Rect::new(Point::new(0, lo), Dim2::new(sw, hi - lo));
        let band = PPGDemosaic::new().demosaic(pix, &cfa_config.cfa, &cfa_config.colors, roi);
        let px = band.pixels();
        rgb16[row * ow * 3..(row + n) * ow * 3].par_chunks_mut(ow * 3).enumerate().for_each(|(r, dst)| {
            let base = (ya + r - lo) * sw + x0;
            for (col, d) in dst.chunks_exact_mut(3).enumerate() {
                let p = px[base + col];
                d[0] = (p[0].clamp(0.0, 1.0) * 65535.0).round() as u16;
                d[1] = (p[1].clamp(0.0, 1.0) * 65535.0).round() as u16;
                d[2] = (p[2].clamp(0.0, 1.0) * 65535.0).round() as u16;
            }
        });
        row += n;
    }
    (rgb16, ow, oh)
}

/// Second half of a decode: demosaic (CFA) / pack (LinearRaw) the prepared frame to u16.
fn demosaic_prepared(p: Prepared, demosaic_algo: &str) -> Result<DemosaicOut, String> {
    let mut st = std::time::Instant::now();
    let Prepared { px, w, h, crop_rect, iso, make, model, orientation, lens_model_meta, focal_meta, xyz_to_cam } = p;
    let (rgb16, out_w, out_h) = match px {
        PreparedPixels::Linear { pixels } => pack_rgb16(w, h, crop_rect, |i| [pixels[3 * i], pixels[3 * i + 1], pixels[3 * i + 2]]),
        PreparedPixels::Cfa { pixels, cfa_config } => {
    // 3) Demosaic. Default: PPG (rawler's own; internally SIMD/rayon-assisted). `demosaic_algo`
    // ("" | "ahd" | "vng" | "mhc" | "markesteijn1" | "markesteijn3") is the real per-photo control — the desktop UI's "RAW
    // Processing: Standard / Sparkle-optimized" toggle passes "ahd" here for photos with dense
    // false-color speckle PPG can't fully avoid (measured 2026-07-13: AHD's homogeneity-
    // directed adaptive interpolation cuts __TM8159's sparkle speckle much further than PPG,
    // but increases chroma noise on OTHER photos — see raw_decode.rs's Cargo.toml comment and
    // the project's noise-model plan file — hence a per-photo opt-in, never a global default).
    // CS_DEMOSAIC env var overrides the parameter for calibration/diagnostics only.
    // This is always the full-resolution demosaic. The half-resolution FIRST PICTURE of a cold
    // Library open is a separate 2x2 superpixel pass (decode_rw2_half — user-approved
    // 2026-10-18, reversing the earlier "never shrink the first paint" rule here); it shares the
    // prepared sensor data with this pass instead of replacing it, so the full frame that follows
    // is byte-identical either way. `fast` still skips the expensive PER-PIXEL cleanup passes
    // (false-color suppression, hue defringe, native NR, lens correction).
    let demosaic_choice = std::env::var("CS_DEMOSAIC").unwrap_or_else(|_| demosaic_algo.to_string());
    if demosaic_choice.is_empty() {
        let pix = PixF32::new_with(pixels, w, h);
        let out = demosaic_ppg_banded(&pix, &cfa_config, crop_rect);
        drop(pix);
        sub_stage("demosaic_ppg", &mut st);
        out
    } else {
        use demosaic::demosaic as demosaic_fn;
        // demosaic_choice normally only ever contains "", "ahd", "vng", "mhc",
        // "markesteijn1", or "markesteijn3" — main.rs validates
        // and defaults the UI-supplied demosaicAlgo before it reaches this function (see
        // decode_rw2 in main.rs). CS_DEMOSAIC is a diagnostics-only env var override, so an
        // unknown value here still shouldn't crash the whole process — return an Err instead.
        let algo = alternate_demosaic_algorithm(&demosaic_choice).ok_or_else(|| {
            format!("unknown demosaic choice {demosaic_choice:?} (expected ahd|vng|mhc|markesteijn1|markesteijn3)")
        })?;
        validate_demosaic_cfa(&demosaic_choice, &cfa_config.cfa)?;
        // Was hardcoded to bayer_rggb() ("confirmed RGGB via dump_cfa on this camera") — safe
        // while this app only handled Panasonic Bayer sensors, but with formats.rs::RAW_EXTS
        // now covering ~30 makes that's silently wrong colour for any non-RGGB layout (most
        // Fuji is GRBG/X-Trans, and BGGR/GBRG both exist). Derive from the file's OWN CFA rather
        // than assuming. The pinned crate supports Markesteijn 1/3-pass for X-Trans; Bayer
        // algorithms remain Bayer-only and return a clear unsupported-algorithm error there.
        let cfa_pattern = alternate_demosaic_cfa(&cfa_config.cfa, &demosaic_choice)?;
        let mut planar = vec![0f32; 3 * w * h]; // crate output is planar CHW (R,G,B planes)
        demosaic_fn(&pixels, w, h, &cfa_pattern, algo, &mut planar)
            .map_err(|e| format!("demosaic crate failed: {e}"))?;
        sub_stage("demosaic_alt", &mut st);
        let n = w * h;
        pack_rgb16(w, h, crop_rect, |i| [planar[i], planar[n + i], planar[2 * n + i]])
    }
        }
    };
    sub_stage("pack_u16", &mut st);
    Ok(DemosaicOut { rgb16, w: out_w, h: out_h, iso, make, model, orientation, lens_model_meta, focal_meta, xyz_to_cam })
}

/// Unchanged public signature/behavior for every existing caller (decode_raw_v2, dump_rw2.rs) —
/// a thin wrapper over decode_rw2_bytes_ex with no progress/cancel, so nothing calling the old
/// 6-argument form needs to change.
pub fn decode_rw2_bytes(
    bytes: &[u8],
    auto_lens: bool,
    nr: NrTier,
    demosaic_algo: &str,
    fast: bool,
    lens_override: Option<(&str, f32)>, // (lensfun "Maker Model" string, focal length mm) — see main.rs decode_raw_v2
) -> Result<DecodedRaw, String> {
    decode_rw2_bytes_ex(bytes, auto_lens, nr, demosaic_algo, fast, lens_override, 1.0, None, None)
}

/// Extended form used by `denoise_raw_high` (main.rs) so the High-tier neural pass can report
/// tile-row progress and be cancelled mid-frame — both threaded straight through to
/// rawdenoise::denoise_frame_high. `progress`/`cancel` are no-ops for Off/Fast/the two existing
/// native passes (those have no per-tile structure to report against). `high_strength` (0.0-1.0,
/// default 1.0 for the compat wrapper above) is rawdenoise::denoise_frame_high's blend-toward-
/// original amount — see its doc comment for why this exists (real-photo review found the
/// model over-smooths fine hair/fur detail vs DxO PureRAW even at comparable flat-noise
/// removal).
#[allow(clippy::too_many_arguments)]
pub fn decode_rw2_bytes_ex(
    bytes: &[u8],
    auto_lens: bool,
    nr: NrTier,
    demosaic_algo: &str,
    fast: bool,
    lens_override: Option<(&str, f32)>,
    high_strength: f32,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
    cancel: Option<&std::sync::atomic::AtomicBool>
) -> Result<DecodedRaw, String> {
    decode_rw2_bytes_film(bytes, auto_lens, nr, demosaic_algo, fast, lens_override, high_strength, progress, cancel, false)
}

/// Film calibration must preserve channel ratios: bypass photography-specific clip whitening.
/// The linear camera RGB still has the decoder's finite u16 range; clipped scans are rejected
/// by the sampler rather than represented as recovered highlights.
#[allow(clippy::too_many_arguments)]
pub fn decode_rw2_bytes_film(
    bytes: &[u8], auto_lens: bool, nr: NrTier, demosaic_algo: &str, fast: bool,
    lens_override: Option<(&str, f32)>, high_strength: f32,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
    cancel: Option<&std::sync::atomic::AtomicBool>, film_source: bool,
) -> Result<DecodedRaw, String> {
    decode_rw2_input(&RawInput::new(bytes), auto_lens, nr, demosaic_algo, fast, lens_override, high_strength, progress, cancel, film_source)
}

/// `decode_rw2_bytes_film` for a caller that already hashed (and possibly owns) the RAW bytes —
/// main.rs's decode_raw_v2 — so the 30MB file is hashed once per request and never re-copied
/// for rawler. Also takes a half-resolution first picture's prepared Bayer data
/// (`decode_rw2_half`) when one is waiting for exactly these bytes, skipping the rawler parse +
/// scaling + WB the half pass already paid. Output is identical either way.
#[allow(clippy::too_many_arguments)]
pub fn decode_rw2_input(
    input: &RawInput, auto_lens: bool, nr: NrTier, demosaic_algo: &str, fast: bool,
    lens_override: Option<(&str, f32)>, high_strength: f32,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
    cancel: Option<&std::sync::atomic::AtomicBool>, film_source: bool,
) -> Result<DecodedRaw, String> {
    let bytes = input.bytes;
    let stage_timing = std::env::var_os("CS_DIAG_RAW_STAGES").is_some();
    let stage = |name: &str, started: &mut std::time::Instant| {
        if stage_timing {
            crate::diag::log("info", format!("RAW_DIAG stage={} duration_ms={}", name, started.elapsed().as_millis()));
        }
        *started = std::time::Instant::now();
    };
    let mut stage_started = std::time::Instant::now();
    let nr = NrTier::resolve(nr); // CS_NR_TIER escape hatch, resolved once for the whole call
    let key = demosaic_cache_key(input.hash, demosaic_algo, film_source);
    // refine (fast=false) first tries to TAKE the fast pass's cached demosaic; anything else
    // (cold open with fast=false, cache holding a different photo) falls through to a full run.
    let dem = if !fast {
        let mut guard = DEMOSAIC_CACHE
            .lock()
            .map_err(|_| "demosaic cache lock poisoned".to_string())?;
        match guard.take() {
            Some((k, d)) if k == key => Some(d),
            other => {
                *guard = other; // not ours — put it back for whoever it belongs to
                None
            }
        }
    } else {
        None
    };
    let dem = match dem {
        Some(d) => d,
        None => {
            let pkey = prepared_cache_key(input.hash, film_source);
            let prepared = PREPARED_CACHE.lock().ok().and_then(|mut g| match g.take() {
                Some((k, p)) if k == pkey => Some(p),
                other => { *g = other; None }
            });
            match prepared {
                Some(p) => demosaic_prepared(p, demosaic_algo)?,
                None => decode_and_demosaic(input, demosaic_algo, film_source)?,
            }
        }
    };
    stage("demosaic_or_cache", &mut stage_started);
    if fast {
        // One full-frame copy (~140MB memcpy, tens of ms) buys the refine out of re-running the
        // multi-second decode+demosaic — stored BEFORE orientation/cleanup so refine replays
        // the full-quality tail exactly as a cold fast=false decode would.
        *DEMOSAIC_CACHE
            .lock()
            .map_err(|_| "demosaic cache lock poisoned".to_string())? = Some((
            key,
            DemosaicOut {
                rgb16: dem.rgb16.clone(),
                w: dem.w,
                h: dem.h,
                iso: dem.iso,
                make: dem.make.clone(),
                model: dem.model.clone(),
                orientation: dem.orientation,
                lens_model_meta: dem.lens_model_meta.clone(),
                focal_meta: dem.focal_meta,
                xyz_to_cam: dem.xyz_to_cam,
            },
        ));
    }
    let DemosaicOut { mut rgb16, w: out_w, h: out_h, iso, make, model, orientation, lens_model_meta, focal_meta, xyz_to_cam } = dem;

    // High-tier neural NR (see NrTier doc). Runs BEFORE false-color suppression/hue-defringe
    // (noise creates spurious local contrast that would make those gates over-fire) and BEFORE
    // orientation/lens (both conditional/user-toggled — sitting before them means the expensive
    // ~25-90s denoise result is invariant to those toggles, so flipping "auto lens" replays only
    // the cheap tail instead of a full re-denoise). Off/Fast are completely unaffected by this
    // block (it's gated strictly on High), preserving byte-identical behavior for both — verified
    // in examples/denoise_probe.rs's colour round-trip and by a dedicated CS_NR_TIER=fast
    // bit-exactness check against a pre-change dump (see the denoiser design doc §A6).
    if nr == NrTier::High && !fast {
        if xyz_to_cam == [[0.0; 3]; 3] {
            eprintln!("raw_decode: skipping High-tier neural NR — no camera colour matrix available for this file");
        } else {
            let clean = rawdenoise::denoise_frame_high(&rgb16, out_w, out_h, xyz_to_cam, high_strength, progress, cancel)?;
            let before = std::mem::replace(&mut rgb16, clean);
            match_local_colour(&before, &mut rgb16, out_w); // High keeps the colours that were edited on screen
        }
    }
    stage("high_nr", &mut stage_started);

    // 4.5) False-color suppression (DEFAULT ON; CS_NO_FALSE_COLOR=1 is the diagnostic escape
    // hatch). Fixes the user-reported green speckle on sunlit-water sparkle: PPG demosaic
    // guesses wrong at the extreme-contrast micro-edges the sparkle field is full of,
    // producing 1-3px false-color (usually green) clumps distinct from the clip-to-white
    // artifact above (these sit on bright-but-NOT-clipped pixels). Every other raw converter
    // ships an equivalent pass (dcraw/LibRaw's `-m N`, RawTherapee's "false color suppression
    // steps") — this decode never had one until now.
    //
    // ⚠️ NOT a blanket median — measured (2026-07-13) that a blanket/loosely-gated median
    // strong enough to fully remove the false-color dots ALSO erases genuine small (1-3px)
    // saturated color (a real point light, a small colored highlight): both are, by
    // definition, local chroma outliers and a purely local statistic can't tell them apart.
    // This is edge-GATED: a pixel is only replaced by its 3x3 chroma median where local LUMA
    // CONTRAST is also high (the geometric condition under which PPG actually produces false
    // color — a bright pixel immediately next to a dark one). The thresholds
    // (contrast=0.5, deviation=0.003, 8 passes) were swept against a synthetic safety battery
    // (tools/calib/false_color_gate.py) — isolated dots from dim to pure-saturated-on-black, a 2x2
    // real color cluster — all preserved untouched, while the reproduced false-color-at-edge
    // case is correctly cleaned. Known residual limitation: a solid 3x3 saturated cluster
    // (bigger than the tested 2x2) does still get smoothed — accepted as a real, documented
    // tradeoff after two independent techniques (this gated median AND a from-scratch LMMSE
    // demosaic prototype) both hit the identical wall for larger isolated features; see the
    // project's noise-model plan file for the full investigation.
    // `fast` skips this and the two passes below (hue defringe, native NR) — see the `fast`
    // param's doc comment on decode_rw2_bytes / main.rs's decode_raw_v2 for why.
    if !fast && !nr.defers_cleanup() && std::env::var_os("CS_NO_FALSE_COLOR").is_none() {
        let contrast_thresh: f32 = std::env::var("CS_FC_CONTRAST").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5);
        let dev_thresh: f32 = std::env::var("CS_FC_DEV").ok().and_then(|v| v.parse().ok()).unwrap_or(0.003);
        let steps: usize = std::env::var("CS_FC_STEPS").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
        suppress_false_color(&mut rgb16, out_w, out_h, contrast_thresh, dev_thresh, steps);
    }
    stage("false_color", &mut stage_started);

    // 4.6) Contrast-gated hue-targeted defringe (DEFAULT ON; CS_NO_HUE_DEFRINGE=1 is the
    // diagnostic escape hatch). A complementary technique to the median above — that catches
    // spatial OUTLIERS (a pixel that disagrees with its local neighborhood); this catches a
    // specific false-color SIGNATURE (neon-green hue) regardless of how spatially isolated it
    // is, still gated to local hard-contrast regions so ordinary saturated real content
    // (grass, foliage) is left alone. The edge gate alone did not do that: fine leaves are full of edges and lost their
    // colour in every export (6,885 of 94,000 16 px blocks on a leafy photo; 5 since ChromaAround compares surroundings).
    // Prototyped in tools/calib/false_color_gate.py / tools/calib/highlight_rolloff.py; validated
    // 2026-07-13: full nr_validate suite PASSES all 7 LR-referenced ISO sets (gold-tag gate
    // unchanged at 0.86) and a synthetic grass patch is correctly untouched. Measured on
    // __TM8159's worst sparkle hotspot: green-dot fraction 6.2%->0.9-1.7%.
    // ⚠️ Known scope limit: only targets the GREEN (60-170°) hue band — chosen because it's far
    // from realistic skin-tone/wood/sky hues, so widening to red/magenta risks false-positiving
    // on much more common real content. Residual red/blue/magenta false-color speckle in the
    // worst scenes is NOT addressed by this pass (see the CS_DEMOSAIC=ahd opt-in toggle for a
    // stronger but riskier alternative for exactly those difficult photos).
    if !fast && !nr.defers_cleanup() && std::env::var_os("CS_NO_HUE_DEFRINGE").is_none() {
        let contrast_thresh: f32 = std::env::var("CS_HD_CONTRAST").ok().and_then(|v| v.parse().ok()).unwrap_or(0.05);
        hue_defringe_gated(&mut rgb16, out_w, out_h, contrast_thresh);
    }
    stage("hue_defringe", &mut stage_started);

    // 5) EXIF orientation (resolved into DemosaicOut at demosaic time — cameras emit 1/3/6/8 only).
    // Applied together with the lens correction below when that runs (one fused resample
    // instead of a rotate pass + a clone-and-resample pass), otherwise on its own after it.

    // 5.5) Optional automatic lens-profile correction (distortion) — see lens_correct.rs.
    // Graceful no-op when the camera/lens pairing has no match in the bundled DB. `lens_applied`
    // reports the REAL outcome of THIS decode (not a separate DB probe) back to main.rs/JS, so
    // the UI can show ground truth ("Applied ✓" / "not applied") instead of a guess that could
    // drift from what the decode actually did.
    // Deferred to the full-quality (fast=false) pass, same as false-color-suppression/hue-
    // defringe/native-NR below: a full-frame bilinear resample is real work to spend on a
    // buffer that's about to be thrown away the moment refine() lands (~1s later). Geometry
    // being very slightly off for one frame during first paint is invisible; the wasted resample
    // pass on every RAW open was not.
    let mut lens_applied = false;
    let mut rgb16 = Some(rgb16);
    let mut oriented: Option<(Vec<u16>, usize, usize)> = None;
    if auto_lens && !fast {
        // Manual/adapted lenses (e.g. TTArtisan, other fully-mechanical primes with no
        // electronic contacts) write no lens EXIF at all — no fallback can recover a tag the
        // camera never wrote. `lens_override` lets the user pick a lens directly (from the
        // bundled DB's own list — see main.rs's list_lens_profiles) instead of relying on
        // detection; the camera body itself (make/model, for mount+crop-factor) still comes
        // from the real file metadata below.
        let (lens_model, focal_len) = if let Some((ov_lens, ov_focal)) = lens_override {
            (ov_lens.to_string(), ov_focal)
        } else {
            // rawler's structured fields (resolved into DemosaicOut at demosaic time) come back
            // empty for at least one real DC-S9 RW2 that DOES carry the tags — the patched-EXIF
            // byte-level fallbacks close that gap; without the focal one, the gate below
            // silently no-op'd even when the lens profile matched ("Auto shows available but
            // nothing happens").
            let lens_model = lens_model_meta
                .clone()
                .or_else(|| crate::lens_correct::exif_lens_model_fallback(bytes))
                .unwrap_or_default();
            let focal_len = focal_meta
                .or_else(|| crate::lens_correct::exif_focal_length_fallback(bytes))
                .unwrap_or(0.0);
            (lens_model, focal_len)
        };
        if !lens_model.is_empty() && focal_len > 0.0 {
            match crate::lens_correct::correct_distortion_oriented(
                rgb16.take().unwrap(), out_w, out_h, orientation, &make, &model, &lens_model, focal_len,
            ) {
                Ok(done) => { lens_applied = true; oriented = Some(done); }
                Err(orig) => rgb16 = Some(orig),
            }
        }
    }
    stage("lens", &mut stage_started);
    let (mut rgb16, out_w, out_h) = match oriented {
        Some(done) => done,
        None => apply_orientation(rgb16.take().unwrap(), out_w, out_h, orientation),
    };
    stage("orientation", &mut stage_started);

    // 6/7) Native (Rust) noise reduction — user-toggleable (default Fast) via the "RAW Noise
    //    Reduction" select in the Noise Reduction panel. Both passes run on true-linear data,
    //    before any tone curve, which is why they can't live in the WebGL NR sliders (see each
    //    function's doc comment) — but that also means the tier can't be live, only apply on
    //    the next decode. Off entirely reproduces the untouched decode, for comparison or if a
    //    photo needs its own manual grain/detail instead. Fast and High both run these two
    //    passes identically (only High additionally ran the neural pass above, before this).
    //    Measured 2026-12 (__TM8072, ISO 12800): running these two at 25% after the High model
    //    left visibly more chroma mottle on skin (Lab a/b std +24%, flat wall +36%, shadows +40%)
    //    with no saturation gain, so High keeps them at full strength.
    if nr != NrTier::Off && !fast {
        // Diagnostic escape hatch (mirrors CS_NO_CHROMA_NR inside the wavelet pass): lets the
        // calib harness isolate each pass's contribution — CS_NO_CHROMA_NR only disables the
        // wavelet, so the shadow pass alone had never been isolatable before this. Unset in
        // all normal use; default behavior unchanged.
        if !nr.defers_cleanup() && std::env::var_os("CS_NO_SHADOW_NR").is_none() {
            denoise_shadows_rgb16(&mut rgb16, out_w, out_h);
        }
        if nr.defers_cleanup() && std::env::var_os("CS_CHROMA_FULLRES").is_none() { denoise_chroma_half(&mut rgb16, out_w, out_h, iso); } else { denoise_chroma_wavelet_rgb16(&mut rgb16, out_w, out_h, iso); }
    }
    stage("native_nr", &mut stage_started);

    Ok(DecodedRaw {
        width: out_w as u32,
        height: out_h as u32,
        iso,
        make,
        lens_applied,
        rgb16,
        xyz_to_cam,
    })
}

#[cfg_attr(not(test), allow(dead_code))]
/// Half-resolution FIRST PICTURE for a cold RAW open (user-approved 2026-10-18, superseding the
/// old "never half-size the first paint" rule in demosaic_prepared's comment): one RGB pixel per
/// 2x2 Bayer cell — R, mean of the two greens, B — straight from the WB'd, clip-whitened sensor
/// data, no demosaic. ~3000x2000 from a 24MP frame in tens of ms, so the editor is usable while
/// the unchanged full pipeline (`decode_rw2_input`) runs in the background and is swapped in
/// when done. Lens correction is skipped (sub-pixel geometry at this size); chroma NR runs on the
/// small frame with the same reduced level count the interactive tier's half-res NR uses.
///
/// The prepared Bayer data is left in PREPARED_CACHE for the full pass that follows, which takes
/// it instead of re-parsing the file — the full result is byte-identical to a cold full decode.
/// Returns Ok(None) when this frame can't be superpixelled (X-Trans/non-2x2 CFA, LinearRaw DNG):
/// the caller then runs the full decode straight away (it still reuses the prepared data).
pub fn decode_rw2_half(input: &RawInput, nr: NrTier, film_source: bool) -> Result<Option<DecodedRaw>, String> {
    decode_rw2_half_then(input, nr, film_source, &|| {})
}

/// `decode_rw2_half`, calling `on_prepared` the moment the prepared Bayer data is parked in
/// PREPARED_CACHE (before the half picture's own orientation/NR work) — only when a half picture
/// is actually being produced. decode_raw_v2 uses it to start the full decode right then, so the
/// full demosaic overlaps the half picture's remaining work and its IPC/install instead of
/// waiting for the JS round trip.
pub fn decode_rw2_half_then(input: &RawInput, nr: NrTier, film_source: bool, on_prepared: &(dyn Fn() + Sync)) -> Result<Option<DecodedRaw>, String> {
    let mut st = std::time::Instant::now();
    let nr = NrTier::resolve(nr);
    let pkey = prepared_cache_key(input.hash, film_source);
    let taken = PREPARED_CACHE.lock().ok().and_then(|mut g| match g.take() {
        Some((k, p)) if k == pkey => Some(p),
        other => { *g = other; None }
    });
    let p = match taken { Some(p) => p, None => prepare_raw(input, film_source)? };
    sub_stage("half_prepare", &mut st);
    let half = half_superpixel(&p);
    let (iso, make, orientation, xyz_to_cam) = (p.iso, p.make.clone(), p.orientation, p.xyz_to_cam);
    if let Ok(mut g) = PREPARED_CACHE.lock() { *g = Some((pkey, p)); }
    let Some((rgb, hw, hh)) = half else { return Ok(None) };
    sub_stage("half_superpixel", &mut st);
    on_prepared();
    let (mut rgb, w, h) = apply_orientation(rgb, hw, hh, orientation);
    sub_stage("half_orientation", &mut st);
    if nr != NrTier::Off && std::env::var_os("CS_HALF_NO_NR").is_none() {
        denoise_chroma_half_ex(&mut rgb, w, h, iso, -2);
    }
    sub_stage("half_chroma_nr", &mut st);
    Ok(Some(DecodedRaw { width: w as u32, height: h as u32, iso, make, lens_applied: false, rgb16: rgb, xyz_to_cam }))
}

/// 2x2 superpixel of the prepared CFA frame (see decode_rw2_half). Cells start at the crop
/// origin, so a cropped body's optical-black border is dropped the same way the full decode
/// drops it; any 2x2 window of a Bayer mosaic holds one R, one B and two G sites.
fn half_superpixel(p: &Prepared) -> Option<(Vec<u16>, usize, usize)> {
    let PreparedPixels::Cfa { pixels, cfa_config } = &p.px else { return None };
    let cfa = &cfa_config.cfa;
    if (cfa.width, cfa.height) != (2, 2) {
        return None;
    }
    let (x0, y0, cw, ch) = match p.crop_rect {
        Some(r) if r.d.w < p.w || r.d.h < p.h => (r.p.x, r.p.y, r.d.w, r.d.h),
        _ => (0, 0, p.w, p.h),
    };
    let (hw, hh) = (cw / 2, ch / 2);
    if hw == 0 || hh == 0 {
        return None;
    }
    // Colour of each cell site (row-major), normalised so the second green (index 3) counts as G.
    let sites: [usize; 4] = std::array::from_fn(|k| match cfa.color_at(y0 + k / 2, x0 + k % 2) { 3 => 1, c => c });
    let mut counts = [0usize; 3];
    for &c in &sites {
        if c > 2 {
            return None;
        }
        counts[c] += 1;
    }
    if counts != [1, 2, 1] {
        return None;
    }
    let w = p.w;
    let mut out = vec![0u16; hw * hh * 3];
    out.par_chunks_mut(hw * 3).enumerate().for_each(|(y, row)| {
        let r0 = (y0 + 2 * y) * w + x0;
        let r1 = r0 + w;
        for (x, d) in row.chunks_exact_mut(3).enumerate() {
            let v = [pixels[r0 + 2 * x], pixels[r0 + 2 * x + 1], pixels[r1 + 2 * x], pixels[r1 + 2 * x + 1]];
            let mut rgb = [0f32; 3];
            for k in 0..4 {
                rgb[sites[k]] += v[k];
            }
            rgb[1] *= 0.5;
            for c in 0..3 {
                d[c] = (rgb[c].clamp(0.0, 1.0) * 65535.0).round() as u16;
            }
        }
    });
    Some((out, hw, hh))
}

/// Shadow-only denoise on LINEAR 16-bit camera RGB, run BEFORE the DCP tone curve is ever
/// applied. Fixed strength, not user-adjustable — this is a pipeline-level fix, not a slider.
///
/// ⚠️ Why this can't live in the app's existing WebGL "Noise Reduction" sliders (chromasmith-
/// 22.html's `nr` shader pass): that pass runs on `img` — the canvas the DCP LUT bake (this
/// same struct's `rgb16`, run through `apply_lut_rgba`) already produced. By the time it sees
/// a pixel, the Adobe hue-preserving tone curve's shadow toe has ALREADY nonlinearly stretched
/// whatever tiny sensor fluctuation was there into a much more visible swing — no amount of
/// downstream blur strength undoes an upstream nonlinear amplification. Measured directly
/// against a reported photo (chroma std in a near-black patch): the WebGL pass at 100% still
/// left real noise behind for exactly this reason. Denoising the true-linear signal, before
/// that curve ever touches it, is the only place this can actually be fixed at the source.
///
/// Strongest at true black, tapering to zero by ~15% luma (same gate shape already validated
/// in the WebGL shader) so normal midtone/highlight detail is completely untouched — most of a
/// typical frame never enters the blur loop at all (the per-pixel luma check short-circuits
/// immediately), which is what keeps this affordable to run unconditionally on every RAW open.
/// The existing WebGL sliders are untouched and still work exactly as before, as an additional
/// user-adjustable layer on top of this fixed baseline.
pub(crate) fn denoise_shadows_rgb16(rgb: &mut [u16], w: usize, h: usize) {
    const THRESH: f32 = 0.15 * 65535.0; // luma gate — matches the WebGL NR shader's shadow taper
    const RADIUS: i32 = 3; // 7x7 taps
    const MAX_BLEND: f32 = 0.85; // blend fraction toward the local average AT true black (luma=0)
    let src = rgb.to_vec();
    // Resolve the clamped neighbourhood coordinates once. The old inner loop repeated 98
    // integer clamps and index calculations for every shadow pixel; these tables preserve the
    // exact same border replication while leaving the hot loop as plain array reads/adds.
    let x_neighbors: Vec<[usize; 7]> = (0..w).map(|x| {
        std::array::from_fn(|k| (x as i32 + k as i32 - RADIUS).clamp(0, w as i32 - 1) as usize)
    }).collect();
    let y_neighbors: Vec<[usize; 7]> = (0..h).map(|y| {
        std::array::from_fn(|k| (y as i32 + k as i32 - RADIUS).clamp(0, h as i32 - 1) as usize)
    }).collect();
    rgb.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let i = x * 3;
            let base = y * w * 3 + i;
            let r = src[base] as f32;
            let g = src[base + 1] as f32;
            let b = src[base + 2] as f32;
            let luma = 0.299 * r + 0.587 * g + 0.114 * b;
            if luma >= THRESH {
                continue; // fast path — skip the blur entirely outside true shadows
            }
            let weight = (1.0 - luma / THRESH).clamp(0.0, 1.0) * MAX_BLEND;
            // A 7×7 sum cannot exceed 3,211,215, which fits exactly in both u32 and f32.
            // Accumulating as integers removes 147 u16→f32 conversions per shadow pixel while
            // preserving the exact float values used by the chroma reconstruction below.
            let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
            for &sy in &y_neighbors[y] {
                for &sx in &x_neighbors[x] {
                    let si = (sy * w + sx) * 3;
                    sr += src[si] as u32;
                    sg += src[si + 1] as u32;
                    sb += src[si + 2] as u32;
                }
            }
            // CHROMA-ONLY blend, luma preserved. Blending RGB toward the local average (the old
            // behaviour) smeared LUMA detail — measured against a real Lightroom reference
            // (tools/calib/nr_validate.py): in ISO-12800 shadows CS kept only 48% of the luma noise
            // where Lightroom keeps 98%, i.e. we destroyed the fine dark-fur texture the user
            // saw as "waxy". Lightroom removes shadow COLOR blotches while keeping luminance
            // grain. So: convert the pixel and the neighbourhood-average to Y/Cb/Cr, blend only
            // the chroma toward the average, and reconstruct with the pixel's ORIGINAL luma.
            let (ar, ag, ab) = (sr as f32 / 49.0, sg as f32 / 49.0, sb as f32 / 49.0);
            let cb_p = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
            let cr_p = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
            let cb_a = -0.168_736 * ar - 0.331_264 * ag + 0.5 * ab;
            let cr_a = 0.5 * ar - 0.418_688 * ag - 0.081_312 * ab;
            // Full-strength chroma-only blend here — no feature protection in this pass. (An
            // earlier "isolated-saturated-detail" gate lived here too, but it keyed on chroma
            // EXCESS vs the 7x7 average, a quantity high-ISO chroma NOISE also has, so it re-left
            // red/green speckle in the sky/fur. All feature protection now lives in the single
            // luma-guided wavelet pass below, which can tell a real (luma-edge-backed) colored
            // feature from noise; this pass just cleans, luma preserved.)
            let cb = cb_p * (1.0 - weight) + cb_a * weight;
            let cr = cr_p * (1.0 - weight) + cr_a * weight;
            // reconstruct with the ORIGINAL luma (luma untouched — no detail loss)
            row[i] = (luma + 1.402 * cr).round().clamp(0.0, 65535.0) as u16;
            row[i + 1] = (luma - 0.344_136 * cb - 0.714_136 * cr).round().clamp(0.0, 65535.0) as u16;
            row[i + 2] = (luma + 1.772 * cb).round().clamp(0.0, 65535.0) as u16;
        }
    });
}

/// Chroma-only wavelet denoise on LINEAR 16-bit camera RGB, ISO-gated — the fix for the
/// "green and red blotches in ISO 12800 sand where Lightroom shows uniform bluish gray" gap.
///
/// Why the existing passes couldn't do this:
/// - `denoise_shadows_rgb16` only fires below 15% linear luma and blurs all 3 channels — the
///   blotchy sand is a MIDTONE, and blurring RGB equally softens luma detail.
/// - the WebGL Color-NR slider runs after the DCP tone curve (amplified noise) and its spatial
///   blur has a small fixed reach, while high-ISO chroma noise forms LARGE low-frequency
///   "packets" (RawPedia/darktable both call this out — it's why they use wavelets for chroma).
///
/// 2026-12: the chroma planes are now smoothed as ratios to luma with luma-similarity-weighted
/// (cross-bilateral) à-trous taps and a saturation lift — see the comments inside
/// denoise_chroma_wavelet_rgb16_ex. The shape below is otherwise unchanged.
///
/// Algorithm (the darktable/RawTherapee-recommended shape): split into Y/Cb/Cr, run an à-trous
/// (undecimated, B3-spline 1-4-6-4-1) wavelet decomposition on Cb and Cr ONLY, attenuate each
/// detail level, keep the residual low-pass, reconstruct, convert back. Luma is never touched,
/// so sharpness and the fine "film-like" luma grain survive — only the colored mottling drains
/// out, which is exactly Lightroom's Color-NR rendition. A plain large box blur is NOT
/// equivalent: it bleeds strong colors across edges (documented failure mode) — the wavelet's
/// per-level attenuation with a preserved low-pass keeps real color transitions intact.
///
/// `levels`/`strength` scale with ISO: 0 below ISO 1600 (no cost for clean files), moderate at
/// 3200-6400, strong at ≥12800 where the packets are coarsest.
pub(crate) fn denoise_chroma_wavelet_rgb16(rgb: &mut [u16], w: usize, h: usize, iso: u32) {
    denoise_chroma_wavelet_rgb16_ex(rgb, w, h, iso, 0)
}

/// Interactive-open tier (NrTier::Chroma) only; export/full cleanup, batch cache and the Full-cleanup
/// toggle keep the full-resolution pass (CS_CHROMA_FULLRES=1 forces it here too). CHR-121: ~1.4s faster,
/// dE76 mean ~2 / p99 ~7 vs full-res chroma. Run the chroma wavelet on a 2x box-downsampled copy, upsample the
/// denoised chroma bilinearly and recombine it with the FULL-resolution luma.
pub(crate) fn denoise_chroma_half(rgb: &mut [u16], w: usize, h: usize, iso: u32) {
    denoise_chroma_half_ex(rgb, w, h, iso, -1)
}

/// `denoise_chroma_half` with an explicit wavelet level offset (the interactive tier uses -1; the
/// half-resolution first picture, already half size, uses -2 for the same physical reach).
fn denoise_chroma_half_ex(rgb: &mut [u16], w: usize, h: usize, iso: u32, level_delta: i32) {
    let mut st = std::time::Instant::now();
    let (hw, hh) = (w / 2, h / 2);
    // 2x2 box average of the (still untouched) full-res input. Same integer arithmetic is reused
    // below to rebuild each ORIGINAL half-res pixel, so no copy of `lo` has to outlive the wavelet.
    let box_avg = |y: usize, x: usize, c: usize| -> u16 {
        let a = rgb[((2 * y) * w + 2 * x) * 3 + c] as u32 + rgb[((2 * y) * w + 2 * x + 1) * 3 + c] as u32
            + rgb[((2 * y + 1) * w + 2 * x) * 3 + c] as u32 + rgb[((2 * y + 1) * w + 2 * x + 1) * 3 + c] as u32;
        ((a + 2) / 4) as u16
    };
    let mut lo = vec![0u16; hw * hh * 3];
    lo.par_chunks_mut(hw * 3).enumerate().for_each(|(y, row)| {
        for x in 0..hw { for c in 0..3 { row[x * 3 + c] = box_avg(y, x, c); } }
    });
    sub_stage("chroma_half_downsample", &mut st);
    denoise_chroma_wavelet_rgb16_ex(&mut lo, hw, hh, iso, level_delta);
    sub_stage("chroma_half_wavelet", &mut st);
    // per-half-res-pixel chroma DELTA (denoised - original), computed ONCE per half-res pixel
    // (it used to be recomputed for each of the 4 bilinear taps of every full-res pixel — 16
    // colour conversions per output pixel), then upsampled and added to the full-res RGB as a pure
    // chroma shift (equal R/G/B luma-preserving via BT.601 inverse of a (0,dCb,dCr) delta). Same
    // expressions and the same accumulation order as before, so the output is bit-identical.
    let cbcr = |r: f32, g: f32, b: f32| -> (f32, f32) {
        (-0.168_736 * r - 0.331_264 * g + 0.5 * b, 0.5 * r - 0.418_688 * g - 0.081_312 * b)
    };
    let mut dplane = vec![0f32; hw * hh * 2]; // interleaved (dCb, dCr)
    dplane.par_chunks_mut(hw * 2).enumerate().for_each(|(y, row)| {
        for x in 0..hw {
            let i = (y * hw + x) * 3;
            let (cb1, cr1) = cbcr(lo[i] as f32, lo[i + 1] as f32, lo[i + 2] as f32);
            let (cb0, cr0) = cbcr(box_avg(y, x, 0) as f32, box_avg(y, x, 1) as f32, box_avg(y, x, 2) as f32);
            row[x * 2] = cb1 - cb0;
            row[x * 2 + 1] = cr1 - cr0;
        }
    });
    drop(lo);
    sub_stage("chroma_half_delta", &mut st);
    // Horizontal tap table, shared by every row.
    let xtaps: Vec<(usize, usize, f32)> = (0..w).map(|x| {
        let fx = ((x as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (hw - 1) as f32);
        let x0 = fx.floor() as usize;
        (x0, (x0 + 1).min(hw - 1), fx - x0 as f32)
    }).collect();
    rgb.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        let fy = ((y as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (hh - 1) as f32);
        let y0 = fy.floor() as usize; let y1 = (y0 + 1).min(hh - 1); let ty = fy - y0 as f32;
        let (d0, d1) = (&dplane[y0 * hw * 2..(y0 + 1) * hw * 2], &dplane[y1 * hw * 2..(y1 + 1) * hw * 2]);
        for x in 0..w {
            let (x0, x1, tx) = xtaps[x];
            let mut dcb = 0.0f32; let mut dcr = 0.0f32;
            for &(drow, wy) in &[(d0, 1.0 - ty), (d1, ty)] { for &(xx, wx) in &[(x0, 1.0 - tx), (x1, tx)] {
                dcb += drow[xx * 2] * wx * wy; dcr += drow[xx * 2 + 1] * wx * wy;
            } }
            // inverse BT.601 of (dY=0, dCb, dCr)
            let dr = 1.402 * dcr; let dg = -0.344_136 * dcb - 0.714_136 * dcr; let db = 1.772 * dcb;
            for (c, d) in [dr, dg, db].iter().enumerate() {
                row[x * 3 + c] = (row[x * 3 + c] as f32 + d).round().clamp(0.0, 65535.0) as u16;
            }
        }
    });
    sub_stage("chroma_half_upsample", &mut st);
}

fn denoise_chroma_wavelet_rgb16_ex(rgb: &mut [u16], w: usize, h: usize, iso: u32, level_delta: i32) {
    // Diagnostic escape hatch for A/B validation via the dump_rw2 example (CS_NO_CHROMA_NR=1
    // reproduces the pre-wavelet decode exactly). Not a user-facing setting.
    if std::env::var_os("CS_NO_CHROMA_NR").is_some() {
        return;
    }
    // Diagnostic escape hatch (same spirit as CS_NO_CHROMA_NR above) for A/B validating
    // tools/calib/derive_iso_table.py's physically-derived (levels, strength) against the hardcoded
    // per-ISO-bracket table below, via dump_rw2 + tools/calib/nr_validate.py. Not a user-facing
    // setting — unset in all normal use, so default behavior is completely unchanged.
    let override_ls = (|| {
        let s: f32 = std::env::var("CS_NR_STRENGTH").ok()?.parse().ok()?;
        let l: usize = std::env::var("CS_NR_LEVELS").ok()?.parse().ok()?;
        Some((l, s))
    })();
    let (levels, strength): (usize, f32) = if let Some(ls) = override_ls {
        ls
    } else {
        match iso {
        0..=1599 => {
            eprintln!("[chroma-nr] ISO {iso} < 1600 — skipped");
            return;
        }
        1600..=3199 => (3, 0.6),
        // Strength lowered from 0.85: measured against Lightroom (nr_validate.py), 0.85 over-
        // cleaned chroma (CS kept less chroma than LR) and drained highlight saturation to 0.84
        // ("muted colors"). 0.70 keeps more real color while still killing the noise.
        //
        // 2026-07-13: tried raising `levels` (5->6..14) to close a separately-diagnosed
        // residual-speckle gap in dense-texture scenes (__TM8159's sunlit-water sparkle field,
        // post clip-to-white fix — see that fix's comment above). Result: NO safe headroom
        // exists on this single global knob. Measured directly on __TM8159's own flat "high"
        // bucket (nr_validate.py's own patch-selection, not the sparkle texture): shipped
        // levels=5 sits at saturation-retention 0.882, already RIGHT AT the muted-color gate
        // (0.88) with zero margin; levels=6 alone drops it to 0.871 (FAILS). The flat highlight
        // patch and the textured sparkle patch pull this one knob in opposite directions —
        // more levels helps the sparkle field's residual chroma variance (Cb std 0.0657->0.0600
        // at levels=10) but muddies flat highlight saturation on the SAME photo. Fixing the
        // sparkle case without this regression needs a texture-aware (not global-constant)
        // mechanism — a median-filter hybrid was prototyped for this in
        // tools/calib/vst_denoise.py/hybrid_wiener_median but isn't production-ready. Left at the
        // proven, safe 5/0.70.
        3200..=6399 => (5, 0.70),
        // `keep = 1 - strength*(1 - lvl/levels*0.12)` is steeply nonlinear near strength=1: at
        // the finest level, strength 0.85 keeps 15% of the chroma signal, but 0.97 keeps only
        // 3% — a ~5x cut, not a proportionally-small step. That's why the previous fix here
        // (bumping strength 0.99->0.97 for the 6400+ bracket) barely moved the measured
        // over-smoothing (nr_scorecard.py: 0.67x -> 0.65x vs Lightroom, i.e. no real change).
        // ISO 12800 genuinely has more low-frequency chroma "packets" than 5000, but the fix
        // for that is MORE WAVELET LEVELS (reaching coarser noise), not a harder per-level cut
        // that also destroys real color saturation. Keep the proven strength (0.85, same as
        // 5000 — measured 0.96x, comparable to Lightroom) and add levels instead.
        6400..=15999 => (8, 0.78),
        _ => (9, 0.78),
        }
    };
    let levels = (levels as i32 + level_delta).max(1) as usize;
    eprintln!("[chroma-nr] ISO {iso} -> levels={levels} strength={strength} ({w}x{h})");
    let npx = w * h;
    // Luma floor for the chroma ratio (1% of full scale) so near-black pixels don't divide noise
    // by ~0.
    const RATIO_EPS: f32 = 0.01 * 65535.0;
    // RGB u16 -> Y/Cb/Cr f32 planes (BT.601, chroma zero-centered).
    let mut yv = vec![0f32; npx];
    let mut cb = vec![0f32; npx];
    let mut cr = vec![0f32; npx];
    yv.par_iter_mut().zip(cb.par_iter_mut()).zip(cr.par_iter_mut()).enumerate().for_each(|(i, ((py, pcb), pcr))| {
        let r = rgb[i * 3] as f32;
        let g = rgb[i * 3 + 1] as f32;
        let b = rgb[i * 3 + 2] as f32;
        *py = 0.299 * r + 0.587 * g + 0.114 * b;
        // Chroma is smoothed as a RATIO to luma (Cb/Y, Cr/Y), not in absolute linear units:
        // averaging absolute chroma lets a brighter neighbour (a lit background) outweigh darker
        // skin in the mix; the ratio is what "the same colour" means at any brightness.
        let inv = 1.0 / (*py + RATIO_EPS);
        *pcb = (-0.168_736 * r - 0.331_264 * g + 0.5 * b) * inv;
        *pcr = (0.5 * r - 0.418_688 * g - 0.081_312 * b) * inv;
    });

    // Separable à-trous convolution with the B3-spline kernel [1,4,6,4,1]/16, hole spacing 2^lvl.
    // `tmp` is caller-provided scratch for the horizontal pass — this runs ~3×levels times per
    // photo (levels ≤9) and used to allocate a fresh full-frame Vec on every call. The vertical
    // output IS freshly allocated: every caller retains it (`lcur = lsm` / `current = smooth`),
    // so only the horizontal intermediate is genuinely transient/reusable.
    fn atrous_smooth_into<F: Fn(usize, &[f32], &mut [f32]) + Sync>(
        src: &[f32], w: usize, h: usize, step: usize, tmp: &mut Vec<f32>,
        out: &mut [f32], extra: &mut [f32], post: F,
    ) {
        const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
        let x_neighbors: Vec<[usize; 5]> = (0..w).map(|x| std::array::from_fn(|k| {
            (x as i64 + (k as i64 - 2) * step as i64).clamp(0, w as i64 - 1) as usize
        })).collect();
        let y_neighbors: Vec<[usize; 5]> = (0..h).map(|y| std::array::from_fn(|k| {
            (y as i64 + (k as i64 - 2) * step as i64).clamp(0, h as i64 - 1) as usize
        })).collect();
        tmp.resize(src.len(), 0.0);
        // horizontal. Interior pixels (all five taps in-bounds) read five contiguous shifted
        // slices, so the loop has no per-pixel index gather and vectorises; the operation order
        // is unchanged, so every output is bit-identical to the clamped-index form.
        tmp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let base = y * w;
            let s = &src[base..base + w];
            let lo = (2 * step).min(w);
            let hi = w.saturating_sub(2 * step).max(lo);
            for x in (0..lo).chain(hi..w) {
                let [x0, x1, x2, x3, x4] = x_neighbors[x];
                row[x] = s[x0] * K[0] + s[x1] * K[1] + s[x2] * K[2] + s[x3] * K[3] + s[x4] * K[4];
            }
            if hi > lo {
                let n = hi - lo;
                let (a, b, c, d, e) = (
                    &s[lo - 2 * step..lo - 2 * step + n],
                    &s[lo - step..lo - step + n],
                    &s[lo..lo + n],
                    &s[lo + step..lo + step + n],
                    &s[lo + 2 * step..lo + 2 * step + n],
                );
                for (i, o) in row[lo..hi].iter_mut().enumerate() {
                    *o = a[i] * K[0] + b[i] * K[1] + c[i] * K[2] + d[i] * K[3] + e[i] * K[4];
                }
            }
        });
        // vertical: whole-row weighted sums over the five (clamped) source rows.
        // `post(y, smoothed_row, extra_row)` runs right after each row is smoothed, while it is
        // still in cache, so per-level bookkeeping (keep factor / rebuild) needs no extra pass.
        out.par_chunks_mut(w).zip(extra.par_chunks_mut(w)).enumerate().for_each(|(y, (row, ex))| {
            let [y0, y1, y2, y3, y4] = y_neighbors[y];
            let (r0, r1, r2, r3, r4) = (
                &tmp[y0 * w..(y0 + 1) * w],
                &tmp[y1 * w..(y1 + 1) * w],
                &tmp[y2 * w..(y2 + 1) * w],
                &tmp[y3 * w..(y3 + 1) * w],
                &tmp[y4 * w..(y4 + 1) * w],
            );
            for (i, o) in row.iter_mut().enumerate() {
                *o = r0[i] * K[0] + r1[i] * K[1] + r2[i] * K[2] + r3[i] * K[3] + r4[i] * K[4];
            }
            post(y, row, ex);
        });
    }

    #[inline]
    fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
        let t = ((x - a) / (b - a).max(1e-9)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    // LUMA-GUIDED, CROSS-SCALE chroma denoise (the darktable / LR-style shape).
    //
    // The previous "chroma-excess" protection keyed on |orig_chroma - local_avg|, a quantity
    // high-ISO chroma NOISE has just as much as a real saturated feature — so protecting the
    // gold tag also re-added the red/green speckle in sky and fur (reported regression). The
    // fix discriminates on axes noise does NOT share, measured on this exact frame:
    //   * SCALE — the visible sharp speckle lives in the FINE wavelet levels (measured |Cdet|
    //     at lvl1: sky 183, fur 115, tag only 84). Killing fine chroma detail everywhere
    //     removes the speckle and barely touches the tag (whose colour is in the low-pass +
    //     coarse detail). darktable states the principle directly: "colours do not change a lot
    //     on fine scales", so fine chroma can be attenuated almost fully.
    //   * LUMA-EDGE COINCIDENCE at COARSE levels — the tag's bright rim is a real luminance edge
    //     (coarse |Ydet| ~130-250) whose coarse chroma detail (lvl7 |Cdet| ~125) is its true
    //     gold; the flat sky has no luma structure (coarse |Ydet| ~5) so it never gets
    //     protection and stays clean. Protection is applied ONLY at coarse levels and ONLY where
    //     luma detail is strong, so it can preserve the rim without resurrecting fine speckle.
    //
    // Per-level keep = base(lvl) + coarse_gate(lvl) * luma_gate(|Ydet_lvl|) * (KEEP_PROTECT - base).
    // base ramps fine->coarse so all noise is hit hard as a floor; protection only lifts keep on
    // real coarse luma edges.
    // Base attenuation is scaled by the ISO `strength` (normalized to the 12800 reference of
    // 0.78) so low-ISO files, which carry little chroma noise, are cleaned GENTLER instead of
    // having their sparse real colour detail flattened at the full high-ISO rate.
    let s = strength / 0.78;
    let keep_fine = 1.0 - 0.95 * s; // finest level: ~95% attenuation at 12800 (kills speckle)
    let keep_coarse = 1.0 - 0.80 * s; // coarsest base: strong but lighter than fine
    const KEEP_PROTECT: f32 = 0.98; // at a protected luma edge: retain nearly all real chroma
    // Protection reach (both the coarse-level band and the luma-edge bar) scales with `s`: full
    // width/low bar at s=1 (ISO 12800, where the reported tag defect lives), progressively
    // narrower/stricter below. A single GLOBAL threshold can't serve both: loosening it enough
    // to save the 12800 tag also let ISO 5000 (a different scene, __TM8159) earn coarse
    // protection on subtler shadow luma gradients, leaving more shadow chroma noise than
    // Lightroom there (measured ratio 1.63, over the two-sided gate) — a per-ISO regression the
    // tag-only test on __TM8304 didn't exercise. Scaling by `s` keeps 12800 exactly as validated
    // while making lower ISOs conservative by default.
    let t = ((s - 0.70) / 0.30).clamp(0.0, 1.0); // 0 at ISO~2000, 1 at ISO 12800
    let yedge_lo = 140.0 - 90.0 * t; // 140 at low-s .. 50 at s=1
    let yedge_hi = 300.0 - 160.0 * t; // 300 at low-s .. 140 at s=1
    let coarse_lo = 0.30 - 0.18 * t; // 0.30 at low-s .. 0.12 at s=1
    let coarse_hi = 0.55 - 0.15 * t; // 0.55 at low-s .. 0.40 at s=1

    let protect_scale: f32 = std::env::var("CS_NR_PROTECT_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let ldiv = if levels > 1 { (levels - 1) as f32 } else { 1.0 };
    // 2026-07-13: attempted a texture-DENSITY gate here (distinguish an isolated real edge,
    // e.g. the gold tag's rim, from a densely-packed field of edges, e.g. sunlit-water
    // sparkle) to suppress over-protection in the latter case without touching the former.
    // REVERTED — not shippable as attempted: a box-averaged binarized edge-density measure
    // using the existing yedge_lo threshold put BOTH the sparkle patch (mean density 0.94)
    // and an ordinary flat highlight patch on a different bucket of the SAME photo (mean
    // 0.67) far above any reasonable separating threshold — the edge-magnitude threshold
    // that's fine for gating protection strength is far too permissive to also gate texture
    // density (ordinary photographic detail already exceeds it almost everywhere). Properly
    // calibrating a real separator needs more reference examples (isolated-feature vs.
    // dense-texture crops across multiple photos) than were available this session — don't
    // reattempt this exact mechanism without that calibration work done first.
    // Level-synchronous pyramid: for each level the luma-derived "keep" factor (how much of that
    // level's chroma detail survives; a function of the LUMA detail only) is computed ONCE into a
    // single reused plane, then consumed immediately by both chroma planes. Previously every
    // level's keep plane was retained until the end (levels x 96MB at 24MP) alongside cloned
    // original planes — a ~2.2GB peak that pushed an 8GB machine into swap during a real open
    // (measured: free memory ~18MB, ~1.8GB swapped out, CPU only ~200-250% of 600%). The
    // arithmetic and its order are unchanged, so the output is bit-identical.
    // EDGE-AWARE taps (cross/joint-bilateral à-trous, separable). Each B3 tap is also weighted by
    // how close its luma (this level's smoothed luma) is to the centre pixel's, so a level's
    // chroma low-pass never averages skin with a differently-lit background across a contour —
    // the plain à-trous did, and the coarse levels (taps up to ±2*2^lvl px apart) then pulled
    // skin toward the surround's colour. Tolerance per pixel = max(EDGE_T * this level's luma
    // detail noise sigma (robust MAD estimate, so it follows ISO and level), EDGE_REL * luma):
    // the noise term keeps fine levels smoothing through grain, the relative term lets coarse
    // levels smooth through gentle shading while still stopping at a real subject/background
    // boundary. Range kernel (1 - d^2/tol^2)^2 — compact, no exp.
    //
    // SATURATION protection (RawTherapee-style): where this level's smoothed chroma ratio is
    // already strongly saturated, less of the level's chroma detail is removed, so saturated
    // colours keep their saturation.
    let envf = |k: &str, d: f32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let edge_t = envf("CS_NR_EDGE_T", 3.0);
    let edge_rel = envf("CS_NR_EDGE_REL", 0.4);
    let sat_protect = envf("CS_NR_SAT_PROTECT", 0.5);
    // Ratio units (|Cb,Cr|/Y of this level's low-pass, camera-linear): measured on __TM8072
    // (ISO 12800) median ~0.11, p90 ~0.23 (skin sits here), p99 ~0.4 (saturated red scarf).
    const SAT_LO: f32 = 0.2;
    const SAT_HI: f32 = 0.5;
    const K5: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    #[allow(clippy::too_many_arguments)]
    fn ea_smooth_pair(
        cb: &[f32], cr: &[f32], g: &[f32], w: usize, h: usize, step: usize, tol_noise: f32, rel: f32,
        tcb: &mut Vec<f32>, tcr: &mut Vec<f32>, ocb: &mut [f32], ocr: &mut [f32],
        keep: &[f32], sat_protect: f32, rbb: &mut [f32], rbr: &mut [f32],
    ) {
        let xn: Vec<[usize; 5]> = (0..w).map(|x| std::array::from_fn(|k| (x as i64 + (k as i64 - 2) * step as i64).clamp(0, w as i64 - 1) as usize)).collect();
        let yn: Vec<[usize; 5]> = (0..h).map(|y| std::array::from_fn(|k| (y as i64 + (k as i64 - 2) * step as i64).clamp(0, h as i64 - 1) as usize)).collect();
        // tol_noise = infinity -> inv 0 -> every range weight 1 (plain B3 taps)
        let inv_tol2 = |c: f32| { if !tol_noise.is_finite() { return 0.0; } let t = tol_noise.max(rel * (c.max(0.0) + 1.0)); 1.0 / (t * t) };
        tcb.resize(cb.len(), 0.0);
        tcr.resize(cr.len(), 0.0);
        tcb.par_chunks_mut(w).zip(tcr.par_chunks_mut(w)).enumerate().for_each(|(y, (rb, rr))| {
            let base = y * w;
            let gr = &g[base..base + w];
            let (sb, sr) = (&cb[base..base + w], &cr[base..base + w]);
            for x in 0..w {
                let c = gr[x];
                let it = inv_tol2(c);
                let (mut sw, mut ab, mut ar) = (0f32, 0f32, 0f32);
                for k in 0..5 {
                    let n = xn[x][k];
                    let d = gr[n] - c;
                    let r = (1.0 - d * d * it).max(0.0);
                    let wt = K5[k] * r * r;
                    sw += wt; ab += wt * sb[n]; ar += wt * sr[n];
                }
                let inv = 1.0 / sw; // centre tap always has weight K5[2] > 0
                rb[x] = ab * inv; rr[x] = ar * inv;
            }
        });
        let (tcb, tcr) = (&*tcb, &*tcr);
        // Vertical pass; also folds in this level's rebuild (detail * keep, saturation-lifted)
        // while the row is hot, instead of a separate full-frame pass.
        ocb.par_chunks_mut(w).zip(ocr.par_chunks_mut(w)).zip(rbb.par_chunks_mut(w).zip(rbr.par_chunks_mut(w))).enumerate().for_each(|(y, ((ob, or), (rb, rr)))| {
            let n = yn[y];
            let base = y * w;
            for x in 0..w {
                let c = g[base + x];
                let it = inv_tol2(c);
                let (mut sw, mut ab, mut ar) = (0f32, 0f32, 0f32);
                for k in 0..5 {
                    let j = n[k] * w + x;
                    let d = g[j] - c;
                    let r = (1.0 - d * d * it).max(0.0);
                    let wt = K5[k] * r * r;
                    sw += wt; ab += wt * tcb[j]; ar += wt * tcr[j];
                }
                let inv = 1.0 / sw;
                let (sb, sr) = (ab * inv, ar * inv);
                ob[x] = sb; or[x] = sr;
                let i = base + x;
                let mut k = keep[i];
                if sat_protect > 0.0 {
                    k += (1.0 - k) * sat_protect * smoothstep(SAT_LO, SAT_HI, (sb * sb + sr * sr).sqrt());
                }
                rb[x] += (cb[i] - sb) * k;
                rr[x] += (cr[i] - sr) * k;
            }
        });
    }
    let mut lcur = yv;
    let mut lsm = vec![0f32; npx];
    let mut keep = vec![0f32; npx];
    // ONE horizontal-pass scratch plane serves the luma pass, the keep-energy pass and (as the
    // Cb scratch) the chroma pass, which run one after another.
    let mut ltmp: Vec<f32> = Vec::new();
    let mut tcr: Vec<f32> = Vec::new();
    let (mut cb_cur, mut cr_cur) = (cb, cr);
    let (mut cb_sm, mut cr_sm) = (vec![0f32; npx], vec![0f32; npx]);
    let (mut cb_rb, mut cr_rb) = (vec![0f32; npx], vec![0f32; npx]);
    for lvl in 0..levels {
        let lvl_frac = lvl as f32 / ldiv;
        let base_keep = keep_fine + (keep_coarse - keep_fine) * lvl_frac;
        let coarse_gate = smoothstep(coarse_lo, coarse_hi, lvl_frac);
        let gated = coarse_gate > 0.0 && protect_scale != 0.0;
        {
            let src = &lcur;
            atrous_smooth_into(src, w, h, 1usize << lvl, &mut ltmp, &mut lsm, &mut keep, |y, sm_row, keep_row| {
                let base = y * w;
                if gated {
                    // stash |luma detail|; turned into keep below, after local-energy smoothing
                    for x in 0..w { keep_row[x] = (src[base + x] - sm_row[x]).abs(); }
                } else {
                    for x in 0..w { keep_row[x] = base_keep.min(1.0); }
                }
            });
        }
        if gated {
            // The luma gate keys on the LOCAL ENERGY of this level's luma detail, not on the raw
            // per-pixel |detail|. Signed wavelet detail crosses zero along every contour of a
            // shaded surface (a face), so the raw |detail| has a thin valley there: keep dropped
            // to the base rate along a 2-6px line while both sides stayed protected, and that
            // line lost its coarse skin chroma to the bluish surround — the "thin blue lines on
            // faces" at ISO 12800 Fast NR (__TM8072). Smoothing |detail| with the same kernel and
            // hole spacing fills those valleys while a real edge's energy stays high.
            let step = 1usize << lvl;
            let x_nb: Vec<[usize; 5]> = (0..w).map(|x| std::array::from_fn(|k| (x as i64 + (k as i64 - 2) * step as i64).clamp(0, w as i64 - 1) as usize)).collect();
            let y_nb: Vec<[usize; 5]> = (0..h).map(|y| std::array::from_fn(|k| (y as i64 + (k as i64 - 2) * step as i64).clamp(0, h as i64 - 1) as usize)).collect();
            const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
            ltmp.resize(npx, 0.0);
            ltmp.par_chunks_mut(w).zip(keep.par_chunks(w)).for_each(|(row, e)| {
                for x in 0..w { let n = x_nb[x]; row[x] = e[n[0]] * K[0] + e[n[1]] * K[1] + e[n[2]] * K[2] + e[n[3]] * K[3] + e[n[4]] * K[4]; }
            });
            let t = &ltmp;
            keep.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let n = y_nb[y];
                for x in 0..w {
                    let d = t[n[0] * w + x] * K[0] + t[n[1] * w + x] * K[1] + t[n[2] * w + x] * K[2] + t[n[3] * w + x] * K[3] + t[n[4] * w + x] * K[4];
                    let luma_gate = smoothstep(yedge_lo, yedge_hi, d);
                    row[x] = (base_keep + protect_scale * coarse_gate * luma_gate * (KEEP_PROTECT - base_keep)).min(1.0);
                }
            });
        }
        // Robust noise sigma of this level's luma detail (MAD of a sparse sample).
        let tol_noise = {
            let mut v: Vec<f32> = (0..npx).step_by(97).map(|i| (lcur[i] - lsm[i]).abs()).collect();
            let m = v.len() / 2;
            let med = if v.is_empty() { 0.0 } else { *v.select_nth_unstable_by(m, |a, b| a.partial_cmp(b).unwrap()).1 };
            edge_t * 1.4826 * med
        };
        // The two finest levels (taps <= 4px apart) keep plain taps: their chroma detail is ~95%
        // removed anyway and their luma is grain-dominated, so edge weights there only cost time.
        let tol_noise = if lvl < 2 { f32::INFINITY } else { tol_noise };
        ea_smooth_pair(&cb_cur, &cr_cur, &lcur, w, h, 1usize << lvl, tol_noise, edge_rel, &mut ltmp, &mut tcr, &mut cb_sm, &mut cr_sm,
                       &keep, sat_protect, &mut cb_rb, &mut cr_rb);
        std::mem::swap(&mut cb_cur, &mut cb_sm);
        std::mem::swap(&mut cr_cur, &mut cr_sm);
        std::mem::swap(&mut lcur, &mut lsm);
    }
    drop((lcur, lsm, keep, ltmp, tcr, cb_sm, cr_sm));
    // residual low-pass carries the true (broad) colours, untouched
    cb_rb.par_iter_mut().zip(cb_cur.par_iter()).for_each(|(o, c)| *o += *c);
    cr_rb.par_iter_mut().zip(cr_cur.par_iter()).for_each(|(o, c)| *o += *c);
    drop((cb_cur, cr_cur));
    let (cb, cr) = (cb_rb, cr_rb);

    // Absolute-highlight protection. Bright highlights have high SNR (little chroma noise) and
    // sit near the RGB gamut edge, where smoothing chroma then clamping back into gamut visibly
    // DESATURATES real color — measured vs Lightroom (nr_validate.py): CS drained ISO-5000
    // highlight saturation to 0.85 where LR keeps ~1.0. Blend denoised chroma back toward the
    // original as ABSOLUTE luma rises (smoothstep 0.6->0.9). (The relative-luma tag case is now
    // handled inside the wavelet by the luma-guided coarse protection above, not here.)
    const HL_LO: f32 = 0.60 * 65535.0;
    const HL_HI: f32 = 0.90 * 65535.0;
    rgb.par_chunks_mut(3).enumerate().for_each(|(i, px)| {
        // The original luma/chroma are recomputed from the still-untouched input pixel (same
        // expressions as the initial conversion above) instead of holding three more full-frame
        // planes alive through the whole pyramid.
        let (r0, g0, b0) = (px[0] as f32, px[1] as f32, px[2] as f32);
        let y = 0.299 * r0 + 0.587 * g0 + 0.114 * b0;
        let cb_o = -0.168_736 * r0 - 0.331_264 * g0 + 0.5 * b0;
        let cr_o = 0.5 * r0 - 0.418_688 * g0 - 0.081_312 * b0;
        let hl = smoothstep(HL_LO, HL_HI, y);
        let ys = y + RATIO_EPS;
        let b = cb[i] * ys * (1.0 - hl) + cb_o * hl;
        let r = cr[i] * ys * (1.0 - hl) + cr_o * hl;
        px[0] = (y + 1.402 * r).round().clamp(0.0, 65535.0) as u16;
        px[1] = (y - 0.344_136 * b - 0.714_136 * r).round().clamp(0.0, 65535.0) as u16;
        px[2] = (y + 1.772 * b).round().clamp(0.0, 65535.0) as u16;
    });
}

/// Exact 5x5 luma range using separable horizontal/vertical min/max passes (5 + 5 comparisons
/// per pixel instead of 25), returned as the gate `range > thresh` in one byte per pixel: the
/// callers only ever compare the range against a threshold, and a u8 mask is a quarter of the
/// f32 range plane (24MB vs 96MB on a 24MP frame). `yv` is scratch after this call.
fn local_contrast_mask(yv: &mut [f32], w: usize, h: usize, thresh: f32) -> Vec<u8> {
    let mut mins = vec![0f32; yv.len()];
    mins.par_chunks_mut(w).zip(yv.par_chunks_mut(w)).for_each(|(mins, row)| {
        let src = row.to_vec();
        for x in 0..w {
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for dx in -2i32..=2 {
                let sx = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                lo = lo.min(src[sx]);
                hi = hi.max(src[sx]);
            }
            mins[x] = lo;
            row[x] = hi;
        }
    });
    // Vertical pass reads the horizontal min/max planes and writes into a SEPARATE buffer
    // (writing back in place while other rows' workers still read their neighbours was a data
    // race that made the gate non-deterministic).
    let mins: &[f32] = &mins;
    let maxs: &[f32] = yv;
    let mut out = vec![0u8; mins.len()];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for x in 0..w {
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for dy in -2i32..=2 {
                let sy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                lo = lo.min(mins[sy * w + x]);
                hi = hi.max(maxs[sy * w + x]);
            }
            row[x] = ((hi - lo) > thresh) as u8;
        }
    });
    out
}

/// Edge-gated false-color suppression — see the call site's doc comment in
/// decode_rw2_bytes for the full rationale and validation history. Operates on interleaved
/// u16 RGB (post-demosaic, pre-orientation). `contrast_thresh`/`dev_thresh` are in normalized
/// 0..1 units (matching tools/calib/false_color_gate.py's Python prototype exactly, so thresholds
/// swept there carry over directly); `steps` is the number of gated-median passes.
fn suppress_false_color(rgb: &mut [u16], w: usize, h: usize, contrast_thresh: f32, dev_thresh: f32, steps: usize) {
    let npx = w * h;
    // Luma first, gate mask, then free the luma BEFORE the chroma planes exist: peak is
    // luma + horizontal min plane + mask, not luma + chroma x2 + range plane + both scratch.
    let mut yv = vec![0f32; npx];
    yv.par_iter_mut().enumerate().for_each(|(i, py)| {
        let r = rgb[i * 3] as f32 / 65535.0;
        let g = rgb[i * 3 + 1] as f32 / 65535.0;
        let b = rgb[i * 3 + 2] as f32 / 65535.0;
        *py = 0.299 * r + 0.587 * g + 0.114 * b;
    });
    // Local luma contrast is the max-min over a 5x5 window (separable, identical to the direct
    // 25-sample scan); only "range > contrast_thresh" is ever used.
    let edge = local_contrast_mask(&mut yv, w, h, contrast_thresh);
    drop(yv);
    let mut cb = vec![0f32; npx];
    let mut cr = vec![0f32; npx];
    cb.par_iter_mut().zip(cr.par_iter_mut()).enumerate().for_each(|(i, (pcb, pcr))| {
        let r = rgb[i * 3] as f32 / 65535.0;
        let g = rgb[i * 3 + 1] as f32 / 65535.0;
        let b = rgb[i * 3 + 2] as f32 / 65535.0;
        *pcb = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
        *pcr = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
    });

    // The hot path below evaluates this median once per eligible pixel, per channel, per pass.
    // A general-purpose sort spends most of that time in comparator/call overhead. This fixed
    // sorting network has the same median value for all finite inputs (the planes contain only
    // finite camera values), without changing the arithmetic or the selected pixel value.
    #[inline(always)]
    fn median9(v: &mut [f32; 9]) -> f32 {
        macro_rules! cs { ($a:expr, $b:expr) => { if v[$a] > v[$b] { v.swap($a, $b); } }; }
        cs!(0, 1); cs!(3, 4); cs!(6, 7);
        cs!(1, 2); cs!(4, 5); cs!(7, 8);
        cs!(0, 1); cs!(3, 4); cs!(6, 7);
        cs!(0, 3); cs!(3, 6); cs!(0, 3);
        cs!(1, 4); cs!(4, 7); cs!(1, 4);
        cs!(2, 5); cs!(5, 8); cs!(2, 5);
        cs!(2, 4); cs!(4, 6); cs!(2, 4);
        cs!(1, 3); cs!(3, 5); cs!(5, 7);
        cs!(1, 3); cs!(3, 5);
        v[4]
    }

    // Each median pass needs to read every neighbor from the UN-modified plane while writing new
    // values (edge pixels only), so a fresh snapshot per iteration is algorithmically required —
    // but the snapshot doesn't need to re-allocate every time. Two scratch buffers, allocated
    // once outside the steps loop and reused via copy_from_slice + swap, avoid the repeat
    // alloc/free churn `plane.clone()` did on every iteration (a full-frame Vec<f32> alloc per
    // pass, `steps * 2` times, on a 24MP+ image).
    // One scratch plane serves both chroma planes: it is fully overwritten by copy_from_slice
    // before each use, and the swap just trades buffers with the plane.
    let mut next = vec![0f32; npx];
    let x_neighbors: Vec<[usize; 3]> = (0..w).map(|x| [
        x.saturating_sub(1), x, (x + 1).min(w.saturating_sub(1)),
    ]).collect();
    let y_neighbors: Vec<[usize; 3]> = (0..h).map(|y| [
        y.saturating_sub(1), y, (y + 1).min(h.saturating_sub(1)),
    ]).collect();
    for _ in 0..steps {
        for plane in [&mut cb, &mut cr] {
            next.copy_from_slice(plane);
            let next = &mut next;
            next.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let [y0, y1, y2] = y_neighbors[y];
                let r0 = &plane[y0 * w..(y0 + 1) * w];
                let r1 = &plane[y1 * w..(y1 + 1) * w];
                let r2 = &plane[y2 * w..(y2 + 1) * w];
                for (x, o) in row.iter_mut().enumerate() {
                    let i = y * w + x;
                    if edge[i] == 0 {
                        continue; // not near a hard edge — never a candidate, regardless of deviation
                    }
                    let [x0, x1, x2] = x_neighbors[x];
                    let mut window = [
                        r0[x0], r0[x1], r0[x2],
                        r1[x0], r1[x1], r1[x2],
                        r2[x0], r2[x1], r2[x2],
                    ];
                    let med = median9(&mut window);
                    if (plane[i] - med).abs() > dev_thresh {
                        *o = med;
                    }
                }
            });
            std::mem::swap(plane, next);
        }
    }

    rgb.par_chunks_mut(3).enumerate().for_each(|(i, px)| {
        let y = 0.299 * (px[0] as f32 / 65535.0)
            + 0.587 * (px[1] as f32 / 65535.0)
            + 0.114 * (px[2] as f32 / 65535.0);
        px[0] = ((y + 1.402 * cr[i]) * 65535.0).round().clamp(0.0, 65535.0) as u16;
        px[1] = ((y - 0.344_136 * cb[i] - 0.714_136 * cr[i]) * 65535.0).round().clamp(0.0, 65535.0) as u16;
        px[2] = ((y + 1.772 * cb[i]) * 65535.0).round().clamp(0.0, 65535.0) as u16;
    });
}

/// Diagnostic-only contrast-gated hue-targeted defringe — see the call site's doc comment.
/// Ports tools/calib/false_color_gate.py's `hue_defringe_gated` prototype exactly (hue band, sat
/// threshold, desaturation amount are the values measured there): only desaturate pixels
/// whose hue falls in the neon-green/magenta band AND sit at a local hard luma edge.
/// A speck is an outlier: `ChromaAround` says how much of a pixel's colour its surroundings share (the "local average"
/// comparison of darktable's defringe). Leaves share it and are left alone, also when they are fine and against the sky.
fn hue_defringe_gated(rgb: &mut [u16], w: usize, h: usize, contrast_thresh: f32) {
    const HUE_LO: f32 = 60.0 / 360.0;
    const HUE_HI: f32 = 170.0 / 360.0;
    const SAT_THRESH: f32 = 0.10;
    const DESAT_AMOUNT: f32 = 0.95;
    const SHARED_LO: f32 = 0.25; // up to this share of the colour is around it: a speck, greyed fully
    const SHARED_HI: f32 = 0.50; // from this share on: real colour, untouched

    let npx = w * h;
    let mut yv = vec![0f32; npx];
    yv.par_iter_mut().enumerate().for_each(|(i, py)| {
        let r = rgb[i * 3] as f32 / 65535.0;
        let g = rgb[i * 3 + 1] as f32 / 65535.0;
        let b = rgb[i * 3 + 2] as f32 / 65535.0;
        *py = 0.299 * r + 0.587 * g + 0.114 * b;
    });

    let edge = local_contrast_mask(&mut yv, w, h, contrast_thresh);
    drop(yv);
    let around = ChromaAround::new(rgb, w, h);

    rgb.par_chunks_mut(3).enumerate().for_each(|(i, px)| {
        if edge[i] == 0 {
            return;
        }
        let r = px[0] as f32 / 65535.0;
        let g = px[1] as f32 / 65535.0;
        let b = px[2] as f32 / 65535.0;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        let delta = (mx - mn).max(1e-9);
        let hue = if mx == r {
            (((g - b) / delta).rem_euclid(6.0)) / 6.0
        } else if mx == g {
            (((b - r) / delta) + 2.0) / 6.0
        } else {
            (((r - g) / delta) + 4.0) / 6.0
        };
        let sat = delta / mx.max(1e-9);
        if hue >= HUE_LO && hue <= HUE_HI && sat > SAT_THRESH {
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            let t = ((around.shared(i % w, i / w, r, b, y) - SHARED_LO) / (SHARED_HI - SHARED_LO)).clamp(0.0, 1.0);
            let desat = DESAT_AMOUNT * (1.0 - t);
            let new_r = r * (1.0 - desat) + y * desat;
            let new_g = g * (1.0 - desat) + y * desat;
            let new_b = b * (1.0 - desat) + y * desat;
            px[0] = (new_r * 65535.0).round().clamp(0.0, 65535.0) as u16;
            px[1] = (new_g * 65535.0).round().clamp(0.0, 65535.0) as u16;
            px[2] = (new_b * 65535.0).round().clamp(0.0, 65535.0) as u16;
        }
    });
}

/// Mean colour around each pixel, relative to brightness (so a bright sky behind leaves does not drown them), over about 28x28 px.
struct ChromaAround { cells: Vec<[f32; 2]>, cw: usize, ch: usize }
impl ChromaAround {
    const CELL: usize = 4;
    /// Red and blue relative to luma, minus 1 (0,0 = neutral). The floor keeps noise near black from counting as strong colour.
    #[inline]
    fn rel(r: f32, b: f32, y: f32) -> [f32; 2] {
        let k = 1.0 / y.max(0.002);
        [((r - y) * k).clamp(-1.5, 1.5), ((b - y) * k).clamp(-1.5, 1.5)]
    }
    fn new(rgb: &[u16], w: usize, h: usize) -> Self {
        let (cw, ch) = (w.div_ceil(Self::CELL).max(1), h.div_ceil(Self::CELL).max(1));
        let mut cells = vec![[0f32; 2]; cw * ch];
        cells.par_chunks_mut(cw).enumerate().for_each(|(cy, row)| {
            for (cx, o) in row.iter_mut().enumerate() {
                let (mut s, mut n) = ([0f32; 2], 0f32);
                for y in cy * Self::CELL..((cy + 1) * Self::CELL).min(h) {
                    for x in cx * Self::CELL..((cx + 1) * Self::CELL).min(w) {
                        let p = &rgb[(y * w + x) * 3..][..3];
                        let [r, g, b] = [p[0], p[1], p[2]].map(|v| v as f32 / 65535.0);
                        let c = Self::rel(r, b, 0.299 * r + 0.587 * g + 0.114 * b);
                        s[0] += c[0];
                        s[1] += c[1];
                        n += 1.0;
                    }
                }
                *o = s.map(|v| v / n.max(1.0));
            }
        });
        // Mean over 7x7 cells.
        let src = &cells;
        let mut out = vec![[0f32; 2]; cw * ch];
        out.par_chunks_mut(cw).enumerate().for_each(|(cy, row)| {
            for (cx, o) in row.iter_mut().enumerate() {
                let (mut s, mut n) = ([0f32; 2], 0f32);
                for y in cy.saturating_sub(3)..(cy + 4).min(ch) {
                    for c in &src[y * cw + cx.saturating_sub(3)..y * cw + (cx + 4).min(cw)] {
                        s[0] += c[0];
                        s[1] += c[1];
                        n += 1.0;
                    }
                }
                *o = s.map(|v| v / n);
            }
        });
        Self { cells: out, cw, ch }
    }
    /// Share of the pixel's own colour that its surroundings have too: 0 = none, 1 = all of it.
    #[inline]
    fn shared(&self, x: usize, y: usize, r: f32, b: f32, luma: f32) -> f32 {
        let own = Self::rel(r, b, luma);
        let c = self.cells[(y / Self::CELL).min(self.ch - 1) * self.cw + (x / Self::CELL).min(self.cw - 1)];
        (own[0] * c[0] + own[1] * c[1]) / (own[0] * own[0] + own[1] * own[1]).max(1e-6)
    }
}

/// Rotate an interleaved u16 RGB buffer per EXIF orientation (1=as-is, 3=180°,
/// 6=90° CW, 8=90° CCW). Rayon over destination rows; ~10ms for 24MP.
fn apply_orientation(src: Vec<u16>, w: usize, h: usize, orientation: u16) -> (Vec<u16>, usize, usize) {
    match orientation {
        3 => {
            let mut dst = vec![0u16; src.len()];
            dst.par_chunks_mut(w * 3).enumerate().for_each(|(y, line)| {
                let sy = h - 1 - y;
                for x in 0..w {
                    let s = (sy * w + (w - 1 - x)) * 3;
                    line[x * 3..x * 3 + 3].copy_from_slice(&src[s..s + 3]);
                }
            });
            (dst, w, h)
        }
        6 | 8 => {
            // output is h wide, w tall
            let mut dst = vec![0u16; src.len()];
            dst.par_chunks_mut(h * 3).enumerate().for_each(|(y, line)| {
                for x in 0..h {
                    // 6 (90 CW):  dst(x,y) = src(y, h-1-x)
                    // 8 (90 CCW): dst(x,y) = src(w-1-y, x)
                    let s = if orientation == 6 {
                        ((h - 1 - x) * w + y) * 3
                    } else {
                        (x * w + (w - 1 - y)) * 3
                    };
                    line[x * 3..x * 3 + 3].copy_from_slice(&src[s..s + 3]);
                }
            });
            (dst, h, w)
        }
        _ => (src, w, h),
    }
}

/// CHR-162: DNG 1.6 ProfileGainTableMap (tag 52525) — the spatially varying local tone map iPhone
/// ProRAW (and other DNG 1.6+ writers) carry. ProRAW stores scene-linear data several stops under
/// the intended render and relies on this map (measured gains of ~0.7x in highlights up to ~11x in
/// shadows on a real iPhone 14 Pro file) — ignoring it rendered those DNGs ~40 L* too dark. It's
/// spatial, so it can't be baked into the 3D DCP LUT; it's applied to the linear camera RGB first.
/// Mirrors chromasmith-22.html's parseDngGainTableMap/applyDngGainMap exactly — keep them identical.
#[derive(Debug, Clone)]
pub struct DngGainMap {
    pub pv: usize,
    pub ph: usize,
    pub sv: f64,
    pub sh: f64,
    pub ov: f64,
    pub oh: f64,
    pub n: usize,
    pub wt: [f32; 5],
    pub gamma: f32,
    pub table: Vec<f32>,
    /// IFD0 Orientation — the decode is already rotated by it; the map is in unrotated coords.
    pub orient: u16,
}

fn parse_gain_table_bytes(b: &[u8], orient: u16) -> Option<DngGainMap> {
    if b.len() < 64 {
        return None;
    }
    let u32be = |o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap());
    let f64be = |o: usize| f64::from_be_bytes(b[o..o + 8].try_into().unwrap());
    let f32be = |o: usize| f32::from_be_bytes(b[o..o + 4].try_into().unwrap());
    let (pv, ph) = (u32be(0) as usize, u32be(4) as usize);
    let (sv, sh, ov, oh) = (f64be(8), f64be(16), f64be(24), f64be(32));
    let n = u32be(40) as usize;
    let wt = [f32be(44), f32be(48), f32be(52), f32be(56), f32be(60)];
    let cells = pv.checked_mul(ph)?.checked_mul(n)?;
    if pv == 0 || ph == 0 || n == 0 || cells > 8_000_000 {
        return None;
    }
    let (off, mut gamma) = if b.len() == 68 + 4 * cells {
        (68, f32be(64))
    } else if b.len() == 64 + 4 * cells {
        (64, 1.0)
    } else {
        return None;
    };
    if !(gamma > 0.0) || ![sv, sh, ov, oh].iter().all(|v| v.is_finite()) {
        gamma = 1.0;
    }
    let table = (0..cells).map(|i| f32be(off + 4 * i)).collect();
    Some(DngGainMap { pv, ph, sv, sh, ov, oh, n, wt, gamma, table, orient })
}

/// Finds ProfileGainTableMap (52525) and IFD0 Orientation (274) in a DNG's TIFF structure
/// (IFD chain + SubIFDs). None for anything that isn't a DNG carrying one.
pub fn parse_dng_gain_map(bytes: &[u8]) -> Option<DngGainMap> {
    if bytes.len() < 8 {
        return None;
    }
    let le = match &bytes[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16at = |o: usize| -> Option<u16> {
        let a: [u8; 2] = bytes.get(o..o + 2)?.try_into().ok()?;
        Some(if le { u16::from_le_bytes(a) } else { u16::from_be_bytes(a) })
    };
    let u32at = |o: usize| -> Option<u32> {
        let a: [u8; 4] = bytes.get(o..o + 4)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) })
    };
    if u16at(2)? != 42 {
        return None;
    }
    let mut orient: Option<u16> = None;
    let mut gain: Option<&[u8]> = None;
    let mut stack = vec![u32at(4)? as usize];
    let mut seen = std::collections::HashSet::new();
    while let Some(off) = stack.pop() {
        if off == 0 || !seen.insert(off) || seen.len() > 64 {
            continue;
        }
        let Some(cnt) = u16at(off) else { continue };
        for i in 0..cnt as usize {
            let e = off + 2 + 12 * i;
            let (Some(tag), Some(typ), Some(count)) = (u16at(e), u16at(e + 2), u32at(e + 4)) else { break };
            let count = count as usize;
            match tag {
                274 if orient.is_none() => orient = u16at(e + 8),
                330 => {
                    let ptr = if count > 1 { u32at(e + 8).unwrap_or(0) as usize } else { e + 8 };
                    for k in 0..count.min(8) {
                        if let Some(v) = u32at(ptr + 4 * k) {
                            stack.push(v as usize);
                        }
                    }
                }
                52525 if typ == 7 && gain.is_none() && count > 4 => {
                    let ptr = u32at(e + 8).unwrap_or(0) as usize;
                    gain = bytes.get(ptr..ptr.checked_add(count)?);
                }
                _ => {}
            }
        }
        if let Some(next) = u32at(off + 2 + 12 * cnt as usize) {
            stack.push(next as usize);
        }
    }
    parse_gain_table_bytes(gain?, orient.unwrap_or(1))
}

/// Applies the gain map to an ORIENTED interleaved linear u16 RGB buffer. `m` maps camera RGB
/// (0..1) to linear ProPhoto at the profile's exposure — the space the map's input weights are
/// defined in (JS computes it with the same fm/exposure it bakes the LUT from: dngGainInputMatrix).
pub fn apply_dng_gain_map(rgb16: &[u16], w: usize, h: usize, gm: &DngGainMap, m: &[f32; 9]) -> Vec<u16> {
    let mut out = vec![0u16; rgb16.len()];
    let nm = (gm.n - 1) as f32;
    out.par_chunks_mut(w * 3).zip(rgb16.par_chunks(w * 3)).enumerate().for_each(|(y, (dst, src))| {
        for x in 0..w {
            let (xx, yy) = ((x as f64 + 0.5) / w as f64, (y as f64 + 0.5) / h as f64);
            let (u, v) = match gm.orient {
                3 => (1.0 - xx, 1.0 - yy),
                6 => (yy, 1.0 - xx),
                8 => (1.0 - yy, xx),
                _ => (xx, yy),
            };
            let i = 3 * x;
            let (r, g, b) = (src[i] as f32 / 65535.0, src[i + 1] as f32 / 65535.0, src[i + 2] as f32 / 65535.0);
            let pr = m[0] * r + m[1] * g + m[2] * b;
            let pg = m[3] * r + m[4] * g + m[5] * b;
            let pb = m[6] * r + m[7] * g + m[8] * b;
            let mut t = gm.wt[0] * pr + gm.wt[1] * pg + gm.wt[2] * pb + gm.wt[3] * pr.min(pg).min(pb) + gm.wt[4] * pr.max(pg).max(pb);
            t = t.clamp(0.0, 1.0);
            if gm.gamma != 1.0 {
                t = t.powf(gm.gamma);
            }
            let fv = (((v - gm.ov) / gm.sv) as f32).clamp(0.0, (gm.pv - 1) as f32);
            let fh = (((u - gm.oh) / gm.sh) as f32).clamp(0.0, (gm.ph - 1) as f32);
            let fnn = t * nm;
            let v0 = (fv as usize).min(gm.pv.saturating_sub(2));
            let h0 = (fh as usize).min(gm.ph.saturating_sub(2));
            let n0 = (fnn as usize).min(gm.n.saturating_sub(2));
            let (v1, h1, n1) = ((v0 + 1).min(gm.pv - 1), (h0 + 1).min(gm.ph - 1), (n0 + 1).min(gm.n - 1));
            let (av, ah, an) = (fv - v0 as f32, fh - h0 as f32, fnn - n0 as f32);
            let q = |vv: usize, hh: usize| {
                let o = (vv * gm.ph + hh) * gm.n;
                gm.table[o + n0] * (1.0 - an) + gm.table[o + n1] * an
            };
            let gain = (q(v0, h0) * (1.0 - ah) + q(v0, h1) * ah) * (1.0 - av) + (q(v1, h0) * (1.0 - ah) + q(v1, h1) * ah) * av;
            for c in 0..3 {
                dst[i + c] = (src[i + c] as f32 * gain + 0.5).min(65535.0) as u16;
            }
        }
    });
    out
}

/// Apply a baked N^3 DCP LUT (the same Float32 data bakeDcpLUT produces in JS, values are
/// sRGB-encoded 0..1) to linear u16 RGB with trilinear interpolation, producing RGBA8 ready
/// for ImageData/putImageData. Mirrors chromasmith-22.html's applyDcpLUT indexing exactly —
/// moved here because 24M pixels × 24 LUT reads was multi-second, UI-blocking work on the JS
/// main thread; with rayon it's tens of milliseconds.
pub fn apply_lut_rgba(rgb16: &[u16], lut: &[f32], n: usize) -> Result<Vec<u8>, String> {
    let mut rgba = vec![0u8; rgb16.len() / 3 * 4];
    apply_lut_rgba_into(rgb16, lut, n, &mut rgba)?;
    Ok(rgba)
}

/// Linear u16 to its square root, the input of a LUT with Exposure baked in (see bakeDcpLUT's `node` in chromasmith-22.html).
pub fn sqrt_rgb16(rgb16: &[u16]) -> Vec<u16> {
    let table: Vec<u16> = (0..=65535u32).map(|v| ((v as f64 / 65535.0).sqrt() * 65535.0).round() as u16).collect();
    rgb16.par_iter().map(|&v| table[v as usize]).collect()
}

/// Mean over a (2r+1)^2 window with clamped edges (drcBoxMean in chromasmith-22.html).
fn box_mean(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let k = 1.0 / (2 * r + 1) as f32;
    let at = |v: usize, d: usize, n: usize| (v + d).saturating_sub(r).min(n - 1);
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            tmp[y * w + x] = (0..=2 * r).map(|d| src[y * w + at(x, d, w)]).sum::<f32>() * k;
        }
    }
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for d in 0..=2 * r {
            let from = at(y, d, h) * w;
            for x in 0..w { out[y * w + x] += tmp[from + x]; }
        }
    }
    out.iter_mut().for_each(|v| *v *= k);
    out
}

/// Area Shadows/Highlights on the RAW data itself, in place: rawAreaLift in chromasmith-22.html (keep the two alike). `rgb` is the
/// input of a LUT with Exposure baked in (`sqrt_rgb16`), `area` = [shadows, highlights, stops of Exposure in that LUT]. The light of each
/// area comes from one self-guided filter, 5% of the long side wide, on a 384 px copy; at most 2.4 stops either way.
pub fn area_lift(rgb: &mut [u16], w: usize, h: usize, area: [f32; 3]) {
    if w == 0 || h == 0 || rgb.len() != w * h * 3 { return; }
    let [sh, hl, ev] = area;
    let long = w.max(h) as f64;
    let k = (384.0 / long).min(1.0);
    let (pw, ph) = (((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1));
    let e = 2f64.powf(ev as f64) * 2.0 / 65535.0 / 65535.0 / 4.0;
    // Row bands that share a proxy row are summed together, so this can run in parallel.
    let mut light = vec![0f32; pw * ph];
    light.par_chunks_mut(pw).enumerate().for_each(|(p, out)| {
        let (mut sum, mut n) = (vec![0f64; pw], vec![0u32; pw]);
        for y in (p * h).div_ceil(ph)..((p + 1) * h).div_ceil(ph).min(h) {
            for (x, px) in rgb[y * w * 3..(y + 1) * w * 3].chunks_exact(3).enumerate() {
                let (r, g, b) = (px[0] as f64, px[1] as f64, px[2] as f64);
                let c = x * pw / w;
                sum[c] += (r * r + 2.0 * g * g + b * b) * e;
                n[c] += 1;
            }
        }
        for c in 0..pw { out[c] = (sum[c] / n[c].max(1) as f64) as f32; }
    });
    let log: Vec<f32> = light.iter().map(|v| (v + 2e-4).ln()).collect();
    let r = ((0.05 * pw.max(ph) as f64).round() as usize).max(1);
    let sq: Vec<f32> = log.iter().map(|v| v * v).collect();
    let (m, m2) = (box_mean(&log, pw, ph, r), box_mean(&sq, pw, ph, r));
    let a: Vec<f32> = m.iter().zip(&m2).map(|(m, m2)| { let v = (m2 - m * m).max(0.0); v / (v + 0.12) }).collect();
    let b: Vec<f32> = m.iter().zip(&a).map(|(m, a)| (1.0 - a) * m).collect();
    let (ma, mb) = (box_mean(&a, pw, ph, r), box_mean(&b, pw, ph, r));
    const LIM: f32 = 1.663_553_2;
    let mid = 0.14f32.ln();
    let gain: Vec<f32> = (0..pw * ph).map(|i| {
        let d = ma[i] * log[i] + mb[i] - mid;
        0.5 * (-(if d < 0.0 { sh } else { hl }) * d).clamp(-LIM, LIM) // half: the data is a square root
    }).collect();
    let cell = |v: usize, n: usize, p: usize| {
        let u = ((v as f64 + 0.5) * p as f64 / n as f64 - 0.5).clamp(0.0, (p - 1) as f64);
        let i = (u as usize).min(p.saturating_sub(2));
        (i, (u - i as f64) as f32)
    };
    let cols: Vec<(usize, f32)> = (0..w).map(|x| cell(x, w, pw)).collect();
    rgb.par_chunks_mut(w * 3).enumerate().for_each(|(y, line)| {
        let (a, f) = cell(y, h, ph);
        let b = (a + 1).min(ph - 1);
        let row: Vec<f32> = (0..pw).map(|x| gain[a * pw + x] * (1.0 - f) + gain[b * pw + x] * f).collect();
        for (px, &(i, t)) in line.chunks_exact_mut(3).zip(&cols) {
            let g = (row[i] * (1.0 - t) + row[(i + 1).min(pw - 1)] * t).exp();
            for v in px { *v = (*v as f32 * g + 0.5).min(65535.0) as u16; }
        }
    });
}

/// `apply_lut_rgba` writing into a caller-owned buffer (`rgba.len()` must be pixels*4) — lets
/// decode_raw_v2 develop straight into its IPC response instead of copying a 96MB body into it.
pub fn apply_lut_rgba_into(rgb16: &[u16], lut: &[f32], n: usize, rgba: &mut [u8]) -> Result<(), String> {
    if rgba.len() != rgb16.len() / 3 * 4 {
        return Err(format!("apply_lut_rgba: output is {} bytes, expected {}", rgba.len(), rgb16.len() / 3 * 4));
    }
    // n is derived by the caller as (lut.len()/3).cbrt().round() — a corrupt/truncated/mismatched
    // LUT payload can round to an n that doesn't actually satisfy n*n*n*3==lut.len(), which
    // would otherwise silently read out-of-bounds-adjacent garbage (wrong colors) or panic once
    // the idx()-computed offsets exceed lut.len(). Validate before touching the data.
    if n < 2 || n * n * n * 3 != lut.len() {
        return Err(format!(
            "apply_lut_rgba: LUT size mismatch (n={n}, expected {} elements, got {})",
            n.saturating_mul(n).saturating_mul(n).saturating_mul(3),
            lut.len()
        ));
    }
    let nm = n - 1;
    let sc = nm as f32 / 65535.0;
    // Whole-row-sized work units (not one rayon item per pixel) and one 3-float slice per LUT
    // corner (8 bounds checks per pixel, not 24). Same per-channel operation order as before, so
    // the output is bit-identical (examples/lut_bench.rs checks that against the old loop).
    const PX_PER_TASK: usize = 4096;
    rgba.par_chunks_mut(4 * PX_PER_TASK)
        .zip(rgb16.par_chunks(3 * PX_PER_TASK))
        .for_each(|(dst_blk, src_blk)| {
            for (dst, src) in dst_blk.chunks_exact_mut(4).zip(src_blk.chunks_exact(3)) {
                let fr = src[0] as f32 * sc;
                let fg = src[1] as f32 * sc;
                let fb = src[2] as f32 * sc;
                let r0 = (fr as usize).min(nm - 1);
                let g0 = (fg as usize).min(nm - 1);
                let b0 = (fb as usize).min(nm - 1);
                let rf = fr - r0 as f32;
                let gf = fg - g0 as f32;
                let bf = fb - b0 as f32;
                let at = |r: usize, g: usize, b: usize| {
                    let i = 3 * ((b * n + g) * n + r);
                    &lut[i..i + 3]
                };
                let (p000, p100, p010, p110) = (at(r0, g0, b0), at(r0 + 1, g0, b0), at(r0, g0 + 1, b0), at(r0 + 1, g0 + 1, b0));
                let (p001, p101, p011, p111) = (at(r0, g0, b0 + 1), at(r0 + 1, g0, b0 + 1), at(r0, g0 + 1, b0 + 1), at(r0 + 1, g0 + 1, b0 + 1));
                for c in 0..3 {
                    let c00 = p000[c] * (1.0 - rf) + p100[c] * rf;
                    let c10 = p010[c] * (1.0 - rf) + p110[c] * rf;
                    let c01 = p001[c] * (1.0 - rf) + p101[c] * rf;
                    let c11 = p011[c] * (1.0 - rf) + p111[c] * rf;
                    let v = (c00 * (1.0 - gf) + c10 * gf) * (1.0 - bf) + (c01 * (1.0 - gf) + c11 * gf) * bf;
                    dst[c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                dst[3] = 255;
            }
        });
    Ok(())
}

/// docs/ROADMAP.md R1 (scene-referred), desktop path — mirrors `apply_lut_rgba` exactly (same
/// trilinear sample, same LUT — `bakeDcpLUT`'s own upper clamp was already removed, so `lut`
/// itself already carries real values above 1.0 for a genuinely blown highlight) but ALSO
/// returns the unquantized `v` per channel, instead of only the `v.clamp(0,1)*255` u8 the
/// normal path needs. A separate function rather than adding an out-param to the existing one:
/// `apply_lut_rgba` is the hot, always-taken path for every RAW load, and this doubles the
/// per-pixel writes — kept out of that path entirely so nothing about today's normal decode
/// speed or behaviour changes for a caller that doesn't ask for it.
pub fn apply_lut_rgba_ext(rgb16: &[u16], lut: &[f32], n: usize) -> Result<(Vec<u8>, Vec<f32>), String> {
    if n < 2 || n * n * n * 3 != lut.len() {
        return Err(format!(
            "apply_lut_rgba_ext: LUT size mismatch (n={n}, expected {} elements, got {})",
            n.saturating_mul(n).saturating_mul(n).saturating_mul(3),
            lut.len()
        ));
    }
    let nm = n - 1;
    let sc = nm as f32 / 65535.0;
    let px_count = rgb16.len() / 3;
    let mut rgba = vec![0u8; px_count * 4];
    let mut ext = vec![0f32; px_count * 3];
    rgba.par_chunks_mut(4)
        .zip(ext.par_chunks_mut(3))
        .zip(rgb16.par_chunks(3))
        .for_each(|((dst, dst_ext), src)| {
            let fr = src[0] as f32 * sc;
            let fg = src[1] as f32 * sc;
            let fb = src[2] as f32 * sc;
            let r0 = (fr as usize).min(nm - 1);
            let g0 = (fg as usize).min(nm - 1);
            let b0 = (fb as usize).min(nm - 1);
            let rf = fr - r0 as f32;
            let gf = fg - g0 as f32;
            let bf = fb - b0 as f32;
            let idx = |r: usize, g: usize, b: usize| 3 * ((b * n + g) * n + r);
            for c in 0..3 {
                let c000 = lut[idx(r0, g0, b0) + c];
                let c100 = lut[idx(r0 + 1, g0, b0) + c];
                let c010 = lut[idx(r0, g0 + 1, b0) + c];
                let c110 = lut[idx(r0 + 1, g0 + 1, b0) + c];
                let c001 = lut[idx(r0, g0, b0 + 1) + c];
                let c101 = lut[idx(r0 + 1, g0, b0 + 1) + c];
                let c011 = lut[idx(r0, g0 + 1, b0 + 1) + c];
                let c111 = lut[idx(r0 + 1, g0 + 1, b0 + 1) + c];
                let c00 = c000 * (1.0 - rf) + c100 * rf;
                let c10 = c010 * (1.0 - rf) + c110 * rf;
                let c01 = c001 * (1.0 - rf) + c101 * rf;
                let c11 = c011 * (1.0 - rf) + c111 * rf;
                let v = (c00 * (1.0 - gf) + c10 * gf) * (1.0 - bf) + (c01 * (1.0 - gf) + c11 * gf) * bf;
                dst_ext[c] = v;
                dst[c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            dst[3] = 255;
        });
    Ok((rgba, ext))
}

/// XYZ(D65)->linear-sRGB, the standard published matrix (Bruce Lindbloom's sRGB/D65 reference,
/// the same one w3c's CSS Color 4 spec and every colour-science library cites) — verified
/// against that source, not derived. Paired with `xyz_to_cam`'s inverse (camera->XYZ) this
/// reproduces the universal "camera reference" fallback every raw converter's base tier uses
/// (dcraw's rgb_cam, darktable's "standard color matrix", RawTherapee's camconst fallback):
/// white-balance (already applied earlier in this pipeline) -> demosaic (already done) ->
/// camera RGB -> XYZ -> sRGB -> gamma. It is not chromatically adapted to the shot's own
/// illuminant (real converters' "enhanced"/fitted tiers do that) — see docs/ROADMAP.md's R8.
const XYZ_TO_SRGB_D65: rawdenoise::Mat3 =
    [[3.2404542, -1.5371385, -0.4985314], [-0.9692660, 1.8760108, 0.0415560], [0.0556434, -0.2040259, 1.0572252]];

/// sRGB-gamma the linear u16 RGB to RGBA8 — the "None (LibRaw sRGB)" no-profile path,
/// previously a 72M-iteration JS loop in desktop-native.js.
///
/// `xyz_to_cam`: this shot's XYZ(D65)->camera-native-RGB matrix (same field DecodedRaw already
/// carries for the High-tier denoiser — see raw_decode.rs's own doc comment on where it comes
/// from). docs/ROADMAP.md's R8: every un-DCP'd camera used to render in raw camera-native primaries
/// with only a gamma curve applied — genuinely wrong colour, not merely "less accurate" (a
/// camera's red/green/blue filters don't remotely match sRGB's primaries). The all-zero
/// sentinel (no usable matrix — camera not in rawler's table, or main.rs's zero-determinant
/// guard for a missing `color_matrix`) falls back to EXACTLY today's gamma-only behaviour, so
/// this is a strict improvement wherever a matrix exists and a no-op everywhere else.
pub fn srgb_rgba(rgb16: &[u16], xyz_to_cam: rawdenoise::Mat3) -> Vec<u8> {
    let g = |v: f32| -> f32 {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    // The input is already white balanced, so camera (1,1,1) is white. As in dcraw's cam_xyz_coeff: build sRGB->camera, scale each
    // of its rows to sum to 1 (white stays white), and only then invert. Scaling the rows of the inverse instead also keeps greys
    // neutral, but turns every other colour: reds went pink and greens too strong (until BUILD 1.1228).
    let cam_to_srgb: Option<rawdenoise::Mat3> = (xyz_to_cam != [[0.0; 3]; 3]).then(|| {
        let srgb_to_xyz = rawdenoise::mat3_inv(XYZ_TO_SRGB_D65);
        let mut m = [[0.0f32; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] = (0..3).map(|k| xyz_to_cam[i][k] * srgb_to_xyz[k][j]).sum();
            }
            let sum: f32 = m[i].iter().sum();
            if sum.abs() > 1e-6 {
                m[i].iter_mut().for_each(|v| *v /= sum);
            }
        }
        rawdenoise::mat3_inv(m)
    });
    let px_count = rgb16.len() / 3;
    let mut rgba = vec![0u8; px_count * 4];
    rgba.par_chunks_mut(4)
        .zip(rgb16.par_chunks(3))
        .for_each(|(dst, src)| {
            let cam = [src[0] as f32 / 65535.0, src[1] as f32 / 65535.0, src[2] as f32 / 65535.0];
            let out = match cam_to_srgb {
                Some(m) => [
                    m[0][0] * cam[0] + m[0][1] * cam[1] + m[0][2] * cam[2],
                    m[1][0] * cam[0] + m[1][1] * cam[1] + m[1][2] * cam[2],
                    m[2][0] * cam[0] + m[2][1] * cam[1] + m[2][2] * cam[2],
                ],
                None => cam,
            };
            for c in 0..3 {
                dst[c] = (g(out[c]) * 255.0).round() as u8;
            }
            dst[3] = 255;
        });
    rgba
}

#[cfg(test)]
mod srgb_rgba_tests {
    use super::*;

    /// docs/ROADMAP.md's R8, regression safety: the all-zero sentinel (no camera matrix available)
    /// MUST reproduce the exact old gamma-only behaviour byte-for-byte — this is the path every
    /// existing caller took before this session's change, so it has to stay a true no-op.
    #[test]
    fn no_matrix_is_byte_identical_to_plain_gamma() {
        let rgb16: Vec<u16> = vec![0, 0, 0, 65535, 65535, 65535, 32768, 16384, 8192, 200, 40000, 60000];
        let out = srgb_rgba(&rgb16, [[0.0; 3]; 3]);
        // Hand-computed sRGB gamma reference for each channel value above.
        let g = |v: f32| -> u8 {
            let v = v.clamp(0.0, 1.0);
            let s = if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            (s * 255.0).round() as u8
        };
        for (px, chunk) in rgb16.chunks_exact(3).enumerate() {
            for c in 0..3 {
                let expected = g(chunk[c] as f32 / 65535.0);
                assert_eq!(out[px * 4 + c], expected, "pixel {px} channel {c}: matrix-free path must match plain gamma exactly");
            }
            assert_eq!(out[px * 4 + 3], 255);
        }
    }

    /// A real camera matrix must render a neutral (white-balanced, equal-RGB) input as
    /// APPROXIMATELY neutral output — the defining property a correct camera->XYZ->sRGB path
    /// has and the old (no-matrix) code provably lacked, since a camera's raw channels aren't
    /// aligned with sRGB primaries at all. Matrix is Sony a7 III's real D65 ColorMatrix2 from
    /// rawler 0.7.2's own `data/cameras/sony/a7m3.toml` (XYZ->camera direction, this file's
    /// convention) — a genuine vendor-published matrix, not synthesized for the test.
    #[test]
    fn real_camera_matrix_keeps_neutral_grey_neutral() {
        let xyz_to_cam_a7m3: rawdenoise::Mat3 =
            [[0.6596, -0.2079, -0.0562], [-0.4782, 1.3016, 0.1933], [-0.097, 0.1581, 0.5181]];
        // A mid-grey neutral patch: equal R=G=B in camera-native space (as-shot white balance
        // already applied upstream in the real pipeline, which is exactly what makes a properly
        // white-balanced neutral subject read as equal camera-RGB channels).
        let rgb16: Vec<u16> = vec![30000, 30000, 30000];
        let out = srgb_rgba(&rgb16, xyz_to_cam_a7m3);
        let (r, g2, b) = (out[0] as i32, out[1] as i32, out[2] as i32);
        let spread = (r - g2).abs().max((g2 - b).abs()).max((r - b).abs());
        assert!(spread <= 3, "neutral input should render approximately neutral, got RGB=({r},{g2},{b}), spread={spread}");
        // And it must NOT be the old no-matrix passthrough's answer for this same input —
        // proving the matrix path is actually being exercised, not silently skipped.
        let old = srgb_rgba(&rgb16, [[0.0; 3]; 3]);
        assert_eq!(old[0], old[1]); // old path is ALSO neutral-preserving for equal RGB in (gamma is per-channel)
        // but the two paths should agree here only because grey is a fixed point of any
        // pure-rotation-ish matrix on the diagonal — the real signal is the spread check above
        // plus the off-neutral case below.
        let _ = old;
    }

    /// A saturated (non-neutral) camera-native colour must actually be transformed by the
    /// matrix, not passed through — proves the matrix multiply is wired in, not a no-op.
    #[test]
    fn real_camera_matrix_changes_a_saturated_colour() {
        let xyz_to_cam_a7m3: rawdenoise::Mat3 =
            [[0.6596, -0.2079, -0.0562], [-0.4782, 1.3016, 0.1933], [-0.097, 0.1581, 0.5181]];
        let rgb16: Vec<u16> = vec![50000, 10000, 5000]; // a saturated red-ish patch
        let with_matrix = srgb_rgba(&rgb16, xyz_to_cam_a7m3);
        let without = srgb_rgba(&rgb16, [[0.0; 3]; 3]);
        assert_ne!(&with_matrix[0..3], &without[0..3], "a real per-camera matrix must change a saturated colour's rendering");
    }

    /// Colours whose sRGB values are known: photographed (sRGB -> XYZ -> camera, then white balanced) and developed, they come back.
    #[test]
    fn known_colours_come_back_through_the_camera_matrix() {
        for xyz_to_cam in [
            [[0.6596f32, -0.2079, -0.0562], [-0.4782, 1.3016, 0.1933], [-0.097, 0.1581, 0.5181]], // Sony a7 III
            [[0.8607, -0.2822, -0.0808], [-0.3755, 1.193, 0.2049], [-0.082, 0.206, 0.5224]],      // Panasonic TZ60
        ] {
            let to_xyz = rawdenoise::mat3_inv(XYZ_TO_SRGB_D65);
            let mul = |m: &rawdenoise::Mat3, v: [f32; 3]| [0, 1, 2].map(|i| (0..3).map(|k| m[i][k] * v[k]).sum::<f32>());
            let cam = |rgb: [f32; 3]| mul(&xyz_to_cam, mul(&to_xyz, rgb));
            let white = cam([1.0; 3]);
            for rgb in [[0.5f32, 0.1, 0.12], [0.1, 0.4, 0.08], [0.1, 0.15, 0.5], [0.45, 0.3, 0.22], [0.2, 0.2, 0.2]] {
                let c = cam(rgb);
                let px = [0, 1, 2].map(|i| (c[i] / white[i] * 65535.0).round() as u16);
                let out = srgb_rgba(&px, xyz_to_cam);
                for i in 0..3 {
                    let want = (1.055 * rgb[i].powf(1.0 / 2.4) - 0.055) * 255.0;
                    assert!((out[i] as f32 - want).abs() < 1.5, "{rgb:?}: channel {i} is {}, expected {want}", out[i]);
                }
            }
        }
    }
}


#[cfg(test)]
mod apply_lut_rgba_ext_tests {
    use super::*;

    /// A tiny synthetic 2x2x2 LUT (the minimum valid size) whose entries deliberately exceed
    /// 1.0 — standing in for a real bakeDcpLUT table on a genuinely blown highlight, now that
    /// its own upper clamp is removed (see bakeDcpLUT's comment). Values chosen so max input
    /// (r=g=b=1) maps to (2.5, 2.5, 2.5): real headroom, not an edge-of-range accident.
    fn synthetic_headroom_lut() -> Vec<f32> {
        // Layout matches applyDcpLUT's own: index = 3*((b*N+g)*N+r)+k, N=2.
        let mut lut = vec![0f32; 2 * 2 * 2 * 3];
        for b in 0..2 {
            for g in 0..2 {
                for r in 0..2 {
                    let idx = 3 * ((b * 2 + g) * 2 + r);
                    let v = if r == 1 && g == 1 && b == 1 { 2.5 } else { (r + g + b) as f32 / 3.0 };
                    lut[idx] = v;
                    lut[idx + 1] = v;
                    lut[idx + 2] = v;
                }
            }
        }
        lut
    }

    #[test]
    fn ext_and_normal_agree_on_the_clamped_part() {
        let lut = synthetic_headroom_lut();
        // A mid-range input that should NOT trigger the headroom corner.
        let rgb16: Vec<u16> = vec![20000, 20000, 20000];
        let normal = apply_lut_rgba(&rgb16, &lut, 2).expect("apply_lut_rgba");
        let (ext_rgba, _ext) = apply_lut_rgba_ext(&rgb16, &lut, 2).expect("apply_lut_rgba_ext");
        assert_eq!(normal, ext_rgba, "the two functions must produce byte-identical RGBA8 for the same input/LUT");
    }

    #[test]
    fn ext_preserves_real_headroom_the_normal_path_clips() {
        let lut = synthetic_headroom_lut();
        let rgb16: Vec<u16> = vec![65535, 65535, 65535]; // full-scale input -> the 2.5 corner
        let (rgba, ext) = apply_lut_rgba_ext(&rgb16, &lut, 2).expect("apply_lut_rgba_ext");
        // The quantized RGBA8 body still clips to 255, exactly like the normal path — this is
        // what the un-widened canvas/PNG path is stuck with.
        assert_eq!(rgba[0], 255);
        // But the companion buffer keeps the REAL value — this is the whole point of R1's
        // desktop wire extension: 2.5 genuinely survives instead of being discarded.
        assert!(ext[0] > 2.0 && ext[0] < 3.0, "expected ~2.5, got {}", ext[0]);
        assert_eq!(ext[0], ext[1]);
        assert_eq!(ext[1], ext[2]);
    }

    #[test]
    fn ext_rejects_a_mismatched_lut_size_same_as_the_normal_path() {
        let bad_lut = vec![0f32; 10]; // not a valid N^3*3
        assert!(apply_lut_rgba_ext(&[0, 0, 0], &bad_lut, 2).is_err());
    }
}

#[cfg(test)]
mod dng_gain_map_tests {
    use super::*;

    /// Minimal big-endian DNG-shaped TIFF: IFD0 with Orientation=6 and a ProfileGainTableMap whose
    /// gain is 2.0 at input 0 and 1.0 at input 1 everywhere (2x2 spatial points, 2 levels).
    fn synth_dng() -> Vec<u8> {
        let mut gm = Vec::new();
        for v in [2u32, 2] { gm.extend_from_slice(&v.to_be_bytes()); }
        for v in [1.0f64, 1.0, 0.0, 0.0] { gm.extend_from_slice(&v.to_be_bytes()); }
        gm.extend_from_slice(&2u32.to_be_bytes());
        for v in [0.0f32, 1.0, 0.0, 0.0, 0.0] { gm.extend_from_slice(&v.to_be_bytes()); } // input = G
        for _ in 0..4 { for v in [2.0f32, 1.0] { gm.extend_from_slice(&v.to_be_bytes()); } }
        let mut b = b"MM\0\x2a\0\0\0\x08".to_vec();
        let data_off = 8 + 2 + 2 * 12 + 4;
        b.extend_from_slice(&2u16.to_be_bytes());
        b.extend_from_slice(&274u16.to_be_bytes()); b.extend_from_slice(&3u16.to_be_bytes());
        b.extend_from_slice(&1u32.to_be_bytes()); b.extend_from_slice(&6u16.to_be_bytes()); b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(&52525u16.to_be_bytes()); b.extend_from_slice(&7u16.to_be_bytes());
        b.extend_from_slice(&(gm.len() as u32).to_be_bytes()); b.extend_from_slice(&(data_off as u32).to_be_bytes());
        b.extend_from_slice(&0u32.to_be_bytes());
        b.extend_from_slice(&gm);
        b
    }

    #[test]
    fn parses_and_applies_profile_gain_table_map() {
        let gm = parse_dng_gain_map(&synth_dng()).expect("gain map parsed");
        assert_eq!((gm.pv, gm.ph, gm.n, gm.orient), (2, 2, 2, 6));
        let ident = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        // Black-ish pixel: input ~0 -> gain ~2. Full-green pixel: input 1 -> gain 1.
        let out = apply_dng_gain_map(&[1000, 1000, 1000, 0, 65535, 0], 2, 1, &gm, &ident);
        assert!((out[0] as i32 - 1970).abs() < 40, "dark pixel should be ~doubled, got {}", out[0]);
        assert_eq!(out[4], 65535);
        assert!(parse_dng_gain_map(b"MM\0\x2a\0\0\0\x08\0\0\0\0\0\0").is_none(), "no tag -> None");
    }
}

#[cfg(test)]
mod open_speed_tests {
    use super::*;

    /// Deterministic pseudo-random u16 RGB frame (xorshift) over a smooth base, so the chroma
    /// wavelet has real structure and real noise to work on.
    fn frame(w: usize, h: usize, seed: u32) -> Vec<u16> {
        let mut s = seed | 1;
        let mut next = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s };
        (0..w * h * 3).map(|i| {
            let px = i / 3;
            let base = ((px % w) * 40 + (px / w) * 25) as u32 % 30000 + 4000;
            (base + next() % 6000) as u16
        }).collect()
    }

    /// The pre-optimisation denoise_chroma_half, verbatim, as the reference for bit-identity.
    fn denoise_chroma_half_reference(rgb: &mut [u16], w: usize, h: usize, iso: u32) {
        let (hw, hh) = (w / 2, h / 2);
        let mut lo = vec![0u16; hw * hh * 3];
        lo.par_chunks_mut(hw * 3).enumerate().for_each(|(y, row)| {
            for x in 0..hw { for c in 0..3 {
                let a = rgb[((2 * y) * w + 2 * x) * 3 + c] as u32 + rgb[((2 * y) * w + 2 * x + 1) * 3 + c] as u32
                    + rgb[((2 * y + 1) * w + 2 * x) * 3 + c] as u32 + rgb[((2 * y + 1) * w + 2 * x + 1) * 3 + c] as u32;
                row[x * 3 + c] = ((a + 2) / 4) as u16;
            } }
        });
        let orig_lo = lo.clone();
        denoise_chroma_wavelet_rgb16_ex(&mut lo, hw, hh, iso, -1);
        let cbcr = |p: &[u16], i: usize| -> (f32, f32) {
            let (r, g, b) = (p[i * 3] as f32, p[i * 3 + 1] as f32, p[i * 3 + 2] as f32);
            (-0.168_736 * r - 0.331_264 * g + 0.5 * b, 0.5 * r - 0.418_688 * g - 0.081_312 * b)
        };
        rgb.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
            let fy = ((y as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (hh - 1) as f32);
            let y0 = fy.floor() as usize; let y1 = (y0 + 1).min(hh - 1); let ty = fy - y0 as f32;
            for x in 0..w {
                let fx = ((x as f32 + 0.5) / 2.0 - 0.5).clamp(0.0, (hw - 1) as f32);
                let x0 = fx.floor() as usize; let x1 = (x0 + 1).min(hw - 1); let tx = fx - x0 as f32;
                let mut dcb = 0.0f32; let mut dcr = 0.0f32;
                for &(yy, wy) in &[(y0, 1.0 - ty), (y1, ty)] { for &(xx, wx) in &[(x0, 1.0 - tx), (x1, tx)] {
                    let i = yy * hw + xx;
                    let (cb1, cr1) = cbcr(&lo, i); let (cb0, cr0) = cbcr(&orig_lo, i);
                    dcb += (cb1 - cb0) * wx * wy; dcr += (cr1 - cr0) * wx * wy;
                } }
                let dr = 1.402 * dcr; let dg = -0.344_136 * dcb - 0.714_136 * dcr; let db = 1.772 * dcb;
                for (c, d) in [dr, dg, db].iter().enumerate() {
                    row[x * 3 + c] = (row[x * 3 + c] as f32 + d).round().clamp(0.0, 65535.0) as u16;
                }
            }
        });
    }

    #[test]
    fn chroma_half_is_bit_identical_to_the_reference() {
        for &(w, h, iso) in &[(257usize, 193usize, 12800u32), (300, 200, 3200), (65, 41, 25600)] {
            let src = frame(w, h, (w * h) as u32);
            let mut a = src.clone();
            let mut b = src.clone();
            denoise_chroma_half(&mut a, w, h, iso);
            denoise_chroma_half_reference(&mut b, w, h, iso);
            assert!(a != src, "NR must actually change the frame at ISO {iso}");
            assert!(a == b, "{w}x{h} ISO {iso}: optimised chroma NR differs from the reference");
        }
    }

    #[test]
    fn lut_into_matches_allocating_form() {
        let n = 5;
        let lut: Vec<f32> = (0..n * n * n * 3).map(|i| ((i * 37) % 101) as f32 / 100.0).collect();
        let src = frame(31, 17, 7);
        let a = apply_lut_rgba(&src, &lut, n).unwrap();
        let mut b = vec![1u8; src.len() / 3 * 4];
        apply_lut_rgba_into(&src, &lut, n, &mut b).unwrap();
        assert_eq!(a, b);
        assert!(apply_lut_rgba_into(&src, &lut, n, &mut [0u8; 3]).is_err());
    }

    #[test]
    fn pack_rgb16_with_crop_matches_pack_then_crop() {
        let (w, h) = (13usize, 9usize);
        let f: Vec<[f32; 3]> = (0..w * h).map(|i| [i as f32 / 120.0 - 0.1, (i % 7) as f32 / 6.0, 1.2 - i as f32 / 100.0]).collect();
        let (full, fw, fh) = pack_rgb16(w, h, None, |i| f[i]);
        assert_eq!((fw, fh), (w, h));
        for (i, px) in f.iter().enumerate() {
            for c in 0..3 { assert_eq!(full[i * 3 + c], (px[c].clamp(0.0, 1.0) * 65535.0).round() as u16); }
        }
        let rect = rawler::imgop::Rect::new(rawler::imgop::Point::new(3, 1), rawler::imgop::Dim2::new(7, 5));
        let (cropped, cw, ch) = pack_rgb16(w, h, Some(rect), |i| f[i]);
        assert_eq!((cw, ch), (7, 5));
        for y in 0..ch { for x in 0..cw { for c in 0..3 {
            assert_eq!(cropped[(y * cw + x) * 3 + c], full[((y + 1) * w + x + 3) * 3 + c]);
        } } }
    }

    fn prepared_bayer(pattern: &str, w: usize, h: usize, crop: Option<rawler::imgop::Rect>) -> Prepared {
        let cfa = rawler::CFA::new(pattern);
        // Each site's value encodes its colour so the superpixel's channel routing is checkable;
        // the two greens differ so the mean is checked too.
        let pixels: Vec<f32> = (0..w * h).map(|i| {
            let (r, c) = (i / w, i % w);
            match cfa.color_at(r, c) { 0 => 0.25, 2 => 0.75, _ => if r % 2 == 0 { 0.4 } else { 0.6 } }
        }).collect();
        Prepared {
            px: PreparedPixels::Cfa { pixels, cfa_config: rawler::rawimage::CFAConfig { cfa, colors: Default::default() } },
            w, h, crop_rect: crop, iso: 100, make: String::new(), model: String::new(), orientation: 1,
            lens_model_meta: None, focal_meta: None, xyz_to_cam: [[0.0; 3]; 3],
        }
    }

    #[test]
    fn half_superpixel_routes_channels_for_every_bayer_phase_and_crop() {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 65535.0).round() as u16;
        for pat in ["RGGB", "BGGR", "GRBG", "GBRG"] {
            for crop in [None, Some(rawler::imgop::Rect::new(rawler::imgop::Point::new(1, 1), rawler::imgop::Dim2::new(6, 4)))] {
                let p = prepared_bayer(pat, 8, 6, crop);
                let (out, hw, hh) = half_superpixel(&p).expect("2x2 Bayer superpixels");
                assert_eq!((hw, hh), if crop.is_some() { (3, 2) } else { (4, 3) });
                for px in out.chunks_exact(3) {
                    assert_eq!(px, &[q(0.25), q((0.4 + 0.6) * 0.5), q(0.75)], "{pat} crop={}", crop.is_some());
                }
            }
        }
        let mut x = prepared_bayer("RGGB", 8, 6, None);
        x.px = PreparedPixels::Linear { pixels: vec![0.0; 8 * 6 * 3] };
        assert!(half_superpixel(&x).is_none(), "LinearRaw has no mosaic to superpixel");
    }
}

#[cfg(test)]
mod raw_bytes_hash_tests {
    use super::raw_bytes_hash;

    #[test]
    fn sampled_hash_is_stable_distinguishes_edits_and_never_indexes_out_of_range() {
        for len in [0usize, 10, 4096 * 512, 4096 * 512 + 1, 4096 * 600, 3_000_001, 31_457_280] {
            let a: Vec<u8> = (0..len).map(|i| (i.wrapping_mul(2654435761) >> 7) as u8).collect();
            assert_eq!(raw_bytes_hash(&a), raw_bytes_hash(&a.clone()));
            if len > 0 {
                let mut b = a.clone();
                b[len - 1] ^= 1; // tail edit
                assert_ne!(raw_bytes_hash(&a), raw_bytes_hash(&b), "len {len}");
                let mut c = a.clone();
                c[0] ^= 1; // header edit
                assert_ne!(raw_bytes_hash(&a), raw_bytes_hash(&c), "len {len}");
            }
            let mut d = a.clone();
            d.push(0); // different length
            assert_ne!(raw_bytes_hash(&a), raw_bytes_hash(&d), "len {len}");
        }
    }
}

#[cfg(test)]
mod chroma_streak_tests {
    use super::*;

    fn ycc(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
        (0.299 * r + 0.587 * g + 0.114 * b, -0.168_736 * r - 0.331_264 * g + 0.5 * b, 0.5 * r - 0.418_688 * g - 0.081_312 * b)
    }

    /// Noise-free, smoothly varying synthetic: a bright warm (skin-chroma) disc with soft shading
    /// on a darker bluish background. Every input chroma value varies smoothly, so the
    /// denoised output must too — a thin streak of different chroma inside the disc is the
    /// reported "blue lines across faces" artefact (__TM8072, ISO 12800, Fast RAW NR).
    fn scene(w: usize, h: usize) -> Vec<u16> {
        let (cx, cy, rad) = (w as f32 * 0.5, h as f32 * 0.5, w as f32 * 0.28);
        let mut out = vec![0u16; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                let inside = 1.0 / (1.0 + ((d - rad) / 6.0).exp());
                // shading: brighter toward the upper-left, like a lit face
                let shade = 1.0 + 0.6 * (-(dx + dy) / rad).tanh();
                let y_lum = 3000.0 + inside * 9000.0 * shade;
                let (cb, cr) = (800.0 * (1.0 - inside) - 900.0 * inside, 150.0 * (1.0 - inside) + 1400.0 * inside);
                let r = y_lum + 1.402 * cr;
                let g = y_lum - 0.344_136 * cb - 0.714_136 * cr;
                let b = y_lum + 1.772 * cb;
                let i = (y * w + x) * 3;
                out[i] = r.round().clamp(0.0, 65535.0) as u16;
                out[i + 1] = g.round().clamp(0.0, 65535.0) as u16;
                out[i + 2] = b.round().clamp(0.0, 65535.0) as u16;
            }
        }
        out
    }

    /// Largest thin-line chroma excursion inside the disc: |C(p) - mean(C(p-4), C(p+4))| along
    /// x and y, for Cb and Cr — a smooth field gives ~0, a 2-6px streak gives a spike.
    fn max_streak(rgb: &[u16], w: usize, h: usize) -> f32 {
        let c = |x: usize, y: usize| { let i = (y * w + x) * 3; let (_, cb, cr) = ycc(rgb[i] as f32, rgb[i + 1] as f32, rgb[i + 2] as f32); (cb, cr) };
        let (cx, cy, rad) = (w as f32 * 0.5, h as f32 * 0.5, w as f32 * 0.28);
        let mut worst = 0f32;
        for y in 4..h - 4 {
            for x in 4..w - 4 {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                if (dx * dx + dy * dy).sqrt() > rad - 30.0 { continue; }
                let p = c(x, y);
                for (a, b) in [(c(x - 4, y), c(x + 4, y)), (c(x, y - 4), c(x, y + 4))] {
                    worst = worst.max((p.0 - 0.5 * (a.0 + b.0)).abs()).max((p.1 - 0.5 * (a.1 + b.1)).abs());
                }
            }
        }
        worst
    }

    /// Sharp luma edge between two different hues: a darker bluish-grey field (left) against a
    /// brighter warm field (right). Returns the worst chroma/luma ratio drift from each side's
    /// own colour within 3..60px of the edge — chroma bled across the edge shows up here.
    fn edge_bleed(iso: u32) -> (f32, f32) {
        let (w, h) = (1024usize, 256usize);
        let side = |x: usize| -> (f32, f32, f32) { if x < w / 2 { (3000.0, 500.0, -150.0) } else { (12000.0, -1500.0, 2200.0) } };
        let mut input = vec![0u16; w * h * 3];
        for y in 0..h { for x in 0..w {
            let (yl, cb, cr) = side(x);
            let i = (y * w + x) * 3;
            input[i] = (yl + 1.402 * cr).round() as u16;
            input[i + 1] = (yl - 0.344_136 * cb - 0.714_136 * cr).round() as u16;
            input[i + 2] = (yl + 1.772 * cb).round() as u16;
        } }
        let mut out = input.clone();
        denoise_chroma_wavelet_rgb16(&mut out, w, h, iso);
        let ratio = |px: &[u16], i: usize| { let (yl, cb, cr) = ycc(px[i] as f32, px[i + 1] as f32, px[i + 2] as f32); (cb / yl, cr / yl) };
        let (mut before, mut after) = (0f32, 0f32);
        for y in (0..h).step_by(8) { for x in (w / 2 - 60..w / 2 - 3).chain(w / 2 + 3..w / 2 + 60) {
            let (yl, cb, cr) = side(x);
            let (rb, rr) = (cb / yl, cr / yl);
            let i = (y * w + x) * 3;
            let (ib, ir) = ratio(&input, i);
            let (ob, or) = ratio(&out, i);
            before = before.max((ib - rb).abs()).max((ir - rr).abs());
            after = after.max((ob - rb).abs()).max((or - rr).abs());
        } }
        (before, after)
    }

    #[test]
    fn chroma_wavelet_does_not_bleed_chroma_across_a_sharp_luma_edge() {
        for iso in [6400u32, 12800] {
            let (before, after) = edge_bleed(iso);
            eprintln!("ISO {iso}: worst chroma/luma drift near the edge: input {before:.4}, denoised {after:.4}");
            assert!(after <= before + 0.02, "ISO {iso}: chroma bled across the luma edge: drift {after:.4} (input {before:.4})");
        }
    }

    #[test]
    fn chroma_wavelet_leaves_no_thin_streaks_on_smooth_skin() {
        let (w, h) = (1024usize, 1024usize);
        let input = scene(w, h);
        let before = max_streak(&input, w, h);
        let mut out = input.clone();
        denoise_chroma_wavelet_rgb16(&mut out, w, h, 12800);
        let after = max_streak(&out, w, h);
        eprintln!("max thin-line chroma excursion: input {before:.1}, denoised {after:.1}");
        assert!(after <= before + 15.0, "chroma NR drew a thin chroma streak: excursion {after:.1} (input {before:.1})");
    }
}

#[cfg(test)]
mod wide_decode_tests {
    use super::*;

    const WB: [f32; 3] = [2.0, 1.0, 1.6];

    fn cell(rggb: [f32; 4]) -> [f32; 4] {
        let mut px = rggb.to_vec();
        rebuild_clipped_wide(&mut px, 2, &rawler::cfa::CFA::new("RGGB"), WB);
        std::array::from_fn(|k| px[k] / WIDE_SCALE)
    }

    #[test]
    fn colour_above_white_is_kept() {
        assert_eq!(cell([0.62, 0.90, 0.90, 1.35]), [0.62, 0.90, 0.90, 1.35]);
    }

    #[test]
    fn clipped_green_is_rebuilt_from_red_and_blue() {
        let v = cell([1.7, 1.0, 1.0, 1.5]);
        assert!(v[1] > 1.55 && v[1] == v[2] && v[0] == 1.7 && v[3] == 1.5, "{v:?}");
    }

    #[test]
    fn a_fully_clipped_cell_is_neutral() {
        assert_eq!(cell([2.0, 1.0, 1.0, 1.6]), [2.0; 4]);
    }

    #[test]
    fn odd_sizes_and_other_mosaics_are_safe() {
        let mut px = vec![0.4f32; 15];
        rebuild_clipped_wide(&mut px, 5, &rawler::cfa::CFA::new("RGGB"), WB);
        assert!(px.iter().all(|v| *v == 0.2));
        let mut px = vec![1.5f32; 36];
        rebuild_clipped_wide(&mut px, 6, &rawler::cfa::CFA::new("GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG"), WB);
        assert!(px.iter().all(|v| *v == 0.5));
    }

    #[test]
    fn a_denoised_frame_gets_its_colour_back_and_stays_clean() {
        // Dark ground under a bright sky; the "model" removed the noise, lifted the ground and dulled red in the sky.
        let (w, h) = (203, 157);
        let truth = |y: usize| if y < 80 { [0.6f32, 0.7, 0.8] } else { [0.03, 0.035, 0.04] };
        let u = |v: f32| (v * 65535.0).round() as u16;
        let (mut noisy, mut clean) = (vec![], vec![]);
        for y in 0..h {
            for x in 0..w {
                let t = truth(y);
                let n = (((x * 7919 + y * 104729) % 101) as f32 / 50.0 - 1.0) * 0.2;
                noisy.extend(t.map(|v| u(v * (1.0 + n))));
                clean.extend(if y < 80 { [u(t[0] * 0.95), u(t[1]), u(t[2])] } else { t.map(|v| u(v * 1.5)) });
            }
        }
        match_local_colour(&noisy, &mut clean, w);
        for y in 0..h {
            for x in 0..w {
                for c in 0..3 {
                    let (v, t) = (clean[(y * w + x) * 3 + c] as f32 / 65535.0, truth(y)[c]);
                    assert!((v - t).abs() < 0.03 * t + 0.002, "{x},{y},{c}: {v} for {t}");
                }
            }
        }
        match_local_colour(&[], &mut [], 0);
    }

    #[test]
    fn lut_input_is_the_square_root() {
        assert_eq!(sqrt_rgb16(&[0, 65535, 16384]), vec![0, 65535, 32768]);
    }
}

#[cfg(test)]
mod hue_defringe_tests {
    use super::*;

    const W: usize = 64;
    fn frame(px: impl Fn(usize, usize) -> [f32; 3]) -> Vec<u16> {
        (0..W * W).flat_map(|i| px(i % W, i / W)).map(|v| (v * 65535.0) as u16).collect()
    }
    /// Green over red at one pixel (1 = grey).
    fn green(rgb: &[u16], x: usize, y: usize) -> f32 {
        rgb[(y * W + x) * 3 + 1] as f32 / rgb[(y * W + x) * 3] as f32
    }

    #[test]
    fn fine_leaves_against_a_white_sky_keep_their_green() {
        let leaf = |x: usize, y: usize| (x / 3 + y / 3) % 2 == 0;
        let mut f = frame(|x, y| if leaf(x, y) { [0.10, 0.16, 0.05] } else { [0.95; 3] });
        let before = green(&f, 31, 31);
        assert!(leaf(31, 31) && before > 1.5);
        hue_defringe_gated(&mut f, W, W, 0.05);
        assert!((green(&f, 31, 31) - before).abs() < 0.05, "{} -> {}", before, green(&f, 31, 31));
    }

    #[test]
    fn green_specks_on_sparkling_water_are_greyed() {
        let speck = |x: usize, y: usize| x % 12 == 7 && y % 12 == 7;
        let mut f = frame(|x, y| if speck(x, y) { [0.20, 0.32, 0.10] } else if x % 6 < 2 { [0.9; 3] } else { [0.08; 3] });
        hue_defringe_gated(&mut f, W, W, 0.05);
        assert!(green(&f, 31, 31) < 1.08, "{}", green(&f, 31, 31));
    }
}
