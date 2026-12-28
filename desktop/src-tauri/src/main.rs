// Chromasmith desktop shell — a thin native wrapper around the single-file web app
// (chromasmith-22.html, staged into dist/ unmodified by build-desktop.sh). No app logic
// lives here: this only wires OS-level integration (native menu bar, file dialogs) on top.
// The frontend listens for the "menu-*" events emitted below (see desktop-native.js) and
// calls the SAME JS functions the on-screen buttons already call — no duplicated logic.
//
// Windows only: a plain Rust binary defaults to the console subsystem, which pops up a
// terminal window alongside the app on every launch (harmless on macOS/Linux, where the
// GUI subsystem is the only one). `windows_subsystem = "windows"` switches to the GUI
// subsystem instead — kept debug-only-console via cfg_attr so `cargo tauri dev`/`cargo run`
// still show println!/log output in a console, matching Tauri's own project-template default.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{Emitter, Manager};

// DEV-ITERATION MODE: read dist/ straight off disk on every request instead of embedding it
// into the binary at compile time. include_dir!'s compile-time byte-literal embedding of the
// ~7MB dist/ folder made every JS/HTML-only tweak force an 10+ minute full Rust rebuild — far
// too slow while the native RAW pipeline is still being iterated on. Resolved once at startup
// (see DIST_DIR_RESOLVED/dist_dir below, set from .setup()) instead of a compile-time constant:
// prefers the bundled "dist" resource (declared in tauri.conf.json's bundle.resources, same
// pattern as the onnxruntime dylib below) so a packaged .app is portable to any Mac, and falls
// back to $CARGO_MANIFEST_DIR/../dist for `cargo tauri dev` (CARGO_MANIFEST_DIR is
// desktop/src-tauri; the real staged output — build-desktop.mjs's target, matching
// tauri.conf.json's own `build.frontendDist: "../dist"` — lives one level up, at desktop/dist,
// NOT desktop/src-tauri/dist). This was wrong (missing the `../`) for who knows how long without
// being noticed: this app's actual mac dev-iteration loop is `npm run preview`
// (test/preview_server.mjs), not `cargo tauri dev` — see build-desktop.sh's own comment on why —
// so the dev_fallback branch here almost never actually ran; `install-app.sh` builds a real
// release bundle instead, where the CORRECT "bundled" branch above is what gets exercised. Found
// live, the hard way, the first time this port actually ran `cargo tauri dev` on Windows: it
// 404'd on literally every asset, including index.html itself.
static DIST_DIR_RESOLVED: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
fn dist_dir() -> PathBuf {
    DIST_DIR_RESOLVED
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist"))
}

mod platform;
mod lens_correct;
mod formats;
mod still_decode;
mod canon;
mod library;
mod strip_cache;
mod trash_undo;
mod raw_decode;
mod arcface;
mod clip;
mod dino;
mod faceparse;
mod petdetect;
mod depth;
mod landscape;
mod matte;
mod photodenoise;
mod superres;
mod inpaint_alpha;
mod inpaint;
mod auxiliary;
mod scrfd;
mod sam;
mod rawdenoise;
mod film_negative;
mod tiff_meta;
#[cfg(target_os = "macos")]
mod gainmap;
mod gainmap_uhdr;
#[cfg(target_os = "macos")]
mod fastthumb;
#[cfg(windows)]
mod winthumb;
#[cfg(target_os = "macos")]
mod videothumb;
#[cfg(target_os = "macos")]
mod videodecode;
#[cfg(windows)]
mod winvideothumb;
mod subject;
mod ingest;
mod dropimport;
mod catalog;
mod smart_albums;
mod catalog_backup;
mod session;
mod recipe_batch;
mod raw_review_jobs;
mod publish;
mod lightroom_preset_import;
mod geocode;
mod dcp_store;
mod diag;
mod merge;
mod bgwork;

/// Minimal percent-decoder for request paths (e.g. "%20" -> " "). No crate needed for this.
// The bundled DCP profiles (vendor/dcp/) only cover cameras we actually have .dcp files for
// (Panasonic DC-S9, Sony DSC-RX100M5 — see vendor/dcp/*.dcp). Applying one to a DIFFERENT
// sensor's data wouldn't error — it would just silently produce wrong colors (a much worse
// failure mode than not opening at all). JS already picks the file by detected camera
// (peek_raw_camera + getDcpLUT's cameraPrefix), so this is a defense-in-depth backstop, not the
// primary gate — the actual profile BYTES only ever come from the bundled `vendor/dcp/` files or
// dcp_store.rs's own independently traversal-hardened resolver, never from this check. Downgrade
// an unsupported/mismatched "lut" request to the plain linear16 body instead.
// Used identically by decode_raw_v2 and denoise_raw_high — one definition, not two that can
// silently drift apart.
//
// ⚠️ docs/ROADMAP.md's F1 (Adobe on-disk DCP resolver): a fixed 2-brand allowlist (`["panasonic",
// "sony"]`) can't scale to the 393 cameras `dcp_store.rs` can now resolve profiles for. Replaced
// with a POSITIVE assertion instead: `lut_key` (the `dcp:<prefix>:<style>` cache key JS is
// requesting) must itself start with a case-insensitive match of the file's OWN decoded make —
// i.e. a Sony-decoded file can only apply a "dcp:Sony …" key, regardless of which specific model
// JS resolved. This scales to any brand while still catching the class of bug it exists for
// (applying one camera's colour matrix to a different camera's pixels).
fn effective_dcp_mode<'a>(mode: &'a str, make: &str, lut_key: Option<&str>) -> (&'a str, u32) {
    let make_lower = make.trim().to_lowercase();
    let has_dcp_support = !make_lower.is_empty()
        && lut_key
            .and_then(|k| k.strip_prefix("dcp:"))
            .is_some_and(|prefix_and_style| prefix_and_style.to_lowercase().starts_with(&make_lower));
    let effective_mode = if mode == "lut" && !has_dcp_support { "linear16" } else { mode };
    let used_lut = if effective_mode == "lut" { 1u32 } else { 0u32 };
    (effective_mode, used_lut)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ── Native RW2 decode + develop, no base64 anywhere ─────────────────────────────────────
// (see raw_decode.rs for why native: WKWebView's SharedArrayBuffer support isn't reliable
// enough for the browser build's libraw-wasm decoder in this shell.)
//
// The JS side bakes the DCP color transform into a 65^3 LUT once per profile (bakeDcpLUT)
// and registers it here; each decode then runs entirely in Rust — rawler decode + PPG
// demosaic + rayon-parallel LUT apply — and returns display-ready RGBA8. This removed the
// two big costs measured in the old flow: a 24M-pixel trilinear loop on the JS main thread,
// and base64/oversized buffers over IPC (request was a 33MB base64 string; response was
// 145MB of u16 RGB that JS immediately quantized to 8-bit anyway).
//
// Request framing (raw invoke body, no JSON): [u32 jsonLen][json utf8][payload]
//   store_dcp_lut json {"key": "..."}     payload = little-endian f32 LUT data (65^3*3)
//   decode_raw_v2 json {"mode":"lut","lutKey":"..."} or {"mode":"srgb"} or {"mode":"linear16"}
//                 payload = the RW2 file bytes
// decode_raw_v2 response: [u32 w][u32 h][u32 iso][RGBA8 | u16 RGB LE (linear16 mode)]
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;
static DCP_LUTS: Mutex<Option<HashMap<String, std::sync::Arc<Vec<f32>>>>> = Mutex::new(None);
// CHR-162: LUT keys registered for a DNG's OWN embedded profile (`dcp:<make model>:dng-<hash>`)
// whose file carries a ProfileGainTableMap -> the camera-RGB -> ProPhoto(exposed) matrix that
// map's input weights need. Presence means "apply the file's gain map before this LUT".
static DNG_GAIN_M: Mutex<Option<HashMap<String, [f32; 9]>>> = Mutex::new(None);

/// Input of a LUT that has Exposure baked in: the square root of the light, with Auto's area lift when the request has one
/// (`area`: [shadows, highlights, stops], from fxDevArea in chromasmith-22.html).
fn lut_wide_input(rgb16: &[u16], decoded: &raw_decode::DecodedRaw, json: &serde_json::Value) -> Vec<u16> {
    let mut v = raw_decode::sqrt_rgb16(rgb16);
    if let Some([sh, hl, ev]) = json["area"].as_array().map(Vec::as_slice) {
        let f = |x: &serde_json::Value| x.as_f64().unwrap_or(0.0) as f32;
        raw_decode::area_lift(&mut v, decoded.width as usize, decoded.height as usize, [f(sh), f(hl), f(ev)]);
    }
    v
}

/// The RGB16 a LUT should be applied to: the decode itself, or — for an embedded-DNG-profile key
/// registered with a gain matrix — the decode with the file's ProfileGainTableMap applied.
fn lut_input_rgb16<'a>(lut_key: &str, file: &[u8], decoded: &'a raw_decode::DecodedRaw) -> std::borrow::Cow<'a, [u16]> {
    let m = DNG_GAIN_M.lock().ok().and_then(|g| g.as_ref().and_then(|h| h.get(lut_key).copied()));
    match m.and_then(|m| raw_decode::parse_dng_gain_map(file).map(|gm| (m, gm))) {
        Some((m, gm)) => std::borrow::Cow::Owned(raw_decode::apply_dng_gain_map(
            &decoded.rgb16, decoded.width as usize, decoded.height as usize, &gm, &m)),
        None => std::borrow::Cow::Borrowed(&decoded.rgb16),
    }
}

// Single-slot cache for the EXPENSIVE half of decode_raw_v2 (demosaic — the multi-second cost;
// see raw_decode.rs's own header comment) keyed by a hash of the raw bytes + every parameter that
// actually changes the demosaic (nr/demosaic_algo/fast/autoLens/lensOverride). Switching only the
// RAW profile ("RAW profile" dropdown → mode/lutKey) changes NONE of those, so it now hits this
// cache and skips straight to the cheap LUT application — this is what makes a profile switch on
// an already-open RAW near-instant instead of re-running PPGDemosaic from scratch, matching the
// SAM_EMBED/Sam2EmbedCache "one photo edited at a time, newest wins" pattern already used above.
struct RawDecodeCacheEntry {
    key: u64,
    decoded: std::sync::Arc<raw_decode::DecodedRaw>,
}
static RAW_DECODE_CACHE: Mutex<Option<RawDecodeCacheEntry>> = Mutex::new(None);

/// Rayon pool for the user-waiting RAW open/refine (decode_raw_v2 with a DCP LUT). The global
/// pool is capped at cores-2 workers at QoS "utility" so background scans can't starve the UI;
/// applied to an interactive open it made the same decode ~1.1s slower than a default-QoS
/// 8-thread run (measured with dump_rw2, CHR-121). This pool has one worker per core at QoS
/// user-initiated. CS_INTERACTIVE_POOL=0 falls back to the global pool for A/B.
static INTERACTIVE_POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();

fn on_interactive_pool<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    // Already on the export-prefetch pool: stay there (its par_iters use its own 2 workers).
    if std::thread::current().name().is_some_and(|n| n.starts_with("cs-export-prefetch")) { return f(); }
    let pool = INTERACTIVE_POOL.get_or_init(|| {
        if std::env::var("CS_INTERACTIVE_POOL").as_deref() == Ok("0") { return None; }
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        rayon::ThreadPoolBuilder::new()
            .num_threads(cores)
            .thread_name(|i| format!("cs-interactive-{i}"))
            .start_handler(|_| {
                #[cfg(target_os = "macos")]
                unsafe {
                    extern "C" { fn pthread_set_qos_class_self_np(q: u32, p: i32) -> i32; }
                    let _ = pthread_set_qos_class_self_np(0x19, 0); // QOS_CLASS_USER_INITIATED
                }
            })
            .build()
            .ok()
    });
    match pool { Some(p) => p.install(f), None => f() }
}

/// Batch-export prefetch (decode_raw_v2 with `background: true`): the NEXT photo's decode runs
/// while the current photo renders/encodes in the WebView. On the all-cores user-initiated pool
/// it slowed that render/encode by about its own cost (real-app EXPORT_DIAG, 4-core i5), so it
/// gets two workers at QoS utility and only uses cycles the export leaves spare.
static PREFETCH_POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();

fn on_prefetch_pool<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    let threads = std::env::var("CS_PREFETCH_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(2usize).max(1);
    on_utility_pool(&PREFETCH_POOL, "cs-export-prefetch", threads, f)
}

/// Idle preview building (cache_raw_decode background=true): under half the cores. It starts after
/// 2.5 s without input and one photo cannot be interrupted, so on the global pool (6 of 8 threads,
/// ~490% CPU) whatever the user did next shared the machine with it for up to 3 s: Library fling
/// frames went from ~35 ms to ~110 ms.
static PREVIEW_POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();

fn on_preview_pool<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    on_utility_pool(&PREVIEW_POOL, "cs-preview", (cores / 2).saturating_sub(1).max(2), f)
}

fn on_utility_pool<R: Send>(
    slot: &std::sync::OnceLock<Option<rayon::ThreadPool>>, name: &'static str, threads: usize, f: impl FnOnce() -> R + Send,
) -> R {
    let pool = slot.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(move |i| format!("{name}-{i}"))
            .start_handler(|_| {
                #[cfg(target_os = "macos")]
                unsafe {
                    extern "C" { fn pthread_set_qos_class_self_np(q: u32, p: i32) -> i32; }
                    let _ = pthread_set_qos_class_self_np(0x11, 0); // QOS_CLASS_UTILITY
                }
            })
            .build()
            .ok()
    });
    match pool { Some(p) => p.install(f), None => f() }
}

/// RAW review is user-waiting work like an editor open, so it shares the established
/// user-initiated pool. Full-cache batch work keeps its existing caller/global-pool placement.
fn run_raw_cache_development<R: Send>(display_only: bool, f: impl FnOnce() -> R + Send) -> R {
    if display_only { on_interactive_pool(f) } else { f() }
}

/// Shared native RAW development used by full/review cache generation and transient detail crops.
/// The caller chooses the foreground interactive pool; this function itself never persists or
/// inserts frames into either cache.
fn develop_raw_frame(
    path: &str,
    recipe_key: &str,
    bytes: &[u8],
    mode: &str,
    lut_key: &str,
    raw_nr: &str,
    auto_lens: bool,
    demosaic_algo: &str,
    lens_override: &str,
    lens_override_focal: f64,
    want_hdr_companion: bool,
) -> Result<(raw_decode::DecodedRaw, Vec<u8>, bool, Option<Vec<u8>>), String> {
    let demosaic_algo = match demosaic_algo {
        "" | "ahd" | "vng" | "mhc" | "markesteijn1" | "markesteijn3" => demosaic_algo,
        _ => "",
    };
    let lens_override = match (
        lens_override.is_empty(),
        lens_override_focal.is_finite() && lens_override_focal > 0.0,
    ) {
        (false, true) => Some((lens_override, lens_override_focal as f32)),
        _ => None,
    };
    let nr = match raw_nr {
        "off" => raw_decode::NrTier::Off,
        "chroma" => raw_decode::NrTier::Chroma,
        _ => raw_decode::NrTier::Fast,
    };
    let decoded =
        raw_decode::decode_rw2_bytes(bytes, auto_lens, nr, demosaic_algo, false, lens_override)?;
    let (effective_mode, _) = effective_dcp_mode(
        mode,
        &decoded.make,
        (!lut_key.is_empty()).then_some(lut_key),
    );
    let mut hdr_clear = false;
    let mut hdr_blob = None;
    let rgba = if effective_mode == "lut" {
        let guard = DCP_LUTS
            .lock()
            .map_err(|e| format!("DCP LUT cache lock poisoned: {e}"))?;
        let lut = guard
            .as_ref()
            .and_then(|m| m.get(lut_key).cloned())
            .ok_or_else(|| format!("LUT '{lut_key}' not registered"))?;
        let n = ((lut.len() / 3) as f64).cbrt().round() as usize;
        drop(guard);
        let lut_input = lut_input_rgb16(lut_key, bytes, &decoded);
        if want_hdr_companion {
            let (rgba, e) = raw_decode::apply_lut_rgba_ext(&lut_input, &lut, n)?;
            hdr_clear = !e.iter().any(|v| *v > 1.05);
            hdr_blob = library::build_hdr_ext_blob(path, recipe_key, decoded.width, decoded.height, &e);
            rgba
        } else {
            // Detail crops need the exact SDR body but no scene-linear companion allocation.
            raw_decode::apply_lut_rgba(&lut_input, &lut, n)?
        }
    } else {
        raw_decode::srgb_rgba(&decoded.rgb16, decoded.xyz_to_cam)
    };
    Ok((decoded, rgba, hdr_clear, hdr_blob))
}

// The explicit RAW-cache action already pays the full decode cost. Keep that developed frame
// in-process so reopening it in the same session does not decode the RAW again.
struct RawEditorCacheEntry {
    path: String,
    recipe_key: String,
    mtime: u64,
    size: u64,
    width: u32,
    height: u32,
    rgba: std::sync::Arc<Vec<u8>>,
}
static RAW_EDITOR_CACHE: Mutex<Vec<RawEditorCacheEntry>> = Mutex::new(Vec::new());

/// Byte budget for RAW_EDITOR_CACHE. The old cap was 3 ENTRIES, i.e. 3 x 96MB (a 24MP RGBA frame) = 288MB for a 24MP body
/// but 3 x 360MB = >1GB for a 100MP one; counting bytes keeps the worst case flat whatever the sensor. The newest frame is
/// always kept (it is the one about to be reopened), however large.
const RAW_EDITOR_CACHE_BYTES: usize = 256 * 1024 * 1024;

/// Evicts oldest-first until the cache fits `budget` bytes (never evicting the newest entry). Pure, for testing.
fn raw_editor_cache_trim(sizes: &mut Vec<usize>, budget: usize) -> usize {
    let mut dropped = 0;
    while sizes.len() > 1 && sizes.iter().sum::<usize>() > budget {
        sizes.remove(0);
        dropped += 1;
    }
    dropped
}

/// Inserts a developed frame into RAW_EDITOR_CACHE (FIFO, bounded by RAW_EDITOR_CACHE_BYTES and 3 entries).
fn raw_editor_cache_insert(path: &str, recipe_key: &str, mtime: u64, size: u64, width: u32, height: u32,
                           rgba: std::sync::Arc<Vec<u8>>) {
    if let Ok(mut guard) = RAW_EDITOR_CACHE.lock() {
        guard.retain(|entry| !(entry.path == path && entry.recipe_key == recipe_key));
        guard.push(RawEditorCacheEntry {
            path: path.to_string(), recipe_key: recipe_key.to_string(), mtime, size, width, height, rgba,
        });
        const MAX_IN_PROCESS_RAW_CACHES: usize = 3;
        if guard.len() > MAX_IN_PROCESS_RAW_CACHES { guard.remove(0); }
        let mut sizes: Vec<usize> = guard.iter().map(|e| e.rgba.len()).collect();
        let drop_n = raw_editor_cache_trim(&mut sizes, RAW_EDITOR_CACHE_BYTES);
        guard.drain(..drop_n);
    }
}

/// Persists a final developed RAW frame: the lossless PNG the next launch reopens from, and the
/// 2560px display proxy the Library/editor show first. Shared by the batch action
/// (cache_raw_decode) and every interactive open (decode_raw_v2 with cachePath) so the two can
/// never write different shapes or keys.
fn persist_decoded_rgba(path: &str, recipe_key: &str, width: u32, height: u32, rgba: &[u8],
                        file_name: &str, stage_t: &mut std::time::Instant) -> Result<(), String> {
    library::write_decode_cache_rgba(path, recipe_key, width, height, rgba)?;
    diag::stage("cache", file_name, "qoi_write", stage_t);
    library::write_display_cache_from_rgba(path, recipe_key, width, height, rgba, 2560, file_name, stage_t)?;
    Ok(())
}

/// One background worker for writing developed frames to the persistent decode cache after an
/// interactive open. Bounded on purpose: at most one write in flight plus one queued, and a
/// newer request than that is simply dropped (the cache is best-effort — the next open of that
/// photo decodes and tries again). Each job holds a ~96MB frame, so an unbounded queue during
/// fast culling would be exactly the memory growth an 8GB Mac can't afford.
static PERSIST_POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
static PERSIST_PENDING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Marks the optional fit-view working-copy trailer decode_raw_v2 appends (see its response build).
const WORK_TRAILER_MAGIC: &[u8; 4] = b"WRK1";

/// Background half of an interactive open's persist: encodes the 2560px display proxy from the
/// working copy decode_raw_v2 already resized (~17MB held, instead of a 96MB frame + a LUT re-run
/// that cost ~1s of a core per photo). The full-frame cache itself is already on disk by now.
fn persist_proxy_in_background(path: String, recipe_key: String, scaled: image::RgbaImage) {
    use std::sync::atomic::Ordering;
    if PERSIST_PENDING.fetch_add(1, Ordering::SeqCst) >= 2 {
        PERSIST_PENDING.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    let pool = PERSIST_POOL.get_or_init(|| rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .thread_name(|_| "cs-decode-persist".into())
        .start_handler(|_| bgwork::mark_current_thread_background())
        .build().ok());
    let job = move || {
        let file_name = Path::new(&path).file_name().and_then(|v| v.to_str()).unwrap_or("?").to_string();
        let mut stage_t = std::time::Instant::now();
        if let Err(e) = library::write_display_cache_from_scaled(&path, &recipe_key, scaled, 2560, &file_name, &mut stage_t) {
            eprintln!("persist display proxy for {file_name}: {e}");
        }
        PERSIST_PENDING.fetch_sub(1, Ordering::SeqCst);
    };
    match pool { Some(p) => p.spawn(job), None => { PERSIST_PENDING.fetch_sub(1, Ordering::SeqCst); } }
}

fn parse_framed(body: &tauri::ipc::InvokeBody) -> Result<(serde_json::Value, &[u8]), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = body else {
        return Err("expected raw invoke body".into());
    };
    if bytes.len() < 4 {
        return Err("framed body too short".into());
    }
    let jlen = u32::from_le_bytes(bytes[0..4].try_into().unwrap()) as usize;
    if bytes.len() < 4 + jlen {
        return Err("framed body truncated".into());
    }
    let json: serde_json::Value =
        serde_json::from_slice(&bytes[4..4 + jlen]).map_err(|e| format!("frame json: {e}"))?;
    Ok((json, &bytes[4 + jlen..]))
}

#[tauri::command(async)]
fn store_dcp_lut(request: tauri::ipc::Request) -> Result<(), String> {
    let (json, payload) = parse_framed(request.body())?;
    let key = json["key"].as_str().ok_or("missing key")?.to_string();
    if payload.len() % 4 != 0 {
        return Err("LUT payload not f32-aligned".into());
    }
    let lut: Vec<f32> = payload
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    // Also persist to disk — see catalog::persist_dcp_lut's doc comment. This is what lets the
    // offline full-res background job (catalog::hq_offline_run) apply DCP-accurate color without
    // depending on the interactive editor having baked this exact profile earlier in the SAME
    // session; once baked here, it survives every future launch.
    // A LUT with Exposure baked in ("#dev<stops>") belongs to one edit: not on disk, and only the latest few stay in memory.
    let one_edit = key.contains("#dev");
    if !one_edit {
        catalog::persist_dcp_lut(&key, &lut);
    }
    // `make` (the raw EXIF camera make this LUT was resolved for, e.g. "Panasonic") — recorded in
    // a small manifest so hq_offline_run can map a photo's OWN decoded.make (free from its full
    // decode, no extra IPC) back to this key. camPrefix's bundled-vs-disk-profile resolution is
    // JS-only logic (dcp_store.rs/resolveDcpSource) that a background Rust job has no way to
    // replicate — this manifest is what avoids needing to.
    if let Some(make) = json["make"].as_str() {
        if !make.trim().is_empty() {
            catalog::record_dcp_lut_for_make(make, &key);
        }
    }
    if let Some(arr) = json["dngGain"].as_array().filter(|a| a.len() == 9) {
        let mut m = [0f32; 9];
        for (i, v) in arr.iter().enumerate() {
            m[i] = v.as_f64().unwrap_or(0.0) as f32;
        }
        if let Ok(mut g) = DNG_GAIN_M.lock() {
            g.get_or_insert_with(HashMap::new).insert(key.clone(), m);
        }
    }
    let mut guard = DCP_LUTS.lock().map_err(|_| "DCP LUT cache lock poisoned".to_string())?;
    let luts = guard.get_or_insert_with(HashMap::new);
    if one_edit && luts.keys().filter(|k| k.contains("#dev")).count() >= 12 {
        luts.retain(|k, _| !k.contains("#dev"));
    }
    luts.insert(key, std::sync::Arc::new(lut));
    Ok(())
}

/// The "cancel and quit" side of the quit-block dialog (see the window-close handler in
/// `setup()`). Sets `cancel` so any in-flight `hq_offline_run` batch stops between items rather
/// than finishing whatever's already queued, clears `hq_offline_active` (the window-close
/// handler's own gate) so the close this triggers doesn't immediately re-block itself, then exits
/// for real via `app.exit()` — NOT `window.close()`, which would just re-fire the same
/// CloseRequested event and loop.
#[derive(serde::Deserialize)]
struct MenuSyncItem {
    id: String,
    enabled: bool,
    accel: Option<String>,
    text: Option<String>,
}

/// CHR-196: JS pushes enabled-state, shortcut accelerators (from the user-remappable registry)
/// and label text for native macOS menu items. Returns ids whose accelerator was rejected so JS
/// can fall back to a text hint in the label.
#[tauri::command]
fn menu_sync(app: tauri::AppHandle, items: Vec<MenuSyncItem>) -> Vec<String> {
    let mut failed = Vec::new();
    let Some(menu) = app.menu() else { return failed };
    fn walk(kinds: Vec<tauri::menu::MenuItemKind<tauri::Wry>>, out: &mut Vec<tauri::menu::MenuItem<tauri::Wry>>) {
        for k in kinds {
            match k {
                tauri::menu::MenuItemKind::MenuItem(m) => out.push(m),
                tauri::menu::MenuItemKind::Submenu(s) => { if let Ok(c) = s.items() { walk(c, out); } }
                _ => {}
            }
        }
    }
    let mut all = Vec::new();
    if let Ok(top) = menu.items() { walk(top, &mut all); }
    for it in items {
        let Some(m) = all.iter().find(|m| m.id().0 == it.id) else { continue };
        let _ = m.set_enabled(it.enabled);
        if let Some(t) = &it.text { let _ = m.set_text(t); }
        if m.set_accelerator(it.accel.as_deref()).is_err() { failed.push(it.id.clone()); }
    }
    failed
}

#[tauri::command]
fn hq_offline_force_quit(app: tauri::AppHandle) {
    use tauri::Manager;
    let state = app.state::<catalog::CatalogState>();
    state.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    state.hq_offline_active.store(false, std::sync::atomic::Ordering::Relaxed);
    app.exit(0);
}

// ── AI tap-to-select (Masks panel) — see sam.rs for the model I/O contract. A single-slot
// cache: only the CURRENTLY open photo's embedding is ever needed (one photo edited at a time),
// so there's no eviction policy to get wrong — a new sam_encode call for a different photo just
// overwrites it. Keyed by a caller-supplied token (the photo's path) purely to let sam_point
// detect "the photo changed since the last encode" and fail loudly instead of silently
// segmenting the WRONG photo.
struct SamEmbedCache {
    token: String,
    embedding: sam::Embedding,
}
static SAM_EMBED: Mutex<Option<SamEmbedCache>> = Mutex::new(None);

/// Encodes a photo for AI tap-to-select. `token` is any caller-chosen identifier for "which
/// photo is this" (library-ui.js uses the file path) — sam_point checks it matches before using
/// the cached embedding, so switching photos without re-encoding fails safely instead of
/// segmenting stale image data. Takes raw RGB8 bytes (already-decoded, e.g. from the preview
/// canvas) via the framed body — encoding works off whatever resolution the caller hands in
/// (the model resizes internally to 1024 either way), so callers should downsample to a
/// reasonable working size (a few hundred px) themselves rather than sending a full-res RAW.
/// Editor mask auto-detect: people and pets in the working-resolution RGB the editor already sends
/// to sam_encode. Framed request {width,height} + rgb8; returns JSON [{label,score,x0,y0,x1,y1}]
/// (0..1 corner boxes, best first).
#[tauri::command(async)]
fn scene_detect(request: tauri::ipc::Request) -> Result<serde_json::Value, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    let dets = petdetect::detect_scene(payload, w, h)?;
    Ok(serde_json::Value::Array(
        dets.iter()
            .map(|d| serde_json::json!({"label": d.species, "score": d.score, "x0": d.x0, "y0": d.y0, "x1": d.x1, "y1": d.y1}))
            .collect(),
    ))
}

#[tauri::command(async)]
fn sam_encode(request: tauri::ipc::Request) -> Result<(), String> {
    let (json, payload) = parse_framed(request.body())?;
    let token = json["token"].as_str().ok_or("missing token")?.to_string();
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("sam_encode: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let embedding = sam::encode(payload, w, h)?;
    *SAM_EMBED.lock().unwrap() = Some(SamEmbedCache { token, embedding });
    Ok(())
}

#[derive(serde::Serialize)]
struct SamPointResult {
    width: u32,
    height: u32,
}

#[derive(serde::Deserialize)]
struct SamPointIn {
    x: f32,
    y: f32,
    positive: bool
}

#[derive(serde::Deserialize)]
struct SamBoxIn {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

/// Runs a multi-point-prompt query (a Lightroom-style "brush over the object" scribble, sampled
/// into points by chromasmith-22.html's mskAiScribble* — NOT a single tap) against the CACHED
/// embedding from the most recent sam_encode call. Returns the mask raster (one byte per pixel,
/// row-major) as the raw response body, plus its dimensions as the JSON header — same
/// framed-response idea as decode_raw_v2, just simpler since there's no variant body format to
/// disambiguate.
#[tauri::command(async)]
fn sam_points(token: String, points: Vec<SamPointIn>) -> Result<tauri::ipc::Response, String> {
    let guard = SAM_EMBED.lock().unwrap();
    let cache = guard.as_ref().ok_or("sam_points: no photo encoded yet — call sam_encode first")?;
    if cache.token != token {
        return Err("sam_points: the encoded photo has changed — re-encode before scribbling".into());
    }
    let pts: Vec<(f32, f32, bool)> = points.iter().map(|p| (p.x, p.y, p.positive)).collect();
    let mask = sam::decode_points(&cache.embedding, &pts)?;
    let header = SamPointResult { width: cache.embedding.orig_w, height: cache.embedding.orig_h };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("sam_points header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + mask.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&mask);
    Ok(tauri::ipc::Response::new(out))
}

/// Runs an EdgeSAM rectangle-prompt query against the EdgeSAM cache. Rectangle labels are not
/// part of the verified SAM2 contract, so this command intentionally never uses SAM2_EMBED.
#[tauri::command(async)]
/// SAM 2.1 rectangle prompt against the SAM2_EMBED cache — same framed response as sam_box.
fn sam2_box(token: String, rect: SamBoxIn) -> Result<tauri::ipc::Response, String> {
    let guard = SAM2_EMBED.lock().unwrap();
    let cache = guard.as_ref().ok_or("sam2_box: no photo encoded yet — call sam2_encode first")?;
    if cache.token != token {
        return Err("sam2_box: the encoded photo has changed — re-encode before selecting".into());
    }
    let mask = sam::sam2_decode_box(&cache.embedding, rect.x1, rect.y1, rect.x2, rect.y2)?;
    let header = SamPointResult { width: cache.embedding.orig_w, height: cache.embedding.orig_h };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("sam2_box header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + mask.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&mask);
    Ok(tauri::ipc::Response::new(out))
}

#[tauri::command(async)]
fn sam_box(token: String, rect: SamBoxIn) -> Result<tauri::ipc::Response, String> {
    let guard = SAM_EMBED.lock().unwrap();
    let cache = guard.as_ref().ok_or("sam_box: no photo encoded yet — call sam_encode first")?;
    if cache.token != token {
        return Err("sam_box: the encoded photo has changed — re-encode before selecting".into());
    }
    let mask = sam::decode_box(&cache.embedding, rect.x1, rect.y1, rect.x2, rect.y2)?;
    let header = SamPointResult { width: cache.embedding.orig_w, height: cache.embedding.orig_h };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("sam_box header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + mask.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&mask);
    Ok(tauri::ipc::Response::new(out))
}

// ── SAM 2.1 (Phase 3 background quality upgrade) — a SEPARATE cache slot from SAM_EMBED above,
// not a replacement: chromasmith-22.html fires sam2_encode in the background right after
// sam_encode (EdgeSAM) returns, so taps/scribbles use whichever embedding is ready — EdgeSAM's
// immediately, SAM 2.1's automatically once its slower encode lands — mirroring the two-phase
// "fast display, background refine" pattern desktop-native.js's NativeLibRawShim.refine() already
// uses for RAW decode. No UI mode toggle: this is meant to be invisible plumbing.
struct Sam2EmbedCache {
    token: String,
    embedding: sam::Sam2Embedding,
}
static SAM2_EMBED: Mutex<Option<Sam2EmbedCache>> = Mutex::new(None);

/// Same contract as sam_encode, backed by SAM 2.1 instead of EdgeSAM — see sam.rs's
/// sam2_encode/sam2_decode_points doc comments for why these need their own cache slot (3 cached
/// tensors instead of 1, different preprocessing).
/// Loads the EdgeSAM then SAM 2.1 models ahead of the first encode (Masks panel open) — see
/// sam::warm / sam::warm_sam2.
#[tauri::command(async)]
fn sam2_warm() -> Result<(), String> {
    sam::warm();
    sam::warm_sam2()
}

#[tauri::command(async)]
fn sam2_encode(request: tauri::ipc::Request) -> Result<(), String> {
    let (json, payload) = parse_framed(request.body())?;
    let token = json["token"].as_str().ok_or("missing token")?.to_string();
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("sam2_encode: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let embedding = sam::sam2_encode(payload, w, h)?;
    *SAM2_EMBED.lock().unwrap() = Some(Sam2EmbedCache { token, embedding });
    Ok(())
}

/// Same contract as sam_points, against the SAM2_EMBED cache.
#[tauri::command(async)]
fn sam2_points(token: String, points: Vec<SamPointIn>) -> Result<tauri::ipc::Response, String> {
    let guard = SAM2_EMBED.lock().unwrap();
    let cache = guard.as_ref().ok_or("sam2_points: no photo encoded yet — call sam2_encode first")?;
    if cache.token != token {
        return Err("sam2_points: the encoded photo has changed — re-encode before scribbling".into());
    }
    let pts: Vec<(f32, f32, bool)> = points.iter().map(|p| (p.x, p.y, p.positive)).collect();
    let mask = sam::sam2_decode_points(&cache.embedding, &pts)?;
    let header = SamPointResult { width: cache.embedding.orig_w, height: cache.embedding.orig_h };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("sam2_points header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + mask.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&mask);
    Ok(tauri::ipc::Response::new(out))
}

// ── Named subjects ("remember this dog") — see subject.rs for the method and its measured
// limits. These commands add no model and no encode of their own: they run over whichever
// embedding sam_encode/sam2_encode already cached for the open photo, so learning or finding a
// subject costs a few thousand dot products, not an inference pass.

/// Picks the feature grid for the photo identified by `token`, preferring SAM 2.1.
///
/// ⚠️ Selection is by MATCHING TOKEN, not merely "is a SAM 2.1 embedding cached". The frontend
/// encodes with EdgeSAM first and SAM 2.1 in the background, so right after a photo switch the
/// SAM 2.1 slot still holds the PREVIOUS photo while EdgeSAM already holds the current one.
/// Preferring the sam2 slot unconditionally there returns a grid for the wrong photo, whose token
/// then fails the caller's equality check — so the feature would intermittently refuse to work
/// on a photo EdgeSAM could have handled perfectly well, in a way that looks random to the user
/// because it depends on how fast they clicked after switching.
fn subject_grid<'a>(
    sam2: &'a Option<Sam2EmbedCache>,
    edge: &'a Option<SamEmbedCache>,
    token: &str,
) -> Option<subject::FeatureGrid<'a>> {
    if let Some(c) = sam2.as_ref().filter(|c| c.token == token) {
        return Some(subject::FeatureGrid::sam2(&c.embedding));
    }
    edge.as_ref()
        .filter(|c| c.token == token)
        .map(|c| subject::FeatureGrid::edgesam(&c.embedding))
}

#[derive(serde::Deserialize)]
struct SubjectLearnIn {
    id: String,
    name: String,
    token: String,
    /// Identifies the reference PHOTO, so re-teaching from the same one replaces it instead of
    /// stacking a near-duplicate that would silently double its weight.
    #[serde(default)]
    ref_id: String,
    #[serde(default)]
    ref_label: String,
}

/// Teaches (or reinforces) a subject from the CURRENT photo plus a mask of the subject in it —
/// the same raster sam_points already returns for a scribble. Body is the mask, one byte per
/// pixel of the encoded image; the JSON header carries the subject id/name/token.
#[tauri::command(async)]
fn subject_learn(request: tauri::ipc::Request) -> Result<subject::Subject, String> {
    let (json, payload) = parse_framed(request.body())?;
    let opts: SubjectLearnIn = serde_json::from_value(json).map_err(|e| format!("subject_learn args: {e}"))?;
    let (sam2, edge) = (SAM2_EMBED.lock().unwrap(), SAM_EMBED.lock().unwrap());
    let grid = subject_grid(&sam2, &edge, &opts.token)
        .ok_or("subject_learn: this photo is not encoded — run AI Select on it first")?;
    let prototype = subject::learn(grid, payload)?;
    let ref_id = if opts.ref_id.is_empty() { opts.token.clone() } else { opts.ref_id.clone() };
    let ref_label = if opts.ref_label.is_empty() { ref_id.clone() } else { opts.ref_label.clone() };
    subject::upsert_subject(&opts.id, &opts.name, prototype, grid.encoder_tag(), &ref_id, &ref_label)
}

#[derive(serde::Serialize)]
struct SubjectLocateResult {
    x: f32,
    y: f32,
    score: f32,
    width: u32,
    height: u32,
}

/// Finds a taught subject in the current photo and segments it, returning the mask as the raw
/// body and the point/score as the JSON header — the same framed shape as sam_points, so the
/// frontend reuses that reader.
#[tauri::command(async)]
fn subject_locate(token: String, id: String) -> Result<tauri::ipc::Response, String> {
    let subjects = subject::load_subjects();
    let subj = subjects.iter().find(|s| s.id == id).ok_or_else(|| format!("no subject named {id}"))?;
    let (sam2, edge) = (SAM2_EMBED.lock().unwrap(), SAM_EMBED.lock().unwrap());
    let grid = subject_grid(&sam2, &edge, &token)
        .ok_or("subject_locate: this photo is not encoded — run AI Select on it first")?;
    let found = subject::locate_subject(grid, subj)?;
    // The mask always comes from EdgeSAM's decoder: the POINT is what a prototype transfers, and
    // EdgeSAM decodes it in a few ms against an embedding that is always present, whereas the
    // SAM 2.1 decode would need its own cache slot checked for the same photo.
    let edge_cache = edge.as_ref().ok_or("subject_locate: EdgeSAM embedding not ready")?;
    let points = [(found.x, found.y, true), (found.neg_x, found.neg_y, false)];
    let mask = sam::decode_points(&edge_cache.embedding, &points)?;
    let header = SubjectLocateResult {
        x: found.x,
        y: found.y,
        score: found.score,
        width: edge_cache.embedding.orig_w,
        height: edge_cache.embedding.orig_h,
    };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("subject_locate header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + mask.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&mask);
    Ok(tauri::ipc::Response::new(out))
}

#[derive(serde::Serialize)]
struct SubjectMultiHit {
    x: f32,
    y: f32,
    score: f32,
}

/// Up to `max_n` distinct-looking matches for a taught subject in the current photo, for the
/// "more than one in this frame" case a plain argmax `subject_locate` can't handle (a litter, two
/// dogs, etc — see subject::locate_topk's doc comment). Returns points/scores ONLY, no mask: the
/// frontend already has a well-tested single-point decoder (sam_points/sam2_points, the same one
/// manual scribbling uses) and can hand any of these points straight to it, so this stays a plain
/// JSON command rather than a second framed mask-response format to maintain.
#[tauri::command(async)]
fn subject_locate_multi(token: String, id: String, max_n: u32, min_cell_dist: Option<u32>) -> Result<Vec<SubjectMultiHit>, String> {
    let subjects = subject::load_subjects();
    let subj = subjects.iter().find(|s| s.id == id).ok_or_else(|| format!("no subject named {id}"))?;
    let (sam2, edge) = (SAM2_EMBED.lock().unwrap(), SAM_EMBED.lock().unwrap());
    let grid = subject_grid(&sam2, &edge, &token)
        .ok_or("subject_locate_multi: this photo is not encoded — run AI Select on it first")?;
    // 6 cells (of 64) apart by default — close enough to allow two genuinely separate small
    // subjects in frame, far enough that the same blob's own neighbouring high-similarity cells
    // don't count as two. Overridable from the frontend ("Instance separation": Close/Normal/Far)
    // since a litter of small, closely-packed puppies wants a tighter default than two large dogs
    // at opposite ends of a frame.
    let dist = min_cell_dist.unwrap_or(6).clamp(1, 63);
    let hits = subject::locate_topk_subject(grid, subj, max_n.max(1) as usize, dist)?;
    Ok(hits.into_iter().map(|h| SubjectMultiHit { x: h.x, y: h.y, score: h.score }).collect())
}

#[tauri::command(async)]
fn subject_list() -> Vec<subject::Subject> {
    subject::load_subjects()
}

/// Merges a previously-exported subject list (subject_list's own JSON shape) into the local store
/// — for moving taught subjects to another machine or restoring a backup. Additive: see
/// import_subjects's doc comment for why this can't delete anything.
#[tauri::command(async)]
fn subject_import(subjects: Vec<subject::Subject>) -> Result<Vec<subject::Subject>, String> {
    subject::import_subjects(subjects)
}

#[tauri::command(async)]
fn subject_delete(id: String) -> Result<(), String> {
    subject::delete_subject(&id)
}

#[tauri::command(async)]
fn subject_rename(id: String, name: String) -> Result<(), String> {
    subject::rename_subject(&id, &name)
}

#[tauri::command(async)]
fn subject_rename_ref(id: String, ref_id: String, label: String) -> Result<(), String> {
    subject::rename_reference(&id, &ref_id, &label)
}

/// Drops one reference photo from a subject and re-merges. Returns the updated subject, or null
/// when that was its last reference (in which case the subject itself is gone).
#[tauri::command(async)]
fn subject_remove_ref(id: String, ref_id: String) -> Result<Option<subject::Subject>, String> {
    subject::remove_reference(&id, &ref_id)
}

/// Merges `other_id`'s references into `keep_id` and deletes `other_id` — for the "taught the same
/// dog twice under two names" case: subject_locate has no presence signal, so a user experimenting
/// with Find is expected to sometimes duplicate a subject before noticing.
#[tauri::command(async)]
fn subject_merge(keep_id: String, other_id: String) -> Result<subject::Subject, String> {
    subject::merge_subjects(&keep_id, &other_id)
}

// ── Face detection (AI stack Phase A) — see scrfd.rs for the model and decode. Caller sends a
// whole decoded RGB8 image (typically a downscaled preview, not full-res — SCRFD's own input is
// letterboxed to 640x640 internally regardless) + its width/height; response is a JSON array of
// detected faces in the ORIGINAL image's pixel coordinates.
#[tauri::command(async)]
fn scrfd_detect(request: tauri::ipc::Request) -> Result<serde_json::Value, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("scrfd_detect: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let faces = scrfd::detect(payload, w, h)?;
    #[derive(serde::Serialize)]
    struct FaceOut { x0: f32, y0: f32, x1: f32, y1: f32, score: f32, kps: [(f32, f32); 5] }
    let out: Vec<FaceOut> = faces
        .into_iter()
        .map(|f| FaceOut { x0: f.x0, y0: f.y0, x1: f.x1, y1: f.y1, score: f.score, kps: f.kps })
        .collect();
    serde_json::to_value(out).map_err(|e| format!("scrfd_detect: {e}"))
}

// ── Face-feature auto-exclusion + skin selector (ROADMAP item 16, plus item 4's remainder) — see
// faceparse.rs for the model, the class mapping and why the originally-quoted class table was
// wrong. Framed request/response, same idiom as sam_encode/sam_points: caller sends an
// already-cropped RGB8 face region (derived from the SAM subject mask's bounding box) + its
// width/height; response is 5 same-sized alpha masks (eyes_brows, glasses, lips, hair, skin),
// each width*height bytes, concatenated in that fixed order. `skin` was added for
// mskFaceSelectSkin (a POSITIVE skin selector, unlike the first 4 groups which only ever feed an
// eraser) — same struct, same call, no new command needed.
#[tauri::command(async)]
fn faceparse_run(request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("faceparse_run: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let masks = faceparse::parse(payload, w, h)?;
    #[derive(serde::Serialize)]
    struct Header { width: u32, height: u32 }
    let header = Header { width: masks.w, height: masks.h };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("faceparse_run header: {e}"))?;
    let body_len = header_bytes.len()
        + masks.eyes_brows.len()
        + masks.glasses.len()
        + masks.lips.len()
        + masks.hair.len()
        + masks.skin.len();
    let mut out = Vec::with_capacity(4 + body_len);
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&masks.eyes_brows);
    out.extend_from_slice(&masks.glasses);
    out.extend_from_slice(&masks.lips);
    out.extend_from_slice(&masks.hair);
    out.extend_from_slice(&masks.skin);
    Ok(tauri::ipc::Response::new(out))
}

// ── Depth estimation (ROADMAP R7) — see depth.rs for the model, the licensing verification and
// the honest caveat on I/O contract verification. Framed request/response, same idiom as
// faceparse_run above: caller sends a decoded RGB8 photo (downsampled to a working size on the JS
// side, the same "photo already resized before it reaches Rust" convention faceparse_run and
// sam_encode use) + width/height; response is one width*height byte depth map (0=far, 255=near).
/// Returns any embedded depth/matte maps carried by the selected HEIC/JPEG. Unlike `depth_run`,
/// this reads the camera's own auxiliary data and never falls back to inferred depth.
#[tauri::command(async)]
fn extract_embedded_auxiliary(path: String) -> Result<Vec<auxiliary::AuxiliaryMap>, String> {
    if path.trim().is_empty() { return Err("extract_embedded_auxiliary: empty path".into()); }
    auxiliary::extract(&path)
}

#[tauri::command(async)]
fn depth_run(request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("depth_run: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let map = depth::estimate(payload, w, h)?;
    #[derive(serde::Serialize)]
    struct Header { width: u32, height: u32 }
    let header = Header { width: w, height: h };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("depth_run header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + map.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&map);
    Ok(tauri::ipc::Response::new(out))
}

/// Subject matte (matte.rs). Framed request: JSON {width,height,model} + RGB8; framed response:
/// JSON {width,height,model} + one width*height alpha byte per pixel (0=background, 255=subject).
#[tauri::command(async)]
fn matte_run(request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    let model = matte::Model::parse(json["model"].as_str().unwrap_or("modnet"))?;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("matte_run: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let map = matte::estimate(model, payload, w, h)?;
    let header_bytes = serde_json::to_vec(&serde_json::json!({"width": w, "height": h, "model": model.name()})).map_err(|e| format!("matte_run header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + map.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&map);
    Ok(tauri::ipc::Response::new(out))
}

// ── Landscape categories (sky/water/vegetation/mountains/buildings/ground) — see landscape.rs.
// Framed request: JSON {width,height} + RGB8; framed response: JSON {width,height,groups:[names]}
// + one width*height soft mask per group, concatenated in `groups` order.
#[tauri::command(async)]
fn landscape_run(request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = json["width"].as_u64().ok_or("missing width")? as u32;
    let h = json["height"].as_u64().ok_or("missing height")? as u32;
    if payload.len() != (w as usize) * (h as usize) * 3 {
        return Err(format!("landscape_run: payload {} bytes, expected {}x{}x3", payload.len(), w, h));
    }
    let masks = landscape::parse(payload, w, h)?;
    let names: Vec<&str> = landscape::GROUPS.iter().map(|g| g.0).collect();
    let header = serde_json::json!({ "width": w, "height": h, "groups": names });
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("landscape_run header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + masks.len() * (w as usize) * (h as usize));
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    for m in &masks { out.extend_from_slice(m); }
    Ok(tauri::ipc::Response::new(out))
}

/// True when the bundled landscape model file is present (older/slim builds hide the tile).
#[tauri::command]
fn landscape_available() -> bool {
    landscape::model_present()
}

// ── Super Resolution (CHR-249) — see superres.rs. Framed request: JSON {width,height,scale} + RGB8;
// framed response: JSON {width,height} + RGB8 at scale x. Progress arrives as "superres-progress".
#[tauri::command(async)]
fn superres_available() -> bool { superres::model_available() }

#[tauri::command(async)]
fn superres_cancel() { superres::request_cancel(); }

/// CHR-188: a fresh, unique temp folder for one drag-out export (so duplicate photo names can never
/// collide and a half-written file is never in a shared folder). Folders older than an hour are
/// removed on every call and stale ones are swept at startup (see setup), so nothing lingers.
#[tauri::command]
fn drag_export_dir() -> Result<String, String> {
    let root = std::env::temp_dir().join("chromasmith-drag");
    std::fs::create_dir_all(&root).map_err(|e| format!("create drag temp: {e}"))?;
    drag_cleanup_older_than(&root, std::time::Duration::from_secs(3600));
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let dir = root.join(format!("{ts}-{n}"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("create drag dir: {e}"))?;
    Ok(dir.to_string_lossy().into_owned())
}

fn drag_cleanup_older_than(root: &Path, age: std::time::Duration) {
    if let Ok(rd) = std::fs::read_dir(root) {
        for e in rd.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok()
                .and_then(|t| t.elapsed().ok()).map(|el| el >= age).unwrap_or(false);
            if old { let _ = std::fs::remove_dir_all(e.path()); }
        }
    }
}

/// Remove one drag temp folder (JS calls this when a prepared export is superseded or the Library
/// closes). Refuses anything outside the drag temp root.
#[tauri::command]
fn drag_export_discard(dir: String) {
    let root = std::env::temp_dir().join("chromasmith-drag");
    let d = PathBuf::from(&dir);
    if d.starts_with(&root) && d != root && !dir.contains("..") { let _ = std::fs::remove_dir_all(d); }
}

/// CHR-183: export-complete banner whose CLICK reveals the file in Finder. tauri-plugin-notification's
/// JS `Notification` shim returns undefined on desktop (no onclick), so the click can't be seen from
/// JS; mac-notification-sys's wait_for_click reports it here. The wait blocks a pool thread until the
/// banner is clicked or dismissed, so only a few waits may be pending; beyond that the banner is sent
/// fire-and-forget (still delivered, just not clickable).
#[tauri::command]
fn notify_export_done(title: String, body: String, path: String) {
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static PENDING: AtomicUsize = AtomicUsize::new(0);
        let wait = PENDING.fetch_add(1, Ordering::SeqCst) < 3;
        tauri::async_runtime::spawn_blocking(move || {
            let _ = mac_notification_sys::set_application("com.tareq.chromasmith");
            let mut n = mac_notification_sys::Notification::new();
            n.wait_for_click(wait);
            let r = n.title(&title).message(&body).send();
            PENDING.fetch_sub(1, Ordering::SeqCst);
            if let Ok(mac_notification_sys::NotificationResponse::Click) = r {
                let _ = platform::reveal_in_file_manager(&path);
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    { let _ = (title, body, path); }
}

#[tauri::command(async)]
fn superres_run(app: tauri::AppHandle, request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let w = u32::try_from(json["width"].as_u64().ok_or("missing width")?).map_err(|_| "invalid width")?;
    let h = u32::try_from(json["height"].as_u64().ok_or("missing height")?).map_err(|_| "invalid height")?;
    let scale = u32::try_from(json["scale"].as_u64().unwrap_or(2)).map_err(|_| "invalid scale")?;
    let mut last = 0usize;
    let mut progress = |done: usize, total: usize| {
        if done != last { last = done; let _ = app.emit("superres-progress", &serde_json::json!({"done": done, "total": total})); }
        true
    };
    let (rgb, ow, oh) = superres::upscale(payload, w, h, scale, &mut progress)?;
    #[derive(serde::Serialize)]
    struct Header { width: u32, height: u32 }
    let header_bytes = serde_json::to_vec(&Header { width: ow, height: oh }).map_err(|e| format!("superres_run header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + rgb.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&rgb);
    Ok(tauri::ipc::Response::new(out))
}

#[tauri::command(async)]
fn inpaint_start(request: tauri::ipc::Request) -> Result<inpaint::Report, String> {
    let (json,payload)=parse_framed(request.body())?;
    let w=u32::try_from(json["width"].as_u64().ok_or("missing width")?).map_err(|_|"invalid width")?;
    let h=u32::try_from(json["height"].as_u64().ok_or("missing height")?).map_err(|_|"invalid height")?;
    let n=(w as usize).checked_mul(h as usize).ok_or("image dimensions overflow")?;
    if n==0 || n>100_000_000 || payload.len()!=n*5{return Err("Expected full-resolution RGBA source plus binary mask".into());}
    let source=PathBuf::from(json["sourcePath"].as_str().ok_or("missing source path")?);
    let mut rgb=Vec::with_capacity(n*3);for pixel in payload[..n*4].chunks_exact(4){rgb.extend_from_slice(&pixel[..3]);}
    inpaint::start(source,rgb,payload[n*4..].to_vec(),w,h)
}
#[tauri::command(async)]
fn inpaint_export_bundle(source_path:String,patches:Vec<inpaint::PatchRef>,destination:String,recipe:String)->Result<String,String>{
    let source=PathBuf::from(&source_path);let copied=inpaint::export_bundle_files(&source,&patches,Path::new(&destination))?;
    let existing=canon::sidecar_path_for(&source);if existing.exists(){std::fs::copy(existing,canon::sidecar_path_for(&copied)).map_err(|e|e.to_string())?;}
    let sc=library::get_sidecar(source_path);library::set_sidecar_run(copied.to_string_lossy().into_owned(),sc.rating,sc.label,true,Some(recipe),Some(sc.favorite),None)?;
    Ok(copied.parent().unwrap().to_string_lossy().into_owned())
}

// ── HDR merge / focus stacking (ROADMAP R12) ────────────────────────────────────────────────
// Both take a set of Library paths (2+ photos of the same scene), align them, blend them, and
// write the result as a new PNG sitting next to the FIRST source photo — an ordinary photo the
// Library then picks up and the user opens/edits normally, per R12's own "cleanest integration
// point" call rather than inventing a new file type the rest of the app has to understand. See
// merge.rs's module doc for the actual algorithms (ECC-equivalent translation alignment, Mertens
// exposure fusion + median-outlier deghosting, variance-of-Laplacian focus stacking) and their
// synthetic validation. Blocking/CPU-bound, so both run via spawn_blocking rather than on the
// async command thread.
fn merge_output_path(first_source: &str, suffix: &str) -> String {
    let p = std::path::Path::new(first_source);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("merged");
    let dir = p.parent().unwrap_or_else(|| std::path::Path::new("."));
    let mut candidate = dir.join(format!("{stem}{suffix}.png"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}{suffix}-{n}.png"));
        n += 1;
    }
    candidate.to_string_lossy().into_owned()
}

/// N3.2: emits `merge.rs`'s `MergeProgress` callback ("decode"/"align"/"blend" phases, with real
/// per-photo counts for decode) through the SAME `job-progress` event/schema `catalog-scan`
/// already uses, onto the SAME activity pill in the Library sidebar (library-ui.js) — rather
/// than inventing a fourth mechanism. Align/blend stay coarse 0/1→1/1 ticks (the alignment
/// pyramid and Laplacian blend aren't instrumented internally — real intermediate progress there
/// would mean threading a callback through an already-verified numerical algorithm's inner
/// loops, not worth the risk for a step that's seconds long even on a big stack); decode gets a
/// real i-of-n count since it's naturally one unit of work per source photo. These commands still
/// have no cancel token (unlike the catalog scans) — merge.rs's tight loops have no natural
/// cancellation point without that same invasive threading, so this is not wired to N3.3's
/// fallback either; see docs/ROADMAP.md's N3 writeup for why that's a deliberate, documented gap.
fn emit_job(app: &tauri::AppHandle, job: &str, label: &str, phase: &str, done: usize, total: usize) {
    let _ = app.emit(
        "job-progress",
        &serde_json::json!({"job": job, "label": label, "phase": phase, "done": done, "total": total}),
    );
}

// ⚠️ ROOT CAUSE of the Library activity pill getting permanently stuck on "Merging…"/"Stacking…":
// each command below only called emit_job(..., "done", ...) on ITS OWN success path, after `?`
// had already had every chance to return early on a decode/align/blend error. The pill (fed by
// this same job-progress event, library-ui.js's activityUpdate) had already been moved to
// 'align'/'blend' by the mid-op progress callback, so a failed merge left it parked there forever
// — these jobs carry no cancelFn (see emit_job's doc comment above), so there was also no Cancel
// action that could clear it; only reloading the window did. Fixed by running the real work
// inside an `async` block and emitting "done" unconditionally afterward, from OUTSIDE the `?`
// chain, so the pill always resolves — on success AND on failure — before the error is returned
// to the caller (whose own catch already surfaces a toast via humanizeErr).
#[tauri::command]
async fn merge_hdr_photos(app: tauri::AppHandle, paths: Vec<String>) -> Result<String, String> {
    let paths2 = paths.clone();
    let app2 = app.clone();
    let label = "Merging HDR";
    let result: Result<String, String> = async {
        let png = tauri::async_runtime::spawn_blocking(move || {
            let mut cb = |phase: &str, done: usize, total: usize| emit_job(&app2, "merge", label, phase, done, total);
            merge::merge_hdr_progress(&paths2, &mut cb)
        })
        .await
        .map_err(|e| format!("merge_hdr_photos: join error: {e}"))??;
        let out_path = merge_output_path(&paths[0], "-hdr");
        std::fs::write(&out_path, png).map_err(|e| format!("write {out_path}: {e}"))?;
        Ok(out_path)
    }
    .await;
    emit_job(&app, "merge", label, "done", 1, 1);
    result
}

#[tauri::command]
async fn merge_focus_photos(app: tauri::AppHandle, paths: Vec<String>) -> Result<String, String> {
    let paths2 = paths.clone();
    let app2 = app.clone();
    let label = "Focus stacking";
    let result: Result<String, String> = async {
        let png = tauri::async_runtime::spawn_blocking(move || {
            let mut cb = |phase: &str, done: usize, total: usize| emit_job(&app2, "merge", label, phase, done, total);
            merge::merge_focus_progress(&paths2, &mut cb)
        })
        .await
        .map_err(|e| format!("merge_focus_photos: join error: {e}"))??;
        let out_path = merge_output_path(&paths[0], "-focus-stack");
        std::fs::write(&out_path, png).map_err(|e| format!("write {out_path}: {e}"))?;
        Ok(out_path)
    }
    .await;
    emit_job(&app, "merge", label, "done", 1, 1);
    result
}

#[tauri::command]
async fn merge_astro_photos(app: tauri::AppHandle, paths: Vec<String>, mode: String) -> Result<String, String> {
    let paths2 = paths.clone();
    let mode2 = mode.clone();
    let app2 = app.clone();
    let label = "Astro stacking";
    let result: Result<String, String> = async {
        let png = tauri::async_runtime::spawn_blocking(move || {
            let mut cb = |phase: &str, done: usize, total: usize| emit_job(&app2, "merge", label, phase, done, total);
            merge::merge_astro_progress(&paths2, &mode2, &mut cb)
        })
        .await
        .map_err(|e| format!("merge_astro_photos: join error: {e}"))??;
        let suffix = if mode == "median" { "-astro-median" } else { "-astro-mean" };
        let out_path = merge_output_path(&paths[0], suffix);
        std::fs::write(&out_path, png).map_err(|e| format!("write {out_path}: {e}"))?;
        Ok(out_path)
    }
    .await;
    emit_job(&app, "merge", label, "done", 1, 1);
    result
}

#[tauri::command]
async fn merge_panorama_photos(app: tauri::AppHandle, paths: Vec<String>) -> Result<String, String> {
    let paths2 = paths.clone();
    let app2 = app.clone();
    let label = "Merging panorama";
    let result: Result<String, String> = async {
        let png = tauri::async_runtime::spawn_blocking(move || {
            let mut cb = |phase: &str, done: usize, total: usize| emit_job(&app2, "merge", label, phase, done, total);
            merge::merge_panorama_progress(&paths2, &mut cb)
        })
        .await
        .map_err(|e| format!("merge_panorama_photos: join error: {e}"))??;
        let out_path = merge_output_path(&paths[0], "-panorama");
        std::fs::write(&out_path, png).map_err(|e| format!("write {out_path}: {e}"))?;
        Ok(out_path)
    }
    .await;
    emit_job(&app, "merge", label, "done", 1, 1);
    result
}

// ROADMAP R13 part 1 (collage) — the compositing itself runs entirely client-side in
// chromasmith-22.html's/library-ui.js's own canvas (no alignment or heavy pixel math needed for
// a fixed-template layout), so the only Rust piece it needs is the same collision-safe output
// path convention `merge_output_path` already gives HDR/focus/astro merges; `write_file_bytes`
// (already registered below) then writes the composited PNG the JS side builds.
#[tauri::command(async)]
fn collage_output_path(first_source: String) -> String {
    merge_output_path(&first_source, "-collage")
}

fn film_negative_input<'a>(source: &'a [u16], json: &serde_json::Value) -> Result<std::borrow::Cow<'a, [u16]>, String> {
    let recipe = &json["filmNegative"];
    if recipe.is_null() { return Ok(std::borrow::Cow::Borrowed(source)); }
    if recipe["domain"].as_str() != Some("camera-linear16-v1") { return Err("film negative: unsupported calibration domain; pick native film base again".into()); }
    let read3 = |key: &str| -> Result<[f64; 3], String> {
        let a = recipe[key].as_array().ok_or_else(|| format!("film negative: missing {key}"))?;
        if a.len() != 3 { return Err(format!("film negative: invalid {key}")); }
        Ok([a[0].as_f64().ok_or("invalid channel")?, a[1].as_f64().ok_or("invalid channel")?, a[2].as_f64().ok_or("invalid channel")?])
    };
    Ok(std::borrow::Cow::Owned(film_negative::convert_rgb16(source, read3("ref")?, read3("exp")?, recipe["out"].as_f64().ok_or("film negative: missing output reference")?, recipe["bw"].as_bool().unwrap_or(false))?))
}

fn film_source_key(payload: &[u8], json: &serde_json::Value) -> u64 {
    // Persisted calibration identities must remain stable across Rust/app upgrades.
    let mut h = blake3::Hasher::new();
    h.update(payload);
    for key in ["lutKey", "autoLens", "demosaicAlgo", "lensOverride", "lensOverrideFocal"] {
        let value = json[key].to_string();
        h.update(&(value.len() as u64).to_le_bytes());h.update(value.as_bytes());
    }
    u64::from_le_bytes(h.finalize().as_bytes()[..8].try_into().unwrap()) & ((1u64 << 52) - 1)
}

#[cfg(test)]
mod film_negative_native_tests;

fn check_film_source(payload: &[u8], json: &serde_json::Value) -> Result<(), String> {
    if json["filmNegative"].is_object() && json["filmNegative"]["sourceKey"].as_u64() != Some(film_source_key(payload, json)) {
        return Err("film negative: source/profile/geometry changed; pick native base again".into());
    }
    Ok(())
}

fn film_negative_bw(body: &mut [u8], mode: &str, json: &serde_json::Value) {
    if matches!(mode, "lut" | "srgb") && json["filmNegative"]["bw"].as_bool() == Some(true) {
        for pixel in body.chunks_exact_mut(4) {
            let gray = (0.2126 * pixel[0] as f64 + 0.7152 * pixel[1] as f64 + 0.0722 * pixel[2] as f64).round() as u8;
            pixel[0] = gray; pixel[1] = gray; pixel[2] = gray;
        }
    }
}

#[tauri::command(async)]
fn decode_raw_v2(request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    decode_raw_v2_payload(&json, payload)
}

fn decode_raw_v2_payload(json: &serde_json::Value, payload: &[u8]) -> Result<tauri::ipc::Response, String> {
    // A half-first open already started this exact full decode (see SPEC_FULL): wait for it.
    if json["half"].as_bool() != Some(true) && payload.is_empty() {
        if let Some(res) = take_speculative_full(json) { return res.map(tauri::ipc::Response::new); }
    }
    if json["background"].as_bool() == Some(true) {
        return on_prefetch_pool(|| decode_raw_v2_vec(json, payload, None)).map(tauri::ipc::Response::new);
    }
    decode_raw_v2_vec(json, payload, None).map(tauri::ipc::Response::new)
}

/// The full decode a half-first open starts as soon as the parsed sensor data is ready, so the
/// full demosaic overlaps the half picture's own tail + IPC + JS install instead of starting only
/// when JS asks for it. JS's follow-up full request carries the same parameters (minus `half`);
/// when it matches it simply takes this result. Single slot, bounded: a newer half open replaces
/// an unclaimed older result.
struct SpecFull {
    json: serde_json::Value,
    slot: std::sync::Arc<(Mutex<Option<Result<Vec<u8>, String>>>, std::sync::Condvar)>,
}
static SPEC_FULL: Mutex<Option<SpecFull>> = Mutex::new(None);
static SPEC_POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();

fn spec_key_json(json: &serde_json::Value) -> serde_json::Value {
    let mut j = json.clone();
    if let Some(o) = j.as_object_mut() { o.remove("half"); }
    j
}

fn take_speculative_full(json: &serde_json::Value) -> Option<Result<Vec<u8>, String>> {
    let want = spec_key_json(json);
    let slot = {
        let mut g = SPEC_FULL.lock().ok()?;
        match g.take() {
            Some(s) if s.json == want => s.slot,
            other => { *g = other; return None; }
        }
    };
    let (lock, cv) = &*slot;
    let mut res = lock.lock().ok()?;
    while res.is_none() { res = cv.wait(res).ok()?; }
    diag::log("info", "RAW_DIAG spec_full taken".to_string());
    res.take()
}

fn start_speculative_full(json: &serde_json::Value, bytes: std::sync::Arc<Vec<u8>>) {
    if std::env::var("CS_SPEC_FULL").as_deref() == Ok("0") { return; }
    let pool = SPEC_POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(1)
        .thread_name(|_| "cs-raw-full".into()).build().ok());
    let Some(pool) = pool else { return };
    let key = spec_key_json(json);
    let slot = std::sync::Arc::new((Mutex::new(None), std::sync::Condvar::new()));
    if let Ok(mut g) = SPEC_FULL.lock() { *g = Some(SpecFull { json: key.clone(), slot: slot.clone() }); }
    pool.spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| decode_raw_v2_vec(&key, &[], Some(bytes))))
            .unwrap_or_else(|_| Err("full decode panicked".to_string()));
        let (lock, cv) = &*slot;
        if let Ok(mut res) = lock.lock() { *res = Some(r); }
        cv.notify_all();
    });
}

fn decode_raw_v2_vec(json: &serde_json::Value, payload: &[u8], pre_shared: Option<std::sync::Arc<Vec<u8>>>) -> Result<Vec<u8>, String> {
    // sourcePath + empty payload: read the RAW natively (Library opens) instead of receiving the
    // whole file over IPC. Same bytes either way, so the decode (and its memo key) is identical.
    let path_bytes: Option<std::sync::Arc<Vec<u8>>>;
    let payload: &[u8] = match (payload.is_empty(), json["sourcePath"].as_str()) {
        _ if pre_shared.is_some() => {
            path_bytes = pre_shared;
            path_bytes.as_ref().map(|b| b.as_slice()).unwrap_or_default()
        }
        (true, Some(p)) if !p.is_empty() => {
            // Owned once and SHARED with rawler (RawSource::new_from_shared_vec) — the slice form
            // copied the whole ~30MB file again inside the decoder.
            path_bytes = Some(std::sync::Arc::new(std::fs::read(p).map_err(|e| format!("read {p}: {e}"))?));
            path_bytes.as_ref().map(|b| b.as_slice()).unwrap_or_default()
        }
        _ => { path_bytes = None; payload }
    };
    let mode = json["mode"].as_str().unwrap_or("linear16");
    check_film_source(payload, &json)?;
    let film_source = json["filmSource"].as_bool().unwrap_or(false) || mode == "sampleFilmBase" || json["filmNegative"].is_object();
    let auto_lens = json["autoLens"].as_bool().unwrap_or(false);
    // "off"|"fast" ONLY — decode_raw_v2 is also the Library's thumbnail-decode path, so it must
    // be STRUCTURALLY unable to trigger the ~25-90s neural High tier no matter what a caller
    // sends; High only ever runs via the separate denoise_raw_high command below (see the
    // denoiser design doc §A4). `nativeNr` (bool) is kept as a fallback for any caller still on
    // the pre-tier JS build (desktop-native.js ships both fields for one release — see
    // chromasmith-22.html's applyUISnapshot migration comment).
    let nr = match json["rawNr"].as_str() {
        Some("off") => raw_decode::NrTier::Off,
        Some("fast") => raw_decode::NrTier::Fast,
        Some("chroma") => raw_decode::NrTier::Chroma,
        Some(other) => {
            eprintln!("decode_raw_v2: rawNr={other:?} not accepted here (High runs via denoise_raw_high) — using Fast");
            raw_decode::NrTier::Fast
        }
        None => {
            if json["nativeNr"].as_bool().unwrap_or(true) {
                raw_decode::NrTier::Fast
            } else {
                raw_decode::NrTier::Off
            }
        }
    };
    // Per-photo "RAW Processing" mode ("" = Standard/PPG, "ahd" = Sparkle-optimized) — see
    // raw_decode.rs's decode_rw2_bytes doc comment for why this is opt-in, not a global default.
    // Validate at the UI boundary: raw_decode.rs's decode_and_demosaic only accepts "" (PPG),
    // "ahd", "vng", "mhc", "markesteijn1", or "markesteijn3" — any other string used to reach a `panic!` deep inside the demosaic
    // branch and take down the whole process. An unrecognized value here (stale localStorage,
    // future JS typo, etc.) now silently falls back to the standard "" (PPG) algorithm instead.
    let demosaic_algo_raw = json["demosaicAlgo"].as_str().unwrap_or("");
    let demosaic_algo = match demosaic_algo_raw {
        "" | "ahd" | "vng" | "mhc" | "markesteijn1" | "markesteijn3" => demosaic_algo_raw,
        other => {
            eprintln!("decode_raw_v2: unknown demosaicAlgo={other:?} — defaulting to standard (PPG)");
            ""
        }
    };
    // Two-phase decode: `fast=true` skips the false-color-suppression / hue-defringe / native-NR
    // passes (the serial, full-frame CPU work that made RAW opens take up to ~15s) so the shell
    // can display a photo almost immediately, then request a `fast=false` decode of the SAME
    // bytes in the background to silently upgrade to full quality once it lands (see
    // desktop/desktop-native.js's NativeLibRawShim.open()/refine()). Defaults to false so any
    // caller that doesn't set it gets today's unchanged, full-quality-only behavior.
    let fast = json["fast"].as_bool().unwrap_or(false);
    let _raw_diag = diag::raw_op(format!(
        "decode_raw_v2 mode={} fast={} bytes={}",
        mode, fast, payload.len()
    ));
    // Manual lens override (see list_lens_profiles below): a "Maker Model" string the user
    // picked from the bundled DB's own lens list, paired with a focal length in mm — for
    // manual/adapted lenses (TTArtisan and similar) that write no lens EXIF at all, so no
    // amount of EXIF fallback can recover a tag the camera never wrote.
    let lens_override = match (json["lensOverride"].as_str(), json["lensOverrideFocal"].as_f64()) {
        (Some(l), Some(f)) if !l.is_empty() && f > 0.0 => Some((l, f as f32)),
        _ => None,
    };
    // The RAW bytes are hashed ONCE per request; raw_decode's own demosaic/prepared caches key on
    // this same value (RawInput.hash) instead of re-hashing the 30MB file.
    // `wide`: the LUT has Exposure baked in and wants what the sensor recorded above white (desktop-native.js sends the two together).
    let wide = mode == "lut" && !film_source && json["wide"].as_bool().unwrap_or(false);
    let hash = raw_decode::raw_bytes_hash(payload);
    let raw_input = raw_decode::RawInput { bytes: payload, shared: path_bytes.as_ref(), hash: if wide { raw_decode::wide_hash(hash) } else { hash }, wide };
    // Half-resolution first picture (cold Library open, see raw_decode::decode_rw2_half): only for
    // a final RGBA body (lut/srgb), never film work or the HDR companion. The full-quality decode
    // JS requests right after it is a normal fast=false call and takes the prepared Bayer data.
    let want_half = json["half"].as_bool().unwrap_or(false) && matches!(mode, "lut" | "srgb") && !film_source
        && !json["wantExt"].as_bool().unwrap_or(false) && json["filmNegative"].is_null();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    raw_input.hash.hash(&mut hasher);
    format!("{nr:?}").hash(&mut hasher);
    demosaic_algo.hash(&mut hasher);
    fast.hash(&mut hasher);
    film_source.hash(&mut hasher);
    auto_lens.hash(&mut hasher);
    lens_override.map(|(l, f)| (l, f.to_bits())).hash(&mut hasher);
    let decode_key = hasher.finish();
    let mut _st = std::time::Instant::now(); // per-stage RAW_DIAG op=v2 lines (CS_DIAG_RAW_STAGES=1)
    let interactive = json["lutKey"].as_str().is_some();
    // Never cached in RAW_DECODE_CACHE (single slot): it would evict the full frame that matters.
    // A full decode of exactly this request already in memory beats any half picture.
    let full_in_memory = want_half && RAW_DECODE_CACHE.lock().ok().is_some_and(|g| g.as_ref().is_some_and(|e| e.key == decode_key));
    let half: Option<raw_decode::DecodedRaw> = if want_half && !full_in_memory {
        // Start the full decode as soon as the sensor data is parsed (it takes the parked Bayer
        // data), not when JS asks: only when this request has everything the full call needs.
        let spec_bytes = if interactive && json["cachePath"].is_string() { path_bytes.clone() } else { None };
        let on_prepared = || { if let Some(b) = spec_bytes.clone() { start_speculative_full(json, b); } };
        let run = || raw_decode::decode_rw2_half_then(&raw_input, nr, film_source, &on_prepared);
        if interactive { on_interactive_pool(run)? } else { run()? }
    } else { None };
    let is_half = half.is_some();
    let decoded: std::sync::Arc<raw_decode::DecodedRaw> = if let Some(h) = half { std::sync::Arc::new(h) } else {
        let cached = RAW_DECODE_CACHE
            .lock()
            .ok()
            .and_then(|g| g.as_ref().filter(|e| e.key == decode_key).map(|e| e.decoded.clone()));
        match cached {
            Some(d) => d,
            None => {
                // The previous photo's single-slot decode (~144MB) is dead weight from here on;
                // drop it BEFORE this decode allocates its own frames, not after.
                if let Ok(mut guard) = RAW_DECODE_CACHE.lock() { *guard = None; }
                let run = || raw_decode::decode_rw2_input(&raw_input, auto_lens, nr, demosaic_algo, fast, lens_override, 1.0, None, None, film_source);
                let d = std::sync::Arc::new(if interactive { on_interactive_pool(run)? } else { run()? });
                if let Ok(mut guard) = RAW_DECODE_CACHE.lock() {
                    *guard = Some(RawDecodeCacheEntry { key: decode_key, decoded: d.clone() });
                }
                d
            }
        }
    };
    if mode == "sampleFilmBase" {
        let nx = json["nx"].as_f64().ok_or("film base: missing x")?;
        let ny = json["ny"].as_f64().ok_or("film base: missing y")?;
        let source = match json["lutKey"].as_str() { Some(key) => lut_input_rgb16(key, payload, &decoded), None => std::borrow::Cow::Borrowed(decoded.rgb16.as_slice()) };
        let (rgb, n) = film_negative::sample_rgb16(&source, decoded.width as usize, decoded.height as usize, nx, ny)?;
        return Ok(serde_json::to_vec(&serde_json::json!({"rgb":rgb,"n":n,"nx":nx,"ny":ny,"domain":"camera-linear16-v1","sourceKey":film_source_key(payload,&json)})).map_err(|e|e.to_string())?);
    }
    // usedLut in the response header tells JS whether its requested mode was actually honored,
    // since the body FORMAT differs (RGBA8 for lut/srgb vs raw u16 for linear16) and it needs to
    // parse the right one. See effective_dcp_mode's doc comment for the "why a backstop" reasoning.
    let lut_key = json["lutKey"].as_str();
    diag::stage("v2", "-", "decode_or_cached", &mut _st);
    let (effective_mode, used_lut) = effective_dcp_mode(mode, &decoded.make, lut_key);
    // docs/ROADMAP.md R1 (scene-referred), desktop path: JS asks for the extended-range companion
    // buffer only when it's actually going to use it (a real DCP LUT apply, not srgb/linear16 —
    // see desktop-native.js's open()). Kept fully opt-in so every existing caller/response shape
    // is untouched when absent — `ext` is None unless want_ext AND the lut branch is taken.
    let want_ext = json["wantExt"].as_bool().unwrap_or(false) && json["filmNegative"]["bw"].as_bool() != Some(true);
    let mut ext: Option<Vec<f32>> = None;
    // Response: [u32 w][u32 h][u32 iso][u32 usedLut][u32 lensApplied][u32 flags][body][ext]
    // [optional working-copy trailer]. flags bit0 = ext follows, bit1 = half-resolution first
    // picture. The plain DCP case writes the LUT result STRAIGHT into the response buffer (it used
    // to land in its own Vec, get copied into `out`, and get cloned a third time for the persist).
    const HDR: usize = 24;
    let px_count = decoded.width as usize * decoded.height as usize;
    let mut out: Vec<u8>;
    match effective_mode {
        "lut" => {
            let key = lut_key.ok_or("missing lutKey")?;
            let lut = {
                let guard = DCP_LUTS.lock().map_err(|_| "DCP LUT cache lock poisoned".to_string())?;
                guard
                    .as_ref()
                    .and_then(|m| m.get(key).cloned())
                    .ok_or_else(|| format!("LUT '{key}' not registered"))?
            };
            let n = (lut.len() / 3) as f64;
            let n = n.cbrt().round() as usize;
            let src = on_interactive_pool(|| lut_input_rgb16(key, payload, &decoded));
            let plain = matches!(src, std::borrow::Cow::Borrowed(_)) && json["filmNegative"].is_null();
            let src = film_negative_input(&src, &json)?;
            // Such a LUT is indexed by the square root, so the shadows get enough of its steps.
            let src = if wide { std::borrow::Cow::Owned(on_interactive_pool(|| lut_wide_input(&src, &decoded, &json))) } else { src };
            if want_ext {
                let (rgba, e) = on_interactive_pool(|| raw_decode::apply_lut_rgba_ext(&src, &lut, n))?;
                ext = Some(e);
                out = Vec::with_capacity(HDR + rgba.len());
                out.extend_from_slice(&[0u8; HDR]);
                out.extend_from_slice(&rgba);
            } else {
                // Capacity for the 2560px working-copy trailer up front: appending it later would
                // otherwise realloc (copy) the whole ~96MB response body.
                out = Vec::with_capacity(HDR + px_count * 4 + if json["wantWork"].as_bool().unwrap_or(false) { 2560 * 2560 * 4 + 16 } else { 0 });
                out.resize(HDR + px_count * 4, 0);
                on_interactive_pool(|| raw_decode::apply_lut_rgba_into(&src, &lut, n, &mut out[HDR..]))?;
                let _ = plain;
            }
        }
        "srgb" => {
            let body = raw_decode::srgb_rgba(&film_negative_input(&decoded.rgb16, &json)?, decoded.xyz_to_cam);
            out = Vec::with_capacity(HDR + body.len());
            out.extend_from_slice(&[0u8; HDR]);
            out.extend_from_slice(&body);
        }
        _ => {
            let src = film_negative_input(&decoded.rgb16, &json)?;
            out = Vec::with_capacity(HDR + src.len() * 2);
            out.extend_from_slice(&[0u8; HDR]);
            for v in src.iter() { out.extend_from_slice(&v.to_le_bytes()); }
        }
    };
    film_negative_bw(&mut out[HDR..], effective_mode, &json);
    diag::stage("v2", "-", "lut_apply", &mut _st);
    // HDR preview asked for the unquantized companion, but JS only uses it when some value is
    // measurably above white (chromasmith-22.html: any > 1.05). When none is, the RGBA8 body is
    // the whole story: drop the companion (JS then sees "no headroom", same as before) so the
    // frame is cacheable like any SDR decode, and leave a marker so later opens may take the
    // cache instead of re-decoding every time (HDR preview used to bypass every cache).
    let mut hdr_clear = false;
    if want_ext {
        if let Some(e) = ext.as_ref() {
            if !e.iter().any(|v| *v > 1.05) { hdr_clear = true; }
        }
        if hdr_clear { ext = None; }
    }
    // Working copy for fit-view editing (chromasmith-22.html's fxDisplayTierCanvas: ~2560px long
    // edge for frames over 3000px), built here with the same SIMD Lanczos3 the display proxy uses
    // instead of a ~340ms main-thread canvas downscale. Appended as a trailer
    // [RGBA8][u32 w][u32 h][4 bytes WRK1] so readers that don't know it are unaffected.
    // A half-resolution first picture (~3000px) gets one too: the editor installs the 2560px copy, not the 6MP frame.
    let work_min_edge: u32 = if is_half { 2560 } else { 3000 };
    let want_work = json["wantWork"].as_bool().unwrap_or(false) && matches!(effective_mode, "lut" | "srgb")
        && decoded.width.max(decoded.height) > work_min_edge;
    // Persistent decode cache for an interactive open (desktop-native.js sends cachePath +
    // recipeKey only on the call whose pixels are FINAL, and only for a real on-disk source).
    // Only the RGBA8 display-referred body is cacheable — same shape cache_raw_decode writes; a
    // linear16 or HDR-companion decode keeps today's uncached behaviour. The size check refuses
    // a request whose bytes aren't that file's (e.g. a stale path from another open path).
    // A half-resolution first picture is NEVER persisted: the cache only ever holds full frames.
    // The RGBA8 body is the frame whether or not the unquantized companion rode along; the
    // companion (real headroom only) is persisted sparsely beside it (library.rs hdrext).
    // Not also inserted into RAW_EDITOR_CACHE: the WebView already holds this frame for promotion
    // (imgCache fullImg), and a second 96MB-per-photo copy was measurable extra swap on 8GB.
    let persist_target: Option<(&str, &str)> = match (json["cachePath"].as_str(), json["recipeKey"].as_str(), is_half) {
        (Some(cp), Some(rk), false) if !wide && matches!(effective_mode, "lut" | "srgb") && !cp.is_empty() && !rk.is_empty()
            && std::fs::metadata(cp).is_ok_and(|m| m.len() == payload.len() as u64) => Some((cp, rk)),
        _ => None,
    };
    // The full-frame cache is written straight from the response body (strip container, bands
    // pwritten in parallel) while the 2560px working copy is resized from the same body: both only
    // READ it, so they overlap, and nothing re-runs the LUT or clones the 96MB frame afterwards.
    let file_name = persist_target.map(|(cp, _)| Path::new(cp).file_name().and_then(|v| v.to_str()).unwrap_or("?").to_string()).unwrap_or_default();
    let (work_res, cache_res) = {
        let body = &out[HDR..HDR + px_count * 4];
        let (w, h) = (decoded.width, decoded.height);
        on_interactive_pool(|| rayon::join(
            || if want_work { Some(library::resize_rgba_lanczos(body, w, h, 2560)) } else { None },
            || persist_target.map(|(cp, rk)| library::write_decode_cache_rgba(cp, rk, w, h, body)),
        ))
    };
    if persist_target.is_some() { diag::stage("v2", "-", "persist_cache_write", &mut _st); }
    let mut proxy: Option<image::RgbaImage> = None;
    let work: Option<image::RgbaImage> = match work_res {
        Some(Ok(img)) => { if persist_target.is_some() { proxy = Some(img.clone()); } Some(img) }
        Some(Err(e)) => { eprintln!("decode_raw_v2: working copy skipped: {e}"); None }
        None => None,
    };
    if let Some((cp, rk)) = persist_target {
        match cache_res {
            Some(Ok(())) => {
                // The display proxy is the same 2560px Lanczos frame as the working copy: encode it
                // from that in the background; a frame with no working copy (<=3000px) is small, so
                // its proxy is built inline.
                if proxy.is_none() {
                    let mut st = std::time::Instant::now();
                    let body = &out[HDR..HDR + px_count * 4];
                    if let Err(e) = library::write_display_cache_from_rgba(cp, rk, decoded.width, decoded.height, body, 2560, &file_name, &mut st) {
                        eprintln!("persist display proxy for {file_name}: {e}");
                    }
                }
                if hdr_clear {
                    library::write_hdr_clear_marker(cp, rk);
                } else if let Some(blob) = ext.as_ref().and_then(|e| library::build_hdr_ext_blob(cp, rk, decoded.width, decoded.height, e)) {
                    library::write_hdr_ext_blob(cp, rk, &blob);
                }
                if let Some(img) = proxy.take() { persist_proxy_in_background(cp.to_string(), rk.to_string(), img); }
            }
            Some(Err(e)) => eprintln!("persist decode cache for {file_name}: {e}"),
            None => {}
        }
    }
    diag::stage("v2", "-", "persist_prep", &mut _st);
    let lens_applied: u32 = if decoded.lens_applied { 1 } else { 0 };
    let flags: u32 = (if ext.is_some() { 1 } else { 0 }) | (if is_half { 2 } else { 0 });
    out[0..4].copy_from_slice(&decoded.width.to_le_bytes());
    out[4..8].copy_from_slice(&decoded.height.to_le_bytes());
    out[8..12].copy_from_slice(&decoded.iso.to_le_bytes());
    out[12..16].copy_from_slice(&used_lut.to_le_bytes());
    out[16..20].copy_from_slice(&lens_applied.to_le_bytes());
    out[20..24].copy_from_slice(&flags.to_le_bytes());
    if let Some(e) = ext {
        out.reserve(e.len() * 4);
        for v in e { out.extend_from_slice(&v.to_le_bytes()); }
    }
    if let Some(work) = work {
        let (ww, wh) = (work.width(), work.height());
        let raw = work.into_raw();
        out.reserve(raw.len() + 12);
        out.extend_from_slice(&raw);
        out.extend_from_slice(&ww.to_le_bytes());
        out.extend_from_slice(&wh.to_le_bytes());
        out.extend_from_slice(WORK_TRAILER_MAGIC);
        diag::stage("v2", "-", "work_copy", &mut _st);
    }
    diag::stage("v2", "-", "response_build", &mut _st);
    Ok(out)
}

/// Warms the persistent editor cache without opening photos in the WebView. One native full
/// decode is used per photo; future opens use the lossless in-process pixels instead of paying
/// the RAW demosaic cost again. The persistent PNG remains the restart fallback.
#[tauri::command(async)]
fn cache_raw_decode(
    path: String,
    recipe_key: String,
    mode: String,
    lut_key: String,
    raw_nr: String,
    auto_lens: bool,
    demosaic_algo: String,
    lens_override: String,
    lens_override_focal: f64,
    display_only: Option<bool>,
    background: Option<bool>,
) -> Result<String, String> {
    let display_only = display_only.unwrap_or(false);
    let background = background.unwrap_or(false);
    if background {
        // Idle prep yields to a running High-tier NR pass (see HEAVY_NR_ACTIVE); bounded so it
        // can never stall forever.
        wait_for_heavy_nr_idle(std::time::Duration::from_secs(600));
    }
    let run = || cache_raw_decode_run(
        path, recipe_key, mode, lut_key, raw_nr, auto_lens, demosaic_algo, lens_override, lens_override_focal, display_only, background,
    );
    if background { on_preview_pool(run) } else { run() }
}

#[allow(clippy::too_many_arguments)]
fn cache_raw_decode_run(
    path: String,
    recipe_key: String,
    mode: String,
    lut_key: String,
    raw_nr: String,
    auto_lens: bool,
    demosaic_algo: String,
    lens_override: String,
    lens_override_focal: f64,
    display_only: bool,
    background: bool,
) -> Result<String, String> {
    // Idle background preview building (Library auto-prep) is NOT user-waiting: on the
    // user-initiated interactive pool it took every core at the same QoS as the editor open the
    // user clicks next, so a click landing mid-build had its own decode slowed. It runs on its own
    // small pool (on_preview_pool); explicit Review/Quick Look prep still gets the interactive pool.
    let foreground = display_only && !background;
    let file_name = Path::new(&path)
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("?")
        .to_string();
    let _raw_diag = diag::raw_op(format!("cache_raw_decode file={file_name}"));
    let mut stage_t = std::time::Instant::now();
    let ext = Path::new(&path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !formats::is_raw_ext(&ext) {
        return Err("selected file is not a RAW photo".into());
    }
    if library::decode_cache_exists(&path, &recipe_key)? {
        diag::stage("cache", &file_name, "already_cached_check", &mut stage_t);
        let display_path =
            library::get_display_decode_cache(path.clone(), recipe_key.clone(), 2560)?;
        diag::stage(
            "cache",
            &file_name,
            "display_proxy_from_existing",
            &mut stage_t,
        );
        if display_only {
            return Ok(display_path);
        }
        // CHR-120: this shortcut used to return without ever touching RAW_EDITOR_CACHE — so a
        // "Cache RAWs" batch action on a photo already cached from an earlier app launch (the
        // common case: the on-disk PNG persists across relaunches, RAW_EDITOR_CACHE does not)
        // warmed nothing, and the very next interactive open fell through to the much slower
        // asset-protocol PNG-decode path instead of the fast in-process path — confirmed live:
        // this exact case measured ~9s to full quality vs ~6s when the in-process cache really
        // was warm. Best-effort: read the existing PNG back in and populate the in-process
        // cache from it, same shape as the fresh-decode path below; a failure here just means
        // the interactive open falls back to the PNG path as it always did, no regression.
        if let Ok(meta) = std::fs::metadata(&path) {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            // CHR-120: skip the PNG read+decode entirely when RAW_EDITOR_CACHE already holds
            // this exact (path, recipe, mtime, size) — this branch used to pay it every single
            // call regardless, so calling "Cache RAWs" twice on the same already-cached photo in
            // one session (or an interactive reopen right after a batch cache, which takes this
            // same shortcut) re-read and re-decoded a PNG it had JUST put in memory moments
            // earlier. Confirmed live via tools/diagnostics/raw_bench.py's "cached" scenario.
            let already_in_process = RAW_EDITOR_CACHE
                .lock()
                .ok()
                .map(|g| {
                    g.iter().any(|e| {
                        e.path == path
                            && e.recipe_key == recipe_key
                            && e.mtime == mtime
                            && e.size == meta.len()
                    })
                })
                .unwrap_or(false);
            if already_in_process {
                diag::stage(
                    "cache",
                    &file_name,
                    "already_in_process_cache",
                    &mut stage_t,
                );
            } else if let Ok(rgba_img) = library::read_decode_cache_rgba(&path, &recipe_key) {
                let (w, h) = (rgba_img.width(), rgba_img.height());
                raw_editor_cache_insert(
                    &path,
                    &recipe_key,
                    mtime,
                    meta.len(),
                    w,
                    h,
                    std::sync::Arc::new(rgba_img.into_raw()),
                );
                diag::stage(
                    "cache",
                    &file_name,
                    "reread_cache_into_process_cache",
                    &mut stage_t,
                );
            }
        }
        return Ok("cached".into());
    }
    if display_only {
        if let Ok(display_path) =
            library::get_display_decode_cache_path(path.clone(), recipe_key.clone(), 2560)
        {
            return Ok(display_path);
        }
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    diag::stage("cache", &file_name, "read_file", &mut stage_t);
    // decode_rw2_bytes emits its own finer-grained RAW_DIAG stage= lines (demosaic_or_cache,
    // high_nr, false_color, hue_defringe, orientation, lens, native_nr — raw_decode.rs) under
    // op=decode; this coarser "decode_total" line below lets a consumer that only wants the
    // top-level breakdown skip summing those without losing them for one that wants the detail.
    let develop = || -> Result<(raw_decode::DecodedRaw, Vec<u8>, bool, Option<Vec<u8>>), String> {
        let result = develop_raw_frame(
            &path,
            &recipe_key,
            &bytes,
            &mode,
            &lut_key,
            &raw_nr,
            auto_lens,
            &demosaic_algo,
            &lens_override,
            lens_override_focal,
            true,
        )?;
        diag::stage("cache", &file_name, "decode_total", &mut stage_t);
        diag::stage("cache", &file_name, "colour_convert", &mut stage_t);
        Ok(result)
    };
    // Batch/full-cache work keeps its existing global-pool behavior. Only the explicitly
    // user-waiting display-only review decode and its full-frame color conversion are promoted.
    let (decoded, rgba, hdr_clear, hdr_blob) = run_raw_cache_development(foreground, develop)?;
    let img = image::RgbaImage::from_raw(decoded.width, decoded.height, rgba)
        .ok_or("decoded RGBA dimensions do not match")?;
    let rgba = img.into_raw();
    if display_only {
        // RAW review needs only a bounded display asset. Keep the developed pixels transient:
        // this branch must not write the full decode cache or warm RAW_EDITOR_CACHE.
        return library::write_display_cache_from_rgba(
            &path,
            &recipe_key,
            decoded.width,
            decoded.height,
            &rgba,
            2560,
            &file_name,
            &mut stage_t,
        );
    }
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let rgba = std::sync::Arc::new(rgba);
    raw_editor_cache_insert(
        &path,
        &recipe_key,
        mtime,
        meta.len(),
        decoded.width,
        decoded.height,
        rgba.clone(),
    );
    diag::stage("cache", &file_name, "in_process_cache_insert", &mut stage_t);
    // Persistent fallback for the next launch (PNG) + the display-sized proxy — the in-process
    // cache above is the fast path. Same helper the interactive open uses (decode_raw_v2).
    persist_decoded_rgba(
        &path,
        &recipe_key,
        decoded.width,
        decoded.height,
        &rgba,
        &file_name,
        &mut stage_t,
    )?;
    if hdr_clear {
        library::write_hdr_clear_marker(&path, &recipe_key);
    } else if let Some(b) = hdr_blob.as_ref() {
        library::write_hdr_ext_blob(&path, &recipe_key, b);
    }
    Ok("written".into())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RawFaceCropHeader {
    face_id: i64,
    width: u32,
    height: u32,
    offset: usize,
    length: usize,
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RawFaceDetailHeader {
    source_width: u32,
    source_height: u32,
    lens_correction_applied: bool,
    crops: Vec<RawFaceCropHeader>,
}

// ── RAW face-detail crops (one-shot develop for face review) ─────────────────────────────
/// Develop one full RAW once with the caller's explicit recipe settings, then return only bounded
/// face JPEGs. Unlike cache_raw_decode, this path never writes a full-frame cache or editor frame.
#[tauri::command(async)]
async fn catalog_raw_face_detail(
    app: tauri::AppHandle,
    path: String,
    recipe_key: String,
    mode: String,
    lut_key: String,
    raw_nr: String,
    auto_lens: bool,
    demosaic_algo: String,
    lens_override: String,
    lens_override_focal: f64,
    face_ids: Vec<i64>,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        catalog_raw_face_detail_run(
            app, path, recipe_key, mode, lut_key, raw_nr, auto_lens, demosaic_algo,
            lens_override, lens_override_focal, face_ids,
        )
    })
    .await
    .map_err(|e| format!("catalog_raw_face_detail task panicked: {e}"))?
}

fn catalog_raw_face_detail_run(
    app: tauri::AppHandle,
    path: String,
    recipe_key: String,
    mode: String,
    lut_key: String,
    raw_nr: String,
    auto_lens: bool,
    demosaic_algo: String,
    lens_override: String,
    lens_override_focal: f64,
    face_ids: Vec<i64>,
) -> Result<tauri::ipc::Response, String> {
    if recipe_key.trim().is_empty() {
        return Err("RAW face detail recipe key is empty".into());
    }
    if !matches!(mode.as_str(), "srgb" | "lut") {
        return Err("RAW face detail mode must be srgb or lut".into());
    }
    if !matches!(raw_nr.as_str(), "off" | "fast" | "chroma") {
        return Err("unsupported RAW face detail NR tier".into());
    }
    if !lens_override_focal.is_finite() || lens_override_focal < 0.0 {
        return Err("invalid RAW face detail focal length".into());
    }
    let state = app.state::<catalog::CatalogState>();
    let source = catalog::raw_face_detail_source(&state, &path, &face_ids)?;
    let ext = Path::new(&source.path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !formats::is_raw_ext(&ext) {
        return Err("face detail source is not RAW".into());
    }
    let before =
        std::fs::metadata(&source.path).map_err(|e| format!("stat RAW face source: {e}"))?;
    let before_modified = before
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos());
    let before_size = before.len();
    let bytes = std::fs::read(&source.path).map_err(|e| format!("read RAW face source: {e}"))?;
    if bytes.len() as u64 != before_size {
        return Err("RAW source changed while reading".into());
    }
    let source_path = source.path.clone();
    let recipe = recipe_key.clone();
    let mode_for_decode = mode.clone();
    let lut = lut_key.clone();
    let nr = raw_nr.clone();
    let algo = demosaic_algo.clone();
    let lens = lens_override.clone();
    let (decoded, rgba, _, _) = run_raw_cache_development(true, move || {
        develop_raw_frame(
            &source_path,
            &recipe,
            &bytes,
            &mode_for_decode,
            &lut,
            &nr,
            auto_lens,
            &algo,
            &lens,
            lens_override_focal,
            false,
        )
    })?;
    let after =
        std::fs::metadata(&source.path).map_err(|e| format!("restat RAW face source: {e}"))?;
    let after_modified = after
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos());
    if before_size != after.len() || before_modified != after_modified {
        return Err("RAW source changed during face detail decode".into());
    }
    let crops =
        catalog::encode_raw_face_details(&rgba, decoded.width, decoded.height, &source.faces)?;
    let mut payload = Vec::new();
    let mut descriptors = Vec::with_capacity(crops.len());
    for (face_id, width, height, jpeg) in crops {
        let offset = payload.len();
        let length = jpeg.len();
        payload.extend_from_slice(&jpeg);
        descriptors.push(RawFaceCropHeader {
            face_id,
            width,
            height,
            offset,
            length,
        });
    }
    let header = serde_json::to_vec(&RawFaceDetailHeader {
        source_width: decoded.width,
        source_height: decoded.height,
        lens_correction_applied: decoded.lens_applied,
        crops: descriptors,
    })
    .map_err(|e| format!("serialize RAW face detail header: {e}"))?;
    let header_len = u32::try_from(header.len()).map_err(|_| "RAW face detail header too large")?;
    let mut response = Vec::with_capacity(4 + header.len() + payload.len());
    response.extend_from_slice(&header_len.to_le_bytes());
    response.extend_from_slice(&header);
    response.extend_from_slice(&payload);
    Ok(tauri::ipc::Response::new(response))
}

/// Returns the lossless in-process RAW cache populated by cache_raw_decode.
#[tauri::command(async)]
fn get_cached_raw_decode(path: String, recipe_key: String) -> Result<tauri::ipc::Response, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs()).unwrap_or(0);
    let hit = {
        let guard = RAW_EDITOR_CACHE.lock().map_err(|_| "RAW editor cache lock poisoned".to_string())?;
        guard.iter().rev().find(|entry| entry.path == path && entry.recipe_key == recipe_key
            && entry.mtime == mtime && entry.size == meta.len())
            .map(|e| (e.width, e.height, e.rgba.clone()))
    };
    // After a relaunch the in-process cache is empty: decode the persistent cache natively
    // (QOI, a fraction of a second) instead of making the WebView decode a 24MP PNG (3-4s).
    // Not inserted into RAW_EDITOR_CACHE — the WebView keeps its own copy of this frame.
    let (width, height, rgba) = match hit {
        Some(v) => v,
        // Decoded straight into the response buffer behind its 8-byte header (it used to decode
        // into its own 96MB image and then get copied into the response).
        None => return library::read_decode_cache_rgba_framed(&path, &recipe_key)
            .map(tauri::ipc::Response::new)
            .map_err(|_| "no cached decode".to_string()),
    };
    let mut out = Vec::with_capacity(8 + rgba.len());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(rgba.as_ref());
    Ok(tauri::ipc::Response::new(out))
}

/// Decode a still the WebView can't (formats::STILL_RUST_EXTS — EXR/HDR/TGA/DDS/QOI/FF/PNM*/
/// JXL) to display-ready RGBA8. Same framed-request wire format as decode_raw_v2, but a JSON
/// *response* header (same idiom as faceparse_run above) rather than decode_raw_v2's fixed
/// 12-byte layout, because this one carries variable metadata (dpi, dpiKnown, a human-readable
/// note) and there's no reason to invent a second fixed layout for that.
///
/// Request : [u32 jsonLen][json {"ext":"exr"}][file bytes]
/// Response: [u32 hdrLen][json {"w","h","dpi","dpiKnown","note"}][RGBA8 w*h*4]
#[tauri::command(async)]
fn decode_image_v1(request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let ext = json["ext"].as_str().unwrap_or("").to_lowercase();
    // docs/ROADMAP.md F6: optional 0-based frame index for a multi-frame ICO/CUR — absent (the
    // overwhelming majority of calls) reproduces today's exact "largest entry" behaviour via
    // still_decode::open_any_bytes_at's own None-is-open_any_bytes contract.
    let frame = json["frame"].as_u64().map(|v| v as usize);
    let decoded = still_decode::open_any_bytes_at(payload, &ext, frame)?;
    let frame_count = still_decode::frame_count(payload, &ext);
    // docs/ROADMAP.md F4: an EXR/HDR source that actually clipped carries a real-headroom companion
    // buffer (see still_decode::hdr_to_srgb8's doc comment) — surfaced via a `hasExt` header
    // flag + a trailing w*h*3 f32 LE segment, same shape as decode_raw_v2's `has_ext`/ext body,
    // so desktop-native.js's chromasmithDecodeStill can build the SAME `_sceneLinear`/
    // `_sceneLinearPresent` stash FX.setImage already knows how to upload as HDR. Every existing
    // caller that doesn't read past the RGBA8 body is completely unaffected — `hasExt` defaults
    // false and the extra bytes are only appended when Some.
    #[derive(serde::Serialize)]
    struct Header {
        w: u32,
        h: u32,
        dpi: u32,
        #[serde(rename = "dpiKnown")]
        dpi_known: bool,
        note: Option<String>,
        #[serde(rename = "hasExt")]
        has_ext: bool,
        #[serde(rename = "frameCount")]
        frame_count: Option<usize>,
    }
    let ext_bytes: Vec<u8> = decoded
        .ext
        .as_ref()
        .map(|e| e.iter().flat_map(|v| v.to_le_bytes()).collect())
        .unwrap_or_default();
    let header = Header {
        w: decoded.w,
        h: decoded.h,
        dpi: decoded.dpi,
        dpi_known: decoded.dpi_known,
        note: decoded.note,
        has_ext: decoded.ext.is_some(),
        frame_count,
    };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| format!("decode_image_v1 header: {e}"))?;
    let mut out = Vec::with_capacity(4 + header_bytes.len() + decoded.rgba.len() + ext_bytes.len());
    out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&decoded.rgba);
    out.extend_from_slice(&ext_bytes);
    Ok(tauri::ipc::Response::new(out))
}

/// Count of in-flight High-tier neural NR passes. The pass is CPU-bound on every core, and idle
/// background RAW previews (cache_raw_decode background=true) running beside it doubled its
/// per-tile time (measured: 1.12s vs 0.525s per 512px tile, denoise_probe, app indexing vs quiet),
/// i.e. ~125s vs ~60s per photo. Background work yields while this is non-zero.
static HEAVY_NR_ACTIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct HeavyNrGuard;
impl HeavyNrGuard {
    fn new() -> Self {
        HEAVY_NR_ACTIVE.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        HeavyNrGuard
    }
}
impl Drop for HeavyNrGuard {
    fn drop(&mut self) {
        HEAVY_NR_ACTIVE.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Blocks (bounded by `max`) while a High-tier NR pass is running. Returns true if it had to wait.
fn wait_for_heavy_nr_idle(max: std::time::Duration) -> bool {
    let t0 = std::time::Instant::now();
    let mut waited = false;
    while HEAVY_NR_ACTIVE.load(std::sync::atomic::Ordering::SeqCst) > 0 && t0.elapsed() < max {
        waited = true;
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    waited
}

/// Cancel flags for in-flight denoise_raw_high calls, keyed by the caller-supplied token.
/// Entries are removed by the SAME call that inserted them once it returns (success, error, or
/// cancelled) — cancel_denoise_high only ever flips a flag that may or may not still be there
/// (a token for a call that already finished is a harmless no-op, not an error).
static NR_CANCEL_FLAGS: Mutex<Option<HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>>> = Mutex::new(None);

/// AI noise reduction for JPEG/HEIC and other developed photos — see photodenoise.rs. Framed request: JSON {width,height,strength
/// (0-100),token} + RGB8; the response is the RGB8 result. Progress and cancelling work like denoise_raw_high's.
#[tauri::command(async)]
fn photo_denoise_available() -> bool {
    photodenoise::model_available()
}

#[tauri::command(async)]
fn photo_denoise_run(app: tauri::AppHandle, request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    let _heavy_nr = HeavyNrGuard::new();
    let side = |k: &str| json[k].as_u64().map(|v| v as usize).ok_or_else(|| format!("missing {k}"));
    let (w, h) = (side("width")?, side("height")?);
    let strength = (json["strength"].as_f64().unwrap_or(100.0) as f32 / 100.0).clamp(0.0, 1.0);
    let token = json["token"].as_str().unwrap_or("").to_string();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    if !token.is_empty() {
        let mut guard = NR_CANCEL_FLAGS.lock().map_err(|_| "NR cancel-flag lock poisoned".to_string())?;
        guard.get_or_insert_with(HashMap::new).insert(token.clone(), cancel.clone());
    }
    let progress = |done: usize, total: usize| {
        let _ = app.emit("raw-nr-progress", &serde_json::json!({"token": token, "done": done, "total": total}));
    };
    let result = photodenoise::denoise(payload, w, h, strength, &progress, &cancel);
    if let Ok(mut guard) = NR_CANCEL_FLAGS.lock() {
        if let Some(map) = guard.as_mut() {
            map.remove(&token);
        }
    }
    Ok(tauri::ipc::Response::new(result?))
}

/// The High-tier neural RAW denoiser (RawNIND UtNet2 — see rawdenoise.rs), deliberately a
/// SEPARATE command from decode_raw_v2 so the Library's thumbnail-decode path is structurally
/// unable to trigger it (decode_raw_v2 only ever accepts "off"/"fast" — see its own comment).
/// Same framed-request shape and 20-byte response header as decode_raw_v2 so the JS side
/// (desktop-native.js's NativeLibRawShim.denoiseHigh()) can swap the canvas through the exact
/// mechanism refine() already uses. Emits "raw-nr-progress" ({token,done,total}) once per tile
/// row (~15 events at 24MP, not per tile — see the denoiser design doc §A4).
#[tauri::command(async)]
fn denoise_raw_high(app: tauri::AppHandle, request: tauri::ipc::Request) -> Result<tauri::ipc::Response, String> {
    let (json, payload) = parse_framed(request.body())?;
    check_film_source(payload, &json)?;
    let _raw_diag = diag::raw_op(format!("denoise_raw_high bytes={}", payload.len()));
    let _heavy_nr = HeavyNrGuard::new();
    let token = json["token"].as_str().unwrap_or("").to_string();
    let mode = json["mode"].as_str().unwrap_or("linear16");
    let auto_lens = json["autoLens"].as_bool().unwrap_or(false);
    let demosaic_algo_raw = json["demosaicAlgo"].as_str().unwrap_or("");
    let demosaic_algo = match demosaic_algo_raw {
        "" | "ahd" | "vng" | "mhc" | "markesteijn1" | "markesteijn3" => demosaic_algo_raw,
        other => {
            eprintln!("denoise_raw_high: unknown demosaicAlgo={other:?} — defaulting to standard (PPG)");
            ""
        }
    };
    let lens_override = match (json["lensOverride"].as_str(), json["lensOverrideFocal"].as_f64()) {
        (Some(l), Some(f)) if !l.is_empty() && f > 0.0 => Some((l, f as f32)),
        _ => None
    };
    // Blend-toward-original amount (0-100 from the UI slider, default 100 = full strength for
    // any caller that doesn't send it) — see rawdenoise::denoise_frame_high's doc comment.
    let high_strength = (json["highStrength"].as_f64().unwrap_or(100.0) as f32 / 100.0).clamp(0.0, 1.0);

    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    if !token.is_empty() {
        let mut guard = NR_CANCEL_FLAGS.lock().map_err(|_| "NR cancel-flag lock poisoned".to_string())?;
        guard.get_or_insert_with(HashMap::new).insert(token.clone(), cancel.clone());
    }
    let app_for_progress = app.clone();
    let token_for_progress = token.clone();
    let progress = move |done: usize, total: usize| {
        let _ = app_for_progress.emit("raw-nr-progress", &serde_json::json!({"token": token_for_progress, "done": done, "total": total}));
    };

    let film_source = json["filmSource"].as_bool().unwrap_or(false) || json["filmNegative"].is_object();
    // Same as decode_raw_v2: the LUT has Exposure baked in and wants what the sensor recorded above white. The denoiser removes
    // the same noise at that scale; its colour drift is corrected in raw_decode.rs (match_local_colour).
    let wide = mode == "lut" && !film_source && json["wide"].as_bool().unwrap_or(false);
    let hash = raw_decode::raw_bytes_hash(payload);
    let raw_input = raw_decode::RawInput { bytes: payload, shared: None, hash: if wide { raw_decode::wide_hash(hash) } else { hash }, wide };
    let result = raw_decode::decode_rw2_input(
        &raw_input,
        auto_lens,
        raw_decode::NrTier::High,
        demosaic_algo,
        false, // never the `fast` pass — High is always the full-quality decode
        lens_override,
        high_strength,
        Some(&progress),
        Some(&cancel),
        film_source
    );

    if !token.is_empty() {
        if let Ok(mut guard) = NR_CANCEL_FLAGS.lock() {
            if let Some(map) = guard.as_mut() {
                map.remove(&token);
            }
        }
    }
    let decoded = result?;

    let lut_key = json["lutKey"].as_str();
    let (effective_mode, used_lut) = effective_dcp_mode(mode, &decoded.make, lut_key);
    // docs/ROADMAP.md R1 — same opt-in extended-range companion as decode_raw_v2, same reasoning:
    // this IS the path a user actually views once NR finishes, so it matters at least as much
    // here.
    let want_ext = json["wantExt"].as_bool().unwrap_or(false) && json["filmNegative"]["bw"].as_bool() != Some(true);
    let mut ext: Option<Vec<f32>> = None;
    let body: Vec<u8> = match effective_mode {
        "lut" => {
            let key = lut_key.ok_or("missing lutKey")?;
            let lut = {
                let guard = DCP_LUTS.lock().map_err(|_| "DCP LUT cache lock poisoned".to_string())?;
                guard
                    .as_ref()
                    .and_then(|m| m.get(key).cloned())
                    .ok_or_else(|| format!("LUT '{key}' not registered"))?
            };
            let n = (lut.len() / 3) as f64;
            let n = n.cbrt().round() as usize;
            let src = lut_input_rgb16(key, payload, &decoded);
            let src = film_negative_input(&src, &json)?;
            // Such a LUT is indexed by the square root, so the shadows get enough of its steps.
            let src = if wide { std::borrow::Cow::Owned(lut_wide_input(&src, &decoded, &json)) } else { src };
            if want_ext {
                let (rgba, e) = raw_decode::apply_lut_rgba_ext(&src, &lut, n)?;
                ext = Some(e);
                rgba
            } else {
                raw_decode::apply_lut_rgba(&src, &lut, n)?
            }
        }
        "srgb" => raw_decode::srgb_rgba(&film_negative_input(&decoded.rgb16, &json)?, decoded.xyz_to_cam),
        _ => film_negative_input(&decoded.rgb16, &json)?.iter().flat_map(|v| v.to_le_bytes()).collect()
    };
    let mut body = body;
    film_negative_bw(&mut body, effective_mode, &json);
    let lens_applied: u32 = if decoded.lens_applied { 1 } else { 0 };
    let has_ext: u32 = if ext.is_some() { 1 } else { 0 };
    let ext_bytes = ext.map(|e| e.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap_or_default();
    let mut out = Vec::with_capacity(24 + body.len() + ext_bytes.len());
    out.extend_from_slice(&decoded.width.to_le_bytes());
    out.extend_from_slice(&decoded.height.to_le_bytes());
    out.extend_from_slice(&decoded.iso.to_le_bytes());
    out.extend_from_slice(&used_lut.to_le_bytes());
    out.extend_from_slice(&lens_applied.to_le_bytes());
    out.extend_from_slice(&has_ext.to_le_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&ext_bytes);
    Ok(tauri::ipc::Response::new(out))
}

#[tauri::command(async)]
fn cancel_denoise_high(token: String) {
    if let Ok(guard) = NR_CANCEL_FLAGS.lock() {
        if let Some(map) = guard.as_ref() {
            if let Some(flag) = map.get(&token) {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }
}

#[tauri::command(async)]
fn list_lens_profiles() -> Vec<lens_correct::LensProfileEntry> {
    lens_correct::list_lens_profiles()
}

// Open a URL in the user's default system browser. Needed because the WKWebView shell has no
// browser chrome — `window.open()`/`<a target="_blank">` (the Google Photos picker's normal
// web-build fallback chain) silently do nothing here, exactly like the OAuth consent screen
// would if it used the same approach (google_oauth_loopback already spawns `open` for that
// reason). Same fix, generalized: the Photos Picker's "Tap to open" link goes through this too.
#[tauri::command]
fn open_url_native(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("refusing to open a non-http(s) URL".into());
    }
    platform::open_url(&url)
}

// Trackpad haptic feedback — hapt() (chromasmith-22.html) previously ONLY fired on
// window.Capacitor (the iOS shell), so the desktop build had zero haptic feedback on slider
// detents/flag toggles/etc despite Macs with a Force Touch trackpad supporting exactly this via
// NSHapticFeedbackManager. .generic is Apple's own "neutral UI event" pattern (same one Finder
// uses for e.g. snapping icons to a grid) — .alignment/.levelChange read as more specific
// gestures than a slider nudge or a flag toggle actually are. Silently a no-op on a non-Force-
// Touch trackpad or an external mouse (defaultPerformer() itself handles that — nothing to
// detect here). macOS-only; see the JS-side hapt() for the window.__TAURI__ branch that calls
// this, and Cargo.toml's target.'cfg(target_os = "macos")' dependencies for objc2-app-kit.
// AppKit calls are main-thread-only — a #[tauri::command] otherwise runs on Tauri's async
// runtime (not guaranteed to be the main thread), so this dispatches via run_on_main_thread
// (the same pattern Tauri's own macOS window code uses internally, per app.rs) rather than
// calling NSHapticFeedbackManager directly from whatever thread invoked this command.
/// Swiss Kinetic redesign: the frontend draws its own close/minimise/full-screen squares
/// (chromasmith-22.html #cs-win, wired in desktop-native.js), so the native traffic lights are
/// hidden. The Overlay title bar itself stays (drag region, rounded corners, resizing). AppKit
/// re-shows the standard buttons after some transitions (leaving full screen), so this is also
/// re-run on resize/focus. Windows keeps its native frame, so this is macOS-only.
#[cfg(target_os = "macos")]
fn hide_traffic_lights(window: &tauri::WebviewWindow) {
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        use objc2_app_kit::{NSWindow, NSWindowButton};
        let Ok(ptr) = w.ns_window() else { return };
        let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
        for b in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
            if let Some(btn) = ns.standardWindowButton(b) {
                btn.setHidden(true);
            }
        }
    });
}
#[cfg(not(target_os = "macos"))]
fn hide_traffic_lights(_window: &tauri::WebviewWindow) {}

#[cfg(target_os = "macos")]
#[tauri::command]
fn haptic_feedback(app: tauri::AppHandle) {
    let _ = app.run_on_main_thread(|| {
        use objc2_app_kit::{NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformer};
        let performer = NSHapticFeedbackManager::defaultPerformer();
        performer.performFeedbackPattern_performanceTime(
            NSHapticFeedbackPattern::Generic,
            objc2_app_kit::NSHapticFeedbackPerformanceTime::Default,
        );
    });
}
#[cfg(not(target_os = "macos"))]
#[tauri::command]
fn haptic_feedback(_app: tauri::AppHandle) {}

/// The single source of truth for every macOS-vs-Windows difference the frontend needs to know
/// about (docs/windows-port.md ground rule 1: "one frontend, capability-gated, never OS-gated").
/// `desktop-native.js` exposes this once as `window.CS_PLATFORM`; shared JS in library-ui.js
/// checks a capability field, never `os` directly, so a feature that's macOS-only today shows up
/// on Windows as either working or cleanly hidden the moment the Rust side gains it — never
/// broken or silently wrong (the `split('/')` / "Reveal in Finder" / hard-coded ⌘-label class of
/// bug this fixes, G12).
#[derive(serde::Serialize)]
struct PlatformCapabilities {
    os: &'static str,
    // macOS keeps its Core Image HEIC gain-map path (write_gainmap_heic/_from_map); Windows
    // (and, if ever wanted, macOS too) gets pure-Rust Ultra HDR JPEG instead
    // (write_gainmap_uhdr_from_map, gainmap_uhdr.rs — docs/windows-port.md Phase 4). Only the
    // RAW-headroom export path (fxSaveGainMapHeic's `_hdrHeadroom` branch in
    // chromasmith-22.html) is wired to "uhdr" so far — non-RAW sources still need
    // `source_has_hdr`, which stays macOS-only (Core Image's expand-to-HDR).
    #[serde(rename = "hdrExport", skip_serializing_if = "Option::is_none")]
    hdr_export: Option<&'static str>,
    eject: bool,
    haptics: bool,
    #[serde(rename = "fastThumb")]
    fast_thumb: bool,
    #[serde(rename = "videoPoster")]
    video_poster: bool,
    #[serde(rename = "revealLabel")]
    reveal_label: &'static str,
    #[serde(rename = "modKey")]
    mod_key: &'static str,
    // Installed from the Microsoft Store: the Store updates it, so the app never offers a download.
    #[serde(rename = "storeInstall")]
    store_install: bool,
}

#[tauri::command]
fn platform_capabilities() -> PlatformCapabilities {
    let macos = cfg!(target_os = "macos");
    PlatformCapabilities {
        os: if macos { "macos" } else { "windows" },
        hdr_export: Some(if macos { "heic" } else { "uhdr" }),
        // Both platforms implement eject (platform::eject) — macOS via diskutil-equivalent
        // APIs, Windows via the KB165721 volume-handle sequence (docs/windows-port.md G9).
        eject: true,
        haptics: macos,
        // Both platforms implement a fast (non-`image`-crate) thumbnail decode: ImageIO on
        // macOS (fastthumb.rs), WIC on Windows (winthumb.rs).
        fast_thumb: true,
        // Both platforms implement video posters: AVFoundation on macOS (videothumb.rs),
        // IShellItemImageFactory on Windows (winvideothumb.rs).
        video_poster: true,
        reveal_label: if macos { "Finder" } else { "Explorer" },
        mod_key: if macos { "⌘" } else { "Ctrl" },
        store_install: platform::is_store_install(),
    }
}

// Native HTTP download, bypassing the WKWebView network stack. The Google Photos Picker's
// media bytes live on the `*.googleusercontent.com` user-content CDN; a cross-origin GET with
// the required `Authorization: Bearer` header forces a CORS preflight the CDN never answers
// for the `tauri://localhost` origin — so BOTH fetch() and XHR fail identically ("Load
// failed"/"XHR network error"), transport-independently. Doing the GET natively in Rust (same
// pattern as google_oauth_loopback/open_url_native) sidesteps CORS, redirects, and any
// WKWebView blob-size limit entirely. On a non-2xx the error string carries the HTTP status,
// so an auth/scope problem (401/403) is distinguishable from the transport problem this fixes.
// `headers`: optional extra request headers (e.g. Lightroom's X-API-Key) — existing callers
// that don't pass it are unaffected (Tauri maps a missing invoke arg to None).
#[tauri::command(async)]
fn download_url_native(
    app: tauri::AppHandle,
    url: String,
    bearer: String,
    headers: Option<Vec<(String, String)>>,
) -> Result<tauri::ipc::Response, String> {
    use std::io::Read;
    if !url.starts_with("https://") {
        return Err("refusing to download a non-https URL".into());
    }
    let mut req = ureq::get(&url).set("Authorization", &format!("Bearer {bearer}"));
    for (k, v) in headers.unwrap_or_default() {
        req = req.set(&k, &v);
    }
    match req.call() {
        Ok(resp) => {
            let content_type = resp.header("content-type").unwrap_or("?").to_string();
            let mut buf = Vec::new();
            resp.into_reader()
                .take(500 * 1024 * 1024) // 500MB cap — a sane ceiling for a single photo
                .read_to_end(&mut buf)
                .map_err(|e| format!("read body: {e}"))?;
            // Diagnostic for the DNG "no decoder found" report: confirms whether the download
            // itself is intact (right size, right magic bytes) before blaming rawler's DNG
            // support — a truncated/wrong-content-type response would explain an empty
            // make/model just as well as a genuine rawler gap. Emitted as an app event (not
            // just eprintln!) so it lands in the app's OWN log panel — the packaged .app has
            // no attached terminal, so eprintln! output was invisible to anyone not running
            // `cargo run`/`tauri dev` themselves, which is why this diagnostic never actually
            // got read despite being added a session ago.
            let head: String = buf.iter().take(16).map(|b| format!("{b:02x}")).collect();
            let msg = format!("[gphotos download] {} bytes, content-type={content_type}, head={head}", buf.len());
            eprintln!("{msg}");
            let _ = app.emit("gphotos-download-diag", &msg);
            Ok(tauri::ipc::Response::new(buf))
        }
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(e) => Err(format!("network: {e}")),
    }
}

#[derive(serde::Serialize, Clone, PartialEq, Debug)]
struct CameraIdent {
    make: String,
    model: String,
    // Lens model, with the RW2 kamadak-exif fallback applied (rawler's own parse misses it on
    // Panasonic RW2 — see lens_correct::exif_lens_model_fallback). Attached here so the editor's
    // decode shim can populate the metadata panel's lens on EVERY open path, not only the single
    // library-card path that separately calls get_meta.
    lens: String,
    // Panasonic PhotoStyle (docs/ROADMAP.md's F2), value 17 = V-Log — lets JS auto-enable the V-Log
    // input transform on load instead of the user having to notice flat/green footage and find
    // the toggle themselves. None on every non-Panasonic file and instantly-cheap to compute
    // (kamadak-exif already parsed for the lens fallback above), so no separate command needed.
    #[serde(rename = "photoStyle", skip_serializing_if = "Option::is_none")]
    photo_style: Option<u32>,
}

// Cheap EXIF-only peek (no demosaic) so the JS side can pick the right DCP profile file
// BEFORE committing to a full 'lut'-mode decode — NativeLibRawShim.open() only receives raw
// bytes (not a filesystem path), so it can't just call library::get_meta(path) for this.
#[tauri::command(async)]
fn peek_raw_camera(request: tauri::ipc::Request) -> Result<CameraIdent, String> {
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b.as_slice(),
        _ => return Err("expected raw body".into()),
    };
    peek_raw_camera_bytes(bytes)
}

/// Same as peek_raw_camera, but Rust reads the file itself — a Library open no longer ships the
/// whole RAW into the WebView and straight back just to read its EXIF.
#[tauri::command(async)]
fn peek_raw_camera_path(path: String) -> Result<CameraIdent, String> {
    let mut f = std::fs::File::open(&path).map_err(|e| format!("read {path}: {e}"))?;
    if let Some(ident) = peek_raw_camera_head(&mut f, &path) {
        return Ok(ident);
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    peek_raw_camera_bytes(&bytes)
}

/// The same answer from the start of the file: the EXIF block sits there, and reading a whole
/// 25-50 MB RAW for a camera name made the idle preview builder pull ~20 GB off the drive after
/// every launch. Only trusted when complete: anything missing (a lens, a Panasonic photo style, a
/// format not checked against whole-file reads) returns None and the caller reads the whole file.
fn peek_raw_camera_head(f: &mut std::fs::File, path: &str) -> Option<CameraIdent> {
    use std::io::Read;
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "rw2" | "arw") {
        return None;
    }
    let mut buf = Vec::with_capacity(PEEK_HEAD_BYTES as usize);
    f.take(PEEK_HEAD_BYTES).read_to_end(&mut buf).ok()?;
    let ident = peek_raw_camera_bytes(&buf).ok()?;
    let panasonic = ident.make.eq_ignore_ascii_case("panasonic");
    // Sony Cyber-shot (DSC-) bodies have a fixed lens and never name one.
    let lens_known = !ident.lens.is_empty() || ident.model.starts_with("DSC-");
    (!ident.make.is_empty() && !ident.model.is_empty() && lens_known && (!panasonic || ident.photo_style.is_some())).then_some(ident)
}
const PEEK_HEAD_BYTES: u64 = 1024 * 1024;

#[cfg(test)]
mod peek_head_tests {
    use super::*;
    /// CS_PEEK_FILES = a text file listing real RAW paths, one per line.
    /// cargo test peek_head -- --ignored --nocapture
    #[test]
    #[ignore]
    fn head_peek_matches_whole_file_peek() {
        let list = std::fs::read_to_string(std::env::var("CS_PEEK_FILES").unwrap()).unwrap();
        for p in list.lines() {
            let t = std::time::Instant::now();
            let mut f = std::fs::File::open(p).unwrap();
            let head = peek_raw_camera_head(&mut f, p);
            let head_ms = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let bytes = std::fs::read(p).unwrap();
            let full = peek_raw_camera_bytes(&bytes);
            println!("head {head_ms}ms full {}ms used_head={} {} {:?}", t.elapsed().as_millis(), head.is_some(), Path::new(p).file_name().unwrap().to_string_lossy(), full);
            for n in [64, 128, 256, 512, 1024, 2048, 4096, 8192] {
                let r = peek_raw_camera_bytes(&bytes[..bytes.len().min(n * 1024)]);
                print!("  {n}K={}", if r == full { "same" } else if r.is_err() { "err" } else { "DIFF" });
            }
            println!();
            if let (Some(h), Ok(full)) = (head, full) {
                assert_eq!(h, full, "{p}");
            }
        }
    }
}

fn peek_raw_camera_bytes(bytes: &[u8]) -> Result<CameraIdent, String> {
    let source = rawler::rawsource::RawSource::new_from_slice(bytes);
    let decoder = rawler::get_decoder(&source).map_err(|e| format!("no decoder: {e}"))?;
    let md = decoder
        .raw_metadata(&source, &rawler::decoders::RawDecodeParams::default())
        .map_err(|e| format!("metadata: {e}"))?;
    let lens = md
        .exif
        .lens_model
        .clone()
        .or_else(|| md.lens.as_ref().map(|l| l.lens_model.clone()))
        .or_else(|| lens_correct::exif_lens_model_fallback(bytes))
        .unwrap_or_default();
    let photo_style = if md.make.eq_ignore_ascii_case("panasonic") { lens_correct::panasonic_photo_style(bytes) } else { None };
    Ok(CameraIdent { make: md.make.clone(), model: md.model.clone(), lens, photo_style })
}

// A visible way to confirm the RUNNING app actually has today's Rust changes compiled in —
// unlike chromasmith-22.html/desktop/*.js (read from desktop/dist/ off disk at runtime, so a
// plain in-app reload picks up JS/CSS edits), any change to desktop/src-tauri/src/*.rs needs a
// full `cargo build` + app RESTART (quitting a running `tauri dev`/.app and relaunching, not
// just Cmd+R) before it takes effect. Bump this string whenever a native fix ships, and check
// it (Guide/Info panel, or the startup log) BEFORE concluding a native-side fix "didn't work".
#[tauri::command]
fn native_build_tag() -> &'static str {
    "2026-07-22a"
}

// Read a file's raw bytes for the Library view to open a selected photo into the editor (a
// plain File-shaped object, same as picking it from the OS file dialog or dragging it in).
#[tauri::command(async)]
fn read_file_bytes(path: String) -> Result<tauri::ipc::Response, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    Ok(tauri::ipc::Response::new(bytes))
}

// Export reads the authoritative sidecar, including metadata added during ingest.
// Missing sidecars are normal; unreadable existing sidecars must not silently lose metadata.
#[tauri::command(async)]
fn read_export_sidecar(path: String) -> Result<Option<String>, String> {
    let Some(sidecar) = canon::find_sidecar(Path::new(&path)) else { return Ok(None); };
    std::fs::read_to_string(&sidecar)
        .map(Some)
        .map_err(|e| format!("read export metadata {}: {e}", sidecar.display()))
}

/// The first `len` bytes of a file plus its real size: [u64 LE size][head bytes]. A Library RAW
/// open only needs the header in the WebView (format sniffing) — the native decode reads the
/// file by path (decode_raw_v2's sourcePath), so the full ~30MB never crosses IPC.
#[tauri::command(async)]
fn read_file_head(path: String, len: u32) -> Result<tauri::ipc::Response, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(&path).map_err(|e| format!("open {path}: {e}"))?;
    let size = f.metadata().map_err(|e| format!("stat {path}: {e}"))?.len();
    let mut head = Vec::with_capacity(len as usize);
    (&mut f).take(len as u64).read_to_end(&mut head).map_err(|e| format!("read {path}: {e}"))?;
    let mut out = Vec::with_capacity(8 + head.len());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&head);
    Ok(tauri::ipc::Response::new(out))
}

// Overwrites a file in place with rendered export bytes — used by "Save to Lightroom" (see
// library-ui.js's Edit-In handoff wiring) to write the finished render straight back over the
// TIFF Lightroom handed us, so Lightroom's own file-watcher re-imports and cloud-syncs it.
// data_b64 (not a raw-bytes IPC body) mirrors the "recipe" base64 round-trip already used
// elsewhere in this codebase (get_export_history/set_sidecar) — a proven-simple pattern here,
// at the cost of ~33% transfer overhead which is a non-issue for a single-photo TIFF write.

// ── Gain-map HDR export (ISO 21496-1) ────────────────────────────────────────────────────────
// Takes OUR graded SDR render plus the ORIGINAL source path, and writes a HEIC whose base image is
// the grade and whose auxiliary gain map carries the highlight headroom the source captured. See
// gainmap.rs for why this shape was chosen over an extended-range render pipeline.
//
// Returns false when the source has no HDR headroom, so the caller can fall back to a normal
// Video export frame source (videodecode.rs): hardware decode + scale on the media engine, one
// prefetching thread per export. The front end falls back to WebCodecs when these are missing
// (Windows) or `video_dec_open` fails for a clip.
#[cfg(target_os = "macos")]
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn video_dec_open(path: String, start_s: f64, end_s: f64, decode_w: u32, decode_h: u32, rotation: u32, tone709: Option<bool>) -> Result<u64, String> {
    videodecode::open(videodecode::OpenArgs { path, start_s, end_s, decode_w, decode_h, rotation, tone709: tone709.unwrap_or(false) })
}
/// Body: [pts f64 LE][w u32 LE][h u32 LE][RGBA, bottom-up]; an EMPTY body means end of range.
#[cfg(target_os = "macos")]
#[tauri::command(async)]
fn video_dec_next(id: u64) -> Result<tauri::ipc::Response, String> {
    match videodecode::next(id)? {
        None => Ok(tauri::ipc::Response::new(Vec::new())),
        Some(f) => {
            let mut out = Vec::with_capacity(16 + f.rgba.len());
            out.extend_from_slice(&f.pts.to_le_bytes());
            out.extend_from_slice(&f.w.to_le_bytes());
            out.extend_from_slice(&f.h.to_le_bytes());
            out.extend_from_slice(&f.rgba);
            Ok(tauri::ipc::Response::new(out))
        }
    }
}
#[cfg(target_os = "macos")]
#[tauri::command(async)]
fn video_dec_close(id: u64) {
    videodecode::close(id);
}
// export instead of writing a gain map that encodes nothing.
#[cfg(target_os = "macos")]
#[tauri::command(async)]
fn write_gainmap_heic(request: tauri::ipc::Request<'_>) -> Result<Option<String>, String> {
    use base64::Engine;
    let hdr = |k: &str| -> Result<String, String> {
        let v = request
            .headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| format!("missing {k} header"))?;
        let b = base64::engine::general_purpose::STANDARD
            .decode(v)
            .map_err(|e| format!("decode {k}: {e}"))?;
        String::from_utf8(b).map_err(|e| format!("{k} not utf8: {e}"))
    };
    let source = hdr("x-source")?;
    // Resolve the destination the same way save_export_file_raw does, rather than trusting a path
    // from the webview — a filename must never be able to escape the downloads folder.
    let name = hdr("x-filename")?;
    let safe_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("empty filename")?;
    let dir = export_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create '{}': {e}", dir.display()))?;
    let dest_path = unique_dest(&dir, safe_name);
    let dest = dest_path.to_string_lossy().to_string();
    let quality: f64 = request
        .headers()
        .get("x-quality")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.92);
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        _ => return Err("expected raw request body (the graded PNG)".into()),
    };
    let wrote = gainmap::write_gainmap_heic(&source, bytes, &dest, quality)?;
    Ok(if wrote { Some(dest) } else { None })
}

// Same shape as write_gainmap_heic, but for a RAW source: the headroom comes from OUR OWN
// decode (see gainmap.rs's "HDR from RAW" section) rather than Core Image's RAW pipeline, which
// was measured to do nothing for this camera's files. The body carries TWO blobs rather than
// one — a 4-byte little-endian length prefix, then the headroom PNG, then the graded PNG — since
// this is the one gainmap command that needs more than a single image.
#[cfg(target_os = "macos")]
#[tauri::command(async)]
fn write_gainmap_heic_from_map(request: tauri::ipc::Request<'_>) -> Result<Option<String>, String> {
    use base64::Engine;
    let hdr = |k: &str| -> Result<String, String> {
        let v = request
            .headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| format!("missing {k} header"))?;
        let b = base64::engine::general_purpose::STANDARD
            .decode(v)
            .map_err(|e| format!("decode {k}: {e}"))?;
        String::from_utf8(b).map_err(|e| format!("{k} not utf8: {e}"))
    };
    let name = hdr("x-filename")?;
    let safe_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("empty filename")?;
    let dir = export_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create '{}': {e}", dir.display()))?;
    let dest_path = unique_dest(&dir, safe_name);
    let dest = dest_path.to_string_lossy().to_string();
    let quality: f64 = request
        .headers()
        .get("x-quality")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.92);
    let max_stops: f64 = request
        .headers()
        .get("x-max-stops")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
    let body = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        _ => return Err("expected raw request body (headroom PNG + graded PNG)".into()),
    };
    if body.len() < 4 {
        return Err("request body too short for the length prefix".into());
    }
    let hr_len = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    if body.len() < 4 + hr_len {
        return Err("request body shorter than its own declared headroom-PNG length".into());
    }
    let headroom_png = &body[4..4 + hr_len];
    let graded_png = &body[4 + hr_len..];
    let wrote = gainmap::write_gainmap_heic_from_map(headroom_png, graded_png, &dest, quality, max_stops)?;
    Ok(if wrote { Some(dest) } else { None })
}

// Cross-platform counterpart to write_gainmap_heic_from_map (Ultra HDR JPEG instead of a
// gain-map HEIC — docs/windows-port.md Phase 4). Same request framing (length-prefixed
// headroom PNG + graded PNG body, x-filename/x-quality/x-max-stops headers) so the JS caller
// only has to pick the command name, not rebuild the body — see chromasmith-22.html's
// fxSaveGainMapHeic.
#[tauri::command(async)]
fn write_gainmap_uhdr_from_map(request: tauri::ipc::Request<'_>) -> Result<Option<String>, String> {
    use base64::Engine;
    let hdr = |k: &str| -> Result<String, String> {
        let v = request
            .headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| format!("missing {k} header"))?;
        let b = base64::engine::general_purpose::STANDARD
            .decode(v)
            .map_err(|e| format!("decode {k}: {e}"))?;
        String::from_utf8(b).map_err(|e| format!("{k} not utf8: {e}"))
    };
    let name = hdr("x-filename")?;
    let safe_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("empty filename")?;
    let dir = export_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create '{}': {e}", dir.display()))?;
    let dest_path = unique_dest(&dir, safe_name);
    let dest = dest_path.to_string_lossy().to_string();
    let quality: f64 = request
        .headers()
        .get("x-quality")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.92);
    let max_stops: f64 = request
        .headers()
        .get("x-max-stops")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(2.0);
    let body = match request.body() {
        tauri::ipc::InvokeBody::Raw(b) => b,
        _ => return Err("expected raw request body (headroom PNG + graded PNG)".into()),
    };
    if body.len() < 4 {
        return Err("request body too short for the length prefix".into());
    }
    let hr_len = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    if body.len() < 4 + hr_len {
        return Err("request body shorter than its own declared headroom-PNG length".into());
    }
    let headroom_png = &body[4..4 + hr_len];
    let graded_png = &body[4 + hr_len..];
    let wrote =
        gainmap_uhdr::write_gainmap_uhdr_from_map(headroom_png, graded_png, &dest, quality, max_stops)?;
    Ok(if wrote { Some(dest) } else { None })
}

// Reports whether a file carries HDR headroom, so the UI can offer the HDR option only when it
// would actually do something.
#[cfg(target_os = "macos")]
#[tauri::command(async)]
fn source_has_hdr(path: String) -> Result<bool, String> {
    gainmap::source_has_hdr(&path)
}

#[tauri::command(async)]
fn write_file_bytes(path: String, data_b64: String) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| format!("decode base64: {e}"))?;
    std::fs::write(&path, bytes).map_err(|e| format!("write {path}: {e}"))
}

// "Save to Lightroom" writer: like write_file_bytes, but first reads the ORIGINAL TIFF still
// sitting at `path` (the Edit-In file we're about to overwrite) and splices its EXIF sub-IFD
// (shutter/aperture/ISO/focal length/lens/DateTimeOriginal — everything Lightroom's Info panel
// shows), GPS, XMP and IPTC into the rendered TIFF — see tiff_meta.rs. The read MUST happen
// before the write: the command overwrites its own metadata source. A splice failure never
// blocks the save — the rendered bytes are written unmodified, same as before this existed.
#[tauri::command(async)]
fn write_lightroom_tiff(app: tauri::AppHandle, path: String, data_b64: String, gps_policy: Option<String>) -> Result<(), String> {
    use base64::Engine;
    let rendered = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| format!("decode base64: {e}"))?;
    write_lightroom_tiff_impl(app, path, rendered, gps_policy.as_deref())
}

// Raw-body twin of write_lightroom_tiff — same splice logic, but the render arrives as the
// IPC request's raw binary body (path carried in a header) instead of a base64 JSON string.
// The base64 path makes THREE full copies of a large TIFF in flight at once (the JS string
// built by _u8b64, the base64 std::string, and Tauri's own JSON-escaped copy of that string
// crossing the IPC boundary) — for a full-res 16-bit TIFF (100s of MB) that's enough to OOM
// on export. tauri::ipc::Request hands the bytes straight through with no re-encoding.
#[tauri::command(async)]
fn write_lightroom_tiff_raw(app: tauri::AppHandle, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let path = request
        .headers()
        .get("x-path")
        .and_then(|v| v.to_str().ok())
        .ok_or("missing x-path header")?
        .to_string();
    let gps_policy = request.headers().get("x-gps-policy").and_then(|v| v.to_str().ok());
    let rendered = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes.clone(),
        _ => return Err("expected raw request body".into()),
    };
    write_lightroom_tiff_impl(app, path, rendered, gps_policy)
}

fn write_lightroom_tiff_impl(app: tauri::AppHandle, path: String, rendered: Vec<u8>, gps_policy: Option<&str>) -> Result<(), String> {
    // Splice outcome goes to the app's OWN log panel via an event (same pattern as
    // gphotos-download-diag) — the packaged .app has no terminal, so eprintln! alone made the
    // silent-skip bug (UTIF's big-endian output being rejected) invisible for a whole day.
    let mut diag;
    let out = match std::fs::read(&path) {
        Ok(source) => match tiff_meta::splice_metadata(&rendered, &source, if gps_policy == Some("remove") {
            tiff_meta::GpsExportPolicy::Remove
        } else {
            tiff_meta::GpsExportPolicy::Preserve
        }) {
            Some(spliced) => {
                diag = format!(
                    "metadata spliced from original ({} -> {} bytes)",
                    rendered.len(),
                    spliced.len()
                );
                spliced
            }
            None => {
                diag = "NO metadata spliced (source carried none, or parse failed) — wrote render as-is".into();
                rendered
            }
        },
        Err(e) => {
            diag = format!("could not read original for metadata ({e}) — wrote render as-is");
            rendered
        }
    };
    if let Err(e) = std::fs::write(&path, &out) {
        return Err(format!("write {path}: {e}"));
    }
    diag = format!("[lightroom save] {diag}");
    eprintln!("{diag}");
    let _ = app.emit("lr-save-diag", &diag);
    Ok(())
}

#[derive(serde::Serialize)]
struct HttpNativeResult {
    status: u16,
    body: String,
}

// Generic native HTTP for the Lightroom cloud integration — Adobe's IMS token endpoint and
// lr.adobe.io don't answer CORS preflights for the tauri:// origin, so WKWebView fetch() dies
// with its generic "Load failed" (the exact same failure mode download_url_native fixes for
// the Google Photos CDN). Non-2xx statuses are returned as data (status + body), NOT as an
// Err — the JS callers need Adobe's JSON error bodies (error_description etc.) to drive their
// own retry/secret-prompt logic; only a genuine transport failure errors.
#[tauri::command(async)]
fn http_native(
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
) -> Result<HttpNativeResult, String> {
    if !url.starts_with("https://") {
        return Err("refusing a non-https URL".into());
    }
    let mut req = ureq::request(&method, &url);
    for (k, v) in &headers {
        req = req.set(k, v);
    }
    let resp = match body {
        Some(b) => req.send_string(&b),
        None => req.call(),
    };
    match resp {
        Ok(r) => {
            let status = r.status();
            let body = r.into_string().map_err(|e| format!("read body: {e}"))?;
            Ok(HttpNativeResult { status, body })
        }
        Err(ureq::Error::Status(status, r)) => {
            let body = r.into_string().unwrap_or_default();
            Ok(HttpNativeResult { status, body })
        }
        Err(e) => Err(format!("network: {e}")),
    }
}

// File(s) handed to us at launch (Lightroom's "Edit In" — which can hand off several selected
// photos at once, Finder's "Open With", or `open -a Chromasmith file.tif` from a terminal) —
// see RunEvent::Opened in main() below, which is the real macOS Launch-Services path all three
// of those go through, plus the args() fallback in .setup() for direct CLI launches. A Vec (not
// a single Option<String>) so a multi-file Lightroom handoff isn't collapsed to just the last
// path. Stashed here instead of emitted as a bare event because RunEvent::Opened can fire on a
// cold start BEFORE the webview's JS has finished loading and registered a listener — an
// emitted event with no listener yet is just lost. library-ui.js pulls this once at its own
// startup instead, so timing can't drop it either way.
struct PendingOpen(Mutex<Vec<String>>);

#[tauri::command]
fn take_pending_open_path(state: tauri::State<PendingOpen>) -> Vec<String> {
    std::mem::take(&mut *state.0.lock().unwrap())
}

// Adobe Lightroom OAuth callback — Adobe's "Native App" credential type (see chromasmith-22.html's
// lrAuthNative) redirects to a registered custom URL scheme (adobe+<id>://...), NOT an HTTP
// loopback like Google's "Desktop app" client type. macOS routes a custom-scheme open through the
// SAME Launch-Services mechanism as a file open — see RunEvent::Opened below, which now branches
// on url.scheme() to tell the two apart. Same PendingX-mutex-plus-live-event pattern as
// PendingOpen above, for the same reason (a cold-launch race is unlikely for an interactive
// sign-in flow the user just triggered, but costs nothing to guard against anyway).
struct PendingOAuth(Mutex<Option<String>>);

#[tauri::command]
fn take_pending_oauth_callback(state: tauri::State<PendingOAuth>) -> Option<String> {
    state.0.lock().unwrap().take()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
/// Registered custom URL scheme for Adobe's OAuth redirect (tauri.conf.json's
/// plugins.deep-link.desktop.schemes) — a real constant, not just an inline literal, because the
/// Windows/Linux single-instance argv path (below) has to recognize it explicitly rather than the
/// macOS RunEvent::Opened handler's "not a file:// URL, so it must be this" fallback: argv can
/// contain arbitrary junk (including the executable's own path, which happens to parse as a URL
/// with scheme "c" on Windows — a real, documented single-instance-plugin pitfall), so a loose
/// else-branch there would be wrong in a way Launch-Services-delivered URLs never are.
const ADOBE_OAUTH_SCHEME_PREFIX: &str = "adobe+5e575447f1fc4a4228c93a157e8422d9f310dd31:";

/// Populates PendingOpen and emits `open-file-path`, exactly like the macOS RunEvent::Opened
/// handler's file-url branch — shared so Windows/Linux's single-instance argv path (below) and
/// macOS's Launch-Services path produce identical frontend-facing behavior from two different OS
/// mechanisms. See PendingOpen's own doc comment for why this stashes state rather than only
/// emitting (a cold-launch race with the frontend's listener).
fn dispatch_open_files(app_handle: &tauri::AppHandle, file_paths: Vec<String>) {
    if file_paths.is_empty() {
        return;
    }
    *app_handle.state::<PendingOpen>().0.lock().unwrap() = file_paths.clone();
    let _ = app_handle.emit("open-file-path", file_paths);
}

/// Populates PendingOAuth and emits `adobe-oauth-callback` — the OAuth-URL counterpart to
/// `dispatch_open_files` above, same sharing rationale.
fn dispatch_oauth_url(app_handle: &tauri::AppHandle, url: String) {
    *app_handle.state::<PendingOAuth>().0.lock().unwrap() = Some(url.clone());
    let _ = app_handle.emit("adobe-oauth-callback", url);
}

/// Registers `tauri-plugin-single-instance` — Windows/Linux's RunEvent::Opened equivalent
/// (docs/windows-port.md G4): without it, a second `chromasmith.exe` launch (double-clicking
/// another file, or an Adobe OAuth redirect hitting the registered custom scheme while the app is
/// already running) starts a genuinely separate process instead of an event the first one can
/// react to. Two mutually-exclusive `#[cfg]` bodies rather than one function with an inline
/// `#[cfg]` on a `.plugin(...)` call — Rust's `#[cfg]` can't attach to a single method call
/// inside a longer chained expression, only to a real item or statement, and the crate this calls
/// into isn't even a dependency on macOS (`[target.'cfg(not(target_os = "macos"))'.dependencies]`
/// in Cargo.toml), so the reference has to not exist in that build at all, not just be skipped at
/// runtime. Registered FIRST (before this fn's caller adds any other plugin), per
/// tauri-plugin-single-instance's own docs, so it can veto every later plugin's setup in the
/// second (about-to-exit) process.
#[cfg(not(target_os = "macos"))]
fn with_single_instance_plugin(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    // The `deep-link` Cargo feature makes this hand off to tauri-plugin-deep-link's own event
    // before this callback runs, for any argv element deep-link recognizes as one of its
    // registered schemes.
    builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        // argv[0] is the exe path itself, never a file to open or a URL — skip it. Matching is
        // deliberately explicit (an existing file, or exactly the registered Adobe scheme prefix)
        // rather than a loose "else" fallback: unlike macOS's Launch-Services-delivered URLs, raw
        // argv can contain anything, including — a real, documented single-instance-plugin
        // pitfall — the executable's own path, which happens to parse as a URL with scheme "c"
        // on Windows.
        let mut file_paths: Vec<String> = Vec::new();
        for arg in argv.into_iter().skip(1) {
            if arg.starts_with(ADOBE_OAUTH_SCHEME_PREFIX) {
                dispatch_oauth_url(app, arg);
            } else if Path::new(&arg).is_file() {
                file_paths.push(arg);
            }
        }
        dispatch_open_files(app, file_paths);
        // Bring the already-running window to the front — otherwise the user's double-click (or
        // OAuth redirect) silently does nothing visible in the running instance at all.
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }))
}

/// macOS gets the same information through `RunEvent::Opened` (Launch Services) instead — see
/// this file's `RunEvent::Opened` match arm — so there's nothing to register here.
#[cfg(target_os = "macos")]
fn with_single_instance_plugin(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

fn gphotos_downloads_path() -> Result<PathBuf, String> {
    Ok(crate::platform::documents_dir()?.join("Google Photos Download"))
}

// Resolves (and creates) the local Google Photos cache folder so the Library's pinned
// "Google Photos Download" tree entry has a real path to open, even before any import has
// run yet this session.
#[tauri::command(async)]
fn gphotos_downloads_dir() -> Result<String, String> {
    let dir = gphotos_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create download dir: {e}"))?;
    Ok(dir.to_string_lossy().into_owned())
}

/// Sniffs the first bytes for a REAL image container, the same magic-byte check
/// chromasmith-22.html's sniffRealImageKind() does client-side — used here so a RAW-named file
/// that Google Photos actually only had a JPEG copy of (common for RAW+JPEG pairs and iPhone
/// ProRAW) gets a truthful extension in the saved-to-disk cache, instead of silently sitting on
/// disk as "IMG_1234.DNG" while actually being JPEG bytes (misleading in Finder/the Library's
/// type filter forever after).
fn sniff_real_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some("png")
    } else {
        None
    }
}

#[derive(serde::Serialize)]
struct GpSaveResult {
    path: String,
    bytes: u64,
    renamed: bool, // true if the RAW-looking filename actually held JPEG/PNG bytes
}

// Caches every Google Photos import to ~/Documents/Google Photos Download/ so re-opening a
// previously-imported photo (e.g. clicking it again in the Library) reads from disk instead
// of re-downloading from Google. The Library pins this folder at the top of its tree for
// quick access (see library-ui.js's pinned-row code).
//
// PREVIOUSLY this silently no-op'd on a same-name collision (`if !dest.exists()`) and swallowed
// every error into a bare console.error on the JS side — so a permissions failure, a full disk,
// or a stale same-named file from a past import all looked identical to "it worked" from the
// user's perspective, which is exactly why "files never appear in the folder" survived multiple
// past fixes: nothing made a failure OBSERVABLE. Now: (1) a name collision gets a de-duped
// "name (2).ext" instead of being dropped, (2) every Err propagates back to JS with a real
// message instead of being discarded, (3) the actual written path + byte count come back so the
// caller can log a concrete confirmation line per file instead of hoping.
//
// base64, not a raw-body+header invoke: this command is a low-frequency background write (a
// handful of calls per Google Photos import session, not a hot decode path), so the ~33% size
// overhead is worth it for a guaranteed-correct argument shape.
#[tauri::command(async)]
fn save_to_gphotos_downloads(filename: String, data_b64: String) -> Result<GpSaveResult, String> {
    save_to_download_dir(gphotos_downloads_path()?, filename, data_b64)
}

// Same disk-cache pattern for Lightroom cloud imports: every import lands in
// ~/Documents/Lightroom Download/ so re-opening reads from disk (thumbnails, sidecar ratings
// and the decode cache all work on it like any local photo) instead of re-downloading.
fn lr_downloads_path() -> Result<PathBuf, String> {
    Ok(crate::platform::documents_dir()?.join("Lightroom Download"))
}

#[tauri::command(async)]
fn lr_downloads_dir() -> Result<String, String> {
    let dir = lr_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create download dir: {e}"))?;
    Ok(dir.to_string_lossy().into_owned())
}

#[tauri::command(async)]
fn save_to_lr_downloads(filename: String, data_b64: String) -> Result<GpSaveResult, String> {
    save_to_download_dir(lr_downloads_path()?, filename, data_b64)
}

fn save_to_download_dir(dir: PathBuf, filename: String, data_b64: String) -> Result<GpSaveResult, String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| format!("bad base64 payload: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create download dir '{}': {e}", dir.display()))?;
    // Strip any path separators from the filename Google handed back — it's untrusted input.
    let safe_name = Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("gphotos_import");
    let src_path = Path::new(safe_name);
    let src_ext = src_path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut renamed = false;
    let final_name = if crate::formats::is_raw_ext(&src_ext) {
        if let Some(real_ext) = sniff_real_ext(&bytes) {
            renamed = true;
            let stem = src_path.file_stem().and_then(|s| s.to_str()).unwrap_or("gphotos_import");
            format!("{stem}.{real_ext}")
        } else {
            safe_name.to_string()
        }
    } else {
        safe_name.to_string()
    };
    let base = Path::new(&final_name);
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("gphotos_import").to_string();
    let ext = base.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
    let mut dest = dir.join(&final_name);
    let mut n = 2;
    // De-dupe by name+size: an identical re-import (same photo, same bytes) reuses the existing
    // file rather than piling up "(2)", "(3)"... copies of the same download every re-run.
    while dest.exists() {
        if std::fs::metadata(&dest).map(|m| m.len()).ok() == Some(bytes.len() as u64) {
            return Ok(GpSaveResult { path: dest.to_string_lossy().into_owned(), bytes: bytes.len() as u64, renamed });
        }
        let name = if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") };
        dest = dir.join(name);
        n += 1;
    }
    std::fs::write(&dest, &bytes).map_err(|e| format!("write {}: {e}", dest.display()))?;
    Ok(GpSaveResult { path: dest.to_string_lossy().into_owned(), bytes: bytes.len() as u64, renamed })
}

// ── Normal photo export ───────────────────────────────────────────────────────────────────
// The desktop shell had NO native save path for ordinary exports: saveFiles() in
// chromasmith-22.html fell through to a burst of browser <a download> clicks staggered 300ms
// apart. After a multi-minute full-res batch render the click's user activation is long gone,
// so WKWebView drops the later downloads as unattended — a user exporting 11 photos got 4
// files and a "Exported 11 photos ✓" toast, because anchorDownload can neither fail nor
// report. Every export now goes through this command instead: one file per invoke, a real
// Result per file, and the actual written path handed back so JS can log a concrete line.
fn export_downloads_path() -> Result<PathBuf, String> {
    if let Some(d) = EXPORT_DIR_OVERRIDE.lock().unwrap().clone() {
        if d.is_dir() {
            return Ok(d);
        }
    }
    crate::platform::downloads_dir()
}

// User-chosen export folder (Export panel "Save to"). None = the platform downloads folder. A
// stale path (folder deleted/unplugged drive) silently falls back to Downloads rather than
// failing the export.
static EXPORT_DIR_OVERRIDE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Sets (or, with an empty string, clears) the export folder. Returns the folder now in effect.
#[tauri::command(async)]
fn set_export_dir(path: String) -> Result<String, String> {
    let p = path.trim();
    if p.is_empty() {
        *EXPORT_DIR_OVERRIDE.lock().unwrap() = None;
    } else {
        let pb = PathBuf::from(p);
        if !pb.is_dir() {
            return Err(format!("'{p}' is not a folder"));
        }
        *EXPORT_DIR_OVERRIDE.lock().unwrap() = Some(pb);
    }
    export_downloads_path().map(|d| d.to_string_lossy().into_owned())
}

// Next free "name (2).ext" / "name (3).ext" in `dir`. Deliberately NOT shared with
// save_to_download_dir above: that one treats a same-name+same-size file as an already-cached
// re-import and skips the write, which is right for a Google Photos re-download and WRONG for
// an export (it would silently drop a file the user just asked for).
fn unique_dest(dir: &Path, name: &str) -> PathBuf {
    let base = Path::new(name);
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("export").to_string();
    let ext = base.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
    let mut dest = dir.join(name);
    let mut n = 2;
    while dest.exists() {
        let alt = if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") };
        dest = dir.join(alt);
        n += 1;
    }
    dest
}

/// `unique_dest` for the sibling modules — ingest.rs needs the identical collision-avoidance the
/// export path uses (two cards routinely both hold a DSC_0001.JPG).
pub(crate) fn unique_dest_pub(dir: &Path, name: &str) -> PathBuf {
    unique_dest(dir, name)
}

// Raw-body writer: the render arrives as the IPC request's binary body with the filename in a
// header, so a full-res export isn't tripled in memory the
// way the base64 path is (the same triple-copy that OOMed Lightroom TIFF saves — see
// write_lightroom_tiff_raw's comment). The header carries the name BASE64-encoded because HTTP
// headers are ASCII-only and export filenames routinely are not.
/// Batch/still export JPEG encode off the WebView's main thread (WebKit's canvas.toBlob took
/// 2-3 s per 26MP photo there, blocking the UI). Raw RGBA body + x-width/x-height/x-quality headers;
/// returns the JPEG bytes. The header layout copies what WebKit's encoder writes so the exported
/// file's metadata is unchanged: JFIF 1.01 APP0 (density is patched by JS injectDPI as before), an
/// Exif APP1 with ColorSpace=sRGB + pixel dimensions, and the empty-IPTC Photoshop APP13. 4:4:4
/// sampling, standard Huffman tables, libjpeg quality scaling (100 = all-ones quantisation).
#[tauri::command(async)]
fn encode_jpeg_rgba(request: tauri::ipc::Request<'_>) -> Result<tauri::ipc::Response, String> {
    let hdr = |k: &str| request.headers().get(k).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u32>().ok());
    let (w, h) = (hdr("x-width").ok_or("missing x-width")?, hdr("x-height").ok_or("missing x-height")?);
    let quality = hdr("x-quality").unwrap_or(92).clamp(1, 100) as u8;
    let rgba = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes,
        _ => return Err("expected raw request body".into()),
    };
    let t = std::time::Instant::now();
    let out = encode_jpeg_rgba_bytes(rgba, w, h, quality)?;
    log::info!("EXPORT_DIAG native_encode {w}x{h} q{quality} encode_ms={} in_mb={} out_mb={}", t.elapsed().as_millis(), rgba.len() / 1_000_000, out.len() / 1_000_000);
    Ok(tauri::ipc::Response::new(out))
}

/// Native JPEG export encode is opt-in (CS_NATIVE_JPEG=1 at launch, e.g. `open -n --env
/// CS_NATIVE_JPEG=1 Chromasmith.app`): measured end to end in the real app it was slower than
/// WebKit's toBlob (2.3-4.1 s vs 2.1-2.9 s per 26MP photo) once the canvas read and the IPC
/// round trip are counted, so toBlob stays the default until that changes.
#[tauri::command]
fn native_jpeg_flag() -> bool {
    std::env::var("CS_NATIVE_JPEG").as_deref() == Ok("1")
}

fn encode_jpeg_rgba_bytes(rgba: &[u8], w: u32, h: u32, quality: u8) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || w > 65535 || h > 65535 { return Err(format!("bad size {w}x{h}")); }
    if rgba.len() != (w as usize) * (h as usize) * 4 { return Err(format!("expected {} RGBA bytes, got {}", (w as usize) * (h as usize) * 4, rgba.len())); }
    let mut out = Vec::with_capacity(rgba.len() / 2);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, quality);
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::F_1_1);
    // Exif (big-endian): IFD0 { ExifIFD pointer } -> ExifIFD { ColorSpace=1, PixelX, PixelY }.
    let mut exif: Vec<u8> = b"Exif\0\0MM\0\x2a\0\0\0\x08".to_vec();
    exif.extend_from_slice(&[0x00, 0x01, 0x87, 0x69, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x1a, 0x00, 0x00, 0x00, 0x00]);
    exif.extend_from_slice(&[0x00, 0x03, 0xa0, 0x01, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00]);
    exif.extend_from_slice(&[0xa0, 0x02, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01]); exif.extend_from_slice(&w.to_be_bytes());
    exif.extend_from_slice(&[0xa0, 0x03, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01]); exif.extend_from_slice(&h.to_be_bytes());
    exif.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    enc.add_app_segment(1, exif).map_err(|e| e.to_string())?;
    let mut ps: Vec<u8> = b"Photoshop 3.0\0".to_vec();
    ps.extend_from_slice(b"8BIM\x04\x04\0\0\0\0\0\0");
    ps.extend_from_slice(b"8BIM\x04\x25\0\0\0\0\0\x10");
    ps.extend_from_slice(&[0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec, 0xf8, 0x42, 0x7e]); // md5("") = empty IPTC
    enc.add_app_segment(13, ps).map_err(|e| e.to_string())?;
    enc.encode(rgba, w as u16, h as u16, jpeg_encoder::ColorType::Rgba).map_err(|e| e.to_string())?;
    // jpeg-encoder writes JFIF 1.02; WebKit's files say 1.01 (SOI, FFE0, len, "JFIF\0", major, minor).
    if out.len() > 12 && &out[6..11] == b"JFIF\0" { out[12] = 0x01; }
    Ok(out)
}

#[cfg(test)]
mod encode_jpeg_tests {
    #[test]
    fn writes_webkit_shaped_headers_and_decodes() {
        let (w, h) = (16u32, 8u32);
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i * 3) as u8, (i * 5) as u8, 200, 255]).collect();
        let jpg = super::encode_jpeg_rgba_bytes(&rgba, w, h, 100).unwrap();
        assert_eq!(&jpg[0..4], &[0xFF, 0xD8, 0xFF, 0xE0]);
        assert_eq!(&jpg[6..13], b"JFIF\0\x01\x01");
        let s = String::from_utf8_lossy(&jpg[..300]);
        assert!(s.contains("Exif") && s.contains("Photoshop 3.0"));
        let img = image::load_from_memory_with_format(&jpg, image::ImageFormat::Jpeg).unwrap().to_rgb8();
        assert_eq!((img.width(), img.height()), (w, h));
        for (i, p) in img.pixels().enumerate() { for c in 0..3 { let d = (p[c] as i32 - rgba[i * 4 + c] as i32).abs(); assert!(d <= 3, "pixel {i} ch {c} off by {d}"); } }
        assert!(super::encode_jpeg_rgba_bytes(&rgba[..10], w, h, 90).is_err());
    }
    /// CS_ENC_IN=<jpeg> CS_ENC_OUT=<jpeg> cargo test --release encode_jpeg_tests -- --ignored:
    /// re-encode a real export's pixels for an exiftool/pixel comparison against WebKit's file.
    #[test]
    #[ignore]
    fn reencode_real_export() {
        let (Ok(i), Ok(o)) = (std::env::var("CS_ENC_IN"), std::env::var("CS_ENC_OUT")) else { return };
        let img = image::open(&i).unwrap().to_rgba8();
        let t = std::time::Instant::now();
        let jpg = super::encode_jpeg_rgba_bytes(img.as_raw(), img.width(), img.height(), 100).unwrap();
        eprintln!("encoded {}x{} in {} ms -> {} bytes", img.width(), img.height(), t.elapsed().as_millis(), jpg.len());
        std::fs::write(o, jpg).unwrap();
    }
}

#[tauri::command(async)]
fn save_export_file_raw(request: tauri::ipc::Request<'_>) -> Result<GpSaveResult, String> {
    use base64::Engine;
    let name_b64 = request
        .headers()
        .get("x-filename")
        .and_then(|v| v.to_str().ok())
        .ok_or("missing x-filename header")?;
    let name_bytes = base64::engine::general_purpose::STANDARD
        .decode(name_b64)
        .map_err(|e| format!("decode x-filename: {e}"))?;
    let name = String::from_utf8(name_bytes).map_err(|e| format!("x-filename not utf8: {e}"))?;
    let bytes = match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => bytes,
        _ => return Err("expected raw request body".into()),
    };
    // Strip any path separators — never let a filename escape the downloads folder.
    let safe_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("empty filename")?;
    let dir = export_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create '{}': {e}", dir.display()))?;
    // CHR-201/202 collision policy from the Export panel: "suffix" (default: name (2).ext),
    // "skip" (leave the existing file; reported as bytes == 0) or "overwrite".
    let policy = request.headers().get("x-collision").and_then(|v| v.to_str().ok()).unwrap_or("suffix");
    save_export_bytes(&dir, safe_name, bytes, policy)
}

// Keep the actual disk-write policy independently testable without a running WebView.
fn save_export_bytes(dir: &Path, safe_name: &str, bytes: &[u8], policy: &str) -> Result<GpSaveResult, String> {
    let direct = dir.join(safe_name);
    if policy == "skip" && direct.exists() {
        return Ok(GpSaveResult { path: direct.to_string_lossy().into_owned(), bytes: 0, renamed: false });
    }
    let dest = if policy == "overwrite" { direct } else { unique_dest(&dir, safe_name) };
    std::fs::write(&dest, bytes).map_err(|e| format!("write {}: {e}", dest.display()))?;
    Ok(GpSaveResult { path: dest.to_string_lossy().into_owned(), bytes: bytes.len() as u64, renamed: false })
}

// ── Streaming save for large video exports (V3 — see CLAUDE.md §12 / the video plan's B5) ──
// mediabunny's mp4-muxer patches box sizes by SEEKING BACKWARD after writing forward-only data
// (the moov/mdat size fields aren't known until encoding finishes), so `pos` on every write is
// MANDATORY, not append-only — treating it as append-only silently produces a corrupt MP4.
// One open std::fs::File per in-flight export, keyed by a caller-supplied token, so multiple
// concurrent commands (open this session, write many times, close once) can address the same
// handle without holding a lock across the whole export. `.part` + rename-on-commit means a
// cancelled or crashed export never leaves a half-written file that LOOKS like a finished one.
struct StreamHandle {
    file: std::fs::File,
    part_path: PathBuf,
    final_name: String,
}
static STREAMS: Mutex<Option<HashMap<String, StreamHandle>>> = Mutex::new(None);
static STREAM_TOKEN_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[tauri::command(async)]
fn stream_open(filename: String) -> Result<serde_json::Value, String> {
    let safe_name = Path::new(&filename)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("empty filename")?
        .to_string();
    let dir = export_downloads_path()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create '{}': {e}", dir.display()))?;
    // The .part name is its own unique_dest lookup (independent of the FINAL name's, which is
    // resolved at close time) — two concurrent exports of the same source filename must not
    // collide on the .part file while both are still in flight.
    let part_dest = unique_dest(&dir, &format!("{safe_name}.part"));
    let file = std::fs::File::create(&part_dest)
        .map_err(|e| format!("create '{}': {e}", part_dest.display()))?;
    let n = STREAM_TOKEN_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let token = format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0),
        n
    );
    let mut guard = STREAMS.lock().map_err(|_| "stream lock poisoned".to_string())?;
    guard.get_or_insert_with(HashMap::new).insert(
        token.clone(),
        StreamHandle { file, part_path: part_dest, final_name: safe_name },
    );
    Ok(serde_json::json!({ "handle": token }))
}

// Seeks to `pos` then writes `data` — pulled out of stream_write so it's testable on a plain
// std::fs::File without needing a real tauri::ipc::Request. `pos` is REQUIRED, never an append:
// mediabunny's mp4-muxer seeks BACKWARD to patch box sizes once the final sizes are known, so
// treating writes as append-only would silently corrupt the MP4 the moment that happens.
fn stream_write_at(file: &mut std::fs::File, pos: u64, data: &[u8]) -> Result<(), String> {
    use std::io::{Seek, SeekFrom, Write};
    file.seek(SeekFrom::Start(pos)).map_err(|e| format!("seek: {e}"))?;
    file.write_all(data).map_err(|e| format!("write: {e}"))?;
    Ok(())
}

// Framed body: [u32 jsonLen][json {handle,pos}][raw chunk bytes]. `pos` is REQUIRED (see
// stream_write_at's comment) — every write seeks there first, even ones that happen to be
// sequential.
#[tauri::command(async)]
fn stream_write(request: tauri::ipc::Request) -> Result<(), String> {
    let (json, payload) = parse_framed(request.body())?;
    let handle = json["handle"].as_str().ok_or("missing handle")?;
    let pos = json["pos"].as_u64().ok_or("missing pos")?;
    let mut guard = STREAMS.lock().map_err(|_| "stream lock poisoned".to_string())?;
    let map = guard.as_mut().ok_or("no open streams")?;
    let h = map.get_mut(handle).ok_or("unknown stream handle")?;
    stream_write_at(&mut h.file, pos, payload)
        .map_err(|e| format!("{} on {}", e, h.part_path.display()))?;
    Ok(())
}

// Pure rename-or-delete logic, pulled out of stream_close so it's testable against a temp dir
// instead of the real Downloads folder (stream_close itself always operates on a real
// StreamHandle's part_path, which lives under export_downloads_path()).
fn stream_close_at(part_path: &Path, final_name: &str, commit: bool) -> Result<GpSaveResult, String> {
    if !commit {
        let _ = std::fs::remove_file(part_path); // best-effort — a cancel shouldn't itself fail loudly
        return Ok(GpSaveResult { path: String::new(), bytes: 0, renamed: false });
    }
    let bytes = std::fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
    let dir = part_path.parent().ok_or("part file has no parent dir")?;
    let dest = unique_dest(dir, final_name);
    std::fs::rename(part_path, &dest)
        .map_err(|e| format!("rename {} -> {}: {e}", part_path.display(), dest.display()))?;
    Ok(GpSaveResult { path: dest.to_string_lossy().into_owned(), bytes, renamed: false })
}

#[tauri::command(async)]
fn stream_close(handle: String, commit: bool) -> Result<GpSaveResult, String> {
    use std::io::Write;
    let removed = {
        let mut guard = STREAMS.lock().map_err(|_| "stream lock poisoned".to_string())?;
        guard
            .as_mut()
            .and_then(|m| m.remove(&handle))
            .ok_or("unknown stream handle")?
    };
    let StreamHandle { mut file, part_path, final_name } = removed;
    file.flush().map_err(|e| format!("flush {}: {e}", part_path.display()))?;
    drop(file); // release the handle before rename/delete
    stream_close_at(&part_path, &final_name, commit)
}

// ── Google OAuth for the desktop shell: the web build's popup+redirect flow (gpAuth() in
// chromasmith-22.html) assumes the page is served from a real https:// origin, so Google can
// redirect the popup back to it — but this shell serves from a custom "cs://" scheme, which
// Google's OAuth server won't accept as a redirect_uri at all. The standard fix for installed/
// desktop apps (RFC 8252) is a loopback redirect: open the system browser at the Google
// consent screen, bind an ephemeral 127.0.0.1 port as the redirect target, and read the
// authorization code off the one HTTP request Google's redirect makes to it. No client secret
// needed — the JS side does a PKCE code exchange, same as any public/installed OAuth client.
// (This requires a Google OAuth client of type "Desktop app", not "Web application" — the
// existing GP_DEFAULT_CLIENT_ID is a Web client for the GitHub Pages build and won't work here;
// chromasmith-22.html's gpClientId() already refuses to fall back to it under window.__TAURI__.)
#[derive(serde::Serialize)]
struct OAuthResult {
    port: u16,
    query: String,
}

// Google's "Desktop app" OAuth client type uses a plain HTTP loopback redirect (RFC 8252) — an
// ephemeral 127.0.0.1 port this process listens on directly. Adobe's Lightroom integration turned
// out to use a DIFFERENT credential type ("Native App") that redirects to a registered custom URL
// scheme instead (adobe+<id>://...) — see PendingOAuth/RunEvent::Opened below for that flow; it
// doesn't go through this loopback listener at all (an adobe_oauth_loopback command used to live
// here, sharing this same function, before that was discovered).
#[tauri::command]
async fn google_oauth_loopback(auth_url_template: String) -> Result<OAuthResult, String> {
    oauth_loopback_flow(auth_url_template).await
}

async fn oauth_loopback_flow(auth_url_template: String) -> Result<OAuthResult, String> {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("bind loopback port: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    // The JS side builds the template with URLSearchParams, which percent-encodes the braces
    // in the redirect_uri to %7BPORT%7D — a plain "{PORT}" replace never matched, so Google
    // received a literal "http://127.0.0.1:{PORT}/callback" redirect URI and rejected the
    // whole request with "Error 400: invalid_request / doesn't comply with OAuth 2.0 policy".
    // Replace both the raw and percent-encoded forms so either template encoding works.
    let auth_url = auth_url_template
        .replace("{PORT}", &port.to_string())
        .replace("%7BPORT%7D", &port.to_string());
    platform::open_url(&auth_url)?;

    // Watchdog: Google only ever calls the redirect if the user finishes sign-in. If they
    // close the tab instead, accept() below would block forever — after 3 minutes, connect to
    // our own listener with a sentinel path so accept() returns and the command can give up.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(180));
        if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) {
            let _ = s.write_all(b"GET /__cs_timeout HTTP/1.1\r\nHost: x\r\n\r\n");
        }
    });

    tauri::async_runtime::spawn_blocking(move || -> Result<OAuthResult, String> {
        let (mut stream, _) = listener.accept().map_err(|e| format!("accept: {e}"))?;
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let path = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();
        let timed_out = path.contains("__cs_timeout");
        let body = if timed_out {
            "<html><body style=\"font-family:-apple-system,sans-serif;text-align:center;padding:60px\"><h2>Sign-in timed out</h2><p>Close this tab and try again in Chromasmith.</p></body></html>"
        } else {
            "<html><body style=\"font-family:-apple-system,sans-serif;text-align:center;padding:60px\"><h2>Chromasmith connected ✓</h2><p>You can close this tab and return to the app.</p></body></html>"
        };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());
        let _ = stream.flush();
        if timed_out {
            return Err("Sign-in timed out — try again".into());
        }
        Ok(OAuthResult { port, query: path.splitn(2, '?').nth(1).unwrap_or("").to_string() })
    })
    .await
    .map_err(|e| format!("oauth listener thread panicked: {e}"))?
}

#[cfg(target_os = "windows")]
fn with_log_plugin(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    // tauri-plugin-log initializes its platform log directory even when only stdout/webview
    // targets are requested. On Windows that can fail with ERROR_ACCESS_DENIED for an installed
    // per-user app, preventing the entire Tauri app from launching. Windows still has stdout and
    // WebView console diagnostics; file logging is enabled on macOS below.
    builder
}

#[cfg(not(target_os = "windows"))]
fn with_log_plugin(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.plugin(
        // clear_targets(): Builder::new() already carries Stdout + LogDir{file_name: None}
        // ("Chromasmith.log"), and .target() ADDS — on a case-insensitive disk that default and
        // the "chromasmith" LogDir below are the SAME file, so every line was written twice.
        tauri_plugin_log::Builder::new()
            .clear_targets()
            .target(tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout))
            .target(tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                file_name: Some("chromasmith".into()),
            }))
            .target(tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Webview))
            .level(log::LevelFilter::Info)
            .level_for("rawler", log::LevelFilter::Error)
            // The plugin default (40 KB, keep one) rotated away a batch export's EXPORT_DIAG
            // lines and every crash's lead-up within minutes. 5 MB, current + 2 rotated files.
            .max_file_size(5_000_000)
            .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(2))
            .build(),
    )
}

// ── App entry point: builder, plugins, setup hook, command registration ──────────
fn main() {
    // First statement in main() on purpose — catches panics as early as possible.
    // See diag.rs: there was no panic::set_hook anywhere in this codebase before.
    diag::install_panic_hook();

    // Printed unconditionally, BEFORE anything else, straight to the terminal `npm run dev`
    // (or `cargo run`) runs in — no JS round-trip needed, so it's visible even if the webview
    // never loads. Compare against native_build_tag()'s value: if they differ (or this line
    // never appears), the running process is NOT the one src-tauri/src was last edited for —
    // a full quit + relaunch (real recompile) is needed before any native-side fix applies.
    eprintln!("=== Chromasmith native build: {} ===", native_build_tag());
    // Cap rayon's GLOBAL thread pool — every `.par_iter()` in this codebase (metadata_run,
    // phash_batch, thumbnail/poster generation, RAW demosaic, DBSCAN clustering, ...) shares one
    // pool by default, sized to the CPU count. With several of those phases able to run
    // concurrently against a large library, they collectively saturate every core at once —
    // confirmed on a real 719GB/57k-photo run: `top` showed chromasmith at up to 324% CPU across
    // 29 threads on an 8-core machine, load average 7.56 (essentially every core busy), and a
    // live stack sample (`sample <pid> 3`) caught the MAIN THREAD blocked on a single
    // `pthread_cond_wait` for the entire 3-second window — inside the app's own `cs://` asset
    // handler (a plain local-disk `std::fs::read`, touching no catalog state), starved of
    // scheduling purely because every core was pegged by this process's own background work.
    // That is macOS's "app not responding" state, not a deadlock or a bug in any one phase — the
    // work itself was correct, there was just no reserved headroom for the interactive UI thread.
    // Leaving 2 cores free (never fewer than 2 total, so a 2-core machine still gets real
    // parallelism) is deliberately generous rather than tuned to the edge, since getting this
    // wrong in the other direction (over-throttling) would erase some of this session's own
    // speed-ups; revisit with real measurements if background passes end up feeling slow.
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let default_workers = (cores.saturating_sub(2)).max(2);
    // Diagnostics can temporarily widen the pool for a controlled RAW-stage A/B. Keep the
    // production default conservative so a large-folder scan cannot starve the WebView.
    let workers = std::env::var("CS_RAYON_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n >= 2)
        .unwrap_or(default_workers);
    // QoS (see bgwork.rs) is layered ON TOP of the count cap below, not instead of it — a
    // thread-count cap only bounds concurrency, it can't stop a background thread from being
    // scheduled ahead of the UI thread when both happen to be runnable at once. Marking every
    // rayon worker `.utility` QoS as it starts means the OS scheduler itself prefers the UI
    // thread under contention, the same mechanism Photos.app/Lightroom-class apps rely on for
    // background indexing — researched before adding another thread-count tweak on top of the
    // ones already here, since repeatedly tightening counts alone was treating the symptom.
    if let Err(e) = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .start_handler(|_| bgwork::mark_current_thread_background())
        .build_global()
    {
        eprintln!("rayon: could not cap the global pool at {workers} threads ({e}) — proceeding with rayon's own default sizing");
    }

    // Hidden headless CLI mode: the SAME compiled binary, re-invoked as a child process by
    // catalog.rs's run_ai_worker to run one AI-stack phase (face detect/embed, pet detect, CLIP
    // embed) in a separate OS process — see CatalogState::ai_worker's doc comment for why (short
    // version: it stops an unscoped scan from holding the main app's single writer-connection
    // Mutex for the scan's entire multi-minute duration, which blocks every OTHER catalog write,
    // and a separate process gets scheduled independently of the UI thread by the OS).
    //
    // ⚠️ Checked AFTER the rayon cap+QoS setup above, not before — an earlier version of this
    // dispatch ran first and `std::process::exit`ed before that setup ever ran, which meant every
    // worker process was silently running its OWN `.par_iter()` calls (faces_run, pets_run,
    // embed_run, clip_embed_run all use rayon internally) at rayon's UNCAPPED, UN-QoS'd default —
    // exactly the oversubscription this whole mechanism exists to prevent, just moved into the
    // child process instead of fixed. Never touches Tauri/webview state either way — this path
    // exits before any of that is constructed below.
    let args: Vec<String> = std::env::args().collect();
    let worker_flag = args.get(1).map(String::as_str);
    type WorkerFn = fn(&std::path::Path, Option<&[i64]>) -> i32;
    let worker_fn: Option<WorkerFn> = match worker_flag {
        Some("--face-scan-worker") => Some(catalog::run_face_scan_worker),
        Some("--pets-scan-worker") => Some(catalog::run_pets_scan_worker),
        Some("--embed-faces-worker") => Some(catalog::run_embed_faces_worker),
        Some("--clip-embed-worker") => Some(catalog::run_clip_embed_worker),
        _ => None
    };
    if let Some(worker_fn) = worker_fn {
        let Some(db_path) = args.get(2) else {
            eprintln!("{} requires a catalog.db path argument", worker_flag.unwrap());
            std::process::exit(1);
        };
        // An optional 3rd arg is a path to a newline-separated file of photo ids — a scoped
        // scan (catalog.rs's run_ai_worker writes this for "Find faces in selection", which has
        // no size cap and is exactly as unbounded as an unscoped scan for a large selection).
        // Absent means a full-library scan, matching every worker fn's `None` behavior.
        let photo_ids: Option<Vec<i64>> = args.get(3).and_then(|f| std::fs::read_to_string(f).ok()).map(|text| {
            text.lines().filter_map(|l| l.trim().parse().ok()).collect()
        });
        // ⚠️ `.setup()` below never runs in a worker process, so the ORT dylib + model paths it sets must be
        // set here too. Without this, every worker-side ArcFace/RT-DETR/CLIP call failed with
        // "model path not set" and the failure was swallowed as "unreadable, retry later" — from
        // the day scans moved into worker processes, no new face got an embedding (so it could
        // never be clustered or suggested) and the pet scan found nothing. Same lookup order as
        // `.setup()`'s resolve_vendor: the bundle's Resources dir, the exe's dir (Windows), dev.
        {
            let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
            let resolve_vendor = |rel: &str| -> PathBuf {
                let candidates = [
                    exe_dir.as_ref().map(|d| d.join("../Resources").join(rel)),
                    exe_dir.as_ref().map(|d| d.join(rel)),
                ];
                candidates
                    .into_iter()
                    .flatten()
                    .find(|p| p.exists())
                    .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel))
            };
            let bundled_ort = resolve_vendor(&format!("vendor/onnxruntime/{}", platform::ort_lib_filename()));
            sam::set_dylib_path(if bundled_ort.exists() {
                bundled_ort
            } else {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(platform::ort_lib_dev_path())
            });
            petdetect::set_model_path(resolve_vendor("vendor/rtdetr/model_quantized.onnx"));
            dino::set_model_path(resolve_vendor("vendor/dinov2/model.onnx"));
            arcface::set_model_path(resolve_vendor("vendor/arcface/w600k_r50.onnx"));
            clip::set_model_paths(
                resolve_vendor("vendor/clip/vision_model.onnx"),
                resolve_vendor("vendor/clip/text_model.onnx"),
                resolve_vendor("vendor/clip/tokenizer.json"),
            );
        }
        bgwork::disable_app_nap();
        std::process::exit(worker_fn(std::path::Path::new(db_path), photo_ids.as_deref()));
    }
    // ⚠️ The rayon cap above only bounds RAYON's own worker threads. Every `#[tauri::command]
    // async fn` that does heavy per-file work (decode_raw_v2, get_thumbnail, catalog_scan's whole
    // chain, thumbnail_run, faces_run, embed_run, clip_embed_run, sam_encode, ...) reaches that
    // work via `tauri::async_runtime::spawn_blocking`, which — left on Tauri's default runtime —
    // draws from TOKIO's blocking-thread pool, a SEPARATE pool with its own default ceiling of
    // 512 threads, uncoordinated with rayon's. A large-folder scan fires several of these
    // concurrently (catalog_scan's chain, the grid's own per-card get_thumbnail_or_offline calls
    // at PREFETCH_CONCURRENCY=8, catalog_thumbnails' paced batches, faces/embed/clip if "Analyze
    // photos" is running too) plus rayon's own already-capped pool doing full-image RAW decode
    // and ONNX inference at the same time. On an 8-core machine that is `workers` (rayon) PLUS
    // however many tokio blocking threads happen to be live simultaneously — nothing stops that
    // sum from exceeding the whole machine's core count by a wide margin, which is a much more
    // severe version of the CPU-saturation issue measured above (that one only stalled the UI
    // thread; sustained full-core overload for minutes on end is what drives a thermal shutdown
    // on a thermally-limited machine, not just "app not responding"). Building our OWN tokio
    // runtime with max_blocking_threads capped to the SAME `workers` budget and handing it to
    // Tauri via async_runtime::set (must happen before Builder::default() touches the runtime at
    // all) means every spawn_blocking call — not just rayon's — respects one coordinated ceiling.
    let tokio_rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .max_blocking_threads(workers)
        .build()
        .expect("failed to build the capped tokio runtime");
    tauri::async_runtime::set(tokio_rt.handle().clone());
    // Rust's `#[cfg]` can't attach to a single `.plugin(...)` call in the middle of one long
    // method-chain expression (it needs a real statement boundary) — hence the plugin's
    // registration lives in its own function below and gets spliced in via an intermediate
    // `let builder = ...;` rather than one unbroken chain from `Builder::default()` to `.run()`.
    let builder = with_single_instance_plugin(tauri::Builder::default())
        .manage(PendingOpen(Mutex::new(Vec::new())))
        .manage(PendingOAuth(Mutex::new(None)))
        .manage(ingest::IngestState::default())
        .manage(catalog::CatalogState::new());
    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_deep_link::init())
        // Native completion notices for exports that finish outside the foreground editor.
        .plugin(tauri_plugin_notification::init())
        // OS-level file drag-out (Finder and compatible receivers). The caller must provide an
        // already-closed file; export rendering/lifetime policy remains in the frontend workflow.
        .plugin(tauri_plugin_drag::init())
        // Restores window position/size/maximized-state on launch, and saves it on resize/move/
        // close — the window otherwise always opened at tauri.conf.json's fixed 1440x900. Default
        // config (all flags) tracks every window the app creates, which today is just "main".
        .plugin(tauri_plugin_window_state::Builder::default()
            // Windows frame decorations belong to the title-bar design, not saved geometry.
            // Restoring an older decorated=true would add a second row above our controls.
            .with_state_flags(if cfg!(target_os = "windows") {
                tauri_plugin_window_state::StateFlags::all()
                    & !tauri_plugin_window_state::StateFlags::DECORATIONS
            } else {
                tauri_plugin_window_state::StateFlags::all()
            })
            .build())
        // See Cargo.toml's comment on the dependency: a real log file replaces `log stream`,
        // which does not capture this app's own log output at all (confirmed live).
        // ⚠️ `file_name` below is NOT respected — verified live against a real running
        // instance: the file is always named after the product name regardless of this
        // setting (~/Library/Logs/com.tareq.chromasmith/Chromasmith.log, capital C). Left
        // set (harmless) in case a future plugin version honors it; tools/diagnostics/log_file.py
        // points at the real observed path, not this one.
        // ⚠️ `attachConsole()` (chromasmith-22.html) forwarding JS console.* calls into this same
        // pipeline works independently of these targets — it's the plugin's `log` command on the
        // Rust side accepting records from anywhere. The Webview target below is the OTHER
        // direction (relaying Rust-originated log records back into the page's own devtools
        // console for visibility) — included for convenience, not required for the fix above.
        // ⚠️ This logger is process-global — every dependency crate's own `log::` output lands
        // here too. Verified live: `rawler` (the RAW decoder) alone produced 1383 WARN lines
        // ("No lens data available") in one 45s session, drowning out anything else. Quieted
        // at the source via level_for; tools/diagnostics/log_file.py is ALSO target-aware for any
        // other dependency that turns out to be equally chatty in the future.
        ;
    let builder = with_log_plugin(builder);
    builder.invoke_handler(tauri::generate_handler![
            menu_sync,
            lightroom_preset_import::preview_lightroom_xmp_preset,
            recipe_batch::recipe_batch_create, recipe_batch::recipe_batch_get, recipe_batch::recipe_batch_list,
            recipe_batch::recipe_batch_apply_item, recipe_batch::recipe_batch_cancel, recipe_batch::recipe_batch_resume, recipe_batch::recipe_batch_undo,
            raw_review_jobs::raw_review_jobs_create, raw_review_jobs::raw_review_jobs_list, raw_review_jobs::raw_review_jobs_get,
            raw_review_jobs::raw_review_jobs_checkpoint, raw_review_jobs::raw_review_jobs_cancel, raw_review_jobs::raw_review_jobs_interrupt, raw_review_jobs::raw_review_jobs_resume,
            raw_review_jobs::raw_review_jobs_finish,
            publish::publish_collection_list,
            publish::publish_collection_create,
            publish::publish_collection_sync_photos,
            publish::publish_collection_write_output,
            publish::publish_collection_apply_deletions,
            #[cfg(target_os = "macos")]
            video_dec_open,
            #[cfg(target_os = "macos")]
            video_dec_next,
            #[cfg(target_os = "macos")]
            video_dec_close,
            #[cfg(target_os = "macos")]
            write_gainmap_heic,
            #[cfg(target_os = "macos")]
            write_gainmap_heic_from_map,
            write_gainmap_uhdr_from_map,
            extract_embedded_auxiliary,
            #[cfg(target_os = "macos")]
            source_has_hdr,
            store_dcp_lut,
            dcp_store::list_dcp_profiles,
            dcp_store::read_dcp_file,
            decode_raw_v2,
            cache_raw_decode,
            catalog_raw_face_detail,
            get_cached_raw_decode,
            decode_image_v1,
            merge_hdr_photos,
            merge_focus_photos,
            merge_astro_photos,
            merge_panorama_photos,
            collage_output_path,
            denoise_raw_high,
            cancel_denoise_high,
            list_lens_profiles,
            download_url_native,
            native_build_tag,
            open_url_native,
            haptic_feedback,
            platform_capabilities,
            peek_raw_camera,
            read_file_bytes,
            read_export_sidecar,
            read_file_head,
            peek_raw_camera_path,
            write_file_bytes,
            write_lightroom_tiff,
            write_lightroom_tiff_raw,
            http_native,
            take_pending_open_path,
            take_pending_oauth_callback,
            google_oauth_loopback,
            library::list_dir,
            library::get_thumbnail_or_offline,
            library::get_thumbnail_fast,
            library::album_list,
            library::album_create,
            library::album_rename,
            library::album_delete,
            library::album_add,
            library::album_remove,
            library::list_album,
            smart_albums::smart_album_sources,
            smart_albums::smart_album_list,
            smart_albums::smart_album_save,
            smart_albums::smart_album_delete,
            library::get_quicklook_preview,
            library::get_quicklook_preview_hq,
            library::get_thumbnail_large,
            library::get_edit_preview,
            library::put_edit_preview,
            library::get_meta,
            library::get_meta_batch,
            library::get_sidecar,
            library::get_sidecar_batch,
            library::sidecar_add_version,
            library::sidecar_set_active_version,
            library::sidecar_rename_version,
            library::sidecar_delete_version,
            library::set_sidecar,
            library::set_sidecar_batch,
            library::set_color_label,
            library::set_keywords,
            library::reset_edit,
            library::undo_reset_edit,
            set_export_dir,
            library::get_export_history,
            library::append_export_history,
            catalog_backup::library_backup_create,
            catalog_backup::library_backup_last,
            catalog_backup::library_backup_verify,
            catalog_backup::library_backup_restore,
            library::duplicate_file,
            library::trash_file_with_undo,
            library::restore_trashed_entry,
            trash_undo::release_trash_receipts,
            library::reveal_in_finder,
            library::list_collection,
            library::list_exported,
            library::collection_counts,
            library::touch_recent,
            library::backfill_edited_registry,
            library::rescan_edited_registry_recursive,
            library::cancel_registry_rescan,
            library::phash_batch,
            library::registry_set_many,
            library::get_decode_cache,
            library::get_decode_cache_path,
            library::get_decode_cache_dims,
            library::hdr_headroom_clear,
            library::get_hdr_companion,
            library::get_display_decode_cache,
            library::get_display_decode_cache_path,
            library::display_proxies_ready,
            library::get_lr_thumb,
            library::save_lr_thumb,
            sam_encode,
            scene_detect,
            scrfd_detect,
            sam_points,
            sam_box,
            subject_learn,
            subject_locate,
            subject_locate_multi,
            subject_list,
            subject_import,
            subject_delete,
            subject_remove_ref,
            subject_merge,
            subject_rename,
            subject_rename_ref,
            ingest::list_volumes,
            ingest::scan_card,
            ingest::ingest_preview,
            ingest::ingest_copy,
            ingest::ingest_cancel,
            ingest::eject_volume,
            dropimport::drop_import,
            dropimport::drop_sync,
            dropimport::drop_retry,
            dropimport::drop_queue_list,
            session::session_create,
            catalog::catalog_volumes,
            catalog::queue_offline_edit,
            catalog::list_offline_queue,
            catalog::apply_queued_edit,
            catalog::discard_queued_edit,
            catalog::catalog_add_root,
            catalog::catalog_remove_root,
            catalog::catalog_root_identity,
            catalog::catalog_keep_root,
            catalog::catalog_scan,
            catalog::catalog_index_changes,
            catalog::catalog_sync_sidecars,
            catalog::catalog_scan_cancel,
            catalog::catalog_query,
            catalog::catalog_rename_preview,
            catalog::catalog_rename_apply,
            catalog::catalog_counts,
            catalog::catalog_date_counts,
            catalog::catalog_note_deleted,
            catalog::catalog_note_restored,
            catalog::catalog_hash,
            catalog::catalog_verify,
            catalog::catalog_faces_scan,
            catalog::catalog_pets_scan,
            catalog::catalog_photo_faces,
            catalog::catalog_faces_for_path,
            catalog::catalog_photo_ids_for_paths,
            catalog::catalog_face_scan_status,
            catalog::catalog_record_pet_sighting,
            catalog::catalog_face_crop,
            catalog::catalog_face_preview,
            catalog::catalog_face_box,
            catalog::catalog_set_person_cover,
            catalog::catalog_person_face_ids,
            catalog::catalog_embed_faces,
            catalog::catalog_cluster_faces,
            catalog::catalog_people,
            catalog::catalog_rename_person,
            catalog::catalog_merge_people,
            catalog::catalog_delete_person,
            catalog::catalog_confirm_person,
            catalog::catalog_split_faces,
            catalog::catalog_set_person_ignored,
            catalog::catalog_set_person_kind,
            catalog::catalog_unnamed_clusters,
            catalog::catalog_person_suggestions,
            catalog::catalog_resolve_suggestions,
            catalog::catalog_auto_assign,
            catalog::catalog_undo_auto_assign,
            catalog::catalog_untag_faces,
            catalog::catalog_import_google_takeout,
            catalog::catalog_clip_embed,
            catalog::catalog_clip_search,
            catalog::catalog_places,
            catalog::catalog_auto_tag,
            catalog::catalog_auto_tag_counts,
            catalog::catalog_photo_tag_info,
            catalog::catalog_thumbnails,
            catalog::catalog_hq_offline,
            catalog::catalog_hq_offline_list,
            catalog::catalog_hq_offline_set_active,
            catalog::catalog_cancel_reset,
            catalog::catalog_bg_set_paused,
            catalog::set_foreground_busy,
            hq_offline_force_quit,
            catalog::catalog_focus,
            catalog::catalog_stack,
            catalog::catalog_keywords,
            catalog::cache_usage,
            catalog::clear_cache_tier,
            catalog::catalog_dismiss_review,
            catalog::catalog_root_cache_usage,
            catalog::clear_root_cache,
            sam2_encode,
            sam2_warm,
            sam2_points,
            sam2_box,
            faceparse_run,
            depth_run,
            landscape_run,
            landscape_available,
            matte_run,
            matte::matte_models,
            photo_denoise_available,
            photo_denoise_run,
            superres_available,
            superres_cancel,
            notify_export_done,
            drag_export_dir,
            drag_export_discard,
            superres_run,
            inpaint_start,
            inpaint_export_bundle,
            inpaint::inpaint_model_status,
            inpaint::inpaint_model_install,
            inpaint::inpaint_job,
            inpaint::inpaint_cancel,
            inpaint::inpaint_accept,
            inpaint::inpaint_resolve,
            save_to_gphotos_downloads,
            gphotos_downloads_dir,
            save_to_lr_downloads,
            save_export_file_raw,
            encode_jpeg_rgba,
            native_jpeg_flag,
            stream_open,
            stream_write,
            stream_close,
            lr_downloads_dir,
            diag::diag_native_state,
            diag::diag_state_path
        ])
        // Custom "cs://" protocol serving the embedded dist/ with EXPLICIT COOP/COEP headers
        // on every single response, including the very first navigation — see the Cargo.toml
        // comment for why the declarative app.security.headers config wasn't reliable here.
        .register_uri_scheme_protocol("cs", |_ctx, request| {
            let raw_path = request.uri().path().trim_start_matches('/');
            let raw_path = if raw_path.is_empty() { "index.html" } else { raw_path };
            // The URI path arrives percent-encoded (spaces -> %20 etc — several of the app's
            // own asset filenames have spaces, e.g. "vendor/dcp/Panasonic DC-S9 Camera
            // Standard.dcp") but std::fs::read needs the literal decoded path. Forgetting this
            // silently 404s every asset whose name needs encoding.
            let path = percent_decode(raw_path);
            // Path::join, NOT a manually formatted "{dir}/{path}" string — the real bug behind
            // this whole handler 404ing on Windows (docs/windows-port.md G21). Win32's "\\?\"
            // verbatim-path prefix (which `dist_dir()` can carry — Tauri's `resource_dir()`
            // returns one) disables ALL of the OS's normal path parsing, including treating "/"
            // as a separator: a forward slash inside a "\\?\" path is a LITERAL, invalid
            // character in a filename, not a separator, so the manually concatenated string
            // named a file that could never exist. `Path::join` builds the path as structured
            // components instead of raw bytes, so Rust always renders the final OS string with
            // real backslash separators regardless of the "\\?\" prefix — exactly how every
            // OTHER resource path in this file is already built (the dylib/model resolvers
            // below), which is why only this hand-formatted one had the bug.
            let full = dist_dir().join(&path);
            let (body, mime, status): (Vec<u8>, String, u16) = match std::fs::read(&full) {
                Ok(b) => (
                    b,
                    mime_guess::from_path(path)
                        .first_raw()
                        .unwrap_or("application/octet-stream")
                        .to_string(),
                    200,
                ),
                Err(_) => (b"404 Not Found".to_vec(), "text/plain".to_string(), 404),
            };
            tauri::http::Response::builder()
                .status(status)
                .header("Content-Type", mime)
                .header("Cross-Origin-Opener-Policy", "same-origin")
                .header("Cross-Origin-Embedder-Policy", "require-corp")
                .body(body)
                .unwrap()
        })
        .setup(|app| {
            bgwork::disable_app_nap();
            library::migrate_case_duplicate_keys();
            let handle = app.handle();

            // Deep links are only registered with the OS at INSTALL time (the NSIS installer,
            // built from tauri.conf.json's plugins.deep-link.desktop.schemes) — fine for a
            // packaged release, but `cargo tauri dev`/`cargo run` never runs that installer, so
            // the Adobe OAuth custom scheme would silently never reach a dev build at all without
            // this. macOS needs no equivalent: Info.plist's CFBundleURLTypes (from the same
            // config) is read by Launch Services straight from the .app bundle, dev or not.
            #[cfg(any(target_os = "linux", all(debug_assertions, windows)))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                let _ = app.deep_link().register_all();
            }

            // The window opened smaller than the screen on every launch, for two separate
            // reasons that both land here (tauri_plugin_window_state has already restored by
            // the time .setup runs):
            //   1. A fresh profile has no saved state at all, so tauri.conf.json's fixed
            //      1440x900 is what you get regardless of how big the display actually is.
            //   2. A saved state can no longer FIT the current monitor — measured on this
            //      machine: 2844x1584 physical saved at y=50, i.e. the full framebuffer height
            //      but offset below the menu bar, so it overhangs the work area's bottom and
            //      macOS silently shrinks it to fit rather than moving it up. Reconnecting a
            //      display, or changing the scaled resolution, produces the same mismatch.
            // ⚠️ Quit-blocking while the offline full-res cache is actively generating — the
            // user's own explicit ask: closing mid-generation with no warning would silently
            // strand the hot-100-edited/hot-100-added set half-built, with no indication anything
            // was interrupted. `hq_offline_active` (CatalogState) is JS-controlled (set true when
            // its drain loop starts, false when it naturally finishes) precisely so this check
            // reflects "the whole drain sequence," not just whether one batch invoke happens to
            // be in flight. On block: prevent the close and emit an event for the frontend's own
            // Wait/Cancel-and-quit dialog — `hq_offline_force_quit` (below) is what actually exits
            // once the user picks "cancel and quit."
            if let Some(window) = app.get_webview_window("main") {
                let handle_for_close = handle.clone();
                hide_traffic_lights(&window);
                let window_for_lights = window.clone();
                window.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(true)) {
                        hide_traffic_lights(&window_for_lights);
                    }
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        use tauri::{Emitter, Manager};
                        let state = handle_for_close.state::<catalog::CatalogState>();
                        if state.hq_offline_active.load(std::sync::atomic::Ordering::Relaxed) {
                            api.prevent_close();
                            let _ = handle_for_close.emit("hq-offline-quit-blocked", ());
                        } else {
                            // The close is actually proceeding — make sure the face-scan worker
                            // child (CatalogState::ai_worker) doesn't outlive this process as an
                            // orphan. Safe to kill unconditionally, same reasoning as
                            // catalog_scan_cancel: it resumes correctly next launch.
                            catalog::kill_ai_worker(&state);
                        }
                    }
                });
            }

            // Resolve dist_dir() once — see DIST_DIR_RESOLVED's doc comment above. Same
            // bundled-resource-with-dev-fallback pattern as the onnxruntime dylib below, EXCEPT
            // the existence check has to test for a real FILE inside the candidate directory
            // (index.html), not just the directory itself — every other resource fallback in this
            // file joins a specific file's relative path before checking `.exists()`, but this one
            // joins only "dist", the directory. On Windows (not macOS, found live during this
            // port's first `cargo tauri dev` run), `cargo tauri dev`'s own resource staging
            // creates a real `target/debug/dist` directory regardless of whether our own
            // build-desktop.mjs has populated the real desktop/dist yet, so a bare `p.exists()`
            // silently accepted an empty/wrong directory over the correct dev fallback — the
            // whole app 404'd on every asset including index.html itself.
            let bundled_dist = handle.path().resource_dir().ok().map(|d| d.join("dist"));
            let dist = bundled_dist
                .filter(|p| p.join("index.html").exists())
                .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist"));
            let _ = DIST_DIR_RESOLVED.set(dist);

            // CLI/manual-launch fallback for the Lightroom "Edit In" handoff (see PendingOpen
            // above) — `open -a Chromasmith file1.tif file2.tif` or a direct binary launch with
            // path arguments (plural — a multi-select Edit-In can hand off several). RunEvent::
            // Opened in run() below is the real Launch-Services path Lightroom/Finder actually
            // use; this just covers the same handoff when testing from a terminal, where no
            // Opened event fires at all.
            let cli_paths: Vec<String> = std::env::args()
                .skip(1)
                .filter(|a| Path::new(a).is_file())
                .collect();
            if !cli_paths.is_empty() {
                *handle.state::<PendingOpen>().0.lock().unwrap() = cli_paths;
            }

            // Prune unbounded caches (thumbnails/decode JPEGs) in the background — see
            // library::prune_caches for the caps. Never blocks startup.
            // RE-ENABLED. Its two real bugs (deleting the favorites/flags/rejects/duplicates/
            // edited/recents registries + export history that live in the same directory, and a
            // too-small 500MB cap that thrashed a real ~30k-photo library's 1.2GB working set on
            // every prune) are both fixed — see is_evictable_cache_file and the raised THUMB_CAP.
            // The remaining TOCTOU concern this comment used to record — a race between prune's
            // `remove_file` and a concurrent `get_thumbnail` read/write to the SAME path — is not
            // a corruption risk on inspection: `fs::write` isn't atomic here, but POSIX unlink
            // only removes the directory entry, never the data an already-open fd is reading or
            // writing; the only observable effect of losing the race is a spurious cache MISS
            // (file not found → regenerate), the exact same self-healing path a stale/missing
            // cache entry already takes everywhere else in this file. The delay below is a light,
            // free mitigation on top of that reasoning, not a requirement for correctness: it
            // keeps prune off the CPU-contended first few seconds of boot this session's other
            // fixes were about, so it can never compete with the interactive first-paint decode.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(20));
                // One-time-per-install: the thumbnail cache key just became stable (path-only,
                // no more mtime/size baked into the filename — see library::cache_key's own doc
                // comment for the measured 3.04x orphan redundancy this fixes). Every file cached
                // under the OLD key format is now permanently unreachable, so this reclaims it in
                // one pass rather than leaving it to rot until prune_caches' 6GB cap is eventually
                // exceeded, which a stable key (no longer generating fresh orphans on every edit)
                // could take a very long time to reach. Runs once ever, before the ordinary prune
                // below, on the same delayed background thread so neither competes with boot.
                library::migrate_thumb_cache_v2();
                library::prune_caches();
                drag_cleanup_older_than(&std::env::temp_dir().join("chromasmith-drag"), std::time::Duration::from_secs(3600)); // CHR-188 leftovers from a previous run
            });

            // macOS uses its system menu; Windows exposes these actions in the Gallery
            // and Studio headers (header-menus.js), without a separate native menu row.
            #[cfg(target_os = "macos")]
            {
            let open_item =
                MenuItem::with_id(handle, "menu-open", "Open Photo…", true, Option::<&str>::None)?;
            // library-ui.js already keeps a recents list (its own header "Recent" button,
            // getRecentFolders()/#lib-recent) with no native menu entry point — this reuses that
            // SAME dropdown rather than a parallel Rust-side mirror of the same folder list; see
            // the JS-side listener (library-ui.js, next to its "menu-library" one) for why.
            let open_recent_item = MenuItem::with_id(
                handle, "menu-open-recent", "Open Recent…", true, Option::<&str>::None,
            )?;
            let library_item =
                MenuItem::with_id(handle, "menu-library", "Library…", true, Option::<&str>::None)?;
            let export_item =
                MenuItem::with_id(handle, "menu-export", "Export…", true, Option::<&str>::None)?;
            // Session save/load already existed as buttons (saveSession()/loadSession(), also in
            // the ⌘K command palette) with no native menu entry point — grouped in their own
            // submenu rather than flattened into File, which was already 4 items deep before this.
            let save_session_item =
                MenuItem::with_id(handle, "menu-save-session", "Save Session", true, Option::<&str>::None)?;
            let load_session_item =
                MenuItem::with_id(handle, "menu-load-session", "Load Session", true, Option::<&str>::None)?;
            let session_menu = Submenu::with_items(
                handle,
                "Session",
                true,
                &[&save_session_item, &load_session_item],
            )?;
            let file_menu = Submenu::with_items(
                handle,
                "File",
                true,
                &[
                    &open_item,
                    &open_recent_item,
                    &library_item,
                    &session_menu,
                    &export_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::close_window(handle, None)?,
                ],
            )?;

            let undo_item = MenuItem::with_id(handle, "menu-undo", "Undo", true, Option::<&str>::None)?;
            let redo_item = MenuItem::with_id(
                handle,
                "menu-redo",
                "Redo",
                true,
                Option::<&str>::None,
            )?;
            let edit_menu = Submenu::with_items(
                handle,
                "Edit",
                true,
                &[
                    &undo_item,
                    &redo_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::cut(handle, None)?,
                    &PredefinedMenuItem::copy(handle, None)?,
                    &PredefinedMenuItem::paste(handle, None)?,
                    &PredefinedMenuItem::select_all(handle, None)?,
                ],
            )?;

            // Photo: culling flags + geometry, mirroring the Library grid's right-click menu and
            // its keyboard culling (X/P/U, already handled in library-ui.js's own keydown
            // listener — which correctly ignores keystrokes while a text field is focused).
            // Deliberately NO accelerator on Reject/Pick/Clear/Toggle-Full-Library here: a bare,
            // modifier-less menu key-equivalent is intercepted by AppKit's performKeyEquivalent:
            // BEFORE it ever reaches a focused text field, so "X"/"P"/"U"/"G" as native menu
            // shortcuts would silently eat those letters everywhere in the app (renaming a file,
            // typing in search, the filename-pattern field) — exactly the class of bug this
            // project's CLAUDE.md warns about re-testing in a real browser/app after a change.
            // The menu items stay reachable by click; the real keyboard shortcuts are the
            // existing JS-side, focus-aware ones.
            let reject_item = MenuItem::with_id(handle, "menu-reject", "Reject", true, Option::<&str>::None)?;
            let pick_item = MenuItem::with_id(handle, "menu-pick", "Pick (Flag)", true, Option::<&str>::None)?;
            let clear_flag_item = MenuItem::with_id(handle, "menu-clear-flag", "Clear Flag", true, Option::<&str>::None)?;
            let reset_edit_item = MenuItem::with_id(handle, "menu-reset-edit", "Reset Edit", true, Option::<&str>::None)?;
            let rotate_left_item = MenuItem::with_id(handle, "menu-rotate-left", "Rotate Left", true, Option::<&str>::None)?;
            let rotate_right_item = MenuItem::with_id(handle, "menu-rotate-right", "Rotate Right", true, Option::<&str>::None)?;
            let flip_h_item = MenuItem::with_id(handle, "menu-flip-h", "Flip Horizontal", true, Option::<&str>::None)?;
            let flip_v_item = MenuItem::with_id(handle, "menu-flip-v", "Flip Vertical", true, Option::<&str>::None)?;
            let copy_edit_item = MenuItem::with_id(handle, "menu-copy-edit", "Copy Edit", true, Option::<&str>::None)?;
            let paste_edit_item = MenuItem::with_id(handle, "menu-paste-edit", "Paste Edit", true, Option::<&str>::None)?;
            // Geometry grouped into its own submenu — crop/straighten (cropToggle()) is the same
            // on-canvas tool the crop button already opens, just with no prior menu path in.
            let crop_item = MenuItem::with_id(handle, "menu-crop", "Crop / Straighten", true, Option::<&str>::None)?;
            let geometry_menu = Submenu::with_items(
                handle,
                "Geometry",
                true,
                &[
                    &rotate_left_item,
                    &rotate_right_item,
                    &flip_h_item,
                    &flip_v_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &crop_item,
                ],
            )?;
            // Auto Enhance / WB Eyedropper already existed as header buttons (autoEnhance()/
            // wbEyedropper()) with no menu entry; Reshuffle already existed as the Film Artifacts
            // panel's "Re-roll" button (artReshuffle()).
            let auto_enhance_item = MenuItem::with_id(handle, "menu-auto-enhance", "Auto Enhance", true, Option::<&str>::None)?;
            let wb_eyedrop_item = MenuItem::with_id(handle, "menu-wb-eyedrop", "White Balance Eyedropper", true, Option::<&str>::None)?;
            let adjustments_menu = Submenu::with_items(
                handle,
                "Adjustments",
                true,
                &[&auto_enhance_item, &wb_eyedrop_item],
            )?;
            let reshuffle_item = MenuItem::with_id(handle, "menu-reshuffle-artifacts", "Reshuffle Film Artifacts", true, Option::<&str>::None)?;
            let photo_menu = Submenu::with_items(
                handle,
                "Photo",
                true,
                &[
                    &reject_item,
                    &pick_item,
                    &clear_flag_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &geometry_menu,
                    &PredefinedMenuItem::separator(handle)?,
                    &copy_edit_item,
                    &paste_edit_item,
                    &reset_edit_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &adjustments_menu,
                    &reshuffle_item,
                ],
            )?;

            // View: zoom, split/compare, histogram, and the Library's expanded/grid view — the
            // on-screen buttons for most of these already exist (fx-wrap zoom controls, the ○/⇔/▦
            // preview-tools row, the ⛶ Library-expand button); this just gives them menu-bar
            // discoverability and real shortcuts, same idiom as darktable/RawTherapee/digiKam.
            let zoom_in_item = MenuItem::with_id(handle, "menu-zoom-in", "Zoom In", true, Option::<&str>::None)?;
            let zoom_out_item = MenuItem::with_id(handle, "menu-zoom-out", "Zoom Out", true, Option::<&str>::None)?;
            let zoom_fit_item = MenuItem::with_id(handle, "menu-zoom-fit", "Zoom to Fit", true, Option::<&str>::None)?;
            let zoom_100_item = MenuItem::with_id(handle, "menu-zoom-100", "Zoom to 100%", true, Option::<&str>::None)?;
            let split_item = MenuItem::with_id(handle, "menu-split", "Toggle Before/After Split", true, Option::<&str>::None)?;
            let hist_item = MenuItem::with_id(handle, "menu-histogram", "Toggle Histogram", true, Option::<&str>::None)?;
            let expand_lib_item = MenuItem::with_id(handle, "menu-expand-library", "Toggle Full Library", true, Option::<&str>::None)?; // bare "G" is already the JS-side shortcut — see the Photo-menu comment above on why it can't ALSO be a native accelerator
            let zoom_menu = Submenu::with_items(
                handle,
                "Zoom",
                true,
                &[&zoom_in_item, &zoom_out_item, &zoom_fit_item, &zoom_100_item],
            )?;
            // toggleLoupe() (the "1:1" button) already existed with no menu path — true
            // native-res preview, separate from the split/histogram toggles already wired.
            let loupe_item = MenuItem::with_id(handle, "menu-loupe", "Toggle 1:1 Loupe", true, Option::<&str>::None)?;
            let view_menu = Submenu::with_items(
                handle,
                "View",
                true,
                &[
                    &zoom_menu,
                    &PredefinedMenuItem::separator(handle)?,
                    &split_item,
                    &hist_item,
                    &loupe_item,
                    &expand_lib_item,
                ],
            )?;

            let window_menu = Submenu::with_items(
                handle,
                "Window",
                true,
                &[
                    &PredefinedMenuItem::minimize(handle, None)?,
                    &PredefinedMenuItem::maximize(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::fullscreen(handle, None)?,
                ],
            )?;

            // Search opens the existing command palette. Shortcut dispatch belongs to the
            // shared registry in chromasmith-22.html so user keymaps and menu actions cannot race.
            let search_item = MenuItem::with_id(handle, "menu-search", "Search…", true, Option::<&str>::None)?;
            let shortcuts_item = MenuItem::with_id(handle, "menu-shortcuts", "Keyboard Shortcuts…", true, Option::<&str>::None)?;
            let guide_item = MenuItem::with_id(handle, "menu-guide", "Chromasmith Guide", true, Option::<&str>::None)?;
            let whatsnew_item = MenuItem::with_id(handle, "menu-whatsnew", "What's New", true, Option::<&str>::None)?;
            let tour_item = MenuItem::with_id(handle, "menu-tour", "Welcome Tour", true, Option::<&str>::None)?;
            let help_menu = Submenu::with_items(
                handle,
                "Help",
                true,
                &[
                    &search_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &shortcuts_item,
                    &guide_item,
                    &whatsnew_item,
                    &tour_item,
                ],
            )?;

            // No dedicated preferences window exists yet, so this opens the same About panel
            // (csAbout(), chromasmith-22.html) the header's info button does — build/diagnostics
            // today, the natural home for real app-wide settings if any are added later. Still
            // worth having: Cmd+, is where every macOS user's muscle memory reaches first; the
            // shared shortcut registry provides that default and keeps it user-remappable.
            let settings_item = MenuItem::with_id(
                handle, "menu-settings", "Settings…", true, Option::<&str>::None,
            )?;
            let app_menu = Submenu::with_items(
                handle,
                "Chromasmith",
                true,
                &[
                    &PredefinedMenuItem::about(handle, None, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &settings_item,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::hide(handle, None)?,
                    &PredefinedMenuItem::hide_others(handle, None)?,
                    &PredefinedMenuItem::show_all(handle, None)?,
                    &PredefinedMenuItem::separator(handle)?,
                    &PredefinedMenuItem::quit(handle, None)?,
                ],
            )?;

            let menu = Menu::with_items(
                handle,
                &[&app_menu, &file_menu, &edit_menu, &photo_menu, &view_menu, &window_menu, &help_menu],
            )?;
            app.set_menu(menu)?;

            let handle2 = handle.clone();
            app.on_menu_event(move |_app, event| {
                let id = event.id().0.as_str();
                if matches!(
                    id,
                    "menu-open" | "menu-open-recent" | "menu-settings" | "menu-library" | "menu-export" | "menu-undo" | "menu-redo"
                        | "menu-save-session" | "menu-load-session"
                        | "menu-reject" | "menu-pick" | "menu-clear-flag" | "menu-reset-edit"
                        | "menu-rotate-left" | "menu-rotate-right" | "menu-flip-h" | "menu-flip-v" | "menu-crop"
                        | "menu-copy-edit" | "menu-paste-edit"
                        | "menu-auto-enhance" | "menu-wb-eyedrop" | "menu-reshuffle-artifacts"
                        | "menu-zoom-in" | "menu-zoom-out" | "menu-zoom-fit" | "menu-zoom-100"
                        | "menu-split" | "menu-histogram" | "menu-loupe" | "menu-expand-library"
                        | "menu-search" | "menu-shortcuts" | "menu-guide" | "menu-whatsnew" | "menu-tour"
                ) {
                    let _ = handle2.emit(id, ());
                }
            });
            } // desktop native menus

            // AI tap-to-select's onnxruntime dylib (see sam.rs): a bundled RESOURCE (declared in
            // tauri.conf.json's bundle.resources), not embedded in the binary — `ort`'s
            // load-dynamic feature dlopen()s it by path at first use, and 28MB is fine as a
            // resource file but not worth doubling the binary's link time via include_bytes!.
            // Prefer the packaged resource_dir() (a real distributed .app); fall back to the
            // source tree's vendor/ directly for `cargo tauri dev`, where resource_dir() may not
            // point at a populated location.
            // Bundled resource dest is always the FLATTENED "vendor/onnxruntime/<filename>"
            // (tauri.conf.json's bundle.resources, both platforms), but the dev-tree source path
            // differs (Windows keeps its dll under a win-x64/ subdir — see platform::ort_lib_dev_path's
            // doc comment) — hence two different relative paths here, not one shared constant.
            let bundled_rel = format!("vendor/onnxruntime/{}", platform::ort_lib_filename());
            let bundled = handle.path().resource_dir().ok().map(|d| d.join(&bundled_rel));
            let dev_fallback = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(platform::ort_lib_dev_path());
            let dylib_path = bundled.filter(|p| p.exists()).unwrap_or(dev_fallback);
            sam::set_dylib_path(dylib_path);

            // SAM 2.1's ~155MB models (see sam.rs's SAM2_ENCODER_PATH/SAM2_DECODER_PATH doc
            // comment) — same bundled-resource-with-dev-fallback pattern as the dylib above,
            // since include_bytes! would be a much bigger compile-time/binary-size hit here.
            let resolve_vendor = |rel: &str| -> PathBuf {
                let bundled = handle.path().resource_dir().ok().map(|d| d.join(rel));
                let dev_fallback = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
                bundled.filter(|p| p.exists()).unwrap_or(dev_fallback)
            };
            sam::set_sam2_model_paths(resolve_vendor("vendor/sam2/encoder.onnx"), resolve_vendor("vendor/sam2/decoder.onnx"));

            // The AI-mask models are NOT loaded here: opening the Masks panel warms them
            // (sam2_warm), so a launch that never masks doesn't pay their load time and memory.

            // Face-feature auto-exclusion (ROADMAP item 16) — same bundled-resource-with-
            // dev-fallback pattern as the SAM2 models above.
            faceparse::set_model_path(resolve_vendor("vendor/faceparse/model_quantized.onnx"));
            petdetect::set_model_path(resolve_vendor("vendor/rtdetr/model_quantized.onnx"));
            dino::set_model_path(resolve_vendor("vendor/dinov2/model.onnx"));
            depth::set_model_path(resolve_vendor("vendor/depth/model_quantized.onnx"));
            landscape::set_model_path(resolve_vendor("vendor/landscape/model_quantized.onnx"));
            matte::set_model_paths(resolve_vendor("vendor/matte/modnet.onnx"), resolve_vendor("vendor/matte/isnet.onnx"));
            photodenoise::set_model_path(resolve_vendor("vendor/photodenoise/model.onnx"));
            superres::set_model_path(resolve_vendor("vendor/superres/realesr-general-x4v3.onnx"));
            inpaint::set_root(handle.path().app_data_dir()?.join("inpainting"));

            // AI stack Phase B: ArcFace embedding (buffalo_l/w600k_r50, 174MB) — same bundled-
            // resource-with-dev-fallback pattern; too large for include_bytes! like SAM2/
            // faceparse/rawdenoise above.
            arcface::set_model_path(resolve_vendor("vendor/arcface/w600k_r50.onnx"));

            // AI stack Phase D: CLIP natural-language search (vision + text encoders, ~350MB +
            // ~254MB) — same bundled-resource-with-dev-fallback pattern; plus the BPE tokenizer,
            // which is small but still resolved the same way so a packaged .app carries it too.
            clip::set_model_paths(
                resolve_vendor("vendor/clip/vision_model.onnx"),
                resolve_vendor("vendor/clip/text_model.onnx"),
                resolve_vendor("vendor/clip/tokenizer.json")
            );

            // High-tier RAW denoiser (rawdenoise.rs) — same bundled-resource-with-dev-fallback
            // pattern; ~30MB each, so file-path CreateSession like SAM2/faceparse, not
            // include_bytes! like EdgeSAM's much smaller models.
            rawdenoise::set_model_paths(resolve_vendor("vendor/rawdenoise/model_linear.onnx"), resolve_vendor("vendor/rawdenoise/model_bayer.onnx"));

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Chromasmith")
        .run(|app_handle, event| {
            // The window opened smaller than the screen on every launch, for two separate
            // reasons:
            //   1. A fresh profile has no saved state, so tauri.conf.json's fixed 1440x900 is
            //      what you get however big the display actually is (now also "maximized": true
            //      there, which covers the first launch before any state exists).
            //   2. A saved state that no longer matches the screen just restores forever.
            //      Measured here: 1422x792 restored into a 1440x792 work area — full height,
            //      flush left, 18pt short of the right edge, every single launch.
            // ⚠️ This MUST run on Ready, not in .setup(). tauri-plugin-window-state restores in
            // its own `.on_window_ready()` hook, which fires AFTER setup — a maximize() in setup
            // is applied and then silently overwritten by the restore, which is exactly what the
            // first version of this fix did (verified: window still came back 1422 wide).
            if matches!(event, tauri::RunEvent::Ready) {
                if let Some(window) = app_handle.get_webview_window("main") {
                    const FILL: f64 = 0.9;
                    let fills = (|| -> Option<bool> {
                        let monitor = window.current_monitor().ok()??;
                        // ⚠️ work_area(), NOT size(): size() is the whole panel, so a genuinely
                        // maximized 1584px-tall window measures 0.88 of an 1800px monitor and
                        // would be judged "deliberately small" every launch. The work area
                        // already excludes the menu bar and the Dock.
                        let area = monitor.work_area().size;
                        let size = window.outer_size().ok()?;
                        Some(
                            f64::from(size.width) >= f64::from(area.width) * FILL
                                && f64::from(size.height) >= f64::from(area.height) * FILL,
                        )
                    })();
                    // The test is "does it FILL the work area", not "does it FIT inside it": at
                    // 98.75% of the available width it fits perfectly, so a fits-inside test
                    // leaves the gap there forever. Near-full is drift and gets snapped to exact
                    // full; a window genuinely smaller than FILL is a deliberate choice and is
                    // restored untouched, which is the point of persisting state at all.
                    // `None` (monitor unreadable) maximizes too — a full-screen window is a safer
                    // failure mode than an arbitrary one we could not verify.
                    // ⚠️ Set the frame explicitly rather than calling maximize(). On macOS
                    // maximize() is NSWindow's `zoom:`, whose "standard frame" AppKit computes
                    // itself — measured here, it left the window 1422 wide against a 1440-wide
                    // work area, i.e. it does NOT mean "fill the screen" and did not fix this.
                    // Writing work_area straight to position+size is deterministic.
                    if fills != Some(false) {
                        if let Ok(Some(monitor)) = window.current_monitor() {
                            let wa = *monitor.work_area();
                            let _ = window.set_position(wa.position);
                            let _ = window.set_size(wa.size);
                        }
                    }
                }
            }
            // macOS Launch-Services "open this document" — the actual mechanism behind Finder's
            // "Open With", and (once tauri.conf.json's fileAssociations register Chromasmith as
            // an editor) Lightroom's "Edit In" handoff. Fires both on a cold launch WITH a file
            // and on a already-running app being handed a new one. Stash it via PendingOpen
            // (see above) rather than emitting straight to the webview — on a cold launch this
            // can arrive before the frontend has attached any listener, so an emitted event
            // would just be silently dropped; also emit it for the already-running case, where
            // a listener reliably exists already and the extra immediacy is worth it.
            // `RunEvent::Opened` is itself cfg-gated upstream to macOS/iOS/Android only (tauri's
            // app.rs) — on Windows/Linux the same information arrives in argv instead (a second
            // process's command line, relayed to the first instance by a single-instance plugin).
            // That's real, not-yet-done wiring (docs/windows-port.md G4, Phase 1b) — cfg-gating
            // this match arm keeps the macOS behavior unchanged and makes the gap explicit rather
            // than pretending a compile fix here means file-open/deep-link works on Windows.
            #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
            if let tauri::RunEvent::Opened { urls } = event {
                // A file:// URL (Lightroom Edit-In / Finder "Open With" / CLI open) goes to
                // PendingOpen. Anything else — currently just Adobe's Lightroom OAuth
                // custom-scheme callback (adobe+<id>://...), registered via tauri-plugin-deep-link
                // in tauri.conf.json — goes to PendingOAuth instead. A single Opened event can
                // carry MULTIPLE file:// urls at once (Lightroom's "Edit In" with several photos
                // selected hands them all off together) — collect every file path from this
                // event into one batch instead of overwriting PendingOpen per-url (which used to
                // silently drop every file but the last one) and emit it as a single array so the
                // frontend opens them together as one batch, not N separate single-photo opens.
                let mut file_paths: Vec<String> = Vec::new();
                for u in urls {
                    if let Ok(path) = u.to_file_path() {
                        file_paths.push(path.to_string_lossy().into_owned());
                    } else {
                        dispatch_oauth_url(app_handle, u.to_string());
                    }
                }
                dispatch_open_files(app_handle, file_paths);
            }
        });
}

#[cfg(test)]
mod effective_dcp_mode_tests {
    use super::effective_dcp_mode;

    #[test]
    fn matching_make_honors_lut() {
        let (mode, used) = effective_dcp_mode("lut", "Panasonic", Some("dcp:Panasonic DC-S9:Standard"));
        assert_eq!(mode, "lut");
        assert_eq!(used, 1);
    }

    #[test]
    fn any_brand_now_scales_not_just_the_old_2_entry_allowlist() {
        // docs/ROADMAP.md's F1: a Canon file requesting a Canon-prefixed key must be honored — the
        // old fixed ["panasonic","sony"] allowlist would have downgraded this unconditionally.
        let (mode, used) = effective_dcp_mode("lut", "Canon", Some("dcp:Canon EOS 5D Mark IV:Standard"));
        assert_eq!(mode, "lut");
        assert_eq!(used, 1);
    }

    #[test]
    fn mismatched_make_downgrades_to_linear16() {
        // Exactly the bug class this gate exists to catch: applying one camera's profile to a
        // different camera's decoded pixels.
        let (mode, used) = effective_dcp_mode("lut", "Nikon", Some("dcp:Sony DSC-RX100M5:Standard"));
        assert_eq!(mode, "linear16");
        assert_eq!(used, 0);
    }

    #[test]
    fn missing_or_malformed_lut_key_downgrades() {
        let (mode, _) = effective_dcp_mode("lut", "Sony", None);
        assert_eq!(mode, "linear16");
        let (mode, _) = effective_dcp_mode("lut", "Sony", Some("not-a-dcp-key"));
        assert_eq!(mode, "linear16");
    }

    #[test]
    fn non_lut_modes_pass_through_unaffected() {
        let (mode, used) = effective_dcp_mode("srgb", "Nikon", None);
        assert_eq!(mode, "srgb");
        assert_eq!(used, 0);
        let (mode, used) = effective_dcp_mode("linear16", "", None);
        assert_eq!(mode, "linear16");
        assert_eq!(used, 0);
    }
}

#[cfg(test)]
mod raw_display_only_cache_tests {
    use super::{cache_raw_decode, run_raw_cache_development};
    use std::path::Path;

    fn unique_recipe(label: &str) -> String {
        format!("raw-display-only-{label}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())
    }

    fn temp_raw(label: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("cs_raw_display_{label}_{}_{}.NEF", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&path, b"synthetic cache-hit source").unwrap();
        path
    }

    fn cache_display_only(path: &Path, recipe_key: &str) -> String {
        cache_raw_decode(path.to_string_lossy().into_owned(), recipe_key.to_string(), "srgb".into(),
            String::new(), "off".into(), false, "ahd".into(), String::new(), 0.0, Some(true), None).unwrap()
    }

    #[test]
    fn cache_development_dispatch_promotes_only_review_work() {
        let (pool_index, thread_name) = run_raw_cache_development(true, || (
            rayon::current_thread_index(),
            std::thread::current().name().unwrap_or("").to_string(),
        ));
        if std::env::var("CS_INTERACTIVE_POOL").as_deref() == Ok("0") {
            assert!(pool_index.is_none(), "the documented pool-off setting must retain caller placement");
        } else {
            assert!(pool_index.is_some(), "review work must run inside a Rayon pool");
            assert!(thread_name.starts_with("cs-interactive-"), "unexpected review worker: {thread_name}");
        }
        let caller = std::thread::current().id();
        let batch_thread = run_raw_cache_development(false, || std::thread::current().id());
        assert_eq!(batch_thread, caller, "full-cache batch work must keep caller placement");
    }

    #[test]
    fn display_only_reuses_matching_proxy_without_full_or_memory_cache() {
        let source = temp_raw("hit");
        let path = source.to_string_lossy().into_owned();
        let recipe = unique_recipe("hit");
        let rgba = vec![127u8; 64 * 32 * 4];
        let mut stage = std::time::Instant::now();
        let expected = crate::library::write_display_cache_from_rgba(&path, &recipe, 64, 32, &rgba,
            2560, "synthetic.NEF", &mut stage).unwrap();

        let returned = cache_display_only(&source, &recipe);
        assert_eq!(returned, expected);
        assert!(!crate::library::decode_cache_exists(&path, &recipe).unwrap());
        assert!(!super::RAW_EDITOR_CACHE.lock().unwrap().iter()
            .any(|entry| entry.path == path && entry.recipe_key == recipe));

        std::fs::remove_file(returned).unwrap();
        std::fs::remove_file(source).unwrap();
    }

    #[test]
    #[ignore = "requires CULL_RAW_PATH pointing to a real RAW fixture"]
    fn real_raw_display_only_writes_bounded_proxy_only() {
        let source = std::env::var_os("CULL_RAW_PATH").expect("set CULL_RAW_PATH to a real RAW fixture");
        let source = Path::new(&source);
        assert!(source.is_file(), "CULL_RAW_PATH must name a real RAW fixture");
        let path = source.to_string_lossy().into_owned();
        let recipe = unique_recipe("real");

        let proxy = cache_display_only(source, &recipe);
        let dimensions = image::image_dimensions(&proxy).unwrap();
        assert!(dimensions.0.max(dimensions.1) <= 2560, "proxy dimensions were {dimensions:?}");
        let aspect = dimensions.0 as f64 / dimensions.1 as f64;
        assert!((aspect - 1.5).abs() < 0.01, "expected the fixture's 3:2 aspect, got {dimensions:?}");
        assert!(!crate::library::decode_cache_exists(&path, &recipe).unwrap());
        assert!(!super::RAW_EDITOR_CACHE.lock().unwrap().iter()
            .any(|entry| entry.path == path && entry.recipe_key == recipe));

        // This is keyed uniquely for this test, so the returned proxy is the only artifact to remove.
        std::fs::remove_file(proxy).unwrap();
    }
}

#[cfg(test)]
mod export_save_tests {
    use super::{save_export_bytes, unique_dest};
    use std::path::Path;

    #[test]
    fn collision_policies_write_reported_bytes_and_preserve_skipped_output() {
        let dir = std::env::temp_dir().join(format!("cs_collision_{}_{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let original = dir.as_path().join("café.jpg");
        std::fs::write(&original, b"original").unwrap();

        let skipped = save_export_bytes(dir.as_path(), "café.jpg", b"replacement", "skip").unwrap();
        assert_eq!(Path::new(&skipped.path), original);
        assert_eq!(skipped.bytes, 0);
        assert_eq!(std::fs::read(&original).unwrap(), b"original");
        assert_eq!(std::fs::read_dir(dir.as_path()).unwrap().count(), 1);

        for policy in ["suffix", "unknown"] {
            let saved = save_export_bytes(dir.as_path(), "café.jpg", b"new bytes", policy).unwrap();
            assert_ne!(Path::new(&saved.path), original);
            assert_eq!(saved.bytes, 9);
            assert_eq!(std::fs::read(&saved.path).unwrap(), b"new bytes");
            assert_eq!(std::fs::read(&original).unwrap(), b"original");
        }
        assert!(dir.as_path().join("café (2).jpg").exists());
        assert!(dir.as_path().join("café (3).jpg").exists());

        let overwritten = save_export_bytes(dir.as_path(), "café.jpg", b"short", "overwrite").unwrap();
        assert_eq!(Path::new(&overwritten.path), original);
        assert_eq!(overwritten.bytes, 5);
        assert_eq!(std::fs::read(&original).unwrap(), b"short");
        assert_eq!(std::fs::read_dir(dir.as_path()).unwrap().count(), 3);

        let fresh = save_export_bytes(dir.as_path(), "fresh.jpg", b"first", "skip").unwrap();
        assert_eq!(fresh.bytes, 5);
        assert_eq!(std::fs::read(&fresh.path).unwrap(), b"first");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // A batch export must never silently overwrite an existing file — the whole point of the
    // native save path is that nothing disappears without the user hearing about it.
    #[test]
    fn unique_dest_avoids_collisions() {
        let dir = std::env::temp_dir().join(format!("cs_unique_dest_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let first = unique_dest(&dir, "photo_1.0.jpg");
        assert_eq!(first, dir.join("photo_1.0.jpg"));
        std::fs::write(&first, b"x").unwrap();

        let second = unique_dest(&dir, "photo_1.0.jpg");
        assert_eq!(second, dir.join("photo_1.0 (2).jpg"));
        std::fs::write(&second, b"x").unwrap();

        assert_eq!(unique_dest(&dir, "photo_1.0.jpg"), dir.join("photo_1.0 (3).jpg"));

        // Extensionless names keep working.
        std::fs::write(dir.join("noext"), b"x").unwrap();
        assert_eq!(unique_dest(&dir, "noext"), dir.join("noext (2)"));

        // Non-ASCII round-trips (the reason the filename crosses IPC base64-encoded).
        assert_eq!(unique_dest(&dir, "café ☕.jpg"), dir.join("café ☕.jpg"));

        // Path separators are stripped by the caller, not here — confirm the caller's contract.
        assert_eq!(Path::new("../../etc/passwd").file_name().unwrap(), "passwd");

        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod stream_tests {
    use super::{stream_close_at, stream_write_at};
    use std::io::Read;

    fn tmp_dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cs_stream_test_{}_{}", label, std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // The whole reason `pos` is mandatory: a write that lands somewhere OTHER than the current
    // end of the file (mediabunny's mp4-muxer patching a box size after the fact) must land
    // exactly there, not get appended past whatever was already written.
    #[test]
    fn stream_write_at_seeks_before_writing() {
        let dir = tmp_dir("seek");
        let path = dir.join("out.part");
        let mut file = std::fs::File::create(&path).unwrap();
        stream_write_at(&mut file, 0, b"AAAAAAAAAA").unwrap(); // 10 bytes
        stream_write_at(&mut file, 2, b"BB").unwrap(); // patch bytes 2..4, NOT appended at byte 10
        drop(file);
        let mut got = String::new();
        std::fs::File::open(&path).unwrap().read_to_string(&mut got).unwrap();
        assert_eq!(got, "AABBAAAAAA");
        std::fs::remove_dir_all(&dir).ok();
    }

    // Out-of-order writes (a later chunk arriving before an earlier patch, or vice versa) must
    // still land correctly purely by position — this is what makes streaming safe regardless of
    // the order mediabunny's writer happens to call in.
    #[test]
    fn stream_write_at_out_of_order() {
        let dir = tmp_dir("outoforder");
        let path = dir.join("out.part");
        let mut file = std::fs::File::create(&path).unwrap();
        stream_write_at(&mut file, 5, b"XXXXX").unwrap();
        stream_write_at(&mut file, 0, b"YYYYY").unwrap();
        drop(file);
        let mut got = String::new();
        std::fs::File::open(&path).unwrap().read_to_string(&mut got).unwrap();
        assert_eq!(got, "YYYYYXXXXX");
        std::fs::remove_dir_all(&dir).ok();
    }

    // commit:true renames .part to a real, collision-free filename in the SAME directory.
    #[test]
    fn stream_close_commit_renames_part_file() {
        let dir = tmp_dir("commit");
        let part = dir.join("clip.mp4.part");
        std::fs::write(&part, b"hello world").unwrap();
        let result = stream_close_at(&part, "clip.mp4", true).unwrap();
        assert!(!part.exists(), ".part file must be gone after a committed close");
        assert_eq!(result.path, dir.join("clip.mp4").to_string_lossy());
        assert_eq!(result.bytes, 11);
        assert!(std::path::Path::new(&result.path).exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    // A cancelled export (commit:false) must delete the .part file — never leave a half-written
    // file that could be mistaken for a finished export.
    #[test]
    fn stream_close_cancel_deletes_part_file() {
        let dir = tmp_dir("cancel");
        let part = dir.join("clip.mp4.part");
        std::fs::write(&part, b"partial").unwrap();
        let result = stream_close_at(&part, "clip.mp4", false).unwrap();
        assert!(!part.exists(), ".part file must be deleted on cancel");
        assert!(!dir.join("clip.mp4").exists(), "no renamed file should appear on cancel");
        assert_eq!(result.bytes, 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    // A commit onto a directory that ALREADY has a same-named file must not clobber it — same
    // guarantee unique_dest already gives the plain export path.
    #[test]
    fn stream_close_commit_avoids_collision() {
        let dir = tmp_dir("collide");
        std::fs::write(dir.join("clip.mp4"), b"existing").unwrap();
        let part = dir.join("clip.mp4.part");
        std::fs::write(&part, b"new export").unwrap();
        let result = stream_close_at(&part, "clip.mp4", true).unwrap();
        assert_eq!(result.path, dir.join("clip (2).mp4").to_string_lossy());
        assert_eq!(std::fs::read(dir.join("clip.mp4")).unwrap(), b"existing"); // untouched
        assert_eq!(std::fs::read(dir.join("clip (2).mp4")).unwrap(), b"new export");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod raw_editor_cache_budget_tests {
    use super::raw_editor_cache_trim;

    #[test]
    fn trims_oldest_first_until_under_budget_but_keeps_newest() {
        let mut v = vec![100, 100, 100];
        assert_eq!(raw_editor_cache_trim(&mut v, 250), 1);
        assert_eq!(v, vec![100, 100]);
        // a single frame larger than the budget is still kept
        let mut one = vec![900];
        assert_eq!(raw_editor_cache_trim(&mut one, 250), 0);
        // 100MP frames: only the newest survives a 256MB budget
        let mut big = vec![400, 400, 400];
        assert_eq!(raw_editor_cache_trim(&mut big, 256), 2);
        assert_eq!(big, vec![400]);
    }
}

#[cfg(test)]
mod heavy_nr_gate_tests {
    use super::*;
    #[test]
    fn background_work_waits_while_high_nr_runs_and_resumes_after() {
        assert!(!wait_for_heavy_nr_idle(std::time::Duration::from_millis(50)));
        let g = HeavyNrGuard::new();
        assert!(wait_for_heavy_nr_idle(std::time::Duration::from_millis(300)), "must wait while active");
        drop(g);
        assert!(!wait_for_heavy_nr_idle(std::time::Duration::from_millis(50)), "must not wait once released");
    }
}
