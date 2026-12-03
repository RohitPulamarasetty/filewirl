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
    let stem = custom_stem
        .or_else(|| input.file_stem())
        .ok_or_else(|| Error::InvalidInput("The file needs a name.".into()))?;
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
