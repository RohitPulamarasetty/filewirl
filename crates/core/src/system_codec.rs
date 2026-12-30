//! Operating-system image codecs, for formats whose patent and licensing
//! terms make a bundled codec unsuitable (HEIC/HEIF).
//!
//! Callers read sizes, colour and orientation with Filewirl's own container
//! parser first. This module only turns already-admitted bytes into upright
//! pixels in a colour space the caller chooses. It runs in the worker process,
//! so a fault inside a system codec cannot end Studio or Wirl.
//!
//! Encoding takes 8-bit sRGB pixels and asks the system encoder for a HEIC
//! file; the caller then reads that file back through the same parser and
//! decoder before anything is committed.
//!
//! Backends:
//! - macOS: ImageIO, which ships HEVC decoding and (on supported Macs)
//!   encoding with the OS.
//! - Linux and other Unix: the system's libheif, loaded at run time with
//!   `dlopen` (nothing bundled). Needs libheif and its HEVC plugins (libde265
//!   to read, x265 to write); reports the codec as unavailable without them.
//! - Windows: Windows' own HEIF codec, present once Microsoft's "HEIF Image
//!   Extensions" and "HEVC Video Extensions" are; otherwise a `libheif.dll` placed beside the program, loaded only from that
//!   folder and System32. Filewirl does not ship it (HEVC patent licensing is
//!   the user's or the packager's decision); see docs/media-formats.md.
use crate::Error;
use image::DynamicImage;

/// Whether this build can decode HEIC/HEIF pixels on this platform.
pub(crate) fn heif_available() -> bool {
    #[cfg(target_os = "macos")]
    {
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(windows)]
        if wic::can_decode() {
            return true;
        }
        libheif::can_decode()
    }
}

/// Decodes the primary image as stored (before `irot`/`imir`), converted into
/// the colour space `icc` describes, or sRGB without one. Samples are 8-bit.
pub(crate) fn decode_heif(
    bytes: &[u8],
    width: u32,
    height: u32,
    alpha: bool,
    icc: Option<&[u8]>,
) -> Result<DynamicImage, Error> {
    #[cfg(target_os = "macos")]
    {
        let (owned, icc) = (bytes.to_vec(), icc.map(<[u8]>::to_vec));
        within(patience(bytes.len()), move || {
            apple::decode(&owned, width, height, alpha, icc.as_deref())
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Pixels stay in the file's own colour space, which `icc` describes.
        let _ = icc;
        #[cfg(windows)]
        if wic::can_decode() {
            return wic::decode(bytes, width, height, alpha);
        }
        libheif::decode(bytes, width, height, alpha)
    }
}

/// How long the system decoder may take over one picture: twenty seconds, and
/// one more for each megabyte. A 48-megapixel photo takes about one second.
#[cfg(any(target_os = "macos", test))]
fn patience(bytes: usize) -> std::time::Duration {
    std::time::Duration::from_secs(20 + (bytes / 1_000_000) as u64)
}

/// Runs a system decoder that can wait for good on a damaged picture, and gives
/// up on it after `limit`, so that the other pictures of a batch still open.
/// The abandoned call ends with the worker process.
#[cfg(any(target_os = "macos", test))]
fn within<T: Send + 'static>(
    limit: std::time::Duration,
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let (send, receive) = channel();
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let _ = send.send(work());
        })?;
    receive
        .recv_timeout(limit)
        .unwrap_or_else(|reason| match reason {
            RecvTimeoutError::Timeout => Err(Error::InvalidInput(
                "The system's HEIC decoder stopped answering. The photo may be damaged.".into(),
            )),
            RecvTimeoutError::Disconnected => Err(Error::InvalidInput(
                "The image is damaged or uses an unsupported structure.".into(),
            )),
        })
}

/// Whether this build can write HEIC on this platform.
pub(crate) fn heif_encode_available() -> bool {
    #[cfg(target_os = "macos")]
    {
        static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *AVAILABLE.get_or_init(apple::can_encode)
    }
    #[cfg(not(target_os = "macos"))]
    {
        static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *AVAILABLE.get_or_init(|| {
            #[cfg(windows)]
            if wic::can_encode() {
                return true;
            }
            libheif::can_encode()
        })
    }
}

/// Encodes 8-bit RGB or RGBA pixels, in sRGB, as a single HEIC image.
/// `quality` is 1–100.
pub(crate) fn encode_heif(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, Error> {
    #[cfg(target_os = "macos")]
    {
        if !heif_encode_available() {
            return Err(encode_unavailable());
        }
        apple::encode(img, quality)
    }
    #[cfg(not(target_os = "macos"))]
    {
        if !heif_encode_available() {
            return Err(encode_unavailable());
        }
        #[cfg(windows)]
        if wic::can_encode() {
            return wic::encode(img, quality);
        }
        libheif::encode(img, quality)
    }
}

pub(crate) fn encode_unavailable() -> Error {
    Error::CodecUnavailable(
        if cfg!(windows) {
            "Saving as HEIC uses Windows' own encoder, which this computer doesn't have. Install Microsoft's \"HEIF Image Extensions\" and \"HEVC Video Extensions\" from the Microsoft Store, or choose AVIF, which works everywhere and is as small."
        } else if cfg!(target_os = "macos") {
            "This Mac has no HEIC encoder that Filewirl can use. AVIF works everywhere and is as small."
        } else {
            "Saving as HEIC needs libheif with its x265 encoder. Install them from your distribution (for example `sudo apt install libheif1 libheif-plugin-x265`), or choose AVIF, which works everywhere and is as small."
        }
        .into(),
    )
}

pub(crate) fn unavailable() -> Error {
    Error::CodecUnavailable(
        if cfg!(windows) {
            "Opening HEIC and HEIF photos uses Windows' own codec, which this computer doesn't have. Install Microsoft's \"HEIF Image Extensions\" and \"HEVC Video Extensions\" from the Microsoft Store, then open Filewirl again."
        } else if cfg!(target_os = "macos") {
            "This Mac could not provide its HEIC decoder."
        } else {
            "Opening HEIC and HEIF photos needs libheif with its HEVC decoder. Install them from your distribution (for example `sudo apt install libheif1 libheif-plugin-libde265`), then open Filewirl again."
        }
        .into(),
    )
}

#[cfg(not(target_os = "macos"))]
mod libheif;
#[cfg(windows)]
mod wic;

#[cfg(target_os = "macos")]
mod apple {
    use super::Error;
    use image::{DynamicImage, RgbImage, RgbaImage};
    use std::ffi::c_void;

    type CFRef = *const c_void;
    #[repr(C)]
    struct CGPoint {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    struct CGSize {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    struct CGRect {
        origin: CGPoint,
        size: CGSize,
    }
    const PREMULTIPLIED_LAST: u32 = 1;
    const NONE_SKIP_LAST: u32 = 5;

    const ALPHA_LAST: u32 = 3;
    const UTF8: u32 = 0x0800_0100;
    const FLOAT64: isize = 13;
    const HEIC: &str = "public.heic";

    #[repr(C)]
    struct CallBacks([usize; 6]);
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFTypeDictionaryKeyCallBacks: CallBacks;
        static kCFTypeDictionaryValueCallBacks: CallBacks;
        fn CFDataCreate(allocator: CFRef, bytes: *const u8, length: isize) -> CFRef;
        fn CFDataCreateMutable(allocator: CFRef, capacity: isize) -> CFRef;
        fn CFDataGetLength(data: CFRef) -> isize;
        fn CFDataGetBytePtr(data: CFRef) -> *const u8;
        fn CFStringCreateWithBytes(
            allocator: CFRef,
            bytes: *const u8,
            length: isize,
            encoding: u32,
            external: bool,
        ) -> CFRef;
        fn CFNumberCreate(allocator: CFRef, kind: isize, value: *const c_void) -> CFRef;
        fn CFDictionaryCreate(
            allocator: CFRef,
            keys: *const CFRef,
            values: *const CFRef,
            count: isize,
            key_callbacks: *const CallBacks,
            value_callbacks: *const CallBacks,
        ) -> CFRef;
        fn CFArrayGetCount(array: CFRef) -> isize;
        fn CFArrayGetValueAtIndex(array: CFRef, index: isize) -> CFRef;
        fn CFEqual(a: CFRef, b: CFRef) -> bool;
        fn CFRelease(cf: CFRef);
    }
    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        static kCGImageDestinationLossyCompressionQuality: CFRef;
        fn CGImageSourceCreateWithData(data: CFRef, options: CFRef) -> CFRef;
        fn CGImageSourceGetPrimaryImageIndex(source: CFRef) -> usize;
        fn CGImageSourceCreateImageAtIndex(source: CFRef, index: usize, options: CFRef) -> CFRef;
        fn CGImageDestinationCopyTypeIdentifiers() -> CFRef;
        fn CGImageDestinationCreateWithData(
            data: CFRef,
            kind: CFRef,
            count: usize,
            options: CFRef,
        ) -> CFRef;
        fn CGImageDestinationAddImage(destination: CFRef, image: CFRef, properties: CFRef);
        fn CGImageDestinationFinalize(destination: CFRef) -> bool;
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGColorSpaceSRGB: CFRef;
        fn CGColorSpaceCreateWithName(name: CFRef) -> CFRef;
        fn CGColorSpaceCreateWithICCData(data: CFRef) -> CFRef;
        fn CGImageGetWidth(image: CFRef) -> usize;
        fn CGImageGetHeight(image: CFRef) -> usize;
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits_per_component: usize,
            bytes_per_row: usize,
            space: CFRef,
            bitmap_info: u32,
        ) -> CFRef;
        fn CGContextDrawImage(context: CFRef, rect: CGRect, image: CFRef);
        fn CGDataProviderCreateWithCFData(data: CFRef) -> CFRef;
        fn CGImageCreate(
            width: usize,
            height: usize,
            bits_per_component: usize,
            bits_per_pixel: usize,
            bytes_per_row: usize,
            space: CFRef,
            bitmap_info: u32,
            provider: CFRef,
            decode: *const f64,
            interpolate: bool,
            intent: i32,
        ) -> CFRef;
    }

    /// Releases a Core Foundation object when dropped.
    struct Owned(CFRef);
    impl Owned {
        fn new(value: CFRef, what: &str) -> Result<Self, Error> {
            if value.is_null() {
                Err(Error::InvalidInput(format!(
                    "The HEIF image could not be read ({what})."
                )))
            } else {
                Ok(Self(value))
            }
        }
    }
    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the pointer came from a Create/Copy function and is released once.
            unsafe { CFRelease(self.0) }
        }
    }

    fn string(text: &str) -> Result<Owned, Error> {
        // SAFETY: `text` is valid UTF-8 for its length; the result is owned.
        Owned::new(
            unsafe {
                CFStringCreateWithBytes(
                    std::ptr::null(),
                    text.as_ptr(),
                    text.len() as isize,
                    UTF8,
                    false,
                )
            },
            "string",
        )
    }

    /// Whether ImageIO lists HEIC among the types it can write.
    pub(super) fn can_encode() -> bool {
        let Ok(heic) = string(HEIC) else {
            return false;
        };
        // SAFETY: the array is owned by the guard; its elements are borrowed
        // only while it lives.
        unsafe {
            let Ok(types) = Owned::new(CGImageDestinationCopyTypeIdentifiers(), "types") else {
                return false;
            };
            (0..CFArrayGetCount(types.0))
                .any(|index| CFEqual(CFArrayGetValueAtIndex(types.0, index), heic.0))
        }
    }

    pub(super) fn encode(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, Error> {
        let alpha = img.color().has_alpha();
        let (width, height) = (img.width() as usize, img.height() as usize);
        // Four bytes a pixel: RGBA, or RGB with an ignored fourth byte.
        let pixels = if alpha {
            img.to_rgba8().into_raw()
        } else {
            img.to_rgb8()
                .as_raw()
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect()
        };
        let length = isize::try_from(pixels.len()).map_err(|_| Error::TooLarge)?;
        let quality = f64::from(quality.clamp(1, 100)) / 100.0;
        // SAFETY: every Core Foundation object is held by an `Owned` guard
        // that outlives its use. `CFDataCreate` copies `pixels`.
        unsafe {
            let data = Owned::new(
                CFDataCreate(std::ptr::null(), pixels.as_ptr(), length),
                "pixels",
            )?;
            let provider = Owned::new(CGDataProviderCreateWithCFData(data.0), "provider")?;
            let space = Owned::new(CGColorSpaceCreateWithName(kCGColorSpaceSRGB), "sRGB")?;
            let image = Owned::new(
                CGImageCreate(
                    width,
                    height,
                    8,
                    32,
                    width * 4,
                    space.0,
                    if alpha { ALPHA_LAST } else { NONE_SKIP_LAST },
                    provider.0,
                    std::ptr::null(),
                    false,
                    0,
                ),
                "image",
            )?;
            let output = Owned::new(CFDataCreateMutable(std::ptr::null(), 0), "output")?;
            let kind = string(HEIC)?;
            let destination = Owned::new(
                CGImageDestinationCreateWithData(output.0, kind.0, 1, std::ptr::null()),
                "encoder",
            )
            .map_err(|_| super::encode_unavailable())?;
            let number = Owned::new(
                CFNumberCreate(std::ptr::null(), FLOAT64, (&raw const quality).cast()),
                "quality",
            )?;
            let keys = [kCGImageDestinationLossyCompressionQuality];
            let values = [number.0];
            let properties = Owned::new(
                CFDictionaryCreate(
                    std::ptr::null(),
                    keys.as_ptr(),
                    values.as_ptr(),
                    1,
                    &raw const kCFTypeDictionaryKeyCallBacks,
                    &raw const kCFTypeDictionaryValueCallBacks,
                ),
                "properties",
            )?;
            CGImageDestinationAddImage(destination.0, image.0, properties.0);
            if !CGImageDestinationFinalize(destination.0) {
                return Err(Error::InvalidOutput);
            }
            let written = CFDataGetLength(output.0);
            if written <= 0 {
                return Err(Error::InvalidOutput);
            }
            Ok(std::slice::from_raw_parts(CFDataGetBytePtr(output.0), written as usize).to_vec())
        }
    }

    pub(super) fn decode(
        bytes: &[u8],
        width: u32,
        height: u32,
        alpha: bool,
        icc: Option<&[u8]>,
    ) -> Result<DynamicImage, Error> {
        let length = isize::try_from(bytes.len()).map_err(|_| Error::TooLarge)?;
        let (w, h) = (width as usize, height as usize);
        let mut pixels = vec![
            0u8;
            w.checked_mul(h)
                .and_then(|n| n.checked_mul(4))
                .ok_or(Error::TooLarge)?
        ];
        // SAFETY: every pointer passed below is either owned by an `Owned`
        // guard that outlives its use, or is `pixels`, which is sized for the
        // bitmap context's width × height × 4 bytes and outlives the context.
        unsafe {
            let data = Owned::new(
                CFDataCreate(std::ptr::null(), bytes.as_ptr(), length),
                "data",
            )?;
            let source = Owned::new(
                CGImageSourceCreateWithData(data.0, std::ptr::null()),
                "container",
            )?;
            let index = CGImageSourceGetPrimaryImageIndex(source.0);
            let image = Owned::new(
                CGImageSourceCreateImageAtIndex(source.0, index, std::ptr::null()),
                "image",
            )?;
            if (CGImageGetWidth(image.0), CGImageGetHeight(image.0)) != (w, h) {
                return Err(Error::InvalidInput(
                    "The decoded size differs from the header.".into(),
                ));
            }
            let space = match icc {
                Some(profile) => {
                    let profile_data = Owned::new(
                        CFDataCreate(std::ptr::null(), profile.as_ptr(), profile.len() as isize),
                        "profile",
                    )?;
                    Owned::new(
                        CGColorSpaceCreateWithICCData(profile_data.0),
                        "colour profile",
                    )?
                }
                None => Owned::new(CGColorSpaceCreateWithName(kCGColorSpaceSRGB), "sRGB")?,
            };
            let info = if alpha {
                PREMULTIPLIED_LAST
            } else {
                NONE_SKIP_LAST
            };
            let context = Owned::new(
                CGBitmapContextCreate(pixels.as_mut_ptr().cast(), w, h, 8, w * 4, space.0, info),
                "bitmap",
            )?;
            let rect = CGRect {
                origin: CGPoint { x: 0.0, y: 0.0 },
                size: CGSize {
                    width: w as f64,
                    height: h as f64,
                },
            };
            CGContextDrawImage(context.0, rect, image.0);
        }
        if alpha {
            for p in pixels.as_chunks_mut::<4>().0 {
                let a = u32::from(p[3]);
                if a != 0 && a != 255 {
                    for c in &mut p[..3] {
                        *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
            }
            Ok(DynamicImage::ImageRgba8(
                RgbaImage::from_raw(width, height, pixels).ok_or(Error::InvalidOutput)?,
            ))
        } else {
            let rgb = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            Ok(DynamicImage::ImageRgb8(
                RgbImage::from_raw(width, height, rgb).ok_or(Error::InvalidOutput)?,
            ))
        }
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_decoder_that_never_answers_is_given_up() {
        let started = Instant::now();
        let stuck = within(Duration::from_millis(80), || {
            std::thread::sleep(Duration::from_secs(20));
            Ok(())
        });
        assert!(matches!(stuck, Err(Error::InvalidInput(m)) if m.contains("stopped answering")));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(within(Duration::from_secs(20), || Ok(7)).unwrap(), 7);
        assert!(patience(100_000_000) > patience(1_000));
    }
}
