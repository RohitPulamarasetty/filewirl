//! Decoding AV1 in a throwaway process.
//!
//! The AV1 decoder reaches C-ABI code where a fault on a damaged file aborts
//! the process rather than returning an error. A program that can start a copy
//! of itself calls [`isolate_decoders`] first thing; its AVIF decoding then
//! happens in a child, so a damaged picture is an ordinary error and the rest
//! of the job carries on.

use crate::Error;
use image::{DynamicImage, RgbImage, RgbaImage};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::OnceLock,
};

const FLAG: &str = "--filewirl-decode-av1";
const RGB: u8 = 3;
const RGBA: u8 = 4;
/// Added to the channels when each sample takes two bytes.
const DEEP: u8 = 0x10;

static HOST: OnceLock<PathBuf> = OnceLock::new();

/// Call at the very start of `main`. When this process was started to decode
/// one picture, it does so and exits; otherwise later AVIF decoding in this
/// process uses such children.
pub fn isolate_decoders() {
    if std::env::args_os().nth(1).is_some_and(|a| a == FLAG) {
        std::process::exit(if serve().is_some() { 0 } else { 1 });
    }
    if let Ok(path) = std::env::current_exe() {
        let _ = HOST.set(path);
    }
}

/// The child: one AVIF on standard input, its pixels on standard output.
fn serve() -> Option<()> {
    let mut data = Vec::new();
    std::io::stdin()
        .take(crate::max_input_bytes())
        .read_to_end(&mut data)
        .ok()?;
    let image = crate::modern::av1_in_process(&data).ok()?;
    let (channels, width, height) = match &image {
        DynamicImage::ImageRgb8(i) => (RGB, i.width(), i.height()),
        DynamicImage::ImageRgba8(i) => (RGBA, i.width(), i.height()),
        DynamicImage::ImageRgb16(i) => (RGB | DEEP, i.width(), i.height()),
        DynamicImage::ImageRgba16(i) => (RGBA | DEEP, i.width(), i.height()),
        _ => return None,
    };
    let mut out = std::io::stdout().lock();
    out.write_all(&[channels]).ok()?;
    out.write_all(&width.to_le_bytes()).ok()?;
    out.write_all(&height.to_le_bytes()).ok()?;
    out.write_all(image.as_bytes()).ok()?;
    out.flush().ok()
}

/// Decodes in a child when this program offers one; `None` when it does not.
pub(crate) fn av1(data: &[u8]) -> Option<Result<DynamicImage, Error>> {
    HOST.get().map(|host| child(host, data))
}

fn child(host: &PathBuf, data: &[u8]) -> Result<DynamicImage, Error> {
    let failed = || Error::InvalidInput("The AVIF image could not be decoded.".into());
    let mut command = Command::new(host);
    command
        .arg(FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // Its own group: Ctrl+C reaches the parent, which decides what to stop.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    // No console window flashing up behind the application.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
    let mut process = command.spawn()?;
    // The child reads everything before it writes, so this cannot deadlock. A
    // child that died early only makes the write fail; its status says why.
    if let Some(mut input) = process.stdin.take() {
        let _ = input.write_all(data);
    }
    let pixels = process.stdout.take().and_then(read_pixels);
    let status = process.wait()?;
    pixels.filter(|_| status.success()).ok_or_else(failed)
}

fn read_pixels(mut out: impl Read) -> Option<DynamicImage> {
    let mut header = [0u8; 9];
    out.read_exact(&mut header).ok()?;
    let width = u32::from_le_bytes(header[1..5].try_into().ok()?);
    let height = u32::from_le_bytes(header[5..].try_into().ok()?);
    let (channels, deep) = (header[0] & !DEEP, header[0] & DEEP != 0);
    if !matches!(channels, RGB | RGBA)
        || width > crate::MAX_DIMENSION
        || height > crate::MAX_DIMENSION
        || u64::from(width) * u64::from(height) > crate::max_pixels()
    {
        return None;
    }
    let samples = width as usize * height as usize * usize::from(channels);
    if deep {
        let mut raw = vec![0; samples * 2];
        out.read_exact(&mut raw).ok()?;
        let raw = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_ne_bytes(*b))
            .collect();
        return if channels == RGB {
            image::ImageBuffer::from_raw(width, height, raw).map(DynamicImage::ImageRgb16)
        } else {
            image::ImageBuffer::from_raw(width, height, raw).map(DynamicImage::ImageRgba16)
        };
    }
    let mut raw = vec![0; samples];
    out.read_exact(&mut raw).ok()?;
    if channels == RGB {
        RgbImage::from_raw(width, height, raw).map(DynamicImage::ImageRgb8)
    } else {
        RgbaImage::from_raw(width, height, raw).map(DynamicImage::ImageRgba8)
    }
}
