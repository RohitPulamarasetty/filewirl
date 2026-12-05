//! Operating-system image codecs, for formats whose patent and licensing
//! terms make a bundled decoder unsuitable (HEIC/HEIF).
//!
//! Callers read sizes, colour and orientation with Filewirl's own container
//! parser first. This module only turns already-admitted bytes into upright
//! pixels in a colour space the caller chooses. It runs in the worker process,
//! so a fault inside a system codec cannot end Studio or Wirl.
//!
//! Backends:
//! - macOS: ImageIO, which ships HEVC decoding with the OS.
//! - Windows: Windows Imaging Component with the HEIF and HEVC Video
//!   Extensions. Planned; reports the codec as unavailable until verified.
//! - Linux: a system libheif loaded at run time. Planned; reports the codec
//!   as unavailable until verified.
use crate::Error;
use image::DynamicImage;

/// Whether this build can decode HEIC/HEIF pixels on this platform.
pub(crate) fn heif_available() -> bool {
    cfg!(target_os = "macos")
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
        apple::decode(bytes, width, height, alpha, icc)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (bytes, width, height, alpha, icc);
        Err(unavailable())
    }
}

pub(crate) fn unavailable() -> Error {
    Error::CodecUnavailable(
        "Opening HEIC and HEIF photos needs the system HEIF codec, which this build supports only on macOS so far."
            .into(),
    )
}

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

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFDataCreate(allocator: CFRef, bytes: *const u8, length: isize) -> CFRef;
        fn CFRelease(cf: CFRef);
    }
    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        fn CGImageSourceCreateWithData(data: CFRef, options: CFRef) -> CFRef;
        fn CGImageSourceGetPrimaryImageIndex(source: CFRef) -> usize;
        fn CGImageSourceCreateImageAtIndex(source: CFRef, index: usize, options: CFRef) -> CFRef;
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
