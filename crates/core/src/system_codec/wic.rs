//! HEIC/HEIF through Windows' own imaging codecs (WIC). Windows opens these
//! photos once Microsoft's "HEIF Image Extensions" and "HEVC Video Extensions"
//! are present, and writes them when the HEVC package has its encoder. Nothing
//! is bundled: without them this route reports itself unavailable.
//!
//! Windows turns a picture upright by itself and leaves out transparency, while
//! the caller expects the picture as stored, with its transparency. So the
//! decoder is given a copy whose rotation and mirroring say "none", and the
//! transparency plane is read as a picture of its own.
use crate::Error;
use image::{DynamicImage, RgbImage, RgbaImage};
use std::sync::OnceLock;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatHeif, GUID_WICPixelFormat24bppBGR,
    IWICBitmapFrameEncode, IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::{
    CreateStreamOnHGlobal, IPropertyBag2, PROPBAG2,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{PWSTR, w};

/// COM for as long as this value lives. Declare it before the objects that use
/// it, so they are released first.
struct Com(bool);
impl Com {
    fn start() -> Self {
        // SAFETY: paired with `Drop` when it succeeded.
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: matches the successful call in `start`.
            unsafe { CoUninitialize() }
        }
    }
}

fn factory() -> windows::core::Result<IWICImagingFactory> {
    // SAFETY: COM is started by the caller's `Com`.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Whether Windows has both parts it needs to open a HEIC photo.
pub(super) fn can_decode() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let _com = Com::start();
        // SAFETY: plain interface calls on objects this function owns.
        let container = factory().is_ok_and(|f| unsafe {
            f.CreateDecoder(&GUID_ContainerFormatHeif, std::ptr::null())
                .is_ok()
        });
        container && crate::mf::can_decode(crate::mf::Kind::Hevc)
    })
}

/// Whether Windows really writes a HEIC photo: a listed encoder still fails
/// without the HEVC encoder behind it, so a small picture is tried once.
pub(super) fn can_encode() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        can_decode() && encode(&DynamicImage::ImageRgb8(RgbImage::new(64, 64)), 80).is_ok()
    })
}

fn failed(what: &str, error: &windows::core::Error) -> Error {
    Error::InvalidInput(format!(
        "{what} (Windows error {:#010x}).",
        error.code().0 as u32
    ))
}

/// The main picture as Windows gives it, in blue, green, red order.
fn pixels(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), Error> {
    let what = |e: windows::core::Error| failed("Windows could not open this HEIC photo", &e);
    let _com = Com::start();
    // SAFETY: every object is owned here and released before `_com`. The
    // stream borrows `bytes`, which outlives it. The buffer length is passed
    // with the buffer.
    unsafe {
        let factory = factory().map_err(what)?;
        let stream = factory.CreateStream().map_err(what)?;
        stream.InitializeFromMemory(bytes).map_err(what)?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(what)?;
        let frame = decoder.GetFrame(0).map_err(what)?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height).map_err(what)?;
        crate::modern::admit_size(width, height)?;
        let converter = factory.CreateFormatConverter().map_err(what)?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat24bppBGR,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(what)?;
        let stride = width.checked_mul(3).ok_or(Error::TooLarge)?;
        let mut buffer = vec![0u8; stride as usize * height as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut buffer)
            .map_err(what)?;
        Ok((width, height, buffer))
    }
}

pub(super) fn decode(
    bytes: &[u8],
    clean_width: u32,
    clean_height: u32,
    alpha: bool,
) -> Result<DynamicImage, Error> {
    let stored = crate::modern::without_turns(bytes)?;
    let (width, height, mut colour) = pixels(&stored)?;
    // Never smaller than the size the header promised; the caller crops.
    if width < clean_width || height < clean_height {
        return Err(Error::InvalidOutput);
    }
    for p in colour.as_chunks_mut::<3>().0 {
        p.swap(0, 2);
    }
    if !alpha {
        return Ok(DynamicImage::ImageRgb8(
            RgbImage::from_raw(width, height, colour).ok_or(Error::InvalidOutput)?,
        ));
    }
    // Losing transparency in silence would be worse than refusing.
    let refuse = || {
        Error::CodecUnavailable(
            "Windows' HEIC codec couldn't read this picture's transparency, so nothing was saved."
                .into(),
        )
    };
    let plane = crate::modern::alpha_as_primary(&stored)?.ok_or_else(refuse)?;
    let (alpha_width, alpha_height, plane) = pixels(&plane).map_err(|_| refuse())?;
    if (alpha_width, alpha_height) != (width, height) {
        return Err(refuse());
    }
    let mixed = colour
        .as_chunks::<3>()
        .0
        .iter()
        .zip(plane.as_chunks::<3>().0)
        .flat_map(|(c, a)| [c[0], c[1], c[2], a[1]])
        .collect();
    Ok(DynamicImage::ImageRgba8(
        RgbaImage::from_raw(width, height, mixed).ok_or(Error::InvalidOutput)?,
    ))
}

pub(super) fn encode(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, Error> {
    let what = |e: windows::core::Error| failed("Windows could not write the HEIC photo", &e);
    if img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] != 255) {
        return Err(Error::InvalidOptions(
            "Windows' HEIC encoder can't keep transparency. Choose PNG, WebP or AVIF for this picture.".into(),
        ));
    }
    let (width, height) = (img.width(), img.height());
    let mut raw = img.to_rgb8().into_raw();
    for p in raw.as_chunks_mut::<3>().0 {
        p.swap(0, 2);
    }
    let stride = width.checked_mul(3).ok_or(Error::TooLarge)?;
    let _com = Com::start();
    // SAFETY: every object is owned here and released before `_com`; buffers
    // are passed with their lengths and outlive the calls that read them.
    unsafe {
        let factory = factory().map_err(what)?;
        let stream = CreateStreamOnHGlobal(Default::default(), true).map_err(what)?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatHeif, std::ptr::null())
            .map_err(|_| super::encode_unavailable())?;
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(what)?;
        let mut frame: Option<IWICBitmapFrameEncode> = None;
        let mut bag: Option<IPropertyBag2> = None;
        encoder.CreateNewFrame(&mut frame, &mut bag).map_err(what)?;
        let frame = frame.ok_or_else(super::encode_unavailable)?;
        if let Some(bag) = &bag {
            let option = PROPBAG2 {
                pstrName: PWSTR(w!("ImageQuality").as_ptr().cast_mut()),
                ..Default::default()
            };
            let value = VARIANT::from(f32::from(quality.clamp(1, 100)) / 100.0);
            bag.Write(1, &option, &value).map_err(what)?;
        }
        frame.Initialize(bag.as_ref()).map_err(what)?;
        frame.SetSize(width, height).map_err(what)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format).map_err(what)?;
        if format == GUID_WICPixelFormat24bppBGR {
            frame.WritePixels(height, stride, &raw).map_err(what)?;
        } else {
            // The encoder asked for another layout; let Windows convert.
            let source = factory
                .CreateBitmapFromMemory(width, height, &GUID_WICPixelFormat24bppBGR, stride, &raw)
                .map_err(what)?;
            let converter = factory.CreateFormatConverter().map_err(what)?;
            converter
                .Initialize(
                    &source,
                    &format,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(what)?;
            frame
                .WriteSource(&converter, std::ptr::null())
                .map_err(what)?;
        }
        frame.Commit().map_err(what)?;
        encoder.Commit().map_err(what)?;
        let mut facts = STATSTG::default();
        stream.Stat(&mut facts, STATFLAG_NONAME).map_err(what)?;
        let length = usize::try_from(facts.cbSize).map_err(|_| Error::TooLarge)?;
        stream.Seek(0, STREAM_SEEK_SET, None).map_err(what)?;
        let mut out = vec![0u8; length];
        let mut at = 0;
        while at < length {
            let part = u32::try_from((length - at).min(1 << 20)).map_err(|_| Error::TooLarge)?;
            let mut read = 0;
            stream
                .Read(out[at..].as_mut_ptr().cast(), part, Some(&mut read))
                .ok()
                .map_err(what)?;
            if read == 0 {
                return Err(Error::InvalidOutput);
            }
            at += read as usize;
        }
        if out.is_empty() {
            return Err(Error::InvalidOutput);
        }
        Ok(out)
    }
}
