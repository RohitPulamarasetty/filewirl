//! A per-user OS file lock bounds jobs across the native shell, Studio and CLI.
//! The lock contains no input paths or content and is released by the OS on exit.
use filewirl_core::{Cancellation, Error};
use std::{
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

pub struct Lease {
    _file: File,
}
fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "The private worker directory is not safe to use.",
    )
}
fn private_directory() -> Result<PathBuf, Error> {
    #[cfg(unix)]
    let path = {
        // The system's effective UID is used only for isolating runtime state.
        let uid = unsafe { libc::geteuid() };
        std::env::temp_dir().join(format!("filewirl-worker-{uid}"))
    };
    #[cfg(not(unix))]
    let path = std::env::temp_dir().join("Filewirl-worker");
    #[cfg(unix)]
    let creation = {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&path)
    };
    #[cfg(not(unix))]
    let creation = fs::create_dir(&path);
    if let Err(error) = creation
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(error.into());
    }
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_dir() || metadata.is_symlink() {
        return Err(denied().into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if metadata.uid() != unsafe { libc::geteuid() }
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err(denied().into());
        }
    }
    Ok(path)
}
fn open_lock(directory: &Path) -> Result<File, Error> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let path = directory.join("processing.lock");
    if fs::symlink_metadata(&path).is_ok_and(|m| m.is_symlink() || !m.is_file()) {
        return Err(denied().into());
    }
    let file = options.open(&path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(denied().into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        if metadata.uid() != unsafe { libc::geteuid() }
            || metadata.nlink() != 1
            || metadata.permissions().mode() & 0o077 != 0
        {
            return Err(denied().into());
        }
    }
    Ok(file)
}
fn acquire_in(directory: &Path, cancel: &Cancellation) -> Result<Lease, Error> {
    let file = open_lock(directory)?;
    let start = Instant::now();
    loop {
        cancel.check()?;
        match file.try_lock() {
            Ok(()) => return Ok(Lease { _file: file }),
            Err(fs::TryLockError::WouldBlock) => {
                if start.elapsed() > Duration::from_secs(300) {
                    return Err(Error::InvalidInput(
                        "Another job is still running. Try again when it finishes.".into(),
                    ));
                }
                thread::sleep(Duration::from_millis(40));
            }
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
    }
}
pub fn acquire(cancel: &Cancellation) -> Result<Lease, Error> {
    acquire_in(&private_directory()?, cancel)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lease_releases_without_deleting_or_truncating_the_lock() {
        let d = tempfile::tempdir().unwrap();
        let c = Cancellation::default();
        let first = acquire_in(d.path(), &c).unwrap();
        assert!(matches!(
            open_lock(d.path()).unwrap().try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        drop(first);
        let _next = acquire_in(d.path(), &c).unwrap();
    }
    #[test]
    fn a_waiting_worker_can_cancel() {
        let d = tempfile::tempdir().unwrap();
        let c = Cancellation::default();
        let _first = acquire_in(d.path(), &c).unwrap();
        c.cancel();
        assert!(matches!(acquire_in(d.path(), &c), Err(Error::Cancelled)));
    }
    #[cfg(unix)]
    #[test]
    fn a_lock_symlink_is_rejected_without_touching_its_target() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("protected");
        fs::write(&p, b"preserved").unwrap();
        std::os::unix::fs::symlink(&p, d.path().join("processing.lock")).unwrap();
        assert!(acquire_in(d.path(), &Cancellation::default()).is_err());
        assert_eq!(fs::read(p).unwrap(), b"preserved");
    }
}
