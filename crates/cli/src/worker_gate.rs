//! Per-user OS file locks bound jobs across the native shell, Studio and CLI.
//! One lock file is one slot; a caller that may run several workers at once
//! says so in FILEWIRL_WORKER_SLOTS (1 to 16, default 1) and takes any free
//! slot below that number. The locks contain no input paths or content and are
//! released by the OS on exit. Opening and previewing files has a line of its
//! own, so it never waits for a conversion.
use filewirl_core::{Cancellation, Error};
use std::{
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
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
fn open_lock(directory: &Path, line: &str, slot: usize) -> Result<File, Error> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    // Slot 0 keeps the original name so older and newer builds still exclude each other.
    let path = directory.join(if slot == 0 {
        format!("{line}.lock")
    } else {
        format!("{line}-{slot}.lock")
    });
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
fn acquire_in(directory: &Path, cancel: &Cancellation, slots: usize) -> Result<Lease, Error> {
    acquire_line(directory, JOBS, cancel, slots)
}
fn acquire_line(
    directory: &Path,
    line: &str,
    cancel: &Cancellation,
    slots: usize,
) -> Result<Lease, Error> {
    let slots = slots.clamp(1, MAX_SLOTS);
    // The front of the line. Only the one there looks for a slot; else a job
    // that has just come could take each one that frees, and others wait on.
    let front = open_lock(directory, &format!("{line}-next-{slots}"), 0)?;
    let _front = wait(&[front], cancel)?;
    let files = (0..slots)
        .map(|slot| open_lock(directory, line, slot))
        .collect::<Result<Vec<_>, _>>()?;
    wait(&files, cancel)
}
/// The first of `files` that frees.
fn wait(files: &[File], cancel: &Cancellation) -> Result<Lease, Error> {
    // No time limit: a long film ahead in the line is no reason to fail. The
    // system frees the lock if its owner dies, and the wait can be cancelled.
    loop {
        cancel.check()?;
        let mut files = files.iter().map(File::try_clone);
        for file in files.by_ref() {
            let file = file?;
            match file.try_lock() {
                Ok(()) => return Ok(Lease { _file: file }),
                Err(fs::TryLockError::WouldBlock) => {}
                Err(fs::TryLockError::Error(error)) => return Err(error.into()),
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
}
const MAX_SLOTS: usize = 16;
const JOBS: &str = "processing";
const READING: &str = "reading";
fn requested_slots() -> usize {
    std::env::var("FILEWIRL_WORKER_SLOTS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(1)
}
pub fn acquire(cancel: &Cancellation) -> Result<Lease, Error> {
    acquire_in(&private_directory()?, cancel, requested_slots())
}
/// For work that only reads a file to show it: one at a time, beside any job.
pub fn acquire_reading(cancel: &Cancellation) -> Result<Lease, Error> {
    acquire_line(&private_directory()?, READING, cancel, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lease_releases_without_deleting_or_truncating_the_lock() {
        let d = tempfile::tempdir().unwrap();
        let c = Cancellation::default();
        let first = acquire_in(d.path(), &c, 1).unwrap();
        assert!(matches!(
            open_lock(d.path(), JOBS, 0).unwrap().try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        drop(first);
        let _next = acquire_in(d.path(), &c, 1).unwrap();
    }
    #[test]
    fn reading_does_not_wait_for_a_job_but_takes_turns_with_other_reading() {
        let d = tempfile::tempdir().unwrap();
        let c = Cancellation::default();
        let _job = acquire_in(d.path(), &c, 1).unwrap();
        let _reading = acquire_line(d.path(), READING, &c, 1).unwrap();
        c.cancel();
        assert!(matches!(
            acquire_line(d.path(), READING, &c, 1),
            Err(Error::Cancelled)
        ));
    }
    #[test]
    fn a_waiting_worker_can_cancel() {
        let d = tempfile::tempdir().unwrap();
        let c = Cancellation::default();
        let _first = acquire_in(d.path(), &c, 1).unwrap();
        c.cancel();
        assert!(matches!(acquire_in(d.path(), &c, 1), Err(Error::Cancelled)));
    }
    #[test]
    fn extra_slots_let_workers_run_side_by_side_but_no_further() {
        let d = tempfile::tempdir().unwrap();
        let c = Cancellation::default();
        let first = acquire_in(d.path(), &c, 2).unwrap();
        let _second = acquire_in(d.path(), &c, 2).unwrap();
        // Both slots are taken, so a third worker must wait and can cancel.
        c.cancel();
        assert!(matches!(acquire_in(d.path(), &c, 2), Err(Error::Cancelled)));
        drop(first);
        let fresh = Cancellation::default();
        assert!(acquire_in(d.path(), &fresh, 2).is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn a_lock_symlink_is_rejected_without_touching_its_target() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("protected");
        fs::write(&p, b"preserved").unwrap();
        std::os::unix::fs::symlink(&p, d.path().join("processing.lock")).unwrap();
        assert!(acquire_in(d.path(), &Cancellation::default(), 1).is_err());
        assert_eq!(fs::read(p).unwrap(), b"preserved");
    }

    #[test]
    fn a_job_that_just_came_does_not_overtake_one_that_waits() {
        let d = tempfile::tempdir().unwrap();
        let go = Cancellation::default();
        let running = acquire_in(d.path(), &go, 1).unwrap();
        let path = d.path().to_path_buf();
        let (send, order) = std::sync::mpsc::channel();
        let first = {
            let (send, path) = (send.clone(), path.clone());
            thread::spawn(move || {
                let lease = acquire_in(&path, &Cancellation::default(), 1).unwrap();
                send.send("waited").unwrap();
                drop(lease);
            })
        };
        thread::sleep(Duration::from_millis(200));
        drop(running);
        // Asks the moment the slot is free, long before the other looks again.
        let lease = acquire_in(&path, &go, 1).unwrap();
        send.send("just came").unwrap();
        drop(lease);
        first.join().unwrap();
        assert_eq!(order.recv().unwrap(), "waited");
    }
}
