use crate::{Cancellation, Error};
use std::{
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// A stage is exclusively created with restrictive tempfile permissions in the
/// destination directory. Only this handle owns and cleans up its temporary path.
pub(crate) fn commit(
    bytes: &[u8],
    input: &Path,
    directory: &Path,
    extension: &str,
    custom_stem: Option<&std::ffi::OsStr>,
    cancel: &Cancellation,
) -> Result<PathBuf, Error> {
    cancel.check()?;
    let directory = fs::canonicalize(directory)?;
    if !directory.is_dir() {
        return Err(Error::InvalidInput(
            "Choose an existing output directory.".into(),
        ));
    }
    let mut stage = tempfile::Builder::new()
        .prefix(".filewirl-")
        .suffix(".part")
        .tempfile_in(&directory)?;
    stage.write_all(bytes)?;
    stage.as_file().sync_all()?;
    commit_staged(stage, input, &directory, extension, custom_stem, cancel)
}

/// Publish an independently validated file already staged on the destination volume.
pub(crate) fn commit_staged(
    mut stage: tempfile::NamedTempFile,
    input: &Path,
    directory: &Path,
    extension: &str,
    custom_stem: Option<&std::ffi::OsStr>,
    cancel: &Cancellation,
) -> Result<PathBuf, Error> {
    let directory = fs::canonicalize(directory)?;
    if stage.path().parent() != Some(directory.as_path()) {
        return Err(Error::InvalidOutput);
    }
    let stem = custom_stem
        .or_else(|| input.file_stem())
        .ok_or_else(|| Error::InvalidInput("The file needs a name.".into()))?;
    publishable(stage.path(), 0o644)?;
    for attempt in 0..10_000 {
        cancel.check()?;
        let mut name = OsString::from(stem);
        if attempt > 0 {
            name.push(format!("-{attempt}"))
        }
        name.push(format!(".{extension}"));
        let candidate = directory.join(name);
        match stage.persist_noclobber(&candidate) {
            Ok(_) => return Ok(candidate),
            Err(error)
                if error.error.kind() == std::io::ErrorKind::AlreadyExists
                    || fs::symlink_metadata(&candidate).is_ok() =>
            {
                stage = error.file;
            }
            Err(error) => return Err(Error::Io(error.error)),
        }
    }
    Err(Error::CollisionLimit)
}

/// Commit a fully validated same-parent staging directory without replacing
/// even an empty directory or symlink. No check-then-rename fallback is safe.
pub(crate) fn commit_directory(
    stage: tempfile::TempDir,
    directory: &Path,
    stem: &std::ffi::OsStr,
    cancel: &Cancellation,
) -> Result<PathBuf, Error> {
    let directory = directory.canonicalize()?;
    if stage.path().parent() != Some(directory.as_path()) {
        return Err(Error::InvalidOptions(
            "Folder staging must use the destination filesystem.".into(),
        ));
    }
    publishable(stage.path(), 0o755)?;
    for attempt in 0..10_000 {
        cancel.check()?;
        let mut name = OsString::from(stem);
        if attempt > 0 {
            name.push(format!("-{attempt}"));
        }
        let candidate = directory.join(name);
        match rename_directory_exclusive(stage.path(), &candidate) {
            Ok(()) => {
                let _old_name = stage.keep();
                return Ok(candidate);
            }
            Err(error)
                if error.kind() == std::io::ErrorKind::AlreadyExists
                    || fs::symlink_metadata(&candidate).is_ok() => {}
            Err(error) => return Err(Error::Io(error)),
        }
    }
    Err(Error::CollisionLimit)
}

/// Stages are private while they are written. A published output gets the
/// ordinary permissions of a document the person saved themselves.
#[cfg(unix)]
fn publishable(path: &Path, mode: u32) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    Ok(())
}
#[cfg(not(unix))]
fn publishable(_path: &Path, _mode: u32) -> Result<(), Error> {
    Ok(())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn rename_directory_exclusive(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let source = std::ffi::CString::new(source.as_os_str().as_bytes())?;
    let destination = std::ffi::CString::new(destination.as_os_str().as_bytes())?;
    // These NUL-terminated paths live for the syscall. Both operands have the
    // same verified parent; the flags forbid replacement inside the OS call.
    #[cfg(target_os = "macos")]
    let result =
        unsafe { libc::renamex_np(source.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
#[cfg(windows)]
fn rename_directory_exclusive(source: &Path, destination: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |path: &Path| -> std::io::Result<Vec<u16>> {
        let mut value = path.as_os_str().encode_wide().collect::<Vec<_>>();
        if value.contains(&0) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "NUL in folder path.",
            ));
        }
        value.push(0);
        Ok(value)
    };
    let source = wide(source)?;
    let destination = wide(destination)?;
    // No REPLACE_EXISTING or COPY_ALLOWED: same-volume directory move only,
    // retaining any existing target. Buffers remain alive through the call.
    let result = unsafe {
        windows_sys::Win32::Storage::FileSystem::MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            0,
        )
    };
    if result != 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn rename_directory_exclusive(_source: &Path, _destination: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Exclusive folder commits are unavailable on this platform.",
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn published_outputs_are_readable_like_saved_documents() {
        let folder = tempfile::tempdir().unwrap();
        let input = folder.path().join("photo.png");
        fs::write(&input, b"source").unwrap();
        let cancel = Cancellation::default();
        let file = commit(b"output", &input, folder.path(), "webp", None, &cancel).unwrap();
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o644
        );
        let root = folder.path().canonicalize().unwrap();
        let stage = tempfile::Builder::new().tempdir_in(&root).unwrap();
        let published = commit_directory(stage, folder.path(), "frames".as_ref(), &cancel).unwrap();
        assert_eq!(
            fs::metadata(&published).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(fs::read(&input).unwrap(), b"source");
    }
}

/// Rename a file without ever replacing whatever is at `destination`.
pub(crate) fn rename_exclusive(source: &Path, destination: &Path) -> std::io::Result<()> {
    rename_directory_exclusive(source, destination)
}
