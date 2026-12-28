// AI noise reduction for JPEG/HEIC/PNG/TIFF photos: darktable 5.6's `denoise-nind` (U-Net trained on the Natural Image Noise
// Dataset, GPL-3.0). RAW files use rawdenoise.rs instead, which works on the sensor data. Provenance, licence and the comparison
// that chose this model: vendor/photodenoise/README.md.
//
// Model contract: input "input" f32 [1,3,768,768] RGB as displayed (gamma-encoded), 0..1; output "output", same shape and range.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::rawdenoise::create_session_threaded;
use crate::sam::{input, run_session, SamSession};

const TILE: usize = 768;
/// Real context around each kept block. The network pads with black, which leaves a dark band on the outermost pixels.
const HALO: usize = 32;
const STEP: usize = TILE - 2 * HALO;
/// The network shifts colour and brightness slightly. Averages over blocks this size are taken back from the photo itself.
const TONE_BLOCK: usize = 64;

static MODEL_PATH: OnceLock<PathBuf> = OnceLock::new();

pub fn set_model_path(path: PathBuf) {
    let _ = MODEL_PATH.set(path);
}
pub fn model_available() -> bool {
    MODEL_PATH.get().map(|p| p.exists()).unwrap_or(false)
}

fn session() -> Result<&'static Mutex<SamSession>, String> {
    static S: OnceLock<Result<Mutex<SamSession>, String>> = OnceLock::new();
    S.get_or_init(|| {
        let path = MODEL_PATH.get().ok_or("photo noise reduction model path not set")?;
        if !path.exists() {
            return Err(format!("photo noise reduction model not found at {}", path.display()));
        }
        create_session_threaded(path, crate::rawdenoise::num_cpus_physical()).map(Mutex::new)
    })
    .as_ref()
    .map_err(|e| e.clone())
}

fn mirror(v: i64, len: usize) -> usize {
    let period = 2 * len as i64;
    let v = v.rem_euclid(period);
    (if v < len as i64 { v } else { period - 1 - v }) as usize
}

fn denoise_tile(planar: Vec<f32>) -> Result<Vec<f32>, String> {
    let side = TILE as i64;
    let out = run_session(session()?, vec![input("input", planar, &[1, 3, side, side])], &["output"])?;
    let out = out.into_iter().next().ok_or("photo noise reduction: no output")?;
    if out.len() != 3 * TILE * TILE {
        return Err(format!("photo noise reduction: unexpected output size {}", out.len()));
    }
    Ok(out)
}

/// Mean of (photo - denoised) per TONE_BLOCK, per channel.
fn tone_grid(photo: &[u8], clean: &[u8], w: usize, h: usize) -> (Vec<[f32; 3]>, usize, usize) {
    let (gw, gh) = (w.div_ceil(TONE_BLOCK), h.div_ceil(TONE_BLOCK));
    let mut grid = vec![[0f32; 3]; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let (y1, x1) = (((gy + 1) * TONE_BLOCK).min(h), ((gx + 1) * TONE_BLOCK).min(w));
            let mut sum = [0i64; 3];
            for y in gy * TONE_BLOCK..y1 {
                for x in gx * TONE_BLOCK..x1 {
                    let i = (y * w + x) * 3;
                    for c in 0..3 {
                        sum[c] += photo[i + c] as i64 - clean[i + c] as i64;
                    }
                }
            }
            let n = ((y1 - gy * TONE_BLOCK) * (x1 - gx * TONE_BLOCK)) as f32;
            grid[gy * gw + gx] = sum.map(|s| s as f32 / n);
        }
    }
    (grid, gw, gh)
}

/// Position between block centres: the two blocks and the weight of the second.
fn between(v: usize, blocks: usize) -> (usize, usize, f32) {
    let p = ((v as f32 + 0.5) / TONE_BLOCK as f32 - 0.5).clamp(0.0, (blocks - 1) as f32);
    let a = p as usize;
    (a, (a + 1).min(blocks - 1), p - a as f32)
}

/// Denoises an RGB8 photo. `strength` 0..1 blends from the photo to the full result. `progress(done, total)` is called per tile.
pub fn denoise(rgb: &[u8], w: usize, h: usize, strength: f32, progress: &dyn Fn(usize, usize), cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    denoise_with(rgb, w, h, strength, progress, cancel, &denoise_tile)
}

fn denoise_with(
    rgb: &[u8],
    w: usize,
    h: usize,
    strength: f32,
    progress: &dyn Fn(usize, usize),
    cancel: &AtomicBool,
    run: &dyn Fn(Vec<f32>) -> Result<Vec<f32>, String>,
) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || rgb.len() != w * h * 3 {
        return Err(format!("photo noise reduction: rgb length {} does not match {w}x{h}x3", rgb.len()));
    }
    let (cols, rows) = (w.div_ceil(STEP), h.div_ceil(STEP));
    let mut out = vec![0u8; rgb.len()];
    for ty in 0..rows {
        for tx in 0..cols {
            if cancel.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            let (x0, y0) = (tx * STEP, ty * STEP);
            let xs: Vec<usize> = (0..TILE).map(|x| mirror((x0 + x) as i64 - HALO as i64, w)).collect();
            let mut tile = vec![0f32; 3 * TILE * TILE];
            for y in 0..TILE {
                let sy = mirror((y0 + y) as i64 - HALO as i64, h);
                for (x, sx) in xs.iter().enumerate() {
                    for c in 0..3 {
                        tile[(c * TILE + y) * TILE + x] = rgb[(sy * w + sx) * 3 + c] as f32 / 255.0;
                    }
                }
            }
            let clean = run(tile)?;
            for y in 0..STEP.min(h - y0) {
                for x in 0..STEP.min(w - x0) {
                    let d = ((y0 + y) * w + x0 + x) * 3;
                    for c in 0..3 {
                        let v = clean[(c * TILE + y + HALO) * TILE + x + HALO];
                        // A value that is not a number keeps the photo's own pixel.
                        out[d + c] = if v.is_finite() { (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } else { rgb[d + c] };
                    }
                }
            }
            progress(ty * cols + tx + 1, rows * cols);
        }
    }
    let (grid, gw, gh) = tone_grid(rgb, &out, w, h);
    let xs: Vec<_> = (0..w).map(|x| between(x, gw)).collect();
    for y in 0..h {
        let (ya, yb, fy) = between(y, gh);
        for (x, &(xa, xb, fx)) in xs.iter().enumerate() {
            let i = (y * w + x) * 3;
            for c in 0..3 {
                let top = grid[ya * gw + xa][c] * (1.0 - fx) + grid[ya * gw + xb][c] * fx;
                let bottom = grid[yb * gw + xa][c] * (1.0 - fx) + grid[yb * gw + xb][c] * fx;
                let clean = (out[i + c] as f32 + top * (1.0 - fy) + bottom * fy).clamp(0.0, 255.0);
                let photo = rgb[i + c] as f32;
                out[i + c] = (photo + (clean - photo) * strength + 0.5) as u8;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(w: usize, h: usize) -> Vec<u8> {
        (0..h).flat_map(|y| (0..w).flat_map(move |x| [(x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) % 251) as u8])).collect()
    }
    fn go(rgb: &[u8], w: usize, h: usize, strength: f32, run: &dyn Fn(Vec<f32>) -> Result<Vec<f32>, String>) -> Vec<u8> {
        denoise_with(rgb, w, h, strength, &|_, _| {}, &AtomicBool::new(false), run).unwrap()
    }

    #[test]
    fn tiles_go_back_where_they_came_from() {
        for (w, h) in [(1500, 730), (704, 704), (20, 9), (1, 1)] {
            let rgb = ramp(w, h);
            assert_eq!(go(&rgb, w, h, 1.0, &|t| Ok(t)), rgb, "{w}x{h}");
        }
    }

    #[test]
    fn colour_shift_of_the_model_is_taken_back() {
        let rgb = vec![120u8; 900 * 300 * 3];
        let shifted = |t: Vec<f32>| Ok(t.iter().enumerate().map(|(i, v)| v + if i < TILE * TILE { 0.1 } else { -0.05 }).collect());
        assert!(go(&rgb, 900, 300, 1.0, &shifted).iter().all(|v| (*v as i32 - 120).abs() <= 1));
    }

    #[test]
    fn strength_zero_and_bad_values_keep_the_photo() {
        let rgb = ramp(300, 200);
        assert_eq!(go(&rgb, 300, 200, 0.0, &|t| Ok(vec![0.5; t.len()])), rgb);
        assert_eq!(go(&rgb, 300, 200, 1.0, &|t| Ok(vec![f32::NAN; t.len()])), rgb);
    }

    #[test]
    fn cancel_stops_the_run() {
        let stop = AtomicBool::new(false);
        let r = denoise_with(&ramp(1500, 100), 1500, 100, 1.0, &|_, _| stop.store(true, Ordering::Relaxed), &stop, &|t| Ok(t));
        assert_eq!(r.err().as_deref(), Some("cancelled"));
    }

    /// Real inference: noise on a flat grey goes down a lot and the level stays.
    #[test]
    fn real_model_removes_noise() {
        let model = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vendor/photodenoise/model.onnx");
        if !model.exists() {
            eprintln!("skipping: {} not present in this checkout", model.display());
            return;
        }
        crate::sam::set_dylib_path(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(crate::platform::ort_lib_dev_path()));
        set_model_path(model);
        let (w, h) = (800usize, 300usize);
        let mut seed = 1u32;
        let rgb: Vec<u8> = (0..w * h * 3)
            .map(|_| {
                let mut sum = 0i32;
                for _ in 0..4 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    sum += (seed >> 26) as i32;
                }
                (110 + (sum - 126) / 2) as u8
            })
            .collect();
        let spread = |v: &[u8]| {
            let mean = v.iter().map(|x| *x as f64).sum::<f64>() / v.len() as f64;
            (mean, (v.iter().map(|x| (*x as f64 - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt())
        };
        let out = denoise(&rgb, w, h, 1.0, &|_, _| {}, &AtomicBool::new(false)).expect("denoise");
        let ((m0, s0), (m1, s1)) = (spread(&rgb), spread(&out));
        assert!((m0 - m1).abs() < 1.5, "level {m0} -> {m1}");
        assert!(s1 < s0 * 0.4, "noise {s0} -> {s1}");
    }
}
