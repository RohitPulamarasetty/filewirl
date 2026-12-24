//! Files taken out of a download keep the system's "came from the internet"
//! mark, so Gatekeeper (macOS) and SmartScreen (Windows) still check them.
//! Unpacking would otherwise launder it away. Linux has no such mark that
//! anything enforces.
use std::path::Path;

/// Copy `source`'s mark to `target`, and to everything inside a folder. On
/// macOS the folder itself is marked too: an unpacked `.app` is a folder.
/// Best effort: a filesystem that cannot hold the mark is left unmarked.
pub(crate) fn carry(source: &Path, target: &Path) {
    let Some(mark) = read(source) else { return };
    apply(&mark, target);
}

fn apply(mark: &[u8], target: &Path) {
    let Ok(kind) = std::fs::symlink_metadata(target).map(|m| m.file_type()) else {
        return;
    };
    if kind.is_dir() {
        if cfg!(target_os = "macos") {
            write(target, mark);
        }
        for entry in std::fs::read_dir(target).into_iter().flatten().flatten() {
            apply(mark, &entry.path());
        }
    } else if kind.is_file() {
        write(target, mark);
    }
}

#[cfg(target_os = "macos")]
const ATTRIBUTE: &std::ffi::CStr = c"com.apple.quarantine";

#[cfg(target_os = "macos")]
fn c_path(path: &Path) -> Option<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(path.as_os_str().as_bytes()).ok()
}

#[cfg(target_os = "macos")]
pub(super) fn read(path: &Path) -> Option<Vec<u8>> {
    let path = c_path(path)?;
    let mut value = vec![0u8; 4096];
    // SAFETY: both strings are NUL terminated and `value` has the stated size.
    let length = unsafe {
        libc::getxattr(
            path.as_ptr(),
            ATTRIBUTE.as_ptr(),
            value.as_mut_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    value.truncate(usize::try_from(length).ok()?);
    Some(value)
}

#[cfg(target_os = "macos")]
pub(super) fn write(path: &Path, value: &[u8]) {
    let Some(path) = c_path(path) else { return };
    // SAFETY: both strings are NUL terminated and `value` has the stated size.
    unsafe {
        libc::setxattr(
            path.as_ptr(),
            ATTRIBUTE.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            libc::XATTR_NOFOLLOW,
        );
    }
}

#[cfg(windows)]
fn stream(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(":Zone.Identifier");
    name.into()
}

#[cfg(windows)]
pub(super) fn read(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut value = Vec::new();
    std::fs::File::open(stream(path))
        .ok()?
        .take(4096)
        .read_to_end(&mut value)
        .ok()?;
    Some(value)
}

#[cfg(windows)]
pub(super) fn write(path: &Path, value: &[u8]) {
    let _ = std::fs::write(stream(path), value);
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(super) fn read(_: &Path) -> Option<Vec<u8>> {
    None
}

#[cfg(not(any(target_os = "macos", windows)))]
pub(super) fn write(_: &Path, _: &[u8]) {}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_downloaded_files_mark_reaches_everything_unpacked_from_it() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("download.zip");
        std::fs::write(&source, b"zip").unwrap();
        let tree = dir.path().join("out");
        std::fs::create_dir_all(tree.join("inner")).unwrap();
        let file = tree.join("inner/tool.command");
        std::fs::write(&file, b"run").unwrap();
        carry(&source, &tree);
        assert_eq!(read(&file), None, "an unmarked source marks nothing");
        let mark: &[u8] = if cfg!(windows) {
            b"[ZoneTransfer]\r\nZoneId=3\r\n"
        } else {
            b"0083;00000000;Browser;"
        };
        write(&source, mark);
        carry(&source, &tree);
        assert_eq!(read(&file).as_deref(), Some(mark));
        if cfg!(target_os = "macos") {
            assert_eq!(read(&tree).as_deref(), Some(mark), "the folder itself");
            assert_eq!(read(&tree.join("inner")).as_deref(), Some(mark));
        }
    }
}
