//! Combine several images into one new image: a row, a column, a grid or a
//! labelled contact sheet. Inputs are read one at a time through the shared
//! oriented sRGB path and composed onto a single bounded canvas; originals are
//! never modified and the result is published with the usual no-clobber commit.
use crate::{
    Cancellation, Error, Format, MAX_DIMENSION, MAX_PIXELS, PngCompression, codec, output,
};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, VariableFont, point};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const FONT: &[u8] = include_bytes!("../../../assets/fonts/filewirl-sans.ttf");
/// A structural ceiling only. The practical limit is resource-based: the
/// combined canvas must fit [`MAX_PIXELS`] and every image must keep a
/// visible cell, and inputs are decoded one at a time.
pub const MAX_COMBINE_INPUTS: usize = 10_000;
/// Smallest automatic image size before a sheet is refused as too large.
const MIN_AUTO_SIZE: u32 = 16;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CombineLayout {
    /// Side by side.
    #[default]
    Row,
    /// Stacked.
    Column,
    /// Cells filled left to right, top to bottom.
    Grid,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CombineFit {
    /// The whole image is visible inside its cell.
    #[default]
    Contain,
    /// The image fills its cell; edges are trimmed.
    Cover,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CombineSizing {
    /// Rows share a height, columns a width and grid cells one square size.
    #[default]
    Match,
    /// Every image keeps its own pixel size; cells fit the largest image.
    Original,
}

/// Where an image sits in a cell larger than it, or which part a trimmed
/// image keeps. Applies to both axes in grids and the cross axis otherwise.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CombineAlign {
    Start,
    #[default]
    Center,
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CombineOptions {
    pub layout: CombineLayout,
    /// Grid columns; 0 derives them from `rows`, or picks a near-square grid.
    pub columns: u16,
    /// Grid rows when `columns` is 0; 0 is automatic.
    pub rows: u16,
    /// Row height, column width or grid cell edge in pixels; 0 picks one from
    /// the inputs and reduces it if the sheet would be too large.
    pub size: u32,
    pub sizing: CombineSizing,
    pub align: CombineAlign,
    pub gap: u32,
    pub padding: u32,
    /// RGBA. JPEG output always uses it fully opaque.
    pub background: [u8; 4],
    /// How grid cells hold images of other shapes.
    pub fit: CombineFit,
    /// File names under each image, for contact sheets.
    pub labels: bool,
    /// Label text height in pixels; 0 follows the image size.
    pub label_size: u32,
    /// Label colour; automatic contrast with the background when absent.
    pub label_colour: Option<[u8; 4]>,
    pub format: Format,
    pub quality: u8,
    /// Output file name without extension.
    pub name: Option<String>,
}
impl Default for CombineOptions {
    fn default() -> Self {
        Self {
            layout: CombineLayout::Row,
            columns: 0,
            rows: 0,
            size: 0,
            sizing: CombineSizing::Match,
            align: CombineAlign::Center,
            gap: 16,
            padding: 16,
            background: [255, 255, 255, 255],
            fit: CombineFit::Contain,
            labels: false,
            label_size: 0,
            label_colour: None,
            format: Format::Png,
            quality: 90,
            name: None,
        }
    }
}
impl CombineOptions {
    pub fn validate(&self) -> Result<(), Error> {
        if !matches!(self.format, Format::Png | Format::Jpeg | Format::Webp) {
            return Err(Error::InvalidOptions(
                "Combined images save as PNG, JPEG or WebP.".into(),
            ));
        }
        if !(1..=100).contains(&self.quality) {
            return Err(Error::InvalidOptions(
                "Quality must be from 1 to 100.".into(),
            ));
        }
        if self.gap > 2000 || self.padding > 2000 {
            return Err(Error::InvalidOptions(
                "Spacing and padding must be 2000 pixels or less.".into(),
            ));
        }
        if self.size > MAX_DIMENSION {
            return Err(Error::InvalidOptions(format!(
                "Image size must be {MAX_DIMENSION} pixels or less."
            )));
        }
        if self.columns > 1000 || self.rows > 1000 {
            return Err(Error::InvalidOptions(
                "Use 1000 columns or rows or fewer.".into(),
            ));
        }
        if self.label_size > 400 {
            return Err(Error::InvalidOptions(
                "Label text must be 400 pixels or smaller.".into(),
            ));
        }
        if let Some(name) = &self.name
            && !crate::naming::safe_stem(name)
        {
            return Err(Error::InvalidOptions(
                "Use a file name without folders or reserved characters.".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CombineOperation {
    CombineImages,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombineRequest {
    pub protocol: u8,
    pub operation: CombineOperation,
    pub inputs: Vec<PathBuf>,
    #[serde(default)]
    pub options: CombineOptions,
    pub output_dir: Option<PathBuf>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombineCompleted {
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub images: u32,
    pub bytes: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombineProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
}

/// Where one input lands. `x, y, width, height` is its slot on the canvas;
/// the image is resized to `scaled_width × scaled_height` and drawn at
/// `offset_x, offset_y` from the slot's corner, clipped to the slot (offsets
/// are negative when a `Cover` image is trimmed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombineCell {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub scaled_width: u32,
    pub scaled_height: u32,
    pub offset_x: i32,
    pub offset_y: i32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombineSheet {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<CombineCell>,
    /// Height reserved under each cell for its label; 0 without labels.
    pub label_height: u32,
    pub font_px: u32,
    /// The image size used: requested, automatic, or automatically reduced.
    pub size: u32,
    /// True when an automatic size was reduced to keep the sheet in bounds.
    pub reduced: bool,
    pub columns: u32,
    pub rows: u32,
}

fn scaled(value: u32, numerator: u32, denominator: u32) -> u32 {
    ((u64::from(value) * u64::from(numerator) + u64::from(denominator) / 2)
        / u64::from(denominator))
    .max(1) as u32
}
fn too_large() -> Error {
    Error::InvalidOptions(format!(
        "The combined image would exceed {} megapixels or {MAX_DIMENSION} pixels per side. Choose a smaller size, less spacing or fewer images.",
        MAX_PIXELS / 1_000_000
    ))
}
fn aligned(room: u32, content: u32, align: CombineAlign) -> i32 {
    let spare = i64::from(room) - i64::from(content);
    (match align {
        CombineAlign::Start => 0,
        CombineAlign::Center => spare / 2,
        CombineAlign::End => spare,
    }) as i32
}

/// Grid shape: explicit columns win, then explicit rows, then near-square.
fn grid_shape(count: u64, options: &CombineOptions) -> (u64, u64) {
    let columns = if options.columns > 0 {
        u64::from(options.columns).min(count)
    } else if options.rows > 0 {
        count.div_ceil(u64::from(options.rows).min(count))
    } else {
        (count as f64).sqrt().ceil() as u64
    }
    .max(1);
    (columns, count.div_ceil(columns))
}

/// The geometry shared by the preview and the writer.
pub fn combine_layout(
    dimensions: &[(u32, u32)],
    options: &CombineOptions,
) -> Result<CombineSheet, Error> {
    options.validate()?;
    if dimensions.len() < 2 {
        return Err(Error::InvalidOptions(
            "Choose at least two images to combine.".into(),
        ));
    }
    if dimensions.len() > MAX_COMBINE_INPUTS {
        return Err(Error::InvalidOptions(format!(
            "Combine up to {MAX_COMBINE_INPUTS} images at a time."
        )));
    }
    if dimensions.iter().any(|&(w, h)| w == 0 || h == 0) {
        return Err(Error::InvalidOptions(
            "Images must have positive dimensions.".into(),
        ));
    }
    if options.sizing == CombineSizing::Original {
        return arrange(dimensions, options, 0);
    }
    // Automatic sizes follow the smallest input so nothing is enlarged.
    let auto_side = |side: fn(&(u32, u32)) -> u32| dimensions.iter().map(side).min().unwrap_or(1);
    let size = match (options.size, options.layout) {
        (0, CombineLayout::Row) => auto_side(|d| d.1),
        (0, CombineLayout::Column) => auto_side(|d| d.0),
        (0, CombineLayout::Grid) => auto_side(|d| d.0.max(d.1)).clamp(64, 1024),
        (s, _) => s,
    };
    if options.size > 0 {
        return arrange(dimensions, options, size);
    }
    // Automatic sizes shrink until the sheet fits, rather than refusing a
    // large selection outright.
    let mut current = size;
    for _ in 0..32 {
        match arrange(dimensions, options, current) {
            Ok(mut sheet) => {
                sheet.reduced = current < size;
                return Ok(sheet);
            }
            Err(Error::InvalidOptions(_)) if current > MIN_AUTO_SIZE => {
                let (w, h) = extent(dimensions, options, current);
                let pixels = (MAX_PIXELS as f64 / (w as f64 * h as f64)).sqrt();
                let side = f64::from(MAX_DIMENSION) / w.max(h) as f64;
                let factor = pixels.min(side).min(0.97);
                current = ((f64::from(current) * factor).floor() as u32).max(MIN_AUTO_SIZE);
            }
            Err(e) => return Err(e),
        }
    }
    Err(too_large())
}

fn extent(dimensions: &[(u32, u32)], options: &CombineOptions, size: u32) -> (u64, u64) {
    let sheet = arrange_unbounded(dimensions, options, size);
    (sheet.0.max(1), sheet.1.max(1))
}

fn arrange(
    dimensions: &[(u32, u32)],
    options: &CombineOptions,
    size: u32,
) -> Result<CombineSheet, Error> {
    let (width, height, cells, label, font_px, columns, rows, used) =
        arrange_unbounded(dimensions, options, size);
    if width > u64::from(MAX_DIMENSION)
        || height > u64::from(MAX_DIMENSION)
        || width * height > MAX_PIXELS
    {
        return Err(too_large());
    }
    Ok(CombineSheet {
        width: width as u32,
        height: height as u32,
        cells,
        label_height: label,
        font_px,
        size: used,
        reduced: false,
        columns: columns as u32,
        rows: rows as u32,
    })
}

#[allow(clippy::type_complexity)]
fn arrange_unbounded(
    dimensions: &[(u32, u32)],
    options: &CombineOptions,
    size: u32,
) -> (u64, u64, Vec<CombineCell>, u32, u32, u64, u64, u32) {
    let count = dimensions.len() as u64;
    let (gap, pad) = (u64::from(options.gap), u64::from(options.padding));
    let original = options.sizing == CombineSizing::Original;
    let max_w = dimensions.iter().map(|d| d.0).max().unwrap_or(1);
    let max_h = dimensions.iter().map(|d| d.1).max().unwrap_or(1);
    // The reference size for automatic label text.
    let used = if original {
        match options.layout {
            CombineLayout::Row => max_h,
            CombineLayout::Column => max_w,
            CombineLayout::Grid => max_w.max(max_h),
        }
    } else {
        size
    };
    let font_px = match (options.labels, options.label_size) {
        (false, _) => 0,
        (true, 0) => (used / 14).clamp(12, 48),
        (true, s) => s,
    };
    let label = if options.labels { font_px * 9 / 5 } else { 0 };
    let align = options.align;
    let cell =
        |x: u64, y: u64, w: u32, h: u32, sw: u32, sh: u32, ax: CombineAlign, ay: CombineAlign| {
            CombineCell {
                x: x as u32,
                y: y as u32,
                width: w,
                height: h,
                scaled_width: sw,
                scaled_height: sh,
                offset_x: aligned(w, sw, ax),
                offset_y: aligned(h, sh, ay),
            }
        };
    let mut cells = Vec::with_capacity(dimensions.len());
    let (width, height, columns, rows) = match options.layout {
        CombineLayout::Row => {
            let row_h = if original { max_h } else { size };
            let mut x = pad;
            for &(w, h) in dimensions {
                let (sw, sh) = if original {
                    (w, h)
                } else {
                    (scaled(w, size, h), size)
                };
                cells.push(cell(x, pad, sw, row_h, sw, sh, CombineAlign::Start, align));
                x += u64::from(sw) + gap;
            }
            (
                x - gap + pad,
                2 * pad + u64::from(row_h) + u64::from(label),
                count,
                1,
            )
        }
        CombineLayout::Column => {
            let col_w = if original { max_w } else { size };
            let mut y = pad;
            for &(w, h) in dimensions {
                let (sw, sh) = if original {
                    (w, h)
                } else {
                    (size, scaled(h, size, w))
                };
                cells.push(cell(pad, y, col_w, sh, sw, sh, align, CombineAlign::Start));
                y += u64::from(sh) + u64::from(label) + gap;
            }
            (2 * pad + u64::from(col_w), y - gap + pad, 1, count)
        }
        CombineLayout::Grid => {
            let (columns, rows) = grid_shape(count, options);
            let (cw, ch) = if original {
                (max_w, max_h)
            } else {
                (size, size)
            };
            for (i, &(w, h)) in dimensions.iter().enumerate() {
                let (col, row) = (i as u64 % columns, i as u64 / columns);
                let x = pad + col * (u64::from(cw) + gap);
                let y = pad + row * (u64::from(ch) + u64::from(label) + gap);
                let (sw, sh) = if original {
                    (w, h)
                } else {
                    let wide = w >= h;
                    match (options.fit, wide) {
                        (CombineFit::Contain, true) | (CombineFit::Cover, false) => {
                            (size, scaled(h, size, w))
                        }
                        (CombineFit::Contain, false) | (CombineFit::Cover, true) => {
                            (scaled(w, size, h), size)
                        }
                    }
                };
                cells.push(cell(x, y, cw, ch, sw, sh, align, align));
            }
            (
                2 * pad + columns * u64::from(cw) + (columns - 1) * gap,
                2 * pad + rows * (u64::from(ch) + u64::from(label)) + (rows - 1) * gap,
                columns,
                rows,
            )
        }
    };
    (width, height, cells, label, font_px, columns, rows, used)
}

/// Combine the inputs into one new image beside the first input or in `output_dir`.
pub fn combine_images(
    request: &CombineRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(CombineProgress),
) -> Result<CombineCompleted, Error> {
    if request.protocol != 1 {
        return Err(Error::InvalidOptions(
            "Unsupported request protocol.".into(),
        ));
    }
    let options = &request.options;
    options.validate()?;
    let total = request.inputs.len();
    if !(2..=MAX_COMBINE_INPUTS).contains(&total) {
        return Err(Error::InvalidOptions(format!(
            "Choose from 2 to {MAX_COMBINE_INPUTS} images to combine."
        )));
    }
    // Dimensions first, so an impossible sheet fails before any decoding.
    let mut dimensions = Vec::with_capacity(total);
    for input in &request.inputs {
        cancel.check()?;
        // Animated inputs are refused by the decoder itself.
        let info = codec::inspect(input, cancel)?;
        dimensions.push((info.width, info.height));
    }
    let sheet = combine_layout(&dimensions, options)?;
    let opaque = options.format == Format::Jpeg;
    let [r, g, b, a] = options.background;
    let background = Rgba([r, g, b, if opaque { 255 } else { a }]);
    let mut canvas = RgbaImage::from_pixel(sheet.width, sheet.height, background);
    let font = if options.labels {
        let mut font = FontRef::try_from_slice(FONT)
            .map_err(|_| Error::InvalidOptions("The bundled label font is unavailable.".into()))?;
        // The bundled font is variable and defaults to its lightest weight.
        font.set_variation(b"wght", 560.);
        Some(font)
    } else {
        None
    };
    let ink = match options.label_colour {
        Some([r, g, b, a]) => Rgba([r, g, b, a]),
        None => label_ink(background),
    };
    for (index, (input, cell)) in request.inputs.iter().zip(&sheet.cells).enumerate() {
        progress(CombineProgress {
            stage: "placing".into(),
            completed: index,
            total,
        });
        let source = codec::read_srgb(input, cancel)?;
        // The image read must be the one measured above.
        if source.image.dimensions() != dimensions[index] {
            return Err(Error::InputChanged);
        }
        let resized = if source.image.dimensions() == (cell.scaled_width, cell.scaled_height) {
            source.image.to_rgba8()
        } else {
            codec::resize(
                &source.image,
                cell.scaled_width,
                cell.scaled_height,
                None,
                cancel,
            )?
            .into_rgba8()
        };
        codec::unchanged(&source.path, &source.before)?;
        drop(source);
        place(&mut canvas, &resized, cell);
        drop(resized);
        if let Some(font) = &font {
            let name = input
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            draw_label(
                &mut canvas,
                font,
                &name,
                cell,
                sheet.font_px,
                sheet.label_height,
                ink,
            );
        }
    }
    progress(CombineProgress {
        stage: "writing".into(),
        completed: total,
        total,
    });
    cancel.check()?;
    let mut image = if opaque {
        DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(canvas).into_rgb8())
    } else {
        DynamicImage::ImageRgba8(canvas)
    };
    let bytes = codec::encode_interruptible(
        &mut image,
        options.format,
        options.quality,
        None,
        None,
        PngCompression::Balanced,
        cancel,
    )?;
    let first = request.inputs[0].canonicalize()?;
    let directory = match &request.output_dir {
        Some(dir) => dir.canonicalize()?,
        None => first
            .parent()
            .map(PathBuf::from)
            .ok_or_else(|| Error::InvalidInput("Choose a folder for the combined image.".into()))?,
    };
    if !directory.is_dir() {
        return Err(Error::InvalidInput(
            "Choose an existing output directory.".into(),
        ));
    }
    let stem = match &options.name {
        Some(name) => name.clone(),
        None => format!(
            "{}-combined",
            first
                .file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
        ),
    };
    let extension = match options.format {
        Format::Jpeg => "jpg",
        Format::Webp => "webp",
        _ => "png",
    };
    let output = output::commit(
        &bytes,
        &first,
        &directory,
        extension,
        Some(stem.as_ref()),
        cancel,
    )?;
    Ok(CombineCompleted {
        output,
        width: sheet.width,
        height: sheet.height,
        images: total as u32,
        bytes: bytes.len() as u64,
    })
}

/// Copy the resized image into its slot at its offset, clipped to the slot.
fn place(canvas: &mut RgbaImage, image: &RgbaImage, cell: &CombineCell) {
    let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
    let (ox, oy) = (i64::from(cell.offset_x), i64::from(cell.offset_y));
    let (cw, ch) = (i64::from(cell.width), i64::from(cell.height));
    for y in oy.max(0)..(oy + ih).min(ch) {
        for x in ox.max(0)..(ox + iw).min(cw) {
            let p = *image.get_pixel((x - ox) as u32, (y - oy) as u32);
            let target = canvas.get_pixel_mut(cell.x + x as u32, cell.y + y as u32);
            *target = over(p, *target);
        }
    }
}

/// Source-over blending in 8-bit sRGB, as a viewer composites over a background.
fn over(src: Rgba<u8>, dst: Rgba<u8>) -> Rgba<u8> {
    let sa = u32::from(src[3]);
    if sa == 255 {
        return src;
    }
    let da = u32::from(dst[3]) * (255 - sa) / 255;
    let out_a = sa + da;
    if out_a == 0 {
        return Rgba([0, 0, 0, 0]);
    }
    let mix = |s: u8, d: u8| ((u32::from(s) * sa + u32::from(d) * da) / out_a) as u8;
    Rgba([
        mix(src[0], dst[0]),
        mix(src[1], dst[1]),
        mix(src[2], dst[2]),
        out_a as u8,
    ])
}

/// Dark labels on light backgrounds, light labels on dark or clear ones.
fn label_ink(background: Rgba<u8>) -> Rgba<u8> {
    let luma = 0.2126 * f32::from(background[0])
        + 0.7152 * f32::from(background[1])
        + 0.0722 * f32::from(background[2]);
    if background[3] > 127 && luma > 140. {
        Rgba([32, 34, 40, 255])
    } else {
        Rgba([236, 238, 242, 255])
    }
}

/// A single centred line under the cell, shortened with an ellipsis to fit.
fn draw_label(
    canvas: &mut RgbaImage,
    font: &FontRef<'_>,
    text: &str,
    cell: &CombineCell,
    font_px: u32,
    label_height: u32,
    ink: Rgba<u8>,
) {
    let scaled = font.as_scaled(PxScale::from(font_px as f32));
    let advance = |s: &str| -> f32 { s.chars().map(|c| scaled.h_advance(font.glyph_id(c))).sum() };
    let room = cell.width as f32 - 4.;
    let mut line: String = text.chars().filter(|c| !c.is_control()).collect();
    if advance(&line) > room {
        while !line.is_empty() && advance(&format!("{line}…")) > room {
            line.pop();
        }
        line.push('…');
    }
    let mut x = cell.x as f32 + ((cell.width as f32 - advance(&line)) / 2.).max(0.);
    let baseline = (cell.y + cell.height) as f32
        + (label_height as f32 + scaled.ascent() + scaled.descent()) / 2.;
    for c in line.chars() {
        let id = font.glyph_id(c);
        let glyph = id.with_scale_and_position(scaled.scale(), point(x, baseline));
        x += scaled.h_advance(id);
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                let px = bounds.min.x as i64 + i64::from(gx);
                let py = bounds.min.y as i64 + i64::from(gy);
                if px < 0
                    || py < 0
                    || px >= i64::from(canvas.width())
                    || py >= i64::from(canvas.height())
                {
                    return;
                }
                let alpha = (coverage.clamp(0., 1.) * 255.).round() as u8;
                let pixel = canvas.get_pixel_mut(px as u32, py as u32);
                *pixel = over(Rgba([ink[0], ink[1], ink[2], alpha]), *pixel);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(dir: &std::path::Path, name: &str, w: u32, h: u32, colour: [u8; 3]) -> PathBuf {
        let path = dir.join(name);
        image::RgbImage::from_pixel(w, h, image::Rgb(colour))
            .save(&path)
            .unwrap();
        path
    }
    fn request(inputs: Vec<PathBuf>, options: CombineOptions) -> CombineRequest {
        CombineRequest {
            protocol: 1,
            operation: CombineOperation::CombineImages,
            inputs,
            options,
            output_dir: None,
        }
    }

    #[test]
    fn rows_share_a_height_and_grids_keep_square_cells() {
        let row = combine_layout(&[(400, 200), (100, 100)], &CombineOptions::default()).unwrap();
        // Auto height is the smaller input's: nothing is enlarged.
        assert_eq!(
            row.cells[0],
            CombineCell {
                x: 16,
                y: 16,
                width: 200,
                height: 100,
                scaled_width: 200,
                scaled_height: 100,
                offset_x: 0,
                offset_y: 0
            }
        );
        assert_eq!(row.cells[1].x, 16 + 200 + 16);
        assert_eq!((row.width, row.height), (16 + 200 + 16 + 100 + 16, 132));

        let column = combine_layout(
            &[(400, 200), (100, 100)],
            &CombineOptions {
                layout: CombineLayout::Column,
                size: 300,
                gap: 0,
                padding: 0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((column.width, column.height), (300, 150 + 300));

        let grid = CombineOptions {
            layout: CombineLayout::Grid,
            size: 100,
            gap: 10,
            padding: 0,
            ..Default::default()
        };
        let sheet = combine_layout(&[(400, 200); 5], &grid).unwrap();
        // Five images make a 3 × 2 grid.
        assert_eq!((sheet.width, sheet.height), (320, 210));
        assert_eq!(
            sheet.cells[4],
            CombineCell {
                x: 110,
                y: 110,
                width: 100,
                height: 100,
                scaled_width: 100,
                scaled_height: 50,
                offset_x: 0,
                offset_y: 25
            }
        );
        let cover = combine_layout(
            &[(400, 200); 2],
            &CombineOptions {
                fit: CombineFit::Cover,
                ..grid.clone()
            },
        )
        .unwrap();
        assert_eq!(
            (cover.cells[0].scaled_width, cover.cells[0].scaled_height),
            (200, 100)
        );
        let labelled = combine_layout(
            &[(400, 200); 2],
            &CombineOptions {
                labels: true,
                ..grid
            },
        )
        .unwrap();
        assert!(labelled.label_height >= 12);
    }

    #[test]
    fn impossible_sheets_are_refused_before_decoding() {
        assert!(combine_layout(&[(10, 10)], &CombineOptions::default()).is_err());
        let huge = CombineOptions {
            size: 16_000,
            ..Default::default()
        };
        assert!(combine_layout(&[(10, 10); 3], &huge).is_err());
        let gif = CombineOptions {
            format: Format::Gif,
            ..Default::default()
        };
        assert!(gif.validate().is_err());
    }

    #[test]
    fn combines_without_touching_originals_and_never_replaces_files() {
        let dir = tempfile::tempdir().unwrap();
        let red = write(dir.path(), "red.png", 40, 20, [220, 30, 30]);
        let blue = write(dir.path(), "blue.png", 20, 20, [30, 30, 220]);
        let before = (fs::read(&red).unwrap(), fs::read(&blue).unwrap());
        let options = CombineOptions {
            gap: 0,
            padding: 0,
            ..Default::default()
        };
        let done = combine_images(
            &request(vec![red.clone(), blue.clone()], options.clone()),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(done.output.file_name().unwrap(), "red-combined.png");
        assert_eq!((done.width, done.height), (60, 20));
        let out = image::open(&done.output).unwrap().to_rgba8();
        assert_eq!(out.get_pixel(5, 5).0, [220, 30, 30, 255]);
        assert_eq!(out.get_pixel(50, 5).0, [30, 30, 220, 255]);
        assert_eq!((fs::read(&red).unwrap(), fs::read(&blue).unwrap()), before);
        let again = combine_images(
            &request(vec![red, blue], options),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(again.output.file_name().unwrap(), "red-combined-1.png");
    }

    #[test]
    fn contact_sheets_draw_labels_and_jpeg_is_opaque() {
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "alpha.png", 64, 64, [255, 255, 255]);
        let b = write(dir.path(), "beta.png", 64, 64, [255, 255, 255]);
        let options = CombineOptions {
            layout: CombineLayout::Grid,
            labels: true,
            size: 160,
            background: [255, 255, 255, 0],
            format: Format::Jpeg,
            name: Some("sheet".into()),
            ..Default::default()
        };
        let done = combine_images(
            &request(vec![a, b], options),
            &Cancellation::default(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(done.output.file_name().unwrap(), "sheet.jpg");
        let out = image::open(&done.output).unwrap().to_rgb8();
        let sheet = combine_layout(
            &[(64, 64); 2],
            &CombineOptions {
                layout: CombineLayout::Grid,
                labels: true,
                size: 160,
                ..Default::default()
            },
        )
        .unwrap();
        let cell = sheet.cells[0];
        let dark = (cell.y + cell.height..cell.y + cell.height + sheet.label_height)
            .flat_map(|y| (cell.x..cell.x + cell.width).map(move |x| (x, y)))
            .filter(|&(x, y)| out.get_pixel(x, y).0[0] < 128)
            .count();
        assert!(dark > 20, "the label should be drawn ({dark} dark pixels)");
    }

    #[test]
    fn alignment_original_sizes_and_rows_shape_the_sheet() {
        let base = CombineOptions {
            gap: 0,
            padding: 0,
            ..Default::default()
        };
        // Original sizes keep pixels; a short image sits at the row's bottom.
        let row = combine_layout(
            &[(40, 40), (20, 10)],
            &CombineOptions {
                sizing: CombineSizing::Original,
                align: CombineAlign::End,
                ..base.clone()
            },
        )
        .unwrap();
        assert_eq!((row.width, row.height), (60, 40));
        assert_eq!(
            (row.cells[1].scaled_width, row.cells[1].scaled_height),
            (20, 10)
        );
        assert_eq!(row.cells[1].offset_y, 30);
        // Rows alone derive columns.
        let grid = combine_layout(
            &[(10, 10); 7],
            &CombineOptions {
                layout: CombineLayout::Grid,
                rows: 2,
                size: 64,
                ..base.clone()
            },
        )
        .unwrap();
        assert_eq!((grid.columns, grid.rows), (4, 2));
        // Cover trims toward the chosen edge.
        let cover = combine_layout(
            &[(200, 100); 2],
            &CombineOptions {
                layout: CombineLayout::Grid,
                fit: CombineFit::Cover,
                align: CombineAlign::Start,
                size: 100,
                ..base.clone()
            },
        )
        .unwrap();
        assert_eq!((cover.cells[0].offset_x, cover.cells[0].offset_y), (0, 0));
        let labelled = combine_layout(
            &[(100, 100); 2],
            &CombineOptions {
                labels: true,
                label_size: 30,
                ..base
            },
        )
        .unwrap();
        assert_eq!((labelled.font_px, labelled.label_height), (30, 54));
    }

    #[test]
    fn automatic_sizes_shrink_instead_of_refusing_large_selections() {
        // 600 large photos exceed the canvas at their natural size.
        let dims = vec![(4000, 3000); 600];
        let sheet = combine_layout(
            &dims,
            &CombineOptions {
                layout: CombineLayout::Grid,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(sheet.reduced);
        assert!(u64::from(sheet.width) * u64::from(sheet.height) <= MAX_PIXELS);
        assert!(sheet.size >= MIN_AUTO_SIZE);
        // An explicit size is honoured exactly or refused.
        assert!(
            combine_layout(
                &dims,
                &CombineOptions {
                    layout: CombineLayout::Grid,
                    size: 1000,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn placement_clips_to_the_cell_and_honours_offsets() {
        let mut canvas = RgbaImage::from_pixel(6, 4, Rgba([0, 0, 0, 255]));
        let image = RgbaImage::from_pixel(4, 4, Rgba([255, 0, 0, 255]));
        let cell = CombineCell {
            x: 1,
            y: 0,
            width: 2,
            height: 4,
            scaled_width: 4,
            scaled_height: 4,
            offset_x: -1,
            offset_y: 0,
        };
        place(&mut canvas, &image, &cell);
        assert_eq!(canvas.get_pixel(0, 0).0, [0, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(1, 0).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(2, 3).0, [255, 0, 0, 255]);
        assert_eq!(canvas.get_pixel(3, 0).0, [0, 0, 0, 255]);
    }
}
