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
    audience: Audience,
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
    commit_staged(
        stage,
        input,
        &directory,
        extension,
        custom_stem,
        audience,
        cancel,
    )
}

/// Publish an independently validated file already staged on the destination volume.
pub(crate) fn commit_staged(
    mut stage: tempfile::NamedTempFile,
    input: &Path,
    directory: &Path,
    extension: &str,
    custom_stem: Option<&std::ffi::OsStr>,
    audience: Audience,
    cancel: &Cancellation,
) -> Result<PathBuf, Error> {
    let directory = fs::canonicalize(directory)?;
    if stage.path().parent() != Some(directory.as_path()) {
        return Err(Error::InvalidOutput);
    }
    let stem = custom_stem
        .or_else(|| input.file_stem())
        .ok_or_else(|| Error::InvalidInput("The file needs a name.".into()))?;
    let stem = fitting(stem);
    audience.apply(stage.path(), false)?;
    for attempt in 0..10_000 {
        cancel.check()?;
        let mut name = stem.clone();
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
            Err(error) if no_exclusive_rename(&error.error) => {
                match claim_file(error.file.path(), &candidate) {
                    Ok(()) => {
                        // The staged name is gone; nothing is left to clean up.
                        let _ = error.file.keep();
                        return Ok(candidate);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        stage = error.file;
                    }
                    Err(e) => return Err(Error::Io(e)),
                }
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
    audience: Audience,
    cancel: &Cancellation,
) -> Result<PathBuf, Error> {
    let directory = directory.canonicalize()?;
    if stage.path().parent() != Some(directory.as_path()) {
        return Err(Error::InvalidOptions(
            "Folder staging must use the destination filesystem.".into(),
        ));
    }
    audience.apply(stage.path(), true)?;
    let stem = fitting(stem);
    for attempt in 0..10_000 {
        cancel.check()?;
        let mut name = stem.clone();
        if attempt > 0 {
            name.push(format!("-{attempt}"));
        }
        let candidate = directory.join(name);
        match rename_exclusive(stage.path(), &candidate) {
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

/// File systems stop at 255 bytes (or characters) for a name, so a very long
/// one is shortened, leaving room for a number and an extension.
fn fitting(stem: &std::ffi::OsStr) -> OsString {
    match stem.to_str() {
        Some(text) if text.len() > 230 => {
            let mut end = 230;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text[..end].trim_end_matches([' ', '.']).into()
        }
        _ => stem.to_owned(),
    }
}

/// Who may read a published output. Stages are private while they are written;
/// the result gets what the person's umask gives any new document, but never
/// lets in someone who could not read every file it was made from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Audience {
    #[cfg(unix)]
    mode: u32,
}

impl Audience {
    #[cfg(unix)]
    pub(crate) fn of<P: AsRef<Path>>(sources: impl IntoIterator<Item = P>) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let mode = sources
            .into_iter()
            .filter_map(|source| fs::metadata(source).ok())
            .fold(0o666 & !umask(), |mode, meta| {
                mode & (meta.permissions().mode() | 0o600)
            });
        Self { mode }
    }
    #[cfg(not(unix))]
    pub(crate) fn of<P: AsRef<Path>>(_sources: impl IntoIterator<Item = P>) -> Self {
        Self {}
    }

    #[cfg(unix)]
    fn apply(self, path: &Path, directory: bool) -> Result<(), Error> {
        use std::os::unix::fs::PermissionsExt;
        // Whoever may read a folder may also open it.
        let search = if directory {
            (self.mode & 0o444) >> 2
        } else {
            0
        };
        fs::set_permissions(path, fs::Permissions::from_mode(self.mode | search))?;
        Ok(())
    }
    #[cfg(not(unix))]
    fn apply(self, _path: &Path, _directory: bool) -> Result<(), Error> {
        Ok(())
    }
}

/// The umask can only be read by setting it, so that happens once, with a
/// value that keeps anything created in between private.
#[cfg(unix)]
fn umask() -> u32 {
    static UMASK: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    #[allow(clippy::unnecessary_cast)] // 16 bits on macOS, 32 on Linux
    *UMASK.get_or_init(|| unsafe {
        let current = libc::umask(0o077);
        libc::umask(current);
        current as u32
    })
}

/// Whether this is the `._name` companion in which macOS keeps the extra
/// attributes of `name` on exFAT and FAT drives. Other files may start with
/// `._` too, and those belong to the person.
pub(crate) fn is_companion(path: &Path) -> bool {
    use std::io::Read;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let Some(owner) = name.strip_prefix("._") else {
        return false;
    };
    let mut magic = [0; 4];
    path.with_file_name(owner).exists()
        && fs::File::open(path).is_ok_and(|mut f| f.read_exact(&mut magic).is_ok())
        && magic == [0, 5, 0x16, 7]
}

/// How many results a staging folder holds.
pub(crate) fn staged_count(folder: &Path) -> std::io::Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(folder)? {
        count += usize::from(!is_companion(&entry?.path()));
    }
    Ok(count)
}

/// Rename a file or folder without ever replacing what is at `destination`.
pub(crate) fn rename_exclusive(source: &Path, destination: &Path) -> std::io::Result<()> {
    match rename_directory_exclusive(source, destination) {
        Err(error) if no_exclusive_rename(&error) => {
            if fs::symlink_metadata(source)?.is_dir() {
                claim_directory(source, destination)
            } else {
                claim_file(source, destination)
            }
        }
        result => result,
    }
}

/// exFAT and FAT drives (most memory cards and USB sticks) and some network
/// shares cannot rename "only if the name is free" in one step.
fn no_exclusive_rename(error: &std::io::Error) -> bool {
    #[cfg(unix)]
    let refused = matches!(
        error.raw_os_error(),
        Some(code) if code == libc::ENOTSUP
            || code == libc::EOPNOTSUPP
            || code == libc::ENOSYS
            || code == libc::EINVAL
    );
    #[cfg(not(unix))]
    let refused = false;
    refused || error.kind() == std::io::ErrorKind::Unsupported
}

/// On those drives: take the name with an exclusive create, which every file
/// system honours, then move the finished file onto our own empty placeholder.
fn claim_file(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    fs::rename(source, destination).inspect_err(|_| {
        let _ = fs::remove_file(destination);
    })
}

fn claim_directory(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir(destination)?;
    // Windows cannot rename onto a folder, even an empty one.
    #[cfg(windows)]
    fs::remove_dir(destination)?;
    fs::rename(source, destination).inspect_err(|_| {
        let _ = fs::remove_dir(destination);
    })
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
        let file = commit(
            b"output",
            &input,
            folder.path(),
            "webp",
            None,
            Audience::of([&input]),
            &cancel,
        )
        .unwrap();
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o666 & !umask()
        );
        let root = folder.path().canonicalize().unwrap();
        let stage = tempfile::Builder::new().tempdir_in(&root).unwrap();
        let published = commit_directory(
            stage,
            folder.path(),
            "frames".as_ref(),
            Audience::of([&input]),
            &cancel,
        )
        .unwrap();
        assert_eq!(
            fs::metadata(&published).unwrap().permissions().mode() & 0o777,
            0o777 & !umask()
        );
        assert_eq!(fs::read(&input).unwrap(), b"source");
    }

    #[test]
    fn a_result_is_as_private_as_its_most_private_source() {
        let folder = tempfile::tempdir().unwrap();
        let [open, private] = ["open.pdf", "private.pdf"].map(|n| folder.path().join(n));
        for (path, mode) in [(&open, 0o644), (&private, 0o600)] {
            fs::write(path, b"source").unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        }
        let cancel = Cancellation::default();
        let audience = Audience::of([&open, &private]);
        let file = commit(b"x", &open, folder.path(), "zip", None, audience, &cancel).unwrap();
        let root = folder.path().canonicalize().unwrap();
        let stage = tempfile::Builder::new().tempdir_in(&root).unwrap();
        let made = commit_directory(stage, &root, "out".as_ref(), audience, &cancel).unwrap();
        for (path, mode) in [(&file, 0o600), (&made, 0o700)] {
            let found = fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(found, mode, "{}", path.display());
        }
    }

    #[test]
    fn only_real_companions_are_left_out_of_the_count() {
        let folder = tempfile::tempdir().unwrap();
        for (name, bytes) in [
            ("page-1.png", &b"picture"[..]),
            ("._page-1.png", b"\0\x05\x16\x07rest"),
            ("._report-page-1.png", b"picture"),
            ("._page-2.png", b"\0\x05\x16\x07no owner"),
        ] {
            fs::write(folder.path().join(name), bytes).unwrap();
        }
        assert_eq!(staged_count(folder.path()).unwrap(), 3);
    }

    #[test]
    fn very_long_names_are_shortened() {
        let folder = tempfile::tempdir().unwrap();
        let input = folder.path().join(format!("{}.png", "é".repeat(120)));
        let cancel = Cancellation::default();
        let name = std::ffi::OsString::from(format!("{} converted", "é".repeat(120)));
        let first = commit(
            b"a",
            &input,
            folder.path(),
            "webp",
            Some(&name),
            Audience::of([&input]),
            &cancel,
        )
        .unwrap();
        let second = commit(
            b"b",
            &input,
            folder.path(),
            "webp",
            Some(&name),
            Audience::of([&input]),
            &cancel,
        )
        .unwrap();
        assert!(second.file_name().unwrap().len() <= 255 && first != second);
    }

    #[test]
    fn drives_without_exclusive_rename_still_never_replace() {
        let folder = tempfile::tempdir().unwrap();
        let [source, taken, free] = ["new", "taken", "free"].map(|n| folder.path().join(n));
        fs::write(&source, b"new").unwrap();
        fs::write(&taken, b"mine").unwrap();
        let error = claim_file(&source, &taken).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&taken).unwrap(), b"mine");
        claim_file(&source, &free).unwrap();
        assert_eq!(fs::read(&free).unwrap(), b"new");
        assert!(!source.exists());

        let [staged, full, empty] = ["staged", "full", "empty"].map(|n| folder.path().join(n));
        fs::create_dir(&staged).unwrap();
        fs::write(staged.join("part"), b"part").unwrap();
        fs::create_dir(&full).unwrap();
        fs::create_dir(&empty).unwrap();
        for existing in [&full, &empty] {
            let error = claim_directory(&staged, existing).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        }
        let published = folder.path().join("published");
        claim_directory(&staged, &published).unwrap();
        assert_eq!(fs::read(published.join("part")).unwrap(), b"part");
    }
}
