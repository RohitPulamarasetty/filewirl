use crate::colour::{RgbTransfer, SourceColour, linear};
use crate::{
    Cancellation, ColourPolicy, Completed, Error, Format, ImageInfo, MAX_DIMENSION, PngCompression,
    Request, Stage, decode_bytes, max_input_bytes, max_pixels, output,
};
use image::{
    ColorType, DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageReader, Limits,
    metadata::Orientation,
};
use std::{
    fs::{self, Metadata},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Instant,
};

type Decoder<'a> = Box<dyn ImageDecoder + 'a>;
struct Input {
    path: PathBuf,
    bytes: Vec<u8>,
    format: Format,
    contents: Contents,
    metadata: Metadata,
}
/// What a file holds besides one still picture.
#[derive(Default)]
struct Contents {
    animated: bool,
    /// Pictures in the file, when it can hold several.
    pictures: Option<u32>,
}
fn load(path: &Path, cancel: &Cancellation) -> Result<Input, Error> {
    cancel.check()?;
    let path = fs::canonicalize(path)?;
    let file = crate::open_regular(&path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(Error::InvalidInput("Choose a regular image file.".into()));
    }
    let too_big = || {
        Error::OverLimit(format!(
            "This picture file is {} MB. Filewirl reads pictures of up to {} MB.",
            metadata.len() / 1_000_000,
            max_input_bytes() / 1_000_000
        ))
    };
    if metadata.len() > max_input_bytes() {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    file.take(max_input_bytes() + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_input_bytes() {
        return Err(too_big());
    }
    cancel.check()?;
    // The contents decide the format, whatever the file is called.
    let format = sniff(&bytes)?;
    let contents = check_container(&bytes, format)?;
    Ok(Input {
        path,
        bytes,
        format,
        contents,
        metadata,
    })
}
fn sniff(bytes: &[u8]) -> Result<Format, Error> {
    Ok(match image::guess_format(bytes) {
        Ok(image::ImageFormat::Jpeg) => Format::Jpeg,
        Ok(image::ImageFormat::Png) => Format::Png,
        Ok(image::ImageFormat::WebP) => Format::Webp,
        Ok(image::ImageFormat::Tiff) => Format::Tiff,
        _ if crate::tiff_in::is_big(bytes) => Format::Tiff,
        Ok(image::ImageFormat::Bmp) => Format::Bmp,
        Ok(image::ImageFormat::Ico) => Format::Ico,
        Ok(image::ImageFormat::Gif) => Format::Gif,
        _ if crate::svg::looks_like_xml(bytes) => Format::Svg,
        _ => crate::modern::sniff(bytes).ok_or(Error::Unsupported)?,
    })
}
/// Filewirl's own bound on memory, in place of the library's 512 MiB, which
/// refuses pictures over 178 megapixels. The sides are checked by the caller,
/// whose message names the numbers.
pub(crate) fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(decode_bytes());
    limits
}
/// Decodes an ordinary picture made here or stored in a document, as it is.
pub(crate) fn read_back(bytes: &[u8]) -> image::ImageResult<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits());
    reader.decode()
}
fn decoder(bytes: &[u8], format: Format) -> Result<Decoder<'_>, Error> {
    let limits = limits();
    let decoder: Decoder<'_> = if format == Format::Ico {
        crate::ico::decoder(bytes, limits)?
    } else if format == Format::Svg {
        Box::new(crate::svg::SvgDecoder::new(bytes)?)
    } else if format == Format::Gif {
        crate::gif::decoder(bytes)?
    } else if format == Format::Avif {
        Box::new(crate::modern::contained(|| crate::modern::avif(bytes))?)
    } else if format == Format::Jxl {
        Box::new(crate::modern::contained(|| crate::modern::jxl(bytes))?)
    } else if format == Format::Jp2 {
        Box::new(crate::modern::contained(|| crate::modern::jp2(bytes))?)
    } else if format == Format::Heif {
        Box::new(crate::modern::contained(|| crate::modern::heif(bytes))?)
    } else if format == Format::Jpeg && jpeg_components(bytes) == Some(4) {
        Box::new(print_jpeg(bytes)?)
    } else if format == Format::Tiff
        && let Some(decoder) = crate::tiff_in::decoder(bytes)?
    {
        Box::new(decoder)
    } else {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format.image_format()?);
        reader.limits(limits);
        let decoder = reader.into_decoder()?;
        if format == Format::Tiff && crate::tiff_in::is_multiplied(bytes) {
            Box::new(crate::tiff_in::Divided(decoder))
        } else {
            Box::new(decoder)
        }
    };
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || w > MAX_DIMENSION
        || h > MAX_DIMENSION
        || u64::from(w) * u64::from(h) > max_pixels()
        || decoder.total_bytes() > decode_bytes()
    {
        return Err(Error::picture_size(w, h));
    }
    Ok(decoder)
}
/// Whether the picture stores more than 8 bits for each colour.
fn is_deep(colour: ColorType) -> bool {
    colour.bytes_per_pixel() > colour.channel_count()
}

/// How many colour channels a JPEG has, from its frame header.
fn jpeg_components(bytes: &[u8]) -> Option<u8> {
    let mut at = 2usize;
    while *bytes.get(at)? == 0xff {
        let marker = *bytes.get(at + 1)?;
        match marker {
            0xff => at += 1,
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                return bytes.get(at + 9).copied();
            }
            0xda | 0xd9 => return None,
            _ => {
                let len = u16::from_be_bytes([*bytes.get(at + 2)?, *bytes.get(at + 3)?]);
                at += 2 + usize::from(len);
            }
        }
    }
    None
}

/// A JPEG in print colours. The shared decoder would mix the inks before the
/// file's own profile could be used, so they are read here as stored.
fn print_jpeg(bytes: &[u8]) -> Result<crate::modern::LazyDecoder<'_>, Error> {
    use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let mut plain = image::codecs::jpeg::JpegDecoder::new(Cursor::new(bytes))?;
    let (width, height) = plain.dimensions();
    let turn = plain.orientation()?;
    let icc = plain.icc_profile()?;
    drop(plain);
    Ok(crate::modern::LazyDecoder::new(
        width,
        height,
        turn,
        move || {
            let damaged =
                |_| Error::InvalidInput("This image is damaged and can't be read.".into());
            let options = DecoderOptions::default()
                .set_strict_mode(false)
                .set_max_width(usize::MAX)
                .set_max_height(usize::MAX);
            let mut decoder =
                zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
            decoder.decode_headers().map_err(damaged)?;
            let stored = decoder.input_colorspace().ok_or(Error::Colour)?;
            decoder.set_options(options.jpeg_set_out_colorspace(stored));
            let mut inks = decoder.decode().map_err(damaged)?;
            for p in inks.as_chunks_mut::<4>().0 {
                if stored == ColorSpace::YCCK {
                    let (y, cb, cr) = (
                        f32::from(p[0]),
                        f32::from(p[1]) - 128.,
                        f32::from(p[2]) - 128.,
                    );
                    p[0] = (y + 1.402 * cr).round() as u8;
                    p[1] = (y - 0.344_136 * cb - 0.714_136 * cr).round() as u8;
                    p[2] = (y + 1.772 * cb).round() as u8;
                } else {
                    // Stored as light rather than ink, as Photoshop started.
                    p[..3].iter_mut().for_each(|v| *v = 255 - *v);
                }
                p[3] = 255 - p[3];
            }
            image::RgbImage::from_raw(
                width,
                height,
                crate::colour::inks_to_screen(&inks, icc.as_deref())?,
            )
            .map(DynamicImage::ImageRgb8)
            .ok_or(Error::InvalidOutput)
        },
    ))
}

/// A decoded picture with 8 bits per colour.
struct Raster {
    image: DynamicImage,
    colour: SourceColour,
}
fn raster(
    source: Decoder<'_>,
    colour: SourceColour,
    cancel: &Cancellation,
) -> Result<Raster, Error> {
    let image = colour.settle(DynamicImage::from_decoder(source)?, cancel)?;
    Ok(Raster { image, colour })
}
impl Raster {
    fn into_srgb(self, cancel: &Cancellation) -> Result<DynamicImage, Error> {
        match self.colour.icc() {
            Some(icc) => crate::colour::to_srgb(self.image, icc, cancel),
            None => Ok(self.image),
        }
    }
}

/// The profile of a JPEG that goes into a PDF as it is, when it can be used.
pub(crate) fn jpeg_profile(bytes: &[u8], grey: bool) -> Option<Vec<u8>> {
    let mut decoder = image::codecs::jpeg::JpegDecoder::new(Cursor::new(bytes)).ok()?;
    let icc = decoder.icc_profile().ok()??;
    let used = match SourceColour::from_icc(Some(icc.clone())) {
        SourceColour::Matrix(_) | SourceColour::Table(_) => !grey,
        SourceColour::Grey(_) => grey,
        _ => false,
    };
    used.then_some(icc)
}

/// The profile stored in the file, exactly as it is.
fn embedded(
    decoder: &mut Decoder<'_>,
    bytes: &[u8],
    format: Format,
) -> Result<Option<Vec<u8>>, Error> {
    Ok(match format {
        Format::Tiff => crate::tiff_in::facts(bytes)?.icc.map(<[u8]>::to_vec),
        Format::Bmp => bmp_profile(bytes).map(<[u8]>::to_vec),
        _ => decoder.icc_profile()?,
    })
}
fn colour(decoder: &mut Decoder<'_>, bytes: &[u8], format: Format) -> Result<SourceColour, Error> {
    match format {
        Format::Avif => Ok(crate::modern::item_properties(bytes)?.colour()),
        Format::Heif => Ok(crate::modern::heif_colour(&crate::modern::item_properties(
            bytes,
        )?)),
        Format::Png => {
            let icc = decoder.icc_profile()?;
            Ok(png_colour(bytes, icc))
        }
        _ => Ok(SourceColour::from_icc(embedded(decoder, bytes, format)?)),
    }
}

/// PNG states its colour in up to four ways, the most exact one winning.
fn png_colour(bytes: &[u8], icc: Option<Vec<u8>>) -> SourceColour {
    let mut at = 8usize;
    let (mut numbers, mut srgb, mut gamma, mut primaries) = (None, false, None, None);
    while at + 12 <= bytes.len() {
        let length = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let Some(data) = bytes.get(at + 8..at + 8 + length) else {
            break;
        };
        let word = |n: usize| u32::from_be_bytes(data[n * 4..n * 4 + 4].try_into().unwrap());
        match &bytes[at + 4..at + 8] {
            b"cICP" if length == 4 => numbers = Some((data[0], data[1])),
            b"sRGB" => srgb = true,
            b"gAMA" if length == 4 => gamma = Some(word(0)),
            b"cHRM" if length == 32 => primaries = Some(std::array::from_fn(word)),
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
        at += 12 + length;
    }
    match (numbers, icc, gamma) {
        (Some((primaries, transfer)), _, _) => SourceColour::from_cicp(primaries, transfer),
        (None, Some(icc), _) => SourceColour::from_icc(Some(icc)),
        (None, None, Some(gamma)) if !srgb => SourceColour::from_gamma(gamma, primaries),
        _ => SourceColour::Screen,
    }
}

/// The profile inside a version 5 BMP. A linked one is a path to another file,
/// which is never opened.
fn bmp_profile(bytes: &[u8]) -> Option<&[u8]> {
    let word = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
    };
    if word(14)? < 124 || word(70)? != 0x4d42_4544 {
        return None;
    }
    let start = 14usize.checked_add(word(126)?)?;
    bytes.get(start..start.checked_add(word(130)?)?)
}

/// What a still picture made from this file leaves out or changes.
fn notices(contents: &Contents, colour: &SourceColour, print: bool, reduced: bool) -> Vec<String> {
    let mut notes = Vec::new();
    notes.extend(crate::types::left_out(
        contents.animated,
        contents.pictures.unwrap_or(1),
    ));
    if matches!(colour, SourceColour::Hdr { .. }) {
        notes.push("This is an HDR picture. It was fitted to a standard screen.".into());
    } else if reduced {
        notes.push(
            "This picture stores 16 bits for each colour. The saved copy has 8, which looks the same but leaves less room for editing."
                .into(),
        );
    }
    if print {
        notes.push("Its print colours (CMYK) were converted to screen colours (sRGB).".into());
    }
    notes
}
fn swaps(orientation: Orientation) -> bool {
    matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    )
}
pub fn inspect(path: &Path, cancel: &Cancellation) -> Result<ImageInfo, Error> {
    let input = load(path, cancel)?;
    let mut decoder = decoder(&input.bytes, input.format)?;
    let (w, h) = decoder.dimensions();
    let orientation = decoder.orientation()?;
    let has_icc_profile = colour(&mut decoder, &input.bytes, input.format)?.is_tagged()
        || embedded(&mut decoder, &input.bytes, input.format)?.is_some();
    Ok(ImageInfo {
        icon_images: if input.format == Format::Ico {
            crate::ico::directory(&input.bytes)?
                .entries
                .into_iter()
                .map(|entry| entry.info)
                .collect()
        } else {
            vec![]
        },
        format: input.format,
        width: if swaps(orientation) { h } else { w },
        height: if swaps(orientation) { w } else { h },
        bytes: input.bytes.len() as u64,
        has_alpha: decoder.color_type().has_alpha(),
        has_icc_profile,
        // Every colour that can be read can be edited.
        colour_editable: true,
        orientation_normalized: orientation != Orientation::NoTransforms,
        animated: input.contents.animated,
        pictures: input.contents.pictures.unwrap_or(1),
    })
}

/// The profile's own arithmetic, for the kind that has one.
fn transfer(colour: &SourceColour) -> Result<Option<RgbTransfer>, Error> {
    match colour {
        SourceColour::Matrix(icc) => RgbTransfer::new(icc).map(Some),
        _ => Ok(None),
    }
}

/// The actual pixels of a picture from a point on, up to `width` by `height`, for
/// comparing fine detail. The part ends where the picture does; the reply says
/// how large the whole picture is.
pub fn make_detail(
    path: &Path,
    from: crate::DetailPoint,
    width: u32,
    height: u32,
    cancel: &Cancellation,
) -> Result<crate::ImagePreview, Error> {
    if !(1..=2048).contains(&width) || !(1..=2048).contains(&height) {
        return Err(Error::InvalidOptions(
            "Preview bounds must be between 1 and 2048 pixels.".into(),
        ));
    }
    let input = load(path, cancel)?;
    let mut source = decoder(&input.bytes, input.format)?;
    let orientation = source.orientation()?;
    let colour = colour(&mut source, &input.bytes, input.format)?;
    let Raster { image, colour } = raster(source, colour, cancel)?;
    drop(input.bytes);
    cancel.check()?;
    let swaps = matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    let (full_width, full_height) = if swaps {
        (image.height(), image.width())
    } else {
        image.dimensions()
    };
    let (left, top) = (from.x, from.y);
    if left >= full_width || top >= full_height {
        return Err(Error::InvalidOptions(
            "Choose a point inside the picture.".into(),
        ));
    }
    let (width, height) = (width.min(full_width - left), height.min(full_height - top));
    // Only the part is turned, so a large photo is never held twice.
    let (right, bottom) = (full_width - left - width, full_height - top - height);
    let (x, y) = match orientation {
        Orientation::NoTransforms => (left, top),
        Orientation::FlipHorizontal => (right, top),
        Orientation::FlipVertical => (left, bottom),
        Orientation::Rotate180 => (right, bottom),
        Orientation::Rotate90 => (top, right),
        Orientation::Rotate270 => (bottom, left),
        Orientation::Rotate90FlipH => (top, left),
        Orientation::Rotate270FlipH => (bottom, right),
    };
    let (w, h) = if swaps {
        (height, width)
    } else {
        (width, height)
    };
    let mut part = image.crop_imm(x, y, w, h);
    drop(image);
    part.apply_orientation(orientation);
    if let Some(profile) = colour.icc() {
        part = crate::colour::to_srgb(part, profile, cancel)?;
    }
    let mut bytes = BoundedBytes::with_limit(20 * 1024 * 1024);
    image::codecs::png::PngEncoder::new(&mut bytes).write_image(
        part.as_bytes(),
        width,
        height,
        part.color().into(),
    )?;
    Ok(crate::ImagePreview {
        png: bytes.into_inner(),
        width,
        height,
        source_width: full_width,
        source_height: full_height,
        has_icc_profile: colour.is_tagged(),
    })
}

/// Bounded, metadata-free display preview; never writes to the filesystem.
pub fn make_preview(
    path: &Path,
    max_width: u32,
    max_height: u32,
    cancel: &Cancellation,
) -> Result<crate::ImagePreview, Error> {
    if !(1..=2048).contains(&max_width) || !(1..=2048).contains(&max_height) {
        return Err(Error::InvalidOptions(
            "Preview bounds must be between 1 and 2048 pixels.".into(),
        ));
    }
    let input = load(path, cancel)?;
    let mut source = decoder(&input.bytes, input.format)?;
    let orientation = source.orientation()?;
    let colour = colour(&mut source, &input.bytes, input.format)?;
    let Raster { mut image, colour } = raster(source, colour, cancel)?;
    let transfer = transfer(&colour)?;
    drop(input.bytes);
    cancel.check()?;
    // Filtering commutes with right-angle orientation. Rotate only the bounded
    // thumbnail, avoiding a second full source raster for portrait previews.
    let swaps_axes = matches!(
        orientation,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    let (source_width, source_height) = if swaps_axes {
        (image.height(), image.width())
    } else {
        image.dimensions()
    };
    let scale = (f64::from(max_width) / f64::from(source_width))
        .min(f64::from(max_height) / f64::from(source_height))
        .min(1.);
    let width = (f64::from(source_width) * scale)
        .round()
        .max(1.)
        .min(f64::from(max_width)) as u32;
    let height = (f64::from(source_height) * scale)
        .round()
        .max(1.)
        .min(f64::from(max_height)) as u32;
    let (raster_width, raster_height) = if swaps_axes {
        (height, width)
    } else {
        (width, height)
    };
    image = crate::preview::thumbnail(
        &image,
        raster_width,
        raster_height,
        transfer.as_ref(),
        cancel,
    )?;
    image.apply_orientation(orientation);
    if let Some(profile) = colour.icc() {
        image = crate::colour::to_srgb(image, profile, cancel)?;
    }
    let mut bytes = BoundedBytes::with_limit(20 * 1024 * 1024);
    image::codecs::png::PngEncoder::new(&mut bytes).write_image(
        image.as_bytes(),
        width,
        height,
        image.color().into(),
    )?;
    cancel.check()?;
    let current = fs::metadata(&input.path)?;
    if current.len() != input.metadata.len()
        || current.modified().ok() != input.metadata.modified().ok()
    {
        return Err(Error::InputChanged);
    }
    Ok(crate::ImagePreview {
        png: bytes.into_inner(),
        width,
        height,
        source_width,
        source_height,
        has_icc_profile: colour.is_tagged(),
    })
}

pub fn inspect_metadata(
    path: &Path,
    cancel: &Cancellation,
) -> Result<crate::MetadataReport, Error> {
    let input = load(path, cancel)?;
    let mut source = decoder(&input.bytes, input.format)?;
    let icc = embedded(&mut source, &input.bytes, input.format)?.is_some();
    drop(source);
    let result = crate::metadata::report(&input.bytes, input.format, icc, cancel)?;
    cancel.check()?;
    let current = fs::metadata(&input.path)?;
    if current.len() != input.metadata.len()
        || current.modified().ok() != input.metadata.modified().ok()
    {
        return Err(Error::InputChanged);
    }
    Ok(result)
}

/// Read-only dominant sRGB palette. Quantized bins and clustering have fixed bounds.
pub fn palette(path: &Path, colours: u8, cancel: &Cancellation) -> Result<crate::Palette, Error> {
    if !(1..=16).contains(&colours) {
        return Err(Error::InvalidOptions(
            "Choose between 1 and 16 palette colours.".into(),
        ));
    }
    let input = load(path, cancel)?;
    let mut source = decoder(&input.bytes, input.format)?;
    let colour = colour(&mut source, &input.bytes, input.format)?;
    let image = raster(source, colour, cancel)?;
    drop(input.bytes);
    let image = image.into_srgb(cancel)?;
    let result = crate::palette::extract(&image, colours, cancel)?;
    cancel.check()?;
    let current = fs::metadata(&input.path)?;
    if current.len() != input.metadata.len()
        || current.modified().ok() != input.metadata.modified().ok()
    {
        return Err(Error::InputChanged);
    }
    Ok(result)
}

/// Shared, oriented sRGB raster for composition and PDF adapters.
pub(crate) struct RasterSource {
    pub path: PathBuf,
    pub image: DynamicImage,
    pub before: Metadata,
}
pub(crate) fn read_srgb(path: &Path, cancel: &Cancellation) -> Result<RasterSource, Error> {
    let input = load(path, cancel)?;
    let mut source = decoder(&input.bytes, input.format)?;
    let orientation = source.orientation()?;
    let colour = colour(&mut source, &input.bytes, input.format)?;
    let mut raster = raster(source, colour, cancel)?;
    drop(input.bytes);
    raster.image.apply_orientation(orientation);
    cancel.check()?;
    let image = raster.into_srgb(cancel)?;
    Ok(RasterSource {
        path: input.path,
        image,
        before: input.metadata,
    })
}
/// The same for a picture that is part of another file.
pub(crate) fn srgb_from_bytes(
    bytes: &[u8],
    cancel: &Cancellation,
) -> Result<(DynamicImage, Format), Error> {
    let format = sniff(bytes)?;
    check_container(bytes, format)?;
    let mut source = decoder(bytes, format)?;
    let orientation = source.orientation()?;
    let colour = colour(&mut source, bytes, format)?;
    let mut raster = raster(source, colour, cancel)?;
    raster.image.apply_orientation(orientation);
    Ok((raster.into_srgb(cancel)?, format))
}
pub(crate) fn unchanged(path: &Path, before: &Metadata) -> Result<(), Error> {
    let current = fs::metadata(path)?;
    if current.len() != before.len() || current.modified().ok() != before.modified().ok() {
        return Err(Error::InputChanged);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if current.dev() != before.dev() || current.ino() != before.ino() {
            return Err(Error::InputChanged);
        }
    }
    Ok(())
}

pub fn convert(
    request: &Request,
    cancel: &Cancellation,
    progress: &dyn Fn(Stage),
) -> Result<Completed, Error> {
    let start = Instant::now();
    if request.protocol != 1 {
        return Err(Error::InvalidOptions(
            "Unsupported operation protocol.".into(),
        ));
    }
    request.options.validate(request.to)?;
    if request.options.image_watermark.is_some() != request.watermark_input.is_some() {
        return Err(Error::InvalidOptions(
            "Choose an image watermark and its settings together.".into(),
        ));
    }
    cancel.check()?;
    progress(Stage::Reading);
    let input = load(&request.input, cancel)?;
    // Damaged details are no reason to refuse the picture they came with.
    let mut detail_note = None;
    let metadata = match crate::metadata::selected(
        &input.bytes,
        input.format,
        &request.options.metadata,
        cancel,
    ) {
        Ok(packet) => {
            if packet.as_ref().is_some_and(|p| p.partial) {
                detail_note = Some("Some of the photo details could not be kept.".to_string());
            }
            packet.filter(|p| !p.retained.is_empty())
        }
        Err(Error::Cancelled) => return Err(Error::Cancelled),
        Err(_) => {
            detail_note = Some(
                "The photo details in this file are damaged or too large, so they were left out."
                    .to_string(),
            );
            None
        }
    };
    let exif = metadata.as_ref().map(|packet| packet.bytes.as_slice());
    progress(Stage::Decoding);
    let input_bytes = input.bytes.len() as u64;
    let (bytes, from, to) = (input.bytes, input.format, request.to);
    // A moving GIF saved as a GIF would silently lose its movement, and there is
    // a tool that keeps it.
    if input.contents.animated && from == Format::Gif && to == Format::Gif {
        return Err(Error::Animation);
    }
    let contents = input.contents;
    let (mut img, source_icc, source_colour, has_alpha, notes) = aside(
        from != Format::Heif,
        cancel,
        move || {
            let mut source = decoder(&bytes, from)?;
            let orientation = source.orientation()?;
            let source_icc = embedded(&mut source, &bytes, from)?;
            let colour = colour(&mut source, &bytes, from)?;
            let has_alpha = source.color_type().has_alpha();
            let reduced = is_deep(source.color_type())
                && matches!(to, Format::Png | Format::Tiff | Format::Jxl);
            let print = match from {
                Format::Jpeg => jpeg_components(&bytes) == Some(4),
                Format::Tiff => crate::tiff_in::facts(&bytes)?.is_print(),
                _ => false,
            };
            let mut notes = notices(&contents, &colour, print, reduced);
            let tiff = (from == Format::Tiff)
                .then(|| crate::tiff_in::facts(&bytes))
                .transpose()?;
            if tiff.as_ref().is_some_and(|t| t.has_spare_channel()) {
                notes.push(
                    "It has an extra ink or channel that isn't shown in the saved copy.".into(),
                );
            }
            if let Some(icc) = &source_icc
                && !colour.is_tagged()
                && !tiff.is_some_and(|t| t.is_lab())
                && !crate::colour::fits(icc, print)
            {
                notes.push(
                    "Its colour profile is damaged or made for another kind of picture. The colours were read as ordinary screen colours (sRGB)."
                        .into(),
                );
            }
            notes.extend(detail_note);
            let Raster { mut image, colour } = raster(source, colour, &Cancellation::default())?;
            drop(bytes);
            image.apply_orientation(orientation);
            Ok((image, source_icc, colour, has_alpha, notes))
        },
    )?;
    let options = &request.options;
    let needs_colour = options.width.is_some()
        || options.height.is_some()
        || options.resize_percent.is_some()
        || ((has_alpha || options.canvas.is_some() || options.border.is_some())
            && request.to == Format::Jpeg)
        || (options.target_bytes.is_some() && options.allow_downscale)
        || options.image_watermark.is_some()
        || options.text_watermark.is_some()
        || !options.adjustments.is_neutral()
        || options.straighten != 0
        || options
            .canvas
            .as_ref()
            .is_some_and(|v| v.background[3] != 0)
        || options.border.as_ref().is_some_and(|v| v.colour[3] != 0);
    let mut icc = source_colour.icc().map(<[u8]>::to_vec);
    // Formats without room for a profile show every picture as sRGB, and a
    // profile made of tables can't be edited in.
    let convert_colour = icc.is_some()
        && (options.colour_policy == ColourPolicy::Srgb
            || !request.to.supports_icc()
            || (needs_colour && matches!(source_colour, SourceColour::Table(_))));
    let colour_converted =
        convert_colour || (source_colour.is_tagged() && source_colour.icc().is_none());
    if convert_colour {
        img = crate::colour::to_srgb(img, icc.as_deref().unwrap(), cancel)?;
        icc = if request.to.supports_icc() {
            Some(
                moxcms::ColorProfile::new_srgb()
                    .encode()
                    .map_err(|_| Error::Colour)?,
            )
        } else {
            None
        };
    }
    let colour = if needs_colour {
        icc.as_deref().map(RgbTransfer::new).transpose()?
    } else {
        None
    };
    progress(Stage::Transforming);
    cancel.check()?;
    img = crate::redact::apply(img, &options.redactions, cancel)?;
    if let Some(crop) = options.crop {
        let (w, h) = img.dimensions();
        if crop.x >= w || crop.y >= h || crop.width > w - crop.x || crop.height > h - crop.y {
            return Err(Error::InvalidOptions(
                "Crop rectangle extends beyond the oriented image.".into(),
            ));
        }
        img = img.crop_imm(crop.x, crop.y, crop.width, crop.height);
        cancel.check()?;
    }
    // A later flip mirrors the angle, so turn the other way to match what is seen.
    let seen = if options.flip_horizontal != options.flip_vertical {
        -options.straighten
    } else {
        options.straighten
    };
    img = crate::turn::straighten(img, seen, cancel)?;
    if options.width.is_some() || options.height.is_some() || options.resize_percent.is_some() {
        let (w, h) = img.dimensions();
        let (nw, nh) = if let Some(percent) = options.resize_percent {
            let scaled = |value| ((u64::from(value) * u64::from(percent) + 50) / 100).max(1);
            (scaled(w), scaled(h))
        } else if !options.keep_aspect {
            let nw = options.width.unwrap();
            let nh = options.height.unwrap();
            if !options.allow_upscale && (nw > w || nh > h) {
                return Err(Error::InvalidOptions("Exact dimensions enlarge this image. Enable enlargement or use smaller dimensions.".into()));
            }
            (u64::from(nw), u64::from(nh))
        } else {
            let mut scale = options
                .width
                .map(|v| v as f64 / w as f64)
                .unwrap_or(f64::INFINITY)
                .min(
                    options
                        .height
                        .map(|v| v as f64 / h as f64)
                        .unwrap_or(f64::INFINITY),
                );
            if !options.allow_upscale {
                scale = scale.min(1.0);
            }
            (
                ((w as f64 * scale).round() as u64).max(1),
                ((h as f64 * scale).round() as u64).max(1),
            )
        };
        if nw > u64::from(MAX_DIMENSION) || nh > u64::from(MAX_DIMENSION) || nw * nh > max_pixels()
        {
            return Err(Error::OverLimit(format!(
                "The result would be {nw} × {nh} pixels. Choose a size of up to {} million pixels and {MAX_DIMENSION} pixels a side.",
                max_pixels() / 1_000_000
            )));
        }
        if (nw as u32, nh as u32) != img.dimensions() {
            img = resize(&img, nw as u32, nh as u32, colour.as_ref(), cancel)?;
        }
        cancel.check()?;
    }
    img = match options.rotate {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    if options.flip_horizontal {
        img = img.fliph()
    }
    if options.flip_vertical {
        img = img.flipv()
    }
    img = crate::adjustments::apply(img, &options.adjustments, colour.as_ref(), cancel)?;
    img = crate::geometry::apply(
        img,
        options.canvas.as_ref(),
        options.border.as_ref(),
        colour.as_ref(),
        cancel,
    )?;
    let mut watermark_source = None;
    if let (Some(path), Some(settings)) = (&request.watermark_input, &options.image_watermark) {
        let attachment = load(path, cancel)?;
        let mut source = decoder(&attachment.bytes, attachment.format)?;
        let (ow, oh) = source.dimensions();
        let base_pixels = u64::from(img.width()) * u64::from(img.height());
        if (base_pixels + u64::from(ow) * u64::from(oh)) * 8 > decode_bytes() * 2 {
            return Err(Error::TooLarge);
        }
        let orientation = source.orientation()?;
        let mark = self::colour(&mut source, &attachment.bytes, attachment.format)?;
        let mut mark = raster(source, mark, cancel)?;
        drop(attachment.bytes);
        mark.image.apply_orientation(orientation);
        let overlay = mark.into_srgb(cancel)?;
        img = crate::overlay::apply(img, overlay, settings, colour.as_ref(), cancel)?;
        watermark_source = Some((attachment.path, attachment.metadata));
    }
    img = crate::watermark::apply(
        img,
        options.text_watermark.as_ref(),
        colour.as_ref(),
        cancel,
    )?;
    if request.to == Format::Jpeg && img.color().has_alpha() {
        img = flatten(img, options.background, colour.as_ref(), cancel)?
    }
    if request.to == Format::Gif {
        img = crate::gif::prepare(img, options.gif_transparency, options.background, cancel)?;
    }
    progress(Stage::Encoding);
    cancel.check()?;
    let (bytes, width, height, quality) = if options.target_bytes.is_some() {
        fit_target_size(&img, icc.as_deref(), exif, request, cancel, colour.as_ref())?
    } else if request.to == Format::Ico {
        let (bytes, width, height) =
            crate::ico::encode(&img, &options.icon_sizes, options.allow_upscale, cancel)?;
        (bytes, width, height, None)
    } else if request.to == Format::Gif {
        (
            crate::gif::encode(&img, cancel)?,
            img.width(),
            img.height(),
            None,
        )
    } else if request.to == Format::Webp
        && options.webp_compression == Some(crate::WebpCompression::Lossy)
    {
        let quality = options.quality.unwrap_or(80);
        (
            crate::webp_lossy::encode(&img, quality, icc.as_deref(), exif, cancel)?,
            img.width(),
            img.height(),
            Some(quality),
        )
    } else {
        (
            encode_interruptible(
                &mut img,
                request.to,
                options.quality.unwrap_or(match request.to {
                    Format::Avif => AVIF_QUALITY,
                    Format::Heif => HEIC_QUALITY,
                    _ => 85,
                }),
                icc.as_deref(),
                exif,
                options.png_compression.unwrap_or(PngCompression::Fast),
                cancel,
            )?,
            img.width(),
            img.height(),
            match request.to {
                Format::Jpeg => Some(options.quality.unwrap_or(85)),
                Format::Avif => Some(options.quality.unwrap_or(AVIF_QUALITY)),
                Format::Heif => Some(options.quality.unwrap_or(HEIC_QUALITY)),
                _ => None,
            },
        )
    };
    let bytes = match options.dpi {
        Some(dpi) => crate::dpi::apply(bytes, request.to, dpi)?,
        None => bytes,
    };
    // Kept only for JPEG XL, whose lossless output is compared sample by sample.
    let lossless = if request.to == Format::Jxl {
        Some(img)
    } else {
        drop(img);
        None
    };
    cancel.check()?;
    progress(Stage::Validating);
    if bytes.is_empty()
        || options
            .target_bytes
            .is_some_and(|target| bytes.len() as u64 > target)
    {
        return Err(Error::InvalidOutput);
    }
    let written = if matches!(request.to, Format::Avif | Format::Jxl | Format::Heif) {
        crate::modern::sniff(&bytes) == Some(request.to)
    } else {
        image::guess_format(&bytes).ok() == Some(request.to.image_format()?)
    };
    if !written {
        return Err(Error::InvalidOutput);
    }
    if request.to == Format::Ico {
        crate::ico::validate_output(&bytes, cancel)?;
    }
    crate::metadata::validate_output(
        &bytes,
        request.to,
        &options.metadata,
        metadata.as_ref(),
        cancel,
    )?;
    let (to, expected_icc) = (request.to, icc.clone());
    let bytes = aside(to != Format::Heif, cancel, move || {
        let mut output_decoder = decoder(&bytes, to)?;
        if embedded(&mut output_decoder, &bytes, to).map_err(|_| Error::InvalidOutput)?
            != expected_icc
        {
            return Err(Error::InvalidOutput);
        }
        let check = DynamicImage::from_decoder(output_decoder)?;
        if check.dimensions() != (width, height) {
            return Err(Error::InvalidOutput);
        }
        // JPEG XL output is lossless: every decoded sample must match. The modern
        // decoders return RGB or RGBA, so greyscale is compared after expansion.
        if let Some(encoded) = lossless {
            let same = match check.color() {
                ColorType::Rgba8 => check.as_bytes() == encoded.to_rgba8().as_raw().as_slice(),
                ColorType::Rgb8 => check.as_bytes() == encoded.to_rgb8().as_raw().as_slice(),
                _ => false,
            };
            if !same {
                return Err(Error::InvalidOutput);
            }
        }
        Ok(bytes)
    })?;
    let current = fs::metadata(&input.path)?;
    if current.len() != input.metadata.len()
        || current.modified().ok() != input.metadata.modified().ok()
    {
        return Err(Error::InputChanged);
    }
    if let Some((path, before)) = watermark_source {
        let current = fs::metadata(path)?;
        if current.len() != before.len() || current.modified().ok() != before.modified().ok() {
            return Err(Error::InputChanged);
        }
    }
    cancel.check()?;
    progress(Stage::Committing);
    let parent = input
        .path
        .parent()
        .ok_or_else(|| Error::InvalidInput("The source has no parent folder.".into()))?;
    let name = crate::naming::render(
        options.name_template.as_deref(),
        &input.path,
        width,
        height,
        request.to,
        options.name_index,
    )?;
    let icon_images = if request.to == Format::Ico {
        crate::ico::directory(&bytes)?
            .entries
            .into_iter()
            .map(|entry| entry.info)
            .collect()
    } else {
        vec![]
    };
    let output = output::commit(
        &bytes,
        &input.path,
        request.output_dir.as_deref().unwrap_or(parent),
        request.to.extension(),
        name.as_deref(),
        output::Audience::of([&input.path]),
        cancel,
    )?;
    Ok(Completed {
        icon_images,
        input: input.path,
        output,
        format: request.to,
        input_bytes,
        output_bytes: bytes.len() as u64,
        width,
        height,
        quality,
        gif_transparency: (request.to == Format::Gif).then_some(
            options
                .gif_transparency
                .unwrap_or(crate::GifTransparency::Preserve {}),
        ),
        webp_compression: (request.to == Format::Webp).then_some(
            options
                .webp_compression
                .unwrap_or(crate::WebpCompression::Lossless),
        ),
        png_compression: (request.to == Format::Png)
            .then_some(options.png_compression.unwrap_or(PngCompression::Fast)),
        duration_ms: start.elapsed().as_millis(),
        metadata_removed: metadata.is_none(),
        metadata_retained: metadata.map(|packet| packet.retained).unwrap_or_default(),
        icc_preserved: source_icc.is_some() && source_icc == icc,
        colour_converted,
        notices: notes,
    })
}

/// Lossless 8-bit JPEG XL (libjxl's fast-lossless design, via zune-jpegxl),
/// written as a bare codestream that names sRGB. The shared pipeline decodes
/// to 8-bit samples, so this is the depth every export receives.
fn encode_jxl(img: &DynamicImage) -> Result<Vec<u8>, Error> {
    use zune_core::{bit_depth::BitDepth, colorspace::ColorSpace, options::EncoderOptions};
    if img.width() < 2 || img.height() < 2 {
        return Err(Error::InvalidOptions(
            "JPEG XL output needs an image at least 2 pixels wide and 2 pixels tall.".into(),
        ));
    }
    let (colorspace, depth) = match img.color() {
        ColorType::L8 => (ColorSpace::Luma, BitDepth::Eight),
        ColorType::La8 => (ColorSpace::LumaA, BitDepth::Eight),
        ColorType::Rgb8 => (ColorSpace::RGB, BitDepth::Eight),
        ColorType::Rgba8 => (ColorSpace::RGBA, BitDepth::Eight),
        _ => return Err(Error::Colour),
    };
    let options = EncoderOptions::new(
        img.width() as usize,
        img.height() as usize,
        colorspace,
        depth,
    );
    let mut bytes = BoundedBytes::default();
    zune_jpegxl::JxlSimpleEncoder::new(img.as_bytes(), options)
        .encode(&mut bytes)
        .map_err(|_| Error::InvalidOutput)?;
    Ok(bytes.into_inner())
}

/// rav1e speed preset for AVIF output (0 slowest/smallest … 10 fastest).
pub const AVIF_SPEED: u8 = 6;
/// Default AVIF quality when none is chosen.
pub const AVIF_QUALITY: u8 = 70;
/// Default HEIC quality when none is chosen.
pub const HEIC_QUALITY: u8 = 80;

/// A sheet or tile made by Combine and Split. WebP follows the quality like
/// JPEG does, and keeps every pixel at 100.
pub(crate) fn encode_at_quality(
    image: &mut DynamicImage,
    format: Format,
    quality: u8,
    cancel: &Cancellation,
) -> Result<Vec<u8>, Error> {
    if format == Format::Webp && quality < 100 {
        return crate::webp_lossy::encode(image, quality, None, None, cancel);
    }
    encode_interruptible(
        image,
        format,
        quality,
        None,
        None,
        PngCompression::Balanced,
        cancel,
    )
}

/// [`encode`], giving up as soon as the job is cancelled.
pub(crate) fn encode_interruptible(
    image: &mut DynamicImage,
    to: Format,
    quality: u8,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    png_compression: PngCompression,
    cancel: &Cancellation,
) -> Result<Vec<u8>, Error> {
    // The image is lent to the encoder rather than copied.
    let owned = std::mem::replace(image, DynamicImage::new_rgb8(1, 1));
    let (icc, exif) = (icc.map(<[u8]>::to_vec), exif.map(<[u8]>::to_vec));
    let (owned, bytes) = aside(to != Format::Heif, cancel, move || {
        let bytes = encode(
            &owned,
            to,
            quality,
            icc.as_deref(),
            exif.as_deref(),
            png_compression,
        );
        Ok((owned, bytes))
    })?;
    *image = owned;
    bytes
}

/// Runs one long step on a thread of its own while this one watches for a
/// cancel, which is then answered at once. The abandoned step ends with the
/// worker process, so it must not write files. The system's HEIC codec stays on
/// the calling thread (`apart` false), which Windows has set up for it.
fn aside<T: Send + 'static>(
    apart: bool,
    cancel: &Cancellation,
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    cancel.check()?;
    if !apart {
        let done = work()?;
        cancel.check()?;
        return Ok(done);
    }
    let (send, receive) = channel();
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(move || {
            let _ = send.send(crate::modern::contained(work));
        })?;
    loop {
        match receive.recv_timeout(std::time::Duration::from_millis(50)) {
            Ok(done) => {
                cancel.check()?;
                return done;
            }
            Err(RecvTimeoutError::Timeout) => cancel.check()?,
            Err(RecvTimeoutError::Disconnected) => return Err(Error::InvalidOutput),
        }
    }
}

/// The longest side other programs open in this format. JPEG could name 65,535,
/// but libjpeg, which nearly everything uses, stops 35 pixels earlier.
fn longest_side(to: Format) -> u32 {
    match to {
        Format::Webp => 16_383,
        Format::Jpeg => 65_500,
        _ => MAX_DIMENSION,
    }
}

pub(crate) fn fits_format(to: Format, width: u32, height: u32) -> Result<(), Error> {
    let most = longest_side(to);
    if width.max(height) <= most {
        return Ok(());
    }
    let name = if to == Format::Webp { "WebP" } else { "JPG" };
    Err(Error::OverLimit(format!(
        "{name} pictures can have at most {},{:03} pixels a side, and this one is {width} × {height}. Make it smaller, or save it as PNG or TIFF.",
        most / 1000,
        most % 1000
    )))
}

pub(crate) fn encode(
    img: &DynamicImage,
    to: Format,
    quality: u8,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    png_compression: PngCompression,
) -> Result<Vec<u8>, Error> {
    fits_format(to, img.width(), img.height())?;
    // BMP palettes cannot carry luma-alpha; TIFF has no LA8 encoder. Expand those
    // samples explicitly so every accepted alpha channel survives the export.
    let expanded = if matches!(to, Format::Bmp | Format::Tiff) && img.color() == ColorType::La8 {
        Some(DynamicImage::ImageRgba8(img.to_rgba8()))
    } else {
        None
    };
    let img = expanded.as_ref().unwrap_or(img);
    let mut bytes = BoundedBytes::default();
    match to {
        Format::Jxl => return encode_jxl(img),
        Format::Heif => return crate::system_codec::encode_heif(img, quality),
        Format::Svg | Format::Jp2 => {
            return Err(Error::InvalidOptions(format!(
                "{} output is unavailable.",
                to.extension().to_uppercase()
            )));
        }
        Format::Avif => {
            use image::codecs::avif::{AvifEncoder, ColorSpace};
            // Speed 6 balances encode time and size.
            AvifEncoder::new_with_speed_quality(&mut bytes, AVIF_SPEED, quality)
                .with_colorspace(ColorSpace::Srgb)
                .write_image(
                    img.as_bytes(),
                    img.width(),
                    img.height(),
                    img.color().into(),
                )?;
        }
        Format::Gif => return crate::gif::encode(img, &Cancellation::default()),
        Format::Ico => {
            return crate::ico::encode(img, &[], false, &Cancellation::default())
                .map(|result| result.0);
        }
        Format::Jpeg => {
            let mut e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality);
            if let Some(p) = icc {
                e.set_icc_profile(p.to_vec())
                    .map_err(image::ImageError::Unsupported)?
            }
            if let Some(exif) = exif {
                e.set_exif_metadata(exif.to_vec())
                    .map_err(image::ImageError::Unsupported)?;
            }
            e.encode_image(img)?;
        }
        Format::Png => {
            use image::codecs::png::{CompressionType, FilterType, PngEncoder};
            let compression = match png_compression {
                PngCompression::Fast => CompressionType::Fast,
                PngCompression::Balanced => CompressionType::Default,
                PngCompression::High => CompressionType::Best,
            };
            let mut e = PngEncoder::new_with_quality(&mut bytes, compression, FilterType::Adaptive);
            if let Some(p) = icc {
                e.set_icc_profile(p.to_vec())
                    .map_err(image::ImageError::Unsupported)?
            }
            if let Some(exif) = exif {
                e.set_exif_metadata(exif.to_vec())
                    .map_err(image::ImageError::Unsupported)?;
            }
            e.write_image(
                img.as_bytes(),
                img.width(),
                img.height(),
                img.color().into(),
            )?;
        }
        Format::Tiff if exif.is_some() => {
            crate::metadata::write_tiff(img, icc, exif.unwrap(), &mut bytes)?
        }
        Format::Tiff if img.color() == ColorType::Rgba8 => {
            crate::tiff_in::write_clear(img, icc, &mut bytes)?
        }
        Format::Tiff => {
            let mut encoder = image::codecs::tiff::TiffEncoder::new(&mut bytes);
            if let Some(profile) = icc {
                encoder
                    .set_icc_profile(profile.to_vec())
                    .map_err(image::ImageError::Unsupported)?;
            }
            encoder.write_image(
                img.as_bytes(),
                img.width(),
                img.height(),
                img.color().into(),
            )?;
        }
        Format::Bmp => {
            image::codecs::bmp::BmpEncoder::new(&mut bytes).write_image(
                img.as_bytes(),
                img.width(),
                img.height(),
                img.color().into(),
            )?;
        }
        Format::Webp => {
            let mut e = image::codecs::webp::WebPEncoder::new_lossless(&mut bytes);
            if let Some(p) = icc {
                e.set_icc_profile(p.to_vec())
                    .map_err(image::ImageError::Unsupported)?
            }
            if let Some(exif) = exif {
                e.set_exif_metadata(exif.to_vec())
                    .map_err(image::ImageError::Unsupported)?;
            }
            e.write_image(
                img.as_bytes(),
                img.width(),
                img.height(),
                img.color().into(),
            )?;
        }
    }
    Ok(bytes.data)
}
pub(crate) struct BoundedBytes {
    limit: u64,
    data: Vec<u8>,
    position: u64,
}
impl Default for BoundedBytes {
    fn default() -> Self {
        Self::with_limit(max_input_bytes())
    }
}
impl BoundedBytes {
    pub(crate) fn with_limit(limit: u64) -> Self {
        Self {
            limit,
            data: Vec::new(),
            position: 0,
        }
    }
    pub(crate) fn into_inner(self) -> Vec<u8> {
        self.data
    }
}
impl std::io::Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let end = self
            .position
            .checked_add(bytes.len() as u64)
            .filter(|end| *end <= self.limit)
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::FileTooLarge,
                    "The encoded output exceeds the image byte limit.",
                )
            })?;
        if end as usize > self.data.len() {
            self.data.resize(end as usize, 0);
        }
        self.data[self.position as usize..end as usize].copy_from_slice(bytes);
        self.position = end;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl std::io::Seek for BoundedBytes {
    fn seek(&mut self, from: std::io::SeekFrom) -> std::io::Result<u64> {
        let position = match from {
            std::io::SeekFrom::Start(v) => i128::from(v),
            std::io::SeekFrom::End(v) => self.data.len() as i128 + i128::from(v),
            std::io::SeekFrom::Current(v) => i128::from(self.position) + i128::from(v),
        };
        if position < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Invalid encoded-output position.",
            ));
        }
        if position > i128::from(self.limit) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::FileTooLarge,
                "The encoded output exceeds the image byte limit.",
            ));
        }
        self.position = position as u64;
        Ok(self.position)
    }
}
// Quality is discrete and encoded size need not be monotonic. Test descending
// values rather than treating a failed low-quality encode as an impossibility.
fn fit_target_size(
    img: &DynamicImage,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    request: &Request,
    cancel: &Cancellation,
    colour: Option<&RgbTransfer>,
) -> Result<(Vec<u8>, u32, u32, Option<u8>), Error> {
    let options = &request.options;
    let target = options.target_bytes.unwrap();
    let webp = request.to == Format::Webp;
    if request.to == Format::Avif {
        return fit_avif(img, request, cancel, colour);
    }
    // Both containers require more than 20 header bytes plus retained raw
    // metadata, independent of encoder quality or image dimensions.
    let metadata_bytes = icc.map_or(0, <[u8]>::len) + exif.map_or(0, <[u8]>::len);
    if target <= 20 + metadata_bytes as u64 {
        return Err(Error::TargetTooSmall);
    }
    let (mut width, mut height) = img.dimensions();
    let most = longest_side(request.to);
    if width.max(height) > most {
        if !options.allow_downscale {
            fits_format(request.to, width, height)?;
        }
        let scale = f64::from(most) / f64::from(width.max(height));
        width = (f64::from(width) * scale).floor().max(1.0) as u32;
        height = (f64::from(height) * scale).floor().max(1.0) as u32;
    }
    let trial = |width: u32, height: u32| -> Result<Option<(Vec<u8>, u8)>, Error> {
        cancel.check()?;
        let scaled = if (width, height) == img.dimensions() {
            None
        } else {
            Some(resize(img, width, height, colour, cancel)?)
        };
        let image = scaled.as_ref().unwrap_or(img);
        let maximum = options.quality.unwrap_or(if webp { 80 } else { 90 });
        best_quality(options.min_quality, maximum, |quality| {
            cancel.check()?;
            let bytes = if webp {
                crate::webp_lossy::encode(image, quality, icc, exif, cancel)?
            } else {
                encode(
                    image,
                    Format::Jpeg,
                    quality,
                    icc,
                    exif,
                    PngCompression::Fast,
                )?
            };
            Ok((bytes.len() as u64 <= target).then_some(bytes))
        })
    };
    let mut previous_miss = None;
    loop {
        if let Some((bytes, quality)) = trial(width, height)? {
            let mut best = (bytes, width, height, Some(quality));
            if let Some(mut high) = previous_miss {
                let mut low = width.max(height);
                // Recover detail between the first fitting half-size and the last
                // failure. Keep the verified fit even if sizes are not monotonic.
                for _ in 0..8 {
                    if high <= low + 1 {
                        break;
                    }
                    let middle = low + (high - low) / 2;
                    let scale = f64::from(middle) / f64::from(img.width().max(img.height()));
                    let nw = (f64::from(img.width()) * scale).round().max(1.0) as u32;
                    let nh = (f64::from(img.height()) * scale).round().max(1.0) as u32;
                    if let Some((bytes, quality)) = trial(nw, nh)? {
                        best = (bytes, nw, nh, Some(quality));
                        low = middle;
                    } else {
                        high = middle;
                    }
                }
            }
            return Ok(best);
        }
        if !options.allow_downscale || (width == 1 && height == 1) {
            break;
        }
        previous_miss = Some(width.max(height));
        // Sample from the original transformed image, without accumulated
        // resampling degradation or an arbitrary 64-pixel minimum.
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    Err(Error::TargetTooSmall)
}

/// The highest quality whose result fits, found by halving the range: about
/// seven encodes instead of fifty. `encode_at` gives `None` when it is too big.
fn best_quality(
    minimum: u8,
    maximum: u8,
    mut encode_at: impl FnMut(u8) -> Result<Option<Vec<u8>>, Error>,
) -> Result<Option<(Vec<u8>, u8)>, Error> {
    if let Some(bytes) = encode_at(maximum)? {
        return Ok(Some((bytes, maximum)));
    }
    if minimum >= maximum {
        return Ok(None);
    }
    let Some(bytes) = encode_at(minimum)? else {
        return Ok(None);
    };
    let (mut best, mut low, mut high) = (bytes, minimum, maximum);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        match encode_at(middle)? {
            Some(bytes) => (best, low) = (bytes, middle),
            None => high = middle,
        }
    }
    Ok(Some((best, low)))
}

/// As `fit_target_size`, for AVIF. Every AVIF encode is slow, so a smaller
/// picture is tried only when the minimum quality does not fit. Every accepted
/// result is measured; no size is estimated.
fn fit_avif(
    img: &DynamicImage,
    request: &Request,
    cancel: &Cancellation,
    colour: Option<&RgbTransfer>,
) -> Result<(Vec<u8>, u32, u32, Option<u8>), Error> {
    let options = &request.options;
    let target = options.target_bytes.ok_or(Error::InvalidOutput)?;
    let (mut width, mut height) = img.dimensions();
    loop {
        cancel.check()?;
        let mut scaled = resize(img, width, height, colour, cancel)?;
        let mut encode_at = |quality: u8| -> Result<Option<Vec<u8>>, Error> {
            let bytes = encode_interruptible(
                &mut scaled,
                Format::Avif,
                quality,
                None,
                None,
                PngCompression::Fast,
                cancel,
            )?;
            Ok((bytes.len() as u64 <= target).then_some(bytes))
        };
        let maximum = options.quality.unwrap_or(AVIF_QUALITY);
        if let Some((bytes, quality)) = best_quality(options.min_quality, maximum, &mut encode_at)?
        {
            return Ok((bytes, width, height, Some(quality)));
        }
        if !options.allow_downscale || (width == 1 && height == 1) {
            return Err(Error::TargetTooSmall);
        }
        width = (width * 3 / 4).max(1);
        height = (height * 3 / 4).max(1);
    }
}

pub(crate) fn flatten(
    img: DynamicImage,
    background: [u8; 3],
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if u64::from(img.width()) * u64::from(img.height()) * 8 > decode_bytes() {
        return Err(Error::TooLarge);
    }
    let rgba = img.into_rgba8();
    // Mixed as stored, not as light: that is how browsers, editors and the
    // previews here show see-through parts, so the result looks as it did.
    let mut ground = background;
    if let Some(colour) = colour {
        let light = colour.background(background.map(|v| linear(f32::from(v) / 255.)));
        ground = std::array::from_fn(|i| colour.encoded(i, light[i]));
    }
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (from, to) in rgba.rows().zip(rgb.rows_mut()) {
        cancel.check()?;
        for (p, target) in from.zip(to) {
            let alpha = u32::from(p[3]);
            target.0 = std::array::from_fn(|i| {
                ((u32::from(p[i]) * alpha + u32::from(ground[i]) * (255 - alpha) + 127) / 255) as u8
            });
        }
    }
    Ok(DynamicImage::ImageRgb8(rgb))
}
pub(crate) fn resize(
    img: &DynamicImage,
    w: u32,
    h: u32,
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if img.dimensions() == (w, h) {
        cancel.check()?;
        return Ok(img.clone());
    }
    crate::streamed_resize::resize(img, w, h, colour, cancel)
}

// Parse bounded chunk boundaries, not arbitrary byte matches inside compressed pixels.
fn check_container(bytes: &[u8], format: Format) -> Result<Contents, Error> {
    let mut contents = Contents::default();
    match format {
        Format::Svg => contents.animated = crate::svg::check(bytes)?,
        Format::Gif => contents.animated = crate::gif::check(bytes)?,
        // Their decoders validate headers and limits before any pixels are read.
        Format::Avif | Format::Heif => contents.animated = crate::modern::is_sequence(bytes),
        Format::Jxl => contents.animated = crate::modern::jxl_is_animated(bytes),
        Format::Jp2 => {}
        Format::Ico => {
            let directory = crate::ico::directory(bytes)?;
            for entry in directory.entries {
                if entry.png {
                    check_container(entry.data, Format::Png)?;
                }
            }
        }
        Format::Tiff => contents.pictures = Some(crate::tiff_in::facts(bytes)?.pictures),
        Format::Bmp => {
            if bytes.len() < 26 {
                return Err(Error::InvalidInput("Truncated BMP header.".into()));
            }
            let size = u32::from_le_bytes(bytes[14..18].try_into().unwrap()) as usize;
            if bytes.len() < 14usize.saturating_add(size) {
                return Err(Error::InvalidInput("Truncated BMP colour header.".into()));
            }
        }

        Format::Png => {
            let mut at = 8usize;
            while at + 12 <= bytes.len() {
                let length = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
                let end = at
                    .checked_add(12)
                    .and_then(|n| n.checked_add(length))
                    .filter(|&n| n <= bytes.len())
                    .ok_or_else(|| Error::InvalidInput("Truncated PNG chunk.".into()))?;
                let kind = &bytes[at + 4..at + 8];
                contents.animated |= kind == b"acTL";
                at = end;
                if kind == b"IEND" {
                    return Ok(contents);
                }
            }
            return Err(Error::InvalidInput(
                "The PNG has no complete end marker.".into(),
            ));
        }
        Format::Webp => {
            if bytes.len() < 12 {
                return Err(Error::Unsupported);
            }
            let total = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize + 8;
            // Bytes after the picture are ignored, as they are in a JPEG.
            if total < 12 || total > bytes.len() {
                return Err(Error::InvalidInput(
                    "The WebP container size is invalid.".into(),
                ));
            }
            let bytes = &bytes[..total];
            let mut at = 12usize;
            while at + 8 <= bytes.len() {
                let length = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
                let end = at
                    .checked_add(8)
                    .and_then(|n| n.checked_add(length))
                    .and_then(|n| n.checked_add(length % 2))
                    .filter(|&n| n <= bytes.len())
                    .ok_or_else(|| Error::InvalidInput("Truncated WebP chunk.".into()))?;
                let kind = &bytes[at..at + 4];
                contents.animated |=
                    kind == b"ANMF" || (kind == b"VP8X" && length > 0 && bytes[at + 8] & 2 != 0);
                at = end;
            }
        }
        // Phones append data after the picture, and HDR photos carry a second
        // gain-map picture; the first picture is the photo. It only has to be
        // complete: an end marker somewhere after its compressed data begins.
        Format::Jpeg => {
            let mut at = 2usize;
            while at + 4 <= bytes.len() && bytes[at] == 0xff {
                let marker = bytes[at + 1];
                if marker == 0xda || marker == 0xd9 {
                    break;
                }
                if marker == 0xff {
                    at += 1;
                    continue;
                }
                let len = u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
                at = at
                    .checked_add(2 + len)
                    .filter(|&n| len >= 2 && n <= bytes.len())
                    .ok_or_else(|| Error::InvalidInput("Truncated JPEG marker.".into()))?;
            }
            if !bytes
                .get(at..)
                .is_some_and(|rest| rest.windows(2).any(|w| w == [0xff, 0xd9]))
            {
                return Err(Error::InvalidInput(
                    "The JPEG end marker is missing.".into(),
                ));
            }
        }
    }
    Ok(contents)
}

/// The colour profile embedded in a classic TIFF, read from its directory.
/// This avoids the decoder's pixel-buffer limit swallowing metadata in tiny images.
pub fn tiff_rgb_profile(bytes: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    if bytes.len() as u64 > max_input_bytes() {
        return Err(Error::TooLarge);
    }
    Ok(crate::tiff_in::facts(bytes)?.icc.map(ToOwned::to_owned))
}

#[cfg(test)]
mod writer_tests {
    use super::*;

    /// The library's shortcuts carry its own 512 MiB bound, which refused
    /// pictures Filewirl can handle. Only tests may use them.
    #[test]
    fn pictures_are_never_read_with_the_librarys_own_limit() {
        fn look(folder: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(&path, found);
                } else if !path.to_string_lossy().ends_with("tests.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let used = text.split("#[cfg(test)]\nmod ").next().unwrap();
                    for name in ["load_from_memory", "image::open("] {
                        if used.contains(name) {
                            found.push(format!("{}: {name}", path.display()));
                        }
                    }
                }
            }
        }
        let mut found = vec![];
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        look(&source, &mut found);
        assert!(found.is_empty(), "{found:#?}");
    }

    use image::{Rgba, RgbaImage};
    #[test]
    fn the_best_quality_is_found_in_a_few_tries() {
        for limit in 0..=95u8 {
            let mut tries = 0;
            let found = best_quality(40, 90, |quality| {
                tries += 1;
                Ok((quality <= limit).then(|| vec![quality]))
            })
            .unwrap();
            let expected = (limit >= 40).then(|| (vec![limit.min(90)], limit.min(90)));
            assert_eq!(found, expected, "{limit}");
            assert!(tries <= 8, "{limit}: {tries}");
        }
    }

    #[test]
    fn a_cancel_does_not_wait_for_a_long_step() {
        let cancel = std::sync::Arc::new(Cancellation::default());
        let (other, started) = (cancel.clone(), Instant::now());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            other.cancel();
        });
        let result = aside(true, &cancel, || {
            std::thread::sleep(std::time::Duration::from_secs(20));
            Ok(())
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn seekable_output_bounds_are_enforced_before_allocation() {
        use std::io::{Seek, SeekFrom, Write};
        let mut bytes = BoundedBytes::default();
        bytes.seek(SeekFrom::Start(max_input_bytes() - 1)).unwrap();
        assert!(bytes.write(&[1, 2]).is_err());
        assert!(bytes.data.is_empty());
        assert!(bytes.seek(SeekFrom::End(-1)).is_err());
        bytes.seek(SeekFrom::Start(4)).unwrap();
        bytes.write_all(&[7]).unwrap();
        bytes.seek(SeekFrom::Start(0)).unwrap();
        bytes.write_all(&[8]).unwrap();
        assert_eq!(bytes.data, [8, 0, 0, 0, 7]);
    }
    #[test]
    fn seekable_tiff_output_keeps_icc_and_pixels() {
        let profile_bytes = moxcms::ColorProfile::new_adobe_rgb().encode().unwrap();
        let image =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(1, 1, Rgba([186, 186, 186, 255])));
        let bytes = encode(
            &image,
            Format::Tiff,
            85,
            Some(&profile_bytes),
            None,
            PngCompression::Fast,
        )
        .unwrap();
        assert_eq!(
            image::guess_format(&bytes).unwrap(),
            image::ImageFormat::Tiff
        );
        check_container(&bytes, Format::Tiff).unwrap();
        let mut output = decoder(&bytes, Format::Tiff).unwrap();
        let icc = embedded(&mut output, &bytes, Format::Tiff).unwrap();
        assert_eq!(icc.as_ref().map(Vec::len), Some(profile_bytes.len()));
        assert_eq!(icc.unwrap(), profile_bytes);
        let decoded = DynamicImage::from_decoder(output).unwrap();
        assert_eq!(decoded.dimensions(), (1, 1));
    }
}

#[cfg(test)]
mod interruptible_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn cancelling_does_not_wait_for_an_avif_encode_to_finish() {
        let mut seed = 1u32;
        let noise = image::RgbImage::from_fn(1600, 1200, |_, _| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            image::Rgb(seed.to_le_bytes()[1..4].try_into().unwrap())
        });
        let mut picture = DynamicImage::ImageRgb8(noise);
        let cancel = Cancellation::default();
        let started = Instant::now();
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(200));
                cancel.cancel();
            });
            encode_interruptible(
                &mut picture,
                Format::Avif,
                AVIF_QUALITY,
                None,
                None,
                PngCompression::Fast,
                &cancel,
            )
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
