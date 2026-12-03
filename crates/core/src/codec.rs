use crate::colour::{RgbTransfer, encoded, linear};
use crate::{
    Cancellation, ColourPolicy, Completed, Error, Format, ImageInfo, MAX_DECODE_BYTES,
    MAX_DIMENSION, MAX_INPUT_BYTES, MAX_PIXELS, Options, PngCompression, Request, Stage, output,
};
use image::{
    ColorType, DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageReader, Limits,
    Rgba, Rgba32FImage, RgbaImage, imageops::FilterType, metadata::Orientation,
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
    metadata: Metadata,
}
fn load(path: &Path, cancel: &Cancellation) -> Result<Input, Error> {
    cancel.check()?;
    let path = fs::canonicalize(path)?;
    let file = crate::open_regular(&path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(Error::InvalidInput("Choose a regular image file.".into()));
    }
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(Error::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(Error::TooLarge);
    }
    cancel.check()?;
    let format = match image::guess_format(&bytes).map_err(|_| Error::Unsupported)? {
        image::ImageFormat::Jpeg => Format::Jpeg,
        image::ImageFormat::Png => Format::Png,
        image::ImageFormat::WebP => Format::Webp,
        image::ImageFormat::Tiff => Format::Tiff,
        image::ImageFormat::Bmp => Format::Bmp,
        image::ImageFormat::Ico => Format::Ico,
        image::ImageFormat::Gif => Format::Gif,
        _ => return Err(Error::Unsupported),
    };
    if let Some(extension) = path
        .extension()
        .and_then(|x| x.to_str())
        .and_then(|x| x.parse::<Format>().ok())
        && extension != format
    {
        return Err(Error::ExtensionMismatch);
    }
    check_container(&bytes, format)?;
    Ok(Input {
        path,
        bytes,
        format,
        metadata,
    })
}
fn decoder(bytes: &[u8], format: Format) -> Result<Decoder<'_>, Error> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    let decoder: Decoder<'_> = if format == Format::Ico {
        crate::ico::decoder(bytes, limits)?
    } else if format == Format::Gif {
        crate::gif::decoder(bytes)?
    } else {
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format.image_format());
        reader.limits(limits);
        Box::new(reader.into_decoder()?)
    };
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || u64::from(w) * u64::from(h) > MAX_PIXELS
        || decoder.total_bytes() > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge);
    }
    if !matches!(
        decoder.color_type(),
        ColorType::L8 | ColorType::La8 | ColorType::Rgb8 | ColorType::Rgba8
    ) {
        return Err(Error::Colour);
    }
    Ok(decoder)
}
fn profile(
    decoder: &mut Decoder<'_>,
    bytes: &[u8],
    format: Format,
) -> Result<Option<Vec<u8>>, Error> {
    let icc = if format == Format::Tiff {
        tiff_rgb_profile(bytes)?
    } else {
        decoder.icc_profile()?
    };
    if let Some(ref bytes) = icc
        && (bytes.len() < 128
            || bytes.len() > 4 * 1024 * 1024
            || &bytes[16..20] != b"RGB "
            || &bytes[36..40] != b"acsp")
    {
        return Err(Error::Colour);
    }
    Ok(icc)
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
    let icc = profile(&mut decoder, &input.bytes, input.format)?;
    let colour_editable = icc
        .as_deref()
        .is_none_or(|bytes| RgbTransfer::new(bytes).is_ok());
    let has_icc_profile = icc.is_some();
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
        colour_editable,
        orientation_normalized: orientation != Orientation::NoTransforms,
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
    let icc = profile(&mut source, &input.bytes, input.format)?;
    let colour = icc.as_deref().map(RgbTransfer::new).transpose()?;
    let mut image = DynamicImage::from_decoder(source)?;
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
    image =
        crate::preview::thumbnail(&image, raster_width, raster_height, colour.as_ref(), cancel)?;
    image.apply_orientation(orientation);
    if let Some(profile) = &icc {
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
        has_icc_profile: icc.is_some(),
    })
}

pub fn inspect_metadata(
    path: &Path,
    cancel: &Cancellation,
) -> Result<crate::MetadataReport, Error> {
    let input = load(path, cancel)?;
    let mut source = decoder(&input.bytes, input.format)?;
    let icc = profile(&mut source, &input.bytes, input.format)?.is_some();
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
    let icc = profile(&mut source, &input.bytes, input.format)?;
    let mut image = DynamicImage::from_decoder(source)?;
    drop(input.bytes);
    if let Some(icc) = icc {
        image = crate::colour::to_srgb(image, &icc, cancel)?;
    }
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
    let metadata = crate::metadata::selected(
        &input.bytes,
        input.format,
        &request.options.metadata,
        cancel,
    )?;
    let exif = metadata.as_ref().map(|packet| packet.bytes.as_slice());
    progress(Stage::Decoding);
    let mut source = decoder(&input.bytes, input.format)?;
    let orientation = source.orientation()?;
    let source_icc = profile(&mut source, &input.bytes, input.format)?;
    let mut icc = source_icc.clone();
    let has_alpha = source.color_type().has_alpha();
    let mut img = DynamicImage::from_decoder(source)?;
    let input_bytes = input.bytes.len() as u64;
    drop(input.bytes);
    img.apply_orientation(orientation);
    cancel.check()?;
    let options = &request.options;
    let colour_converted = icc.is_some() && options.colour_policy == ColourPolicy::Srgb;
    if colour_converted {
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
    } else if icc.is_some() && !request.to.supports_icc() {
        return Err(Error::InvalidOptions(
            "This output format cannot retain an ICC profile. Choose Convert to sRGB or another output format."
                .into(),
        ));
    }

    let needs_colour = options.width.is_some()
        || options.height.is_some()
        || options.resize_percent.is_some()
        || ((has_alpha || options.canvas.is_some() || options.border.is_some())
            && request.to == Format::Jpeg)
        || (options.target_bytes.is_some() && options.allow_downscale)
        || options.image_watermark.is_some()
        || options.text_watermark.is_some()
        || !options.adjustments.is_neutral()
        || options
            .canvas
            .as_ref()
            .is_some_and(|v| v.background[3] != 0)
        || options.border.as_ref().is_some_and(|v| v.colour[3] != 0);
    let colour = if needs_colour {
        icc.as_deref().map(RgbTransfer::new).transpose()?
    } else {
        None
    };
    progress(Stage::Transforming);
    cancel.check()?;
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
        if nw > u64::from(MAX_DIMENSION) || nh > u64::from(MAX_DIMENSION) || nw * nh > MAX_PIXELS {
            return Err(Error::TooLarge);
        }
        img = resize(&img, nw as u32, nh as u32, colour.as_ref(), cancel)?;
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
        if base_pixels * 12 + u64::from(ow) * u64::from(oh) * 32 > MAX_DECODE_BYTES {
            return Err(Error::TooLarge);
        }
        let orientation = source.orientation()?;
        let profile = profile(&mut source, &attachment.bytes, attachment.format)?;
        let mut overlay = DynamicImage::from_decoder(source)?;
        drop(attachment.bytes);
        overlay.apply_orientation(orientation);
        if let Some(profile) = profile {
            overlay = crate::colour::to_srgb(overlay, &profile, cancel)?;
        }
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
    let (bytes, width, height, quality) = if request.to == Format::Ico {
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
    } else if let Some(target) = options.target_bytes {
        fit_jpeg(
            &img,
            icc.as_deref(),
            exif,
            target,
            options,
            cancel,
            colour.as_ref(),
        )?
    } else {
        (
            encode(
                &img,
                request.to,
                options.quality.unwrap_or(85),
                icc.as_deref(),
                exif,
                options.png_compression.unwrap_or(PngCompression::Fast),
            )?,
            img.width(),
            img.height(),
            (request.to == Format::Jpeg).then_some(options.quality.unwrap_or(85)),
        )
    };
    drop(img);
    cancel.check()?;
    progress(Stage::Validating);
    if bytes.is_empty()
        || options
            .target_bytes
            .is_some_and(|target| bytes.len() as u64 > target)
    {
        return Err(Error::InvalidOutput);
    }
    if image::guess_format(&bytes).ok() != Some(request.to.image_format()) {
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
    let mut output_decoder = decoder(&bytes, request.to)?;
    if profile(&mut output_decoder, &bytes, request.to).map_err(|_| Error::InvalidOutput)? != icc {
        return Err(Error::InvalidOutput);
    }
    let check = DynamicImage::from_decoder(output_decoder)?;
    if check.dimensions() != (width, height) {
        return Err(Error::InvalidOutput);
    }
    drop(check);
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
    })
}

fn encode(
    img: &DynamicImage,
    to: Format,
    quality: u8,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    png_compression: PngCompression,
) -> Result<Vec<u8>, Error> {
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
        Self::with_limit(MAX_INPUT_BYTES)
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
fn fit_jpeg(
    img: &DynamicImage,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    target: u64,
    options: &Options,
    cancel: &Cancellation,
    colour: Option<&RgbTransfer>,
) -> Result<(Vec<u8>, u32, u32, Option<u8>), Error> {
    let scales: &[f64] = if options.allow_downscale {
        &[1.0, 0.85, 0.7, 0.55, 0.4, 0.3, 0.2, 0.12]
    } else {
        &[1.0]
    };
    for &scale in scales {
        cancel.check()?;
        let w = ((img.width() as f64 * scale).round() as u32).max(1);
        let h = ((img.height() as f64 * scale).round() as u32).max(1);
        // Avoid silently reducing a useful photograph to a tiny thumbnail.
        if scale != 1.0 && (w < 64 || h < 64) {
            continue;
        }

        let scaled = if scale == 1.0 {
            None
        } else {
            Some(resize(img, w, h, colour, cancel)?)
        };
        let image = scaled.as_ref().unwrap_or(img);
        let floor = options.min_quality;
        let ceiling = options.quality.unwrap_or(90);
        let mut best = encode(image, Format::Jpeg, floor, icc, exif, PngCompression::Fast)?;
        let mut best_quality = floor;
        if best.len() as u64 > target {
            continue;
        }
        cancel.check()?;
        let high = encode(
            image,
            Format::Jpeg,
            ceiling,
            icc,
            exif,
            PngCompression::Fast,
        )?;
        if high.len() as u64 <= target {
            return Ok((high, w, h, Some(ceiling)));
        }
        let (mut low, mut high) = (floor, ceiling);
        for _ in 0..7 {
            cancel.check()?;
            if high <= low + 1 {
                break;
            }
            let middle = low + (high - low) / 2;
            let encoded = encode(image, Format::Jpeg, middle, icc, exif, PngCompression::Fast)?;
            if encoded.len() as u64 <= target {
                best = encoded;
                best_quality = middle;
                low = middle
            } else {
                high = middle
            }
        }
        return Ok((best, w, h, Some(best_quality)));
    }
    Err(Error::TargetTooSmall)
}

pub(crate) fn flatten(
    img: DynamicImage,
    background: [u8; 3],
    colour: Option<&RgbTransfer>,
    cancel: &Cancellation,
) -> Result<DynamicImage, Error> {
    if u64::from(img.width()) * u64::from(img.height()) * 8 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge);
    }
    let rgba = img.into_rgba8();
    let mut bg = background.map(|v| linear(v as f32 / 255.0));
    if let Some(colour) = colour {
        bg = colour.background(bg);
    }
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (y, row) in rgb.enumerate_rows_mut() {
        cancel.check()?;
        for (x, _, target) in row {
            let p = rgba.get_pixel(x, y).0;
            let alpha = p[3] as f32 / 255.0;
            *target = image::Rgb(std::array::from_fn(|i| {
                let v = colour.map_or_else(|| linear(p[i] as f32 / 255.), |c| c.linear(i, p[i]));
                let mixed = v * alpha + bg[i] * (1. - alpha);
                colour.map_or_else(|| encoded(mixed), |c| c.encoded(i, mixed))
            }));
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
        return Ok(img.clone());
    }
    if (u64::from(img.width()) * u64::from(img.height()) + u64::from(w) * u64::from(h)) * 16
        > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge);
    }
    let rgba = img.to_rgba8();
    let mut premultiplied = Rgba32FImage::new(img.width(), img.height());
    for (y, row) in premultiplied.enumerate_rows_mut() {
        cancel.check()?;
        for (x, _, target) in row {
            let p = rgba.get_pixel(x, y).0;
            let a = p[3] as f32 / 255.;
            *target = Rgba(std::array::from_fn(|i| {
                if i == 3 {
                    a
                } else {
                    colour.map_or_else(|| linear(p[i] as f32 / 255.), |c| c.linear(i, p[i])) * a
                }
            }));
        }
    }
    drop(rgba);
    cancel.check()?;
    let scaled = image::imageops::resize(&premultiplied, w, h, FilterType::Lanczos3);
    cancel.check()?;
    let result = DynamicImage::ImageRgba8(RgbaImage::from_fn(w, h, |x, y| {
        let p = scaled.get_pixel(x, y).0;
        let a = p[3].clamp(0.0, 1.0);
        if a < 1e-6 {
            Rgba([0, 0, 0, 0])
        } else {
            Rgba([
                colour.map_or_else(|| encoded(p[0] / a), |c| c.encoded(0, p[0] / a)),
                colour.map_or_else(|| encoded(p[1] / a), |c| c.encoded(1, p[1] / a)),
                colour.map_or_else(|| encoded(p[2] / a), |c| c.encoded(2, p[2] / a)),
                (a * 255.0).round() as u8,
            ])
        }
    }));
    Ok(if img.color().has_alpha() {
        result
    } else {
        DynamicImage::ImageRgb8(result.to_rgb8())
    })
}

// Parse bounded chunk boundaries, not arbitrary byte matches inside compressed pixels.
fn check_container(bytes: &[u8], format: Format) -> Result<(), Error> {
    match format {
        Format::Gif => return crate::gif::check(bytes),
        Format::Ico => {
            let directory = crate::ico::directory(bytes)?;
            for entry in directory.entries {
                if entry.png {
                    check_container(entry.data, Format::Png)?;
                }
            }
            return Ok(());
        }
        Format::Tiff => return check_tiff(bytes).map(|_| ()),
        Format::Bmp => {
            if bytes.len() < 26 {
                return Err(Error::InvalidInput("Truncated BMP header.".into()));
            }
            let size = u32::from_le_bytes(bytes[14..18].try_into().unwrap()) as usize;
            if bytes.len() < 14usize.saturating_add(size) {
                return Err(Error::InvalidInput("Truncated BMP colour header.".into()));
            }
            if size >= 108 && u32::from_le_bytes(bytes[70..74].try_into().unwrap()) != 0x73524742 {
                return Err(Error::Colour);
            }
            if size >= 124 && bytes[126..134].iter().any(|v| *v != 0) {
                return Err(Error::Colour);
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
                let data = &bytes[at + 8..at + 8 + length];
                if kind == b"acTL" {
                    return Err(Error::Animation);
                }
                if kind == b"cICP" {
                    return Err(Error::Colour);
                }
                if kind == b"gAMA"
                    && (data.len() != 4 || u32::from_be_bytes(data.try_into().unwrap()) != 45455)
                {
                    return Err(Error::Colour);
                }
                if kind == b"cHRM"
                    && data
                        != [
                            0, 0, 122, 38, 0, 0, 128, 132, 0, 0, 250, 0, 0, 0, 128, 232, 0, 0, 117,
                            48, 0, 0, 234, 96, 0, 0, 58, 152, 0, 0, 23, 112,
                        ]
                {
                    return Err(Error::Colour);
                }
                at = end;
                if kind == b"IEND" {
                    return Ok(());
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
            if total != bytes.len() {
                return Err(Error::InvalidInput(
                    "The WebP container size is invalid.".into(),
                ));
            }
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
                if kind == b"ANIM" || kind == b"ANMF" {
                    return Err(Error::Animation);
                }
                if kind == b"VP8X" && length > 0 && bytes[at + 8] & 2 != 0 {
                    return Err(Error::Animation);
                }
                at = end;
            }
        }
        Format::Jpeg => {
            if !bytes.ends_with(&[0xff, 0xd9]) {
                return Err(Error::InvalidInput(
                    "The JPEG end marker is missing.".into(),
                ));
            }
            // Multi-picture JPEG is not flattened into its first image silently.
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
                let end = at
                    .checked_add(2 + len)
                    .filter(|&n| len >= 2 && n <= bytes.len())
                    .ok_or_else(|| Error::InvalidInput("Truncated JPEG marker.".into()))?;
                if marker == 0xe2 && bytes.get(at + 4..at + 8) == Some(b"MPF\0") {
                    return Err(Error::Animation);
                }
                at = end;
            }
        }
    }
    Ok(())
}

fn check_tiff(bytes: &[u8]) -> Result<Option<&[u8]>, Error> {
    let little = match bytes.get(..4) {
        Some(b"II*\0") => true,
        Some(b"MM\0*") => false,
        _ => return Err(Error::Unsupported),
    };
    let u16_at = |at: usize| -> Result<u16, Error> {
        let b: [u8; 2] = bytes
            .get(at..at.checked_add(2).ok_or(Error::TooLarge)?)
            .ok_or_else(|| Error::InvalidInput("Truncated TIFF directory.".into()))?
            .try_into()
            .unwrap();
        Ok(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |at: usize| -> Result<u32, Error> {
        let b: [u8; 4] = bytes
            .get(at..at.checked_add(4).ok_or(Error::TooLarge)?)
            .ok_or_else(|| Error::InvalidInput("Truncated TIFF directory.".into()))?
            .try_into()
            .unwrap();
        Ok(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let at = u32_at(4)? as usize;
    let entries = usize::from(u16_at(at)?);
    if entries > 4096 {
        return Err(Error::TooLarge);
    }
    let end = at
        .checked_add(2)
        .and_then(|v| v.checked_add(entries * 12))
        .ok_or(Error::TooLarge)?;
    if u32_at(end)? != 0 {
        return Err(Error::Animation);
    }
    let mut profiles = 0;
    let mut embedded = None;
    let mut custom_colour = false;
    for entry in 0..entries {
        let p = at + 2 + entry * 12;
        let tag = u16_at(p)?;
        let kind = u16_at(p + 2)?;
        let count = u32_at(p + 4)? as usize;
        if tag == 50706 {
            return Err(Error::Unsupported);
        }
        if matches!(tag, 301 | 318 | 319 | 529) && count > 0 {
            custom_colour = true;
        }
        if tag == 262 && (kind != 3 || count != 1 || !matches!(u16_at(p + 8)?, 0 | 1 | 2 | 3 | 6)) {
            return Err(Error::Colour);
        }
        if tag == 330 && count > 0 {
            return Err(Error::Animation);
        }
        if tag == 34675 {
            profiles += 1;
            if profiles > 1 || !matches!(kind, 1 | 7) || !(128..=4 * 1024 * 1024).contains(&count) {
                return Err(Error::Colour);
            }
            let offset = u32_at(p + 8)? as usize;
            let profile = offset
                .checked_add(count)
                .and_then(|end| bytes.get(offset..end))
                .ok_or(Error::Colour)?;
            embedded = Some(profile);
            if &profile[16..20] != b"RGB " || &profile[36..40] != b"acsp" {
                return Err(Error::Colour);
            }
        }
    }
    if custom_colour && embedded.is_none() {
        return Err(Error::Colour);
    }
    Ok(embedded)
}

/// Read bounded embedded RGB ICC data from a validated classic TIFF directory.
/// This avoids the decoder's pixel-buffer limit swallowing metadata in tiny images.
pub fn tiff_rgb_profile(bytes: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(Error::TooLarge);
    }
    check_tiff(bytes).map(|profile| profile.map(ToOwned::to_owned))
}

#[cfg(test)]
mod writer_tests {
    use super::*;
    #[test]
    fn seekable_output_bounds_are_enforced_before_allocation() {
        use std::io::{Seek, SeekFrom, Write};
        let mut bytes = BoundedBytes::default();
        bytes.seek(SeekFrom::Start(MAX_INPUT_BYTES - 1)).unwrap();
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
        let icc = profile(&mut output, &bytes, Format::Tiff).unwrap();
        assert_eq!(icc.as_ref().map(Vec::len), Some(profile_bytes.len()));
        assert_eq!(icc.unwrap(), profile_bytes);
        let decoded = DynamicImage::from_decoder(output).unwrap();
        assert_eq!(decoded.dimensions(), (1, 1));
    }
}
