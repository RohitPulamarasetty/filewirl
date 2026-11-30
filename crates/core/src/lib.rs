//! Offline operations shared by desktop entry points and the CLI.
//! Inputs are read-only; results are decoded before an exclusive final commit.
mod codec;
mod output;
mod types;

pub use codec::{convert, inspect};
pub use types::*;

use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
pub struct Cancellation(AtomicBool);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn check(&self) -> Result<(), Error> {
        if self.0.load(Ordering::Relaxed) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}

// Inspect before opening special files, then verify the opened handle as well.
// O_NONBLOCK closes the replacement-with-FIFO race on Unix without affecting regular files.
fn open_regular(path: &Path) -> Result<File, Error> {
    if !fs::metadata(path)?.is_file() {
        return Err(Error::InvalidInput("Choose a regular file.".into()));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::InvalidInput("Choose a regular file.".into()));
    }
    Ok(file)
}

/// Streaming SHA-256; does not load a file into memory or alter it.
pub fn checksum(path: &Path, cancel: &Cancellation) -> Result<String, Error> {
    let mut file = open_regular(path)?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        cancel.check()?;
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    let digest = hash.finalize();
    let mut text = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in digest {
        text.push(HEX[(byte >> 4) as usize] as char);
        text.push(HEX[(byte & 15) as usize] as char);
    }
    Ok(text)
}

pub fn capabilities() -> Vec<Capability> {
    Format::ALL
        .into_iter()
        .map(|format| Capability {
            id: format!("image.{}", format.extension()),
            input_formats: Format::ALL.to_vec(),
            output_format: format,
            description: match format {
                Format::Webp => "Static lossless WebP",
                Format::Jpeg => "JPEG with explicit quality and alpha background",
                Format::Png => "Static PNG",
            }
            .into(),
            supports_quality: format == Format::Jpeg,
            supports_target_bytes: format == Format::Jpeg,
            animation: false,
        })
        .collect()
}
