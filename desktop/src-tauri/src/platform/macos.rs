//! macOS bodies — moved verbatim from library.rs/ingest.rs/catalog.rs/subject.rs/main.rs when
//! the `platform` module was introduced. Behaviour must stay byte-identical to before the move;
//! `cargo test` is what proves that.

use std::ffi::{CStr, CString};
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME").map(PathBuf::from).ok_or_else(|| "HOME not set".into())
}

/// `$HOME/Library/Caches/com.tareq.chromasmith` — created on first use. Callers append their
/// own subdir (`thumbnails`, `decode`), matching the pre-move layout exactly.
pub fn cache_root() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join("Library/Caches/com.tareq.chromasmith")
}

/// `$HOME/Library/Application Support/com.tareq.chromasmith` — created on first use.
pub fn data_root() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let dir = PathBuf::from(home).join("Library/Application Support/com.tareq.chromasmith");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn documents_dir() -> Result<PathBuf, String> {
    Ok(home_dir()?.join("Documents"))
}

pub fn downloads_dir() -> Result<PathBuf, String> {
    Ok(home_dir()?.join("Downloads"))
}

/// `$HOME/.Trash` — the destination `trash_file` moves (or copies, cross-volume) into.
pub fn trash_dir() -> Result<PathBuf, String> {
    Ok(home_dir()?.join(".Trash"))
}

/// Move one item to macOS Trash and return the exact destination used for this operation.
pub fn move_to_trash_with_identity(path: &Path) -> Result<crate::trash_undo::PlatformTrashIdentity, String> {
    let trash_dir = trash_dir()?;
    std::fs::create_dir_all(&trash_dir).map_err(|e| format!("create Trash directory: {e}"))?;
    let name = path.file_name().ok_or("no filename")?;
    let mut destination = trash_dir.join(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let mut suffix = 1;
    loop {
        match move_file_to_unique_trash_path(path, &destination) {
            Ok(()) => break,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                suffix += 1;
                let candidate = if ext.is_empty() { format!("{stem} {suffix}") } else { format!("{stem} {suffix}.{ext}") };
                destination = trash_dir.join(candidate);
            }
            Err(error) => return Err(format!("move {} into Trash: {error}", path.display())),
        }
    }
    Ok(crate::trash_undo::PlatformTrashIdentity::TrashPath(destination.to_string_lossy().into_owned()))
}

/// Atomically claim the destination without replacing an item another process may have
/// created after our name selection. Same-volume moves use a hard link plus unlink; when the
/// filesystem does not support that, a create_new copy is used and only then is the source
/// removed. Neither path overwrites an existing Trash item.
fn move_file_to_unique_trash_path(source: &Path, destination: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(source, destination) {
        Ok(()) => {
            if let Err(error) = std::fs::remove_file(source) {
                let _ = std::fs::remove_file(destination);
                return Err(error);
            }
            return Ok(());
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Err(error),
        Err(_) => {}
    }

    let mut input = std::fs::File::open(source)?;
    let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(destination)?;
    if let Err(error) = std::io::copy(&mut input, &mut output).and_then(|_| output.flush()) {
        let _ = std::fs::remove_file(destination);
        return Err(error);
    }
    if let Err(error) = std::fs::remove_file(source) {
        let _ = std::fs::remove_file(destination);
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod trash_identity_tests {
    use super::move_file_to_unique_trash_path;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn trash_move_refuses_existing_identity_and_moves_exact_source() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("chromasmith-mac-trash-identity-{nonce}"));
        std::fs::create_dir_all(&root).unwrap();
        let source = root.join("photo.jpg");
        // Use separate folders so source and Trash destination have the same basename.
        let trash = root.join("Trash");
        std::fs::create_dir_all(&trash).unwrap();
        let destination = trash.join("photo.jpg");
        std::fs::write(&source, b"source bytes").unwrap();
        std::fs::write(&destination, b"existing trash bytes").unwrap();
        let error = move_file_to_unique_trash_path(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&source).unwrap(), b"source bytes");
        assert_eq!(std::fs::read(&destination).unwrap(), b"existing trash bytes");

        std::fs::remove_file(&destination).unwrap();
        move_file_to_unique_trash_path(&source, &destination).unwrap();
        assert!(!source.exists());
        assert_eq!(std::fs::read(&destination).unwrap(), b"source bytes");
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Restore only the item named by the captured Trash path. The caller checks the destination
/// first; this check is repeated here to protect against a path appearing during IPC.
pub fn restore_from_trash(identity: &mut crate::trash_undo::PlatformTrashIdentity, destination: &Path) -> Result<(), String> {
    if destination.exists() { return Err(format!("restore refused because the original path is occupied: {}", destination.display())); }
    let crate::trash_undo::PlatformTrashIdentity::TrashPath(identity) = identity else { return Err("receipt identity is not a macOS Trash path".into()); };
    let trashed = Path::new(identity);
    if !trashed.exists() { return Err(format!("the exact Trash item is missing: {identity}")); }
    // Create the target atomically without replacement, then remove the exact Trash source.
    // Unlike rename(), this cannot overwrite a file created after the existence check.
    let mut input = std::fs::File::open(trashed).map_err(|e| format!("open exact Trash item: {e}"))?;
    let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(destination)
        .map_err(|e| format!("restore refused without overwriting the original path: {e}"))?;
    if let Err(e) = std::io::copy(&mut input, &mut output) {
        let _ = std::fs::remove_file(destination);
        return Err(format!("copy exact Trash item to original path: {e}"));
    }
    if let Err(e) = output.flush() {
        drop(output);
        let _ = std::fs::remove_file(destination);
        return Err(format!("flush restored file: {e}"));
    }
    if let Err(e) = std::fs::remove_file(trashed) {
        let _ = std::fs::remove_file(destination);
        return Err(format!("restored copy but could not remove exact Trash item: {e}"));
    }
    Ok(())
}

/// Total/available bytes for the filesystem containing `path`, via `statfs(2)`. Best-effort:
/// callers treat (0, 0) as "couldn't measure", not an error.
pub fn disk_bytes(path: &Path) -> (u64, u64) {
    let Some(cstr) = path.to_str().and_then(|s| CString::new(s).ok()) else { return (0, 0) };
    // SAFETY: statfs writes into a zeroed, correctly-sized struct and we only read scalars back.
    unsafe {
        let mut st: libc::statfs = std::mem::zeroed();
        if libc::statfs(cstr.as_ptr(), &mut st) != 0 {
            return (0, 0);
        }
        let bs = st.f_bsize as u64;
        (st.f_blocks * bs, st.f_bavail * bs)
    }
}

fn statfs_mount_point(path: &Path) -> Option<(String, String)> {
    let cstr = CString::new(path.to_str()?).ok()?;
    // SAFETY: statfs writes into a zeroed, correctly-sized struct; only scalar/C-string fields
    // are read back, and f_mntonname/f_mntfromname are fixed-size NUL-terminated char arrays.
    unsafe {
        let mut st: libc::statfs = std::mem::zeroed();
        if libc::statfs(cstr.as_ptr(), &mut st) != 0 {
            return None;
        }
        let onname = CStr::from_ptr(st.f_mntonname.as_ptr()).to_string_lossy().into_owned();
        let fromname = CStr::from_ptr(st.f_mntfromname.as_ptr()).to_string_lossy().into_owned();
        Some((onname, fromname))
    }
}

pub fn mount_point(path: &Path) -> Option<String> {
    statfs_mount_point(path).map(|(onname, _)| onname)
}

/// macOS's split System/Data APFS volume group means a perfectly ordinary path under `/Users`
/// or a temp dir under `/var` (itself a symlink to `/private/var`) resolves via `statfs` to
/// `/System/Volumes/Data`, NOT `/` — every one of the OS's own internal volumes (Data, Preboot,
/// VM, Update, ...) lives under that prefix. A real external drive always shows up under
/// `/Volumes/...` instead, so this prefix check is what actually distinguishes "this Mac" from
/// "an attached drive" on modern macOS; checking only `mount_point == "/"` (the pre-APFS-
/// volume-group assumption) treats the user's own Documents folder as an unmounted external
/// disk, which silently walks nothing (see `volume_identity`'s canonicalize comment).
pub fn is_boot_volume(mount_point: &str) -> bool {
    mount_point == "/" || mount_point.starts_with("/System/Volumes/")
}

pub fn volume_identity_hint(path: &Path) -> Option<String> {
    statfs_mount_point(path).map(|(_, fromname)| fromname)
}

/// Lists mounted volumes. macOS mounts everything removable under /Volumes; the boot disk is
/// excluded by checking which volume "/" lives on rather than by name-matching "Macintosh HD",
/// which is user-renameable and localised.
pub fn list_removable() -> Result<Vec<PathBuf>, String> {
    let root_dev = std::fs::metadata("/").ok().map(|m| {
        use std::os::unix::fs::MetadataExt;
        m.dev()
    });
    let mut out = Vec::new();
    let rd = std::fs::read_dir("/Volumes").map_err(|e| format!("read /Volumes: {e}"))?;
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        // Skip the boot volume (which /Volumes symlinks to on modern macOS).
        if let (Some(rd), Ok(md)) = (root_dev, std::fs::metadata(&p)) {
            use std::os::unix::fs::MetadataExt;
            if md.dev() == rd {
                continue;
            }
        }
        out.push(p);
    }
    Ok(out)
}

pub fn eject(path: &Path) -> Result<(), String> {
    let status = std::process::Command::new("/usr/sbin/diskutil")
        .arg("eject")
        .arg(path)
        .status()
        .map_err(|e| format!("diskutil eject: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("diskutil eject exited with {status}"))
    }
}

/// Open an http(s) URL in the default browser. Callers check the scheme.
pub fn open_url(url: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("couldn't open the system browser: {e}"))
}

/// The Mac app is only published as a .dmg, never through a store.
pub fn is_store_install() -> bool {
    false
}

/// Reveal a file in Finder — standard file-browser context-menu expectation.
pub fn reveal_in_file_manager(path: &str) -> Result<(), String> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("open -R: {e}"))
}

#[cfg_attr(not(test), allow(dead_code))]
/// Sets a file's mtime to `unix_secs`, via `utimes(2)`.
pub fn set_file_mtime(path: &Path, unix_secs: i64) -> Result<(), String> {
    let cpath = CString::new(path.to_str().ok_or("non-UTF8 path")?).map_err(|e| e.to_string())?;
    let tv = libc::timeval { tv_sec: unix_secs as libc::time_t, tv_usec: 0 };
    let times = [tv, tv];
    // SAFETY: cpath is a valid NUL-terminated C string for the lifetime of the call; times is a
    // valid 2-element array as utimes(2) requires.
    let rc = unsafe { libc::utimes(cpath.as_ptr(), times.as_ptr()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(format!("utimes({}) failed", path.display()))
    }
}

/// The ONNX Runtime shared-library filename bundled under `vendor/onnxruntime/`.
pub fn ort_lib_filename() -> &'static str {
    "libonnxruntime.dylib"
}

/// Where Adobe Camera Raw's installed camera profiles live — `dcp_store.rs`'s only source of
/// platform knowledge for that lookup (docs/windows-port.md G10). `bool` marks the per-camera-
/// subfolder shape (`Camera/`) vs the flat one-file-per-camera shape (`Adobe Standard/`) — see
/// that file's own module doc comment for what those shapes actually look like on disk.
pub fn adobe_profile_roots() -> Vec<(&'static str, PathBuf, bool)> {
    const CAMERA_TREE: &str = "Library/Application Support/Adobe/CameraRaw/CameraProfiles/Camera";
    const ADOBE_STANDARD_TREE: &str = "Library/Application Support/Adobe/CameraRaw/CameraProfiles/Adobe Standard";
    let mut roots = Vec::new();
    if let Ok(home) = home_dir() {
        roots.push(("user-camera", home.join(CAMERA_TREE), true));
    }
    roots.push(("system-camera", PathBuf::from("/").join(CAMERA_TREE), true));
    roots.push(("adobe-standard", PathBuf::from("/").join(ADOBE_STANDARD_TREE), false));
    roots
}

/// Loads a shared library the plain way — `dlopen`'s own default search behavior (RPATH/
/// DYLD_LIBRARY_PATH/cwd-adjacent, per `path`'s own directory since it's passed as a full path
/// here) has no equivalent to Windows' "a same-named system copy might resolve first" problem
/// (see the Windows sibling of this fn), so nothing extra is needed on this platform.
pub fn load_dylib(path: &std::path::Path) -> Result<libloading::Library, String> {
    unsafe { libloading::Library::new(path).map_err(|e| format!("dlopen({}): {e}", path.display())) }
}

/// Crate-manifest-relative path to the ONNX Runtime library in the DEV TREE (source checkout),
/// as opposed to `ort_lib_filename()`'s bare filename (used for the flattened *bundled* resource
/// path inside an installed app — see `tauri.conf.json`'s `bundle.resources`). Every call site
/// that dlopen()s the runtime directly from the source tree (main.rs's dev fallback, and every
/// `#[cfg(test)]` module's own dylib-path setup) should use this instead of hardcoding the
/// literal string, so a platform difference here is a one-line fix instead of an N-file grep.
pub fn ort_lib_dev_path() -> &'static str {
    "vendor/onnxruntime/libonnxruntime.dylib"
}
