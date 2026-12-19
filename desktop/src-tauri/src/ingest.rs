// SD-card import: the step that currently forces a trip through Lightroom before Chromasmith ever
// sees a photo. library.rs can already browse and cull a folder that exists; nothing until now
// could GET the files off a card and into one.
//
// The behaviours here are the ones a card importer is actually judged on, and each is a deliberate
// choice rather than a default:
//
//  - **Never move, only copy.** The card is the only copy until the import is verified, and an
//    importer that deletes is an importer that can lose a shoot. Formatting the card is the
//    camera's job.
//  - **Verify every file by size after writing**, and treat a mismatch as a failed file rather
//    than a failed import — one unreadable file on a flaky card must not cost the other 400.
//  - **A second copy to another volume, written in the same pass** (Lightroom's "Make a Second
//    Copy To"). The point is that it happens BEFORE the card is reused, which is exactly when a
//    single-copy import is at its most fragile.
//  - **Skip files already imported**, matched on name + size, so re-inserting a card mid-shoot
//    imports only what is new instead of making 400 duplicates.
//  - **Sidecars travel with their photo.** A `.xmp` next to a RAW is the user's edits; leaving it
//    behind silently discards work. Same for Panasonic's `.rrdata`.
//
// Dates come from EXIF via library.rs's existing reader, NOT filesystem mtime: a card's mtimes are
// whatever the camera's clock and the copy program felt like, while DateTimeOriginal is when the
// photo was actually taken, which is what a date-based folder tree is meant to mean.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// Cancellation flags for active card-import jobs. Jobs are keyed so a late Cancel click can
/// never accidentally cancel a subsequent import.
#[derive(Default)]
pub struct IngestState(pub Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>);

/// A mounted volume that looks like a camera card.
#[derive(Serialize)]
pub struct Volume {
    pub name: String,
    pub path: String,
    /// True when a DCIM directory is present — the DCF standard every camera writes. Volumes
    /// without one are still listed (some cameras and card readers vary, and a user may want to
    /// import from a plain folder) but the UI defaults to the ones that have it.
    pub has_dcim: bool,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

/// One importable file found on a card.
///
/// ⚠️ Derives `Deserialize` (not just `Serialize`) because `ingest_run` now takes the
/// already-scanned list back from the frontend instead of re-walking the card itself — see
/// `ingest_run`'s doc comment. `kind` is `String` rather than `&'static str` for exactly that
/// reason: a value coming back from JSON can't borrow a `'static` lifetime.
#[derive(Serialize, Deserialize, Clone)]
pub struct CardFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub kind: String,
    /// EXIF capture date as "YYYY-MM-DD", or None when the file carries no readable date.
    pub date: Option<String>,
    /// Camera name for `{camera}` filename templates. Older payloads omit it.
    #[serde(default)]
    pub camera: Option<String>,
    /// Already present at the destination (same name and size) — pre-unchecked in the UI.
    /// Re-verified fresh in `ingest_run` against the destination chosen at import time, so a
    /// stale flag from the initial scan (if the user changed "Copy to" afterward) can't cause
    /// either a wrongly-skipped new photo or a wrongly-offered duplicate.
    pub duplicate: bool,
}

/// ⚠️ `rename_all = "camelCase"` is load-bearing, not cosmetic. Tauri v2's automatic
/// camelCase→snake_case conversion applies to TOP-LEVEL command arguments only — `options`
/// here arrives as an opaque JSON value that goes through plain serde, and the frontend sends
/// camelCase keys (`destRoot`, `backupRoot`, ...) inside it. Without this attribute,
/// `ingest_copy` rejects every call with "missing field `dest_root`" before `ingest_run` is
/// ever entered — see `ingest_options_deserialize_from_the_exact_ui_json` below, which
/// deserializes the literal JSON the UI sends rather than a hand-built struct, because a
/// hand-built struct is exactly what let this ship broken the first time.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestOptions {
    pub dest_root: String,
    /// Second copy written in the same pass; empty/None to skip.
    #[serde(default)]
    pub backup_root: Option<String>,
    /// Folder template under dest_root. Supported tokens: {YYYY} {MM} {DD} {YYYY-MM-DD}.
    /// Defaults to "{YYYY}/{YYYY-MM-DD}" — the layout Lightroom's default import uses.
    #[serde(default)]
    pub folder_template: Option<String>,
    /// Optional rename template. Tokens include {name} {date} {camera} {seq}; legacy date tokens remain.
    #[serde(default)]
    pub filename_template: Option<String>,
    /// First value substituted for `{seq}` / legacy `{n}`. Zero is valid.
    #[serde(default)]
    pub sequence_start: Option<u32>,
    #[serde(default)]
    pub skip_duplicates: bool,
    /// Absolute paths (as returned by scan_card) to import. Empty means everything scanned.
    #[serde(default)]
    pub only: Vec<String>,
    /// Optional IPTC/XMP fields from the selected saved import recipe.
    #[serde(default)]
    pub metadata: crate::library::ImportMetadata,
}

#[derive(Serialize, Clone)]
pub struct IngestProgress {
    #[serde(rename = "jobId")]
    pub job_id: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

#[derive(Serialize)]
pub struct IngestResult {
    /// True when cancellation stopped the import between files. The current file (including its
    /// sidecars and requested backup) is always allowed to finish before this is observed.
    pub cancelled: bool,
    pub copied: usize,
    /// Destination paths for primary files that were completely copied and verified. These
    /// remain valid if a later file is cancelled.
    pub completed_files: Vec<String>,
    /// Files deliberately NOT copied because `skip_duplicates` was on and they matched the
    /// destination. Distinct from `failed` on purpose — a skip is a decision, a failure is a
    /// problem. (The old `skipped` field conflated the two: it was computed as
    /// `total - copied`, so it silently reported FAILURE count while duplicates-skipped never
    /// surfaced anywhere at all.)
    pub duplicates_skipped: usize,
    /// Per-file failures, as "<name>: <reason>". The import continues past each one.
    pub failed: Vec<String>,
    pub dest_root: String,
    pub bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestNamePreview {
    pub source_path: String,
    pub source_name: String,
    pub duplicate: bool,
    pub skipped: bool,
    pub primary_path: Option<String>,
    pub backup_path: Option<String>,
}

const SIDECAR_EXTS: &[&str] = &["xmp", "rrdata"];

/// A point-in-time observation used by watched-folder capture before handing a file to the
/// existing ingest pipeline. Filesystem notifications are hints, not proof that a camera has
/// finished writing: callers must observe the same size and modification time for the configured
/// settling interval before treating a candidate as ready. This is transient in-process state;
/// the durable watcher/job owner records completion identity separately. This value owns no queue.
#[derive(Debug, Clone)]
pub(crate) struct FileObservation {
    pub size: u64,
    pub modified: SystemTime,
    observed_at: Instant,
}

/// Stable source identity for de-duplication across watcher events. Include the normalized full
/// path as well as size and mtime: cameras commonly reuse names such as `IMG_0001.JPG`, and a
/// name-only key would incorrectly suppress a later capture. Content hashing is intentionally
/// left to the durable ingest job, where completed identity can be recorded atomically.
pub(crate) fn source_identity(path: &Path, observation: &FileObservation) -> String {
    let normalized = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    format!(
        "{}\0{}\0{:?}",
        normalized.to_string_lossy(),
        observation.size,
        observation.modified
    )
}

/// True only when two successful metadata observations refer to the same file state.
pub(crate) fn observation_is_stable(
    previous: &FileObservation,
    current: &FileObservation,
    settle_for: Duration,
) -> bool {
    previous.size == current.size
        && previous.modified == current.modified
        && current
            .observed_at
            .saturating_duration_since(previous.observed_at)
            >= settle_for
}

fn observe_file(path: &Path) -> std::io::Result<FileObservation> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "watched candidate is not a regular file",
        ));
    }
    Ok(FileObservation {
        size: metadata.len(),
        modified: metadata.modified()?,
        observed_at: Instant::now(),
    })
}

#[cfg_attr(not(test), allow(dead_code))]
/// Capture the stable-file helper contract while keeping watcher orchestration in the durable
/// job implementation. `None` means the path is absent, non-file, or not yet readable.
pub(crate) fn stable_candidate(
    path: &Path,
    previous: Option<&FileObservation>,
    settle_for: Duration,
) -> Option<(FileObservation, String)> {
    let current = observe_file(path).ok()?;
    let prior = previous?;
    observation_is_stable(prior, &current, settle_for)
        .then(|| (current.clone(), source_identity(path, &current)))
}

fn ext_lower(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Media the app can actually open. Delegates to formats::media_kind (the single source of
/// truth — see that module's doc comment) plus video, which media_kind doesn't classify.
/// Sidecars are deliberately NOT here: they ride along with their photo rather than being
/// importable alone.
pub(crate) fn media_kind(ext: &str) -> Option<&'static str> {
    if crate::formats::is_video_ext(ext) {
        return Some("video");
    }
    match crate::formats::media_kind(ext) {
        "" => None,
        k => Some(k),
    }
}

/// Lists mounted volumes. macOS mounts everything removable under /Volumes; the boot disk is
/// excluded by checking which volume "/" lives on rather than by name-matching "Macintosh HD",
/// which is user-renameable and localised.
#[tauri::command(async)]
pub fn list_volumes() -> Result<Vec<Volume>, String> {
    let mut out = Vec::new();
    for p in crate::platform::list_removable()? {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| p.to_string_lossy().into_owned());
        if name.starts_with('.') {
            continue;
        }
        let (total_bytes, free_bytes) = crate::platform::disk_bytes(&p);
        out.push(Volume {
            has_dcim: p.join("DCIM").is_dir(),
            name,
            path: p.to_string_lossy().into_owned(),
            total_bytes,
            free_bytes,
        });
    }
    out.sort_by(|a, b| b.has_dcim.cmp(&a.has_dcim).then(a.name.cmp(&b.name)));
    Ok(out)
}

/// EXIF capture date as "YYYY-MM-DD".
///
/// ⚠️ Falls back to filesystem mtime ONLY when there is no EXIF date at all (video, mostly — this
/// app has no MP4 metadata reader, and adding an ffmpeg dependency to learn a folder name would be
/// absurd). A wrong-but-plausible date is worse than an obviously-missing one everywhere else.
///
/// RAW files go through `raw_exif_date_fast` below, NOT `library::read_meta_public` — measured on
/// a real SD card: 800 files in 10 minutes (~750ms/file), traced with `sample` to
/// `rawler::rawsource::RawSource::new`, which memory-maps the file with `.populate()` PLUS
/// `Advice::WillNeed`/`Sequential` — that forces the OS to eagerly read the ENTIRE file (a 20-30MB
/// RW2) off a slow USB card reader just to pull one EXIF date string. `read_meta_public` is still
/// exactly right for the Library's own metadata panel (opened once per photo you're actually
/// looking at, where the accuracy of every field — lens, maker notes — from having the full file
/// is worth it); a bulk card scan of thousands of files is a completely different cost profile.
fn capture_date(path: &str) -> Option<String> {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    // Both branches produce raw EXIF-format date STRINGS ("YYYY:MM:DD HH:MM:SS..."); this common
    // tail normalizes either one to "YYYY-MM-DD" — kept in one place so the two paths can't drift
    // into returning differently-shaped dates.
    let raw = if crate::formats::is_raw_ext(&ext) {
        raw_exif_date_fast(path)
    } else {
        crate::library::read_meta_public(path).date
    };
    let d = raw?;
    let head: String = d.chars().take(10).collect();
    if head.len() == 10 && head.chars().filter(|c| c.is_ascii_digit()).count() == 8 {
        return Some(head.replace(':', "-"));
    }
    None
}

/// Reads a TIFF-based RAW's DateTimeOriginal via SEEK + small bounded reads on a plain
/// `std::fs::File` — no mmap, no full-file read, regardless of where in the file the EXIF IFD
/// actually lives. This is the same technique real fast card-import tools use (exiftool seeks
/// straight to the IFD offsets it needs rather than reading a file sequentially; Photo Mechanic's
/// documented speed comes from reading only the header, never the whole RAW — see this fix's
/// commit message for sources). RW2/DNG/CR2/NEF/ARW/ORF are all TIFF-structured containers: byte
/// order marker + IFD0 offset at a fixed location, then a normal IFD chain from there — reading
/// this way costs a few hundred bytes total per file, independent of file size.
///
/// Deliberately conservative: any structural surprise (a tag pointing outside what a sane IFD
/// entry could mean, an unreadable seek, a non-ASCII date) returns None rather than guessing —
/// `capture_date` already falls back to file mtime, which is the existing, accepted behavior for
/// "no readable EXIF date", not a new failure mode introduced here.
fn raw_exif_date_fast(path: &str) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr).ok()?;
    let le = match &hdr[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None, // not a TIFF-family container at all
    };
    let u16_at = |b: &[u8]| -> u16 { if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) } };
    let u32_at = |b: &[u8]| -> u32 { if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) } };
    let file_len = f.metadata().ok()?.len();
    // Bytes 2-3 are a "magic" version field (42 for standard TIFF; Panasonic RW2 uses its own
    // value here) — deliberately NOT checked, since the byte-order marker + IFD0 offset are what
    // every TIFF-family reader (including RW2-aware ones) actually relies on structurally.
    let ifd0_off = u32_at(&hdr[4..8]) as u64;

    // Reads one IFD's IMAGE tags, returns (map of tag -> (type, count, value_or_offset_bytes),
    // next_ifd_offset). Bounded: refuses to read an ridiculous entry count (a corrupt/foreign
    // file might report garbage) rather than allocating unbounded memory for it.
    let read_ifd = |f: &mut std::fs::File, offset: u64| -> Option<(Vec<(u16, u16, u32, [u8; 4])>, u64)> {
        if offset + 2 > file_len { return None; }
        f.seek(SeekFrom::Start(offset)).ok()?;
        let mut cnt_b = [0u8; 2];
        f.read_exact(&mut cnt_b).ok()?;
        let count = u16_at(&cnt_b) as u64;
        if count == 0 || count > 512 { return None; } // a real IFD0/ExifIFD has a few dozen entries at most
        let entries_len = count * 12;
        if offset + 2 + entries_len + 4 > file_len { return None; }
        let mut buf = vec![0u8; entries_len as usize];
        f.read_exact(&mut buf).ok()?;
        let mut entries = Vec::with_capacity(count as usize);
        for chunk in buf.chunks_exact(12) {
            let tag = u16_at(&chunk[0..2]);
            let typ = u16_at(&chunk[2..4]);
            let cnt = u32_at(&chunk[4..8]);
            let val = [chunk[8], chunk[9], chunk[10], chunk[11]];
            entries.push((tag, typ, cnt, val));
        }
        let mut next_b = [0u8; 4];
        f.read_exact(&mut next_b).ok()?;
        Some((entries, u32_at(&next_b) as u64))
    };

    let (ifd0, _next) = read_ifd(&mut f, ifd0_off)?;
    const TAG_EXIF_IFD: u16 = 0x8769;
    const TAG_DATE_TIME: u16 = 0x0132; // IFD0 fallback ("last modified", not ideal but better than mtime)
    const TAG_DATE_TIME_ORIGINAL: u16 = 0x9003;
    const TYPE_ASCII: u16 = 2;

    let read_ascii_field = |f: &mut std::fs::File, typ: u16, count: u32, val: [u8; 4]| -> Option<String> {
        if typ != TYPE_ASCII || count < 19 || count > 64 { return None; } // "YYYY:MM:DD HH:MM:SS\0" = 20
        let data = if count <= 4 {
            val[..count as usize].to_vec()
        } else {
            let off = u32_at(&val) as u64;
            if off + count as u64 > file_len { return None; }
            f.seek(SeekFrom::Start(off)).ok()?;
            let mut s = vec![0u8; count as usize];
            f.read_exact(&mut s).ok()?;
            s
        };
        let s = String::from_utf8_lossy(&data);
        let s = s.trim_end_matches('\0').trim();
        if s.len() >= 19 { Some(s[..19].to_string()) } else { None }
    };

    // Prefer the real Exif SubIFD's DateTimeOriginal; fall back to IFD0's plain DateTime tag.
    if let Some(&(_, _, cnt, val)) = ifd0.iter().find(|e| e.0 == TAG_EXIF_IFD) {
        if cnt == 1 {
            let exif_off = u32_at(&val) as u64;
            if let Some((exif_ifd, _)) = read_ifd(&mut f, exif_off) {
                if let Some(&(_, typ, cnt, val)) = exif_ifd.iter().find(|e| e.0 == TAG_DATE_TIME_ORIGINAL) {
                    if let Some(d) = read_ascii_field(&mut f, typ, cnt, val) { return Some(d); }
                }
            }
        }
    }
    if let Some(&(_, typ, cnt, val)) = ifd0.iter().find(|e| e.0 == TAG_DATE_TIME) {
        if let Some(d) = read_ascii_field(&mut f, typ, cnt, val) { return Some(d); }
    }
    None
}

fn mtime_date(path: &Path) -> Option<String> {
    let secs = std::fs::metadata(path).ok()?.modified().ok()?
        .duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(civil_from_days(secs.div_euclid(86_400)))
}

/// Days-since-epoch → "YYYY-MM-DD", via Howard Hinnant's civil_from_days. Written out rather than
/// pulling in `chrono` for one conversion; it is exact for all dates this will ever see.
fn civil_from_days(z: i64) -> String {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[derive(Serialize, Clone)]
pub struct ScanProgress {
    pub scanned: usize,
    pub current: String,
}

/// Recursively finds importable media. Walks the whole volume rather than only DCIM/ so a card
/// with a non-standard layout (or a plain folder of files) still works.
///
/// ⚠️ Per-file EXIF reads (`capture_date`) on a real card of thousands of RAWs make this
/// genuinely slow — measured hanging the entire UI for minutes on a real SD card with no
/// feedback, because a plain sync `#[tauri::command]` was being invoked in a way that blocked the
/// WKWebView's own main thread rather than running off it (confirmed via `sample`: the OS main
/// thread's own stack was inside this walk, not idle). Async + `spawn_blocking` moves the walk
/// onto Tauri's async runtime's blocking pool instead, and periodic `scan-progress` events (same
/// pattern as `ingest-progress` below) give the UI something to show instead of a frozen dialog.
#[tauri::command]
pub async fn scan_card(app: tauri::AppHandle, path: String, dest_root: Option<String>) -> Result<Vec<CardFile>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        scan_card_run_with(path, dest_root, &mut |p| { let _ = app.emit("scan-progress", p); }, Some(&catalog_lookup(&app)))
    })
    .await
    .map_err(|e| format!("scan_card task panicked: {e}"))?
}

/// The walk itself, minus the AppHandle — split out for the same reason `ingest_run` was split
/// from `ingest_copy` (see that doc comment): the AppHandle is the only thing standing between
/// this logic and a test, and a real SD card's file layout is exactly the part worth testing
/// against real files rather than reasoning about.
pub fn scan_card_run(path: String, dest_root: Option<String>, progress: &mut dyn FnMut(ScanProgress)) -> Result<Vec<CardFile>, String> {
    scan_card_run_with(path, dest_root, progress, None)
}
fn scan_card_run_with(path: String, dest_root: Option<String>, progress: &mut dyn FnMut(ScanProgress), lookup: Option<CatalogLookup>) -> Result<Vec<CardFile>, String> {
    let root = PathBuf::from(&path);
    if !root.is_dir() {
        return Err(format!("not a folder: {path}"));
    }
    let mut files = Vec::new();
    let mut stack = vec![root];
    let mut scanned = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue; // .Spotlight-V100, ._AppleDouble stubs, etc
            }
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let Some(kind) = media_kind(&ext_lower(&p)) else { continue };
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let ps = p.to_string_lossy().into_owned();
            let date = capture_date(&ps).or_else(|| mtime_date(&p));
            // Camera is loaded lazily by the import preview only when the user writes a
            // `{camera}` token; parsing every RAW merely to fill an unused template token made
            // the initial card scan needlessly expensive.
            let camera = None;
            files.push(CardFile { path: ps, name: name.clone(), size, kind: kind.to_string(), date, camera, duplicate: false });
            scanned += 1;
            // Every 20 files, not every file — this loop is already the bottleneck, so the
            // event-emit overhead itself shouldn't compete with it for a fast local folder.
            if scanned % 20 == 0 {
                progress(ScanProgress { scanned, current: name });
            }
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));

    // Preserve the name/size fast path; renamed copies use bounded content matching.
    if let Some(dest) = dest_root.filter(|d| !d.is_empty()) {
        let existing = index_for(Path::new(&dest), &DupScope::of(&files), lookup);
        for (i, f) in files.iter_mut().enumerate() {
            // Name+size only. Content matching of renamed copies hashes dest candidates (a
            // 200k-file library has tens of thousands of same-size RW2s) and stalled the dialog;
            // ingest_run re-checks by content at copy time.
            f.duplicate = existing.names.get(&f.name.to_lowercase()).is_some_and(|&sz| sz == f.size);
            // keep the dialog moving.
            if i % 20 == 0 {
                progress(ScanProgress { scanned, current: f.name.clone() });
            }
        }
    }
    progress(ScanProgress { scanned, current: String::new() });
    Ok(files)
}

/// Preserve name/size lookup; detect renamed copies with cached streaming hashes of
/// only same-size, same-extension candidates. Symlinks do not expand this scan.
#[derive(Default)]
struct DestinationIndex {
    names: std::collections::HashMap<String, u64>,
    candidates: std::collections::HashMap<(u64, String), Vec<PathBuf>>,
    hashes: std::collections::HashMap<PathBuf, Option<blake3::Hash>>,
}
pub(crate) fn media_hash(path: &Path) -> Option<blake3::Hash> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hash = blake3::Hasher::new();
    hash.update_reader(&mut file).ok()?;
    Some(hash.finalize())
}
#[cfg(test)]
thread_local! { static SIG_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
/// Cheap signature: size-bound hash of the first and last 64 KB. Same-size RAWs (fixed-size RW2)
/// almost never collide here, so full-file hashing only happens for real duplicate candidates.
fn media_sig(path: &Path) -> Option<blake3::Hash> {
    use std::io::{Read, Seek, SeekFrom};
    #[cfg(test)]
    SIG_READS.with(|c| c.set(c.get() + 1));
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let mut hash = blake3::Hasher::new();
    let mut buf = vec![0u8; 65536];
    let n = file.read(&mut buf).ok()?;
    hash.update(&buf[..n]);
    if len > 131072 {
        file.seek(SeekFrom::Start(len - 65536)).ok()?;
        file.read_exact(&mut buf).ok()?;
        hash.update(&buf);
    }
    Some(hash.finalize())
}
impl DestinationIndex {
    fn is_duplicate(&mut self, file: &CardFile) -> bool {
        if self.names.get(&file.name.to_lowercase()).is_some_and(|&size| size == file.size) { return true; }
        let key = (file.size, ext_lower(Path::new(&file.name)));
        let Some(paths) = self.candidates.get(&key) else { return false };
        let Some(source_sig) = media_sig(Path::new(&file.path)) else { return false };
        let mut source_full: Option<Option<blake3::Hash>> = None;
        paths.iter().any(|path| {
            let sig = self.hashes.entry(path.clone()).or_insert_with(|| media_sig(path));
            if *sig != Some(source_sig) { return false; }
            // Large files (RAW/video): a matching size + head/tail signature is trusted, as in the scan.
            // Full-hashing both copies of every already-imported 30 MB RAW made the pre-copy
            // re-check read ~60 MB per file off the card (20+ min for 6k files, with no progress).
            if file.size > 4 * 1024 * 1024 { return true; }
            let src = *source_full.get_or_insert_with(|| media_hash(Path::new(&file.path)));
            src.is_some() && src == media_hash(path)
        })
    }
}
/// What the selected import files can possibly match. The destination walk keeps only entries a
/// selected file could collide with (same name, or same size for renamed-copy detection), so a
/// 60k-file library no longer fills a map and hash-candidate lists with rows nothing will query.
struct DupScope {
    names: std::collections::HashSet<String>,
    sizes: std::collections::HashSet<u64>,
}
impl DupScope {
    fn of(files: &[CardFile]) -> Self {
        DupScope { names: files.iter().map(|f| f.name.to_lowercase()).collect(), sizes: files.iter().map(|f| f.size).collect() }
    }
}
/// Optional fast path: an indexed catalog lookup standing in for the destination walk.
type CatalogLookup<'a> = &'a dyn Fn(&Path, &DupScope) -> Option<DestinationIndex>;
fn index_for(dest: &Path, scope: &DupScope, lookup: Option<CatalogLookup>) -> DestinationIndex {
    lookup.and_then(|f| f(dest, scope)).unwrap_or_else(|| index_destination(dest, scope))
}
fn catalog_lookup(app: &tauri::AppHandle) -> impl Fn(&Path, &DupScope) -> Option<DestinationIndex> + '_ {
    move |dest, scope| {
        use tauri::Manager;
        let state = app.try_state::<crate::catalog::CatalogState>()?;
        let t = Instant::now();
        let hits = crate::catalog::known_files_in_dir(&state, dest, &scope.names, &scope.sizes)?;
        crate::diag::log("info", format!("DUP_LOOKUP catalog hits={} selected_names={} ms={}", hits.len(), scope.names.len(), t.elapsed().as_millis()));
        let mut index = DestinationIndex::default();
        for (path, name, size) in hits {
            if scope.names.contains(&name) { index.names.insert(name, size); }
            index.candidates.entry((size, ext_lower(&path))).or_default().push(path);
        }
        Some(index)
    }
}
fn index_destination(dest: &Path, scope: &DupScope) -> DestinationIndex {
    let mut index = DestinationIndex::default();
    let mut stack = vec![dest.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() { stack.push(p); }
            else if kind.is_file() && media_kind(&ext_lower(&p)).is_some() {
                let Ok(metadata) = entry.metadata() else { continue };
                let name = entry.file_name().to_string_lossy().to_lowercase();
                let size = metadata.len();
                let name_hit = scope.names.contains(&name);
                let size_hit = scope.sizes.contains(&size);
                if name_hit { index.names.insert(name, size); }
                if size_hit { index.candidates.entry((size, ext_lower(&p))).or_default().push(p); }
            }
        }
    }
    index
}

/// Expands {YYYY} {MM} {DD} {YYYY-MM-DD} against a "YYYY-MM-DD" date.
fn expand_folder(template: &str, date: &str) -> String {
    let (y, m, d) = (&date[0..4], &date[5..7], &date[8..10]);
    template
        .replace("{YYYY-MM-DD}", date)
        .replace("{YYYY}", y)
        .replace("{MM}", m)
        .replace("{DD}", d)
}

/// Expands a filename template. `{name}` is the original stem, `{n}` a 1-based counter.
/// The extension is always preserved — a rename that changes it would break the decoder choice.
pub(crate) fn validate_filename_template(template: &str) -> Result<(), String> {
    if template.contains('/') || template.contains('\\') || template.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')) {
        return Err("filename template must produce a single safe filename".into());
    }
    let supported = ["name", "date", "camera", "seq", "YYYY-MM-DD", "YYYY", "MM", "DD", "n"];
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let close = rest.find('}').ok_or("filename template has an unclosed token")?;
        let token = &rest[..close];
        if !supported.contains(&token) { return Err(format!("unsupported filename token {{{token}}}")); }
        rest = &rest[close + 1..];
    }
    if rest.contains('}') { return Err("filename template has a closing brace without an opening brace".into()); }
    Ok(())
}

pub(crate) fn validate_generated_filename(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\\')
        || name.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')) {
        return Err("template produces an invalid filename".into());
    }
    Ok(())
}

fn safe_filename_part(value: &str) -> String {
    value.chars().map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect::<String>().trim().trim_matches('.').to_string()
}

pub(crate) fn expand_filename(template: &str, stem: &str, date: &str, camera: &str, n: usize) -> String {
    let parts: Vec<&str> = date.split('-').collect();
    let y = parts.first().copied().unwrap_or("");
    let m = parts.get(1).copied().unwrap_or("");
    let d = parts.get(2).copied().unwrap_or("");
    template
        .replace("{name}", stem)
        .replace("{date}", date)
        .replace("{camera}", &safe_filename_part(camera))
        .replace("{seq}", &format!("{n:04}"))
        .replace("{YYYY-MM-DD}", date)
        .replace("{YYYY}", y)
        .replace("{MM}", m)
        .replace("{DD}", d)
        .replace("{n}", &format!("{n:04}"))
}

fn generated_output_name(f: &CardFile, options: &IngestOptions, sequence: usize) -> Result<String, String> {
    let date = f.date.as_deref().unwrap_or("");
    let src = Path::new(&f.path);
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let ext = src.extension().and_then(|s| s.to_str()).unwrap_or("");
    match options.filename_template.as_deref().filter(|t| !t.is_empty()) {
        Some(tpl) => {
            let base = expand_filename(tpl, stem, date, f.camera.as_deref().unwrap_or(""), sequence);
            validate_generated_filename(&base)?;
            Ok(if ext.is_empty() { base } else { format!("{base}.{ext}") })
        }
        None => Ok(f.name.clone()),
    }
}

pub(crate) fn planned_unique_dest(dir: &Path, name: &str, reserved: &mut std::collections::HashSet<String>) -> PathBuf {
    let base = Path::new(name);
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("export").to_string();
    let ext = base.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
    let mut dest = dir.join(name);
    let mut n = 2;
    loop {
        let key = dest.to_string_lossy().to_lowercase();
        if !dest.exists() && !reserved.contains(&key) {
            reserved.insert(key);
            return dest;
        }
        let alt = if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") };
        dest = dir.join(alt);
        n += 1;
    }
}

fn preview_names(files: Vec<CardFile>, options: IngestOptions, duplicate_root: Option<String>, lookup: Option<CatalogLookup>) -> Result<Vec<IngestNamePreview>, String> {
    if let Some(template) = options.filename_template.as_deref().filter(|t| !t.is_empty()) {
        validate_filename_template(template)?;
    }
    let primary_root = PathBuf::from(&options.dest_root);
    if options.dest_root.is_empty() { return Err("no destination chosen".into()); }
    let trust_duplicate_flags = duplicate_root.as_deref() == Some(options.dest_root.as_str());
    let backup_root = options.backup_root.clone().filter(|s| !s.is_empty()).map(PathBuf::from);
    let folder_tpl = options.folder_template.as_deref().unwrap_or("{YYYY}/{YYYY-MM-DD}");
    let mut primary_reserved = std::collections::HashSet::new();
    let mut backup_reserved = std::collections::HashSet::new();
    let only: std::collections::HashSet<&str> = options.only.iter().map(String::as_str).collect();
    let selected: Vec<_> = files.into_iter()
        .filter(|f| only.is_empty() || only.contains(f.path.as_str()))
        .collect();
    let mut duplicate_index = if trust_duplicate_flags { None } else { Some(index_for(&primary_root, &DupScope::of(&selected), lookup)) };
    let mut rows = Vec::with_capacity(selected.len());
    let mut sequence = 0usize;
    for f in selected {
        let duplicate = if trust_duplicate_flags {
            f.duplicate
        } else {
            duplicate_index.as_mut().is_some_and(|index| index.is_duplicate(&f))
        };
        let skipped = options.skip_duplicates && duplicate;
        if skipped {
            rows.push(IngestNamePreview { source_path: f.path, source_name: f.name, duplicate, skipped, primary_path: None, backup_path: None });
            continue;
        }
        let number = options.sequence_start.unwrap_or(1).saturating_add(sequence as u32) as usize;
        sequence += 1;
        let out_name = generated_output_name(&f, &options, number)?;
        let date = f.date.as_deref().unwrap_or("0000-00-00");
        let folder = expand_folder(folder_tpl, date);
        let primary = planned_unique_dest(&primary_root.join(&folder), &out_name, &mut primary_reserved);
        let backup = backup_root.as_ref().map(|root| planned_unique_dest(&root.join(&folder), &out_name, &mut backup_reserved));
        rows.push(IngestNamePreview {
            source_path: f.path, source_name: f.name, duplicate, skipped,
            primary_path: Some(primary.to_string_lossy().into_owned()),
            backup_path: backup.map(|p| p.to_string_lossy().into_owned()),
        });
    }
    Ok(rows)
}

#[tauri::command]
pub async fn ingest_preview(app: tauri::AppHandle, files: Vec<CardFile>, options: IngestOptions, duplicate_root: Option<String>) -> Result<Vec<IngestNamePreview>, String> {
    tauri::async_runtime::spawn_blocking(move || preview_names(files, options, duplicate_root, Some(&catalog_lookup(&app))))
        .await.map_err(|e| format!("ingest_preview task panicked: {e}"))?
}

/// Copies one file and verifies the result by size, removing a partial write so a failed copy can
/// never leave a truncated file that later looks importable.
pub(crate) fn copy_verified(src: &Path, dest: &Path) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let expect = std::fs::metadata(src).map_err(|e| format!("stat source: {e}"))?.len();
    if let Err(e) = std::fs::copy(src, dest) {
        // `copy` may have created/truncated the destination before the write failed (for example,
        // a card was ejected mid-read). Never leave that partial file looking importable.
        let _ = std::fs::remove_file(dest);
        return Err(format!("copy: {e}"));
    }
    let got = match std::fs::metadata(dest) {
        Ok(metadata) => metadata.len(),
        Err(e) => {
            let _ = std::fs::remove_file(dest);
            return Err(format!("stat copy: {e}"));
        }
    };
    if got != expect {
        let _ = std::fs::remove_file(dest);
        return Err(format!("size mismatch after copy ({got} vs {expect} bytes)"));
    }
    Ok(got)
}

/// Sidecars sharing a photo's stem, in the same directory (`.xmp`, `.rrdata` — including
/// Panasonic's `NAME.RW2.rrdata` double extension).
pub(crate) fn sidecars_for(src: &Path) -> Vec<PathBuf> {
    let Some(dir) = src.parent() else { return Vec::new() };
    let Some(stem) = src.file_stem().and_then(|s| s.to_str()) else { return Vec::new() };
    let full = src.file_name().and_then(|s| s.to_str()).unwrap_or("");
    let mut out = Vec::new();
    for ext in SIDECAR_EXTS {
        for candidate in [dir.join(format!("{stem}.{ext}")), dir.join(format!("{full}.{ext}"))] {
            if candidate.is_file() && !out.contains(&candidate) {
                out.push(candidate);
            }
        }
    }
    out
}

/// Copies the sidecars paired to `src` beside its final destination path. Reused for the primary
/// and optional second copy so XMP/rrdata follow the photo consistently through renaming.
pub(crate) fn copy_sidecars_to(src: &Path, dest: &Path) -> Vec<(String, String)> {
    let Some(dir) = dest.parent() else { return Vec::new() };
    let source_stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let source_ext = src.extension().and_then(|s| s.to_str()).unwrap_or("");
    let dest_stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("photo");
    let mut failures = Vec::new();
    for side in sidecars_for(src) {
        let side_ext = ext_lower(&side);
        // Panasonic writes NAME.RW2.rrdata, so preserve the doubled form.
        let side_name = if side.file_stem().and_then(|s| s.to_str()) == Some(&format!("{source_stem}.{source_ext}")) {
            format!("{dest_stem}.{source_ext}.{side_ext}")
        } else {
            format!("{dest_stem}.{side_ext}")
        };
        if let Err(e) = copy_verified(&side, &dir.join(&side_name)) {
            failures.push((side_name, e));
        }
    }
    failures
}

/// Copies the selected files into a date-organised tree, optionally to a second volume too,
/// emitting `ingest-progress` events as it goes.
///
/// ⚠️ Takes the frontend's own `scan_card` result rather than a source path to re-scan. Before
/// this, `ingest_run` called `scan_card` internally — so every card file's EXIF got read AND
/// the whole destination tree got walked TWICE per import: once for the modal's preview, once
/// again here. The card-side EXIF read is the expensive half (a RAW's metadata read is real
/// I/O); the destination-side duplicate check is re-run anyway, fresh, because it's cheap and
/// because the user can change "Copy to" in the modal after the initial scan — trusting a
/// stale `duplicate` flag from a different destination would be wrong, not just slow.
///
/// ⚠️ Every per-file failure is collected and the loop continues — the same lesson exportFX()'s
/// per-photo try/catch encodes (CLAUDE.md §4): one bad file on a flaky card must not discard the
/// hundreds that copied fine before it.
// ⚠️ Bug #3 (Chromasmith N3/N4 postmortem): this was a plain sync `#[tauri::command]` copying
// potentially many gigabytes of RAW files off a card — the same class of "blocks Tauri's calling
// thread instead of running on a worker pool" bug found in catalog.rs, just not scoped there
// originally. `scan_card` right above already gets this right (see its own doc comment); this
// mirrors the exact same async + spawn_blocking shape.
#[tauri::command]
pub async fn ingest_copy(app: tauri::AppHandle, state: tauri::State<'_, IngestState>, job_id: String, files: Vec<CardFile>, options: IngestOptions) -> Result<IngestResult, String> {
    if job_id.is_empty() {
        return Err("missing import job id".into());
    }
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut jobs = state.0.lock().map_err(|_| "import state unavailable".to_string())?;
        if jobs.contains_key(&job_id) {
            return Err("import job id is already active".into());
        }
        jobs.insert(job_id.clone(), cancel.clone());
    }
    let registry = state.0.clone();
    let worker_job_id = job_id.clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        ingest_run_cancellable(files, options, &worker_job_id, &cancel, &mut |p| { let _ = app.emit("ingest-progress", p); }, Some(&catalog_lookup(&app)))
    }).await;
    if let Ok(mut jobs) = registry.lock() { jobs.remove(&job_id); }
    match joined {
        Ok(outcome) => outcome,
        Err(e) => Err(format!("ingest_copy task panicked: {e}")),
    }
}

/// Requests cancellation for an active import. Returns false when the job has already ended.
#[tauri::command]
pub fn ingest_cancel(state: tauri::State<'_, IngestState>, job_id: String) -> bool {
    state.0.lock().ok().and_then(|jobs| jobs.get(&job_id).cloned())
        .map(|flag| { flag.store(true, Ordering::Release); true })
        .unwrap_or(false)
}

#[cfg_attr(not(test), allow(dead_code))]
/// The whole import, minus the event emitting — split out for the same reason applyGeomTo was
/// split from geomCanvas (CLAUDE.md §12): the AppHandle is the only thing standing between this
/// logic and a test, and file layout is exactly the part worth testing against real files rather
/// than reasoning about.
pub fn ingest_run(
    files: Vec<CardFile>,
    options: IngestOptions,
    progress: &mut dyn FnMut(IngestProgress),
) -> Result<IngestResult, String> {
    ingest_run_cancellable(files, options, "", &AtomicBool::new(false), progress, None)
}

fn ingest_run_cancellable(
    files: Vec<CardFile>,
    options: IngestOptions,
    job_id: &str,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(IngestProgress),
    lookup: Option<CatalogLookup>,
) -> Result<IngestResult, String> {
    let dest_root = PathBuf::from(&options.dest_root);
    if options.dest_root.is_empty() {
        return Err("no destination chosen".into());
    }
    if let Some(template) = options.filename_template.as_deref().filter(|t| !t.is_empty()) {
        validate_filename_template(template)?;
    }
    std::fs::create_dir_all(&dest_root).map_err(|e| format!("create destination: {e}"))?;

    // Duplicate flags are re-verified against the destination NOW, not trusted from whatever
    // scan produced `files` — see the doc comment above.
    // Scoped to the SELECTED files only: unselected card files are never hashed or indexed against.
    let only: std::collections::HashSet<&str> = options.only.iter().map(String::as_str).collect();
    let mut all: Vec<CardFile> = files.into_iter().filter(|f| only.is_empty() || only.contains(f.path.as_str())).collect();
    let mut existing = index_for(&dest_root, &DupScope::of(&all), lookup);
    let check_total = all.len();
    for (ci, f) in all.iter_mut().enumerate() {
        if check_total > 200 && ci % 100 == 0 {
            progress(IngestProgress { job_id: job_id.to_string(), done: 0, total: check_total, current: format!("Checking for duplicates {ci}/{check_total}"), bytes_done: 0, bytes_total: 0 });
            if cancel.load(Ordering::Acquire) { return Ok(IngestResult { cancelled: true, copied: 0, completed_files: Vec::new(), duplicates_skipped: 0, failed: Vec::new(), dest_root: options.dest_root.clone(), bytes: 0 }); }
        }
        f.duplicate = existing.is_duplicate(f);
    }

    let after_only = all;
    let duplicates_skipped = after_only.iter().filter(|f| options.skip_duplicates && f.duplicate).count();
    let wanted: Vec<CardFile> = after_only
        .into_iter()
        .filter(|f| !(options.skip_duplicates && f.duplicate))
        .collect();

    let folder_tpl = options.folder_template.clone().unwrap_or_else(|| "{YYYY}/{YYYY-MM-DD}".into());
    let backup_root = options.backup_root.clone().filter(|s| !s.is_empty()).map(PathBuf::from);
    let bytes_total: u64 = wanted.iter().map(|f| f.size).sum();
    let total = wanted.len();
    // Expand and validate the whole selected batch before the first file is copied. A bad
    // template must not leave a half-imported card merely because the invalid name came later.
    let sequence_start = options.sequence_start.unwrap_or(1);
    let out_names: Vec<String> = wanted.iter().enumerate().map(|(i, f)| {
        let sequence = sequence_start.saturating_add(i as u32) as usize;
        generated_output_name(f, &options, sequence)
    }).collect::<Result<_, String>>()?;

    let mut result = IngestResult {
        cancelled: false,
        copied: 0,
        completed_files: Vec::new(),
        duplicates_skipped,
        failed: Vec::new(),
        dest_root: options.dest_root.clone(),
        bytes: 0,
    };

    let mut processed = 0usize;
    for (i, f) in wanted.iter().enumerate() {
        // The folder organizer keeps its existing no-date bucket; filename token expansion
        // separately follows the established empty-substitution rule for missing metadata.
        let date = f.date.clone().unwrap_or_else(|| "0000-00-00".into());
        progress(IngestProgress {
            job_id: job_id.to_string(),
            done: processed,
            total,
            current: f.name.clone(),
            bytes_done: result.bytes,
            bytes_total,
        });

        // Only observe cancellation between complete file transactions. A file already being
        // copied, its sidecars, and the optional second copy are finished before the next check.
        if cancel.load(Ordering::Acquire) {
            result.cancelled = true;
            break;
        }
        let src = Path::new(&f.path);
        let out_name = &out_names[i];
        let dir = dest_root.join(expand_folder(&folder_tpl, &date));
        // ⚠️ unique_dest, not a bare join: two cameras (or two cards) routinely produce the same
        // DSC_0001.JPG, and silently overwriting one shoot with another is unrecoverable.
        let dest = crate::unique_dest_pub(&dir, &out_name);

        match copy_verified(src, &dest) {
            Ok(n) => {
                result.copied += 1;
                result.bytes += n;
                result.completed_files.push(dest.to_string_lossy().into_owned());
                // Sidecars follow both copies under the final (possibly renamed) stem.
                for (side_name, e) in copy_sidecars_to(src, &dest) {
                    result.failed.push(format!("{side_name}: {e}"));
                }
                if !options.metadata.is_empty() {
                    if let Err(e) = crate::library::apply_import_metadata(&dest.to_string_lossy(), &options.metadata) {
                        result.failed.push(format!("{} (metadata): {e}", f.name));
                    }
                }
                if let Some(backup) = &backup_root {
                    let bdir = backup.join(expand_folder(&folder_tpl, &date));
                    let bdest = crate::unique_dest_pub(&bdir, &out_name);
                    if let Err(e) = copy_verified(src, &bdest) {
                        // A failed BACKUP copy is reported but does not fail the file: the primary
                        // copy is already written and verified, and losing the whole import
                        // because a second disk filled up would be the wrong call.
                        result.failed.push(format!("{} (backup): {e}", f.name));
                    } else {
                        for (side_name, e) in copy_sidecars_to(src, &bdest) {
                            result.failed.push(format!("{} (backup sidecar {side_name}): {e}", f.name));
                        }
                        if !options.metadata.is_empty() {
                            if let Err(e) = crate::library::apply_import_metadata(&bdest.to_string_lossy(), &options.metadata) {
                                result.failed.push(format!("{} (backup metadata): {e}", f.name));
                            }
                        }
                    }
                }
            }
            Err(e) => result.failed.push(format!("{}: {e}", f.name)),
        }
        processed += 1;
    }

    progress(IngestProgress { job_id: job_id.to_string(), done: processed, total, current: String::new(), bytes_done: result.bytes, bytes_total });
    Ok(result)
}

/// Ejects a volume via diskutil. Only offered after a successful import — the UI never presents it
/// while files are still copying.
#[tauri::command]
pub fn eject_volume(path: String) -> Result<(), String> {
    crate::platform::eject(Path::new(&path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renamed_import_duplicates_use_content_and_preview_agrees() {
        let root = std::env::temp_dir().join(format!("cs_renamed_duplicate_{}", std::process::id()));
        let card = root.join("card");
        let dest = root.join("dest");
        let backup = root.join("backup");
        std::fs::create_dir_all(&card).unwrap();
        let source = card.join("original.jpg");
        std::fs::write(&source, b"first photo content").unwrap();
        let files = vec![CardFile { path: source.to_string_lossy().into_owned(), name: "original.jpg".into(), size: 19, kind: "jpeg".into(), date: Some("2026-10-08".into()), camera: None, duplicate: false }];
        let options = || IngestOptions { dest_root: dest.to_string_lossy().into_owned(), backup_root: Some(backup.to_string_lossy().into_owned()), folder_template: Some("{YYYY-MM-DD}".into()), filename_template: Some("job_{seq}".into()), sequence_start: Some(1), skip_duplicates: true, only: Vec::new(), metadata: Default::default() };
        let first = ingest_run(files.clone(), options(), &mut |_| {}).unwrap();
        assert_eq!(first.copied, 1);
        assert!(backup.join("2026-10-08/job_0001.jpg").is_file());
        let preview = preview_names(files.clone(), options(), None, None).unwrap();
        assert!(preview[0].skipped);
        let repeat = ingest_run(files.clone(), options(), &mut |_| {}).unwrap();
        assert_eq!(repeat.copied, 0);
        assert_eq!(repeat.duplicates_skipped, 1);
        std::fs::write(&source, b"other photo content").unwrap();
        assert!(!preview_names(files.clone(), options(), None, None).unwrap()[0].skipped, "same-size different content must import");
        std::fs::remove_file(&first.completed_files[0]).unwrap();
        std::fs::write(&source, b"first photo content").unwrap();
        assert!(!preview_names(files.clone(), options(), None, None).unwrap()[0].skipped, "missing primary cannot suppress import");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn watched_file_candidate_requires_unchanged_size_and_mtime() {
        let root = std::env::temp_dir().join(format!("cs_watch_stability_{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("IMG_0001.JPG");
        std::fs::write(&path, b"partial").unwrap();
        let mut first = observe_file(&path).unwrap();
        assert!(
            stable_candidate(&path, None, Duration::ZERO).is_none(),
            "first event only starts observation"
        );
        assert!(
            stable_candidate(&path, Some(&first), Duration::from_secs(1)).is_none(),
            "matching metadata is insufficient before settling"
        );
        first.observed_at -= Duration::from_secs(2);
        assert!(
            stable_candidate(&path, Some(&first), Duration::from_secs(1)).is_some(),
            "same size and mtime after settling is ready"
        );
        let id = stable_candidate(&path, Some(&first), Duration::from_secs(1)).unwrap().1;

        std::fs::write(&path, b"finished camera write").unwrap();
        let second = observe_file(&path).unwrap();
        assert!(
            !observation_is_stable(&first, &second, Duration::from_secs(1)),
            "growth resets settling"
        );
        assert!(stable_candidate(&path, Some(&first), Duration::from_secs(1)).is_none());

        let directory = root.join("directory");
        std::fs::create_dir_all(&directory).unwrap();
        assert!(stable_candidate(&directory, Some(&first), Duration::ZERO).is_none());

        let other = root.join("other");
        std::fs::create_dir_all(&other).unwrap();
        let same_name = other.join("IMG_0001.JPG");
        std::fs::write(&same_name, b"finished camera write").unwrap();
        let other_observation = observe_file(&same_name).unwrap();
        assert_ne!(
            id,
            source_identity(&same_name, &other_observation),
            "same camera filename in another folder has another identity"
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn folder_and_filename_templates_expand() {
        assert_eq!(expand_folder("{YYYY}/{YYYY-MM-DD}", "2026-08-15"), "2026/2026-08-15");
        assert_eq!(expand_folder("{YYYY}/{MM}/{DD}", "2026-08-15"), "2026/08/15");
        assert_eq!(expand_filename("{YYYY-MM-DD}_{name}", "__TM4202", "2026-08-15", "", 7), "2026-08-15___TM4202");
        assert_eq!(expand_filename("shoot_{n}", "x", "2026-08-15", "", 7), "shoot_0007");
    }

    /// `raw_exif_date_fast` (seek+read) must agree with `library::read_meta_public` (rawler's own,
    /// ground-truth-correct, full-mmap parser) on real RW2 files — this is what actually validates
    /// the hand-rolled TIFF/IFD walker, not just "it doesn't panic". Skips cleanly (not on the dev
    /// machine's real captures, which aren't checked into the repo) rather than failing, same
    /// pattern as `heic_exif_date_is_readable` in library.rs.
    #[test]
    fn fast_raw_date_matches_rawlers_own_parser_on_real_files() {
        let Ok(dir) = crate::platform::downloads_dir() else { eprintln!("skipping: no home dir"); return };
        let Ok(rd) = std::fs::read_dir(&dir) else { eprintln!("skipping: no Downloads dir"); return };
        let samples: Vec<_> = rd.flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("rw2")).unwrap_or(false))
            .take(8)
            .collect();
        if samples.is_empty() { eprintln!("skipping: no .RW2 samples in ~/Downloads"); return; }
        let mut compared = 0;
        for path in &samples {
            let ps = path.to_string_lossy().to_string();
            let fast = raw_exif_date_fast(&ps);
            let ground_truth = crate::library::read_meta_public(&ps).date
                .map(|d| d.chars().take(19).collect::<String>());
            assert_eq!(fast, ground_truth, "mismatch on {}", path.display());
            compared += 1;
        }
        eprintln!("fast_raw_date_matches_rawlers_own_parser_on_real_files: {compared} real RW2(s) compared, all matched");
    }

    #[test]
    fn civil_date_conversion_is_exact() {
        // Day numbers cross-checked against Python's datetime rather than worked out by hand —
        // the first version of this test asserted 19_951 for 2024-08-15, which is a day late.
        assert_eq!(civil_from_days(0), "1970-01-01");
        assert_eq!(civil_from_days(19_950), "2024-08-15");
        assert_eq!(civil_from_days(20_680), "2026-08-15");
        // A leap day, the case an off-by-one in the era maths lands on.
        assert_eq!(civil_from_days(19_782), "2024-02-29");
    }

    #[test]
    fn copy_verifies_and_cleans_up() {
        let dir = std::env::temp_dir().join(format!("cs_ingest_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("a.jpg");
        std::fs::write(&src, vec![7u8; 4096]).unwrap();

        let dest = dir.join("out/a.jpg");
        assert_eq!(copy_verified(&src, &dest).unwrap(), 4096);
        assert_eq!(std::fs::read(&dest).unwrap().len(), 4096);
        // Parent directories are created on demand.
        assert!(dest.parent().unwrap().is_dir());

        assert!(copy_verified(&dir.join("missing.jpg"), &dir.join("out/b.jpg")).is_err());
        assert!(!dir.join("out/b.jpg").exists(), "a failed copy must not leave a file behind");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cancellation_stops_between_files_and_preserves_verified_copies() {
        let root = std::env::temp_dir().join(format!("cs_ingest_cancel_{}", std::process::id()));
        let card = root.join("card");
        let dest = root.join("dest");
        std::fs::create_dir_all(&card).unwrap();
        let files: Vec<CardFile> = ["one.jpg", "two.jpg", "three.jpg"].iter().enumerate().map(|(i, name)| {
            let path = card.join(name);
            std::fs::write(&path, vec![(i + 1) as u8; 128]).unwrap();
            CardFile {
                path: path.to_string_lossy().into_owned(), name: (*name).into(), size: 128,
                kind: "jpeg".into(), date: Some("2026-10-05".into()), duplicate: false, camera: None,
            }
        }).collect();
        let cancel = AtomicBool::new(false);
        let mut progress_events = Vec::new();
        let result = ingest_run_cancellable(
            files,
            IngestOptions {
                dest_root: dest.to_string_lossy().into_owned(), backup_root: None,
                folder_template: Some("{YYYY-MM-DD}".into()), filename_template: None,
                skip_duplicates: false, only: Vec::new(), sequence_start: None, metadata: Default::default(),
            },
            "cancel-test", &cancel,
            &mut |p| {
                progress_events.push((p.done, p.job_id.clone()));
                // The second progress tick is at the boundary between file one and file two.
                if p.done == 1 { cancel.store(true, Ordering::Release); }
            },
            None,
        ).unwrap();

        assert!(result.cancelled);
        assert_eq!(result.copied, 1);
        assert_eq!(result.completed_files.len(), 1);
        assert!(result.completed_files[0].ends_with("one.jpg"));
        assert!(dest.join("2026-10-05/one.jpg").is_file());
        assert!(!dest.join("2026-10-05/two.jpg").exists(), "the next file must not start after cancellation");
        assert_eq!(progress_events[1], (1, "cancel-test".into()));
        // Cancellation is only observed between copies, so no destination is left half-written.
        assert_eq!(std::fs::metadata(&result.completed_files[0]).unwrap().len(), 128);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn scan_finds_media_and_flags_duplicates() {
        let root = std::env::temp_dir().join(format!("cs_scan_{}", std::process::id()));
        let card = root.join("card/DCIM/100LUMIX");
        let dest = root.join("dest/2026");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(card.join("P1000001.RW2"), vec![1u8; 100]).unwrap();
        std::fs::write(card.join("P1000002.JPG"), vec![2u8; 200]).unwrap();
        std::fs::write(card.join("readme.txt"), b"not media").unwrap();
        std::fs::write(card.join(".hidden.jpg"), vec![3u8; 50]).unwrap();
        // Already imported, byte-for-byte.
        std::fs::write(dest.join("P1000001.RW2"), vec![1u8; 100]).unwrap();

        let found = scan_card_run(
            root.join("card").to_string_lossy().into_owned(),
            Some(root.join("dest").to_string_lossy().into_owned()),
            &mut |_| {},
        ).unwrap();

        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["P1000001.RW2", "P1000002.JPG"], "non-media and dotfiles excluded");
        assert!(found[0].duplicate, "an identically-sized file at the destination is a duplicate");
        assert!(!found[1].duplicate);
        assert_eq!(found[0].kind, "raw");
        assert_eq!(found[1].kind, "jpeg");

        std::fs::remove_dir_all(&root).ok();
    }

    /// The whole import, against REAL photos with real EXIF dates, laid out the way a card is.
    /// The unit tests above each cover one helper; this is the one that would catch them composing
    /// wrongly — a date read but not used, a sidecar copied to the wrong folder, a second copy
    /// that silently didn't happen.
    #[test]
    fn full_import_lays_out_real_photos_by_capture_date() {
        let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../geneva");
        if !repo.exists() {
            eprintln!("skipping: geneva/ not present in this checkout");
            return;
        }
        // Two photos shot 2026-08-03 and one 2026-08-04, so a correct import produces two dated
        // folders — which filesystem mtime (all identical, set by the copy below) would not.
        //
        // ⚠️ These dates are DateTimeOriginal, and they are NOT what `sips -g creation` or Finder
        // shows: those report EXIF DateTime, which for these very files is 2 and 5 days LATER
        // (2026-08-05 / 2026-08-09) because an editor rewrote them. Reading the wrong one would
        // file a shoot under the day it was last touched, and this test was first written with
        // sips' numbers and failed for exactly that reason.
        let sources = ["__TM4202", "__TM4304", "__TM4666"];
        let root = std::env::temp_dir().join(format!("cs_full_ingest_{}", std::process::id()));
        let card = root.join("card/DCIM/100LUMIX");
        std::fs::create_dir_all(&card).unwrap();
        let mut present = 0;
        for name in sources {
            let src = repo.join(format!("{name}.jpg"));
            if !src.exists() { continue; }
            std::fs::copy(&src, card.join(format!("{name}.jpg"))).unwrap();
            let side = repo.join(format!("{name}.xmp"));
            if side.exists() { std::fs::copy(&side, card.join(format!("{name}.xmp"))).unwrap(); }
            present += 1;
        }
        if present == 0 {
            eprintln!("skipping: none of the expected photos are present");
            std::fs::remove_dir_all(&root).ok();
            return;
        }
        std::fs::write(card.join("notes.txt"), b"ignored").unwrap();

        let dest = root.join("dest");
        let backup = root.join("backup");
        let card_path = root.join("card").to_string_lossy().into_owned();
        let scanned = scan_card_run(card_path.clone(), None, &mut |_| {}).expect("scan_card");
        let mut ticks = 0usize;
        let res = ingest_run(
            scanned,
            IngestOptions {
                dest_root: dest.to_string_lossy().into_owned(),
                backup_root: Some(backup.to_string_lossy().into_owned()),
                folder_template: None, // the "{YYYY}/{YYYY-MM-DD}" default
                filename_template: None,
                sequence_start: None,
                skip_duplicates: true,
                only: Vec::new(),
                metadata: Default::default(),
            },
            &mut |_p| ticks += 1,
        ).expect("import");

        assert_eq!(res.copied, present, "every photo should copy: {:?}", res.failed);
        assert!(res.failed.is_empty(), "unexpected failures: {:?}", res.failed);
        assert!(res.bytes > 0);
        assert!(ticks >= present, "progress should tick per file, got {ticks}");

        // Dated folders come from EXIF, not mtime — every file was just copied, so all mtimes are
        // today, and a mtime-based import would put them all in one folder.
        let day = |d: &str, n: &str| dest.join(format!("2026/{d}/{n}"));
        if repo.join("__TM4202.jpg").exists() {
            assert!(day("2026-08-03", "__TM4202.jpg").is_file(), "photo not in its capture-date folder");
            assert!(day("2026-08-03", "__TM4202.xmp").is_file(), "sidecar did not follow its photo");
            assert!(backup.join("2026/2026-08-03/__TM4202.jpg").is_file(), "second copy missing");
        }
        if repo.join("__TM4666.jpg").exists() {
            assert!(day("2026-08-04", "__TM4666.jpg").is_file(), "a different shoot day needs its own folder");
        }

        // Re-importing the same card copies nothing: this is the "I put the card back in" case,
        // and getting it wrong means 400 duplicates. Deliberately re-scans with dest_root=None
        // (as the modal's very first scan does, before a destination is even chosen) — the
        // duplicate flags must still come out right because ingest_run re-verifies them against
        // the REAL destination itself now, not whatever the passed-in scan happened to compute.
        let rescanned = scan_card_run(card_path, None, &mut |_| {}).expect("rescan");
        let again = ingest_run(
            rescanned,
            IngestOptions {
                dest_root: dest.to_string_lossy().into_owned(),
                backup_root: None,
                folder_template: None,
                filename_template: None,
                sequence_start: None,
                skip_duplicates: true,
                only: Vec::new(),
                metadata: Default::default(),
            },
            &mut |_p| {},
        ).expect("re-import");
        assert_eq!(again.copied, 0, "a second import of the same card must copy nothing");
        assert_eq!(again.duplicates_skipped, present, "every file should be reported as a skipped duplicate");

        std::fs::remove_dir_all(&root).ok();
    }

    /// The runtime break, pinned exactly: deserializes the LITERAL JSON `library-ui.js` sends
    /// for `ingest_copy`'s `options` argument — camelCase keys, nested inside the command call —
    /// rather than a hand-built `IngestOptions`. A hand-built struct is what let this ship broken
    /// the first time: it bypasses serde's field-name matching entirely. Before
    /// `#[serde(rename_all = "camelCase")]`, this failed with "missing field `dest_root`".
    #[test]
    fn ingest_options_deserialize_from_the_exact_ui_json() {
        let json = r#"{
            "destRoot": "/Volumes/Archive/Originals",
            "backupRoot": "/Volumes/Backup",
            "folderTemplate": "{YYYY}/{YYYY-MM-DD}",
            "filenameTemplate": "",
            "skipDuplicates": true,
            "only": [],
            "metadata": {"creator":"","copyright":"","caption":"","jobProject":"","keywords":[],"startingEditRecipe":"eyJleHBvc3VyZSI6MC4zfQ=="}
        }"#;
        let opts: IngestOptions = serde_json::from_str(json).expect("UI's exact camelCase JSON must deserialize");
        assert_eq!(opts.dest_root, "/Volumes/Archive/Originals");
        assert_eq!(opts.backup_root.as_deref(), Some("/Volumes/Backup"));
        assert!(opts.skip_duplicates);
        assert_eq!(opts.metadata.starting_edit_recipe, "eyJleHBvc3VyZSI6MC4zfQ==");

        // And the minimal shape the modal sends when the optional fields are left at defaults —
        // `#[serde(default)]` covers everything but dest_root, which the UI always sets.
        let minimal = r#"{"destRoot": "/tmp/x"}"#;
        let opts2: IngestOptions = serde_json::from_str(minimal).expect("minimal camelCase JSON must deserialize");
        assert_eq!(opts2.dest_root, "/tmp/x");
        assert!(opts2.backup_root.is_none());
        assert!(!opts2.skip_duplicates);
    }

    /// `duplicates_skipped` must reflect files that were skipped BECAUSE they were duplicates —
    /// not, as the old `total - copied` formula did, silently double as a failure count. A
    /// failed file and a skipped duplicate must be distinguishable in the result.
    #[test]
    fn duplicates_skipped_is_not_a_failure_count() {
        let root = std::env::temp_dir().join(format!("cs_dupcount_{}", std::process::id()));
        let card = root.join("card");
        let dest = root.join("dest/2026/2026-01-01");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(card.join("a.jpg"), vec![1u8; 10]).unwrap();
        std::fs::write(card.join("b.jpg"), vec![2u8; 20]).unwrap();
        std::fs::write(dest.join("a.jpg"), vec![1u8; 10]).unwrap(); // pre-existing duplicate of a.jpg

        let scanned = scan_card_run(card.to_string_lossy().into_owned(), None, &mut |_| {}).unwrap();
        let res = ingest_run(
            scanned,
            IngestOptions {
                dest_root: root.join("dest").to_string_lossy().into_owned(),
                backup_root: None,
                folder_template: None,
                filename_template: None,
                sequence_start: None,
                skip_duplicates: true,
                only: Vec::new(),
                metadata: Default::default(),
            },
            &mut |_p| {},
        ).expect("import");

        assert_eq!(res.copied, 1, "only the new file should copy");
        assert_eq!(res.duplicates_skipped, 1, "the pre-existing duplicate must be counted here, not folded into failures");
        assert!(res.failed.is_empty(), "a skipped duplicate is not a failure");

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn sidecars_follow_their_photo() {
        let dir = std::env::temp_dir().join(format!("cs_side_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("__TM4202.RW2");
        std::fs::write(&raw, b"raw").unwrap();
        std::fs::write(dir.join("__TM4202.xmp"), b"edits").unwrap();
        // Panasonic's doubled extension, which a plain stem match would miss.
        std::fs::write(dir.join("__TM4202.RW2.rrdata"), b"rr").unwrap();
        std::fs::write(dir.join("__TM4203.xmp"), b"other photo's edits").unwrap();

        let found = sidecars_for(&raw);
        let names: Vec<String> = found.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert!(names.contains(&"__TM4202.xmp".to_string()), "got {names:?}");
        assert!(names.contains(&"__TM4202.RW2.rrdata".to_string()), "doubled extension missed: {names:?}");
        assert!(!names.contains(&"__TM4203.xmp".to_string()), "another photo's sidecar must not follow");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn import_recipe_metadata_merges_xmp_and_keeps_duplicate_and_backup_rules() {
        let root = std::env::temp_dir().join(format!("cs_import_recipe_{}", std::process::id()));
        let card = root.join("card");
        let dest = root.join("dest");
        let backup = root.join("backup");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::create_dir_all(dest.join("2026-04-05")).unwrap();
        std::fs::write(card.join("a.jpg"), b"new-photo-bytes").unwrap();
        std::fs::write(card.join("a.xmp"), r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:Exposure2012="+0.35"><dc:subject><rdf:Bag><rdf:li>existing-keyword</rdf:li></rdf:Bag></dc:subject></rdf:Description></rdf:RDF></x:xmpmeta>"#).unwrap();
        std::fs::write(card.join("b.jpg"), b"duplicate-bytes").unwrap();
        std::fs::write(dest.join("2026-04-05/b.jpg"), b"duplicate-bytes").unwrap();

        let files = vec![
            CardFile { path: card.join("a.jpg").to_string_lossy().into_owned(), name: "a.jpg".into(), size: 15, kind: "jpeg".into(), date: Some("2026-04-05".into()), camera: None, duplicate: false },
            CardFile { path: card.join("b.jpg").to_string_lossy().into_owned(), name: "b.jpg".into(), size: 15, kind: "jpeg".into(), date: Some("2026-04-05".into()), camera: None, duplicate: true },
        ];
        let mut progress = |_| {};
        let result = ingest_run(files, IngestOptions {
            dest_root: dest.to_string_lossy().into_owned(),
            backup_root: Some(backup.to_string_lossy().into_owned()),
            folder_template: Some("{YYYY-MM-DD}".into()),
            filename_template: None,
            sequence_start: None,
            skip_duplicates: true,
            only: Vec::new(),
            metadata: crate::library::ImportMetadata {
                creator: "A & B".into(),
                copyright: "© 2026 Studio".into(),
                caption: "An <important> shoot".into(),
                job_project: "JOB-42".into(),
                keywords: vec!["news".into(), "news".into()],
                starting_edit_recipe: "eyJleHBvc3VyZSI6MC4zfQ==".into(),
            },
        }, &mut progress).unwrap();

        assert_eq!(result.copied, 1);
        assert_eq!(result.duplicates_skipped, 1);
        assert!(result.failed.is_empty(), "unexpected import failures: {:?}", result.failed);
        let imported_sidecar = crate::library::get_sidecar(result.completed_files[0].clone());
        assert_eq!(imported_sidecar.recipe, "eyJleHBvc3VyZSI6MC4zfQ==", "the chosen starting edit must survive ingest");
        assert!(imported_sidecar.edited, "a starting edit should mark the imported photo as edited");
        let primary = std::fs::read_to_string(dest.join("2026-04-05/a.xmp")).unwrap();
        let second = std::fs::read_to_string(backup.join("2026-04-05/a.xmp")).unwrap();
        for xmp in [&primary, &second] {
            assert!(xmp.contains("<dc:creator><rdf:Seq><rdf:li>A &amp; B</rdf:li>"), "creator missing/incorrect: {xmp}");
            assert!(xmp.contains("© 2026 Studio"), "copyright missing: {xmp}");
            assert!(xmp.contains("An &lt;important&gt; shoot"), "caption missing/incorrect: {xmp}");
            assert!(xmp.contains("<photoshop:TransmissionReference>JOB-42</photoshop:TransmissionReference>"), "job identifier missing: {xmp}");
            assert!(xmp.contains("crs:Exposure2012=\"+0.35\""), "unknown develop metadata was lost: {xmp}");
            assert!(xmp.contains("existing-keyword"), "existing keyword was lost: {xmp}");
            assert!(xmp.contains("<rdf:li>news</rdf:li>"), "recipe keyword missing: {xmp}");
        }
        assert!(!backup.join("2026-04-05/b.jpg").exists(), "duplicate skip must apply to the second copy too");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn preview_reserves_existing_and_in_batch_names_for_both_destinations() {
        let root = std::env::temp_dir().join(format!("cs_ingest_preview_{}", std::process::id()));
        let card = root.join("card");
        let dest = root.join("primary");
        let backup = root.join("backup");
        let day = "2026-08-13";
        std::fs::create_dir_all(&card).unwrap();
        std::fs::create_dir_all(dest.join(day)).unwrap();
        std::fs::create_dir_all(backup.join(day)).unwrap();
        // Distinct images of equal size exercise filename collisions without content duplicates.
        for (name, bytes) in [("a.jpg", b"photo"), ("b.jpg", b"other"), ("duplicate.jpg", b"saved")] {
            std::fs::write(card.join(name), bytes).unwrap();
        }
        std::fs::write(dest.join(day).join("collision.jpg"), b"old").unwrap();
        std::fs::write(dest.join(day).join("collision (2).jpg"), b"old").unwrap();
        std::fs::write(dest.join(day).join("duplicate.jpg"), b"saved").unwrap();
        std::fs::write(backup.join(day).join("collision.jpg"), b"old").unwrap();
        let files = ["a.jpg", "b.jpg", "duplicate.jpg"].iter().map(|name| CardFile {
            path: card.join(name).to_string_lossy().into_owned(), name: (*name).into(), size: 5,
            kind: "jpeg".into(), date: Some(day.into()), camera: None, duplicate: false,
        }).collect();
        let options = IngestOptions {
            dest_root: dest.to_string_lossy().into_owned(),
            backup_root: Some(backup.to_string_lossy().into_owned()),
            folder_template: Some("{YYYY-MM-DD}".into()), filename_template: Some("collision".into()),
            sequence_start: Some(7), skip_duplicates: true, only: Vec::new(), metadata: Default::default(),
        };
        let rows = preview_names(files, options, None, None).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows[0].primary_path.as_deref().unwrap().ends_with("collision (3).jpg"));
        assert!(rows[1].primary_path.as_deref().unwrap().ends_with("collision (4).jpg"));
        assert!(rows[0].backup_path.as_deref().unwrap().ends_with("collision (2).jpg"));
        assert!(rows[1].backup_path.as_deref().unwrap().ends_with("collision (3).jpg"));
        assert!(rows[2].duplicate && rows[2].skipped);
        assert!(rows[2].primary_path.is_none() && rows[2].backup_path.is_none());
        std::fs::remove_dir_all(&root).ok();
    }

    /// Duplicate checking is scoped to the files selected for import: unselected card files are
    /// never read, and the destination index keeps only entries a selected file could match.
    #[test]
    fn duplicate_check_only_touches_the_selected_files() {
        let root = std::env::temp_dir().join(format!("cs_dupscope_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let card = root.join("card");
        let dest = root.join("dest");
        std::fs::create_dir_all(&card).unwrap();
        std::fs::create_dir_all(dest.join("2026")).unwrap();
        // Three same-size files already at the destination (the hash candidates).
        for i in 0..3u8 { std::fs::write(dest.join("2026").join(format!("old{i}.rw2")), vec![i; 4096]).unwrap(); }
        let mut files = Vec::new();
        for i in 0..50u8 {
            let p = card.join(format!("new{i}.rw2"));
            std::fs::write(&p, vec![100 + i; 4096]).unwrap();
            files.push(CardFile { path: p.to_string_lossy().into_owned(), name: format!("new{i}.rw2"), size: 4096, kind: "raw".into(), date: Some("2026-12-17".into()), camera: None, duplicate: false });
        }
        let only = vec![files[0].path.clone(), files[1].path.clone()];
        let options = IngestOptions { dest_root: dest.to_string_lossy().into_owned(), backup_root: None, folder_template: Some("2026".into()), filename_template: None, sequence_start: None, skip_duplicates: true, only, metadata: Default::default() };
        SIG_READS.with(|c| c.set(0));
        let res = ingest_run(files, options, &mut |_| {}).unwrap();
        let reads = SIG_READS.with(|c| c.get());
        assert_eq!(res.copied, 2);
        // 2 selected sources + 3 candidates (each hashed once) = 5; 50 + 3 before scoping.
        assert!(reads <= 5, "signature reads should be scoped to the selection, got {reads}");
        std::fs::remove_dir_all(&root).ok();
    }

    /// Manual bench (real card + real library + the real catalog DB):
    /// `cargo test --release bench_scoped_dup -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_scoped_dup_check_on_real_library() {
        let (card, dest) = ("/Volumes/Crucial/PHOTOS/2026/2026-12-06", "/Volumes/Crucial/PHOTOS");
        let files = scan_card_run(card.into(), None, &mut |_| {}).unwrap();
        let sel: Vec<CardFile> = files.iter().take(20).cloned().collect();
        let db = dirs_catalog_db();
        let state = crate::catalog::test_state_for(&db);
        let lookup = |d: &Path, sc: &DupScope| -> Option<DestinationIndex> {
            let hits = crate::catalog::known_files_in_dir(&state, d, &sc.names, &sc.sizes)?;
            let mut index = DestinationIndex::default();
            for (path, name, size) in hits {
                if sc.names.contains(&name) { index.names.insert(name, size); }
                index.candidates.entry((size, ext_lower(&path))).or_default().push(path);
            }
            Some(index)
        };
        for (label, set, use_catalog) in [("OLD: all card files, filesystem walk", &files, false), ("walk, 20 selected", &sel, false), ("NEW: 20 selected, catalog lookup", &sel, true)] {
            let t = std::time::Instant::now();
            let scope = DupScope::of(set);
            let mut idx = index_for(Path::new(dest), &scope, if use_catalog { Some(&lookup) } else { None });
            let t_idx = t.elapsed();
            let dups = set.iter().filter(|f| idx.is_duplicate(f)).count();
            println!("{label}: files={} index={:?} total={:?} dups={dups}", set.len(), t_idx, t.elapsed());
        }
    }
    fn dirs_catalog_db() -> PathBuf {
        PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/com.tareq.chromasmith/catalog.db")
    }
}
