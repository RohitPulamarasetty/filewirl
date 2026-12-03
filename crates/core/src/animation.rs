use crate::{
    AnimationInfo, Cancellation, Error, ExtractedFrame, Format, ImagePreview, MAX_INPUT_BYTES,
};
use image::{DynamicImage, ImageEncoder, Rgba, RgbaImage};
use std::{
    ffi::OsString,
    fs::{self, Metadata},
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

struct Input {
    path: PathBuf,
    bytes: Vec<u8>,
    before: Metadata,
    info: AnimationInfo,
}
fn load(path: &Path, cancel: &Cancellation) -> Result<Input, Error> {
    cancel.check()?;
    let path = path.canonicalize()?;
    let file = crate::open_regular(&path)?;
    let before = file.metadata()?;
    if before.len() > MAX_INPUT_BYTES {
        return Err(Error::TooLarge);
    }
    if path
        .extension()
        .and_then(|s| s.to_str())
        .and_then(|s| s.parse::<Format>().ok())
        .is_some_and(|f| f != Format::Gif)
    {
        return Err(Error::ExtensionMismatch);
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(Error::TooLarge);
    }
    cancel.check()?;
    let info = crate::gif::scan(&bytes, true)?;
    let input = Input {
        path,
        bytes,
        before,
        info,
    };
    input.unchanged()?;
    Ok(input)
}
impl Input {
    fn unchanged(&self) -> Result<(), Error> {
        let after = fs::metadata(&self.path)?;
        if after.len() != self.before.len() || after.modified().ok() != self.before.modified().ok()
        {
            return Err(Error::InputChanged);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if after.dev() != self.before.dev() || after.ino() != self.before.ino() {
                return Err(Error::InputChanged);
            }
        }
        Ok(())
    }
}
/// Inspect bounded GIF framing and timing without decoding frames or writing files.
pub fn inspect_animation(path: &Path, cancel: &Cancellation) -> Result<AnimationInfo, Error> {
    Ok(load(path, cancel)?.info)
}
fn decode(input: &Input, index: u16, cancel: &Cancellation) -> Result<RgbaImage, Error> {
    if usize::from(index) >= input.info.frames.len() {
        return Err(Error::InvalidOptions(
            "Choose an existing frame (zero-based index).".into(),
        ));
    }
    let mut reader = ::gif::DecodeOptions::new()
        .read_info(Cursor::new(&input.bytes))
        .map_err(invalid)?;
    // Web-style playback uses a transparent canvas and clears disposal-2
    // rectangles to transparency. The legacy logical background is ignored.
    let mut canvas = RgbaImage::new(input.info.width, input.info.height);
    for n in 0..=index {
        cancel.check()?;
        let frame = reader
            .next_frame_info()
            .map_err(invalid)?
            .ok_or_else(|| invalid("Missing GIF frame."))?;
        let (left, top, width, height) = (
            u32::from(frame.left),
            u32::from(frame.top),
            u32::from(frame.width),
            u32::from(frame.height),
        );
        let transparent = frame.transparent;
        let interlaced = frame.interlaced;
        let disposal = frame.dispose;
        let expected = &input.info.frames[usize::from(n)];
        if (left, top, width, height)
            != (expected.left, expected.top, expected.width, expected.height)
        {
            return Err(Error::InvalidInput(
                "Inconsistent GIF frame geometry.".into(),
            ));
        }
        let palette = reader.palette().map_err(invalid)?.to_vec();
        let mut indices = vec![0; width as usize * height as usize];
        if !reader.fill_buffer(&mut indices).map_err(invalid)? {
            return Err(invalid("Truncated GIF frame."));
        }
        let previous = if disposal == ::gif::DisposalMethod::Previous {
            Some(canvas.clone())
        } else {
            None
        };
        let passes: &[(u32, u32)] = if interlaced {
            &[(0, 8), (4, 8), (2, 4), (1, 2)]
        } else {
            &[(0, 1)]
        };
        let mut source_row = 0usize;
        for &(start, step) in passes {
            for y in (start..height).step_by(step as usize) {
                cancel.check()?;
                for x in 0..width {
                    let colour = indices[source_row * width as usize + x as usize];
                    let offset = usize::from(colour) * 3;
                    let rgb = palette
                        .get(offset..offset + 3)
                        .ok_or_else(|| invalid("GIF colour index exceeds its palette."))?;
                    if Some(colour) != transparent {
                        canvas.put_pixel(left + x, top + y, Rgba([rgb[0], rgb[1], rgb[2], 255]));
                    }
                }
                source_row += 1;
            }
        }
        if n == index {
            input.unchanged()?;
            cancel.check()?;
            return Ok(canvas);
        }
        match disposal {
            ::gif::DisposalMethod::Background => {
                let colour = Rgba([0, 0, 0, 0]);
                for y in top..top + height {
                    cancel.check()?;
                    for x in left..left + width {
                        canvas.put_pixel(x, y, colour);
                    }
                }
            }
            ::gif::DisposalMethod::Previous => canvas = previous.ok_or(Error::InvalidOutput)?,
            _ => {}
        }
    }
    Err(Error::InvalidOutput)
}
fn invalid(error: impl std::fmt::Display) -> Error {
    Error::InvalidInput(format!("The GIF could not be decoded: {error}"))
}
fn png(image: &RgbaImage, limit: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = crate::codec::BoundedBytes::with_limit(limit);
    image::codecs::png::PngEncoder::new(&mut bytes).write_image(
        image.as_raw(),
        image.width(),
        image.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(bytes.into_inner())
}
/// Preview an explicitly selected zero-based frame as a bounded sRGB PNG.
pub fn preview_animation_frame(
    path: &Path,
    index: u16,
    max_edge: u32,
    cancel: &Cancellation,
) -> Result<ImagePreview, Error> {
    if !(1..=2048).contains(&max_edge) {
        return Err(Error::InvalidOptions(
            "Preview edge must be 1–2048 pixels.".into(),
        ));
    }
    let input = load(path, cancel)?;
    let frame = decode(&input, index, cancel)?;
    let scale = (f64::from(max_edge) / f64::from(frame.width().max(frame.height()))).min(1.);
    let width = (f64::from(frame.width()) * scale).round().max(1.) as u32;
    let height = (f64::from(frame.height()) * scale).round().max(1.) as u32;
    let raster = crate::preview::thumbnail(
        &DynamicImage::ImageRgba8(frame),
        width,
        height,
        None,
        cancel,
    )?
    .into_rgba8();
    let png = png(&raster, 20 * 1024 * 1024)?;
    input.unchanged()?;
    cancel.check()?;
    Ok(ImagePreview {
        png,
        width,
        height,
        source_width: input.info.width,
        source_height: input.info.height,
        has_icc_profile: false,
    })
}
/// Save an explicitly selected composited GIF frame as a validated new PNG.
pub fn extract_animation_frame(
    path: &Path,
    index: u16,
    output_dir: Option<&Path>,
    cancel: &Cancellation,
) -> Result<ExtractedFrame, Error> {
    let input = load(path, cancel)?;
    let frame = decode(&input, index, cancel)?;
    let bytes = png(&frame, MAX_INPUT_BYTES)?;
    cancel.check()?;
    let verified =
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.into_rgba8();
    if verified != frame {
        return Err(Error::InvalidOutput);
    }
    drop(verified);
    input.unchanged()?;
    cancel.check()?;
    let mut name = OsString::from(
        input
            .path
            .file_stem()
            .ok_or_else(|| invalid("The source needs a file name."))?,
    );
    name.push(format!("-frame-{:03}", u32::from(index) + 1));
    let directory = output_dir
        .or_else(|| input.path.parent())
        .ok_or_else(|| invalid("The source needs a parent folder."))?;
    let output = crate::output::commit(&bytes, &input.path, directory, "png", Some(&name), cancel)?;
    Ok(ExtractedFrame {
        output,
        index,
        width: frame.width(),
        height: frame.height(),
        bytes: bytes.len() as u64,
        delay_ms: input.info.frames[usize::from(index)].delay_ms,
    })
}
