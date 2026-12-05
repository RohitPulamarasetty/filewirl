//! Encoder-only FFI. Compressed inputs continue through the Rust decoder.
//! Calls are synchronous, thread_level=0, and the callback context and source
//! raster outlive the C call. Callback functions cannot unwind across FFI.
use crate::{Cancellation, Error, MAX_INPUT_BYTES, MAX_LOSSY_WEBP_PIXELS};
use image::DynamicImage;
use libwebp_sys as ffi;
use std::{
    ffi::{c_int, c_void},
    io::Write,
    mem::MaybeUninit,
};

// The bundled C build omits its optional thread synchronization. Serialize
// all DSP initialization/encoding/free calls inside this process; workers in
// other processes have separate C state. Waiting remains cancellable.
static ENCODER: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn admission(cancel: &Cancellation) -> Result<std::sync::MutexGuard<'static, ()>, Error> {
    loop {
        cancel.check()?;
        match ENCODER.try_lock() {
            Ok(guard) => return Ok(guard),
            Err(std::sync::TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(2))
            }
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err(Error::InvalidInput(
                    "The WebP encoder is unavailable after an internal failure.".into(),
                ));
            }
        }
    }
}

pub(crate) fn version() -> String {
    // Read-only ABI version query; no decoder or DSP state is initialized.
    let value = unsafe { ffi::WebPGetEncoderVersion() } as u32;
    format!(
        "libwebp {}.{}.{}",
        value >> 16,
        (value >> 8) & 255,
        value & 255
    )
}

struct Picture(ffi::WebPPicture);
impl Drop for Picture {
    fn drop(&mut self) {
        // Initialized by the matching pinned encoder ABI. Free handles partial
        // import/encode allocations too, including cancellation and write errors.
        unsafe { ffi::WebPPictureFree(&mut self.0) };
    }
}
struct Context<'a> {
    output: Vec<u8>,
    cancel: &'a Cancellation,
    limited: bool,
    allocation_failed: bool,
}
extern "C" fn write(data: *const u8, len: usize, picture: *const ffi::WebPPicture) -> c_int {
    if picture.is_null() {
        return 0;
    }
    // libwebp supplies this initialized picture and the live synchronous context.
    let pointer = unsafe { (*picture).custom_ptr.cast::<Context<'_>>() };
    if pointer.is_null() {
        return 0;
    }
    let context = unsafe { &mut *pointer };
    if context.cancel.check().is_err() {
        return 0;
    }
    if len == 0 {
        return 1;
    }
    if data.is_null() {
        return 0;
    }
    if context
        .output
        .len()
        .checked_add(len)
        .is_none_or(|size| size as u64 > MAX_INPUT_BYTES)
    {
        context.limited = true;
        return 0;
    }
    if context.output.try_reserve_exact(len).is_err() {
        context.allocation_failed = true;
        return 0;
    }
    // The encoder owns this valid byte segment until its writer returns.
    context
        .output
        .extend_from_slice(unsafe { std::slice::from_raw_parts(data, len) });
    1
}
extern "C" fn progress(_percent: c_int, picture: *const ffi::WebPPicture) -> c_int {
    if picture.is_null() {
        return 0;
    }
    let pointer = unsafe { (*picture).custom_ptr.cast::<Context<'_>>() };
    if pointer.is_null() {
        return 0;
    }
    // No mutable state here; the only shared operation is an atomic cancel read.
    i32::from(unsafe { (*pointer).cancel.check().is_ok() })
}
fn initialize(quality: u8) -> Result<(ffi::WebPConfig, Picture), Error> {
    // Bindings contain C scalars and nullable pointers/callbacks. Zeroing before
    // the version-checked C initializers leaves no uninitialized extension fields.
    let mut config = MaybeUninit::<ffi::WebPConfig>::zeroed();
    let mut picture = MaybeUninit::<ffi::WebPPicture>::zeroed();
    let initialized = unsafe {
        ffi::WebPConfigInitInternal(
            config.as_mut_ptr(),
            ffi::WEBP_PRESET_DEFAULT,
            f32::from(quality),
            ffi::WEBP_ENCODER_ABI_VERSION,
        ) != 0
            && ffi::WebPPictureInitInternal(picture.as_mut_ptr(), ffi::WEBP_ENCODER_ABI_VERSION)
                != 0
    };
    if !initialized {
        return Err(Error::InvalidInput(
            "The bundled WebP encoder ABI could not initialize.".into(),
        ));
    }
    let mut config = unsafe { config.assume_init() };
    let picture = Picture(unsafe { picture.assume_init() });
    config.lossless = 0;
    config.method = 4;
    config.alpha_quality = 100;
    config.thread_level = 0;
    config.exact = 1;
    if unsafe { ffi::WebPValidateConfig(&config) } == 0 {
        return Err(Error::InvalidOptions(
            "The WebP encoder rejected its compression settings.".into(),
        ));
    }
    Ok((config, picture))
}
pub(crate) fn encode(
    image: &DynamicImage,
    quality: u8,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    cancel: &Cancellation,
) -> Result<Vec<u8>, Error> {
    cancel.check()?;
    let (width, height) = (image.width(), image.height());
    if width == 0
        || height == 0
        || width > 16383
        || height > 16383
        || u64::from(width) * u64::from(height) > MAX_LOSSY_WEBP_PIXELS
    {
        return Err(Error::InvalidOptions(
            "WebP images can be at most 16,383 pixels on each side. Resize larger images first."
                .into(),
        ));
    }
    if !(1..=100).contains(&quality) {
        return Err(Error::InvalidOptions(
            "WebP quality must be between 1 and 100.".into(),
        ));
    }
    let guard = admission(cancel)?;
    let rgba = image.to_rgba8();
    let (config, mut picture) = initialize(quality)?;
    let mut context = Context {
        output: Vec::new(),
        cancel,
        limited: false,
        allocation_failed: false,
    };
    picture.0.width = width as c_int;
    picture.0.height = height as c_int;
    picture.0.use_argb = 0;
    picture.0.writer = Some(write);
    picture.0.progress_hook = Some(progress);
    picture.0.custom_ptr = std::ptr::from_mut(&mut context).cast::<c_void>();
    // rgba has exactly width*height*4 bytes; dimensions and stride fit c_int.
    // Import copies into picture-owned memory, released by Picture on every path.
    let imported =
        unsafe { ffi::WebPPictureImportRGBA(&mut picture.0, rgba.as_ptr(), (width * 4) as c_int) };
    cancel.check()?;
    if imported == 0 {
        return Err(Error::InvalidInput(
            "The WebP encoder could not import this raster.".into(),
        ));
    }
    let encoded = unsafe { ffi::WebPEncode(&config, &mut picture.0) };
    cancel.check()?;
    if context.limited {
        return Err(Error::TooLarge);
    }
    if context.allocation_failed {
        return Err(Error::InvalidInput(
            "The WebP encoder output buffer could not be allocated.".into(),
        ));
    }
    if encoded == 0 {
        return Err(Error::InvalidInput(format!(
            "The WebP encoder failed (code {}).",
            picture.0.error_code
        )));
    }
    // Destroy C picture allocations before moving the callback context's output.
    drop(picture);
    drop(guard);
    metadata(context.output, width, height, icc, exif)
}
fn chunk(output: &mut crate::codec::BoundedBytes, tag: &[u8; 4], data: &[u8]) -> Result<(), Error> {
    output.write_all(tag)?;
    output.write_all(
        &u32::try_from(data.len())
            .map_err(|_| Error::TooLarge)?
            .to_le_bytes(),
    )?;
    output.write_all(data)?;
    if !data.len().is_multiple_of(2) {
        output.write_all(&[0])?;
    }
    Ok(())
}
fn metadata(
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
) -> Result<Vec<u8>, Error> {
    if bytes.get(..4) != Some(b"RIFF")
        || bytes.get(8..12) != Some(b"WEBP")
        || u32::from_le_bytes(
            bytes
                .get(4..8)
                .ok_or(Error::InvalidOutput)?
                .try_into()
                .unwrap(),
        ) as usize
            + 8
            != bytes.len()
    {
        return Err(Error::InvalidOutput);
    }
    let mut at = 12usize;
    let mut chunks = Vec::new();
    let mut flags = 0u8;
    let mut image = false;
    let mut alpha = false;
    let mut extended = false;
    while at < bytes.len() {
        let header = bytes.get(at..at + 8).ok_or(Error::InvalidOutput)?;
        let length = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        let end = at
            .checked_add(8)
            .and_then(|n| n.checked_add(length))
            .filter(|end| *end <= bytes.len())
            .ok_or(Error::InvalidOutput)?;
        let data = &bytes[at + 8..end];
        let tag: &[u8; 4] = header[..4].try_into().unwrap();
        match tag {
            b"VP8X" => {
                if extended
                    || at != 12
                    || data.len() != 10
                    || data[0] & !0x10 != 0
                    || data[1..4] != [0, 0, 0]
                {
                    return Err(Error::InvalidOutput);
                }
                extended = true;
                flags = data[0];
                let dimension = |s: &[u8]| {
                    u32::from(s[0]) + (u32::from(s[1]) << 8) + (u32::from(s[2]) << 16) + 1
                };
                if dimension(&data[4..7]) != width || dimension(&data[7..10]) != height {
                    return Err(Error::InvalidOutput);
                }
            }
            b"ALPH" => {
                if alpha || image {
                    return Err(Error::InvalidOutput);
                }
                alpha = true;
                chunks.push((tag, data));
            }
            b"VP8 " => {
                if image {
                    return Err(Error::InvalidOutput);
                }
                image = true;
                chunks.push((tag, data));
            }
            _ => return Err(Error::InvalidOutput),
        }
        at = end
            .checked_add(length % 2)
            .filter(|end| *end <= bytes.len())
            .ok_or(Error::InvalidOutput)?;
    }
    if !image || alpha != (flags & 0x10 != 0) {
        return Err(Error::InvalidOutput);
    }
    if icc.is_none() && exif.is_none() {
        return Ok(bytes);
    }
    if icc.is_some() {
        flags |= 0x20;
    }
    if exif.is_some() {
        flags |= 0x08;
    }
    let mut output = crate::codec::BoundedBytes::default();
    output.write_all(b"RIFF\0\0\0\0WEBP")?;
    let mut header = [0u8; 10];
    header[0] = flags;
    header[4..7].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
    header[7..10].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
    chunk(&mut output, b"VP8X", &header)?;
    if let Some(icc) = icc {
        chunk(&mut output, b"ICCP", icc)?;
    }
    for (tag, data) in chunks {
        chunk(&mut output, tag, data)?;
    }
    if let Some(exif) = exif {
        chunk(&mut output, b"EXIF", exif)?;
    }
    let mut bytes = output.into_inner();
    let length = u32::try_from(bytes.len() - 8).map_err(|_| Error::TooLarge)?;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    Ok(bytes)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_encoder_version_and_callback_abort_are_real() {
        // Repository config disables ambient vcpkg/system selection; both locked
        // binding versions build their bundled libwebp 1.5.0 source.
        assert_eq!(unsafe { ffi::WebPGetEncoderVersion() }, 0x010500);
        let cancel = Cancellation::default();
        let mut context = Context {
            output: vec![1],
            cancel: &cancel,
            limited: false,
            allocation_failed: false,
        };
        let (_, mut picture) = initialize(80).unwrap();
        picture.0.custom_ptr = std::ptr::from_mut(&mut context).cast::<c_void>();
        cancel.cancel();
        assert_eq!(progress(10, &picture.0), 0);
        assert_eq!(write([2].as_ptr(), 1, &picture.0), 0);
        assert_eq!(context.output, [1]);
        // Exercise the real C encoder's progress hook, including its user-abort code.
        let admission_cancel = Cancellation::default();
        let _guard = admission(&admission_cancel).unwrap();
        let (config, mut picture) = initialize(100).unwrap();
        picture.0.width = 64;
        picture.0.height = 64;
        picture.0.writer = Some(write);
        picture.0.progress_hook = Some(progress);
        picture.0.custom_ptr = std::ptr::from_mut(&mut context).cast::<c_void>();
        let rgba = vec![128u8; 64 * 64 * 4];
        assert_ne!(
            unsafe { ffi::WebPPictureImportRGBA(&mut picture.0, rgba.as_ptr(), 64 * 4) },
            0
        );
        assert_eq!(unsafe { ffi::WebPEncode(&config, &mut picture.0) }, 0);
        assert_eq!(picture.0.error_code, ffi::VP8_ENC_ERROR_USER_ABORT);
        assert_eq!(context.output, [1]);
    }
    #[test]
    fn limits_reject_before_import_and_writer_length_arithmetic_is_bounded() {
        let cancel = Cancellation::default();
        for image in [
            DynamicImage::ImageRgba8(image::RgbaImage::new(16384, 1)),
            DynamicImage::ImageRgba8(image::RgbaImage::new(1, 16384)),
        ] {
            assert!(matches!(
                encode(&image, 80, None, None, &cancel),
                Err(Error::InvalidOptions(_))
            ));
        }
        let mut context = Context {
            output: vec![1],
            cancel: &cancel,
            limited: false,
            allocation_failed: false,
        };
        let (_, mut picture) = initialize(80).unwrap();
        picture.0.custom_ptr = std::ptr::from_mut(&mut context).cast::<c_void>();
        assert_eq!(write([2].as_ptr(), usize::MAX, &picture.0), 0);
        assert!(context.limited);
        assert_eq!(context.output, [1]);
    }
}
