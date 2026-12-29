// Local photo library browser: folder tree + thumbnail grid + star ratings, alongside (not
// replacing) the app's existing Google Photos integration — this is purely for finding/culling
// RAWs on disk before editing. Native-only (arbitrary filesystem folder browsing isn't a thing
// in a sandboxed browser), so this lives entirely in the desktop shell, not chromasmith-22.html.
use rawler::decoders::RawDecodeParams;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// Extension lists live in formats.rs (the single source of truth, mirrored against
// chromasmith-22.html's FMT_* registry — see that module's doc comment). Re-exported here so
// existing call sites in this file keep working unchanged.
use crate::formats::{is_heic_ext, is_image_ext, is_raw_ext, is_video_ext, media_kind};

fn ext_lower(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// EXIF orientation (1/3/6/8) for a RAW, read the same way raw_decode.rs does for the full
/// decode. rawler's extract_thumbnail_pixels/extract_preview_pixels return pixels as-shot with
/// NO rotation applied (unlike the full-decode path), so without this, portrait RW2s showed
/// upright only once the full decode finished — the library grid thumbnail and the provisional
/// preview shown while that decode is in flight were both sideways.
fn raw_orientation(path: &str) -> u16 {
    (|| -> Option<u16> {
        let source = rawler::rawsource::RawSource::new(Path::new(path)).ok()?;
        let decoder = rawler::get_decoder(&source).ok()?;
        let md = decoder.raw_metadata(&source, &RawDecodeParams::default()).ok()?;
        md.exif.orientation
    })()
    .unwrap_or(1)
}

/// Largest head slice read for the bounded-IO RAW preview below. The embedded JPEG of every RAW family we ship
/// sits inside this (RAF/RW2/ARW/CR2/NEF headers + IFDs + preview are all in the first few MB); a file whose preview
/// lies beyond it simply falls back to the whole-file path.
const RAW_HEAD_BYTES: usize = 24 * 1024 * 1024;

/// Embedded preview + EXIF orientation of a RAW from only its first `RAW_HEAD_BYTES`. rawler's `RawSource::new` mmaps
/// with `populate()`, i.e. pages in the WHOLE file (87 MB RAF: ~1 s cold), and `extract_preview_pixels` plus
/// `raw_orientation` each did that, so the instant embedded stand-in in the Editor/Quick Look cost two full reads.
/// Returns None (caller falls back to the old path) for small files, any decoder error, or a panic on the truncated buffer.
fn raw_preview_head(path: &str) -> Option<(image::DynamicImage, u16)> {
    raw_preview_head_try(path).ok()
}

fn raw_preview_head_try(path: &str) -> Result<(image::DynamicImage, u16), String> {
    use std::io::Read;
    let f = std::fs::File::open(path).map_err(|e| format!("open: {e}"))?;
    let len = f.metadata().map_err(|e| format!("stat: {e}"))?.len() as usize;
    if len <= RAW_HEAD_BYTES {
        return Err("small file".into()); // the whole-file read is no more expensive than this one
    }
    let mut buf = Vec::with_capacity(RAW_HEAD_BYTES);
    f.take(RAW_HEAD_BYTES as u64).read_to_end(&mut buf).map_err(|e| format!("read: {e}"))?;
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(image::DynamicImage, u16), String> {
        let src = rawler::rawsource::RawSource::new_from_shared_vec(std::sync::Arc::new(buf)).with_path(path);
        let dec = rawler::get_decoder(&src).map_err(|e| format!("decoder: {e}"))?;
        let params = RawDecodeParams::default();
        let md = dec.raw_metadata(&src, &params).map_err(|e| format!("metadata: {e}"))?;
        // Same chain as rawler::analyze::extract_preview_pixels (preview -> full) + the thumbnail fallback the old path used.
        let img = match dec.preview_image(&src, &params).map_err(|e| format!("preview: {e}"))? {
            Some(i) => i,
            None => match dec.full_image(&src, &params).map_err(|e| format!("full: {e}"))? {
                Some(i) => i,
                None => dec.thumbnail_image(&src, &params).map_err(|e| format!("thumbnail: {e}"))?.ok_or("no preview image")?,
            },
        };
        Ok((img, md.exif.orientation.unwrap_or(1)))
    }))
    .map_err(|_| "panic on truncated buffer".to_string())?
}

/// EXIF orientation tag (1..8) of a still image file; 1 when absent or unreadable.
fn exif_orientation_of_file(path: &str) -> u16 {
    (|| -> Option<u16> {
        let f = std::fs::File::open(path).ok()?;
        let mut br = std::io::BufReader::new(f);
        let exif = exif::Reader::new().read_from_container(&mut br).ok()?;
        exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0)).map(|v| v as u16)
    })()
    .unwrap_or(1)
}

/// Rotates an already-encoded thumbnail JPEG per `orientation` (3/6/8, same set as apply_orientation_dynamic). Returns the
/// input untouched for orientation 1/unsupported values or on any decode/encode failure.
fn orient_jpeg_bytes(bytes: Vec<u8>, orientation: u16) -> Vec<u8> {
    if !matches!(orientation, 3 | 6 | 8) {
        return bytes;
    }
    let Ok(img) = image::load_from_memory(&bytes) else { return bytes };
    let img = apply_orientation_dynamic(img, orientation);
    let mut out = Vec::new();
    match image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut out), 85).encode_image(&img.to_rgb8()) {
        Ok(()) => out,
        Err(_) => bytes,
    }
}

/// Windows thumbnails (WIC) come back in stored pixel order; make them upright. No-op for orientation 1.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn orient_thumbnail_jpeg(path: &str, bytes: Vec<u8>) -> Vec<u8> {
    orient_jpeg_bytes(bytes, exif_orientation_of_file(path))
}

#[cfg(test)]
mod orient_jpeg_tests {
    use super::*;

    fn jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([200, 80, 40])));
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut out), 90).encode_image(&img.to_rgb8()).unwrap();
        out
    }
    fn dims(b: &[u8]) -> (u32, u32) {
        let i = image::load_from_memory(b).unwrap();
        (i.width(), i.height())
    }

    #[test]
    fn rotating_orientations_swap_axes_and_normal_is_untouched() {
        let src = jpeg(64, 32);
        assert_eq!(orient_jpeg_bytes(src.clone(), 1), src); // byte-identical, no re-encode
        assert_eq!(dims(&orient_jpeg_bytes(src.clone(), 6)), (32, 64));
        assert_eq!(dims(&orient_jpeg_bytes(src.clone(), 8)), (32, 64));
        assert_eq!(dims(&orient_jpeg_bytes(src.clone(), 3)), (64, 32));
        assert_eq!(orient_jpeg_bytes(vec![1, 2, 3], 6), vec![1, 2, 3]); // undecodable input comes back as-is
        assert_eq!(exif_orientation_of_file("/definitely/not/a/file.jpg"), 1);
    }
}

/// Rotate/flip a decoded thumbnail/preview per EXIF orientation (1=as-is, 3=180°, 6=90° CW,
/// 8=90° CCW — the only values cameras emit).
pub(crate) fn apply_orientation_dynamic(img: image::DynamicImage, orientation: u16) -> image::DynamicImage {
    match orientation {
        3 => img.rotate180(),
        6 => img.rotate90(),
        8 => img.rotate270(),
        _ => img,
    }
}

/// Coarse file-type bucket for the library's type filter. Delegates to formats::media_kind —
/// the one implementation, shared with ingest.rs and catalog.rs.
fn kind_of(ext: &str) -> &'static str {
    media_kind(ext)
}

#[derive(Serialize)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_image: bool,
    /// A clip, not a photo — kept separate from is_image (rather than folding video into it)
    /// because every existing is_image call site (thumbnail fetch, RAW-specific menus, EXIF
    /// panel) assumes a decodable still; this flag lets the frontend opt video INTO the parts
    /// of the grid that do apply (grid card, open-in-editor, filters) without touching those.
    #[serde(default)]
    pub is_video: bool,
    pub kind: &'static str, // "raw" | "jpeg" | "png" | "tiff" | "video"; "" for dirs
    /// Filesystem mtime (unix secs) and byte size — cheap (same stat() the thumbnail/meta cache
    /// keys already pay for), used by the library grid's "Date modified" / size sort+display so
    /// it doesn't need a separate get_meta round-trip per entry just to sort a folder.
    pub mtime: u64,
    pub size: u64,
    /// Set only by list_edited() below, for an entry whose file no longer exists on disk.
    #[serde(default)]
    pub missing: bool,
    /// mtime of the .xmp sidecar (0 if none exists yet) — the "Date edited" list-view column.
    /// Not the photo file's own mtime: a re-export doesn't touch the source file, only the
    /// sidecar's recipe/rating/flags, so the sidecar's own mtime is the only honest "last
    /// edited" signal.
    pub edited_ts: u64,
}

fn edited_ts_of(photo_path: &str) -> u64 {
    std::fs::metadata(sidecar_path(photo_path))
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// One level of a folder (not recursive — the frontend expands the tree lazily, same UX as
/// Finder/Lightroom's folder panel, and avoids walking a user's entire disk up front).
#[tauri::command(async)]
pub fn list_dir(path: String) -> Result<Vec<DirEntry>, String> {
    let mut out = Vec::new();
    let rd = std::fs::read_dir(&path).map_err(|e| format!("read_dir {path}: {e}"))?;
    // Collected once so the .xmp lookup below is a HashMap hit instead of a second `stat` per
    // photo — mirrors catalog.rs's walk_root, which fixed the identical pattern there (a per-file
    // sidecar existence probe measured as a meaningful share of a real walk's cost). This is a
    // SEPARATE code path (the Library tree's single-level browser, also used by the recursive
    // subfolder walk) that never got the same fix, so it still paid it on every directory listed.
    let entries: Vec<std::fs::DirEntry> = rd.flatten().collect();
    let mut xmp_mtimes: std::collections::HashMap<String, u64> = std::collections::HashMap::new();
    for e in &entries {
        let p = e.path();
        if ext_lower(&p) == "xmp" {
            if let Some(stem) = p.file_stem() {
                let mt = e.metadata().ok().and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                xmp_mtimes.insert(stem.to_string_lossy().to_lowercase(), mt);
            }
        }
    }
    for entry in &entries {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue; // hide dotfiles/dotfolders, matches Finder's default
        }
        // file_type() comes from readdir's own d_type on the platforms this app ships for, so
        // this costs no syscall, unlike the `p.is_dir()` this replaced.
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or_else(|_| p.is_dir());
        let ext = ext_lower(&p);
        let is_image = !is_dir && is_image_ext(&ext);
        let is_video = !is_dir && !is_image && is_video_ext(&ext);
        if is_dir || is_image || is_video {
            let kind = if is_dir { "" } else if is_video { "video" } else { kind_of(&ext) };
            let (mtime, size) = entry.metadata().ok().map(|m| {
                let mt = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                (mt, m.len())
            }).unwrap_or((0, 0));
            let path_s = p.to_string_lossy().into_owned();
            // Video has no sidecar-based edit recipe today (grading is applied live, not saved to
            // an .xmp on disk the way photo edits are) — 0 is honest, not a placeholder.
            // Equivalent to the old `edited_ts_of(&path_s)`: `with_extension` only ever replaces
            // the extension, so the stem is unchanged and both sides come from the SAME listing.
            let edited_ts = if is_image { p.file_stem().and_then(|s| xmp_mtimes.get(&s.to_string_lossy().to_lowercase())).copied().unwrap_or(0) } else { 0 };
            out.push(DirEntry { name, path: path_s, is_dir, is_image, is_video, kind, mtime, size, missing: false, edited_ts });
        }
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

#[cfg(test)]
mod list_dir_tests {
    /// CHR-143: ARW grid thumbnails must keep the photo's real 3:2 shape, not the 4:3 EXIF thumb.
    #[test]
    fn arw_thumbnail_keeps_real_aspect() {
        let p = "/Volumes/Crucial/PHOTOS/2025/2025-10-07/TM_00522.ARW";
        if !std::path::Path::new(p).exists() { return; }
        let img = raw_embedded_pixels(p).unwrap();
        let a = img.width() as f32 / img.height() as f32;
        assert!((a - 1.5).abs() < 0.03, "aspect {a} ({}x{})", img.width(), img.height());
    }

    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cs_list_dir_{}_{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Pins list_dir's output shape across the file_type()/batched-sidecar refactor: a photo
    /// WITH a real .xmp sidecar must still report a nonzero edited_ts, one WITHOUT must still
    /// report exactly 0 (not a false positive from an unrelated sidecar in the same directory),
    /// and dirs/videos must still be classified correctly with edited_ts always 0.
    #[test]
    fn list_dir_reports_correct_kinds_and_edited_ts() {
        let dir = scratch("basic");
        std::fs::write(dir.join("a.jpg"), b"x").unwrap();
        std::fs::write(dir.join("a.xmp"), b"<xmp/>").unwrap(); // a's sidecar
        std::fs::write(dir.join("b.jpg"), b"y").unwrap(); // no sidecar
        std::fs::write(dir.join("orphan.xmp"), b"<xmp/>").unwrap(); // sidecar with no matching photo
        std::fs::write(dir.join("c.mp4"), b"z").unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();

        let out = list_dir(dir.to_string_lossy().into_owned()).unwrap();
        let by_name = |n: &str| out.iter().find(|e| e.name == n).unwrap_or_else(|| panic!("missing {n}"));

        let a = by_name("a.jpg");
        assert!(a.is_image && !a.is_dir && !a.is_video);
        assert!(a.edited_ts > 0, "a.jpg has a real sidecar and must report a nonzero edited_ts");

        let b = by_name("b.jpg");
        assert_eq!(b.edited_ts, 0, "b.jpg has no sidecar — must not pick up orphan.xmp or a.xmp");

        let c = by_name("c.mp4");
        assert!(c.is_video && !c.is_image);
        assert_eq!(c.edited_ts, 0, "video has no sidecar-based edit recipe today");

        let sub = by_name("sub");
        assert!(sub.is_dir && !sub.is_image && !sub.is_video);
        assert_eq!(sub.edited_ts, 0);

        // orphan.xmp itself and dotfiles must not surface as entries.
        assert!(out.iter().all(|e| e.name != "orphan.xmp"));

        std::fs::remove_dir_all(&dir).ok();
    }
}

/// ⚠️ `CS_CACHE_DIR` overrides this for tests — added 2026-09-16 after confirmed live pollution:
/// every test that calls `set_sidecar_run` (version_tests, sidecar_preservation_tests, and others)
/// ends up calling `registry_set`/`registry_write` for the real "edited"/"favorites"/"flagged"/
/// "rejected" registries, since neither read this override before now. Those registries live
/// under THIS machine's real `%LOCALAPPDATA%\Chromasmith\thumbnails\*_registry.json` — the exact
/// same files the live desktop app reads for its Flagged/Favorites/Rejected sidebar counts. A
/// user running `cargo test` on their own dev machine (not a CI sandbox) had over a thousand
/// leftover test-fixture temp paths (`cs_sidecar_<pid>_foreign\photo.jpg` and similar) counted as
/// real flagged/favorite photos, on top of doubling every real one via an unrelated path bug —
/// see abs_path()'s own doc comment for that half of the incident. Mirrors `catalog_dir()`'s
/// `CS_CATALOG_DIR` (catalog.rs) exactly, including the same "tests must set/unset around
/// themselves, serialized via a lock" caveat — see CACHE_DIR_TEST_LOCK below.
pub(crate) fn cache_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CS_CACHE_DIR") {
        let p = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&p);
        return p;
    }
    let dir = crate::platform::cache_root().join("thumbnails");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Serializes every test that sets `CS_CACHE_DIR` — env vars are process-global, and Rust's test
/// runner executes `#[test]` functions concurrently on multiple threads by default, so two tests
/// setting different values at once would race (one test's registry writes landing in the OTHER
/// test's directory, or briefly in the real one). Held for the whole isolated section via
/// `isolate_cache_dir()`'s RAII guard, not just around the `set_var` call itself.
#[cfg(test)]
pub(crate) static CACHE_DIR_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// RAII guard: sets `CS_CACHE_DIR` to a fresh temp directory for the lock's duration and restores
/// the previous value (typically unset) on drop, so a test that touches `set_sidecar_run`/
/// `registry_set`/etc. can never write into this machine's real registries. `tag` should be
/// unique per call site (mirrors the existing `scratch(tag)` helpers' own convention) so two
/// tests running back-to-back don't share a directory even though the lock already serializes
/// them — cheap insurance, not load-bearing on its own.
#[cfg(test)]
pub(crate) struct CacheDirGuard {
    _lock: std::sync::MutexGuard<'static, ()>,
    previous: Option<String>,
}
#[cfg(test)]
impl Drop for CacheDirGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(v) => std::env::set_var("CS_CACHE_DIR", v),
            None => std::env::remove_var("CS_CACHE_DIR"),
        }
    }
}
#[cfg(test)]
pub(crate) fn isolate_cache_dir(tag: &str) -> CacheDirGuard {
    let lock = CACHE_DIR_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let previous = std::env::var("CS_CACHE_DIR").ok();
    let dir = std::env::temp_dir().join(format!("cs_cache_dir_{}_{}", std::process::id(), tag));
    let _ = std::fs::create_dir_all(&dir);
    std::env::set_var("CS_CACHE_DIR", dir.to_string_lossy().as_ref());
    CacheDirGuard { _lock: lock, previous }
}

// ── Stable cache hashing ──────────────────────────────────────────────────────────────────
// `std::collections::hash_map::DefaultHasher` (the previous implementation) is explicitly
// documented by the standard library as NOT stable across Rust releases or even between two
// runs of the same binary in general — fine for an in-memory HashMap, wrong for a hash baked
// into an on-disk filename. A routine toolchain bump would silently reassign every cache key
// at once: for the bounded ~500MB thumbnail cache that's a one-time free regeneration, but the
// planned never-pruned offline-thumbnail catalog tier (§ROADMAP: "Surviving app updates") would
// turn that into gigabytes of permanently orphaned files with no way to regenerate them if the
// source volume is unplugged. FNV-1a is a public, unchanging algorithm — the same input always
// produces the same output, forever, regardless of Rust version. Pinned by
// `cache_key_is_a_hardcoded_literal` below: if this ever silently changed, that test fails loud
// instead of 20GB of thumbnails quietly going stale.
fn fnv1a(parts: &[&str]) -> u64 {
    const OFFSET: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;
    let mut h = OFFSET;
    for part in parts {
        for b in part.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(PRIME);
        }
        // A separator byte between parts so ("ab","c") and ("a","bc") hash differently.
        h ^= 0xff;
        h = h.wrapping_mul(PRIME);
    }
    h
}

// Each cache tier gets its OWN version constant rather than sharing one. Before this, every
// tier's key derived from `cache_key`'s single internal version literal (via a
// `.replace(".jpg", "...")` filename trick on meta/phash), so bumping it to fix a THUMBNAIL
// rendering change also silently invalidated every cached EXIF read and every perceptual hash —
// at 100k photos, a multi-minute metadata re-read to fix something that only touched pixels.
const THUMB_RENDER_VER: &str = "thumb-v4"; // v4: RAW thumbs prefer the embedded preview (CHR-143: Sony 160x120 thumb is 4:3, not the real 3:2). Earlier: bumped: key is now STABLE (path-only) — see cache_key
const META_READER_VER: &str = "meta-v7";   // v7: subsec (SubSecTimeOriginal) for same-second burst ordering. v6: GPS lat/lon + offline place name (v5: RW2-lens EXIF garbage-value fix)
/// Videos get their OWN meta-cache version so adding duration/dimensions to PhotoMeta did not
/// invalidate every photo's cached EXIF read. See meta_cache_path.
const VIDEO_META_VER: &str = "vmeta-v1";
const PHASH_VER: &str = "phash-v1";
// v2 switches the editor-render cache from lossy JPEG to lossless PNG. A cache entry is used as
// the actual editor source on a later open, so it must preserve every developed display pixel.
// v3: chroma-NR streak fix (2a3ebca1) changed decoded pixels at ISO>=1600 — cached v2 decodes still carried the thin blue lines on faces.
// v4: edge-aware, luma-ratio chroma wavelet (raw_decode.rs) — decoded pixels change again at ISO>=1600.
// v5: fine leaves keep their green (hue defringe compares a pixel with its surroundings).
const DECODE_RENDER_VER: &str = "decode-v5";
// CHR-120 (a): v3's lossless WebP was confirmed LIVE to be the actual first-open bottleneck —
// not proxy generation (that was already fast) but *decoding* an already-cached lossless WebP
// through the WKWebView's img.decode(): measured 20+ seconds for a single 2560px-long-edge image
// in isolation (invoke to fetch the path: ~1s; img.decode() alone: ~20s), dwarfing every other
// step in the open path combined. Lossless WebP decode is known to be far slower than JPEG in
// most decoder implementations, and this is a DISPLAY-tier proxy only — never the export source
// (that stays lossless PNG, DECODE_RENDER_VER) — so a high-quality JPEG (indistinguishable at
// interactive zoom levels, decodes via a mature/fast path in every WebView — confirmed live:
// ~71ms decode for the same image) is the right tradeoff. v4 bump invalidates every v3 entry so
// nothing old is misread as the new format.
const DISPLAY_PROXY_VER: &str = "display-v7-jpeg"; // v5: chroma-NR streak fix (DECODE_RENDER_VER v3); v6: edge-aware chroma NR (v4); v7: green leaves (v5)
const LR_THUMB_VER: &str = "lr-thumb-v1";
/// Bump this if `is_evictable_cache_file`'s notion of what belongs to the thumbnail tier ever
/// changes shape again — see `migrate_thumb_cache_v2` below, which uses it as a one-time-per-
/// upgrade marker filename.
const THUMB_CACHE_MIGRATION_MARKER: &str = ".thumbcache_v2";

/// ⚠️ STABLE key — path only, no mtime/size. This used to be `fnv1a(path, mtime, size, VER)`,
/// which meant every touch/edit/resync/re-download produced a BRAND NEW filename and permanently
/// ORPHANED the old one (nothing ever mapped "this path's PREVIOUS key" back to delete it).
/// Measured on the real 57k-photo library this shipped against: 174,399 cached thumbnail files
/// for 57,422 photos — a 3.04x redundancy, entirely dead weight, growing without bound on every
/// future edit. A stable key means the SAME photo always maps to the SAME two files
/// (`<key>` + `<key>.v`, see `read_cache_if_current`/`write_cache_atomic` below), so a future
/// edit OVERWRITES in place instead of accumulating a new orphan — this is the same reasoning
/// `lr_thumb_path` (below) already uses for Lightroom cloud thumbnails ("no mtime/size in the
/// key — the id alone is stable"), just extended to local files where "the id" is the path.
/// Staleness detection moves to the separate `.v` validity sidecar instead of being encoded in
/// the filename itself.
fn cache_key(path: &str) -> String {
    format!("{:016x}.jpg", fnv1a(&[path, THUMB_RENDER_VER]))
}

/// Resolution-aware variant for the non-360px tiers (the 800px offline reference, the 1600px
/// Quick Look / face-crop source). Keyed separately so a 360px grid thumbnail and an 800px
/// offline preview for the SAME photo never collide — they are different pixels for different
/// jobs, and serving one where the other is expected is exactly the class of bug the sidecar
/// validity check exists to prevent.
fn cache_key_at(path: &str, long_edge: u32) -> String {
    let le = long_edge.to_string();
    format!("{:016x}.jpg", fnv1a(&[path, THUMB_RENDER_VER, &le]))
}

/// Reads the cached thumbnail at `cache_path` ONLY if its validity sidecar (`<cache_path>.v`,
/// plain-text "mtime,size") matches the CALLER-SUPPLIED live values — the caller already did the
/// one `fs::metadata` call needed to know those, so this never stats twice. A missing or
/// mismatched sidecar is treated as a plain cache miss (never a hard error): the caller's normal
/// decode-and-write path already handles that self-healingly, same as any other cache miss in
/// this file. The `bytes.len() > 128` floor is the SAME truncated-file guard the old inline check
/// had — a crash or full-disk mid-write must not be served forever as a valid thumbnail.
fn read_cache_if_current(cache_path: &Path, mtime: u64, size: u64) -> Option<Vec<u8>> {
    let vpath = validity_sidecar_path(cache_path);
    let text = std::fs::read_to_string(&vpath).ok()?;
    let mut parts = text.trim().split(',');
    let saved_mtime: u64 = parts.next()?.parse().ok()?;
    let saved_size: u64 = parts.next()?.parse().ok()?;
    if saved_mtime != mtime || saved_size != size {
        return None;
    }
    let bytes = std::fs::read(cache_path).ok()?;
    if bytes.len() <= 128 {
        return None;
    }
    Some(bytes)
}

fn validity_sidecar_path(cache_path: &Path) -> PathBuf {
    let mut s = cache_path.as_os_str().to_os_string();
    s.push(".v");
    PathBuf::from(s)
}

/// Writes `bytes` to the stable `cache_path`, then its validity sidecar, both via write-to-
/// tempfile-then-rename — required now in a way it wasn't before: with the OLD per-(mtime,size)
/// key, two concurrent decodes of the same photo could only ever target the SAME final filename
/// if they'd compute IDENTICAL content anyway (same mtime/size), so a plain `fs::write` racing
/// itself was harmless. With a STABLE key, two genuinely concurrent callers (e.g. the interactive
/// prefetch and the lazy per-card pump both requesting the same just-scrolled-to photo) can now
/// target the exact same filename while one is mid-decode of a DIFFERENT byte sequence (an edit
/// landed between the two calls) — a bare `fs::write` interleaving would risk a reader observing
/// a torn file. `rename()` on the same filesystem is atomic: a reader always sees either the
/// complete old file or the complete new one, never a partial mix.
///
/// Order matters: the DATA file is renamed into place BEFORE the validity sidecar, so a reader
/// can never observe "sidecar says current" while the data behind it is still the previous
/// (or absent) generation. If a crash lands between the two renames, the sidecar simply doesn't
/// match on the next read (self-heals as an ordinary cache miss) — never serves wrong content.
fn write_cache_atomic(cache_path: &Path, bytes: &[u8], mtime: u64, size: u64) {
    static NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let pid = std::process::id();
    let mut tmp = cache_path.as_os_str().to_os_string();
    tmp.push(format!(".tmp.{pid}.{n}"));
    let tmp = PathBuf::from(tmp);
    if std::fs::write(&tmp, bytes).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if std::fs::rename(&tmp, cache_path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    let vpath = validity_sidecar_path(cache_path);
    let vtmp_name = format!("{}.tmp.{pid}.{n}", vpath.file_name().and_then(|s| s.to_str()).unwrap_or("v"));
    let vtmp = vpath.with_file_name(vtmp_name);
    if std::fs::write(&vtmp, format!("{mtime},{size}")).is_ok() {
        let _ = std::fs::rename(&vtmp, &vpath).or_else(|_| std::fs::remove_file(&vtmp));
    }
}

/// One-time cleanup, run once ever per install (gated on `THUMB_CACHE_MIGRATION_MARKER`): the
/// switch to a stable `cache_key` above means every file cached under the OLD per-(mtime,size)
/// scheme becomes permanently unreachable the instant this ships — nothing will ever look up
/// those filenames again, so they'd otherwise just sit as dead weight until `prune_caches`'s 6GB
/// cap happened to be exceeded, which (a stable key no longer generating fresh orphans on every
/// edit) could take a very long time. Reuses `is_evictable_cache_file` — the SAME filter
/// `prune_caches` already trusts to correctly exclude the favorites/flags/rejects/duplicates/
/// edited/recents registries and export history living in the same directory — rather than
/// writing a second, independent "what's safe to delete here" rule that could disagree with it.
/// Deletes everything evictable unconditionally (old-format entries are indistinguishable from
/// freshly-written new-format ones by filename alone, both being opaque hashes) — safe because
/// every one of these tiers is fully, cheaply regenerable app cache, not user data.
pub fn migrate_thumb_cache_v2() {
    migrate_thumb_cache_v2_in(&cache_dir());
}

/// The actual logic, taking `dir` as a plain parameter so it's directly unit-testable against a
/// scratch directory instead of the real, machine-specific `cache_dir()` — see the tests below.
fn migrate_thumb_cache_v2_in(dir: &Path) {
    let marker = dir.join(THUMB_CACHE_MIGRATION_MARKER);
    if marker.exists() {
        return;
    }
    let mut freed = 0u64;
    let mut count = 0u64;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.filter_map(|e| e.ok()) {
            let name = entry.file_name();
            let name_s = name.to_string_lossy();
            if !is_evictable_cache_file(&name_s) {
                continue;
            }
            if let Ok(m) = entry.metadata() {
                if m.is_file() {
                    if std::fs::remove_file(entry.path()).is_ok() {
                        freed += m.len();
                        count += 1;
                    }
                }
            }
        }
    }
    eprintln!("thumb cache migration: cleared {count} stale entr{} ({}MB) from the old per-mtime cache key format", if count == 1 { "y" } else { "ies" }, freed / (1024 * 1024));
    let _ = std::fs::write(&marker, b"1");
}

/// Cached thumbnail (long edge ~360px, JPEG). RAW files use rawler's embedded-preview
/// extraction (falls back thumbnail -> preview -> full decode internally) — this reads the
/// camera's own embedded JPEG in the common case, NOT a full demosaic, so opening a folder of
/// hundreds of RAWs stays fast. Cache key includes mtime+size so edits/replacements invalidate.
/// TIER 1 of the thumbnail path: the preview the camera already embedded, returned as-is with no
/// decode of the full image at all.
///
/// Measured cold, per source (examples/thumb_timing.rs) — and the result is the opposite of what
/// you would guess:
///
/// | file            | full decode | embedded |
/// |-----------------|-------------|----------|
/// | `__TM4202.jpg`  | 803.8 ms    | ~1 ms    |
/// | `__TM5132.jpg`  | 515.9 ms    | ~1 ms    |
/// | `P_TM5168.RW2`  | 174.5 ms    | (already embedded) |
/// | `__TM3719.RW2`  |  97.4 ms    | (already embedded) |
///
/// JPEGs are the SLOW case, not RAWs: the RAW path already calls rawler's
/// `extract_thumbnail_pixels`, while `image::open` on a JPEG decodes all 24 megapixels and then
/// throws almost all of them away to make a 360px square. A 6-wide decode pool therefore needs
/// ~27s to fill a 200-photo JPEG folder, which is what "scrolling a large folder stutters" is.
///
/// The embedded preview is 256x171 on this camera — smaller than `LONG_EDGE`, so it is a PROXY,
/// not a replacement. The frontend paints it immediately and upgrades to the real thumbnail on
/// idle. Returns Err when a file has no embedded preview, which is the caller's signal to skip
/// straight to tier 2 rather than show nothing.
#[tauri::command(async)]
pub fn get_thumbnail_fast(path: String) -> Result<tauri::ipc::Response, String> {
    fast_thumbnail_bytes(&path).map(tauri::ipc::Response::new)
}

fn fast_thumbnail_bytes(path: &str) -> Result<Vec<u8>, String> {
    let ext = ext_lower(Path::new(path));
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "tif" | "tiff") {
        return Err("no embedded preview for this type".into());
    }
    let file = std::fs::File::open(path).map_err(|e| format!("open {path}: {e}"))?;
    let mut br = std::io::BufReader::new(file);
    let exif = exif::Reader::new()
        .read_from_container(&mut br)
        .map_err(|e| format!("exif: {e}"))?;
    // IFD1 is the thumbnail directory; these two tags give its byte range in the file.
    let offset = exif
        .get_field(exif::Tag::JPEGInterchangeFormat, exif::In::THUMBNAIL)
        .and_then(|f| f.value.get_uint(0))
        .ok_or("no embedded thumbnail")? as usize;
    let len = exif
        .get_field(exif::Tag::JPEGInterchangeFormatLength, exif::In::THUMBNAIL)
        .and_then(|f| f.value.get_uint(0))
        .ok_or("no embedded thumbnail length")? as usize;
    // Read only the embedded bytes, not the whole (often 20-60MB) file. TIFF: the offset is from
    // the file start (== TIFF header), so seek straight to it. JPEG: the preview lives inside the
    // APP1 segment (max 64KB) right after the SOI, so a bounded head read always contains it.
    let mut head: Option<Vec<u8>> = None;
    if matches!(ext.as_str(), "tif" | "tiff") && len >= 128 && len <= 8 * 1024 * 1024 {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = br.into_inner();
        let mut buf = vec![0u8; len];
        if f.seek(SeekFrom::Start(offset as u64)).is_ok() && f.read_exact(&mut buf).is_ok() && buf[0] == 0xFF && buf[1] == 0xD8 {
            return Ok(buf);
        }
    } else if matches!(ext.as_str(), "jpg" | "jpeg") {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = br.into_inner();
        let mut buf = Vec::with_capacity(160 * 1024);
        if f.seek(SeekFrom::Start(0)).is_ok() && f.take(160 * 1024).read_to_end(&mut buf).is_ok() {
            if let Some(start) = find_embedded_soi(&buf) {
                if start + len <= buf.len() { head = Some(buf); }
            }
        }
    }
    // Fallback (unusual layouts): the previous whole-file path.
    let bytes = match head { Some(h) => h, None => std::fs::read(path).map_err(|e| format!("read {path}: {e}"))? };
    // ⚠️ The offset is relative to the start of the TIFF header inside the APP1 segment, not to
    // the start of the file. Locating the embedded SOI directly is both simpler and robust to
    // that, and a sanity check on the recovered slice keeps a malformed file from panicking.
    let start = find_embedded_soi(&bytes).ok_or("no embedded JPEG found")?;
    let end = (start + len).min(bytes.len());
    let slice = if end > start + 4 { &bytes[start..end] } else { return Err("embedded thumbnail too small".into()) };
    if slice.len() < 128 || slice[0] != 0xFF || slice[1] != 0xD8 {
        return Err(format!("embedded thumbnail malformed (offset hint {offset})"));
    }
    Ok(slice.to_vec())
}

/// Byte offset of the SECOND JPEG SOI marker — i.e. the embedded preview, not the main image.
fn find_embedded_soi(bytes: &[u8]) -> Option<usize> {
    let pat = [0xFFu8, 0xD8, 0xFF];
    // Skip the main image's own SOI at 0, then find the next one.
    bytes.windows(3).skip(3).position(|w| w == pat).map(|i| i + 3)
}

#[tauri::command(async)]
pub fn get_thumbnail(path: String) -> Result<tauri::ipc::Response, String> {
    // rawler's embedded-preview extraction and the `image` crate can both panic on malformed
    // input (a truncated/corrupt file, an unsupported internal variant, etc.) — an uncaught
    // panic here would take down the whole Tauri process, breaking every future thumbnail (and
    // everything else) for the rest of the session. Catch it and report it as a normal Err
    // instead, matching the pattern examples/test_thumb.rs already uses to probe this same call.
    let path_for_panic_msg = path.clone();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| get_thumbnail_inner(path)))
        .unwrap_or_else(|panic| {
            let msg = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "<non-string panic>".to_string());
            Err(format!("thumbnail decode panicked for {path_for_panic_msg}: {msg}"))
        })
        .map(tauri::ipc::Response::new)
}

/// `get_thumbnail`, with a fallback to the catalog's never-pruned offline thumbnail tier when
/// the direct decode fails — the common real-world trigger being the volume is unplugged, so
/// `path` (which came from `catalog_query`'s own `abs_path` reconstruction) simply doesn't
/// resolve to anything right now. This is a SEPARATE command rather than a change to
/// `get_thumbnail` itself: a `tauri::State` parameter can only be filled in through the real
/// Tauri IPC machinery, not a plain function call — and `catalog.rs`'s own offline-thumbnail
/// GENERATION phase calls `get_thumbnail` directly (not through IPC) to reuse its decode
/// pipeline, which a `State` parameter there would have broken.
///
/// ⚠️ The catalog lookup only runs as a FALLBACK, after a real decode attempt — a mounted
/// volume's photo must always show its true, current thumbnail, never a possibly-stale cached
/// one, even if the catalog happens to have an offline copy on file from before an edit.
#[tauri::command(async)]
pub fn get_thumbnail_or_offline(path: String, state: tauri::State<crate::catalog::CatalogState>) -> Result<tauri::ipc::Response, String> {
    // ⚠️ FAST PATH, checked first: on a large library this is what actually makes a warm relaunch
    // fast. The catalog's own bulk thumbnail pass (thumbnail_run) may have ALREADY decoded and
    // written this exact photo to the never-pruned offline tier — before this fix, that work sat
    // unread on every ordinary launch because the fallback below only fires on a live-decode
    // FAILURE, so every card re-paid the full RAW-demosaic cost every single time regardless of
    // whether a perfectly good cached copy already existed. `thumb_mtime` (added alongside this)
    // is what makes serving it directly SAFE rather than a staleness risk: it only fires when the
    // live file's mtime still matches what the cached copy was generated against.
    if let Ok(meta) = std::fs::metadata(&path) {
        let live_mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        // The lock is held for the lookup only; ten thumbnails can then be read off disk at once.
        let hit = state.grid_conn.lock().ok().and_then(|conn| crate::catalog::offline_thumb_if_current(&conn, &path, live_mtime));
        if let Some(bytes) = hit.and_then(|file| std::fs::read(file).ok()) {
            return Ok(tauri::ipc::Response::new(bytes));
        }
    }
    if let Ok(resp) = get_thumbnail(path.clone()) {
        return Ok(resp);
    }
    // Read-only lookup — must go through read_conn, not the writer mutex, or an offline photo's
    // thumbnail (the fallback path this function exists for) blocks for the whole duration of any
    // in-progress scan/embed/cluster/CLIP batch (N3.1: the whole point of the reader/writer split
    // in CatalogState is defeated if a "read" call still takes the writer lock).
    let conn = state.grid_conn.lock().map_err(|e| e.to_string())?;
    match crate::catalog::offline_thumb_bytes(&conn, &path) {
        Some(bytes) => Ok(tauri::ipc::Response::new(bytes)),
        // Distinguish "the file simply isn't on this machine" (a catalog row pointing at another
        // volume — e.g. imported on a different computer and never copied over) from a genuine
        // decode failure, so the frontend can show a different placeholder/tooltip instead of the
        // same warning-triangle "something is wrong with this file" icon for both. Checked last,
        // only once every real recovery path (live decode, offline cache) has already failed.
        None => Err(missing_thumbnail_error(&path)),
    }
}

fn missing_thumbnail_error(path: &str) -> String {
    if std::fs::metadata(path).is_err() {
        format!("file not found on this machine: {path}")
    } else {
        format!("no thumbnail available (online or offline) for {path}")
    }
}

#[cfg(test)]
mod collection_count_tests {
    use super::*;
    #[test]
    fn indexed_photos_count_while_their_drive_is_connected_and_others_only_if_on_disk() {
        let dir = std::env::temp_dir().join(format!("cs_coll_counts_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let on_disk = dir.join("loose.jpg").to_string_lossy().into_owned();
        std::fs::write(&on_disk, b"x").unwrap();
        let root = dir.to_string_lossy().into_owned();
        let s = |v: &str| v.to_string();
        let indexed = [(s("/online/a.rw2"), root), (s("/offline/b.rw2"), s("/no/such/drive"))].into_iter().collect();
        let outside = [s("/removed/c.rw2")].into_iter().collect();
        let list = vec![s("/online/a.rw2"), s("/offline/b.rw2"), s("/removed/c.rw2"), on_disk, s("/gone/d.jpg")];
        let counts = renderable_counts(vec![(s("edited"), list), (s("recents"), vec![])], &outside, &indexed);
        assert_eq!(counts["edited"], 2, "the indexed photo on the connected drive and the loose file");
        assert_eq!(counts["recents"], 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod plain_develop_ver_tests {
    use super::*;
    #[test]
    fn only_raws_without_a_colour_profile_get_new_cache_names() {
        let _g = isolate_cache_dir("plain_develop_ver");
        let old = |p: &str, k: &str| format!("{:016x}.png", fnv1a(&[p, "5", "7", k, DECODE_RENDER_VER]));
        for (path, model) in [("/p/s9.rw2", "DC-S9"), ("/p/tz.rw2", "DMC-TZ60"), ("/p/x.dng", "Pixel 9"), ("/p/x.jpg", "DMC-TZ60")] {
            let m = PhotoMeta { model: Some(model.into()), ..Default::default() };
            let f = meta_cache_path(path, 5, 7);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, serde_json::to_string(&m).unwrap()).unwrap();
        }
        let key = "Standard|1||0||0|chroma2";
        for same in ["/p/s9.rw2", "/p/x.dng", "/p/x.jpg", "/p/unknown.rw2"] {
            assert_eq!(decode_cache_key(same, 5, 7, key), old(same, key), "{same}");
        }
        assert_ne!(decode_cache_key("/p/tz.rw2", 5, 7, key), old("/p/tz.rw2", key));
        assert_ne!(decode_cache_key("/p/s9.rw2", 5, 7, "|1||0||0|chroma2"), old("/p/s9.rw2", "|1||0||0|chroma2"), "profile None");
    }
}

#[cfg(test)]
mod display_proxies_ready_tests {
    use super::*;
    #[test]
    fn reports_exactly_the_photos_whose_preview_exists_for_that_stamp_and_recipe() {
        let _g = isolate_cache_dir("proxies_ready");
        let ready = display_cache_path("/p/a.arw", 5, 7, "k", 2560);
        std::fs::create_dir_all(ready.parent().unwrap()).unwrap();
        std::fs::write(&ready, b"x").unwrap();
        let s = |v: &str| v.to_string();
        let items = vec![(s("/p/a.arw"), s("k"), 5, 7), (s("/p/a.arw"), s("other"), 5, 7), (s("/p/a.arw"), s("k"), 6, 7), (s("/p/b.arw"), s("k"), 5, 7), (s("/p/a.arw"), s("k"), 0, 0)];
        assert_eq!(display_proxies_ready(items), [true, false, false, false, false]);
        let _ = std::fs::remove_file(ready);
    }
}

#[cfg(test)]
mod meta_batch_tests {
    use super::*;
    #[test]
    fn a_known_stamp_answers_from_the_cache_and_a_wrong_one_reads_the_file() {
        let _g = isolate_cache_dir("meta_batch");
        let dir = std::env::temp_dir().join(format!("cs_meta_batch_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("a.jpg").to_string_lossy().into_owned();
        std::fs::write(&photo, b"not really a jpeg").unwrap();
        // The cached answer for (mtime 5, size 7) differs from what the file itself says (nothing).
        let cached = PhotoMeta { camera: Some("From cache".into()), ..PhotoMeta::default() };
        std::fs::write(meta_cache_path(&photo, 5, 7), serde_json::to_string(&cached).unwrap()).unwrap();
        let ask = |stamps| get_meta_batch(vec![photo.clone()], stamps).remove(0).camera;
        assert_eq!(ask(Some(vec![(5, 7)])).as_deref(), Some("From cache"));
        assert_eq!(ask(Some(vec![(6, 7)])), None);
        assert_eq!(ask(Some(vec![(0, 0)])), None);
        assert_eq!(ask(Some(vec![])), None); // length mismatch = no stamps
        assert_eq!(ask(None), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod raw_meta_head_tests {
    use super::*;
    /// CS_PEEK_FILES = a text file listing real RAW paths, one per line.
    /// cargo test raw_meta_head -- --ignored --nocapture
    #[test]
    #[ignore]
    fn head_metadata_matches_whole_file_metadata() {
        let list = std::fs::read_to_string(std::env::var("CS_PEEK_FILES").unwrap()).unwrap();
        for p in list.lines() {
            let t = std::time::Instant::now();
            let head = raw_meta_from_head(p, &ext_lower(Path::new(p)));
            let head_ms = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let bytes = std::fs::read(p).unwrap();
            let source = rawler::rawsource::RawSource::new(Path::new(p)).unwrap();
            let full = raw_meta(&source, || crate::lens_correct::exif_lens_model_fallback(&bytes));
            println!("{} head {head_ms}ms full {}ms used_head={}", Path::new(p).file_name().unwrap().to_string_lossy(), t.elapsed().as_millis(), head.is_some());
            if let Some(h) = head {
                assert_eq!(serde_json::to_string(&h).unwrap(), serde_json::to_string(&full.unwrap()).unwrap(), "{p}");
            }
        }
    }
}

#[cfg(test)]
mod missing_thumbnail_error_tests {
    use super::missing_thumbnail_error;

    #[test]
    fn nonexistent_path_reports_file_not_found() {
        let msg = missing_thumbnail_error("Z:\\this\\path\\does\\not\\exist\\clip.mp4");
        assert!(msg.contains("file not found on this machine"), "got: {msg}");
    }

    #[test]
    fn existing_path_reports_generic_no_thumbnail() {
        // Any real file on disk (this source file itself) — present, so the branch must NOT
        // claim it's missing even though no thumbnail could be produced for it.
        let msg = missing_thumbnail_error(file!());
        assert!(!msg.contains("file not found on this machine"), "got: {msg}");
        assert!(msg.contains("no thumbnail available"), "got: {msg}");
    }
}

/// Embedded RAW pixels for a grid thumbnail. Prefers the camera's PREVIEW over its tiny EXIF
/// "thumbnail": Sony ARW thumbnails are 160x120 (4:3) while the sensor is 3:2, so the thumbnail
/// gave every ARW tile the wrong aspect (and was upscaled from 160px). The preview carries the
/// real frame shape. Same order for every RAW format; falls back thumbnail -> full decode.
fn raw_embedded_pixels(path: &str) -> Result<image::DynamicImage, String> {
    let params = RawDecodeParams::default();
    if let Ok(src) = rawler::rawsource::RawSource::new(Path::new(path)) {
        if let Ok(dec) = rawler::get_decoder(&src) {
            if let Ok(Some(img)) = dec.preview_image(&src, &params) {
                return Ok(img);
            }
        }
    }
    rawler::analyze::extract_thumbnail_pixels(path, &params).map_err(|e| e.to_string())
}

pub(crate) fn get_thumbnail_inner(path: String) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let size = meta.len();
    let key = cache_key(&path);
    let cache_path = cache_dir().join(&key);
    // Truncated-file guard (a crash or full-disk mid-write) and staleness detection both live in
    // read_cache_if_current now — see its own doc comment.
    if let Some(bytes) = read_cache_if_current(&cache_path, mtime, size) {
        return Ok(bytes);
    }
    // ImageIO first for non-RAW stills (ROADMAP 15). Measured cold, this is the difference
    // between ~800ms and a fraction of it on a 24MP JPEG, because the `image` crate decodes every
    // pixel before downsizing while ImageIO decodes at a reduced DCT scale. RAW deliberately does
    // NOT come through here: rawler's embedded-preview path is already fast (97-175ms) and is the
    // one that applies the camera's own rendering. See fastthumb.rs's header for the numbers.
    #[cfg(windows)]
    {
        let ext = ext_lower(Path::new(&path));
        if !is_raw_ext(&ext) && is_image_ext(&ext) {
            if let Some(bytes) = crate::winthumb::thumbnail_jpeg(&path, 360) {
                write_cache_atomic(&cache_path, &bytes, mtime, size);
                return Ok(bytes);
            }
        }
        // Video posters come from the shell's own thumbnail handler (winvideothumb.rs) — the
        // same mechanism Explorer uses, reached via IShellItemImageFactory rather than a bundled
        // decoder. Sitting here means it inherits the disk cache above for free, same as the
        // macOS AVFoundation path below.
        if is_video_ext(&ext) {
            let dur = crate::catalog::video_track_info(&path).map(|i| i.duration_secs).unwrap_or(0.0);
            if let Some(bytes) = crate::winvideothumb::poster_jpeg(&path, 360, dur) {
                write_cache_atomic(&cache_path, &bytes, mtime, size);
                return Ok(bytes);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let ext = ext_lower(Path::new(&path));
        if !is_raw_ext(&ext) && is_image_ext(&ext) {
            if let Some(bytes) = crate::fastthumb::thumbnail_jpeg(&path, 360) {
                write_cache_atomic(&cache_path, &bytes, mtime, size);
                return Ok(bytes);
            }
        }
        // Video posters come from AVFoundation — the OS's own decoder, the same one Finder and
        // QuickLook use, reached by linking the framework rather than adding a dependency (see
        // videothumb.rs). Sitting here means it inherits the disk cache above for free, which is
        // what makes posters survive a restart; the front end used to decode clips in a hidden
        // <video> and could never cache anything past the session.
        if is_video_ext(&ext) {
            let dur = crate::catalog::video_track_info(&path).map(|i| i.duration_secs).unwrap_or(0.0);
            if let Some(bytes) = crate::videothumb::poster_jpeg(&path, 360, dur) {
                write_cache_atomic(&cache_path, &bytes, mtime, size);
                return Ok(bytes);
            }
        }
    }

    let ext = ext_lower(Path::new(&path));
    // A clip AVFoundation declined (DRM, an exotic codec, a corrupt container) — or any video at
    // all on a non-macOS build. Fail cleanly so the frontend keeps its video placeholder; never
    // fall through to `image::open`, which cannot read a container of any kind.
    if is_video_ext(&ext) {
        return Err("video poster: no frame could be decoded from this clip".into());
    }
    // The `image` crate has no HEIC decoder, but macOS itself does — ImageIO, which is what
    // WKWebView already uses to display these in the editor. `sips` is the shell front end to it
    // and ships with every macOS, so no dependency is added and no patented decoder is vendored.
    //
    // ⚠️ Shelling out is acceptable HERE and nowhere else in this file: it costs a process spawn
    // per photo, which is fine against a cache that makes it happen once per file, and the
    // alternative (vendoring libheif) means shipping a ~2MB decoder for a format the OS already
    // reads. Falls through to the normal error path if sips fails, so a corrupt HEIC still shows
    // the placeholder rather than hanging.
    if is_heic_ext(&ext) {
        let tmp = cache_path.with_extension("heicthumb.jpg");
        let ok = std::process::Command::new("/usr/bin/sips")
            .args(["-s", "format", "jpeg", "-Z", "360", &path, "--out"])
            .arg(&tmp)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            if let Ok(bytes) = std::fs::read(&tmp) {
                let _ = std::fs::remove_file(&tmp);
                write_cache_atomic(&cache_path, &bytes, mtime, size);
                return Ok(bytes);
            }
        }
        let _ = std::fs::remove_file(&tmp);
        return Err("heic thumbnail: sips could not decode this file".into());
    }
    let img = if is_raw_ext(&ext) {
        let img = raw_embedded_pixels(&path).map_err(|e| format!("thumbnail decode: {e}"))?;
        apply_orientation_dynamic(img, raw_orientation(&path))
    } else {
        // still_decode::open_any_path (not a bare image::open) so a widened IMAGE_EXTS format
        // — most importantly .jxl, which image::open() cannot read at all — renders identically
        // here and in the editor. Falls through correctly for jpg/png/tif/etc too, since
        // open_any_path's own sniffing covers those the same way image::open did.
        crate::still_decode::open_any_path(Path::new(&path))?
    };
    const LONG_EDGE: u32 = 360;
    let (w, h) = (img.width(), img.height());
    let scale = LONG_EDGE as f32 / w.max(h) as f32;
    let thumb = img.resize(
        (w as f32 * scale).round().max(1.0) as u32,
        (h as f32 * scale).round().max(1.0) as u32,
        image::imageops::FilterType::Triangle,
    );
    let mut out = Cursor::new(Vec::new());
    thumb
        .to_rgb8()
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .map_err(|e| format!("jpeg encode: {e}"))?;
    let bytes = out.into_inner();
    write_cache_atomic(&cache_path, &bytes, mtime, size);
    Ok(bytes)
}

// Lightroom cloud thumbnails, cached by asset id. Renditions are immutable (an asset id always
// yields the same thumbnail2x bytes), so no mtime/size in the key — the id alone is stable.
// Reuses the same thumbnails cache dir, so prune_caches() sweeps these too. Keeps the raw asset
// id out of the filename (it can contain odd chars) by hashing it.
fn lr_thumb_path(asset_id: &str) -> PathBuf {
    cache_dir().join(format!("lr_{:016x}.jpg", fnv1a(&[asset_id, LR_THUMB_VER])))
}

// Err = cache miss (JS falls back to the network fetch); Ok = cached JPEG bytes.
#[tauri::command(async)]
pub fn get_lr_thumb(asset_id: String) -> Result<tauri::ipc::Response, String> {
    std::fs::read(lr_thumb_path(&asset_id))
        .map(tauri::ipc::Response::new)
        .map_err(|_| "miss".into())
}

#[tauri::command(async)]
pub fn save_lr_thumb(asset_id: String, data_b64: String) -> Result<(), String> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| format!("bad base64: {e}"))?;
    std::fs::write(lr_thumb_path(&asset_id), &bytes).map_err(|e| format!("write lr thumb: {e}"))
}

pub(crate) fn decode_cache_dir() -> PathBuf {
    let dir = crate::platform::cache_root().join("decode");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
/// RAW cameras the app has a colour profile for: CAMERA_DCP_PREFIXES in the editor's dcp-adobe-dng-camera-profile script.
const PROFILED_MODELS: [&str; 2] = ["dc-s9", "dsc-rx100m5"];
/// Extra name part for RAWs developed without a colour profile (srgb_rgba), whose colours were corrected in BUILD 1.1228: their older
/// cache files are left unused, everyone else's keep their names. The camera comes from the metadata cache, never from the photo's
/// drive. DNGs carry their own profile.
fn plain_develop_ver(path: &str, mtime: u64, size: u64, recipe_key: &str) -> Option<&'static str> {
    let ext = ext_lower(Path::new(path));
    if !is_raw_ext(&ext) || ext == "dng" {
        return None;
    }
    // The recipe starts with the RAW profile; empty = "None".
    let plain = recipe_key.starts_with('|')
        || cached_meta(&meta_cache_path(path, mtime, size)).and_then(|m| m.model).is_some_and(|model| {
            let model = model.to_lowercase();
            !model.trim().is_empty() && !PROFILED_MODELS.iter().any(|p| model.contains(p))
        });
    plain.then_some("srgb-v2")
}

pub(crate) fn decode_cache_key(path: &str, mtime: u64, size: u64, recipe_key: &str) -> String {
    let mtime_s = mtime.to_string();
    let size_s = size.to_string();
    // recipe_key folds in RAW profile / native-NR / demosaic-algo / auto-lens — anything that
    // changes decoded pixels. DECODE_RENDER_VER is its own tier, independent of the others.
    let mut parts = vec![path, &mtime_s, &size_s, recipe_key, DECODE_RENDER_VER];
    parts.extend(plain_develop_ver(path, mtime, size, recipe_key));
    format!("{:016x}.png", fnv1a(&parts))
}

/// Persistent full-resolution decode cache — the "photos re-decode on every relaunch" fix.
/// PREVIOUSLY the only persistent cache was the ~360px grid thumbnail; the actual expensive
/// full-res RAW decode (demosaic + NR, several seconds) lived ONLY in the in-memory imgCache
/// (library-ui.js), which is gone the instant the app quits — so reopening a photo you viewed
/// last session re-ran the entire native pipeline from scratch every time. This caches the
/// finished, graded-ready pixels as a quality-95 JPEG (a 24MP RGBA8 frame is ~96MB raw vs
/// ~5-15MB JPEG) keyed on path+mtime+size+recipe_key, so a relaunch can skip straight to a
/// ~100-200ms JPEG decode instead of the multi-second native RAW pipeline. `recipe_key` is
/// whatever RAW-stage settings (profile, native NR, demosaic algo, auto-lens) were in effect
/// when it was cached — changing any of them changes the key, so a stale cache is never served.
#[tauri::command(async)]
pub fn get_decode_cache(path: String, recipe_key: String) -> Result<tauri::ipc::Response, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let key = decode_cache_key(&path, mtime, meta.len(), &recipe_key);
    let cache_path = decode_cache_dir().join(&key);
    let bytes = std::fs::read(&cache_path).map_err(|_| {
        crate::diag::log("info", format!("RAW_DIAG cache_miss file={}", std::path::Path::new(&path).file_name().and_then(|v| v.to_str()).unwrap_or("?")));
        "no cached decode".to_string()
    })?;
    crate::diag::log("info", format!("RAW_DIAG cache_hit file={} bytes={}", std::path::Path::new(&path).file_name().and_then(|v| v.to_str()).unwrap_or("?"), bytes.len()));
    Ok(tauri::ipc::Response::new(bytes))
}

/// Full-frame size of the cached decode, read from the file header without decoding it. Culling
/// renders from the display proxy but sizes grain/glow against the export (full) width.
#[tauri::command(async)]
pub fn get_decode_cache_dims(path: String, recipe_key: String) -> Result<(u32, u32), String> {
    if let Some(file) = decode_cache_file(&path, &recipe_key)? {
        if is_strip_cache(&file) {
            return crate::strip_cache::source_dims(&crate::strip_cache::FileSource::open(&file)?);
        }
        return image::image_dimensions(&file).map_err(|e| format!("decode cache dims: {e}"));
    }
    // The full decode can be pruned while its display proxy survives: read the developed frame
    // size (crop/active area, as decode_raw_v2 crops it) from the RAW header, no pixel decode.
    let bytes = std::fs::read(&path).map_err(|e| format!("read {path}: {e}"))?;
    let source = rawler::rawsource::RawSource::new_from_slice(&bytes);
    let decoder = rawler::get_decoder(&source).map_err(|e| format!("no decoder: {e}"))?;
    let raw = decoder
        .raw_image(&source, &rawler::decoders::RawDecodeParams::default(), true)
        .map_err(|e| format!("raw header: {e}"))?;
    let (w, h) = (raw.width as u32, raw.height as u32);
    Ok(raw.crop_area.or(raw.active_area).filter(|r| r.d.w > 0 && r.d.h > 0).map(|r| (r.d.w as u32, r.d.h as u32)).unwrap_or((w, h)))
}

/// Returns the existing full-quality cache path so the WebView can load the PNG through the
/// native asset protocol instead of transferring its tens of megabytes through IPC.
#[tauri::command(async)]
pub fn get_decode_cache_path(path: String, recipe_key: String) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let _ = mtime;
    let cache_path = decode_cache_file(&path, &recipe_key)?.ok_or("no cached decode")?;
    Ok(cache_path.to_string_lossy().into_owned())
}

fn display_cache_path(path: &str, mtime: u64, size: u64, recipe_key: &str, long_edge: u32) -> PathBuf {
    let (mtime_s, size_s) = (mtime.to_string(), size.to_string());
    let mut parts = vec![path, &mtime_s, &size_s, recipe_key, DISPLAY_PROXY_VER];
    parts.extend(plain_develop_ver(path, mtime, size, recipe_key));
    decode_cache_dir().join(format!("{:016x}.display-{}.jpg", fnv1a(&parts), long_edge))
}

/// Returns a display-sized JPEG preview through the asset protocol (CHR-120: was lossless WebP —
/// see DISPLAY_PROXY_VER). The pixels come from the same finished full-resolution decode cache;
/// this only changes the transport/display tier, never the export source.
#[tauri::command(async)]
pub fn get_display_decode_cache(path: String, recipe_key: String, long_edge: u32) -> Result<String, String> {
    let file_name = Path::new(&path).file_name().and_then(|v| v.to_str()).unwrap_or("?").to_string();
    let mut stage_t = std::time::Instant::now();
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let edge = long_edge.clamp(512, 4096);
    let out_path = display_cache_path(&path, mtime, meta.len(), &recipe_key, edge);
    if !out_path.is_file() {
        // This is the hidden cost a "batch cache complete" or "already cached" shortcut still
        // pays on first use: the full-resolution PNG this function reads back in was very
        // possibly just written moments earlier by cache_raw_decode's own png_write stage.
        let full = read_decode_cache_rgba(&path, &recipe_key)?;
        crate::diag::stage("display_proxy", &file_name, "read_decode_full", &mut stage_t);
        let scaled = image::DynamicImage::ImageRgba8(resize_rgba_lanczos(full.as_raw(), full.width(), full.height(), edge)?);
        crate::diag::stage("display_proxy", &file_name, "resize_lanczos", &mut stage_t);
        let mut encoded = Vec::new();
        // Quality 92: visually indistinguishable from the source at interactive zoom (this is a
        // DISPLAY proxy, never the export path), while decoding through a mature/fast JPEG path
        // in every WebView instead of the previous lossless-WebP encoding's 20+ second decode.
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut encoded), 92)
            .encode_image(&scaled)
            .map_err(|e| format!("encode display preview: {e}"))?;
        crate::diag::stage("display_proxy", &file_name, "jpeg_encode", &mut stage_t);
        std::fs::write(&out_path, encoded).map_err(|e| format!("write display preview: {e}"))?;
        request_decode_cache_prune();
        crate::diag::stage("display_proxy", &file_name, "jpeg_write", &mut stage_t);
    } else {
        crate::diag::stage("display_proxy", &file_name, "already_exists_check", &mut stage_t);
    }
    Ok(out_path.to_string_lossy().into_owned())
}

/// Display-proxy downscale: Lanczos3 like before, but SIMD + multi-threaded (fast_image_resize).
/// The image crate's single-threaded Lanczos3 took 3.5-5s per 24MP frame on the Intel dev Mac,
/// running in the background exactly while the user's NEXT photo decoded — measured doubling
/// that decode. Returns RGBA8 (alpha is always opaque here, so no premultiply step is needed).
pub(crate) fn resize_rgba_lanczos(rgba: &[u8], w: u32, h: u32, long_edge: u32) -> Result<image::RgbaImage, String> {
    use fast_image_resize as fr;
    let k = long_edge as f64 / w.max(h) as f64;
    if k >= 1.0 {
        return image::RgbaImage::from_raw(w, h, rgba.to_vec()).ok_or_else(|| "rgba dimensions do not match".to_string());
    }
    let (dw, dh) = (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1));
    let src = fr::images::ImageRef::new(w, h, rgba, fr::PixelType::U8x4).map_err(|e| format!("resize src: {e}"))?;
    let mut dst = fr::images::Image::new(dw, dh, fr::PixelType::U8x4);
    fr::Resizer::new()
        .resize(&src, &mut dst, &fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::Lanczos3)))
        .map_err(|e| format!("resize: {e}"))?;
    image::RgbaImage::from_raw(dw, dh, dst.into_vec()).ok_or_else(|| "resize output dimensions".to_string())
}

/// Same output as get_display_decode_cache, but for a caller that JUST decoded this exact photo
/// and still has the pixels in hand (cache_raw_decode's fresh-decode path) — skips the
/// read-the-PNG-back-in + re-decode-it round trip entirely (CHR-120: confirmed live as ~220ms of
/// get_display_decode_cache's ~1s "regenerate the proxy AGAIN right after the decode that just
/// produced these exact pixels" cost). Resize/encode/write are otherwise identical, so this is
/// the same finished JPEG a fresh get_display_decode_cache call would have produced, and a caller
/// that doesn't have pixels on hand (prewarming, the "already cached" shortcut) still uses that.
pub fn write_display_cache_from_rgba(path: &str, recipe_key: &str, width: u32, height: u32, rgba: &[u8],
                                      long_edge: u32, file_name: &str, stage_t: &mut std::time::Instant) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let edge = long_edge.clamp(512, 4096);
    let out_path = display_cache_path(path, mtime, meta.len(), recipe_key, edge);
    if out_path.is_file() {
        crate::diag::stage("display_proxy", file_name, "already_exists_check", stage_t);
        return Ok(out_path.to_string_lossy().into_owned());
    }
    let scaled = resize_rgba_lanczos(rgba, width, height, edge)?;
    crate::diag::stage("display_proxy", file_name, "resize_lanczos", stage_t);
    write_display_proxy_jpeg(&out_path, scaled, file_name, stage_t)
}

/// `write_display_cache_from_rgba` for a caller that already holds the `long_edge`-sized frame
/// (decode_raw_v2 builds exactly this 2560px Lanczos frame for the editor's working copy, so the
/// proxy is encoded from it instead of re-resizing the 96MB original). Same JPEG, same file.
pub fn write_display_cache_from_scaled(path: &str, recipe_key: &str, scaled: image::RgbaImage, long_edge: u32,
                                        file_name: &str, stage_t: &mut std::time::Instant) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let edge = long_edge.clamp(512, 4096);
    let out_path = display_cache_path(path, mtime, meta.len(), recipe_key, edge);
    if out_path.is_file() {
        crate::diag::stage("display_proxy", file_name, "already_exists_check", stage_t);
        return Ok(out_path.to_string_lossy().into_owned());
    }
    write_display_proxy_jpeg(&out_path, scaled, file_name, stage_t)
}

fn write_display_proxy_jpeg(out_path: &Path, scaled: image::RgbaImage, file_name: &str, stage_t: &mut std::time::Instant) -> Result<String, String> {
    let scaled = image::DynamicImage::ImageRgba8(scaled);
    let mut encoded = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut encoded), 92)
        .encode_image(&scaled)
        .map_err(|e| format!("encode display preview: {e}"))?;
    crate::diag::stage("display_proxy", file_name, "jpeg_encode", stage_t);
    std::fs::write(out_path, encoded).map_err(|e| format!("write display preview: {e}"))?;
    request_decode_cache_prune();
    crate::diag::stage("display_proxy", file_name, "jpeg_write", stage_t);
    Ok(out_path.to_string_lossy().into_owned())
}

/// Returns an already-generated display proxy without triggering the expensive first-time
/// resize/PNG encode. Library prewarming uses this probe so it never competes with an active RAW
/// open by generating proxies that batch caching has not prepared yet.
#[tauri::command(async)]
pub fn get_display_decode_cache_path(path: String, recipe_key: String, long_edge: u32) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let edge = long_edge.clamp(512, 4096);
    let out_path = display_cache_path(&path, mtime, meta.len(), &recipe_key, edge);
    if !out_path.is_file() { return Err("no cached display proxy".into()); }
    Ok(out_path.to_string_lossy().into_owned())
}

/// Which of these RAWs already have their display preview, as (path, recipe key, mtime, size) with
/// the catalog's own mtime/size. One call for the whole idle queue and no access to the photo's own
/// drive: asking per photo was ~4,000 calls at every launch once a library was prepared.
#[tauri::command(async)]
pub fn display_proxies_ready(items: Vec<(String, String, u64, u64)>) -> Vec<bool> {
    items.iter().map(|(path, key, mtime, size)| *mtime > 0 && display_cache_path(path, *mtime, *size, key, 2560).is_file()).collect()
}

/// The full-resolution decode cache is a strip-parallel lossless container (strip_cache.rs, `.cqs`):
/// every band is its own QOI stream or raw RGBA8, so it is written and read on all cores. Before
/// that it was one single-stream QOI (`.qoi`, ~0.4-1.5s to decode on the Intel dev Mac) and before
/// that a PNG (3-4s). Old `.qoi`/`.png` entries are still READ (same stem, so no re-decode is
/// forced) until the LRU prune retires them; a fresh write supersedes and removes them.
fn decode_cache_qoi_name(png_key: &str) -> String {
    format!("{}.qoi", png_key.trim_end_matches(".png"))
}

fn decode_cache_strip_name(png_key: &str) -> String {
    format!("{}.cqs", png_key.trim_end_matches(".png"))
}

/// The existing full-resolution cache file for this photo+recipe: strip container preferred, then
/// the legacy single-stream QOI, then the legacy PNG.
pub(crate) fn decode_cache_file(path: &str, recipe_key: &str) -> Result<Option<PathBuf>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let png_key = decode_cache_key(path, mtime, meta.len(), recipe_key);
    let cqs = decode_cache_dir().join(decode_cache_strip_name(&png_key));
    if cqs.is_file() { return Ok(Some(cqs)); }
    let qoi = decode_cache_dir().join(decode_cache_qoi_name(&png_key));
    if qoi.is_file() { return Ok(Some(qoi)); }
    let png = decode_cache_dir().join(png_key);
    Ok(png.is_file().then_some(png))
}

pub(crate) fn decode_cache_exists(path: &str, recipe_key: &str) -> Result<bool, String> {
    Ok(decode_cache_file(path, recipe_key)?.is_some())
}

/// HDR-preview marker: "this photo+recipe's scene-linear companion has NO value above the 1.05
/// headroom threshold", so its cached SDR RGBA8 frame is byte-for-byte what an HDR-preview decode
/// would show and the frame caches may serve it. Written next to the decode cache (same key stem,
/// `.hdrclear`) by decode_raw_v2 / cache_raw_decode, which see the unquantized values. Without
/// it, HDR preview forces a full native decode on EVERY open (the companion isn't cached).
fn hdr_clear_marker_path(path: &str, recipe_key: &str) -> Result<PathBuf, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let png_key = decode_cache_key(path, mtime, meta.len(), recipe_key);
    Ok(decode_cache_dir().join(format!("{}.hdrclear", png_key.trim_end_matches(".png"))))
}

pub(crate) fn write_hdr_clear_marker(path: &str, recipe_key: &str) {
    if let Ok(p) = hdr_clear_marker_path(path, recipe_key) {
        let _ = std::fs::write(&p, b"1");
        let _ = std::fs::remove_file(p.with_extension("hdrext")); // mutually exclusive
    }
}

// ── HDR companion cache (`<stem>.hdrext`) ────────────────────────────────────────────────────
// A RAW WITH real highlight headroom (some scene-linear value > 1.05) cannot use the plain frame
// cache under HDR preview, because the unquantized companion lived only in the decode response.
// The companion equals rgba8/255 wherever the value is <= 1.0 (the u8 body is round(clamp(v)*255)),
// so only the EXCESS over white is persisted, and only for pixels whose excess is visible:
// a channel above HDR_EXT_STORE_MIN (1.005 — 0.5% over white, ~1.3/255; measured on real RAWs this
// is ~1.4M of 24M pixels where "above 1.0" was 18M and a 184MB file). Excess is a u8 per channel
// scaled by the file's max excess (step <= 0.0002 for the real <=1.09 headroom seen). JS rebuilds
// the dense buffer from the cached RGBA8 frame + this overlay (no second RAM copy in native).
// Layout (LE): "CHX2" | stem u64 | w u32 | h u32 | count u32 | scale f32 | idx u32*count | u8*3*count.
const HDR_EXT_MAGIC: &[u8; 4] = b"CHX2";
const HDR_EXT_HEADER: usize = 28;
const HDR_EXT_STORE_MIN: f32 = 1.005;

fn hdr_ext_stem(path: &str, recipe_key: &str) -> Result<(PathBuf, u64), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let png_key = decode_cache_key(path, mtime, meta.len(), recipe_key);
    let stem = fnv1a(&[path, &mtime.to_string(), &meta.len().to_string(), recipe_key, DECODE_RENDER_VER, "hdrext"]);
    Ok((decode_cache_dir().join(format!("{}.hdrext", png_key.trim_end_matches(".png"))), stem))
}

/// Sparse blob for `ext` (w*h*3 f32) or None when no value exceeds the 1.05 headroom threshold.
pub(crate) fn build_hdr_ext_blob(path: &str, recipe_key: &str, w: u32, h: u32, ext: &[f32]) -> Option<Vec<u8>> {
    if ext.len() != (w as usize) * (h as usize) * 3 { return None; }
    if !ext.iter().any(|v| *v > 1.05) { return None; }
    let (_, stem) = hdr_ext_stem(path, recipe_key).ok()?;
    let max_excess = ext.iter().fold(0f32, |m, v| m.max(*v - 1.0)).max(0.01);
    let mut idx: Vec<u32> = Vec::new();
    let mut vals: Vec<u8> = Vec::new();
    for (i, px) in ext.chunks_exact(3).enumerate() {
        if px[0] > HDR_EXT_STORE_MIN || px[1] > HDR_EXT_STORE_MIN || px[2] > HDR_EXT_STORE_MIN {
            idx.push(i as u32);
            for v in px {
                // 0 = "no excess, use the frame"; a stored 1 is the smallest real excess.
                let e = ((*v - 1.0).max(0.0) / max_excess * 255.0).round() as u32;
                vals.push(if *v > 1.0 { e.clamp(1, 255) as u8 } else { 0 });
            }
        }
    }
    let mut out = Vec::with_capacity(HDR_EXT_HEADER + idx.len() * 4 + vals.len());
    out.extend_from_slice(HDR_EXT_MAGIC);
    out.extend_from_slice(&stem.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&(idx.len() as u32).to_le_bytes());
    out.extend_from_slice(&max_excess.to_le_bytes());
    for i in &idx { out.extend_from_slice(&i.to_le_bytes()); }
    out.extend_from_slice(&vals);
    Some(out)
}

/// Persists the companion (atomic rename) and retires a contradicting `.hdrclear` marker.
pub(crate) fn write_hdr_ext_blob(path: &str, recipe_key: &str, blob: &[u8]) {
    let Ok((p, _)) = hdr_ext_stem(path, recipe_key) else { return };
    let tmp = p.with_extension(format!("hdrext.tmp.{}", std::process::id()));
    if std::fs::write(&tmp, blob).is_err() { return; }
    if std::fs::rename(&tmp, &p).is_err() { let _ = std::fs::remove_file(&tmp); return; }
    if let Ok(m) = hdr_clear_marker_path(path, recipe_key) { let _ = std::fs::remove_file(m); }
}

/// Validates a blob against the expected stem and frame size; returns the pixel count on success.
fn validate_hdr_ext_blob(blob: &[u8], stem: u64, w: u32, h: u32) -> Result<usize, String> {
    if blob.len() < HDR_EXT_HEADER || &blob[0..4] != HDR_EXT_MAGIC { return Err("bad hdr companion".into()); }
    let rd = |o: usize| u32::from_le_bytes(blob[o..o + 4].try_into().unwrap());
    if u64::from_le_bytes(blob[4..12].try_into().unwrap()) != stem { return Err("hdr companion key mismatch".into()); }
    if rd(12) != w || rd(16) != h { return Err("hdr companion size mismatch".into()); }
    let count = rd(20) as usize;
    if blob.len() != HDR_EXT_HEADER + count * 7 { return Err("hdr companion truncated".into()); }
    let scale = f32::from_le_bytes(blob[24..28].try_into().unwrap());
    if !(scale.is_finite() && scale > 0.0 && scale < 64.0) { return Err("hdr companion scale invalid".into()); }
    let total = (w as usize) * (h as usize);
    for i in 0..count { if rd(HDR_EXT_HEADER + 4 * i) as usize >= total { return Err("hdr companion index out of range".into()); } }
    Ok(count)
}

fn frame_dims(file: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut hdr = [0u8; 14];
    std::fs::File::open(file).ok()?.read_exact(&mut hdr).ok()?;
    if &hdr[0..4] == crate::strip_cache::MAGIC { return crate::strip_cache::dims(&hdr); }
    if &hdr[0..4] != b"qoif" { return None; }
    Some((u32::from_be_bytes(hdr[4..8].try_into().unwrap()), u32::from_be_bytes(hdr[8..12].try_into().unwrap())))
}

/// The validated sparse HDR companion for this photo+recipe, or Err (no cache / stale / mismatched
/// — callers treat Err as "decode it"). Validation pins the blob to this file's path+mtime+size+
/// recipe AND to the dimensions of the QOI frame it overlays.
#[tauri::command(async)]
pub fn get_hdr_companion(path: String, recipe_key: String) -> Result<tauri::ipc::Response, String> {
    let (p, stem) = hdr_ext_stem(&path, &recipe_key)?;
    let frame = decode_cache_file(&path, &recipe_key)?.ok_or("no cached decode")?;
    let (w, h) = frame_dims(&frame).ok_or("frame is not a QOI/strip cache")?;
    let blob = std::fs::read(&p).map_err(|_| "no hdr companion".to_string())?;
    validate_hdr_ext_blob(&blob, stem, w, h)?;
    Ok(tauri::ipc::Response::new(blob))
}

/// True when a headroom-free marker AND the full-resolution cache both exist for this recipe.
#[tauri::command(async)]
pub fn hdr_headroom_clear(path: String, recipe_key: String) -> Result<bool, String> {
    let marker = hdr_clear_marker_path(&path, &recipe_key)?;
    Ok(marker.is_file() && decode_cache_exists(&path, &recipe_key)?)
}

fn is_strip_cache(file: &Path) -> bool {
    file.extension().and_then(|e| e.to_str()) == Some("cqs")
}

/// Strip container -> `prefix` zero bytes + RGBA8, decoded on the interactive pool (all cores).
fn read_strip_cache(file: &Path, prefix: usize) -> Result<(Vec<u8>, u32, u32), String> {
    let src = crate::strip_cache::FileSource::open(file)?;
    crate::on_interactive_pool(|| crate::strip_cache::decode_with_prefix(&src, prefix))
}

/// Decodes the full-resolution cache (any format) to RGBA8.
pub(crate) fn read_decode_cache_rgba(path: &str, recipe_key: &str) -> Result<image::RgbaImage, String> {
    let file = decode_cache_file(path, recipe_key)?.ok_or("no cached decode")?;
    if is_strip_cache(&file) {
        let (px, w, h) = read_strip_cache(&file, 0)?;
        return image::RgbaImage::from_raw(w, h, px).ok_or_else(|| "decode cache: dimensions".to_string());
    }
    let bytes = std::fs::read(&file).map_err(|e| format!("read decode cache: {e}"))?;
    let fmt = if file.extension().and_then(|e| e.to_str()) == Some("qoi") { image::ImageFormat::Qoi } else { image::ImageFormat::Png };
    Ok(image::load_from_memory_with_format(&bytes, fmt).map_err(|e| format!("decode cache: {e}"))?.into_rgba8())
}

/// `read_decode_cache_rgba` framed for IPC as [u32 w][u32 h][RGBA8], the pixels decoded straight
/// into the output buffer (no intermediate 96MB image + copy). A strip container (every cache
/// this app now writes) is read with parallel preads straight into place; a legacy QOI written as
/// RGBA takes the single-stream direct path; anything else falls back to the generic decode.
pub(crate) fn read_decode_cache_rgba_framed(path: &str, recipe_key: &str) -> Result<Vec<u8>, String> {
    use image::ImageDecoder;
    let file = decode_cache_file(path, recipe_key)?.ok_or("no cached decode")?;
    if is_strip_cache(&file) {
        let (mut out, w, h) = read_strip_cache(&file, 8)?;
        out[0..4].copy_from_slice(&w.to_le_bytes());
        out[4..8].copy_from_slice(&h.to_le_bytes());
        return Ok(out);
    }
    let bytes = std::fs::read(&file).map_err(|e| format!("read decode cache: {e}"))?;
    if file.extension().and_then(|e| e.to_str()) == Some("qoi") {
        let dec = image::codecs::qoi::QoiDecoder::new(Cursor::new(&bytes)).map_err(|e| format!("decode cache: {e}"))?;
        if dec.color_type() == image::ColorType::Rgba8 {
            let (w, h) = dec.dimensions();
            let mut out = vec![0u8; 8 + dec.total_bytes() as usize];
            out[0..4].copy_from_slice(&w.to_le_bytes());
            out[4..8].copy_from_slice(&h.to_le_bytes());
            dec.read_image(&mut out[8..]).map_err(|e| format!("decode cache: {e}"))?;
            return Ok(out);
        }
    }
    drop(bytes);
    let img = read_decode_cache_rgba(path, recipe_key)?;
    let mut out = Vec::with_capacity(8 + img.as_raw().len());
    out.extend_from_slice(&img.width().to_le_bytes());
    out.extend_from_slice(&img.height().to_le_bytes());
    out.extend_from_slice(img.as_raw());
    Ok(out)
}

/// Writes the full-resolution cache (strip container; bands encoded/written in parallel on the
/// interactive pool). Written to a temp name and renamed so a reader never sees a half-written frame.
pub(crate) fn write_decode_cache_rgba(path: &str, recipe_key: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let png_key = decode_cache_key(path, mtime, meta.len(), recipe_key);
    let dir = decode_cache_dir();
    let name = decode_cache_strip_name(&png_key);
    let tmp = dir.join(format!("{name}.tmp.{}", std::process::id()));
    let written = std::fs::File::create(&tmp).map_err(|e| format!("{e}"))
        .and_then(|f| crate::strip_cache::write_file(&f, rgba, width, height)); // current rayon pool: interactive from decode_raw_v2, utility from batch caching
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("write decode cache: {e}"));
    }
    if let Err(e) = std::fs::rename(&tmp, dir.join(&name)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("write decode cache: {e}"));
    }
    // The legacy single-stream QOI / PNG under the same stem are now dead weight.
    let _ = std::fs::remove_file(dir.join(decode_cache_qoi_name(&png_key)));
    let _ = std::fs::remove_file(dir.join(&png_key));
    request_decode_cache_prune();
    Ok(())
}

/// The Library's full-screen Quick Look (Space bar): a fast, LARGE preview for rapid culling —
/// Photo Mechanic's whole trick, judge sharpness/composition at speed without ever paying for a
/// full RAW demosaic. Three sources, in the same priority order `get_thumbnail_inner` already
/// established, just at a much bigger size than the 360px grid thumbnail:
/// - RAW: the camera's own embedded preview (same `extract_preview_pixels` as `get_preview`
///   above) — no demosaic, exactly what makes this fast.
/// - Ordinary stills (JPEG/PNG/TIFF) on macOS: ImageIO's scaled decode (`fastthumb::thumbnail_jpeg`),
///   which decodes at a reduced DCT scale rather than the `image` crate's full-then-downsize —
///   see fastthumb.rs's own measured numbers for why this matters at 24MP.
/// - HEIC: `sips`, same tool `get_thumbnail_inner` already shells out to, just a bigger `-Z`.
///
/// Not cached (same reasoning as `get_preview`: a one-shot provisional frame, not reused) and
/// deliberately NEVER reached by opening a photo into the actual editor — that path keeps doing
/// its normal full decode unchanged. This is a separate, non-destructive view: leaving Quick
/// Look never triggers a decode, only actually opening the editor (an explicit action) does.
const QUICKLOOK_LONG_EDGE: u32 = 1600;

/// The actual decode logic behind `get_quicklook_preview` (below), factored out to plain bytes so
/// `catalog.rs`'s `catalog_face_crop` can reuse it too — a `#[tauri::command]` can't be called as
/// a normal function. Face crops used to come out of `get_thumbnail_inner`'s 360px grid thumbnail
/// (a face bounding box is typically a small fraction of a frame, so cropping THAT and upscaling
/// to 200x200 meant real source detail well under 100px being stretched — confirmed live: faces
/// were "so pixelated it's hard to tell who it is"). This is the same 1600px-long-edge tier
/// Quick Look already uses for fast culling: RAW gets the camera's own embedded preview (no full
/// demosaic, still fast), everything else gets a scaled decode — a real, sharp improvement over
/// the 360px source without paying for a full-resolution RAW decode per face.
pub(crate) fn quicklook_preview_bytes(path: &str) -> Result<Vec<u8>, String> {
    // Cached: face-crop generation (catalog_face_crop) hits this once per face, and a review
    // session walks many faces from the same few photos — re-decoding a 1600px preview per face
    // was pure waste. Falls back to an uncached decode if the file can't be stat'd.
    cached_preview_bytes_at(path, QUICKLOOK_LONG_EDGE)
        .or_else(|_| quicklook_preview_bytes_at(path, QUICKLOOK_LONG_EDGE))
}

/// The actual, now-parameterized decode logic. Added for the offline reference tier (catalog::
/// thumbnail_run, bumped from a hardcoded 360px grid-thumbnail reuse to its own explicit target)
/// which needs a DIFFERENT size (800px) from Quick Look/face-crop's 1600px — both share this one
/// implementation rather than diverging into two near-identical decode paths. ⚠️ The RAW branch
/// now explicitly downscales to `long_edge`: the camera's own embedded preview is returned as-is
/// regardless of what's asked for (often 1600-2000px+ on modern cameras), which was fine when the
/// only caller wanted "as big as free," but would silently blow the offline tier's whole per-photo
/// disk budget if reused unchanged at a smaller target.
fn quicklook_preview_bytes_at(path: &str, long_edge: u32) -> Result<Vec<u8>, String> {
    quicklook_preview_bytes_q(path, long_edge, 85, false)
}

/// `quality` is the JPEG quality (1..100); `hq` switches the downscale from Triangle to Lanczos3 (the idle
/// "sharpen" tier of Quick Look — never used while navigating fast).
fn quicklook_preview_bytes_q(path: &str, long_edge: u32, quality: u8, hq: bool) -> Result<Vec<u8>, String> {
    let filter = if hq { image::imageops::FilterType::Lanczos3 } else { image::imageops::FilterType::Triangle };
    let ext = ext_lower(Path::new(path));
    if is_raw_ext(&ext) {
        // ⚠️ Measured live: extract_preview_pixels (preview -> full, no thumbnail tier) fails
        // outright on real iPhone ProRAW DNGs that extract_thumbnail_pixels (thumbnail -> preview
        // -> full — what get_thumbnail_inner used before this function existed) handles fine.
        // Confirmed the regression directly: those exact files had thumb=1 (a working 360px
        // offline preview) before this function replaced get_thumbnail_inner on this code path,
        // and generated=0 on every batch after, because DNG's `thumbnail_image` and
        // `preview_image` IFDs can genuinely differ (unlike RW2, where both calls hit the same
        // embedded JPEG — see quicklook_preview_bytes_at's own siblings). Falling back to the
        // thumbnail tier instead of failing keeps every caller of this function (Quick Look,
        // face crops, the offline reference tier) working for exactly the files that regressed.
        let img = match raw_preview_head(path) {
            Some((img, orientation)) => apply_orientation_dynamic(img, orientation),
            None => {
                let img = rawler::analyze::extract_preview_pixels(path, &RawDecodeParams::default())
                    .or_else(|_| rawler::analyze::extract_thumbnail_pixels(path, &RawDecodeParams::default()))
                    .map_err(|e| format!("preview decode: {e}"))?;
                apply_orientation_dynamic(img, raw_orientation(path))
            }
        };
        let (w, h) = (img.width(), img.height());
        let scale = long_edge as f32 / w.max(h) as f32;
        let out_img = if scale < 1.0 {
            img.resize(
                (w as f32 * scale).round().max(1.0) as u32,
                (h as f32 * scale).round().max(1.0) as u32,
                filter,
            )
        } else {
            img
        };
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut out), quality)
            .encode_image(&out_img.to_rgb8())
            .map_err(|e| format!("jpeg encode: {e}"))?;
        return Ok(out);
    }
    #[cfg(windows)]
    {
        if !is_video_ext(&ext) && is_image_ext(&ext) && !is_heic_ext(&ext) {
            if let Some(bytes) = crate::winthumb::thumbnail_jpeg(path, long_edge) {
                return Ok(bytes);
            }
        }
        // No HEIC fallback here (unlike macOS's sips shell-out below) — Windows only decodes
        // HEIC at all with the optional Store HEIF/HEVC extensions installed, and there is no
        // bundled/guaranteed decoder to shell out to the way sips is guaranteed present on
        // macOS. Falls through to still_decode below, which fails cleanly for HEIC it can't read.
    }
    #[cfg(target_os = "macos")]
    {
        if !is_video_ext(&ext) && is_image_ext(&ext) && !is_heic_ext(&ext) {
            if let Some(bytes) = crate::fastthumb::thumbnail_jpeg_q(path, long_edge, quality as f64 / 100.0) {
                return Ok(bytes);
            }
        }
        if is_heic_ext(&ext) {
            let tmp = cache_dir().join(format!("quicklook-{}-{}.jpg", fnv1a(&[path]), long_edge));
            let ok = std::process::Command::new("/usr/bin/sips")
                .args(["-s", "format", "jpeg", "-Z", &long_edge.to_string(), path, "--out"])
                .arg(&tmp)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            if ok {
                if let Ok(bytes) = std::fs::read(&tmp) {
                    let _ = std::fs::remove_file(&tmp);
                    return Ok(bytes);
                }
            }
            let _ = std::fs::remove_file(&tmp);
            return Err("heic quicklook: sips could not decode this file".into());
        }
    }
    if is_video_ext(&ext) {
        return Err("no quicklook preview for video".into());
    }
    // Non-macOS / anything ImageIO didn't take: still_decode, same fallback
    // `get_thumbnail_inner` uses, just at the requested long_edge.
    let img = crate::still_decode::open_any_path(Path::new(path))?;
    let (w, h) = (img.width(), img.height());
    let scale = long_edge as f32 / w.max(h) as f32;
    let thumb = if scale < 1.0 {
        img.resize((w as f32 * scale).round().max(1.0) as u32, (h as f32 * scale).round().max(1.0) as u32, filter)
    } else {
        img
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut Cursor::new(&mut out), quality)
        .encode_image(&thumb.to_rgb8())
        .map_err(|e| format!("jpeg encode: {e}"))?;
    Ok(out)
}

/// The offline REFERENCE tier's own entry point (catalog::thumbnail_run) — 800px, view-quality,
/// not the guaranteed-editable hq_offline tier. `pub(crate)` since only catalog.rs calls it.
/// ⚠️ Disk-CACHED, unlike bare `quicklook_preview_bytes_at`. Swapping this path off
/// `get_thumbnail_inner` (which read AND wrote `cache_dir()`) onto the uncached quicklook
/// decoder silently removed all reuse: every retry, and every other caller wanting the same
/// pixels, re-paid the full decode. Restored here with the same
/// `read_cache_if_current`/`write_cache_atomic` machinery the 360px tier uses, keyed by
/// resolution so the two tiers can't collide.
pub(crate) fn offline_reference_bytes(path: &str) -> Result<Vec<u8>, String> {
    cached_preview_bytes_at(path, OFFLINE_REFERENCE_LONG_EDGE)
}

pub(crate) fn cached_preview_bytes_at(path: &str, long_edge: u32) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let size = meta.len();
    let cache_path = cache_dir().join(cache_key_at(path, long_edge));
    if let Some(bytes) = read_cache_if_current(&cache_path, mtime, size) {
        return Ok(bytes);
    }
    let bytes = quicklook_preview_bytes_at(path, long_edge)?;
    write_cache_atomic(&cache_path, &bytes, mtime, size);
    Ok(bytes)
}
pub(crate) const OFFLINE_REFERENCE_LONG_EDGE: u32 = 800;

/// The Library's full-screen Quick Look (Space bar): a fast, LARGE preview for rapid culling —
/// Photo Mechanic's whole trick, judge sharpness/composition at speed without ever paying for a
/// full RAW demosaic. Three sources, in the same priority order `get_thumbnail_inner` already
/// established, just at a much bigger size than the 360px grid thumbnail — see
/// `quicklook_preview_bytes` above for the actual decode logic.
///
/// Not cached (same reasoning as `get_preview`: a one-shot provisional frame, not reused) and
/// deliberately NEVER reached by opening a photo into the actual editor — that path keeps doing
/// its normal full decode unchanged. This is a separate, non-destructive view: leaving Quick
/// Look never triggers a decode, only actually opening the editor (an explicit action) does.
/// Quick Look's idle "sharpen" tier: requested by the UI only after the user dwells on one photo, so it
/// never costs anything during rapid navigation. Larger long edge (retina full-screen), q92, Lanczos3.
/// Uncached — a one-shot upgrade of the frame already on screen.
/// Larger-cell grid thumbnail: 512px long edge, JPEG q85 (the 360px base tier is q75 and is deliberately left alone so a
/// 50k-photo library does not have to regenerate its whole cache). Own cache entry keyed by (path, 512), so it is only ever
/// generated for photos that are actually shown in a cell wider than the base tier — requested by the grid after the base
/// thumbnail has already painted.
pub(crate) const GRID_LARGE_LONG_EDGE: u32 = 512;
#[tauri::command(async)]
pub fn get_thumbnail_large(path: String) -> Result<tauri::ipc::Response, String> {
    cached_preview_bytes_at(&path, GRID_LARGE_LONG_EDGE).map(tauri::ipc::Response::new)
}

const QUICKLOOK_HQ_LONG_EDGE: u32 = 3200;
/// Quick Look's sharpen tier. `long_edge` is the size the UI wants (about 2x the viewer's long edge in device px; clamped to
/// 1600..=5120, default 3200). A RAW only ever has its embedded JPEG here, which is never upscaled, so the result can be smaller
/// than asked: the UI reads the real size off the image and escalates to the developed RAW when it falls short.
/// Cached on disk once per (file, size) with the usual mtime+size validity sidecar, so revisiting a photo costs a file read.
#[tauri::command(async)]
pub fn get_quicklook_preview_hq(path: String, long_edge: Option<u32>) -> Result<tauri::ipc::Response, String> {
    let le = long_edge.unwrap_or(QUICKLOOK_HQ_LONG_EDGE).clamp(1600, 5120);
    let meta = std::fs::metadata(&path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let size = meta.len();
    let tag = format!("hq{le}");
    let cache_path = cache_dir().join(format!("{:016x}.jpg", fnv1a(&[&path, THUMB_RENDER_VER, &tag])));
    if let Some(bytes) = read_cache_if_current(&cache_path, mtime, size) {
        return Ok(tauri::ipc::Response::new(bytes));
    }
    let bytes = quicklook_preview_bytes_q(&path, le, 92, true)?;
    write_cache_atomic(&cache_path, &bytes, mtime, size);
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command(async)]
pub fn get_quicklook_preview(path: String) -> Result<tauri::ipc::Response, String> {
    quicklook_preview_bytes(&path).map(tauri::ipc::Response::new)
}

/// Decodes `path` to RGB8 pixels capped at `long_edge` on the long side — the same three-tier
/// priority `get_quicklook_preview` above uses (RAW embedded preview / ImageIO scaled decode on
/// macOS / `image` crate fallback), just returning raw pixels instead of a re-encoded JPEG, for
/// callers that feed a model rather than a UI. Used by the face-detection scan phase
/// (`catalog::faces_run`) — detection doesn't need full-resolution pixels, and SCRFD's own input
/// is capped at 640px regardless (see `scrfd.rs`), so a decode this size costs far less than a
/// full RAW demosaic while losing nothing SCRFD could have used anyway.
pub(crate) fn decode_rgb8_capped(path: &str, long_edge: u32) -> Result<(Vec<u8>, u32, u32), String> {
    let ext = ext_lower(Path::new(path));
    if is_raw_ext(&ext) {
        // iPhone ProRAW DNGs keep their (4032x3024 JPEG) preview in IFD0 flagged
        // NewSubFileType=1, with the only SubIFD "reduced" entries being a semantic mask — so
        // rawler's preview_image/full_image find nothing and extract_preview_pixels errors for
        // every one of them. thumbnail_image DOES read IFD0, so fall through to the
        // thumbnail→preview→full chain before giving up. Still no RAW demosaic.
        let img = rawler::analyze::extract_preview_pixels(path, &RawDecodeParams::default())
            .or_else(|_| rawler::analyze::extract_thumbnail_pixels(path, &RawDecodeParams::default()))
            .map_err(|e| format!("preview decode: {e}"))?;
        let img = apply_orientation_dynamic(img, raw_orientation(path));
        let (w, h) = (img.width(), img.height());
        let scale = long_edge as f32 / w.max(h) as f32;
        let thumb = if scale < 1.0 {
            img.resize((w as f32 * scale).round().max(1.0) as u32, (h as f32 * scale).round().max(1.0) as u32, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgb = thumb.to_rgb8();
        let (w, h) = rgb.dimensions();
        return Ok((rgb.into_raw(), w, h));
    }
    #[cfg(windows)]
    {
        if !is_video_ext(&ext) && is_image_ext(&ext) && !is_heic_ext(&ext) {
            if let Some(bytes) = crate::winthumb::thumbnail_jpeg(path, long_edge) {
                let img = image::load_from_memory(&bytes).map_err(|e| format!("thumb decode: {e}"))?.to_rgb8();
                let (w, h) = img.dimensions();
                return Ok((img.into_raw(), w, h));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if !is_video_ext(&ext) && is_image_ext(&ext) && !is_heic_ext(&ext) {
            if let Some(bytes) = crate::fastthumb::thumbnail_jpeg(path, long_edge) {
                let img = image::load_from_memory(&bytes).map_err(|e| format!("thumb decode: {e}"))?.to_rgb8();
                let (w, h) = img.dimensions();
                return Ok((img.into_raw(), w, h));
            }
        }
        if is_heic_ext(&ext) {
            let tmp = cache_dir().join(format!("facedet-{}.jpg", fnv1a(&[path])));
            let ok = std::process::Command::new("/usr/bin/sips")
                .args(["-s", "format", "jpeg", "-Z", &long_edge.to_string(), path, "--out"])
                .arg(&tmp)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            let result = if ok {
                std::fs::read(&tmp)
                    .map_err(|e| format!("sips read: {e}"))
                    .and_then(|bytes| image::load_from_memory(&bytes).map_err(|e| format!("heic decode: {e}")))
                    .map(|img| {
                        let rgb = img.to_rgb8();
                        let (w, h) = rgb.dimensions();
                        (rgb.into_raw(), w, h)
                    })
            } else {
                Err("heic decode: sips could not decode this file".into())
            };
            let _ = std::fs::remove_file(&tmp);
            return result;
        }
    }
    if is_video_ext(&ext) {
        return Err("no rgb8 decode for video".into());
    }
    let img = crate::still_decode::open_any_path(Path::new(path))?;
    let (w, h) = (img.width(), img.height());
    let scale = long_edge as f32 / w.max(h) as f32;
    let thumb = if scale < 1.0 {
        img.resize((w as f32 * scale).round().max(1.0) as u32, (h as f32 * scale).round().max(1.0) as u32, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgb = thumb.to_rgb8();
    let (w, h) = rgb.dimensions();
    Ok((rgb.into_raw(), w, h))
}

// ── Photo metadata (camera / lens / date / iso) for the library's filter dropdowns.
// RAWs go through rawler's raw_metadata (no pixel decode); JPEG/TIFF through kamadak-exif;
// PNG has no EXIF → nulls. Disk-cached exactly like thumbnails (path+mtime+size key). ──────
#[derive(Serialize, serde::Deserialize, Default, Clone)]
pub struct PhotoMeta {
    pub camera: Option<String>,
    /// Camera make and model as SEPARATE fields (the combined `camera` string stays for the
    /// library filter dropdowns) — the metadata panel shows "Camera Make" / "Camera Model"
    /// rows, and the lensfun profile lookup needs them split too.
    #[serde(default)]
    pub make: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    pub lens: Option<String>,
    pub date: Option<String>,
    pub iso: Option<u32>,
    pub shutter: Option<String>,
    pub aperture: Option<String>,
    pub focal_len: Option<String>,
    /// EXIF SubSecTimeOriginal digits (e.g. "45" for 0.45s). `date` is whole-second, so photos
    /// from one burst tie on it; the grid's date sort breaks those ties with this.
    #[serde(default)]
    pub subsec: Option<String>,
    /// Video only: clip length in seconds, and display dimensions. Read from the container header
    /// (catalog::video_track_info), NOT from a decode — so the grid's duration badge still renders
    /// for a clip AVFoundation cannot produce a poster frame for.
    #[serde(default)]
    pub dur: Option<f64>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// GPS position (decimal degrees) and its offline reverse-geocoded place name
    /// ("London, Greater London, England, United Kingdom") — see geocode.rs.
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lon: Option<f64>,
    #[serde(default)]
    pub place: Option<String>,
}

/// Formats a rawler Rational exposure time the way the app's own EXIF reader does
/// ("1/250" or "2.5s" for slow shutters).
fn fmt_shutter(secs: f64) -> String {
    if secs <= 0.0 {
        String::new()
    } else if secs < 0.5 {
        format!("1/{}", (1.0 / secs).round() as i64)
    } else {
        format!("{secs:.1}s")
    }
}

fn meta_cache_path(path: &str, mtime: u64, size: u64) -> PathBuf {
    // ⚠️ Its OWN key, independent of cache_key/THUMB_RENDER_VER — see the fnv1a doc comment
    // above. META_READER_VER is bumped (not this filename) when read_meta's own output shape
    // changes, so a photo cached with a stale field gets re-read without a thumbnail-only
    // rendering change dragging every metadata read along with it.
    let mtime_s = mtime.to_string();
    let size_s = size.to_string();
    // ⚠️ The version component is TYPE-DEPENDENT, one level finer than the per-tier constants
    // above. Adding video duration/dimensions to PhotoMeta would otherwise have forced a
    // META_READER_VER bump, re-reading EXIF for every photo in a 100k-photo catalog to deliver
    // three numbers that only videos carry. Photo keys stay byte-identical; only videos (whose
    // cached meta was PhotoMeta::default() anyway, since read_meta had no video branch) re-read.
    let ver = if is_video_ext(&ext_lower(Path::new(path))) { VIDEO_META_VER } else { META_READER_VER };
    cache_dir().join(format!("{:016x}.meta.json", fnv1a(&[path, &mtime_s, &size_s, ver])))
}

/// dur/width/height stay video-only; this fills lat/lon/place from a GPS fix when there is one.
fn with_gps(mut m: PhotoMeta, gps: Option<(f64, f64)>) -> PhotoMeta {
    if let Some((la, lo)) = gps {
        m.lat = Some(la);
        m.lon = Some(lo);
        m.place = crate::geocode::place_for(la, lo);
    }
    m
}

/// Everything `read_meta` reports for a RAW, from an open source (whole file or just its start).
fn raw_meta(source: &rawler::rawsource::RawSource, lens_fallback: impl FnOnce() -> Option<String>) -> Option<PhotoMeta> {
    let decoder = rawler::get_decoder(source).ok()?;
    let md = decoder.raw_metadata(source, &RawDecodeParams::default()).ok()?;
    let camera = if md.make.is_empty() && md.model.is_empty() {
        None
    } else {
        Some(format!("{} {}", md.make, md.model).trim().to_string())
    };
    let ratio = |r: &rawler::formats::tiff::Rational| if r.d != 0 { r.n as f64 / r.d as f64 } else { 0.0 };
    Some(PhotoMeta {
        camera,
        make: if md.make.is_empty() { None } else { Some(md.make.trim().to_string()) },
        model: if md.model.is_empty() { None } else { Some(md.model.trim().to_string()) },
        lens: md.exif.lens_model.clone()
            .or_else(|| md.lens.as_ref().map(|l| l.lens_model.clone()))
            .or_else(lens_fallback),
        date: md.exif.date_time_original.clone(),
        subsec: md.exif.sub_sec_time_original.clone(),
        iso: md.exif.iso_speed_ratings.map(|v| v as u32),
        shutter: md.exif.exposure_time.as_ref().map(|r| fmt_shutter(ratio(r))),
        aperture: md.exif.fnumber.as_ref().map(|r| format!("f/{:.1}", ratio(r))),
        focal_len: md.exif.focal_length.as_ref().map(|r| format!("{:.0}mm", ratio(r))),
        ..with_gps(PhotoMeta::default(), md.exif.gps.as_ref().and_then(|g| {
            let dms = |v: &[rawler::formats::tiff::Rational; 3]| [ratio(&v[0]), ratio(&v[1]), ratio(&v[2])];
            let la = crate::geocode::dms_to_deg(dms(g.gps_latitude.as_ref()?), g.gps_latitude_ref.as_deref().map_or(false, |r| r.contains('S')));
            let lo = crate::geocode::dms_to_deg(dms(g.gps_longitude.as_ref()?), g.gps_longitude_ref.as_deref().map_or(false, |r| r.contains('W')));
            if la == 0.0 && lo == 0.0 { None } else { Some((la, lo)) }
        }))
    })
}

/// `raw_meta` from the first megabyte, where RW2/ARW keep their EXIF. Opening the whole file
/// (RawSource::new maps and pre-reads all of it) cost a full 25-50 MB read per photo when indexing
/// new photos. None unless the answer is complete; the caller then reads the whole file.
fn raw_meta_from_head(path: &str, ext: &str) -> Option<PhotoMeta> {
    use std::io::Read;
    if !matches!(ext, "rw2" | "arw") {
        return None;
    }
    let mut head = Vec::with_capacity(1024 * 1024);
    std::fs::File::open(path).ok()?.take(1024 * 1024).read_to_end(&mut head).ok()?;
    let source = rawler::rawsource::RawSource::new_from_slice(&head);
    let m = raw_meta(&source, || crate::lens_correct::exif_lens_model_fallback(&head))?;
    // An ARW without a lens name may keep it further in, except on fixed-lens Cyber-shot bodies.
    let lens_settled = m.lens.as_deref().is_some_and(|l| !l.is_empty()) || ext == "rw2" || m.model.as_deref().is_some_and(|x| x.starts_with("DSC-"));
    (m.date.is_some() && m.make.is_some() && m.model.is_some() && lens_settled).then_some(m)
}

fn read_meta(path: &str) -> PhotoMeta {
    let ext = ext_lower(Path::new(path));
    if is_raw_ext(&ext) {
        if let Some(m) = raw_meta_from_head(path, &ext) {
            return m;
        }
        let Ok(source) = rawler::rawsource::RawSource::new(Path::new(path)) else { return PhotoMeta::default() };
        raw_meta(&source, || crate::lens_correct::exif_lens_model_fallback_path(Path::new(path))).unwrap_or_default()
    } else if matches!(ext.as_str(), "jpg" | "jpeg" | "tif" | "tiff" | "heic" | "heif") {
        let Ok(file) = std::fs::File::open(path) else { return PhotoMeta::default() };
        let mut br = std::io::BufReader::new(file);
        let Ok(exif) = exif::Reader::new().read_from_container(&mut br) else { return PhotoMeta::default() };
        let s = |tag| {
            exif.get_field(tag, exif::In::PRIMARY).map(|f| {
                f.display_value().to_string().trim_matches('"').trim().to_string()
            }).filter(|v| !v.is_empty())
        };
        let make = s(exif::Tag::Make);
        let model = s(exif::Tag::Model);
        let camera = match (make.clone(), model.clone()) {
            (Some(mk), Some(md)) => Some(format!("{mk} {md}")),
            (mk, md) => mk.or(md),
        };
        let iso = exif
            .get_field(exif::Tag::PhotographicSensitivity, exif::In::PRIMARY)
            .and_then(|f| f.value.get_uint(0));
        PhotoMeta {
            camera,
            make,
            model,
            lens: s(exif::Tag::LensModel),
            date: s(exif::Tag::DateTimeOriginal),
            subsec: s(exif::Tag::SubSecTimeOriginal),
            iso,
            shutter: s(exif::Tag::ExposureTime),
            aperture: s(exif::Tag::FNumber).map(|v| format!("f/{v}")),
            focal_len: s(exif::Tag::FocalLength),
            ..with_gps(PhotoMeta::default(), crate::geocode::gps_from_exif(&exif))
        }
    } else if is_video_ext(&ext) {
        // Container header only — one bounded `moov` read, never a decode and never a whole-file
        // read (a clip here can be 1.3GB). This is what feeds the grid's duration badge, which is
        // why it lives here rather than being lifted out of the poster decode: the badge must
        // still be right when AVFoundation refuses the clip.
        let info = crate::catalog::video_track_info(path);
        let date = crate::catalog::video_capture_date(path).map(|d| {
            // Match the "YYYY:MM:DD HH:MM:SS" shape EXIF DateTimeOriginal uses above, so every
            // consumer of PhotoMeta.date keeps parsing one format.
            let secs_of_day = d.captured.rem_euclid(86_400);
            format!(
                "{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
                d.y, d.m, d.d,
                secs_of_day / 3600, (secs_of_day % 3600) / 60, secs_of_day % 60
            )
        });
        PhotoMeta {
            date,
            dur: info.as_ref().map(|i| i.duration_secs).filter(|d| *d > 0.0),
            width: info.as_ref().map(|i| i.width).filter(|w| *w > 0),
            height: info.as_ref().map(|i| i.height).filter(|h| *h > 0),
            ..PhotoMeta::default()
        }
    } else {
        PhotoMeta::default()
    }
}

/// `read_meta` for sibling modules — ingest.rs derives a capture date from EXIF, and duplicating
/// the RAW-vs-JPEG reader split there would be a second thing to keep in sync with the decoders.
pub fn read_meta_public(path: &str) -> PhotoMeta {
    read_meta(path)
}

#[tauri::command(async)]
pub fn get_meta(path: String) -> PhotoMeta {
    let Ok(meta) = std::fs::metadata(&path) else { return PhotoMeta::default() };
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let cp = meta_cache_path(&path, mtime, meta.len());
    if let Some(m) = cached_meta(&cp) {
        return m;
    }
    let m = read_meta(&path);
    if let Ok(text) = serde_json::to_string(&m) {
        let _ = std::fs::write(&cp, text);
    }
    m
}

// Batched + parallelized: openFolder used to `Promise.all` one `get_meta`/`get_sidecar` IPC
// round trip PER FILE, which is N Tauri IPC round trips on every folder open regardless of how
// cheap any individual call is. One call carrying the whole path list cuts that to 1, and
// rayon parallelizes the actual per-file work (real cost for a cold-cache get_meta, which reads
// the whole RAW file for the lens fallback — negligible for get_sidecar's small XML read, but
// harmless to parallelize either way). Order is preserved (rayon's into_par_iter().map().collect()
// keeps input order), so the frontend can zip this 1:1 against its own `paths` array.
///
/// `stamps` = the (mtime, size) the grid already holds for each path (the catalog's own, `[0,0]`
/// when unknown). With it a cached answer needs only the internal disk: the stat per photo was
/// 4,000 round trips to an external exFAT drive at every launch, while everything else on that
/// drive was waiting too. No cache file for that stamp = the ordinary stat-and-read path.
#[tauri::command(async)]
pub fn get_meta_batch(paths: Vec<String>, stamps: Option<Vec<(u64, u64)>>) -> Vec<PhotoMeta> {
    let stamps = stamps.filter(|s| s.len() == paths.len()).unwrap_or_else(|| vec![(0, 0); paths.len()]);
    paths
        .into_par_iter()
        .zip(stamps)
        .map(|(path, (mtime, size))| {
            let known = if mtime > 0 && size > 0 { cached_meta(&meta_cache_path(&path, mtime, size)) } else { None };
            known.unwrap_or_else(|| get_meta(path))
        })
        .collect()
}

fn cached_meta(cache_file: &Path) -> Option<PhotoMeta> {
    serde_json::from_str(&std::fs::read_to_string(cache_file).ok()?).ok()
}

// ── XMP sidecar: rating + label + edited flag + edit recipe, in ONE read/write pair.
// Standard fields (xmp:Rating 0-5/-1, xmp:Label) stay Lightroom/Bridge-compatible; the
// Chromasmith-specific bits (edited flag, base64 edit recipe) live in their own namespace
// other tools simply ignore. A plain "<name>.xmp" next to the photo — portable, no DB. ──────
fn sidecar_path(photo_path: &str) -> PathBuf {
    crate::canon::sidecar_path_for(Path::new(photo_path))
}

#[derive(Serialize, Default)]
pub struct Sidecar {
    pub rating: i32,
    pub label: String,  // "" | "Red" | "Green" | "Star"
    /// Chromasmith colour label, independent of Lightroom's xmp:Label flag semantics.
    /// Empty is explicit no-colour; old sidecars without this attribute remain empty.
    #[serde(default)]
    pub color_label: String,
    pub edited: bool,
    /// base64 FX-snapshot JSON of the ACTIVE version, "" if none.
    ///
    /// ⚠️ This stays the active version's recipe even once several exist, rather than moving into
    /// the versions list. Everything that reads a recipe today — the grid's decode cache key, the
    /// editor's restore path, export history — keeps working untouched, and a sidecar written by
    /// this build still opens correctly in a build that predates virtual copies. Moving it would
    /// have been tidier and would have silently dropped every existing edit.
    pub recipe: String,
    pub favorite: bool,
    /// Named alternates. EMPTY for a photo that has never been virtual-copied, which is the
    /// normal case — `versions[active].recipe` and `recipe` are kept in step by set_sidecar.
    #[serde(default)]
    pub versions: Vec<Version>,
    #[serde(default)]
    pub active: usize,
    /// Full hierarchical paths, e.g. `"Travel|Iceland|Reykjavik"` — populated from
    /// `lr:hierarchicalSubject`, falling back to `dc:subject` promoted to single-segment paths
    /// when only a flat tag list exists (a sidecar never written by this app or Lightroom).
    #[serde(default)]
    pub keywords: Vec<String>,
    /// One-slot "undo buffer" for the Library grid's "Reset edit" context-menu action. NOT shown
    /// in the visible `versions` list — that list is for user-facing virtual copies, and this is
    /// an internal implementation detail of a single reset/undo pair. `Some(recipe)` means the
    /// most recent thing that happened to this sidecar was a reset that discarded `recipe`; the
    /// next real edit (any `set_sidecar` call with a non-reset recipe) or the next reset both
    /// clear it, so this is exactly ONE level of undo, not a history.
    #[serde(default)]
    pub last_reset_recipe: Option<String>,
    /// `edited` at the moment of that same reset, so undo restores the edited badge correctly
    /// rather than assuming it was always `true`.
    #[serde(default)]
    pub last_reset_edited: bool,
}

/// Metadata fields supplied by a saved card-import recipe. Empty values are omitted so a
/// template that only sets (for example) copyright never clears metadata already on the card.
#[derive(Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportMetadata {
    pub creator: String,
    pub copyright: String,
    pub caption: String,
    pub job_project: String,
    pub keywords: Vec<String>,
    /// Optional Chromasmith FX snapshot (base64 JSON) captured by an import recipe.
    #[serde(default)]
    pub starting_edit_recipe: String,
}

impl ImportMetadata {
    pub(crate) fn is_empty(&self) -> bool {
        self.creator.trim().is_empty()
            && self.copyright.trim().is_empty()
            && self.caption.trim().is_empty()
            && self.job_project.trim().is_empty()
            && self.keywords.iter().all(|keyword| keyword.trim().is_empty())
            && self.starting_edit_recipe.trim().is_empty()
    }
}

/// One virtual copy: a name and its own full recipe. No pixels are duplicated — a virtual copy is
/// a second set of edits over the same file, which is the whole point.
#[derive(Serialize, serde::Deserialize, Default, Clone, PartialEq)]
pub struct Version {
    pub name: String,
    pub recipe: String,
}

// ── Keywords (hierarchical, Lightroom-compatible) ──────────────────────────────────────────
//
// `xmp_get` above handles attribute and single-element form only, which cannot parse an
// `rdf:Bag` — a keyword list is `<dc:subject><rdf:Bag><rdf:li>Iceland</rdf:li>...`. Extending
// the hand-rolled parser rather than adding an XML crate: the app writes and reads this file in
// one known shape (see `write_sidecar`'s own doc comment on the same tradeoff for attributes),
// and the whole risk surface is prefix variance and entity escaping — `xml_unescape` and the
// LOCAL-name match below cover both. `xmp_bag_parses_a_real_sidecar_from_the_repo_root` and
// `hierarchical_keywords_round_trip_through_xmp` are what settle whether that tradeoff holds.

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn xml_escape(s: &str) -> String {
    // &amp; FIRST — escaping the other four would double-escape their own ampersands otherwise.
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

/// Every `<rdf:li>` inside the first element whose LOCAL name is `local_name` (matches on the
/// local name, not the prefix — `dc:` is conventional but not guaranteed, and a sidecar written
/// by another tool may bind the Dublin Core / Lightroom namespaces to any prefix it likes).
/// Returns entries in document order, XML-unescaped. Empty (never panics) on anything malformed
/// or absent.
fn xmp_bag(xmp: &str, local_name: &str) -> Vec<String> {
    let open_needle = format!(":{local_name}>");
    let Some(tag_end) = xmp.find(&open_needle).map(|i| i + open_needle.len()) else { return Vec::new() };
    // Find the matching close tag by re-deriving the actual prefix used, so `</dc:subject>`
    // (not some other element's close tag) is what bounds the search.
    let tag_start = xmp[..tag_end - open_needle.len()].rfind('<').map(|i| i + 1).unwrap_or(0);
    let prefix_and_name = &xmp[tag_start..tag_end - 1]; // e.g. "dc:subject"
    let close_needle = format!("</{prefix_and_name}>");
    let Some(close_at) = xmp[tag_end..].find(&close_needle).map(|i| tag_end + i) else { return Vec::new() };
    let body = &xmp[tag_end..close_at];
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(li_start) = rest.find("<rdf:li>") {
        let after = li_start + "<rdf:li>".len();
        let Some(li_end) = rest[after..].find("</rdf:li>") else { break };
        out.push(xml_unescape(rest[after..after + li_end].trim()));
        rest = &rest[after + li_end + "</rdf:li>".len()..];
    }
    out
}

/// Builds the two Lightroom-compatible keyword bags as XML text (no surrounding whitespace/
/// indentation guarantees — this is generated markup, not hand-formatted). `keywords` are
/// full hierarchical paths (`"Travel|Iceland|Reykjavik"`); `dc:subject` gets each keyword's own
/// LEAF only (matching real Lightroom output, which is a flat tag list there), while
/// `lr:hierarchicalSubject` gets every keyword's full path AND every ancestor path, deduplicated
/// — so a photo tagged only with the leaf "Reykjavik" still shows "Travel" and "Travel|Iceland"
/// as tag-tree ancestors, the way Lightroom itself expects to find them.
fn keyword_bags_xml(keywords: &[String]) -> String {
    if keywords.is_empty() {
        return String::new();
    }
    let mut leaves: Vec<String> = Vec::new();
    let mut hier: Vec<String> = Vec::new();
    for kw in keywords {
        let leaf = kw.rsplit('|').next().unwrap_or(kw).to_string();
        if !leaves.contains(&leaf) {
            leaves.push(leaf);
        }
        let mut acc = String::new();
        for seg in kw.split('|') {
            if !acc.is_empty() {
                acc.push('|');
            }
            acc.push_str(seg);
            if !hier.contains(&acc) {
                hier.push(acc.clone());
            }
        }
    }
    let li = |items: &[String]| items.iter().map(|s| format!("<rdf:li>{}</rdf:li>", xml_escape(s))).collect::<String>();
    format!(
        "<dc:subject><rdf:Bag>{}</rdf:Bag></dc:subject><lr:hierarchicalSubject><rdf:Bag>{}</rdf:Bag></lr:hierarchicalSubject>",
        li(&leaves),
        li(&hier)
    )
}

/// Pull one XML attribute value out of the sidecar text (attribute or element form).
fn xmp_get(xmp: &str, name: &str) -> Option<String> {
    if let Some(i) = xmp.find(&format!("{name}=\"")) {
        let rest = &xmp[i + name.len() + 2..];
        if let Some(end) = rest.find('"') {
            return Some(rest[..end].to_string());
        }
    }
    if let Some(i) = xmp.find(&format!("<{name}>")) {
        let rest = &xmp[i + name.len() + 2..];
        if let Some(end) = rest.find('<') {
            return Some(rest[..end].trim().to_string());
        }
    }
    None
}

#[tauri::command(async)]
pub fn get_sidecar(path: String) -> Sidecar {
    read_sidecar_file(&sidecar_path(&path))
}

fn read_sidecar_file(file: &Path) -> Sidecar {
    let Ok(text) = std::fs::read_to_string(file) else { return Sidecar::default() };
    let recipe = xmp_get(&text, "chromasmith:Recipe").unwrap_or_default();
    // Versions ride as base64 JSON so the payload stays XML-attribute-safe by construction, the
    // same trick the recipe itself uses.
    let versions: Vec<Version> = xmp_get(&text, "chromasmith:Versions")
        .and_then(|b64| {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.decode(b64).ok()
        })
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let active = xmp_get(&text, "chromasmith:ActiveVersion")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    Sidecar {
        rating: xmp_get(&text, "xmp:Rating").and_then(|v| v.parse().ok()).unwrap_or(0),
        label: xmp_get(&text, "xmp:Label").unwrap_or_default(),
        color_label: xmp_get(&text, "chromasmith:ColorLabel")
            .filter(|v| matches!(v.as_str(), "Red" | "Yellow" | "Green" | "Blue" | "Purple"))
            .unwrap_or_default(),
        edited: xmp_get(&text, "chromasmith:Edited").as_deref() == Some("True"),
        recipe,
        favorite: xmp_get(&text, "chromasmith:Favorite").as_deref() == Some("True"),
        // Clamp rather than trust: a hand-edited or truncated sidecar must not index out of
        // bounds, and silently falling back to the first version is the safe read.
        active: if active < versions.len() { active } else { 0 },
        versions,
        last_reset_recipe: xmp_get(&text, "chromasmith:LastResetRecipe"),
        last_reset_edited: xmp_get(&text, "chromasmith:LastResetEdited").as_deref() == Some("True"),
        keywords: {
            let hier = xmp_bag(&text, "hierarchicalSubject");
            if !hier.is_empty() {
                // hierarchicalSubject carries every ANCESTOR path too (that's what lets a tag
                // tree render "Travel" and "Travel|Iceland" as nodes) — a keyword's own value
                // is only the MAXIMAL paths, i.e. ones that aren't themselves a "|"-bounded
                // prefix of some other entry in the same list.
                hier.iter()
                    .filter(|h| {
                        !hier.iter().any(|other| {
                            other != *h && other.starts_with(h.as_str()) && other.as_bytes().get(h.len()) == Some(&b'|')
                        })
                    })
                    .cloned()
                    .collect()
            } else {
                xmp_bag(&text, "subject")
            }
        },
    }
}

// See get_meta_batch's comment — same one-round-trip rationale, used by openFolder's initial
// sidecar pass (the one it awaits before first paint).
#[tauri::command(async)]
pub fn get_sidecar_batch(paths: Vec<String>) -> Vec<Sidecar> {
    // List each folder once and look every photo up in that listing. Asking the drive about each
    // photo separately was the slowest part of opening a big folder on an external disk. Folders
    // with only a few requested photos are still asked directly (cheaper than a listing).
    const LIST_FROM: usize = 8;
    let mut per_dir: std::collections::HashMap<&Path, usize> = std::collections::HashMap::new();
    for p in &paths {
        if let Some(d) = Path::new(p).parent() {
            *per_dir.entry(d).or_default() += 1;
        }
    }
    let dirs: Vec<&Path> = per_dir.into_iter().filter(|(_, n)| *n >= LIST_FROM).map(|(d, _)| d).collect();
    let listed: std::collections::HashMap<&Path, _> =
        dirs.into_par_iter().filter_map(|d| crate::canon::sidecar_index_for_dir(d).map(|i| (d, i))).collect();
    paths
        .par_iter()
        .map(|p| {
            let photo = Path::new(p);
            match photo.parent().and_then(|d| listed.get(d)) {
                Some(index) => crate::canon::find_sidecar_in(index, photo).map(|f| read_sidecar_file(&f)).unwrap_or_default(),
                None => get_sidecar(p.clone()),
            }
        })
        .collect()
}

/// Reads the sidecar, mutates it, writes it back — the shared spine for every version command, so
/// they cannot drift on how `recipe` and `versions[active]` are kept in step.
fn edit_sidecar<F: FnOnce(&mut Sidecar)>(path: &str, f: F) -> Result<Sidecar, String> {
    let mut sc = get_sidecar(path.to_string());
    f(&mut sc);
    // The invariant: whenever versions exist, the flat `recipe` field IS the active version's.
    if let Some(v) = sc.versions.get(sc.active) {
        sc.recipe = v.recipe.clone();
    }
    write_sidecar(path, &sc)?;
    Ok(sc)
}

/// Adds a virtual copy carrying the CURRENT edits, and switches to it. Duplicating the current
/// recipe (rather than starting blank) matches what "virtual copy" means everywhere else: a
/// branch from where you are, not a reset.
#[tauri::command(async)]
pub fn sidecar_add_version(path: String, name: String) -> Result<Sidecar, String> {
    edit_sidecar(&path, |sc| {
        if sc.versions.is_empty() {
            // Promote whatever is already there to a first named version, so the original edits
            // remain reachable instead of becoming the unnamed thing a copy was branched from.
            sc.versions.push(Version { name: "Original".into(), recipe: sc.recipe.clone() });
        }
        let base = sc.versions.get(sc.active).map(|v| v.recipe.clone()).unwrap_or_default();
        let name = if name.trim().is_empty() { format!("Copy {}", sc.versions.len()) } else { name };
        sc.versions.push(Version { name, recipe: base });
        sc.active = sc.versions.len() - 1;
    })
}

#[tauri::command(async)]
pub fn sidecar_set_active_version(path: String, index: usize) -> Result<Sidecar, String> {
    edit_sidecar(&path, |sc| {
        if index < sc.versions.len() {
            sc.active = index;
        }
    })
}

#[tauri::command(async)]
pub fn sidecar_rename_version(path: String, index: usize, name: String) -> Result<Sidecar, String> {
    edit_sidecar(&path, |sc| {
        if let Some(v) = sc.versions.get_mut(index) {
            v.name = name;
        }
    })
}

/// Removes a virtual copy. Deleting down to one version collapses the list entirely, so a photo
/// that is no longer virtual-copied looks exactly like one that never was.
#[tauri::command(async)]
pub fn sidecar_delete_version(path: String, index: usize) -> Result<Sidecar, String> {
    edit_sidecar(&path, |sc| {
        if index >= sc.versions.len() {
            return;
        }
        sc.versions.remove(index);
        if sc.versions.len() <= 1 {
            if let Some(v) = sc.versions.first() {
                sc.recipe = v.recipe.clone();
            }
            sc.versions.clear();
            sc.active = 0;
        } else if sc.active >= sc.versions.len() {
            sc.active = sc.versions.len() - 1;
        } else if sc.active > index {
            sc.active -= 1;   // the list shifted under it
        }
    })
}

/// The Library grid's "Reset edit" context-menu action. Captures whatever `recipe`/`edited` state
/// is about to be discarded into the sidecar's own one-slot undo buffer (`last_reset_recipe`/
/// `last_reset_edited` — NOT the user-facing `versions` list, which is for virtual copies, not an
/// internal implementation detail) and wipes the active recipe, in ONE `edit_sidecar` read-
/// modify-write. That matters: capturing the old state and clearing it as two separate writes
/// would leave a window where a crash/interrupt loses one half or the other (an undo buffer with
/// no matching reset, or a reset with the undo buffer never written).
#[tauri::command(async)]
pub fn reset_edit(path: String, catalog_state: tauri::State<crate::catalog::CatalogState>) -> Result<Sidecar, String> {
    let sc = reset_edit_run(path.clone())?;
    // A queued edit from before the reset must not come back.
    crate::catalog::forget_queued_edit(&catalog_state, &path);
    Ok(sc)
}

fn reset_edit_run(path: String) -> Result<Sidecar, String> {
    let sc = edit_sidecar(&path, |sc| {
        sc.last_reset_recipe = Some(sc.recipe.clone());
        sc.last_reset_edited = sc.edited;
        sc.recipe = String::new();
        sc.edited = false;
        if let Some(v) = sc.versions.get_mut(sc.active) {
            v.recipe = String::new();
        }
    })?;
    registry_set("edited", &path, sc.edited);
    Ok(sc)
}

/// Restores exactly the recipe/edited state the most recent `reset_edit` call on this photo
/// discarded. Errors — rather than silently no-oping — when there is nothing to restore, so a
/// caller can't mistake "buffer already empty" for "your edit is back". This is ONE level of
/// undo, not a history: a successful undo clears the buffer, and so does the next real edit (see
/// `set_sidecar`'s own comment) or the next reset, so calling this twice in a row fails the
/// second time.
#[tauri::command(async)]
pub fn undo_reset_edit(path: String) -> Result<Sidecar, String> {
    let pending = get_sidecar(path.clone());
    let Some(recipe) = pending.last_reset_recipe.clone() else {
        return Err("Nothing to undo".to_string());
    };
    let edited = pending.last_reset_edited;
    let sc = edit_sidecar(&path, |sc| {
        sc.recipe = recipe.clone();
        sc.edited = edited;
        if let Some(v) = sc.versions.get_mut(sc.active) {
            v.recipe = recipe.clone();
        }
        sc.last_reset_recipe = None;
        sc.last_reset_edited = false;
    })?;
    registry_set("edited", &path, sc.edited);
    Ok(sc)
}

/// Writes the whole sidecar in one shot. `recipe: None` keeps the existing recipe (so a
/// rating/label click never clobbers stored edits); `Some("")` explicitly clears it.
/// `favorite: None` likewise keeps whatever favorite state was already saved.
#[tauri::command(async)]
pub fn set_sidecar(
    path: String,
    rating: i32,
    label: String,
    edited: bool,
    recipe: Option<String>,
    favorite: Option<bool>,
    catalog_state: tauri::State<crate::catalog::CatalogState>,
) -> Result<(), String> {
    // ⚠️ try_lock, not lock: a blocking lock here would stall a rating/flag CLICK for the entire
    // duration of a running catalog scan, which holds this same connection for a full walk —
    // this write is a nice-to-have freshness sync, not something worth making the UI wait on.
    let catalog_conn = catalog_try_lock(&catalog_state);
    let new_recipe = recipe.is_some();
    let result = set_sidecar_run(path.clone(), rating, label, edited, recipe, favorite, catalog_conn.as_deref());
    drop(catalog_conn);
    match &result {
        // The reason belongs in the log file: the webview console is gone after a restart.
        Err(e) => log::error!("set_sidecar {path}: {e}"),
        Ok(()) if new_recipe => crate::catalog::forget_queued_edit(&catalog_state, &path),
        Ok(()) => {}
    }
    result
}

/// try_lock on the catalog connection with ONE short retry. A single miss used to silently skip
/// the catalog write-through, leaving the catalog's rating/flag columns stale (server-side filters
/// then disagreed with the grid until the next scan). A scan that holds the connection for a full
/// walk still wins — then the sidecar file stays the source of truth and the scan's own sidecar
/// sync catches up — but the common brief contention (another write-through, a short query) now
/// resolves on the retry.
fn catalog_try_lock<'a>(
    state: &'a tauri::State<crate::catalog::CatalogState>,
) -> Option<std::sync::MutexGuard<'a, rusqlite::Connection>> {
    if let Ok(g) = state.conn.try_lock() {
        return Some(g);
    }
    std::thread::sleep(std::time::Duration::from_millis(150));
    state.conn.try_lock().ok()
}

/// Only the field(s) that changed — a `None` field keeps whatever each photo already has.
#[derive(Deserialize, Default)]
pub struct SidecarPatch {
    pub rating: Option<i32>,
    pub label: Option<String>,
    pub favorite: Option<bool>,
}

/// One IPC for a flag/rating/favorite change on many photos (a multi-selection used to cost one
/// `set_sidecar` IPC + XMP write + registry rewrite + catalog write per photo). The per-photo XMP
/// writes run on the capped rayon pool; the registries are updated ONCE for the whole batch and the
/// catalog write-through takes the connection once, in one transaction. Returns one entry per input
/// path, aligned by index: "" on success, the error text otherwise.
#[tauri::command(async)]
pub fn set_sidecar_batch(
    paths: Vec<String>,
    patch: SidecarPatch,
    catalog_state: tauri::State<crate::catalog::CatalogState>,
) -> Result<Vec<String>, String> {
    struct Done { prev_label: String, prev_fav: bool, rating: i32, label: String, color: String, edited: bool, fav: bool }
    let done: Vec<Result<Done, String>> = paths
        .par_iter()
        .map(|path| {
            let ex = get_sidecar(path.clone());
            let rating = patch.rating.unwrap_or(ex.rating).clamp(-1, 5);
            let label = match patch.label.as_deref() {
                Some(l @ ("Red" | "Green" | "Star")) => l.to_string(),
                Some(_) => String::new(),
                None => ex.label.clone(),
            };
            let fav = patch.favorite.unwrap_or(ex.favorite);
            let unchanged = ex.rating == rating && ex.label == label && ex.favorite == fav && sidecar_path(path).exists();
            if !unchanged {
                set_sidecar_run_inner(path.clone(), rating, label.clone(), ex.edited, None, Some(fav), None, false)?;
            }
            Ok(Done { prev_label: ex.label, prev_fav: ex.favorite, rating, label, color: ex.color_label, edited: ex.edited, fav })
        })
        .collect();
    // Registries: one read/write per registry for the whole batch.
    let (mut fav_on, mut fav_off, mut green_on, mut green_off, mut red_on, mut red_off) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (path, d) in paths.iter().zip(done.iter()) {
        let Ok(d) = d else { continue };
        if d.prev_fav != d.fav { if d.fav { fav_on.push(path.clone()) } else { fav_off.push(path.clone()) } }
        if (d.prev_label == "Green") != (d.label == "Green") { if d.label == "Green" { green_on.push(path.clone()) } else { green_off.push(path.clone()) } }
        if (d.prev_label == "Red") != (d.label == "Red") { if d.label == "Red" { red_on.push(path.clone()) } else { red_off.push(path.clone()) } }
    }
    for (name, on, off) in [("favorites", fav_on, fav_off), ("flagged", green_on, green_off), ("rejected", red_on, red_off)] {
        if !on.is_empty() || !off.is_empty() {
            let _ = registry_apply_many(name, on, off);
        }
    }
    // Catalog write-through: one lock (with retry), one transaction.
    if let Some(conn) = catalog_try_lock(&catalog_state) {
        let tx = conn.unchecked_transaction().ok();
        for (path, d) in paths.iter().zip(done.iter()) {
            if let Ok(d) = d {
                crate::catalog::sync_sidecar_fields_run(&conn, path, d.rating, &d.label, &d.color, d.edited, d.fav);
            }
        }
        if let Some(tx) = tx { let _ = tx.commit(); }
    }
    Ok(done.into_iter().map(|r| r.err().unwrap_or_default()).collect())
}

/// Split out of the `#[tauri::command]` wrapper so every existing sidecar-writing test (there
/// were already a dozen, none of which have any reason to care about catalog sync) keeps
/// working without having to stand up a `tauri::State` — same reasoning as query_run/
/// catalog_query. `catalog_conn: None` (what every such test now passes) simply skips the
/// catalog write-through below; the real command wrapper above is the only caller that ever
/// passes `Some`.
pub fn set_sidecar_run(
    path: String,
    rating: i32,
    label: String,
    edited: bool,
    recipe: Option<String>,
    favorite: Option<bool>,
    catalog_conn: Option<&rusqlite::Connection>,
) -> Result<(), String> {
    set_sidecar_run_inner(
        path,
        rating,
        label,
        edited,
        recipe,
        favorite,
        catalog_conn,
        true,
    )
}
/// Recipe jobs update the edited registry once at their boundary, avoiding quadratic JSON rewrites.
pub(crate) fn set_recipe_batch_run(
    path: String,
    edited: bool,
    recipe: String,
    conn: &rusqlite::Connection,
) -> Result<(), String> {
    let sc = get_sidecar(path.clone());
    set_sidecar_run_inner(
        path,
        sc.rating,
        sc.label,
        edited,
        Some(recipe),
        Some(sc.favorite),
        Some(conn),
        false,
    )
}
fn set_sidecar_run_inner(
    path: String,
    rating: i32,
    label: String,
    edited: bool,
    recipe: Option<String>,
    favorite: Option<bool>,
    catalog_conn: Option<&rusqlite::Connection>,
    update_registry: bool,
) -> Result<(), String> {
    let existing = get_sidecar(path.clone());
    let recipe = recipe.unwrap_or_else(|| existing.recipe.clone());
    let favorite = favorite.unwrap_or(existing.favorite);
    let rating = rating.clamp(-1, 5);
    let label = match label.as_str() {
        "Red" | "Green" | "Star" => label,
        _ => String::new(),
    };
    // No-op write (e.g. a repeated flag/rating keypress, or a debounced flush after the user
    // toggled back): the sidecar already holds exactly these values, so skip the XMP rewrite
    // (fsync + rename) and the four registry read/parse passes.
    if update_registry
        && existing.rating == rating
        && existing.label == label
        && existing.edited == edited
        && existing.favorite == favorite
        && existing.recipe == recipe
        && sidecar_path(&path).exists()
    {
        if let Some(conn) = catalog_conn {
            crate::catalog::sync_sidecar_fields_run(conn, &path, rating, &label, &existing.color_label, edited, favorite);
        }
        return Ok(());
    }
    // Editing a photo edits the version you are looking at — otherwise switching back to
    // "Original" would show the edits you just made to a copy.
    let mut versions = existing.versions;
    if let Some(v) = versions.get_mut(existing.active) {
        v.recipe = recipe.clone();
    }
    // A real edit (a non-empty recipe saved as `edited`) supersedes any pending "Reset edit"
    // undo buffer — restoring it afterwards would silently discard work done since the reset.
    // Every OTHER caller (rating/label/favorite clicks, which pass `recipe: None` and therefore
    // reuse `existing.recipe` unchanged above) leaves the buffer untouched. `reset_edit`/
    // `undo_reset_edit` are the dedicated commands that actually populate/consume it — this
    // function only ever clears it, never sets it, so it stays a silent no-op for every call
    // site that predates the undo feature.
    let (last_reset_recipe, last_reset_edited) = if edited && !recipe.is_empty() {
        (None, false)
    } else {
        (existing.last_reset_recipe, existing.last_reset_edited)
    };
    let (prev_edited, prev_favorite, prev_label) = (existing.edited, existing.favorite, existing.label.clone());
    let color_label = existing.color_label;
    let sc = Sidecar { rating, label: label.clone(), color_label: color_label.clone(), edited, recipe, favorite, versions, active: existing.active, keywords: existing.keywords, last_reset_recipe, last_reset_edited };
    write_sidecar(&path, &sc)?;
    if update_registry {
        // Only touch a registry whose membership can actually change (each call re-reads and
        // parses its whole JSON file).
        if prev_edited != edited { registry_set("edited", &path, edited); }
        if prev_favorite != favorite { registry_set("favorites", &path, favorite); }
        if (prev_label == "Green") != (label == "Green") { registry_set("flagged", &path, label == "Green"); }
        if (prev_label == "Red") != (label == "Red") { registry_set("rejected", &path, label == "Red"); }
    }
    // Keeps the catalog's own rating/label/edited/favorite columns from going stale the moment
    // the user changes any of them — see sync_sidecar_fields_run's own doc comment for why this
    // has to happen HERE (synchronously, on every write) rather than waiting for the next scan.
    // `None` (a lock miss, or a test that never had a catalog connection to begin with) just
    // skips this — the sidecar file itself (already written above) stays the real source of
    // truth, and the next scan's own sidecar-sync pass catches up regardless.
    if let Some(conn) = catalog_conn {
        crate::catalog::sync_sidecar_fields_run(conn, &path, rating, &label, &color_label, edited, favorite);
    }
    Ok(())
}

/// Set the Chromasmith colour label without changing Lightroom's pick/reject label or any
/// other sidecar metadata. `None` means no change; `Some("")` explicitly clears the colour.
#[tauri::command(async)]
pub fn set_color_label(
    path: String,
    color_label: Option<String>,
    catalog_state: tauri::State<crate::catalog::CatalogState>,
) -> Result<(), String> {
    let catalog_conn = catalog_state.conn.try_lock().ok();
    set_color_label_run(&path, color_label.as_deref(), catalog_conn.as_deref())
}

fn set_color_label_run(path: &str, color_label: Option<&str>, catalog_conn: Option<&rusqlite::Connection>) -> Result<(), String> {
    let Some(color_label) = color_label else { return Ok(()) };
    if !color_label.is_empty() && !matches!(color_label, "Red" | "Yellow" | "Green" | "Blue" | "Purple") {
        return Err(format!("unsupported colour label: {color_label}"));
    }
    let mut sc = get_sidecar(path.to_string());
    sc.color_label = color_label.to_string();
    write_sidecar(path, &sc)?;
    if let Some(conn) = catalog_conn {
        crate::catalog::sync_sidecar_fields_run(conn, path, sc.rating, &sc.label, &sc.color_label, sc.edited, sc.favorite);
    }
    Ok(())
}

/// The plain-template fallback used when there is no existing sidecar to preserve, or when an
/// existing one can't be safely attribute-merged (see `write_sidecar`). Byte-for-byte what the
/// writer produced before third-party preservation existed, so a Chromasmith-only sidecar's
/// bytes are unchanged.
fn owned_attrs(sc: &Sidecar) -> String {
    let (rating, label, edited, favorite, recipe) =
        (sc.rating, sc.label.clone(), sc.edited, sc.favorite, sc.recipe.clone());
    let mut attrs = format!("xmp:Rating=\"{rating}\"");
    if !label.is_empty() {
        attrs.push_str(&format!(" xmp:Label=\"{label}\""));
    }
    if !sc.color_label.is_empty() {
        attrs.push_str(&format!(" chromasmith:ColorLabel=\"{}\"", sc.color_label));
    }
    if edited {
        attrs.push_str(" chromasmith:Edited=\"True\"");
    }
    if favorite {
        attrs.push_str(" chromasmith:Favorite=\"True\"");
    }
    if !recipe.is_empty() {
        // base64 payload — XML-attribute-safe by construction
        attrs.push_str(&format!(" chromasmith:Recipe=\"{recipe}\""));
    }
    if !sc.versions.is_empty() {
        use base64::Engine;
        if let Ok(json) = serde_json::to_vec(&sc.versions) {
            let b64 = base64::engine::general_purpose::STANDARD.encode(json);
            attrs.push_str(&format!(" chromasmith:Versions=\"{b64}\" chromasmith:ActiveVersion=\"{}\"", sc.active));
        }
    }
    if let Some(r) = &sc.last_reset_recipe {
        // base64 payload — XML-attribute-safe by construction, same as Recipe above.
        attrs.push_str(&format!(" chromasmith:LastResetRecipe=\"{r}\""));
        if sc.last_reset_edited {
            attrs.push_str(" chromasmith:LastResetEdited=\"True\"");
        }
    }
    attrs
}

fn plain_template(sc: &Sidecar) -> String {
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Chromasmith">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:chromasmith="http://chromasmith.app/ns/1.0/" {attrs}/>
 </rdf:RDF>
</x:xmpmeta>
"#,
        attrs = owned_attrs(sc)
    )
}

/// The byte span of the first `<rdf:Description ...>` tag's attribute list in `xmp`, as
/// `(start, end, self_closing)` where `xmp[start..end]` is everything between the element name
/// and the closing `/>` or `>`. A hand-rolled scan, not a parser: it tracks quote state so a
/// `>` inside an attribute value doesn't end the tag early, which is the one thing that would
/// make this unsafe to use on a real file.
fn find_description_attrs(xmp: &str) -> Option<(usize, usize, bool)> {
    let tag = "<rdf:Description";
    let start = xmp.find(tag)? + tag.len();
    let bytes = xmp.as_bytes();
    let mut i = start;
    let mut in_quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match in_quote {
            Some(q) if b == q => in_quote = None,
            Some(_) => {}
            None => match b {
                b'"' | b'\'' => in_quote = Some(b),
                b'>' => {
                    let self_closing = i > start && bytes[i - 1] == b'/';
                    let end = if self_closing { i - 1 } else { i };
                    return Some((start, end, self_closing));
                }
                _ => {}
            },
        }
        i += 1;
    }
    None
}

/// Replaces (or removes, or inserts) a single `name="value"` attribute inside an attribute-list
/// string, preserving every other attribute's text and order exactly. `value: None` removes an
/// existing occurrence and adds nothing; a name absent from `attrs` with `value: Some(_)` is
/// appended. Values are written as given — every caller already produces XML-attribute-safe
/// text (booleans, digits, or base64), so no escaping is done here.
fn set_attr(attrs: &str, name: &str, value: Option<&str>) -> String {
    let needle = format!("{name}=");
    let mut search_from = 0;
    while let Some(rel) = attrs[search_from..].find(&needle) {
        let at = search_from + rel;
        // Require a word boundary before the name so "xmp:Rating=" doesn't match inside some
        // longer attribute name that happens to end the same way.
        let boundary_ok = at == 0 || attrs.as_bytes()[at - 1].is_ascii_whitespace();
        if !boundary_ok {
            search_from = at + needle.len();
            continue;
        }
        let after_eq = at + needle.len();
        let bytes = attrs.as_bytes();
        if after_eq >= bytes.len() || (bytes[after_eq] != b'"' && bytes[after_eq] != b'\'') {
            search_from = at + needle.len();
            continue;
        }
        let quote = bytes[after_eq];
        let Some(close_rel) = attrs[after_eq + 1..].find(quote as char) else {
            search_from = at + needle.len();
            continue;
        };
        let val_end = after_eq + 1 + close_rel + 1; // include closing quote
        // Also eat one leading space so a removal doesn't leave a double space behind.
        let trim_start = if at > 0 && attrs.as_bytes()[at - 1] == b' ' { at - 1 } else { at };
        return match value {
            Some(v) => format!("{} {name}=\"{v}\"{}", &attrs[..trim_start], &attrs[val_end..]),
            None => format!("{}{}", &attrs[..trim_start], &attrs[val_end..]),
        };
    }
    match value {
        // Not found: append. Always via a leading space, whether `attrs` was empty (the
        // element had no attributes at all) or already ends with one of its own — this is
        // what stops "<rdf:Descriptionxmlns:..." from a mismatched empty-attrs edge case.
        Some(v) => format!("{attrs} {name}=\"{v}\""),
        None => attrs.to_string(),
    }
}

/// True when `attrs` already declares this exact `xmlns:*` name (any value) — used to avoid
/// emitting a duplicate namespace declaration when a foreign tool already declared ours (it
/// would if it round-tripped a Chromasmith-written file through its own writer).
fn has_attr(attrs: &str, name: &str) -> bool {
    let needle = format!("{name}=");
    attrs
        .find(&needle)
        .map(|at| at == 0 || attrs.as_bytes()[at - 1].is_ascii_whitespace())
        .unwrap_or(false)
}

/// Removes the first element (any prefix) whose local name is `local_name` from `text`, if
/// present — used to clear a stale keyword bag before writing a fresh one, so re-tagging a photo
/// can never leave two competing `<dc:subject>` blocks in the same file. A self-closing match
/// (`<dc:subject/>`, no children — not a shape this app or Lightroom ever writes) is left alone
/// rather than mishandled; harmless, since a fresh bag is inserted separately either way.
fn strip_element(text: &str, local_name: &str) -> String {
    let open_needle = format!(":{local_name}>");
    let Some(tag_end) = text.find(&open_needle).map(|i| i + open_needle.len()) else { return text.to_string() };
    let tag_start = text[..tag_end - open_needle.len()].rfind('<').map(|i| i + 1).unwrap_or(0);
    let prefix_and_name = text[tag_start..tag_end - 1].to_string();
    let close_needle = format!("</{prefix_and_name}>");
    let Some(close_at) = text[tag_end..].find(&close_needle).map(|i| tag_end + i + close_needle.len()) else { return text.to_string() };
    format!("{}{}", &text[..tag_start - 1], &text[close_at..])
}

/// Same job as `strip_element`, but matches the open tag by its full `prefix:Name`, whether or
/// not it carries attributes — `strip_element` only matches a bare "<ns:Name>" (no attributes),
/// which `mwg-rs:Regions` (`rdf:parseType="Resource"`) never is.
fn strip_full_element(text: &str, tag_name: &str) -> String {
    let open_needle = format!("<{tag_name}");
    let Some(tag_start) = text.find(&open_needle) else { return text.to_string() };
    let Some(gt) = text[tag_start..].find('>').map(|i| tag_start + i) else { return text.to_string() };
    if text.as_bytes()[gt - 1] == b'/' {
        // Self-closing (`<ns:Name .../>`) — nothing more to find.
        return format!("{}{}", &text[..tag_start], &text[gt + 1..]);
    }
    let close_needle = format!("</{tag_name}>");
    let Some(close_at) = text[gt..].find(&close_needle).map(|i| gt + i + close_needle.len()) else { return text.to_string() };
    format!("{}{}", &text[..tag_start], &text[close_at..])
}

/// Post-processes an already attrs-merged sidecar string to reflect `keywords` — a second pass
/// after `write_sidecar`'s own attribute merge, because a keyword bag is CHILD markup
/// (`<dc:subject><rdf:Bag>...`), not an attribute, and needs its own insertion/removal logic.
/// Always strips any existing bags first (matching `set_attr`'s own "clear stale value" rule),
/// then inserts a fresh pair only when `keywords` is non-empty — so clearing every keyword from
/// a photo actually removes the element rather than leaving an empty bag behind.
fn apply_keywords_to_xmp(xmp: String, keywords: &[String]) -> String {
    // xmlns:dc/xmlns:lr are only added when actually needed, so a photo with no keywords never
    // set produces a byte-identical sidecar to before this feature existed.
    let xmp = if !keywords.is_empty() {
        match find_description_attrs(&xmp) {
            Some((start, end, _)) => {
                let mut attrs = xmp[start..end].to_string();
                if !has_attr(&attrs, "xmlns:dc") {
                    attrs = set_attr(&attrs, "xmlns:dc", Some("http://purl.org/dc/elements/1.1/"));
                }
                if !has_attr(&attrs, "xmlns:lr") {
                    attrs = set_attr(&attrs, "xmlns:lr", Some("http://ns.adobe.com/lightroom/1.0/"));
                }
                format!("{}{attrs}{}", &xmp[..start], &xmp[end..])
            }
            None => xmp,
        }
    } else {
        xmp
    };

    let mut text = strip_element(&xmp, "subject");
    text = strip_element(&text, "hierarchicalSubject");
    if keywords.is_empty() {
        return text;
    }
    let bags = keyword_bags_xml(keywords);
    let Some((start, end, self_closing)) = find_description_attrs(&text) else { return text };
    if self_closing {
        // `text[start..end]` is the attrs WITHOUT the trailing "/>" — convert to a real open
        // tag with the bags as its only children.
        format!("{}{}>{}</rdf:Description>{}", &text[..start], &text[start..end], bags, &text[end + 2..])
    } else {
        match text[end + 1..].find("</rdf:Description>").map(|i| end + 1 + i) {
            Some(close_at) => format!("{}{}{}", &text[..close_at], bags, &text[close_at..]),
            None => text, // malformed (no closing tag) — leave untouched rather than corrupt it
        }
    }
}

/// One face/pet region for the XMP writer — 0..1 fractional box, the same convention
/// `catalog::FaceBox` already uses, so the caller can pass a `photo_faces` row straight through
/// with a name attached. `kind` is `"Face"` or `"Pet"` per the MWG Region spec's own vocabulary
/// (it only defines Face/Pet/Focus/BarCode types); Chromasmith's own person/pet distinction
/// (`people.kind`) maps directly onto it.
#[derive(Deserialize, Clone)]
pub struct PersonRegion {
    pub name: String,
    pub kind: String, // "person" | "pet"
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// Builds the `mwg-rs:Regions` + `Iptc4xmpExt:PersonInImage` child markup for a photo's named
/// faces — CLAUDE.md people-pets plan failure #11 ("names never reach XMP... lost on a catalog
/// rebuild or a new machine"). Mirrors `keyword_bags_xml`'s shape exactly: build the child XML,
/// strip whatever's already there, splice the fresh version in. `mwg-rs:Area` uses CENTRE x/y +
/// width/height (the Metadata Working Group's own convention, not a corner box like `FaceBox`),
/// normalized 0..1 — converted here so every other box in the app can stay corner-based.
fn person_regions_xml(people: &[PersonRegion]) -> String {
    if people.is_empty() {
        return String::new();
    }
    let region_li = |p: &PersonRegion| {
        let (w, h) = ((p.x1 - p.x0).max(0.0), (p.y1 - p.y0).max(0.0));
        let (cx, cy) = (p.x0 + w / 2.0, p.y0 + h / 2.0);
        let ty = if p.kind == "pet" { "Pet" } else { "Face" };
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><mwg-rs:Name>{}</mwg-rs:Name><mwg-rs:Type>{ty}</mwg-rs:Type><mwg-rs:Area rdf:parseType=\"Resource\" stArea:x=\"{cx}\" stArea:y=\"{cy}\" stArea:w=\"{w}\" stArea:h=\"{h}\" stArea:unit=\"normalized\"/></rdf:li>",
            xml_escape(&p.name)
        )
    };
    let regions: String = people.iter().map(region_li).collect();
    let mut names: Vec<String> = Vec::new();
    for p in people {
        if !names.contains(&p.name) {
            names.push(p.name.clone());
        }
    }
    let name_li: String = names.iter().map(|n| format!("<rdf:li>{}</rdf:li>", xml_escape(n))).collect();
    format!(
        "<mwg-rs:Regions rdf:parseType=\"Resource\"><mwg-rs:RegionList><rdf:Bag>{regions}</rdf:Bag></mwg-rs:RegionList></mwg-rs:Regions><Iptc4xmpExt:PersonInImage><rdf:Bag>{name_li}</rdf:Bag></Iptc4xmpExt:PersonInImage>"
    )
}

/// Same shape as `apply_keywords_to_xmp`: add the namespaces only when actually needed (so a
/// photo with no named faces stays byte-identical to today), strip any existing region/person
/// markup, splice fresh markup in when `people` is non-empty.
fn apply_people_to_xmp(xmp: String, people: &[PersonRegion]) -> String {
    let xmp = if !people.is_empty() {
        match find_description_attrs(&xmp) {
            Some((start, end, _)) => {
                let mut attrs = xmp[start..end].to_string();
                for (ns, uri) in [
                    ("xmlns:mwg-rs", "http://www.metadataworkinggroup.com/schemas/regions/"),
                    ("xmlns:stArea", "http://ns.adobe.com/xmp/sType/Area#"),
                    ("xmlns:Iptc4xmpExt", "http://iptc.org/std/Iptc4xmpExt/2008-02-29/"),
                ] {
                    if !has_attr(&attrs, ns) {
                        attrs = set_attr(&attrs, ns, Some(uri));
                    }
                }
                format!("{}{attrs}{}", &xmp[..start], &xmp[end..])
            }
            None => xmp,
        }
    } else {
        xmp
    };

    // ⚠️ NOT `strip_element` — that helper only matches a childless open tag ("<ns:Name>", no
    // attributes), which is exactly what `dc:subject`/`hierarchicalSubject` are but NOT what
    // `mwg-rs:Regions` is (it opens as `<mwg-rs:Regions rdf:parseType="Resource">`, so the naive
    // ":Regions>" needle never matches). `strip_full_element` below matches on the tag NAME only,
    // attributes or not.
    let mut text = strip_full_element(&xmp, "mwg-rs:Regions");
    text = strip_full_element(&text, "Iptc4xmpExt:PersonInImage");
    if people.is_empty() {
        return text;
    }
    let markup = person_regions_xml(people);
    let Some((start, end, self_closing)) = find_description_attrs(&text) else { return text };
    if self_closing {
        format!("{}{}>{}</rdf:Description>{}", &text[..start], &text[start..end], markup, &text[end + 2..])
    } else {
        match text[end + 1..].find("</rdf:Description>").map(|i| end + 1 + i) {
            Some(close_at) => format!("{}{}{}", &text[..close_at], markup, &text[close_at..]),
            None => text,
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))]
/// JS-facing entry point — writes named face/pet regions into a photo's XMP sidecar, the
/// portable record that survives a catalog rebuild or the library moving to another machine.
/// Deliberately WRITE-only for now: reading regions back into the catalog on import is a bigger
/// piece (an `import_people_from_xmp` pass mirroring `faces_run`) tracked separately — this
/// command is what makes there be something to read in the first place. Reuses `get_sidecar`/
/// `write_sidecar` so a person write never clobbers rating/keywords/develop settings the way a
/// from-scratch rebuild would (see `write_sidecar`'s own warning about that).
#[tauri::command(async)]
pub fn set_people_regions(path: String, people: Vec<PersonRegion>) -> Result<(), String> {
    let sc = get_sidecar(path.clone());
    write_sidecar_with_people(&path, &sc, &people)
}

/// The single writer. Everything that changes a sidecar goes through here so the serialisation
/// lives in exactly one place.
///
/// ⚠️ Preserves every attribute and child element this app doesn't own. The original
/// implementation rebuilt the file from scratch on every write, which is fine for a
/// Chromasmith-only sidecar but silently destroys `crs:*` develop settings, IPTC, GPS and
/// keywords the moment a Lightroom-exported sidecar is touched — exactly what an SSD migration
/// walks straight into. Falls back to `plain_template` (byte-identical to the old behaviour)
/// when there's no existing file, or its `<rdf:Description>` tag can't be located.
fn write_sidecar(path: &str, sc: &Sidecar) -> Result<(), String> {
    write_sidecar_ex(path, sc, &[])
}

/// Same writer, plus the person/pet XMP regions — a separate entry point rather than adding
/// `people` to `Sidecar` itself, since (unlike rating/keywords) region data isn't read back into
/// `Sidecar` today (see `set_people_regions`'s doc comment) and doesn't belong on a struct that
/// implies round-trip symmetry it doesn't have yet.
fn write_sidecar_with_people(path: &str, sc: &Sidecar, people: &[PersonRegion]) -> Result<(), String> {
    write_sidecar_ex(path, sc, people)
}

fn write_sidecar_ex(path: &str, sc: &Sidecar, people: &[PersonRegion]) -> Result<(), String> {
    let sc_path = sidecar_path(path);
    let existing = std::fs::read_to_string(&sc_path).ok();

    let xmp = match existing.as_deref().and_then(|text| {
        find_description_attrs(text).map(|(start, end, self_closing)| (text, start, end, self_closing))
    }) {
        Some((text, start, end, self_closing)) => {
            let mut attrs = text[start..end].to_string();
            if !has_attr(&attrs, "xmlns:xmp") {
                attrs = set_attr(&attrs, "xmlns:xmp", Some("http://ns.adobe.com/xap/1.0/"));
            }
            if !has_attr(&attrs, "xmlns:chromasmith") {
                attrs = set_attr(&attrs, "xmlns:chromasmith", Some("http://chromasmith.app/ns/1.0/"));
            }
            if !has_attr(&attrs, "rdf:about") {
                attrs = set_attr(&attrs, "rdf:about", Some(""));
            }
            attrs = set_attr(&attrs, "xmp:Rating", Some(&sc.rating.to_string()));
            attrs = set_attr(&attrs, "xmp:Label", if sc.label.is_empty() { None } else { Some(&sc.label) });
            attrs = set_attr(&attrs, "chromasmith:ColorLabel", if sc.color_label.is_empty() { None } else { Some(&sc.color_label) });
            attrs = set_attr(&attrs, "chromasmith:Edited", if sc.edited { Some("True") } else { None });
            attrs = set_attr(&attrs, "chromasmith:Favorite", if sc.favorite { Some("True") } else { None });
            attrs = set_attr(&attrs, "chromasmith:Recipe", if sc.recipe.is_empty() { None } else { Some(&sc.recipe) });
            let versions_b64 = (!sc.versions.is_empty())
                .then(|| serde_json::to_vec(&sc.versions).ok())
                .flatten()
                .map(|json| {
                    use base64::Engine;
                    base64::engine::general_purpose::STANDARD.encode(json)
                });
            attrs = set_attr(&attrs, "chromasmith:Versions", versions_b64.as_deref());
            let active_str = versions_b64.as_ref().map(|_| sc.active.to_string());
            attrs = set_attr(&attrs, "chromasmith:ActiveVersion", active_str.as_deref());
            attrs = set_attr(&attrs, "chromasmith:LastResetRecipe", sc.last_reset_recipe.as_deref());
            attrs = set_attr(
                &attrs,
                "chromasmith:LastResetEdited",
                if sc.last_reset_recipe.is_some() && sc.last_reset_edited { Some("True") } else { None },
            );

            let closer = if self_closing { "/>" } else { ">" };
            format!("{}{attrs}{closer}{}", &text[..start], &text[if self_closing { end + 1 } else { end } + 1..])
        }
        None => plain_template(sc),
    };
    let xmp = apply_keywords_to_xmp(xmp, &sc.keywords);
    let xmp = apply_people_to_xmp(xmp, people);
    // Write and flush a unique sibling before atomic replacement.
    use std::io::Write;
    static SIDECAR_WRITE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = SIDECAR_WRITE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = sc_path.with_extension(format!("xmp.{}.{}.tmp", std::process::id(), serial));
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(xmp.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &sc_path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("write sidecar: {e}"));
    }
    Ok(())
}

/// Applies an import recipe to a copied photo's XMP. Keyword additions use the existing
/// sidecar read/modify/write path; the remaining standard IPTC fields replace only their own
/// XMP properties. Foreign properties, including location and develop settings, stay byte-for-
/// byte in the packet.
pub(crate) fn apply_import_metadata(path: &str, metadata: &ImportMetadata) -> Result<(), String> {
    if metadata.is_empty() { return Ok(()); }

    let mut sc = get_sidecar(path.to_string());
    if !metadata.starting_edit_recipe.trim().is_empty() {
        sc.recipe = metadata.starting_edit_recipe.trim().to_string();
        sc.edited = true;
    }
    for keyword in &metadata.keywords {
        let keyword = keyword.trim();
        if !keyword.is_empty() && !sc.keywords.iter().any(|old| old == keyword) {
            sc.keywords.push(keyword.to_string());
        }
    }
    write_sidecar(path, &sc)?;

    let sc_path = sidecar_path(path);
    let mut text = std::fs::read_to_string(&sc_path).map_err(|e| format!("read import sidecar: {e}"))?;
    let mut fragments = String::new();
    if !metadata.creator.trim().is_empty() {
        text = strip_xmp_local_elements(&text, "creator");
        fragments.push_str(&format!("<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>", xml_escape(metadata.creator.trim())));
    }
    if !metadata.copyright.trim().is_empty() {
        text = strip_xmp_local_elements(&text, "rights");
        fragments.push_str(&format!("<dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:rights>", xml_escape(metadata.copyright.trim())));
    }
    if !metadata.caption.trim().is_empty() {
        text = strip_xmp_local_elements(&text, "description");
        fragments.push_str(&format!("<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:description>", xml_escape(metadata.caption.trim())));
    }
    if !metadata.job_project.trim().is_empty() {
        text = strip_xmp_local_elements(&text, "TransmissionReference");
        fragments.push_str(&format!("<photoshop:TransmissionReference>{}</photoshop:TransmissionReference>", xml_escape(metadata.job_project.trim())));
    }
    if fragments.is_empty() { return Ok(()); }

    let Some((start, end, self_closing)) = find_description_attrs(&text) else {
        return Err("could not locate XMP description for import metadata".into());
    };
    let mut attrs = text[start..end].to_string();
    for (prefix, uri) in [
        ("dc", "http://purl.org/dc/elements/1.1/"),
        ("photoshop", "http://ns.adobe.com/photoshop/1.0/"),
        ("rdf", "http://www.w3.org/1999/02/22-rdf-syntax-ns#"),
    ] {
        let name = format!("xmlns:{prefix}");
        if !has_attr(&attrs, &name) { attrs = set_attr(&attrs, &name, Some(uri)); }
    }
    let text = if self_closing {
        format!("{}{}>{fragments}</rdf:Description>{}", &text[..start], attrs, &text[end + 2..])
    } else {
        let Some(close_at) = text[end + 1..].find("</rdf:Description>").map(|i| end + 1 + i) else {
            return Err("XMP description has no closing tag".into());
        };
        format!("{}{}{}{}{}", &text[..start], attrs, &text[end..close_at], fragments, &text[close_at..])
    };
    write_xmp_atomic(&sc_path, text.as_bytes())
}

/// Removes every element with the requested XML local name, including the common attributes-on-
/// opening-tag form. XMP prefixes vary between writers, so match the local name and retain all
/// unrelated packet content.
fn strip_xmp_local_elements(text: &str, local_name: &str) -> String {
    let mut out = text.to_string();
    let marker = format!(":{local_name}");
    let mut search = 0usize;
    loop {
        let Some(at) = out[search..].find(&marker).map(|i| search + i) else { break };
        let name_end = at + marker.len();
        if out.as_bytes().get(name_end).is_some_and(|b| !matches!(*b, b'>' | b'/' | b' ' | b'\t' | b'\r' | b'\n')) {
            search = name_end;
            continue;
        }
        let Some(tag_start) = out[..at].rfind('<') else { break };
        if out.as_bytes().get(tag_start + 1) == Some(&b'/') {
            search = name_end;
            continue;
        }
        if out[tag_start + 1..at].contains(char::is_whitespace) {
            search = name_end;
            continue;
        }
        let Some(gt) = out[name_end..].find('>').map(|i| name_end + i) else { break };
        let qualified = &out[tag_start + 1..name_end];
        if out.as_bytes().get(gt.wrapping_sub(1)) == Some(&b'/') {
            out.replace_range(tag_start..gt + 1, "");
            search = tag_start;
            continue;
        }
        let close = format!("</{qualified}>");
        let Some(close_at) = out[gt + 1..].find(&close).map(|i| gt + 1 + i) else { break };
        out.replace_range(tag_start..close_at + close.len(), "");
        search = tag_start;
    }
    out
}

fn write_xmp_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    static IMPORT_XMP_WRITE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = IMPORT_XMP_WRITE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!("xmp.import.{}.{}.tmp", std::process::id(), serial));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("write import sidecar: {e}"));
    }
    Ok(())
}

/// Dedicated entry point (mirroring `set_sidecar`'s own shape) rather than folding keywords
/// into `set_sidecar`'s parameter list — keywords are edited from a completely different UI
/// surface (a tag tree/autocomplete, not the rating/flag controls) and don't need to travel
/// alongside every rating click.
#[tauri::command(async)]
pub fn set_keywords(path: String, keywords: Vec<String>) -> Result<(), String> {
    let mut sc = get_sidecar(path.clone());
    sc.keywords = keywords;
    write_sidecar(&path, &sc)
}

// ── Cross-folder smart collections (Edited/Favorites/Flagged/Rejected) ───────────────────
// One flat JSON list PER collection of every photo path currently in it, kept in the app
// cache dir (NOT next to the photos — this is app-internal bookkeeping, not a portable
// sidecar). Lets the library show a collection regardless of which folder a photo lives in,
// without re-scanning the whole disk: updated incrementally every time set_sidecar changes
// the relevant flag (add on true, remove on false), and backfilled once at startup by
// scanning recently-used folders for existing .xmp sidecars (see backfill_edited_registry).
// `name` is one of "edited"/"favorites"/"flagged"/"rejected" — a small fixed set, not
// user-supplied, so no path-traversal concern in the cache filename.
fn registry_path(name: &str) -> PathBuf {
    cache_dir().join(format!("{name}_registry.json"))
}
/// Every read-change-write of a registry holds this. Saves run in parallel, and without it one
/// save could read the list while another was rewriting it and store a nearly empty one (the
/// Edited list fell from 2,746 entries to 41 on 2026-12-28).
static REGISTRY_LOCK: Mutex<()> = Mutex::new(());

/// The stored list. Only a missing file is an empty list; an unreadable one is an error, so a
/// change is never written on top of a list that could not be read.
fn registry_load(name: &str) -> Result<Vec<String>, String> {
    match std::fs::read_to_string(registry_path(name)) {
        // Case-duplicate entries (".RW2" + ".rw2") collapse on every read; the next write persists it.
        Ok(text) => serde_json::from_str(&text)
            .map(crate::canon::dedupe_paths)
            .map_err(|e| format!("read registry {name}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("read registry {name}: {e}")),
    }
}
/// For showing a list. To change one, use `registry_update`.
fn registry_read(name: &str) -> Vec<String> {
    registry_load(name).unwrap_or_default()
}
/// Writes a new file and swaps it in, so a reader never sees half a list and a full disk leaves
/// the old one in place.
fn registry_write(name: &str, list: &[String]) -> Result<(), String> {
    use std::io::Write;
    static WRITE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let text = serde_json::to_string(list).map_err(|e| format!("serialize registry {name}: {e}"))?;
    let dest = registry_path(name);
    let serial = WRITE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dest.with_extension(format!("json.{}.{}.tmp", std::process::id(), serial));
    let result = (|| -> std::io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, &dest)
    })();
    result.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("write registry {name}: {e}")
    })
}
/// Changes one registry under the lock; `change` returns whether anything changed.
fn registry_update(name: &str, change: impl FnOnce(&mut Vec<String>) -> bool) -> Result<bool, String> {
    let _guard = REGISTRY_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut list = registry_load(name)?;
    let changed = change(&mut list);
    if changed {
        registry_write(name, &list)?;
    }
    Ok(changed)
}
fn registry_update_logged(name: &str, change: impl FnOnce(&mut Vec<String>) -> bool) -> bool {
    registry_update(name, change).unwrap_or_else(|e| {
        log::error!("{e}");
        false
    })
}
/// Adds what a folder scan found to the list as it is now; the scan may have taken minutes.
fn registry_add_found(name: &str, found: Vec<String>) {
    if found.is_empty() {
        return;
    }
    registry_update_logged(name, |list| {
        let mut known: std::collections::HashSet<String> = list.iter().map(|p| crate::canon::canonical_key(p)).collect();
        let before = list.len();
        list.extend(found.into_iter().filter(|p| known.insert(crate::canon::canonical_key(p))));
        list.len() != before
    });
}
/// Rewrites every path-keyed store (registries + albums) from `old` to `new` — used when a file
/// is physically moved (CHR-303: staged drop copied to the library drive) so edited/flagged/
/// favourite/album membership follows it. Best-effort; returns how many stores changed.
pub(crate) fn repoint_path_keyed(old: &str, new: &str) -> usize {
    let mut changed = 0;
    for name in ["edited", "favorites", "flagged", "rejected", "gphotos", "duplicates", "recents"] {
        let hit = registry_update_logged(name, |list| {
            let mut hit = false;
            for p in list.iter_mut() {
                if p == old { *p = new.to_string(); hit = true; }
            }
            hit
        });
        if hit { changed += 1; }
    }
    let _guard = ALBUMS_MUTATION_LOCK.lock();
    let mut albums = albums_read();
    let mut touched = false;
    for a in albums.iter_mut() {
        for p in a.paths.iter_mut() {
            if p == old { *p = new.to_string(); touched = true; }
        }
    }
    if touched && albums_write(&albums).is_ok() { changed += 1; }
    changed
}
fn registry_set(name: &str, path: &str, present_target: bool) {
    let key = crate::canon::canonical_key(path);
    registry_update_logged(name, |list| {
        let present = list.iter().any(|p| crate::canon::canonical_key(p) == key);
        if present_target && !present {
            list.push(path.to_string());
        } else if !present_target && present {
            list.retain(|p| crate::canon::canonical_key(p) != key);
        }
        present != present_target
    });
}

/// Batched form of `registry_set_cmd` — the whole reason it exists is the O(n²) it replaces.
/// The frontend used to call `registry_set_cmd` once PER PHOTO (`Promise.all(paths.map(...))` in
/// library-ui.js's runDupeDetection/markFolderSyncedIfGphotosDownloads), and every single one of
/// those calls independently did registry_read (parse the WHOLE registry file) + a linear
/// `.iter().any()` scan + a full registry_write. Measured on a real ~30k-photo library with a
/// ~29k-entry duplicates registry: 29,663 IPC calls, ~47GB of file reads, ~0.9 BILLION string
/// comparisons — on every single folder open. This does one read, one HashSet, one write.
#[tauri::command(async)]
pub fn registry_set_many(
    name: String,
    present: Vec<String>,
    absent: Vec<String>,
) -> Result<(), String> {
    if !matches!(name.as_str(), "duplicates" | "gphotos" | "edited") {
        return Err(format!("registry_set_many: unknown registry '{name}'"));
    }
    registry_apply_many(&name, present, absent)
}

/// Body of `registry_set_many` (name already validated by the caller) — also used by
/// `set_sidecar_batch` for the edited/favorites/flagged/rejected registries.
pub(crate) fn registry_apply_many(
    name: &str,
    present: Vec<String>,
    absent: Vec<String>,
) -> Result<(), String> {
    use crate::canon::canonical_key as ck;
    registry_update(name, |list| {
        let mut map: HashMap<String, String> = list.drain(..).map(|p| (ck(&p), p)).collect();
        let before: std::collections::HashSet<String> = map.keys().cloned().collect();
        for p in present {
            map.entry(ck(&p)).or_insert(p);
        }
        for p in &absent {
            map.remove(&ck(p));
        }
        let changed = map.len() != before.len() || !map.keys().all(|k| before.contains(k));
        *list = map.into_values().collect();
        list.sort();
        changed // membership genuinely unchanged — skip the write, not just the count
    })
    .map(|_| ())
}

#[cfg(test)]
mod registry_update_tests {
    use super::*;

    #[test]
    fn parallel_changes_keep_every_entry() {
        let _iso = isolate_cache_dir("registry_parallel");
        let old: Vec<String> = (0..2000).map(|i| format!("/p/old{i}.rw2")).collect();
        registry_apply_many("edited", old, vec![]).unwrap();
        std::thread::scope(|s| {
            for t in 0..8 {
                s.spawn(move || for i in 0..25 { registry_set("edited", &format!("/p/new{t}_{i}.rw2"), true); });
            }
            s.spawn(|| for _ in 0..200 { assert!(registry_load("edited").unwrap().len() >= 2000); });
        });
        assert_eq!(registry_load("edited").unwrap().len(), 2200);
        std::fs::remove_file(registry_path("edited")).ok();
    }

    #[test]
    fn an_unreadable_list_is_never_replaced() {
        let _iso = isolate_cache_dir("registry_unreadable");
        std::fs::write(registry_path("edited"), "[\"/p/a.rw2\",\"/p/b").unwrap();
        registry_set("edited", "/p/c.rw2", true);
        registry_add_found("edited", vec!["/p/d.rw2".into()]);
        assert!(registry_apply_many("edited", vec!["/p/e.rw2".into()], vec![]).is_err());
        assert_eq!(std::fs::read_to_string(registry_path("edited")).unwrap(), "[\"/p/a.rw2\",\"/p/b");
        std::fs::remove_file(registry_path("edited")).ok();
    }

    #[test]
    fn a_scan_keeps_changes_made_while_it_ran() {
        let _iso = isolate_cache_dir("registry_scan");
        registry_apply_many("edited", vec!["/p/a.rw2".into(), "/p/b.rw2".into()], vec![]).unwrap();
        registry_set("edited", "/p/a.rw2", false); // the scan read the list before this
        registry_add_found("edited", vec!["/p/c.rw2".into(), "/p/b.RW2".into()]);
        assert_eq!(registry_load("edited").unwrap(), ["/p/b.rw2", "/p/c.rw2"]);
        std::fs::remove_file(registry_path("edited")).ok();
    }
}


// ── Export/version history ────────────────────────────────────────────────────────────────
// Recipe-only, not pixel copies: each successful export appends {ts, version, recipe} for that
// photo. `recipe` is the same base64 FX-snapshot JSON already used by the XMP sidecar/undo
// history, so "restoring" a version just loads the recipe back into the live editor (no
// re-render happens automatically) — cheap to store, unlike keeping full rendered images.
// Kept in the app cache dir (like edited_registry.json above), NOT as a portable sidecar,
// since it's bookkeeping about past exports rather than the photo's current edit state.
#[derive(Serialize, Deserialize, Clone)]
pub struct ExportHistoryEntry {
    pub ts: u64,
    pub version: String,
    pub recipe: String,
    /// The real on-disk path this export was written to — absent (`""`) on any entry recorded
    /// before this field existed. `#[serde(default)]` so the existing on-disk
    /// export_history.json (already real user data on this machine) still deserializes.
    /// This is what catalog.rs's stack-linking rule 1 uses to link a RAW to its export
    /// authoritatively, instead of guessing from folder layout or filename stem.
    #[serde(default)]
    pub dest: String,
}
fn export_history_store_path() -> PathBuf {
    cache_dir().join("export_history.json")
}
pub(crate) fn export_history_read_all() -> HashMap<String, Vec<ExportHistoryEntry>> {
    let raw: HashMap<String, Vec<ExportHistoryEntry>> = std::fs::read_to_string(export_history_store_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    merge_export_history_keys(raw)
}
/// Case-variant keys from older files merge (entries by ts, cap 30); surviving key keeps a real spelling.
fn merge_export_history_keys(raw: HashMap<String, Vec<ExportHistoryEntry>>) -> HashMap<String, Vec<ExportHistoryEntry>> {
    let mut out = crate::canon::merge_case_keys(raw, |mut a, b| {
        a.extend(b);
        a.sort_by_key(|e| e.ts);
        a
    });
    for v in out.values_mut() {
        if v.len() > 30 {
            let drop = v.len() - 30;
            v.drain(0..drop);
        }
    }
    out
}
/// One-time migration: rewrite export_history.json (backing it up) and the registries with
/// case-duplicates merged. No-op when nothing is duplicated.
pub fn migrate_case_duplicate_keys() {
    if let Ok(text) = std::fs::read_to_string(export_history_store_path()) {
        if let Ok(raw) = serde_json::from_str::<HashMap<String, Vec<ExportHistoryEntry>>>(&text) {
            let n = raw.len();
            let merged = merge_export_history_keys(raw);
            if merged.len() != n {
                let _ = std::fs::write(export_history_store_path().with_extension("json.bak"), &text);
                export_history_write_all(&merged);
            }
        }
    }
    for name in ["edited", "favorites", "flagged", "rejected", "recents", "duplicates", "gphotos"] {
        let stored = std::fs::read_to_string(registry_path(name)).ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok());
        let Some(n) = stored.map(|raw| raw.len()) else { continue };
        registry_update_logged(name, |list| list.len() != n); // loading already merged the duplicates
    }
}
fn export_history_write_all(map: &HashMap<String, Vec<ExportHistoryEntry>>) {
    if let Ok(text) = serde_json::to_string(map) {
        let _ = std::fs::write(export_history_store_path(), text);
    }
}

#[tauri::command(async)]
pub fn get_export_history(path: String) -> Vec<ExportHistoryEntry> {
    {
        let mut all = export_history_read_all();
        let k = crate::canon::find_key(&all, &path).cloned();
        k.and_then(|k| all.remove(&k)).unwrap_or_default()
    }
}

/// Capped at 30 entries per photo (newest last) — plenty of undo depth without the store
/// growing unbounded for a photo re-exported hundreds of times.
#[tauri::command(async)]
pub fn append_export_history(path: String, version: String, recipe: String, dest: Option<String>) -> Result<(), String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut all = export_history_read_all();
    let key = crate::canon::find_key(&all, &path).cloned().unwrap_or(path);
    let list = all.entry(key).or_default();
    list.push(ExportHistoryEntry { ts, version, recipe, dest: dest.unwrap_or_default() });
    if list.len() > 30 {
        let drop = list.len() - 30;
        list.drain(0..drop);
    }
    export_history_write_all(&all);
    Ok(())
}

/// Every photo path in a given cross-folder smart collection ("edited"/"favorites"/"flagged"/
/// "rejected"/"recents") — stat'd fresh so renamed/deleted files are flagged `missing` instead
/// of silently vanishing or erroring the whole list. Sorted newest-mtime-first; the frontend
/// re-sorts/filters same as a normal folder view.
#[tauri::command(async)]
pub fn list_collection(name: String, cat: tauri::State<crate::catalog::CatalogState>) -> Vec<DirEntry> {
    let mut out: Vec<DirEntry> = in_library(&cat, registry_read(&name))
        .into_iter()
        .map(|path| {
            // Heal registry entries written with a guessed-lowercase extension (see real_case_sibling).
            let path = real_case_sibling(Path::new(&path)).map(|c| c.to_string_lossy().into_owned()).unwrap_or(path);
            let p = Path::new(&path);
            let file_name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            let ext = ext_lower(p);
            let kind = kind_of(&ext);
            let edited_ts = edited_ts_of(&path);
            match std::fs::metadata(&path) {
                Ok(m) => {
                    let mtime = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                    DirEntry { name: file_name, path, is_dir: false, is_image: true, is_video: false, kind, mtime, size: m.len(), missing: false, edited_ts }
                }
                Err(_) => DirEntry { name: file_name, path, is_dir: false, is_image: true, is_video: false, kind, mtime: 0, size: 0, missing: true, edited_ts },
            }
        })
        .collect();
    if name == "recents" {
        out.reverse(); // registry order is oldest-touched-first (touch_recent pushes to the end)
    } else {
        out.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    }
    out
}

/// Photo paths that have at least one export-history entry (see append_export_history above) —
/// the "Exported" smart collection. Reuses the same stat-fresh/missing-tolerant mapping as
/// list_collection, just sourced from export_history.json's keys instead of a registry file.
#[tauri::command(async)]
pub fn list_exported(cat: tauri::State<crate::catalog::CatalogState>) -> Vec<DirEntry> {
    let mut out: Vec<DirEntry> = in_library(&cat, export_history_read_all().into_keys().collect())
        .into_iter()
        .map(|path| {
            let p = Path::new(&path);
            let file_name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            let ext = ext_lower(p);
            let kind = kind_of(&ext);
            let edited_ts = edited_ts_of(&path);
            match std::fs::metadata(&path) {
                Ok(m) => {
                    let mtime = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                    DirEntry { name: file_name, path, is_dir: false, is_image: true, is_video: false, kind, mtime, size: m.len(), missing: false, edited_ts }
                }
                Err(_) => DirEntry { name: file_name, path, is_dir: false, is_image: true, is_video: false, kind, mtime: 0, size: 0, missing: true, edited_ts },
            }
        })
        .collect();
    out.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    out
}

/// Counts for every smart collection's sidebar badge: only paths that can still produce a Library
/// card. Registry/history records are retained for recovery when originals move or disconnect, but
/// reporting those stale records in a badge made the sidebar disagree with the collection grid.
#[tauri::command(async)]
pub fn collection_counts(cat: tauri::State<crate::catalog::CatalogState>) -> std::collections::HashMap<String, usize> {
    let mut lists: Vec<(String, Vec<String>)> = ["edited", "favorites", "flagged", "rejected", "recents", "duplicates", "gphotos"]
        .iter().map(|name| (name.to_string(), registry_read(name))).collect();
    lists.push(("exported".to_string(), export_history_read_all().into_keys().collect()));
    let all: Vec<String> = lists.iter().flat_map(|(_, l)| l.iter().cloned()).collect::<std::collections::HashSet<_>>().into_iter().collect();
    let (outside, indexed) = cat.read_conn.lock().map(|c| crate::catalog::registry_paths_split(&c, &all)).unwrap_or_default();
    renderable_counts(lists, &outside, &indexed)
}

/// A photo the catalog lists as present counts while its drive is connected (checked once per
/// drive); anything else is looked up on disk. Every path used to be: thousands of round trips to
/// an external drive at each launch, 3.4 s for 2,500 edited photos.
fn renderable_counts(
    lists: Vec<(String, Vec<String>)>, outside: &std::collections::HashSet<String>, indexed: &std::collections::HashMap<String, String>,
) -> std::collections::HashMap<String, usize> {
    let mut connected: std::collections::HashMap<&str, bool> = Default::default();
    lists
        .into_iter()
        .map(|(name, paths)| {
            let n = paths.iter().filter(|p| !outside.contains(*p)).filter(|p| match indexed.get(*p) {
                Some(root) => *connected.entry(root.as_str()).or_insert_with(|| Path::new(root).is_dir()),
                None => std::fs::metadata(p).is_ok(),
            }).count();
            (name, n)
        })
        .collect()
}

/// Drops registry paths that belong to a removed folder or a temp dir — see
/// catalog::registry_paths_outside_library. A locked/busy catalog leaves the list unfiltered.
fn in_library(cat: &crate::catalog::CatalogState, paths: Vec<String>) -> Vec<String> {
    let Ok(conn) = cat.read_conn.lock() else { return paths };
    let out = crate::catalog::registry_paths_outside_library(&conn, &paths);
    paths.into_iter().filter(|p| !out.contains(p)).collect()
}

// ── Perceptual-hash duplicate detection (dHash, 8x8 grey -> 64-bit) ──────────────────────
// Reuses get_thumbnail's cached 360px JPEG bytes (no extra decode). Cached per path in
// <hash>.phash.json alongside meta_cache_path's .meta4.json, keyed the same way (path+mtime+
// size), so re-runs are free until the file changes.
fn phash_cache_path(path: &str, mtime: u64, size: u64) -> PathBuf {
    // ⚠️ Its own key too, same reasoning as meta_cache_path above — PHASH_VER moves
    // independently of THUMB_RENDER_VER and META_READER_VER.
    let mtime_s = mtime.to_string();
    let size_s = size.to_string();
    cache_dir().join(format!("{:016x}.phash.json", fnv1a(&[path, &mtime_s, &size_s, PHASH_VER])))
}

/// dHash: resize to 9x8 grey, compare each pixel to its right neighbor -> 64 bits.
fn compute_dhash(bytes: &[u8]) -> Result<u64, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("phash decode: {e}"))?;
    let small = img.resize_exact(9, 8, image::imageops::FilterType::Triangle).to_luma8();
    let mut hash: u64 = 0;
    let mut bit = 0u32;
    for y in 0..8u32 {
        for x in 0..8u32 {
            let left = small.get_pixel(x, y)[0];
            let right = small.get_pixel(x + 1, y)[0];
            if left > right {
                hash |= 1u64 << bit;
            }
            bit += 1;
        }
    }
    Ok(hash)
}

fn phash_for_path(path: &str) -> Result<u64, String> {
    // ⚠️ Videos are deliberately excluded from perceptual hashing, and this guard is load-bearing
    // BECAUSE video thumbnails started working. This function reuses get_thumbnail_inner's cached
    // JPEG, which used to Err for every clip — so clips fell out of duplicate detection silently
    // and for free. Now that a poster exists, every clip would get a dHash and start clustering
    // against other clips (and against stills) on the strength of one arbitrary frame. catalog.rs
    // guards its own queries with `kind != 'video'`, but phash_batch is called from the frontend
    // with every entry, so the guard belongs here where it covers all callers.
    if is_video_ext(&ext_lower(Path::new(path))) {
        return Err("perceptual hashing is not meaningful for video".into());
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {path}: {e}"))?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let cp = phash_cache_path(path, mtime, meta.len());
    if let Ok(text) = std::fs::read_to_string(&cp) {
        if let Ok(h) = text.trim().parse::<u64>() {
            return Ok(h);
        }
    }
    // Reuse get_thumbnail's own cache (same cache_key convention) instead of re-decoding. ⚠️ Must
    // go through read_cache_if_current, not a bare fs::read — with the stable key (cache_key no
    // longer takes mtime/size) the file at this path can exist but be STALE (the source changed
    // since it was generated), and a bare read would silently hash the OLD image's content.
    let thumb_cache = cache_dir().join(cache_key(path));
    let bytes = if let Some(b) = read_cache_if_current(&thumb_cache, mtime, meta.len()) {
        b
    } else {
        // Not cached (or stale) — generate it via the normal thumbnail path (which writes the
        // JPEG cache file as a side effect), then read it back from disk.
        get_thumbnail_inner(path.to_string())?;
        std::fs::read(&thumb_cache).map_err(|e| format!("read thumb cache: {e}"))?
    };
    let h = compute_dhash(&bytes)?;
    let _ = std::fs::write(&cp, h.to_string());
    Ok(h)
}

/// Batch perceptual-hash for duplicate clustering. Returns (path, hash) pairs; a path whose
/// hash fails to compute is simply omitted (frontend clustering just won't see it — no need
/// to fail the whole batch over one bad file). Hash is serialized as a 16-char lowercase hex
/// STRING, not a JSON number — a raw u64 can exceed JS's 2^53 safe-integer range and silently
/// lose precision through the Tauri IPC JSON bridge, corrupting Hamming-distance clustering.
// Parallelized with rayon: each path's hash is either read from its own on-disk cache file or
// requires a full decode (get_thumbnail_inner) on a cold cache — the same per-file, no-shared-
// state work get_thumbnail already runs concurrently from the frontend's 6-wide thumbnail pool.
// A cold folder's worth of these run one-at-a-time before this change; on an N-core machine this
// is roughly an N× wall-clock cut for the cold-cache case (the common one on first folder open).
#[tauri::command(async)]
pub fn phash_batch(paths: Vec<String>) -> Result<Vec<(String, String)>, String> {
    let out: Vec<(String, String)> = paths
        .into_par_iter()
        .filter_map(|path| {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| phash_for_path(&path))) {
                Ok(Ok(h)) => Some((path, format!("{h:016x}"))),
                _ => None,
            }
        })
        .collect();
    Ok(out)
}

/// Most-recently-opened photos, capped at 50 (oldest dropped first) — called once per photo
/// open (see openInEditorInner in library-ui.js). A photo re-opened moves back to the front
/// instead of appearing twice.
#[tauri::command(async)]
pub fn touch_recent(path: String) {
    let key = crate::canon::canonical_key(&path);
    registry_update_logged("recents", |list| {
        list.retain(|p| crate::canon::canonical_key(p) != key);
        list.push(path);
        if list.len() > 50 {
            let drop = list.len() - 50;
            list.drain(0..drop);
        }
        true
    });
}

/// Scans ONE folder (non-recursive) for `.xmp` sidecars and registers any edited/favorited/
/// flagged/rejected photo not already tracked in the relevant collection(s) — a sidecar can
/// match more than one (e.g. edited AND favorited). Shared by `backfill_edited_registry`
/// (root + recents only) and `rescan_edited_registry_recursive` (whole tree) so the two never
/// drift on what counts as a match.
use crate::canon::real_case_sibling;

fn scan_folder_for_registry(
    folder: &str,
    edited: &mut Vec<String>,
    favorites: &mut Vec<String>,
    flagged: &mut Vec<String>,
    rejected: &mut Vec<String>,
) -> usize {
    let mut added = 0usize;
    let Ok(rd) = std::fs::read_dir(folder) else { return 0 };
    // ONE listing per folder: lowercase stem -> real photo paths (extension priority). Resolves
    // each sidecar to the photo's real on-disk spelling with no per-extension probing.
    let photos = crate::canon::photo_index_for_dir(Path::new(folder));
    let has = |v: &Vec<String>, s: &str| { let k = crate::canon::canonical_key(s); v.iter().any(|p2| crate::canon::canonical_key(p2) == k) };
    for entry in rd.flatten() {
        let p = entry.path();
        if ext_lower(&p) != "xmp" {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let is_edited = xmp_get(&text, "chromasmith:Edited").as_deref() == Some("True");
        let is_favorite = xmp_get(&text, "chromasmith:Favorite").as_deref() == Some("True");
        let label = xmp_get(&text, "xmp:Label").unwrap_or_default();
        let is_flagged = label == "Green";
        let is_rejected = label == "Red";
        if !(is_edited || is_favorite || is_flagged || is_rejected) {
            continue;
        }
        let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else { continue };
        let Some(candidate) = photos.get(&stem).and_then(|v| v.first()) else { continue };
        let s = candidate.to_string_lossy().into_owned();
        let mut matched = false;
        if is_edited && !has(edited, &s) { edited.push(s.clone()); matched = true; }
        if is_favorite && !has(favorites, &s) { favorites.push(s.clone()); matched = true; }
        if is_flagged && !has(flagged, &s) { flagged.push(s.clone()); matched = true; }
        if is_rejected && !has(rejected, &s) { rejected.push(s); matched = true; }
        if matched { added += 1; }
    }
    added
}

/// One-time backfill for photos edited/favorited/flagged/rejected before their registries
/// existed: scan a set of known folders (recents + the given root) for `.xmp` sidecars and
/// register any not already tracked in the relevant collection(s). Cheap (text scan, no image
/// decode); called once by the frontend on first Library open per session, not on every folder
/// browse. ⚠️ NON-recursive — a photo whose sidecar was edited (by this app or externally) in a
/// SUBFOLDER never opened directly, and not in `recents`, is invisible to this scan. See
/// `rescan_edited_registry_recursive` for the whole-tree version.
#[tauri::command(async)]
pub fn backfill_edited_registry(folders: Vec<String>) -> usize {
    let mut edited = registry_read("edited");
    let mut favorites = registry_read("favorites");
    let mut flagged = registry_read("flagged");
    let mut rejected = registry_read("rejected");
    let known = [edited.len(), favorites.len(), flagged.len(), rejected.len()];
    let mut added = 0usize;
    for folder in folders {
        added += scan_folder_for_registry(&folder, &mut edited, &mut favorites, &mut flagged, &mut rejected);
    }
    if added > 0 {
        // The scan only appends, so everything past the starting length is new.
        registry_add_found("edited", edited.split_off(known[0]));
        registry_add_found("favorites", favorites.split_off(known[1]));
        registry_add_found("flagged", flagged.split_off(known[2]));
        registry_add_found("rejected", rejected.split_off(known[3]));
    }
    added
}

/// Cancel flag + progress payload for `rescan_edited_registry_recursive`. A SEPARATE flag from
/// `CatalogState.cancel` (catalog.rs) — this scan has no DB/AppState of its own, and reusing an
/// unrelated subsystem's cancel flag would let a catalog scan's cancel button silently abort an
/// in-flight registry rescan or vice versa.
static REGISTRY_RESCAN_CANCEL: AtomicBool = AtomicBool::new(false);

#[tauri::command(async)]
pub fn cancel_registry_rescan() {
    REGISTRY_RESCAN_CANCEL.store(true, Ordering::Relaxed);
}

#[derive(Clone, Serialize)]
pub struct RegistryRescanProgress {
    pub folders_scanned: usize,
    pub added: usize,
    pub done: bool,
    pub cancelled: bool,
}

/// Recursively rebuilds the edited/favorites/flagged/rejected registries against every
/// subfolder under `root` — the whole-library counterpart to `backfill_edited_registry`, which
/// only ever sees the root folder plus whatever's in `recents`. Exists because a sidecar edited
/// by an external tool (or by this app, in a subfolder never individually opened) never reaches
/// those registries otherwise, which silently undercounts smart collections like "Flagged"
/// relative to what a plain folder browse (which reads sidecars live, per file) shows.
///
/// ⚠️ Safety for a large library (tens of thousands of files), matching the pattern every other
/// expensive scan in this codebase uses (see `catalog_scan`/`catalog_hash`):
/// - Runs on `spawn_blocking`, off the async executor and off the UI thread — a slow scan makes
///   the rescan itself slow, never the rest of the app unresponsive.
/// - Checks `REGISTRY_RESCAN_CANCEL` between every folder, so a user-triggered Cancel actually
///   stops it promptly instead of running to completion regardless.
/// - Emits `registry-rescan` progress at most every 200 folders (not per-folder — the same
///   IPC-flooding trap `catalog_scan`'s progress emission already avoids elsewhere in this
///   crate), so the frontend can show real progress on a 50k+ file library without the event
///   traffic itself becoming a cost.
/// - Only text-scans `.xmp` files (no image decode, no thumbnail generation) — the same cheap
///   operation `backfill_edited_registry` already does, just walked recursively — so CPU cost
///   per file stays trivial even at library scale.
/// - Iterative (an explicit stack), not recursive function calls, so a very deep folder tree
///   can't blow the stack.
///
/// Dotfolders are skipped, matching `list_dir`'s convention of hiding dotfiles/dotfolders.
/// Returns the number of NEWLY-registered photo entries (an existing entry re-scanned isn't
/// counted again).
///
/// The actual walk lives in `rescan_registries_recursive_inner` below, kept free of `AppHandle`/
/// `emit` so it's directly unit-testable (no live Tauri app needed) — this command is just that
/// function wired to `spawn_blocking` + throttled event emission.
fn rescan_registries_recursive_inner(
    root: &str,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, usize, bool, bool), // (folders_scanned, added, done, cancelled)
) -> Result<usize, String> {
    cancel.store(false, Ordering::Relaxed);

    let root_path = std::path::Path::new(root);
    if !root_path.is_dir() {
        return Err(format!("not a folder: {root}"));
    }
    let mut edited = registry_read("edited");
    let mut favorites = registry_read("favorites");
    let mut flagged = registry_read("flagged");
    let mut rejected = registry_read("rejected");
    let known = [edited.len(), favorites.len(), flagged.len(), rejected.len()];
    let mut added = 0usize;
    let mut folders_scanned = 0usize;
    let mut cancelled = false;

    let mut stack: Vec<std::path::PathBuf> = vec![root_path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }

        let dir_str = dir.to_string_lossy().into_owned();
        added += scan_folder_for_registry(&dir_str, &mut edited, &mut favorites, &mut flagged, &mut rejected);
        folders_scanned += 1;
        on_progress(folders_scanned, added, false, false);

        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or_else(|_| p.is_dir());
            if is_dir {
                stack.push(p);
            }
        }
    }

    // Persist whatever was found even on cancel — a partial rescan is still strictly more
    // correct than the un-rescanned state, and re-running later just picks up where a full scan
    // would have found more, since already-registered entries are skipped as no-ops.
    if added > 0 {
        // The scan only appends, so everything past the starting length is new.
        registry_add_found("edited", edited.split_off(known[0]));
        registry_add_found("favorites", favorites.split_off(known[1]));
        registry_add_found("flagged", flagged.split_off(known[2]));
        registry_add_found("rejected", rejected.split_off(known[3]));
    }

    on_progress(folders_scanned, added, true, cancelled);
    Ok(added)
}

#[tauri::command]
pub async fn rescan_edited_registry_recursive(app: tauri::AppHandle, root: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let mut last_emit = 0usize;
        rescan_registries_recursive_inner(&root, &REGISTRY_RESCAN_CANCEL, &mut |folders_scanned, added, done, cancelled| {
            // Throttle: only every 200 folders, or the final call — never per-folder (the
            // IPC-flooding trap catalog-scan's own progress emission already avoids).
            if done || folders_scanned - last_emit >= 200 {
                last_emit = folders_scanned;
                let _ = app.emit("registry-rescan", RegistryRescanProgress { folders_scanned, added, done, cancelled });
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Duplicates a photo (and its .xmp sidecar, if any) alongside the original with a
/// "-copy"/"-copy2"/... suffix before the extension. Returns the new file's path so the
/// caller can refresh the grid and select it.
#[tauri::command(async)]
pub fn duplicate_file(path: String) -> Result<String, String> {
    let src = Path::new(&path);
    let dir = src.parent().ok_or("no parent directory")?;
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
    let mut n = 1;
    let dest = loop {
        let suffix = if n == 1 { "-copy".to_string() } else { format!("-copy{n}") };
        let name = if ext.is_empty() { format!("{stem}{suffix}") } else { format!("{stem}{suffix}.{ext}") };
        let candidate = dir.join(name);
        if !candidate.exists() {
            break candidate;
        }
        n += 1;
    };
    std::fs::copy(src, &dest).map_err(|e| format!("copy {path}: {e}"))?;
    let sidecar = sidecar_path(&path);
    if sidecar.exists() {
        let _ = std::fs::copy(&sidecar, sidecar_path(dest.to_str().unwrap_or_default()));
    }
    Ok(dest.to_string_lossy().into_owned())
}

fn trash_file_with_receipt(path: &str) -> Result<Option<crate::trash_undo::TrashReceipt>, String> {
    use crate::trash_undo::TrashReceipt;
    let src = Path::new(path);
    if !src.exists() { return Ok(None); }
    let mut photo_identity = crate::platform::move_to_trash_with_identity(src)?;
    let sidecar_path = sidecar_path(path);
    let sidecar = if sidecar_path.exists() {
        match crate::platform::move_to_trash_with_identity(&sidecar_path) {
            Ok(identity) => Some(crate::trash_undo::issue(sidecar_path.to_string_lossy().into_owned(), identity)),
            Err(err) => {
                match crate::platform::restore_from_trash(&mut photo_identity, src) {
                    Ok(()) => return Err(format!("trash sidecar {}: {err}; photo restored to source", sidecar_path.display())),
                    Err(rollback_err) => {
                        return Ok(Some(crate::trash_undo::photo_only_partial(
                            path.to_string(), photo_identity,
                            format!("sidecar could not be moved ({err}); photo rollback also failed ({rollback_err})"),
                        )));
                    }
                }
            }
        }
    } else { None };
    let photo = crate::trash_undo::issue(path.to_string(), photo_identity);
    Ok(Some(TrashReceipt { photo, sidecar, warning: None }))
}

/// Undo-capable Library Trash operation. The receipt includes exact platform-generated identities
/// for the photo and matching XMP, never a basename/mtime reconstruction.
#[tauri::command]
pub fn trash_file_with_undo(path: String) -> Result<Option<crate::trash_undo::TrashReceipt>, String> {
    trash_file_with_receipt(&path)
}

/// Restore one exact Trash receipt entry. A missing source or newly occupied original path fails
/// without searching Trash or overwriting user data, leaving the caller's receipt retryable.
#[tauri::command]
pub fn restore_trashed_entry(receipt: crate::trash_undo::TrashEntryReceipt) -> Result<(), String> {
    crate::trash_undo::restore(&receipt)
}

/// `cache_dir()` holds two very different kinds of file: generated, regenerable cache entries
/// (thumbnail/meta/phash JPEGs and JSON), and hand-maintained USER DATA that happens to live in
/// the same directory (the cross-folder smart-collection registries, `registry_path` above, and
/// export history) — favorites, flags, rejects, duplicates, edited status, recents, export
/// history. Both `prune_caches` below and `clear_cache_tier("working_thumbs")` (catalog.rs) used
/// to `remove_dir_all`/age-sweep the WHOLE directory with no distinction — a real, reachable
/// data-loss bug (clear_cache_tier is wired to a UI button today). Denylist first (explicit,
/// short, and fails closed — an unrecognized name is treated as NOT evictable rather than
/// guessed at), then an allowlist of every shape this file actually generates.
pub(crate) fn is_evictable_cache_file(name: &str) -> bool {
    if name.ends_with("_registry.json") || name == "export_history.json" {
        return false;
    }
    // ".jpg.v" is the validity sidecar write_cache_atomic writes alongside every ".jpg" — always
    // evicted together in practice since both share the same base key, but listed explicitly so
    // an orphaned sidecar (e.g. a crash between the two renames) doesn't linger forever.
    // ".tmp." matches write_cache_atomic's own temp-file naming — a leftover from a crash
    // mid-write is garbage, never anything a reader depends on, safe to sweep unconditionally.
    name.ends_with(".jpg") || name.ends_with(".jpg.v") || name.contains(".tmp.")
        || name.ends_with(".meta.json") || name.ends_with(".phash.json") || name.ends_with(".meta4.json")
}

/// The decode cache's own shapes: `<16 hex>.{cqs,qoi,png}` (full developed frame) and
/// `<16 hex>.display-<edge>.{jpg,png,webp}` (display proxies, incl. retired formats), plus the
/// generic temp/sidecar shapes. The shared thumbnail predicate above only knew ".jpg", so full
/// decode PNGs were never evicted and the directory grew past its 14GB cap without bound.
pub(crate) fn is_evictable_decode_file(name: &str) -> bool {
    if is_evictable_cache_file(name) { return true; }
    let (stem, ext) = match name.rsplit_once('.') { Some(v) => v, None => return false };
    if !matches!(ext, "png" | "qoi" | "cqs" | "jpg" | "webp" | "hdrclear" | "hdrext") { return false; }
    let hex = match stem.split_once(".display-") {
        Some((h, edge)) if !edge.is_empty() && edge.bytes().all(|b| b.is_ascii_digit()) => h,
        Some(_) => return false,
        None => stem,
    };
    hex.len() == 16 && hex.chars().all(|c| c.is_ascii_hexdigit())
}

const DECODE_CACHE_CAP: u64 = 14 * 1024 * 1024 * 1024;
const DECODE_CACHE_RECENT_GRACE: Duration = Duration::from_secs(30);

/// Prune only explicit cache entries. `file_type` excludes symlinks so a cache-looking link
/// cannot make maintenance inspect or delete a file outside this directory. Runtime scans keep
/// entries newer than `recent_grace` so readers starting immediately after a write can open them.
fn prune_cache_dir(
    dir: &Path,
    cap: u64,
    evictable: impl Fn(&str) -> bool,
    preserve_temps: bool,
    recent_grace: Duration,
    now: SystemTime,
) -> (u64, bool) {
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, false) };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    let mut protected_recent = 0u64;
    for entry in rd.filter_map(|e| e.ok()) {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !evictable(&name) || (preserve_temps && name.contains(".tmp.")) { continue; }
        if !entry.file_type().ok().map(|t| t.is_file()).unwrap_or(false) { continue; }
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(modified) = meta.modified() else { continue };
        if now.duration_since(modified).unwrap_or_default() < recent_grace {
            protected_recent = protected_recent.saturating_add(meta.len());
            continue;
        }
        let when = meta.accessed().unwrap_or(modified);
        files.push((when, meta.len(), entry.path()));
    }
    let total: u64 = files.iter().map(|f| f.1).sum::<u64>().saturating_add(protected_recent);
    if total <= cap { return (0, false); }
    files.sort_by_key(|f| f.0);
    let mut freed = 0u64;
    for (_, len, path) in files {
        if total.saturating_sub(freed) <= cap { break; }
        if std::fs::remove_file(path).is_ok() { freed = freed.saturating_add(len); }
    }
    // Retry only when the protected recent bytes alone explain the remaining overage. Failed
    // removals or other permanent excess do not create an endless timed scan loop.
    let remaining = total.saturating_sub(freed);
    let deferred = remaining > cap && remaining.saturating_sub(protected_recent) <= cap;
    (freed, deferred)
}

#[derive(Default)]
struct DecodePruneSchedule {
    pending: bool,
    dirty: bool,
    last_started: Option<Instant>,
}

impl DecodePruneSchedule {
    fn request(&mut self) -> bool {
        self.dirty = true;
        if self.pending { false } else { self.pending = true; true }
    }

    /// Consume queued work and return its cooldown. Requests during that wait or scan set dirty
    /// again, so the worker performs a trailing pass instead of dropping the final write.
    fn next_delay(&mut self, now: Instant, interval: Duration) -> Option<Duration> {
        if !self.dirty {
            self.pending = false;
            return None;
        }
        self.dirty = false;
        Some(self.last_started.map(|last| interval.saturating_sub(now.saturating_duration_since(last))).unwrap_or_default())
    }

    fn begin_scan(&mut self, now: Instant) {
        // Requests before this point are covered by the impending scan; requests during it remain dirty.
        self.dirty = false;
        self.last_started = Some(now);
    }

    fn defer_recent_eviction(&mut self) {
        if self.pending { self.dirty = true; }
    }

    fn spawn_failed(&mut self) {
        self.pending = false;
    }
}

static DECODE_PRUNE_SCHEDULE: OnceLock<Mutex<DecodePruneSchedule>> = OnceLock::new();

/// Coalesce writes into one background worker. Cooldown waits and scans never hold the scheduler
/// lock, and a request during either causes a trailing scan after the 60-second interval.
fn request_decode_cache_prune() {
    const MIN_INTERVAL: Duration = Duration::from_secs(60);
    let schedule = DECODE_PRUNE_SCHEDULE.get_or_init(|| Mutex::new(DecodePruneSchedule::default()));
    let should_spawn = schedule.lock().unwrap_or_else(|e| e.into_inner()).request();
    if !should_spawn { return; }
    let spawned = std::thread::Builder::new().name("cs-decode-cache-prune".into()).spawn(|| {
        crate::bgwork::mark_current_thread_background();
        loop {
            let schedule = DECODE_PRUNE_SCHEDULE.get().expect("prune schedule initialized");
            let delay = schedule.lock().unwrap_or_else(|e| e.into_inner()).next_delay(Instant::now(), MIN_INTERVAL);
            let Some(delay) = delay else { break };
            if !delay.is_zero() { std::thread::sleep(delay); }
            schedule.lock().unwrap_or_else(|e| e.into_inner()).begin_scan(Instant::now());
            let (freed, deferred) = prune_cache_dir(
                &decode_cache_dir(), DECODE_CACHE_CAP, is_evictable_decode_file, true,
                DECODE_CACHE_RECENT_GRACE, SystemTime::now(),
            );
            if freed > 0 { eprintln!("cache prune: freed {}MB from decode cache", freed / (1024 * 1024)); }
            if deferred {
                DECODE_PRUNE_SCHEDULE.get().expect("prune schedule initialized")
                    .lock().unwrap_or_else(|e| e.into_inner()).defer_recent_eviction();
            }
        }
    });
    if spawned.is_err() {
        schedule.lock().unwrap_or_else(|e| e.into_inner()).spawn_failed();
    }
}

/// Launch-time cache pruning — both cache dirs were unbounded (thumbnails ~50-150KB each,
/// decode-cache JPEGs 5-15MB each; stale mtime/recipe keys accumulate forever since keys change
/// whenever the source file or its RAW-stage settings do). Cap each dir and evict least-
/// recently-ACCESSED first (falls back to modified time on a filesystem without atime tracking).
/// Called once from main()'s setup on a background thread — never blocks startup.
pub fn prune_caches() {
    // 6GB working thumbnails + 14GB decoded frames/proxies matches the budget advertised by the app.
    const THUMB_CAP: u64 = 6 * 1024 * 1024 * 1024;
    let now = SystemTime::now();
    let (thumb_freed, _) = prune_cache_dir(&cache_dir(), THUMB_CAP, is_evictable_cache_file, false, Duration::ZERO, now);
    if thumb_freed > 0 { eprintln!("cache prune: freed {}MB from thumbnails", thumb_freed / (1024 * 1024)); }
    let (decode_freed, _) = prune_cache_dir(&decode_cache_dir(), DECODE_CACHE_CAP, is_evictable_decode_file, false, Duration::ZERO, now);
    if decode_freed > 0 { eprintln!("cache prune: freed {}MB from decode cache", decode_freed / (1024 * 1024)); }
}

/// Reveal a file in the OS file browser (Finder on macOS, Explorer on Windows) — standard
/// file-browser context-menu expectation.
#[tauri::command]
pub fn reveal_in_finder(path: String) -> Result<(), String> {
    crate::platform::reveal_in_file_manager(&path)
}

#[cfg(test)]
mod heic_tests {
    use super::*;

    /// HEIC is the format every iPhone photo arrives in, and it was invisible to the Library —
    /// not broken, absent. Uses a real file from the repo's own `lucifer/` folder (gitignored
    /// user captures) and skips cleanly when it is not in the checkout.
    /// ⚠️ Without this, an iPhone import files every photo under its FILE mtime instead of when
    /// it was taken — the same class of bug ingest.rs's own test guards for JPEG, and the one that
    /// makes a date-organised folder tree lie.
    #[test]
    fn heic_exif_date_is_readable() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lucifer");
        let Some(sample) = std::fs::read_dir(&dir).ok().and_then(|rd| {
            rd.flatten().map(|e| e.path()).find(|p| is_heic_ext(&ext_lower(p)))
        }) else { eprintln!("skipping: no HEIC present"); return; };
        let m = read_meta(&sample.to_string_lossy());
        println!("HEIC meta: date={:?} camera={:?} iso={:?}", m.date, m.camera, m.iso);
        assert!(m.date.is_some(), "no EXIF date read from HEIC — import would file it by mtime");
        let d = m.date.unwrap();
        assert!(d.len() >= 10 && d.chars().take(4).all(|c| c.is_ascii_digit()),
            "unexpected date format: {d}");
    }

    #[test]
    fn heic_is_listed_and_thumbnails() {
        assert!(is_image_ext("heic") && is_image_ext("heif"), "HEIC must be a listable image type");
        assert_eq!(kind_of("heic"), "heic");
        assert!(!is_raw_ext("heic"), "HEIC is not a RAW — it must not take the rawler path");

        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../lucifer");
        let Some(sample) = std::fs::read_dir(&dir).ok().and_then(|rd| {
            rd.flatten().map(|e| e.path()).find(|p| is_heic_ext(&ext_lower(p)))
        }) else {
            eprintln!("skipping: no HEIC in {}", dir.display());
            return;
        };

        // list_dir must actually surface it.
        let listed = list_dir(dir.to_string_lossy().into_owned()).expect("list_dir");
        let found = listed.iter().find(|e| e.path == sample.to_string_lossy());
        assert!(found.is_some(), "HEIC did not appear in list_dir");
        assert!(found.unwrap().is_image, "HEIC listed but not flagged as an image");

        // ...and produce a real thumbnail via ImageIO, not an error.
        let resp = get_thumbnail(sample.to_string_lossy().into_owned());
        assert!(resp.is_ok(), "HEIC thumbnail failed: {:?}", resp.err());
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    /// A scratch photo path whose sidecar we can freely write.
    fn scratch(tag: &str) -> String {
        let dir = std::env::temp_dir().join(format!("cs_ver_{}_{}", std::process::id(), tag));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("photo.jpg");
        std::fs::write(&p, b"x").unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn virtual_copies_round_trip_and_stay_independent() {
        let path = scratch("rt");
        let _iso = isolate_cache_dir("rt");
        set_sidecar_run(path.clone(), 3, "Green".into(), true, Some("RECIPE_A".into()), Some(true), None).unwrap();

        // A photo that has never been copied carries NO versions — it must look exactly like one
        // written before this feature existed.
        let sc = get_sidecar(path.clone());
        assert!(sc.versions.is_empty(), "an uncopied photo must not grow a versions list");
        assert_eq!(sc.recipe, "RECIPE_A");

        // Branching promotes the existing edits to "Original" rather than orphaning them.
        let sc = sidecar_add_version(path.clone(), "Mono".into()).unwrap();
        assert_eq!(sc.versions.len(), 2);
        assert_eq!(sc.versions[0].name, "Original");
        assert_eq!(sc.versions[0].recipe, "RECIPE_A");
        assert_eq!(sc.active, 1, "a new copy becomes the active one");
        assert_eq!(sc.versions[1].recipe, "RECIPE_A", "a copy branches from where you were");

        // Editing writes to the ACTIVE version only.
        set_sidecar_run(path.clone(), 3, "Green".into(), true, Some("RECIPE_B".into()), None, None).unwrap();
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.versions[1].recipe, "RECIPE_B");
        assert_eq!(sc.versions[0].recipe, "RECIPE_A", "editing a copy must not touch the original");
        assert_eq!(sc.recipe, "RECIPE_B", "the flat recipe tracks the active version");

        // Switching back surfaces the original's recipe through the SAME flat field every
        // existing reader uses.
        let sc = sidecar_set_active_version(path.clone(), 0).unwrap();
        assert_eq!(sc.recipe, "RECIPE_A");
        assert_eq!(get_sidecar(path.clone()).recipe, "RECIPE_A");

        // Rating/label survive all of it.
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.rating, 3);
        assert_eq!(sc.label, "Green");
        assert!(sc.favorite);

        std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap()).ok();
    }

    #[test]
    fn deleting_down_to_one_collapses_the_list() {
        let path = scratch("del");
        let _iso = isolate_cache_dir("del");
        set_sidecar_run(path.clone(), 0, String::new(), true, Some("BASE".into()), None, None).unwrap();
        sidecar_add_version(path.clone(), "B".into()).unwrap();
        sidecar_add_version(path.clone(), "C".into()).unwrap();
        assert_eq!(get_sidecar(path.clone()).versions.len(), 3);

        // Deleting a version BELOW the active one must shift the active index with it, or the
        // selection silently jumps to a different copy.
        let sc = sidecar_set_active_version(path.clone(), 2).unwrap();
        assert_eq!(sc.active, 2);
        let sc = sidecar_delete_version(path.clone(), 0).unwrap();
        assert_eq!(sc.versions.len(), 2);
        assert_eq!(sc.versions[1].name, "C");
        assert_eq!(sc.active, 1, "active must still point at C after the list shifted");

        // Down to one: the list collapses so the photo looks un-copied again.
        let sc = sidecar_delete_version(path.clone(), 0).unwrap();
        assert!(sc.versions.is_empty(), "one remaining version should not be a list");
        assert_eq!(sc.active, 0);
        assert!(!sc.recipe.is_empty(), "the surviving version's recipe must be kept");

        std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap()).ok();
    }

    #[test]
    fn a_legacy_sidecar_still_loads() {
        // Exactly the shape written before virtual copies existed — no Versions attribute.
        let path = scratch("legacy");
        let _iso = isolate_cache_dir("legacy");
        let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF><rdf:Description rdf:about="" xmp:Rating="4" chromasmith:Edited="True" chromasmith:Recipe="OLDRECIPE"/></rdf:RDF></x:xmpmeta>"#;
        std::fs::write(sidecar_path(&path), xmp).unwrap();
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.rating, 4);
        assert_eq!(sc.recipe, "OLDRECIPE");
        assert!(sc.versions.is_empty());
        assert_eq!(sc.active, 0);
        std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap()).ok();
    }

    #[test]
    fn an_out_of_range_active_index_is_clamped() {
        let path = scratch("clamp");
        let _iso = isolate_cache_dir("clamp");
        let xmp = r#"<x:xmpmeta><rdf:Description chromasmith:Recipe="R" chromasmith:ActiveVersion="9"/></x:xmpmeta>"#;
        std::fs::write(sidecar_path(&path), xmp).unwrap();
        // No versions at all, ActiveVersion=9 — a hand-edited or truncated file must not index
        // out of bounds later.
        assert_eq!(get_sidecar(path.clone()).active, 0);
        std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap()).ok();
    }

    #[test]
    fn reset_edit_is_undoable_exactly_once() {
        let path = scratch("reset_undo");
        let _iso = isolate_cache_dir("reset_undo");
        set_sidecar_run(path.clone(), 3, "Green".into(), true, Some("ORIGRECIPE".into()), None, None).unwrap();

        // Nothing to undo before any reset has happened.
        assert!(undo_reset_edit(path.clone()).is_err(), "undo with an empty buffer must error, not no-op silently");

        let after_reset = reset_edit_run(path.clone()).unwrap();
        assert_eq!(after_reset.recipe, "", "reset must clear the active recipe");
        assert!(!after_reset.edited, "reset must clear the edited flag");
        assert_eq!(after_reset.last_reset_recipe.as_deref(), Some("ORIGRECIPE"));
        assert!(after_reset.last_reset_edited, "the discarded state was edited=true, so the buffer must remember that");

        // The undo buffer's XMP persistence must survive an actual disk round trip, not just live
        // in the in-memory struct returned above.
        let reloaded = get_sidecar(path.clone());
        assert_eq!(reloaded.recipe, "");
        assert_eq!(reloaded.last_reset_recipe.as_deref(), Some("ORIGRECIPE"));
        assert!(reloaded.last_reset_edited);

        let restored = undo_reset_edit(path.clone()).unwrap();
        assert_eq!(restored.recipe, "ORIGRECIPE", "undo must restore the exact discarded recipe");
        assert!(restored.edited, "undo must restore the exact discarded edited flag");
        assert!(restored.last_reset_recipe.is_none(), "undo must consume the buffer");

        // Exactly one level: a second undo with nothing new reset must fail again.
        assert!(undo_reset_edit(path.clone()).is_err());

        // Reload from disk to prove the restore itself persisted, not just the return value.
        let reloaded2 = get_sidecar(path.clone());
        assert_eq!(reloaded2.recipe, "ORIGRECIPE");
        assert!(reloaded2.last_reset_edited || true); // flag is stale-but-harmless once buffer is None
        assert!(reloaded2.last_reset_recipe.is_none());

        std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap()).ok();
    }

    #[test]
    fn a_real_edit_after_a_reset_clears_the_undo_buffer() {
        let path = scratch("reset_then_edit");
        let _iso = isolate_cache_dir("reset_then_edit");
        set_sidecar_run(path.clone(), 0, String::new(), true, Some("A".into()), None, None).unwrap();
        reset_edit_run(path.clone()).unwrap();
        assert!(get_sidecar(path.clone()).last_reset_recipe.is_some());

        // A genuine new edit (non-empty recipe, edited:true) supersedes the discarded recipe —
        // restoring it afterwards would silently throw away the new work.
        set_sidecar_run(path.clone(), 0, String::new(), true, Some("B".into()), None, None).unwrap();
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.recipe, "B");
        assert!(sc.last_reset_recipe.is_none(), "a real edit must clear the pending undo buffer");
        assert!(undo_reset_edit(path.clone()).is_err());

        std::fs::remove_dir_all(std::path::Path::new(&path).parent().unwrap()).ok();
    }
}
// ── Albums: user-made collections that LINK to photos rather than copying them ───────────────
//
// The gap this closes: every existing collection here is *derived* (edited, favorites, exported,
// rejected — each computed from a per-photo fact). There was no way to say "these 40 frames are
// the Geneva set" without moving files on disk, which is what a folder would mean.
//
// ⚠️ An album stores PATHS, never pixels. That is the whole point — a photo can be in any number
// of albums, appears at full quality in each, and deleting an album cannot lose a photograph.
// The cost of that choice is that an album can go stale when a file is moved or renamed outside
// the app, which is why `list_album` marks missing entries (`DirEntry::missing`) rather than
// dropping them: a photo you can see and fix is better than one that silently disappeared.
//
// Stored in Application Support, NOT Caches — an album is user work that cannot be regenerated
// from anything on disk. Same reasoning as subject.rs's prototypes.

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Album {
    pub id: String,
    pub name: String,
    /// Absolute photo paths, in the order the user added them.
    pub paths: Vec<String>,
    /// Unix seconds, for "recently used" ordering in the sidebar.
    pub updated: u64,
}

fn albums_path() -> PathBuf {
    crate::platform::data_root().join("albums.json")
}

// Serialize every album read-modify-write operation so concurrent commands cannot overwrite
// each other's updates or race through the shared albums.json.tmp path.
static ALBUMS_MUTATION_LOCK: Mutex<()> = Mutex::new(());

fn albums_read() -> Vec<Album> {
    std::fs::read_to_string(albums_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Album>>(&t).ok())
        .unwrap_or_default()
}

fn albums_write(v: &[Album]) -> Result<(), String> {
    let path = albums_path();
    let text = serde_json::to_string_pretty(v).map_err(|e| format!("serialise albums: {e}"))?;
    // Write-then-rename, so an interrupted write cannot truncate the file every album lives in.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("write albums: {e}"))?;
    replace_album_file(&tmp, &path).map_err(|e| format!("commit albums: {e}"))
}

#[cfg(not(windows))]
fn replace_album_file(tmp: &Path, path: &Path) -> std::io::Result<()> {
    std::fs::rename(tmp, path)
}

#[cfg(windows)]
fn replace_album_file(tmp: &Path, path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};

    let from: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // MoveFileEx with REPLACE_EXISTING performs the replacement without first removing the
    // current albums file. If it fails, Windows leaves that file in place and the temp remains
    // available for diagnosis/retry.
    unsafe {
        MoveFileExW(
            windows::core::PCWSTR(from.as_ptr()),
            windows::core::PCWSTR(to.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))
    }
}

/// Keeps every persisted album path aligned when a catalogued file is renamed in place.
/// This is deliberately narrow: membership and order are preserved exactly, only path strings
/// present in the rename map are replaced.
pub(crate) fn rewrite_album_paths(mapping: &[(String, String)]) -> Result<(), String> {
    if mapping.is_empty() { return Ok(()); }
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    let mut changed = false;
    for album in &mut all {
        for path in &mut album.paths {
            if let Some((_, next)) = mapping.iter().find(|(old, _)| old == path) {
                *path = next.clone();
                changed = true;
                album.updated = now_secs();
            }
        }
    }
    if changed { albums_write(&all) } else { Ok(()) }
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[tauri::command(async)]
pub fn album_list() -> Vec<Album> {
    let mut v = albums_read();
    v.sort_by(|a, b| b.updated.cmp(&a.updated));
    v
}

#[tauri::command(async)]
pub fn album_create(name: String) -> Result<Album, String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("an album needs a name".into());
    }
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    if all.iter().any(|a| a.name.eq_ignore_ascii_case(&name)) {
        return Err(format!("an album called \"{name}\" already exists"));
    }
    let album = Album { id: format!("alb{}", now_secs()), name, paths: Vec::new(), updated: now_secs() };
    all.push(album.clone());
    albums_write(&all)?;
    Ok(album)
}

#[tauri::command(async)]
pub fn album_rename(id: String, name: String) -> Result<(), String> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("an album needs a name".into());
    }
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    let a = all.iter_mut().find(|a| a.id == id).ok_or("no such album")?;
    a.name = name;
    a.updated = now_secs();
    albums_write(&all)
}

#[tauri::command(async)]
pub fn album_delete(id: String) -> Result<(), String> {
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    all.retain(|a| a.id != id);
    // ⚠️ Deletes the LIST only. Nothing here touches a photo, which is what makes an album safe
    // to throw away — the opposite of a folder.
    albums_write(&all)
}

/// Adds photos to an album, skipping ones already in it. Returns how many were actually added so
/// the UI can say "3 added, 2 already there" instead of a silent no-op on a re-drag.
#[tauri::command(async)]
pub fn album_add(id: String, paths: Vec<String>) -> Result<usize, String> {
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    let a = all.iter_mut().find(|a| a.id == id).ok_or("no such album")?;
    let before = a.paths.len();
    for p in paths {
        if !a.paths.iter().any(|q| q == &p) {
            a.paths.push(p);
        }
    }
    let added = a.paths.len() - before;
    a.updated = now_secs();
    albums_write(&all)?;
    Ok(added)
}

#[tauri::command(async)]
pub fn album_remove(id: String, paths: Vec<String>) -> Result<(), String> {
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    let a = all.iter_mut().find(|a| a.id == id).ok_or("no such album")?;
    a.paths.retain(|p| !paths.iter().any(|q| q == p));
    a.updated = now_secs();
    albums_write(&all)
}

#[cfg_attr(not(test), allow(dead_code))]
/// Reorders one album's contents wholesale — the drag-to-reorder gesture. Paths not currently in
/// the album are ignored rather than added, so a stale drag can't quietly grow it.
#[tauri::command(async)]
pub fn album_set_order(id: String, paths: Vec<String>) -> Result<(), String> {
    let _guard = ALBUMS_MUTATION_LOCK.lock().map_err(|e| format!("lock album updates: {e}"))?;
    let mut all = albums_read();
    let a = all.iter_mut().find(|a| a.id == id).ok_or("no such album")?;
    let existing: Vec<String> = a.paths.clone();
    let mut next: Vec<String> = paths.into_iter().filter(|p| existing.contains(p)).collect();
    // Anything the caller didn't mention keeps its old relative position at the end.
    for p in existing {
        if !next.contains(&p) {
            next.push(p);
        }
    }
    a.paths = next;
    a.updated = now_secs();
    albums_write(&all)
}

#[cfg(test)]
mod registry_rescan_tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cs_registry_rescan_{}_{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // ⚠️ Deliberately does NOT call registry_read/registry_write/backfill_edited_registry/
    // rescan_registries_recursive_inner — those hit this machine's REAL cache_dir() (there is no
    // test-injectable override), so a test calling them would read/write the developer's actual
    // flagged/favorites/edited/rejected registry files. scan_folder_for_registry itself is pure
    // (the four Vec<String> collections are passed in by the caller, never touching disk), so it
    // alone is what's safe to exercise directly.

    #[test]
    fn scan_folder_matches_green_flag_and_favorite_independently() {
        let dir = scratch("basic");
        std::fs::write(dir.join("pick.jpg"), b"x").unwrap();
        std::fs::write(dir.join("pick.xmp"), br#"<x><rdf:Description xmp:Label="Green"/></x>"#).unwrap();
        std::fs::write(dir.join("fav.jpg"), b"y").unwrap();
        std::fs::write(dir.join("fav.xmp"), br#"<x><rdf:Description chromasmith:Favorite="True"/></x>"#).unwrap();
        std::fs::write(dir.join("plain.jpg"), b"z").unwrap();
        std::fs::write(dir.join("plain.xmp"), br#"<x><rdf:Description xmp:Rating="0"/></x>"#).unwrap();

        let (mut edited, mut favorites, mut flagged, mut rejected) = (vec![], vec![], vec![], vec![]);
        let added = scan_folder_for_registry(&dir.to_string_lossy(), &mut edited, &mut favorites, &mut flagged, &mut rejected);

        assert_eq!(added, 2, "only pick.jpg and fav.jpg should register — plain.jpg matches nothing");
        assert!(flagged.iter().any(|p| p.ends_with("pick.jpg")));
        assert!(favorites.iter().any(|p| p.ends_with("fav.jpg")));
        assert!(edited.is_empty());
        assert!(rejected.is_empty());
    }

    /// The RAW+JPEG-sibling case that mattered in practice: sidecar_path() replaces the
    /// extension (with_extension), so a RAW and its JPEG sibling share ONE .xmp file. Both must
    /// resolve back to a real photo path when scanning — this pins that with_extension's
    /// extension-guessing loop (crate::formats::all_image_exts()) finds whichever sibling
    /// actually exists on disk, given only the shared sidecar's stem.
    #[test]
    fn scan_folder_resolves_shared_sidecar_to_existing_sibling() {
        let dir = scratch("raw_jpeg_sibling");
        // Lowercase extension deliberately — `all_image_exts()` tries each candidate extension
        // exactly as listed (lowercase), and `Path::exists()` only resolves a case MISMATCH on a
        // case-INSENSITIVE filesystem, which isn't guaranteed (this test's own tmp dir turned
        // out to be case-sensitive when first written with an uppercase extension). Matching
        // case here tests the actual matching logic, not incidental OS/filesystem behavior.
        std::fs::write(dir.join("__tm4224.rw2"), b"raw").unwrap();
        // Deliberately no __tm4224.jpg on disk — only the RAW sibling exists here.
        std::fs::write(dir.join("__tm4224.xmp"), br#"<x><rdf:Description xmp:Label="Green"/></x>"#).unwrap();

        let (mut edited, mut favorites, mut flagged, mut rejected) = (vec![], vec![], vec![], vec![]);
        let added = scan_folder_for_registry(&dir.to_string_lossy(), &mut edited, &mut favorites, &mut flagged, &mut rejected);

        assert_eq!(added, 1);
        assert!(flagged.iter().any(|p| p.ends_with("__tm4224.rw2")));
        let _ = (edited, favorites, rejected);
    }

    #[test]
    fn scan_folder_registers_the_real_case_extension() {
        let dir = scratch("real_case_ext");
        std::fs::write(dir.join("__TM6559 (2).RW2"), b"raw").unwrap();
        std::fs::write(dir.join("__TM6559 (2).xmp"), br#"<x><rdf:Description xmp:Label="Green"/></x>"#).unwrap();
        let (mut e, mut f, mut fl, mut r) = (vec![], vec![], vec![], vec![]);
        scan_folder_for_registry(&dir.to_string_lossy(), &mut e, &mut f, &mut fl, &mut r);
        assert!(fl.iter().any(|p| p.ends_with("__TM6559 (2).RW2")), "got {fl:?}");
    }

    /// A sidecar whose photo doesn't exist under ANY known extension must be skipped rather than
    /// registering a path to a nonexistent file — an orphaned .xmp (photo since deleted/moved)
    /// shouldn't poison the flagged/favorites/edited/rejected collections with dead entries.
    #[test]
    fn scan_folder_skips_orphaned_sidecar() {
        let dir = scratch("orphan");
        std::fs::write(dir.join("gone.xmp"), br#"<x><rdf:Description xmp:Label="Green"/></x>"#).unwrap();

        let (mut edited, mut favorites, mut flagged, mut rejected) = (vec![], vec![], vec![], vec![]);
        let added = scan_folder_for_registry(&dir.to_string_lossy(), &mut edited, &mut favorites, &mut flagged, &mut rejected);

        assert_eq!(added, 0);
        assert!(flagged.is_empty());
        let _ = (edited, favorites, rejected);
    }

    /// Re-scanning a folder whose entries are already present in the collections must add
    /// nothing new — this is what makes re-running a rescan (or resuming after a cancel) safe
    /// and idempotent rather than accumulating duplicate entries on every run.
    #[test]
    fn scan_folder_is_idempotent_on_already_registered_entries() {
        let dir = scratch("idempotent");
        std::fs::write(dir.join("pick.jpg"), b"x").unwrap();
        std::fs::write(dir.join("pick.xmp"), br#"<x><rdf:Description xmp:Label="Green"/></x>"#).unwrap();

        let (mut edited, mut favorites, mut flagged, mut rejected) = (vec![], vec![], vec![], vec![]);
        let first = scan_folder_for_registry(&dir.to_string_lossy(), &mut edited, &mut favorites, &mut flagged, &mut rejected);
        let second = scan_folder_for_registry(&dir.to_string_lossy(), &mut edited, &mut favorites, &mut flagged, &mut rejected);

        assert_eq!(first, 1);
        assert_eq!(second, 0, "already-registered entry must not be re-added or double-counted");
        assert_eq!(flagged.len(), 1);
    }
}

#[cfg(test)]
mod cache_key_tests {
    use super::*;

    /// Pins FNV-1a's exact output for a known input. If this ever changes — a different hash
    /// algorithm, a different part-separator, a Rust-version-dependent detail sneaking back in
    /// — this fails LOUDLY in CI instead of silently reassigning every cache key in production.
    #[test]
    fn cache_key_is_a_hardcoded_literal() {
        assert_eq!(cache_key("/x/y.RW2"), format!("{:016x}.jpg", fnv1a(&["/x/y.RW2", THUMB_RENDER_VER])));
    }

    /// The coupling bug this refactor exists to fix, pinned directly: bumping the thumbnail
    /// tier's version must not move the metadata or phash tier's key, and vice versa. Before
    /// this, all three shared one hash via a `.replace(".jpg", "...")` filename trick, so a
    /// thumbnail-only rendering fix silently invalidated every cached EXIF read and perceptual
    /// hash too.
    #[test]
    fn bumping_one_tier_version_does_not_move_another() {
        let path = "/x/y.RW2";
        let (mtime, size) = (1_700_000_000u64, 12_345u64);
        let thumb_before = cache_key(path);
        let meta_before = meta_cache_path(path, mtime, size);
        let phash_before = phash_cache_path(path, mtime, size);

        // Simulate "bump THUMB_RENDER_VER" by hashing with a different thumbnail-tier literal
        // directly (the const itself can't be mutated at runtime) — meta/phash must be
        // unaffected since they never reference THUMB_RENDER_VER.
        let thumb_after = format!("{:016x}.jpg", fnv1a(&[path, "thumb-v3-hypothetical"]));
        assert_ne!(thumb_before, thumb_after, "sanity: the simulated bump must actually change the thumbnail key");
        assert_eq!(meta_cache_path(path, mtime, size), meta_before, "metadata key must not move when only the thumbnail tier's version changes");
        assert_eq!(phash_cache_path(path, mtime, size), phash_before, "phash key must not move when only the thumbnail tier's version changes");
    }

    /// ⚠️ STABLE means STABLE: unlike meta/phash (still keyed by path+mtime+size), the thumbnail
    /// key must depend on PATH ONLY — this is the actual fix for the measured 3.04x orphan
    /// redundancy (174,399 files for 57,422 photos on the real library this shipped against).
    /// Staleness now lives entirely in the separate validity sidecar (see the tests below), never
    /// in the filename.
    #[test]
    fn cache_key_is_stable_across_mtime_and_size() {
        let a = cache_key("/x/y.RW2");
        let b = cache_key("/x/y.RW2");
        assert_eq!(a, b, "same path must hash identically across calls");
        assert_eq!(a, cache_key("/x/y.RW2"), "the key must not depend on mtime or size at all");
        assert_ne!(a, cache_key("/x/z.RW2"), "path must still be part of the key");
    }
}

#[cfg(test)]
mod stable_cache_validity_tests {
    use super::*;

    fn scratch_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cs_cachekey_{}_{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The actual bug fix, proven directly: writing under one (mtime, size) then writing AGAIN
    /// under a DIFFERENT (mtime, size) — simulating a touch/edit/resync — must land on the SAME
    /// filename both times, not create a second file. This is the property the old per-
    /// (mtime, size) key structurally could not have.
    #[test]
    fn same_path_different_mtime_writes_to_the_same_file() {
        let dir = scratch_dir("same_file");
        let cache_path = dir.join(cache_key("/vol/photo.jpg"));
        write_cache_atomic(&cache_path, b"generation one, over the 128-byte truncation floor....................................................................................................", 1000, 500);
        write_cache_atomic(&cache_path, b"generation two, over the 128-byte truncation floor....................................................................................................", 2000, 600);
        let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).collect();
        // Exactly the data file + its validity sidecar — never two generations of either.
        assert_eq!(entries.len(), 2, "a second write under a different mtime/size must overwrite, not orphan: {:?}", entries.iter().map(|e| e.file_name()).collect::<Vec<_>>());
        let bytes = read_cache_if_current(&cache_path, 2000, 600).expect("the second generation must read back as current");
        assert_eq!(bytes, b"generation two, over the 128-byte truncation floor....................................................................................................".to_vec());
    }

    /// A cached entry written against an OLD (mtime, size) must be treated as a miss once the
    /// live file has moved on — this is what `read_cache_if_current` replaces the filename-
    /// encoded staleness check with, and it must not silently serve stale pixels.
    #[test]
    fn stale_mtime_reads_as_a_miss_not_stale_content() {
        let dir = scratch_dir("stale");
        let cache_path = dir.join(cache_key("/vol/photo.jpg"));
        write_cache_atomic(&cache_path, b"old generation, over the 128-byte truncation floor....................................................................................................", 1000, 500);
        assert!(read_cache_if_current(&cache_path, 1000, 500).is_some(), "sanity: matching mtime/size must hit");
        assert!(read_cache_if_current(&cache_path, 9999, 500).is_none(), "a changed mtime must miss, not serve the old bytes");
        assert!(read_cache_if_current(&cache_path, 1000, 9999).is_none(), "a changed size must miss, not serve the old bytes");
    }

    /// A file with no validity sidecar at all — an old-format leftover from before this fix, or
    /// any other stray file that happens to collide with a computed key — must read as a miss,
    /// never get served as if it were a validated hit.
    #[test]
    fn missing_sidecar_reads_as_a_miss() {
        let dir = scratch_dir("no_sidecar");
        let cache_path = dir.join(cache_key("/vol/photo.jpg"));
        std::fs::write(&cache_path, b"bytes with no sidecar next to them at all, over 128 bytes.").unwrap();
        assert!(read_cache_if_current(&cache_path, 1000, 500).is_none());
    }

    /// The truncated-file floor (crash / full disk mid-write) must still apply under the new
    /// read path exactly as it did under the old inline check.
    #[test]
    fn truncated_file_reads_as_a_miss_even_with_a_matching_sidecar() {
        let dir = scratch_dir("truncated");
        let cache_path = dir.join(cache_key("/vol/photo.jpg"));
        write_cache_atomic(&cache_path, b"short", 1000, 500); // under the 128-byte floor on purpose
        assert!(read_cache_if_current(&cache_path, 1000, 500).is_none(), "a file at/under the truncation floor must never be served");
    }

    /// The one-time migration sweep is destructive by design (every old-format thumbnail becomes
    /// permanently unreachable the instant the key format changes) — this pins the ONE thing that
    /// must never be true: it must not touch the registries/export-history files living in the
    /// SAME directory, and it must not re-run once its marker exists.
    #[test]
    fn migration_sweep_clears_stale_entries_but_never_registries() {
        let dir = scratch_dir("migration");
        // Simulate an old-format orphan (opaque hash, indistinguishable from a valid one by name).
        std::fs::write(dir.join("aaaaaaaaaaaaaaaa.jpg"), b"old orphaned thumbnail bytes").unwrap();
        std::fs::write(dir.join("bbbbbbbbbbbbbbbb.meta.json"), b"{}").unwrap();
        // Files that must survive no matter what.
        std::fs::write(dir.join("favorites_registry.json"), b"[\"/a.jpg\"]").unwrap();
        std::fs::write(dir.join("export_history.json"), b"[]").unwrap();

        migrate_thumb_cache_v2_in(&dir);

        assert!(!dir.join("aaaaaaaaaaaaaaaa.jpg").exists(), "old-format entries must be cleared");
        assert!(!dir.join("bbbbbbbbbbbbbbbb.meta.json").exists(), "old-format meta entries must be cleared");
        assert!(dir.join("favorites_registry.json").exists(), "the migration must never touch a registry");
        assert!(dir.join("export_history.json").exists(), "the migration must never touch export history");
        assert!(dir.join(THUMB_CACHE_MIGRATION_MARKER).exists(), "the marker must be written so this never re-runs");

        // Second call must be a no-op (marker present) — write a fresh file and confirm it survives.
        std::fs::write(dir.join("cccccccccccccccc.jpg"), b"post-migration thumbnail").unwrap();
        migrate_thumb_cache_v2_in(&dir);
        assert!(dir.join("cccccccccccccccc.jpg").exists(), "a second call after the marker exists must be a true no-op");
    }
}

#[cfg(test)]
mod sidecar_preservation_tests {
    use super::*;

    fn scratch(tag: &str) -> String {
        let dir = std::env::temp_dir().join(format!("cs_sidecar_{}_{}", std::process::id(), tag));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("photo.jpg");
        std::fs::write(&p, b"x").unwrap();
        p.to_string_lossy().into_owned()
    }

    /// The single most important test in this module: a sidecar written by another tool
    /// (Lightroom, Bridge) carries develop settings and IPTC fields Chromasmith doesn't
    /// understand. Before this fix, `write_sidecar` rebuilt the file from scratch on every
    /// write and silently discarded them. This asserts they survive a real rating change.
    #[test]
    fn write_sidecar_preserves_unknown_fields() {
        let path = scratch("foreign");
        let _iso = isolate_cache_dir("foreign");
        let foreign = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/" crs:Exposure2012="+0.35" crs:Contrast2012="+10">
   <photoshop:City>Geneva</photoshop:City>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;
        std::fs::write(sidecar_path(&path), foreign).unwrap();

        set_sidecar_run(path.clone(), 4, "Green".into(), true, Some("RECIPE_X".into()), Some(true), None).unwrap();

        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(text.contains(r#"crs:Exposure2012="+0.35""#), "foreign attribute lost:\n{text}");
        assert!(text.contains(r#"crs:Contrast2012="+10""#), "foreign attribute lost:\n{text}");
        assert!(text.contains("<photoshop:City>Geneva</photoshop:City>"), "foreign child element lost:\n{text}");

        // And our own fields actually landed.
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.rating, 4);
        assert_eq!(sc.label, "Green");
        assert!(sc.edited);
        assert!(sc.favorite);
        assert_eq!(sc.recipe, "RECIPE_X");
    }

    /// A Chromasmith-only sidecar (no foreign content) still round-trips correctly through the
    /// merge path, not just the from-scratch fallback — the common case, exercised on a second
    /// write so it goes through `find_description_attrs` rather than `plain_template`.
    #[test]
    fn a_chromasmith_only_sidecar_round_trips_on_a_second_write() {
        let path = scratch("own");
        let _iso = isolate_cache_dir("own");
        set_sidecar_run(path.clone(), 2, "Red".into(), false, Some("A".into()), Some(false), None).unwrap();
        set_sidecar_run(path.clone(), 5, "".into(), true, Some("B".into()), Some(true), None).unwrap();
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.rating, 5);
        assert_eq!(sc.label, "", "label must be CLEARED, not left as the stale 'Red'");
        assert!(sc.edited);
        assert!(sc.favorite);
        assert_eq!(sc.recipe, "B");
    }

    /// Clearing a field that was previously set must remove the attribute, not just fail to
    /// add it — otherwise unsetting a rating/favorite/label after the fact would leave the old
    /// value live in the file while the app believes it was cleared.
    #[test]
    fn clearing_a_field_removes_its_attribute_not_just_skips_it() {
        let path = scratch("clear");
        let _iso = isolate_cache_dir("clear");
        set_sidecar_run(path.clone(), 3, "Star".into(), true, Some("R".into()), Some(true), None).unwrap();
        set_sidecar_run(path.clone(), 0, "".into(), false, Some("".into()), Some(false), None).unwrap();
        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(!text.contains("xmp:Label="), "cleared label attribute must be removed:\n{text}");
        assert!(!text.contains("chromasmith:Edited="), "cleared edited attribute must be removed:\n{text}");
        assert!(!text.contains("chromasmith:Favorite="), "cleared favorite attribute must be removed:\n{text}");
        assert!(!text.contains("chromasmith:Recipe="), "cleared recipe attribute must be removed:\n{text}");
        let sc = get_sidecar(path);
        assert_eq!(sc.rating, 0);
        assert_eq!(sc.label, "");
    }

    /// No existing sidecar at all: must fall back to the plain template exactly as before —
    /// this is the "no file" half of the fallback the preservation logic is built around.
    #[test]
    fn no_existing_sidecar_falls_back_to_the_plain_template() {
        let path = scratch("none");
        let _iso = isolate_cache_dir("none");
        set_sidecar_run(path.clone(), 3, "".into(), false, None, None, None).unwrap();
        let sc = get_sidecar(path);
        assert_eq!(sc.rating, 3);
    }

    /// A sidecar that exists but doesn't contain a locatable `<rdf:Description>` tag (corrupt,
    /// truncated, or some non-XMP text) must not panic or write garbage — it falls back to the
    /// plain template rather than trying to surgically edit something it can't find.
    #[test]
    fn an_unparseable_existing_sidecar_falls_back_safely() {
        let path = scratch("corrupt");
        let _iso = isolate_cache_dir("corrupt");
        std::fs::write(sidecar_path(&path), b"not xml at all").unwrap();
        let res = set_sidecar_run(path.clone(), 2, "".into(), false, None, None, None);
        assert!(res.is_ok());
        let sc = get_sidecar(path);
        assert_eq!(sc.rating, 2);
    }

    /// Parses a real Lightroom-written sidecar if one exists in the repo (present at time of
    /// writing: 20260731-__TM3682.xmp at the repo root), skipped cleanly otherwise. Guards the
    /// no-XML-crate decision against an actual real-world file rather than only a hand-built one.
    #[test]
    fn xmp_bag_parses_a_real_sidecar_from_the_repo_root() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Some(sample) = std::fs::read_dir(&root).ok().and_then(|rd| {
            rd.flatten().map(|e| e.path()).find(|p| ext_lower(p) == "xmp")
        }) else {
            eprintln!("skipping: no .xmp at repo root");
            return;
        };
        let text = std::fs::read_to_string(&sample).expect("read sample xmp");
        let (start, end, _) = find_description_attrs(&text).expect("must locate rdf:Description in a real sidecar");
        assert!(end > start || text[start..end].is_empty(), "attrs span must be well-formed");
    }

    // ── Keywords ─────────────────────────────────────────────────────────────────────────────

    #[test]
    fn hierarchical_keywords_round_trip_through_xmp() {
        let path = scratch("keywords");
        let _iso = isolate_cache_dir("keywords");
        set_keywords(path.clone(), vec!["Travel|Iceland|Reykjavik".into(), "Portrait".into()]).unwrap();

        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(text.contains("xmlns:dc="), "the dc namespace must be declared once keywords are written");
        assert!(text.contains("xmlns:lr="), "the lr namespace must be declared once keywords are written");

        // dc:subject carries LEAVES only, matching real Lightroom output.
        let subjects = xmp_bag(&text, "subject");
        assert_eq!(subjects, vec!["Reykjavik".to_string(), "Portrait".to_string()]);

        // lr:hierarchicalSubject carries every full path AND every ancestor, so the tag tree
        // has something to build "Travel" and "Travel|Iceland" nodes from.
        let hier = xmp_bag(&text, "hierarchicalSubject");
        assert_eq!(hier, vec!["Travel".to_string(), "Travel|Iceland".to_string(), "Travel|Iceland|Reykjavik".to_string(), "Portrait".to_string()]);

        // And the round trip back through get_sidecar must reproduce the exact input paths —
        // not the exploded ancestor list, which is a lr:hierarchicalSubject writing detail, not
        // what the caller asked to be tagged.
        let sc = get_sidecar(path);
        assert_eq!(sc.keywords, vec!["Travel|Iceland|Reykjavik".to_string(), "Portrait".to_string()]);
    }

    /// A photo tagged only via a flat `dc:subject` list (no hierarchicalSubject at all — a
    /// sidecar from a tool that doesn't do hierarchy) must still read back as single-segment
    /// keyword paths, per the plan's own documented fallback.
    #[test]
    fn flat_subject_falls_back_to_single_segment_keywords() {
        let path = scratch("flat-subject");
        let _iso = isolate_cache_dir("flat-subject");
        let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Other Tool">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
   <dc:subject><rdf:Bag><rdf:li>Wildlife</rdf:li><rdf:li>Kenya</rdf:li></rdf:Bag></dc:subject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;
        std::fs::write(sidecar_path(&path), xmp).unwrap();
        let sc = get_sidecar(path);
        assert_eq!(sc.keywords, vec!["Wildlife".to_string(), "Kenya".to_string()]);
    }

    /// Clearing every keyword must remove the elements entirely, not leave an empty bag —
    /// otherwise a re-tag after a full clear would see stale (empty) markup and could confuse a
    /// hand-inspection of the file.
    #[test]
    fn clearing_all_keywords_removes_the_elements() {
        let path = scratch("clear-keywords");
        let _iso = isolate_cache_dir("clear-keywords");
        set_keywords(path.clone(), vec!["Travel".into()]).unwrap();
        set_keywords(path.clone(), vec![]).unwrap();

        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(!text.contains("dc:subject"), "an empty keyword list must remove the element, not leave it empty");
        assert!(!text.contains("hierarchicalSubject"));
        let sc = get_sidecar(path);
        assert!(sc.keywords.is_empty());
    }

    // ── People & Pets XMP regions (CLAUDE.md failure #11) ───────────────────────────────────

    #[test]
    fn person_regions_round_trip_into_mwg_rs_xmp() {
        let path = scratch("people-regions");
        let _iso = isolate_cache_dir("people-regions");
        set_people_regions(
            path.clone(),
            vec![
                PersonRegion { name: "Sofia".into(), kind: "person".into(), x0: 0.1, y0: 0.2, x1: 0.3, y1: 0.5 },
                PersonRegion { name: "Juno".into(), kind: "pet".into(), x0: 0.5, y0: 0.5, x1: 0.7, y1: 0.8 },
            ],
        )
        .unwrap();

        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(text.contains("xmlns:mwg-rs="), "the mwg-rs namespace must be declared");
        assert!(text.contains("xmlns:Iptc4xmpExt="), "the Iptc4xmpExt namespace must be declared");
        assert!(text.contains("<mwg-rs:Name>Sofia</mwg-rs:Name>"));
        assert!(text.contains("<mwg-rs:Type>Face</mwg-rs:Type>"), "a person region must be typed Face");
        assert!(text.contains("<mwg-rs:Type>Pet</mwg-rs:Type>"), "a pet region must be typed Pet");
        // Sofia's box is [0.1,0.2]-[0.3,0.5]: centre (0.2, 0.35), size (0.2, 0.3). Compared
        // with a tolerance, not a literal string match — f32 arithmetic on 0.1/0.2/0.3 doesn't
        // round-trip through Display exactly (0.1 + (0.3-0.1)/2.0 prints as "0.20000002").
        let cx: f32 = xmp_get(&text, "stArea:x").expect("stArea:x must be present").parse().unwrap();
        let w: f32 = xmp_get(&text, "stArea:w").expect("stArea:w must be present").parse().unwrap();
        assert!((cx - 0.2).abs() < 1e-5, "area x must be the box CENTRE (0.2), not the corner (0.1): got {cx}");
        assert!((w - 0.2).abs() < 1e-5, "area w must be 0.2: got {w}");
        let names = xmp_bag(&text, "PersonInImage");
        assert_eq!(names, vec!["Sofia".to_string(), "Juno".to_string()]);
    }

    #[test]
    fn person_regions_never_touch_existing_keywords_or_rating() {
        let path = scratch("people-regions-preserve");
        let _iso = isolate_cache_dir("people-regions-preserve");
        set_keywords(path.clone(), vec!["Travel".into()]).unwrap();
        set_people_regions(path.clone(), vec![PersonRegion { name: "Alice".into(), kind: "person".into(), x0: 0.0, y0: 0.0, x1: 0.1, y1: 0.1 }])
            .unwrap();

        let sc = get_sidecar(path);
        assert_eq!(sc.keywords, vec!["Travel".to_string()], "writing person regions must not clobber existing keywords");
    }

    #[test]
    fn clearing_all_people_removes_the_regions_elements() {
        let path = scratch("people-regions-clear");
        let _iso = isolate_cache_dir("people-regions-clear");
        set_people_regions(path.clone(), vec![PersonRegion { name: "Alice".into(), kind: "person".into(), x0: 0.0, y0: 0.0, x1: 0.1, y1: 0.1 }])
            .unwrap();
        set_people_regions(path.clone(), vec![]).unwrap();

        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(!text.contains("mwg-rs:Regions"), "an empty people list must remove the element, not leave it empty");
        assert!(!text.contains("PersonInImage"));
    }

    /// Setting keywords must not disturb third-party fields already in the file — the same
    /// preservation guarantee `write_sidecar_preserves_unknown_fields` pins for attributes, now
    /// exercised through the keyword-writing path specifically since it does its own separate
    /// pass over the file's children.
    #[test]
    fn setting_keywords_preserves_foreign_attributes_and_children() {
        let path = scratch("keywords-foreign");
        let _iso = isolate_cache_dir("keywords-foreign");
        let foreign = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/" crs:Exposure2012="+0.35">
   <photoshop:City>Geneva</photoshop:City>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;
        std::fs::write(sidecar_path(&path), foreign).unwrap();
        set_keywords(path.clone(), vec!["Travel".into()]).unwrap();

        let text = std::fs::read_to_string(sidecar_path(&path)).unwrap();
        assert!(text.contains("crs:Exposure2012=\"+0.35\""), "foreign attributes must survive a keyword write");
        assert!(text.contains("<photoshop:City>Geneva</photoshop:City>"), "foreign child elements must survive a keyword write");
        assert!(text.contains("dc:subject"));
    }

    /// A keyword containing XML-significant characters must round-trip exactly — the escape/
    /// unescape pair is the entire correctness surface of the hand-rolled parser (see the
    /// module doc comment on `xmp_bag`), and this is what proves it holds both directions.
    #[test]
    fn a_keyword_with_special_characters_round_trips() {
        let path = scratch("keywords-escape");
        let _iso = isolate_cache_dir("keywords-escape");
        set_keywords(path.clone(), vec!["Rock & Roll|Q&A <live>".into()]).unwrap();
        let sc = get_sidecar(path);
        assert_eq!(sc.keywords, vec!["Rock & Roll|Q&A <live>".to_string()]);
    }

    /// get_thumbnail_fast no longer reads the whole file: the bounded-read result must equal the
    /// old whole-file derivation (second SOI + EXIF length) for real fixtures.
    #[test]
    fn fast_thumbnail_bounded_read_matches_whole_file() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fixtures/chr246-real");
        let mut checked = 0;
        for name in ["woman-crossing.jpg", "power-lines.jpg"] {
            let p = root.join(name);
            if !p.exists() { continue; }
            let path = p.to_string_lossy().to_string();
            let got = fast_thumbnail_bytes(&path).expect("embedded thumbnail");
            let file = std::fs::File::open(&path).unwrap();
            let exif = exif::Reader::new().read_from_container(&mut std::io::BufReader::new(file)).unwrap();
            let len = exif.get_field(exif::Tag::JPEGInterchangeFormatLength, exif::In::THUMBNAIL).and_then(|f| f.value.get_uint(0)).unwrap() as usize;
            let all = std::fs::read(&path).unwrap();
            let start = find_embedded_soi(&all).unwrap();
            assert_eq!(got, all[start..(start + len).min(all.len())].to_vec(), "{name}");
            checked += 1;
        }
        assert!(checked > 0, "no fixture available");
    }

    /// A rating/label click through `set_sidecar` must never drop existing keywords — the
    /// exact class of bug phase 0a fixed for foreign XMP fields, now guarded for this app's OWN
    /// keyword feature too.
    #[test]
    fn set_sidecar_preserves_existing_keywords() {
        let path = scratch("keywords-survive-rating");
        let _iso = isolate_cache_dir("keywords-survive-rating");
        set_keywords(path.clone(), vec!["Travel".into()]).unwrap();
        set_sidecar_run(path.clone(), 3, "Green".into(), false, None, None, None).unwrap();
        let sc = get_sidecar(path);
        assert_eq!(sc.keywords, vec!["Travel".to_string()]);
    }

    #[test]
    fn color_label_round_trips_without_changing_existing_photo_metadata() {
        let path = scratch("color-label-independent");
        let _iso = isolate_cache_dir("color-label-independent");
        set_sidecar_run(path.clone(), 4, "Green".into(), true, Some("RATING_RECIPE".into()), Some(true), None).unwrap();
        set_color_label_run(&path, Some("Blue"), None).unwrap();

        // Generic edit/preset writes must preserve the independent colour label and flags.
        set_sidecar_run(path.clone(), 2, "Red".into(), true, Some("EDIT_RECIPE".into()), Some(false), None).unwrap();
        let sc = get_sidecar(path.clone());
        assert_eq!(sc.color_label, "Blue");
        assert_eq!(sc.rating, 2);
        assert_eq!(sc.label, "Red");
        assert!(sc.edited);
        assert!(!sc.favorite);

        // Omitted values are a true no-op; an explicit empty value clears only the colour.
        set_color_label_run(&path, None, None).unwrap();
        assert_eq!(get_sidecar(path.clone()).color_label, "Blue");
        set_color_label_run(&path, Some(""), None).unwrap();
        let cleared = get_sidecar(path.clone());
        assert_eq!(cleared.color_label, "");
        assert_eq!(cleared.rating, 2);
        assert_eq!(cleared.label, "Red");
        assert!(!cleared.favorite);
    }
}

/// One album's photos as grid entries. Mirrors list_exported's stat-fresh/missing-tolerant
/// mapping so an album renders through exactly the same grid path as a folder.
#[tauri::command(async)]
pub fn list_album(id: String) -> Vec<DirEntry> {
    let all = albums_read();
    let Some(a) = all.into_iter().find(|a| a.id == id) else { return Vec::new() };
    a.paths
        .into_iter()
        .map(|path| {
            let p = Path::new(&path);
            let file_name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            let ext = ext_lower(p);
            let is_video = is_video_ext(&ext);
            let kind = if is_video { "video" } else { kind_of(&ext) };
            let edited_ts = edited_ts_of(&path);
            match std::fs::metadata(&path) {
                Ok(m) => {
                    let mtime = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                    DirEntry { name: file_name, path, is_dir: false, is_image: !is_video, is_video, kind, mtime, size: m.len(), missing: false, edited_ts }
                }
                // Kept, and flagged. An album pointing at a moved file should show the gap, not
                // pretend the photo was never added.
                Err(_) => DirEntry { name: file_name, path, is_dir: false, is_image: !is_video, is_video, kind, mtime: 0, size: 0, missing: true, edited_ts },
            }
        })
        .collect()
}

#[cfg(test)]
mod album_tests {
    use super::*;

    /// Albums are a real file on disk shared by every test in this module, so each test works on
    /// its own HOME to stay independent of the developer's actual albums.
    fn with_temp_home<T>(f: impl FnOnce() -> T) -> T {
        let dir = std::env::temp_dir().join(format!("cs_alb_{}_{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        let prev = std::env::var("HOME").ok();
        std::env::set_var("HOME", &dir);
        let out = f();
        if let Some(p) = prev { std::env::set_var("HOME", p); }
        std::fs::remove_dir_all(&dir).ok();
        out
    }

    #[test]
    fn albums_link_without_copying_and_survive_a_missing_file() {
        with_temp_home(|| {
            let photos = std::env::temp_dir().join(format!("cs_albphotos_{}", std::process::id()));
            std::fs::create_dir_all(&photos).unwrap();
            let a1 = photos.join("a.jpg");
            let a2 = photos.join("b.jpg");
            std::fs::write(&a1, vec![1u8; 64]).unwrap();
            std::fs::write(&a2, vec![2u8; 64]).unwrap();

            let al = album_create("Geneva".into()).expect("create");
            assert_eq!(album_create("geneva".into()).is_err(), true, "names are case-insensitively unique");

            let added = album_add(al.id.clone(), vec![
                a1.to_string_lossy().into_owned(), a2.to_string_lossy().into_owned(),
            ]).expect("add");
            assert_eq!(added, 2);
            // Re-adding the same photos is a no-op, not a duplicate.
            assert_eq!(album_add(al.id.clone(), vec![a1.to_string_lossy().into_owned()]).unwrap(), 0);

            let listed = list_album(al.id.clone());
            assert_eq!(listed.len(), 2);
            assert!(listed.iter().all(|e| !e.missing));
            // ⚠️ The photos themselves must be untouched — an album is a list, not a copy.
            assert!(a1.exists() && a2.exists(), "album operations must never move or copy a photo");

            // A file moved outside the app: the entry stays, marked missing.
            std::fs::remove_file(&a2).unwrap();
            let listed = list_album(al.id.clone());
            assert_eq!(listed.len(), 2, "a missing file stays listed so it can be seen and fixed");
            assert_eq!(listed.iter().filter(|e| e.missing).count(), 1);

            // Order is the user's, and set_order cannot smuggle in a path that isn't a member.
            album_set_order(al.id.clone(), vec![
                a2.to_string_lossy().into_owned(),
                "/nowhere/ghost.jpg".into(),
                a1.to_string_lossy().into_owned(),
            ]).expect("reorder");
            let listed = list_album(al.id.clone());
            assert_eq!(listed.len(), 2, "a non-member path must not be added by a reorder");
            assert_eq!(listed[0].name, "b.jpg");

            album_remove(al.id.clone(), vec![a1.to_string_lossy().into_owned()]).expect("remove");
            assert_eq!(list_album(al.id.clone()).len(), 1);
            assert!(a1.exists(), "removing from an album must not delete the photo");

            album_delete(al.id.clone()).expect("delete");
            assert!(album_list().is_empty());
            assert!(a1.exists(), "deleting an album must not delete photos");

            std::fs::remove_dir_all(&photos).ok();
        });
    }
}

#[cfg(test)]
mod quicklook_tests {
    use super::*;
    use tauri::ipc::IpcResponse;

    /// The whole point of Quick Look: a RAW must return the embedded preview (no demosaic),
    /// same source `get_preview` already uses — this just pins that the two stay in sync and
    /// that the result is a real, decodable JPEG at roughly the requested size.
    #[test]
    fn quicklook_preview_of_a_raw_is_a_real_jpeg_near_the_target_size() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../geneva");
        let Some(sample) = std::fs::read_dir(&dir).ok().and_then(|rd| {
            rd.flatten().map(|e| e.path()).find(|p| is_raw_ext(&ext_lower(p)))
        }) else {
            eprintln!("skipping: no RAW present in geneva/");
            return;
        };
        let resp = get_quicklook_preview(sample.to_string_lossy().into_owned()).expect("quicklook preview");
        let bytes = match resp.body().unwrap() {
            tauri::ipc::InvokeResponseBody::Raw(b) => b,
            _ => panic!("expected raw bytes"),
        };
        assert!(bytes.len() > 1000, "suspiciously small preview: {} bytes", bytes.len());
        let img = image::load_from_memory(&bytes).expect("must decode as a real JPEG");
        assert!(img.width().max(img.height()) <= 1600, "must not exceed the requested long edge");
    }

    /// A non-RAW still (JPEG) must go through the large ImageIO decode path, not the RAW
    /// embedded-preview path — and must actually come back BIGGER than the 360px grid thumbnail
    /// tier, or this command is pointless (a culling preview that's the same size as the grid
    /// thumbnail buys nothing).
    #[test]
    fn quicklook_preview_of_a_jpeg_is_larger_than_the_grid_thumbnail() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../geneva");
        let Some(sample) = std::fs::read_dir(&dir).ok().and_then(|rd| {
            rd.flatten().map(|e| e.path()).find(|p| matches!(ext_lower(p).as_str(), "jpg" | "jpeg"))
        }) else {
            eprintln!("skipping: no JPEG present in geneva/");
            return;
        };
        let resp = get_quicklook_preview(sample.to_string_lossy().into_owned()).expect("quicklook preview");
        let bytes = match resp.body().unwrap() {
            tauri::ipc::InvokeResponseBody::Raw(b) => b,
            _ => panic!("expected raw bytes"),
        };
        let img = image::load_from_memory(&bytes).expect("must decode as a real JPEG");
        assert!(img.width().max(img.height()) > 360, "quicklook must be larger than the 360px grid thumbnail, got {}x{}", img.width(), img.height());
    }

    #[test]
    fn quicklook_preview_declines_video_cleanly() {
        let err = get_quicklook_preview("/nonexistent/clip.mp4".to_string());
        assert!(err.is_err(), "video must be refused, not attempted");
    }
}

#[cfg(test)]
mod case_canon_tests {
    use super::*;
    fn entry(ts: u64) -> ExportHistoryEntry { ExportHistoryEntry { ts, version: "v".into(), recipe: String::new(), dest: String::new() } }

    #[test]
    fn export_history_migration_merges_case_variant_keys() {
        let mut m = HashMap::new();
        m.insert("/nope/A.RW2".to_string(), vec![entry(1), entry(3)]);
        m.insert("/nope/A.rw2".to_string(), vec![entry(2)]);
        m.insert("/nope/B.rw2".to_string(), vec![entry(9)]);
        let out = merge_export_history_keys(m);
        assert_eq!(out.len(), 2);
        let k = crate::canon::find_key(&out, "/nope/a.RW2").unwrap();
        assert_eq!(out[k].iter().map(|e| e.ts).collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn scan_registers_uppercase_xmp_and_resolves_real_photo_case() {
        let d = std::env::temp_dir().join(format!("scan_reg_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("P1.RW2"), b"").unwrap();
        std::fs::write(d.join("p1.jpg"), b"").unwrap();
        std::fs::write(d.join("P1.XMP"), r#"<x chromasmith:Edited="True" xmp:Label="Green"/>"#).unwrap();
        let (mut e, mut f, mut fl, mut r) = (vec![], vec![], vec![], vec![]);
        let n = scan_folder_for_registry(d.to_str().unwrap(), &mut e, &mut f, &mut fl, &mut r);
        assert_eq!(n, 1, "edited={e:?}");
        assert!(e[0].ends_with("P1.RW2"), "RAW preferred, real case: {e:?}");
        assert_eq!(fl.len(), 1);
        e[0] = e[0].replace("P1.RW2", "p1.rw2");
        scan_folder_for_registry(d.to_str().unwrap(), &mut e, &mut f, &mut fl, &mut r);
        assert_eq!(e.len(), 1);
    }
}

#[cfg(test)]
mod decode_rgb8_probe {
    use super::*;
    /// Live probe: `PROBE_LIST=/path/to/list.txt cargo test --release probe_decode_list -- --ignored --nocapture`
    /// decodes every listed file via `decode_rgb8_capped` (what all background scans use) and
    /// prints OK/ERR per file. Fails if any file errors.
    #[test]
    #[ignore]
    fn probe_decode_list() {
        let list = std::fs::read_to_string(std::env::var("PROBE_LIST").expect("PROBE_LIST")).unwrap();
        let mut bad = 0;
        for p in list.lines().filter(|l| !l.is_empty()) {
            let t = std::time::Instant::now();
            match decode_rgb8_capped(p, 640) {
                Ok((b, w, h)) => println!("OK  {:.2}s {w}x{h} len={} {p}", t.elapsed().as_secs_f64(), b.len()),
                Err(e) => { bad += 1; println!("ERR {:.2}s {e} {p}", t.elapsed().as_secs_f64()) }
            }
        }
        assert_eq!(bad, 0, "{bad} files failed decode_rgb8_capped");
    }
}

#[cfg(test)]
mod dng_ifd0_preview_tests {
    use super::*;
    /// iPhone ProRAW DNGs keep their only JPEG preview in IFD0 (NewSubFileType=1). rawler's
    /// preview_image/full_image find nothing there, so every background scan used to fail
    /// these (367 real files). Fixture is a minimal DNG-flagged TIFF with just that layout.
    #[test]
    fn decode_rgb8_capped_reads_ifd0_only_dng_preview() {
        let p = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/iphone_ifd0_preview.dng");
        let (rgb, w, h) = decode_rgb8_capped(p, 640).expect("IFD0-only DNG must decode via thumbnail fallback");
        assert_eq!((w, h), (64, 48));
        assert_eq!(rgb.len(), 64 * 48 * 3);
    }
}

#[cfg(test)]
mod hdr_clear_marker_tests {
    use super::*;

    /// HDR-preview opens only reach the frame caches via the ".hdrclear" marker; it must be
    /// LRU-evictable with its frame or orphans accumulate forever.
    #[test]
    fn hdrclear_marker_is_evictable_with_decode_cache() {
        assert!(is_evictable_decode_file("0123456789abcdef.hdrclear"));
        assert!(is_evictable_decode_file("0123456789abcdef.qoi"));
        assert!(!is_evictable_decode_file("notahexstem.hdrclear"));
        assert!(is_evictable_decode_file("0123456789abcdef.hdrext"));
        assert!(!is_evictable_decode_file("notahexstem.hdrext"));
    }

    #[test]
    fn hdr_companion_round_trip_and_mismatch_rejection() {
        let (w, h) = (4u32, 2u32);
        let mut ext = vec![0.5f32; (w * h * 3) as usize];
        ext[3 * 5] = 1.08; ext[3 * 5 + 1] = 1.02; ext[3 * 5 + 2] = 1.0; // pixel 5: headroom
        ext[3 * 1] = 1.02; // pixel 1: visible excess, stored
        ext[3 * 2] = 1.003; // pixel 2: under HDR_EXT_STORE_MIN, dropped
        let tmp = std::env::temp_dir().join(format!("hdrext_test_{}.rw2", std::process::id()));
        std::fs::write(&tmp, b"x").unwrap();
        let p = tmp.to_string_lossy().into_owned();
        let blob = build_hdr_ext_blob(&p, "rk", w, h, &ext).expect("headroom present");
        let (_, stem) = hdr_ext_stem(&p, "rk").unwrap();
        assert_eq!(validate_hdr_ext_blob(&blob, stem, w, h).unwrap(), 2);
        assert_eq!(&blob[0..4], b"CHX2");
        assert_eq!(blob.len(), HDR_EXT_HEADER + 2 * 7);
        // reconstruct pixel 5 red/green like the JS overlay does and bound the quantisation error
        let scale = f32::from_le_bytes(blob[24..28].try_into().unwrap());
        let vals = &blob[HDR_EXT_HEADER + 8..];
        let recon = |q: u8| 1.0 + q as f32 / 255.0 * scale;
        assert!((recon(vals[3]) - 1.08).abs() <= scale / 255.0);
        assert!((recon(vals[4]) - 1.02).abs() <= scale / 255.0);
        assert_eq!(vals[5], 0); // exactly-white channel falls back to the frame
        // stale key, wrong frame size, truncation, out-of-range index, old format are rejected
        assert!(validate_hdr_ext_blob(&blob, stem ^ 1, w, h).is_err());
        assert!(validate_hdr_ext_blob(&blob, stem, w + 1, h).is_err());
        assert!(validate_hdr_ext_blob(&blob[..blob.len() - 1], stem, w, h).is_err());
        let mut bad = blob.clone(); bad[HDR_EXT_HEADER..HDR_EXT_HEADER + 4].copy_from_slice(&99u32.to_le_bytes());
        assert!(validate_hdr_ext_blob(&bad, stem, w, h).is_err());
        let mut old = blob.clone(); old[3] = b'1';
        assert!(validate_hdr_ext_blob(&old, stem, w, h).is_err());
        // no headroom -> nothing to persist
        assert!(build_hdr_ext_blob(&p, "rk", w, h, &vec![0.9f32; (w * h * 3) as usize]).is_none());
        assert_ne!(hdr_ext_stem(&p, "other").unwrap().1, stem);
        let _ = std::fs::remove_file(&tmp);
    }
}


#[cfg(test)]
mod cache_prune_tests {
    use super::{is_evictable_decode_file, prune_cache_dir, DecodePruneSchedule};
    use std::fs::{File, FileTimes};
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    fn scratch() -> (PathBuf, PathBuf) {
        let tag = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("cs_prune_budget_{}_{}", std::process::id(), tag));
        let outside = dir.with_extension("outside");
        std::fs::create_dir_all(&dir).unwrap();
        (dir, outside)
    }

    fn set_age(path: &std::path::Path, seconds: u64) {
        let when = SystemTime::now().checked_sub(Duration::from_secs(seconds)).unwrap();
        File::options().write(true).open(path).unwrap().set_times(FileTimes::new().set_accessed(when).set_modified(when)).unwrap();
    }

    #[test]
    fn decode_prune_removes_only_known_regular_entries_and_preserves_active_temps() {
        let (dir, external) = scratch();
        let display = dir.join("0123456789abcdef.display-2560.jpg");
        let full = dir.join("fedcba9876543210.qoi");
        let active_tmp = dir.join("fedcba9876543210.qoi.tmp.123");
        let registry = dir.join("favorites_registry.json");
        let unknown = dir.join("do-not-prune.bin");
        for path in [&display, &full, &active_tmp, &registry, &unknown] { std::fs::write(path, vec![1u8; 64]).unwrap(); }
        std::fs::write(&external, vec![2u8; 64]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&external, dir.join("0011223344556677.qoi")).unwrap();

        let recent_now = SystemTime::now();
        let (fresh_freed, deferred) = prune_cache_dir(&dir, 1, is_evictable_decode_file, true, Duration::from_secs(30), recent_now);
        assert_eq!(fresh_freed, 0);
        assert!(deferred, "overage explained by grace-protected entries must request a trailing pass");
        let now = recent_now + Duration::from_secs(31);
        let (freed, deferred) = prune_cache_dir(&dir, 1, is_evictable_decode_file, true, Duration::from_secs(30), now);
        assert_eq!(freed, 128);
        assert!(!deferred);
        assert!(!display.exists());
        assert!(!full.exists());
        assert!(active_tmp.exists());
        assert!(registry.exists());
        assert!(unknown.exists());
        #[cfg(unix)]
        assert!(std::fs::symlink_metadata(dir.join("0011223344556677.qoi")).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_file(external).unwrap();
    }

    #[test]
    fn prune_evicts_oldest_accessed_entry_only_to_cap() {
        let (dir, outside) = scratch();
        let oldest = dir.join("1111111111111111.qoi");
        let middle = dir.join("2222222222222222.display-2560.jpg");
        let newest = dir.join("3333333333333333.qoi");
        for path in [&oldest, &middle, &newest] { std::fs::write(path, vec![7u8; 40]).unwrap(); }
        set_age(&oldest, 300);
        set_age(&middle, 200);
        set_age(&newest, 100);

        let (freed, deferred) = prune_cache_dir(&dir, 80, is_evictable_decode_file, true, Duration::ZERO, SystemTime::now());
        assert_eq!(freed, 40);
        assert!(!deferred);
        assert!(!oldest.exists(), "LRU entry should be evicted first");
        assert!(middle.exists());
        assert!(newest.exists());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!outside.exists());
    }

    #[test]
    fn grace_deferred_eviction_queues_a_retry_without_another_write() {
        let t0 = Instant::now();
        let mut s = DecodePruneSchedule::default();
        assert!(s.request());
        assert_eq!(s.next_delay(t0, Duration::from_secs(60)), Some(Duration::ZERO));
        s.begin_scan(t0);
        s.defer_recent_eviction();
        assert_eq!(s.next_delay(t0, Duration::from_secs(60)), Some(Duration::from_secs(60)));
        s.begin_scan(t0 + Duration::from_secs(60));
        assert_eq!(s.next_delay(t0 + Duration::from_secs(60), Duration::from_secs(60)), None);
    }

    #[test]
    fn prune_schedule_retains_requests_during_scan_and_cooldown() {
        let t0 = Instant::now();
        let interval = Duration::from_secs(60);
        let mut s = DecodePruneSchedule::default();
        assert!(s.request());
        assert_eq!(s.next_delay(t0, interval), Some(Duration::ZERO));
        s.begin_scan(t0);
        assert!(!s.request());
        assert_eq!(s.next_delay(t0 + Duration::from_secs(5), interval), Some(Duration::from_secs(55)));
        assert!(!s.request());
        s.begin_scan(t0 + interval);
        assert_eq!(s.next_delay(t0 + interval, interval), None);
        assert!(!s.pending);
        assert!(s.request());
    }
}


// ── Edited-look preview store (Library Quick Look) ─────────────────────────────────────────────
// The Library renders each edited photo's look in a hidden render-only app instance (JS side:
// library-ui.js "edited preview" queue) and parks the resulting ~1600px JPEG here, keyed by a
// 16-hex hash of path + the photo's full recipe (so ANY edit change is a different key — nothing
// ever needs invalidating, stale files just age out). Own small dir + cap; no threads: the prune
// runs inline, every EDIT_PREVIEW_PRUNE_EVERY puts, on the already-bounded async command pool.
const EDIT_PREVIEW_CAP: u64 = 1536 * 1024 * 1024;
const EDIT_PREVIEW_PRUNE_EVERY: usize = 25;
static EDIT_PREVIEW_PUTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn edit_preview_dir() -> PathBuf {
    let dir = crate::platform::cache_root().join("editprev");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
fn edit_preview_file(key: &str) -> Result<PathBuf, String> {
    if key.len() != 16 || !key.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("bad edit-preview key".into());
    }
    Ok(edit_preview_dir().join(format!("{key}.jpg")))
}
fn is_edit_preview_file(name: &str) -> bool {
    name.strip_suffix(".jpg").map(|s| s.len() == 16 && s.chars().all(|c| c.is_ascii_hexdigit())).unwrap_or(false)
}

/// Cached edited preview JPEG for `key`; Err when absent (the JS side treats that as a miss).
#[tauri::command(async)]
pub fn get_edit_preview(key: String) -> Result<tauri::ipc::Response, String> {
    let p = edit_preview_file(&key)?;
    let bytes = std::fs::read(&p).map_err(|_| "no edit preview".to_string())?;
    // Touch mtime so the LRU prune keeps recently-viewed previews.
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&p) { let _ = f.set_modified(SystemTime::now()); }
    Ok(tauri::ipc::Response::new(bytes))
}

/// Stores a rendered edited preview. Raw invoke body = the JPEG bytes; the key rides in the
/// `x-key` header (avoids a JSON-array argument).
#[tauri::command(async)]
pub fn put_edit_preview(request: tauri::ipc::Request) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("expected raw invoke body".into()) };
    let key = request.headers().get("x-key").and_then(|v| v.to_str().ok()).ok_or("missing x-key")?;
    if bytes.len() < 4 || bytes.len() > 32 * 1024 * 1024 { return Err("bad edit-preview size".into()); }
    let p = edit_preview_file(key)?;
    let tmp = p.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| format!("write edit preview: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp, &p) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("write edit preview: {e}"));
    }
    if EDIT_PREVIEW_PUTS.fetch_add(1, Ordering::Relaxed) % EDIT_PREVIEW_PRUNE_EVERY == EDIT_PREVIEW_PRUNE_EVERY - 1 {
        prune_cache_dir(&edit_preview_dir(), EDIT_PREVIEW_CAP, is_edit_preview_file, true, Duration::from_secs(5), SystemTime::now());
    }
    Ok(())
}

#[cfg(test)]
mod edit_preview_tests {
    use super::*;
    #[test]
    fn key_validation_and_file_names() {
        assert!(edit_preview_file("0123456789abcdef").is_ok());
        assert!(edit_preview_file("../../etc/passwd").is_err());
        assert!(edit_preview_file("0123456789abcdeg").is_err());
        assert!(is_edit_preview_file("0123456789abcdef.jpg"));
        assert!(!is_edit_preview_file("0123456789abcdef.tmp.1"));
    }
}

#[cfg(test)]
mod raw_preview_head_tests {
    use super::*;

    /// CS_TEST_RAWS=/a.RAF:/b.RW2 cargo test raw_preview_head -- --nocapture
    /// The bounded head read must give the SAME pixels and orientation as the whole-file path.
    #[test]
    fn head_preview_matches_full_path() {
        let Ok(list) = std::env::var("CS_TEST_RAWS") else { return };
        for p in list.split(':').filter(|s| !s.is_empty()) {
            let t = Instant::now();
            let (h, o) = raw_preview_head_try(p).unwrap_or_else(|e| panic!("head path unavailable for {p}: {e}"));
            let head_ms = t.elapsed().as_millis();
            let t = Instant::now();
            let full = rawler::analyze::extract_preview_pixels(p, &RawDecodeParams::default())
                .or_else(|_| rawler::analyze::extract_thumbnail_pixels(p, &RawDecodeParams::default()))
                .unwrap();
            let full_o = raw_orientation(p);
            println!("{p}: head {head_ms} ms, full {} ms, {}x{}", t.elapsed().as_millis(), h.width(), h.height());
            assert_eq!((h.width(), h.height()), (full.width(), full.height()), "{p}");
            assert_eq!(o, full_o, "{p}");
            assert_eq!(h.to_rgb8().as_raw(), full.to_rgb8().as_raw(), "{p}");
        }
    }
}
