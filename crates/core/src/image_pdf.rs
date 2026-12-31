//! Image documents share the normal image admission, colour and output transaction.
use crate::{Anchor, Cancellation, Error, codec, decode_bytes, max_input_bytes, output};
use flate2::{Compression, write::ZlibEncoder};
use image::{GenericImageView, ImageDecoder, ImageEncoder, metadata::Orientation};
use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::Metadata,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PdfPaper {
    A4,
    A3,
    A5,
    Letter,
    Legal,
    Image,
    Custom { width_mm: f32, height_mm: f32 },
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PdfOrientation {
    #[default]
    Auto,
    Portrait,
    Landscape,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PdfFit {
    #[default]
    Fit,
    Fill,
    Stretch,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImagePdfOptions {
    pub paper: PdfPaper,
    pub orientation: PdfOrientation,
    pub margin_mm: f32,
    pub fit: PdfFit,
    pub alignment: Anchor,
    pub background: [u8; 3],
    pub columns: u16,
    pub rows: u16,
    pub gap_mm: f32,
    pub dpi: u16,
    pub jpeg_quality: Option<u8>,
    pub page_numbers: bool,
    pub title: Option<String>,
    pub author: Option<String>,
    pub separate: bool,
}
impl Default for ImagePdfOptions {
    fn default() -> Self {
        Self {
            paper: PdfPaper::A4,
            orientation: PdfOrientation::Auto,
            margin_mm: 10.,
            fit: PdfFit::Fit,
            alignment: Anchor::Center,
            background: [255; 3],
            columns: 1,
            rows: 1,
            gap_mm: 5.,
            dpi: 96,
            jpeg_quality: None,
            page_numbers: false,
            title: None,
            author: None,
            separate: false,
        }
    }
}
impl ImagePdfOptions {
    pub fn validate(&self) -> Result<(), Error> {
        let good = |v: f32| v.is_finite() && (0. ..=5080.).contains(&v);
        if !good(self.margin_mm)
            || !good(self.gap_mm)
            || self.columns == 0
            || self.rows == 0
            || self.dpi == 0
            || self.jpeg_quality.is_some_and(|q| !(1..=100).contains(&q))
        {
            return Err(Error::InvalidOptions(
                "Use valid margins, spacing, a positive grid/DPI and JPEG quality from 1 to 100."
                    .into(),
            ));
        }
        if let PdfPaper::Custom {
            width_mm,
            height_mm,
        } = self.paper
            && (!good(width_mm) || !good(height_mm) || width_mm < 1. || height_mm < 1.)
        {
            return Err(Error::InvalidOptions(
                "Custom pages must be between 1 and 5080 mm on each side.".into(),
            ));
        }
        if (self.separate || matches!(self.paper, PdfPaper::Image))
            && (self.columns != 1 || self.rows != 1)
        {
            return Err(Error::InvalidOptions(
                "Original-size pages and individual PDFs use one image per page.".into(),
            ));
        }
        for value in [&self.title, &self.author].into_iter().flatten() {
            if value.len() > 4096 || value.chars().any(char::is_control) {
                return Err(Error::InvalidOptions(
                    "PDF title and author must be plain text up to 4096 UTF-8 bytes.".into(),
                ));
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PdfImageInput {
    pub input: PathBuf,
    #[serde(default)]
    pub rotate: u16,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImagePdfOperation {
    ImagesToPdf,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImagePdfRequest {
    pub protocol: u8,
    pub operation: ImagePdfOperation,
    pub inputs: Vec<PdfImageInput>,
    #[serde(default)]
    pub options: ImagePdfOptions,
    pub output_dir: Option<PathBuf>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagePdfCompleted {
    pub output: PathBuf,
    pub pages: u32,
    pub images: u32,
    pub bytes: u64,
    pub files: u32,
    pub directory: bool,
    /// Frames and pages that were left out, in sentences for the person.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfPlacement {
    pub input_index: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub clip: [f32; 4],
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfPageLayout {
    pub width: f32,
    pub height: f32,
    pub placements: Vec<PdfPlacement>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImagePdfProgress {
    pub stage: String,
    pub completed: usize,
    pub total: usize,
}
fn mm(v: f32) -> f32 {
    v * 72. / 25.4
}
fn pdf_error(e: impl std::fmt::Display) -> Error {
    Error::Pdf(e.to_string())
}
fn n(v: f32) -> Object {
    Object::Real(f64::from(v))
}

/// Geometry used by both the visual layout preview and the actual writer.
pub fn image_pdf_layout(
    dimensions: &[(u32, u32)],
    options: &ImagePdfOptions,
) -> Result<Vec<PdfPageLayout>, Error> {
    options.validate()?;
    if dimensions.is_empty() {
        return Err(Error::InvalidOptions("Choose at least one image.".into()));
    }
    let per_page = usize::from(options.rows) * usize::from(options.columns);
    let mut pages = Vec::new();
    for (page_index, images) in dimensions.chunks(per_page).enumerate() {
        if images.iter().any(|&(w, h)| w == 0 || h == 0) {
            return Err(Error::InvalidOptions(
                "Images must have positive dimensions.".into(),
            ));
        }
        let (mut w, mut h) = match options.paper {
            PdfPaper::A4 => (mm(210.), mm(297.)),
            PdfPaper::A3 => (mm(297.), mm(420.)),
            PdfPaper::A5 => (mm(148.), mm(210.)),
            PdfPaper::Letter => (612., 792.),
            PdfPaper::Legal => (612., 1008.),
            PdfPaper::Custom {
                width_mm,
                height_mm,
            } => (mm(width_mm), mm(height_mm)),
            PdfPaper::Image => (
                images[0].0 as f32 * 72. / options.dpi as f32 + 2. * mm(options.margin_mm),
                images[0].1 as f32 * 72. / options.dpi as f32 + 2. * mm(options.margin_mm),
            ),
        };
        let landscape = match options.orientation {
            PdfOrientation::Auto => images[0].0 > images[0].1,
            PdfOrientation::Portrait => false,
            PdfOrientation::Landscape => true,
        };
        if (landscape && w < h) || (!landscape && w > h) {
            std::mem::swap(&mut w, &mut h);
        }
        if !w.is_finite() || !h.is_finite() || w > 14400. || h > 14400. {
            return Err(Error::InvalidOptions(
                "PDF pages must fit within 200 inches; adjust page size or DPI.".into(),
            ));
        }
        let margin = mm(options.margin_mm);
        let gap = mm(options.gap_mm);
        let cell_w =
            (w - 2. * margin - gap * (options.columns - 1) as f32) / options.columns as f32;
        let cell_h = (h - 2. * margin - gap * (options.rows - 1) as f32) / options.rows as f32;
        if cell_w < 1. || cell_h < 1. || (options.page_numbers && margin < 12.) {
            return Err(Error::InvalidOptions("The margins/grid leave no room for images. Page numbers need a bottom margin of at least 4.24 mm.".into()));
        }
        let (ax, ay) = options.alignment.position();
        let placements = images
            .iter()
            .enumerate()
            .map(|(index, &(iw, ih))| {
                let scale = match options.fit {
                    PdfFit::Fit => (cell_w / iw as f32).min(cell_h / ih as f32),
                    PdfFit::Fill => (cell_w / iw as f32).max(cell_h / ih as f32),
                    PdfFit::Stretch => 1.,
                };
                let (width, height) = if options.fit == PdfFit::Stretch {
                    (cell_w, cell_h)
                } else {
                    (iw as f32 * scale, ih as f32 * scale)
                };
                let left = margin + (index % options.columns as usize) as f32 * (cell_w + gap);
                let bottom = h
                    - margin
                    - cell_h
                    - (index / options.columns as usize) as f32 * (cell_h + gap);
                PdfPlacement {
                    input_index: page_index * per_page + index,
                    x: left + (cell_w - width) * ax as f32 / 2.,
                    y: bottom + (cell_h - height) * (2 - ay) as f32 / 2.,
                    width,
                    height,
                    clip: [left, bottom, cell_w, cell_h],
                }
            })
            .collect();
        pages.push(PdfPageLayout {
            width: w,
            height: h,
            placements,
        });
    }
    Ok(pages)
}
struct Proof {
    id: lopdf::ObjectId,
    width: u32,
    height: u32,
    rgb: [u8; 32],
    alpha: Option<(lopdf::ObjectId, [u8; 32])>,
    jpeg: bool,
    encoded: [u8; 32],
    /// Clockwise degrees the page applies to the stored picture.
    turn: u16,
}
impl Proof {
    fn stored(&self) -> (u32, u32) {
        if self.turn.is_multiple_of(180) {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }
}

/// The picture data of an ordinary 8-bit colour JPEG, with its stored size and
/// nothing else: camera details, location and appended data are left out.
/// `None` for any other kind of file, which is decoded and re-stored instead.
fn plain_jpeg(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    if !bytes.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut out = vec![0xff, 0xd8];
    let mut size = None;
    let mut at = 2usize;
    loop {
        if *bytes.get(at)? != 0xff {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            0xff => {
                at += 1;
                continue;
            }
            0xd9 => {
                out.extend_from_slice(&[0xff, 0xd9]);
                let (width, height) = size?;
                return Some((out, width, height));
            }
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2)?,
            *bytes.get(at + 3)?,
        ]));
        let end = at.checked_add(2 + length).filter(|_| length >= 2)?;
        let segment = bytes.get(at..end)?;
        // Baseline, extended or progressive with three 8-bit channels.
        if matches!(marker, 0xc0..=0xc2) {
            let body = segment.get(4..10)?;
            if body[0] != 8 || body[5] != 3 {
                return None;
            }
            size = Some((
                u32::from(u16::from_be_bytes([body[3], body[4]])),
                u32::from(u16::from_be_bytes([body[1], body[2]])),
            ));
        } else if matches!(marker, 0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            return None;
        }
        // Application data and comments, except the JFIF and Adobe notes
        // that say how the colours are stored.
        if !matches!(marker, 0xe1..=0xed | 0xef | 0xfe) {
            out.extend_from_slice(segment);
        }
        at = end;
        if marker == 0xda {
            // Compressed data runs to the next real marker.
            let mut next = at;
            loop {
                let pair = bytes.get(next..next + 2)?;
                if pair[0] == 0xff && !matches!(pair[1], 0 | 0xff | 0xd0..=0xd7) {
                    break;
                }
                next += 1;
            }
            out.extend_from_slice(&bytes[at..next]);
            at = next;
        }
    }
}

/// A JPEG photo placed in the PDF as it is, which keeps every pixel and stays
/// about the size of the photo.
fn photo_object(
    doc: &mut Document,
    colour: lopdf::ObjectId,
    input: &PdfImageInput,
    cancel: &Cancellation,
) -> Result<Option<(Proof, FileGuard, usize)>, Error> {
    cancel.check()?;
    let path = input.input.canonicalize()?;
    let file = crate::open_regular(&path)?;
    let before = file.metadata()?;
    let mut head = [0u8; 2];
    if before.len() > max_input_bytes()
        || (&file).read_exact(&mut head).is_err()
        || head != [0xff, 0xd8]
    {
        return Ok(None);
    }
    let mut bytes = head.to_vec();
    file.take(max_input_bytes()).read_to_end(&mut bytes)?;
    let Some((data, w, h)) = plain_jpeg(&bytes) else {
        return Ok(None);
    };
    let mut decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&bytes))?;
    let turn = match decoder.orientation()? {
        Orientation::NoTransforms => 0,
        Orientation::Rotate90 => 90,
        Orientation::Rotate180 => 180,
        Orientation::Rotate270 => 270,
        _ => return Ok(None),
    };
    let turn = (turn + input.rotate) % 360;
    let space = match decoder.icc_profile()? {
        None => colour,
        Some(icc) if icc.get(16..20) == Some(b"RGB ") => doc.add_object(Stream::new(
            dictionary! {"N"=>3,"Alternate"=>"DeviceRGB"},
            icc,
        )),
        Some(_) => return Ok(None),
    };
    let size = data.len();
    let encoded = Sha256::digest(&data).into();
    let dict = dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>vec![Object::Name(b"ICCBased".to_vec()),space.into()],"BitsPerComponent"=>8,"Filter"=>"DCTDecode"};
    let mut stream = Stream::new(dict, data);
    stream.allows_compression = false;
    let id = doc.add_object(stream);
    codec::unchanged(&path, &before)?;
    let (width, height) = if turn.is_multiple_of(180) {
        (w, h)
    } else {
        (h, w)
    };
    Ok(Some((
        Proof {
            id,
            width,
            height,
            rgb: [0; 32],
            alpha: None,
            jpeg: true,
            encoded,
            turn,
        },
        FileGuard { path, before },
        size,
    )))
}
struct FileGuard {
    path: PathBuf,
    before: Metadata,
}
fn compress(bytes: &[u8], cancel: &Cancellation) -> Result<Vec<u8>, Error> {
    let mut bounded = codec::BoundedBytes::with_limit(max_input_bytes());
    {
        let mut z = ZlibEncoder::new(&mut bounded, Compression::default());
        for chunk in bytes.chunks(65536) {
            cancel.check()?;
            z.write_all(chunk)?;
        }
        z.finish()?;
    }
    Ok(bounded.into_inner())
}
fn image_object(
    doc: &mut Document,
    colour: lopdf::ObjectId,
    input: &PdfImageInput,
    options: &ImagePdfOptions,
    cancel: &Cancellation,
) -> Result<(Proof, FileGuard, usize), Error> {
    if options.jpeg_quality.is_none()
        && [0, 90, 180, 270].contains(&input.rotate)
        && let Some(photo) = photo_object(doc, colour, input, cancel)?
    {
        return Ok(photo);
    }
    let source = codec::read_srgb(&input.input, cancel)?;
    let img = match input.rotate {
        0 => source.image,
        90 => source.image.rotate90(),
        180 => source.image.rotate180(),
        270 => source.image.rotate270(),
        _ => {
            return Err(Error::InvalidOptions(
                "Image rotations must be 0, 90, 180 or 270 degrees.".into(),
            ));
        }
    };
    let (w, h) = img.dimensions();
    let mut rgba = img.into_rgba8().into_raw();
    let mut size = 0;
    let alpha = if rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 255) {
        // Compress alpha by rows without allocating another full-size raster.
        let mut bounded = codec::BoundedBytes::with_limit(max_input_bytes());
        let mut hash = Sha256::new();
        {
            let mut z = ZlibEncoder::new(&mut bounded, Compression::default());
            let mut row = vec![0u8; w as usize];
            for pixels in rgba.chunks(w as usize * 4) {
                cancel.check()?;
                for (a, p) in row.iter_mut().zip(pixels.as_chunks::<4>().0) {
                    *a = p[3];
                }
                hash.update(&row);
                z.write_all(&row)?;
            }
            z.finish()?;
        }
        let bytes = bounded.into_inner();
        size += bytes.len();
        let id=doc.add_object(Stream::new(dictionary!{"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>"DeviceGray","BitsPerComponent"=>8,"Filter"=>"FlateDecode"},bytes));
        Some((id, hash.finalize().into()))
    } else {
        None
    };
    for i in 0..(w as usize * h as usize) {
        if i % 65536 == 0 {
            cancel.check()?;
        }
        let rgb = [rgba[i * 4], rgba[i * 4 + 1], rgba[i * 4 + 2]];
        rgba[i * 3..i * 3 + 3].copy_from_slice(&rgb);
    }
    rgba.truncate(w as usize * h as usize * 3);
    let rgb = Sha256::digest(&rgba).into();
    let (bytes, filter) = if let Some(q) = options.jpeg_quality {
        let mut out = codec::BoundedBytes::with_limit(max_input_bytes());
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, q).write_image(
            &rgba,
            w,
            h,
            image::ExtendedColorType::Rgb8,
        )?;
        (out.into_inner(), "DCTDecode")
    } else {
        (compress(&rgba, cancel)?, "FlateDecode")
    };
    size += bytes.len();
    let encoded = Sha256::digest(&bytes).into();
    let mut dict = dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,"ColorSpace"=>vec![Object::Name(b"ICCBased".to_vec()),colour.into()],"BitsPerComponent"=>8,"Filter"=>filter};
    if let Some((id, _)) = alpha {
        dict.set("SMask", id);
    }
    let id = doc.add_object(Stream::new(dict, bytes));
    codec::unchanged(&source.path, &source.before)?;
    Ok((
        Proof {
            id,
            width: w,
            height: h,
            rgb,
            alpha,
            jpeg: options.jpeg_quality.is_some(),
            encoded,
            turn: 0,
        },
        FileGuard {
            path: source.path,
            before: source.before,
        },
        size,
    ))
}
pub(crate) fn text(s: &str) -> Object {
    let mut bytes = vec![0xfe, 0xff];
    for c in s.encode_utf16() {
        bytes.extend(c.to_be_bytes());
    }
    Object::String(bytes, lopdf::StringFormat::Hexadecimal)
}
struct BoundedFile<'a> {
    file: &'a mut std::fs::File,
    written: u64,
    cancel: &'a Cancellation,
}
impl Write for BoundedFile<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.cancel.check().map_err(std::io::Error::other)?;
        if self.written.saturating_add(b.len() as u64) > max_input_bytes() {
            return Err(std::io::Error::other(
                "The PDF exceeds the current document memory budget.",
            ));
        }
        let n = self.file.write(b)?;
        self.written += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// The matrix that draws a stored picture into its place, turned clockwise.
fn turned(turn: u16, p: &PdfPlacement) -> [f32; 6] {
    let (x, y, w, h) = (p.x, p.y, p.width, p.height);
    match turn {
        90 => [0., -h, w, 0., x, y + h],
        180 => [-w, 0., 0., -h, x + w, y + h],
        270 => [0., h, -w, 0., x + w, y],
        _ => [w, 0., 0., h, x, y],
    }
}

fn create_one(
    inputs: &[PdfImageInput],
    options: &ImagePdfOptions,
    directory: &Path,
    cancel: &Cancellation,
    progress: &dyn Fn(ImagePdfProgress),
) -> Result<ImagePdfCompleted, Error> {
    let total = inputs.len();
    let emit = |stage: &str, completed| {
        progress(ImagePdfProgress {
            stage: stage.into(),
            completed,
            total,
        })
    };
    let mut dimensions = Vec::new();
    let mut notices = Vec::new();
    for input in inputs {
        cancel.check()?;
        if ![0, 90, 180, 270].contains(&input.rotate) {
            return Err(Error::InvalidOptions(
                "Image rotations must be 0, 90, 180 or 270 degrees.".into(),
            ));
        }
        let info = crate::inspect(&input.input, cancel)?;
        notices.extend(info.left_out_of(&input.input));
        dimensions.push(if input.rotate % 180 == 0 {
            (info.width, info.height)
        } else {
            (info.height, info.width)
        });
    }
    let plan = image_pdf_layout(&dimensions, options)?;
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let srgb = moxcms::ColorProfile::new_srgb()
        .encode()
        .map_err(|_| Error::Colour)?;
    let colour = doc.add_object(Stream::new(
        dictionary! {"N"=>3,"Alternate"=>"DeviceRGB"},
        srgb,
    ));
    let mut proofs = Vec::new();
    let mut guards = Vec::new();
    let mut stream_bytes = 0usize;
    for (i, input) in inputs.iter().enumerate() {
        cancel.check()?;
        emit("reading", i);
        if stream_bytes as u64 + u64::from(dimensions[i].0) * u64::from(dimensions[i].1) * 8
            > decode_bytes()
        {
            return Err(Error::OverLimit(format!(
                "Picture {} doesn't fit in memory together with the ones before it. Make one PDF for each picture, or fewer pictures at a time, and join the PDFs with Merge PDF.",
                i + 1
            )));
        }
        let (proof, guard, bytes) = image_object(&mut doc, colour, input, options, cancel)?;
        stream_bytes = stream_bytes.checked_add(bytes).ok_or(Error::TooLarge)?;
        if stream_bytes as u64 > max_input_bytes() {
            return Err(Error::InvalidOptions("This PDF exceeds the current document memory budget. Use smaller images, JPEG compression or individual PDFs.".into()));
        }
        if (proof.width, proof.height) != dimensions[i] {
            return Err(Error::InputChanged);
        }
        proofs.push(proof);
        guards.push(guard);
        emit("encoding", i + 1);
    }
    let font =
        doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
    let mut kids = Vec::<Object>::new();
    let mut page_content_hashes = Vec::<[u8; 32]>::new();
    for (index, page) in plan.iter().enumerate() {
        cancel.check()?;
        let c = options.background.map(|v| v as f32 / 255.);
        let mut ops = vec![
            Operation::new("cs", vec![Object::Name(b"SRGB".to_vec())]),
            Operation::new("scn", c.map(n).to_vec()),
            Operation::new("re", vec![n(0.), n(0.), n(page.width), n(page.height)]),
            Operation::new("f", vec![]),
        ];
        let mut images = lopdf::Dictionary::new();
        for (i, p) in page.placements.iter().enumerate() {
            let name = format!("Im{i}");
            images.set(name.clone(), proofs[p.input_index].id);
            ops.extend([
                Operation::new("q", vec![]),
                Operation::new("re", p.clip.map(n).to_vec()),
                Operation::new("W", vec![]),
                Operation::new("n", vec![]),
                Operation::new("cm", turned(proofs[p.input_index].turn, p).map(n).to_vec()),
                Operation::new("Do", vec![Object::Name(name.into_bytes())]),
                Operation::new("Q", vec![]),
            ]);
        }
        if options.page_numbers {
            ops.extend([
                Operation::new("q", vec![]),
                Operation::new("rg", vec![n(0.), n(0.), n(0.)]),
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), n(10.)]),
                Operation::new(
                    "Td",
                    vec![
                        n((page.width - (index + 1).to_string().len() as f32 * 5.56) / 2.),
                        n(mm(options.margin_mm) / 2. - 3.),
                    ],
                ),
                Operation::new("Tj", vec![Object::string_literal(format!("{}", index + 1))]),
                Operation::new("ET", vec![]),
                Operation::new("Q", vec![]),
            ]);
        }
        let content = Content { operations: ops }.encode().map_err(pdf_error)?;
        page_content_hashes.push(Sha256::digest(&content).into());
        let content_id = doc.add_object(Stream::new(dictionary! {}, content));
        let id=doc.add_object(dictionary!{"Type"=>"Page","Parent"=>pages_id,"MediaBox"=>vec![n(0.),n(0.),n(page.width),n(page.height)],"Contents"=>content_id,"Group"=>dictionary!{"S"=>"Transparency","CS"=>vec![Object::Name(b"ICCBased".to_vec()),colour.into()],"I"=>true},"Resources"=>dictionary!{"XObject"=>images,"ColorSpace"=>dictionary!{"SRGB"=>vec![Object::Name(b"ICCBased".to_vec()),colour.into()]},"Font"=>dictionary!{"F1"=>font}}});
        kids.push(id.into());
    }
    doc.objects.insert(
        pages_id,
        dictionary! {"Type"=>"Pages","Kids"=>kids,"Count"=>plan.len() as i64}.into(),
    );
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>pages_id});
    doc.trailer.set("Root", catalog);
    if options.title.is_some() || options.author.is_some() {
        let mut info = lopdf::Dictionary::new();
        if let Some(t) = &options.title {
            info.set("Title", text(t));
        }
        if let Some(a) = &options.author {
            info.set("Author", text(a));
        }
        let id = doc.add_object(info);
        doc.trailer.set("Info", id);
    }
    emit("validating", total);
    let mut stage = tempfile::Builder::new()
        .prefix(".filewirl-")
        .suffix(".pdf.part")
        .tempfile_in(directory)?;
    {
        let mut out = BoundedFile {
            file: stage.as_file_mut(),
            written: 0,
            cancel,
        };
        doc.save_to(&mut out).map_err(|e| {
            if cancel.check().is_err() {
                Error::Cancelled
            } else {
                pdf_error(e)
            }
        })?;
        out.flush()?;
    }
    drop(doc);
    stage.as_file_mut().sync_all()?;
    let bytes = stage.as_file().metadata()?.len();
    stage.as_file_mut().seek(SeekFrom::Start(0))?;
    let parsed =
        Document::load_from(stage.as_file_mut().take(max_input_bytes() + 1)).map_err(pdf_error)?;
    validate(&parsed, &plan, &proofs, &page_content_hashes, cancel)?;
    drop(parsed);
    for guard in guards {
        codec::unchanged(&guard.path, &guard.before)?;
    }
    cancel.check()?;
    emit("committing", total);
    let output = output::commit_staged(
        stage,
        &inputs[0].input,
        directory,
        "pdf",
        None,
        output::Audience::of(inputs.iter().map(|i| &i.input)),
        cancel,
    )?;
    Ok(ImagePdfCompleted {
        output,
        pages: plan.len() as u32,
        images: total as u32,
        bytes,
        files: 1,
        directory: false,
        notices,
    })
}
fn validate(
    doc: &Document,
    plan: &[PdfPageLayout],
    proofs: &[Proof],
    content_hashes: &[[u8; 32]],
    cancel: &Cancellation,
) -> Result<(), Error> {
    let pages = doc.get_pages();
    if pages.len() != plan.len() || doc.is_encrypted() {
        return Err(Error::InvalidOutput);
    }
    for (page_index, ((_, id), expected)) in pages.iter().zip(plan).enumerate() {
        cancel.check()?;
        let page = doc.get_dictionary(*id).map_err(pdf_error)?;
        let bbox = page
            .get(b"MediaBox")
            .and_then(Object::as_array)
            .map_err(pdf_error)?;
        if bbox.len() != 4
            || bbox[2].as_f32().map_err(pdf_error)? != expected.width
            || bbox[3].as_f32().map_err(pdf_error)? != expected.height
        {
            return Err(Error::InvalidOutput);
        }
        let resources = page
            .get(b"Resources")
            .and_then(Object::as_dict)
            .map_err(pdf_error)?;
        let images = resources
            .get(b"XObject")
            .and_then(Object::as_dict)
            .map_err(pdf_error)?;
        for (i, p) in expected.placements.iter().enumerate() {
            if images
                .get(format!("Im{i}").as_bytes())
                .and_then(Object::as_reference)
                .map_err(pdf_error)?
                != proofs[p.input_index].id
            {
                return Err(Error::InvalidOutput);
            }
        }
        let content_id = page
            .get(b"Contents")
            .and_then(Object::as_reference)
            .map_err(pdf_error)?;
        let content = doc
            .get_object(content_id)
            .and_then(Object::as_stream)
            .map_err(pdf_error)?
            .get_plain_content_with_limit(max_input_bytes() as usize)
            .map_err(pdf_error)?;
        if <[u8; 32]>::from(Sha256::digest(&content)) != content_hashes[page_index] {
            return Err(Error::InvalidOutput);
        }
        let content = Content::decode(&content).map_err(pdf_error)?;
        if content
            .operations
            .iter()
            .filter(|op| op.operator == "Do")
            .count()
            != expected.placements.len()
        {
            return Err(Error::InvalidOutput);
        }
    }
    for proof in proofs {
        cancel.check()?;
        let stream = doc
            .get_object(proof.id)
            .and_then(Object::as_stream)
            .map_err(pdf_error)?;
        if <[u8; 32]>::from(Sha256::digest(&stream.content)) != proof.encoded {
            return Err(Error::InvalidOutput);
        }
        if stream
            .dict
            .get(b"Width")
            .and_then(Object::as_i64)
            .map_err(pdf_error)?
            != i64::from(proof.stored().0)
            || stream
                .dict
                .get(b"Height")
                .and_then(Object::as_i64)
                .map_err(pdf_error)?
                != i64::from(proof.stored().1)
        {
            return Err(Error::InvalidOutput);
        }
        if proof.jpeg {
            let raster = codec::read_back(&stream.content)?;
            if raster.dimensions() != proof.stored() {
                return Err(Error::InvalidOutput);
            }
        } else {
            let decoded = stream
                .decompressed_content_with_limit(proof.width as usize * proof.height as usize * 3)
                .map_err(pdf_error)?;
            if <[u8; 32]>::from(Sha256::digest(decoded)) != proof.rgb {
                return Err(Error::InvalidOutput);
            }
        }
        if let Some((id, hash)) = proof.alpha {
            let bytes = doc
                .get_object(id)
                .and_then(Object::as_stream)
                .map_err(pdf_error)?
                .decompressed_content_with_limit(proof.width as usize * proof.height as usize)
                .map_err(pdf_error)?;
            if <[u8; 32]>::from(Sha256::digest(bytes)) != hash {
                return Err(Error::InvalidOutput);
            }
        }
    }
    Ok(())
}
pub fn images_to_pdf(
    request: &ImagePdfRequest,
    cancel: &Cancellation,
    progress: &dyn Fn(ImagePdfProgress),
) -> Result<ImagePdfCompleted, Error> {
    if request.protocol != 1 {
        return Err(Error::InvalidOptions(
            "Unsupported operation protocol.".into(),
        ));
    }
    request.options.validate()?;
    if request.inputs.is_empty() {
        return Err(Error::InvalidOptions("Choose at least one image.".into()));
    }
    let first = request.inputs[0].input.canonicalize()?;
    let directory = request
        .output_dir
        .as_deref()
        .unwrap_or(
            first
                .parent()
                .ok_or_else(|| Error::InvalidInput("The source has no parent folder.".into()))?,
        )
        .canonicalize()?;
    if !directory.is_dir() {
        return Err(Error::InvalidInput(
            "Choose an existing output directory.".into(),
        ));
    }
    if !request.options.separate {
        return create_one(
            &request.inputs,
            &request.options,
            &directory,
            cancel,
            progress,
        );
    }
    let stage = tempfile::Builder::new()
        .prefix(".filewirl-pdfs-")
        .tempdir_in(&directory)?;
    let total = request.inputs.len();
    let mut bytes = 0;
    let mut notices = Vec::new();
    let mut guards = Vec::new();
    let mut options = request.options.clone();
    options.separate = false;
    for (index, input) in request.inputs.iter().enumerate() {
        cancel.check()?;
        let canonical = input.input.canonicalize()?;
        guards.push(FileGuard {
            before: std::fs::metadata(&canonical)?,
            path: canonical,
        });
        let result = create_one(
            std::slice::from_ref(input),
            &options,
            stage.path(),
            cancel,
            &|event| {
                progress(ImagePdfProgress {
                    stage: event.stage,
                    completed: index,
                    total,
                })
            },
        )?;
        bytes += result.bytes;
        notices.extend(result.notices);
        progress(ImagePdfProgress {
            stage: "encoding".into(),
            completed: index + 1,
            total,
        });
    }
    for guard in guards {
        codec::unchanged(&guard.path, &guard.before)?;
    }
    let mut stem = first
        .file_stem()
        .ok_or(Error::InvalidOutput)?
        .to_os_string();
    stem.push("-pdfs");
    let output = output::commit_directory(
        stage,
        &directory,
        &stem,
        output::Audience::of(request.inputs.iter().map(|i| &i.input)),
        cancel,
    )?;
    Ok(ImagePdfCompleted {
        output,
        pages: total as u32,
        images: total as u32,
        bytes,
        files: total as u32,
        directory: true,
        notices,
    })
}
