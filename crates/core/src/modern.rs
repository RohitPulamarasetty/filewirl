//! Still-image decoders for AVIF, JPEG XL and JPEG 2000, all pure Rust so they
//! behave the same on Windows, Linux and macOS.
//!
//! Each format is exposed as an `ImageDecoder` whose dimensions, alpha and
//! colour profile are known from headers alone. Pixels are decoded only when
//! read, after the shared size limits have accepted the header, and arrive as
//! 8-bit RGB or RGBA with orientation already applied. Higher bit depths are
//! rounded to 8 bits, except for HDR, which keeps them until it is fitted to a
//! standard screen.
use crate::colour::{SourceColour, inks_to_screen};
use crate::{Error, MAX_DIMENSION, decode_bytes, max_pixels};
use image::{
    ColorType, DynamicImage, ImageDecoder, ImageResult, RgbImage, RgbaImage, metadata::Orientation,
};

type Decode<'a> = Box<dyn FnOnce() -> Result<DynamicImage, Error> + 'a>;

/// A header-described image whose pixels are decoded on demand.
pub(crate) struct LazyDecoder<'a> {
    width: u32,
    height: u32,
    alpha: bool,
    icc: Option<Vec<u8>>,
    /// 16 bits per colour are handed over instead of 8.
    deep: bool,
    /// The turn still to be applied; most formats here arrive upright.
    turn: Orientation,
    decode: Decode<'a>,
}
impl<'a> LazyDecoder<'a> {
    /// An opaque 8-bit picture already in screen colours.
    pub(crate) fn new(
        width: u32,
        height: u32,
        turn: Orientation,
        decode: impl FnOnce() -> Result<DynamicImage, Error> + 'a,
    ) -> Self {
        Self {
            width,
            height,
            alpha: false,
            icc: None,
            deep: false,
            turn,
            decode: Box::new(decode),
        }
    }
    pub(crate) fn maybe_clear(
        width: u32,
        height: u32,
        turn: Orientation,
        alpha: bool,
        decode: impl FnOnce() -> Result<DynamicImage, Error> + 'a,
    ) -> Self {
        Self {
            alpha,
            ..Self::new(width, height, turn, decode)
        }
    }
    /// An upright 8-bit picture in screen colours that may be see-through.
    pub(crate) fn with_alpha(
        width: u32,
        height: u32,
        decode: impl FnOnce() -> Result<DynamicImage, Error> + 'a,
    ) -> Self {
        Self {
            alpha: true,
            ..Self::new(width, height, Orientation::NoTransforms, decode)
        }
    }
}
impl ImageDecoder for LazyDecoder<'_> {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn color_type(&self) -> ColorType {
        match (self.alpha, self.deep) {
            (true, false) => ColorType::Rgba8,
            (false, false) => ColorType::Rgb8,
            (true, true) => ColorType::Rgba16,
            (false, true) => ColorType::Rgb16,
        }
    }
    fn orientation(&mut self) -> ImageResult<Orientation> {
        Ok(self.turn)
    }
    fn icc_profile(&mut self) -> ImageResult<Option<Vec<u8>>> {
        Ok(self.icc.clone())
    }
    fn read_image(self, buf: &mut [u8]) -> ImageResult<()> {
        let (width, height, alpha) = (self.width, self.height, self.alpha);
        let image = contained(self.decode).map_err(|e| match e {
            // A missing system codec is not a damaged picture: keep its explanation.
            Error::CodecUnavailable(message) => image::ImageError::Unsupported(
                image::error::UnsupportedError::from_format_and_kind(
                    image::error::ImageFormatHint::Unknown,
                    image::error::UnsupportedErrorKind::GenericFeature(message),
                ),
            ),
            other => codec_error(other.to_string()),
        })?;
        if (image.width(), image.height()) != (width, height) {
            return Err(codec_error("The decoded size differs from the header."));
        }
        if self.deep {
            let samples = if alpha {
                image.into_rgba16().into_raw()
            } else {
                image.into_rgb16().into_raw()
            };
            if samples.len() * 2 != buf.len() {
                return Err(codec_error("Unexpected decoded buffer size."));
            }
            for (sample, out) in samples.iter().zip(buf.as_chunks_mut::<2>().0) {
                *out = sample.to_ne_bytes();
            }
            return Ok(());
        }
        let bytes = if alpha {
            image.into_rgba8().into_raw()
        } else {
            image.into_rgb8().into_raw()
        };
        if bytes.len() != buf.len() {
            return Err(codec_error("Unexpected decoded buffer size."));
        }
        buf.copy_from_slice(&bytes);
        Ok(())
    }
    fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> ImageResult<()> {
        (*self).read_image(buf)
    }
}
fn codec_error(message: impl Into<String>) -> image::ImageError {
    image::ImageError::Decoding(image::error::DecodingError::new(
        image::error::ImageFormatHint::Unknown,
        message.into(),
    ))
}
/// Runs third-party parsing or decoding so that an internal assertion on a
/// malformed file becomes an error instead of ending the process.
pub(crate) fn contained<T>(work: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| {
        Err(invalid(
            "The image is damaged or uses an unsupported structure.",
        ))
    })
}
fn invalid(message: &str) -> Error {
    Error::InvalidInput(message.into())
}
/// Applies the admission limits to a size reported by a platform codec.
#[cfg(not(target_os = "macos"))]
pub(crate) fn admit_size(width: u32, height: u32) -> Result<(), Error> {
    admit(width, height)
}
fn admit(width: u32, height: u32) -> Result<(), Error> {
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > max_pixels()
    {
        return Err(Error::picture_size(width, height));
    }
    Ok(())
}
/// Round a sample of `bits` precision to 8 bits.
fn eight(value: u16, bits: u32) -> u8 {
    let max = (1u32 << bits) - 1;
    ((u32::from(value).min(max) * 255 + max / 2) / max) as u8
}

// ISOBMFF item properties (AVIF and HEIF) --------------------------------------

/// Colour, orientation and size properties of the primary item.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ItemProperties {
    pub width: u32,
    pub height: u32,
    pub icc: Option<Vec<u8>>,
    /// CICP colour primaries, transfer characteristics, matrix coefficients.
    pub nclx: Option<(u16, u16, u16)>,
    /// Transformations in the order they apply.
    pub transforms: Vec<Transform>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Transform {
    /// Clean aperture (`clap`): the visible rectangle of the coded image,
    /// as left, top, width and height.
    Crop(u32, u32, u32, u32),
    /// Anti-clockwise quarter turns.
    Rotate(u8),
    /// 0 mirrors about the vertical axis (left-right); 1 about the horizontal.
    Mirror(u8),
}
struct Boxes<'a>(&'a [u8]);
impl<'a> Iterator for Boxes<'a> {
    type Item = Result<([u8; 4], &'a [u8]), Error>;
    fn next(&mut self) -> Option<Self::Item> {
        let data = self.0;
        if data.is_empty() {
            return None;
        }
        let parsed = (|| {
            if data.len() < 8 {
                return Err(invalid("Truncated image container."));
            }
            let size32 = u32::from_be_bytes(data[0..4].try_into().unwrap()) as u64;
            let kind: [u8; 4] = data[4..8].try_into().unwrap();
            let (header, size) = match size32 {
                0 => (8, data.len() as u64),
                1 => {
                    if data.len() < 16 {
                        return Err(invalid("Truncated image container."));
                    }
                    (16, u64::from_be_bytes(data[8..16].try_into().unwrap()))
                }
                n => (8, n),
            };
            if size < header || size > data.len() as u64 {
                return Err(invalid("Malformed image container."));
            }
            let size = size as usize;
            let body = &data[header as usize..size];
            Ok((kind, body, size))
        })();
        Some(match parsed {
            Ok((kind, body, size)) => {
                self.0 = &data[size..];
                Ok((kind, body))
            }
            Err(e) => {
                self.0 = &[];
                Err(e)
            }
        })
    }
}
fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Result<Option<&'a [u8]>, Error> {
    for item in Boxes(data) {
        let (k, body) = item?;
        if &k == kind {
            return Ok(Some(body));
        }
    }
    Ok(None)
}
fn be16(data: &[u8], at: usize) -> Result<u16, Error> {
    data.get(at..at + 2)
        .map(|b| u16::from_be_bytes(b.try_into().unwrap()))
        .ok_or_else(|| invalid("Truncated image property."))
}
/// The clean aperture rectangle of a `width`×`height` coded image. HEIF
/// gives its size and the offset of its centre from the image centre as
/// fractions; sizes must be whole pixels, and a half-pixel edge rounds down.
fn clean_aperture(body: &[u8], width: u32, height: u32) -> Result<Transform, Error> {
    let field = |i: usize| be32(body, i * 4);
    let fraction = |n: i64, d: u32| -> Result<(i64, i64), Error> {
        if d == 0 {
            return Err(invalid("The image has a malformed clean aperture."));
        }
        Ok((n, i64::from(d)))
    };
    let edge = |coded: u32, size: (i64, i64), offset: (i64, i64)| -> Result<(u32, u32), Error> {
        if size.0 % size.1 != 0 {
            return Err(Error::Unsupported);
        }
        let size = size.0 / size.1;
        // left = offset + (coded − size) / 2, kept as a fraction over 2·d.
        let numerator = 2 * offset.0 + (i64::from(coded) - size) * offset.1;
        let left = numerator.div_euclid(2 * offset.1);
        if size <= 0 || left < 0 || left + size > i64::from(coded) {
            return Err(invalid("The image's clean aperture lies outside it."));
        }
        Ok((left as u32, size as u32))
    };
    let (left, w) = edge(
        width,
        fraction(i64::from(field(0)?), field(1)?)?,
        fraction(i64::from(field(4)? as i32), field(5)?)?,
    )?;
    let (top, h) = edge(
        height,
        fraction(i64::from(field(2)?), field(3)?)?,
        fraction(i64::from(field(6)? as i32), field(7)?)?,
    )?;
    Ok(Transform::Crop(left, top, w, h))
}
fn be32(data: &[u8], at: usize) -> Result<u32, Error> {
    data.get(at..at + 4)
        .map(|b| u32::from_be_bytes(b.try_into().unwrap()))
        .ok_or_else(|| invalid("Truncated image property."))
}

/// A property box's type and body.
type Property<'a> = ([u8; 4], &'a [u8]);
fn primary_item(meta: &[u8]) -> Result<u32, Error> {
    let pitm = child(meta, b"pitm")?.ok_or_else(|| invalid("The image has no primary item."))?;
    match pitm.first() {
        Some(0) => Ok(u32::from(be16(pitm, 4)?)),
        Some(_) => be32(pitm, 4),
        None => Err(invalid("Truncated primary item.")),
    }
}

/// The properties an item is associated with, in the order listed.
fn associated(meta: &[u8], item: u32) -> Result<Vec<Property<'_>>, Error> {
    let iprp = child(meta, b"iprp")?.ok_or_else(|| invalid("The image has no properties."))?;
    let ipco = child(iprp, b"ipco")?.ok_or_else(|| invalid("The image has no properties."))?;
    let properties: Vec<([u8; 4], &[u8])> = Boxes(ipco).collect::<Result<_, _>>()?;
    let mut found = Vec::new();
    for entry in Boxes(iprp) {
        let (kind, body) = entry?;
        if &kind != b"ipma" {
            continue;
        }
        let version = *body
            .first()
            .ok_or_else(|| invalid("Truncated property map."))?;
        let wide = body.get(3).is_some_and(|flags| flags & 1 == 1);
        let count = be32(body, 4)?;
        let mut at = 8;
        for _ in 0..count {
            let id = if version < 1 {
                let v = u32::from(be16(body, at)?);
                at += 2;
                v
            } else {
                let v = be32(body, at)?;
                at += 4;
                v
            };
            let n = *body
                .get(at)
                .ok_or_else(|| invalid("Truncated property map."))?;
            at += 1;
            for _ in 0..n {
                let index = if wide {
                    let v = be16(body, at)? & 0x7fff;
                    at += 2;
                    v
                } else {
                    let v = u16::from(
                        *body
                            .get(at)
                            .ok_or_else(|| invalid("Truncated property map."))?
                            & 0x7f,
                    );
                    at += 1;
                    v
                };
                if id == item && index > 0 {
                    found.push(
                        *properties
                            .get(usize::from(index) - 1)
                            .ok_or_else(|| invalid("The image refers to a missing property."))?,
                    );
                }
            }
        }
    }
    Ok(found)
}

/// Read the primary item's properties from an AVIF or HEIF file.
pub(crate) fn item_properties(file: &[u8]) -> Result<ItemProperties, Error> {
    let meta = child(file, b"meta")?.ok_or_else(|| invalid("The image has no metadata box."))?;
    let meta = meta
        .get(4..)
        .ok_or_else(|| invalid("Truncated metadata box."))?;
    let primary = primary_item(meta)?;
    let mut result = ItemProperties::default();
    let mut aperture = None;
    for (kind, body) in associated(meta, primary)? {
        match &kind {
            b"ispe" => {
                result.width = be32(body, 4)?;
                result.height = be32(body, 8)?;
            }
            b"colr" => match body.get(0..4) {
                Some(b"prof") | Some(b"rICC") => result.icc = Some(body[4..].to_vec()),
                Some(b"nclx") => {
                    result.nclx = Some((be16(body, 4)?, be16(body, 6)?, be16(body, 8)?));
                }
                _ => {}
            },
            // Read once the size is known; HEIF lists `clap` before `irot` and `imir`.
            b"clap" if result.transforms.is_empty() => aperture = Some(body),
            b"clap" => return Err(Error::Unsupported),
            b"irot" => result
                .transforms
                .push(Transform::Rotate(body.first().copied().unwrap_or(0) & 3)),
            b"imir" => result
                .transforms
                .push(Transform::Mirror(body.first().copied().unwrap_or(0) & 1)),
            _ => {}
        }
    }
    if result.width == 0 || result.height == 0 {
        return Err(invalid("The image does not state its size."));
    }
    if let Some(body) = aperture {
        let crop = clean_aperture(body, result.width, result.height)?;
        if crop != Transform::Crop(0, 0, result.width, result.height) {
            result.transforms.insert(0, crop);
        }
    }
    Ok(result)
}
impl ItemProperties {
    fn swaps(&self) -> bool {
        self.transforms
            .iter()
            .filter(|t| matches!(t, Transform::Rotate(1 | 3)))
            .count()
            % 2
            == 1
    }
    /// The size after the clean aperture, before rotation.
    pub(crate) fn clean_size(&self) -> (u32, u32) {
        match self.transforms.first() {
            Some(Transform::Crop(_, _, w, h)) => (*w, *h),
            _ => (self.width, self.height),
        }
    }
    /// The displayed size, after the clean aperture and rotation.
    pub(crate) fn display_size(&self) -> (u32, u32) {
        let (w, h) = self.clean_size();
        if self.swaps() { (h, w) } else { (w, h) }
    }
    /// Applies the item's transformations to pixels at the coded size, or
    /// at the clean size when the decoder has already cropped them.
    pub(crate) fn apply(&self, mut image: DynamicImage) -> DynamicImage {
        for t in &self.transforms {
            image = match t {
                Transform::Crop(x, y, w, h) => {
                    if (image.width(), image.height()) == (self.width, self.height) {
                        image.crop_imm(*x, *y, *w, *h)
                    } else {
                        image
                    }
                }
                Transform::Rotate(1) => image.rotate270(),
                Transform::Rotate(2) => image.rotate180(),
                Transform::Rotate(3) => image.rotate90(),
                Transform::Mirror(0) => image.fliph(),
                Transform::Mirror(_) => image.flipv(),
                Transform::Rotate(_) => image,
            };
        }
        image
    }
    /// What the item's samples mean. An embedded profile comes before numbers.
    pub(crate) fn colour(&self) -> SourceColour {
        match (&self.icc, self.nclx) {
            (Some(icc), _) => SourceColour::from_icc(Some(icc.clone())),
            (None, Some((primaries, transfer, _))) => SourceColour::from_cicp(
                u8::try_from(primaries).unwrap_or(2),
                u8::try_from(transfer).unwrap_or(2),
            ),
            (None, None) => SourceColour::Screen,
        }
    }
}

// AVIF -------------------------------------------------------------------------------

pub(crate) fn avif(bytes: &[u8]) -> Result<LazyDecoder<'_>, Error> {
    let properties = item_properties(bytes)?;
    admit(properties.width, properties.height)?;
    items_within(bytes)?;
    let colour = properties.colour();
    let deep = matches!(colour, SourceColour::Hdr { .. });
    let icc = colour.icc().map(<[u8]>::to_vec);
    if let Some(tiles) = grid(bytes)? {
        let (width, height) = properties.display_size();
        return Ok(LazyDecoder {
            width,
            height,
            alpha: tiles.alpha.is_some(),
            icc,
            deep,
            turn: Orientation::NoTransforms,
            decode: Box::new(move || Ok(properties.apply(tiles.assemble(&properties)?))),
        });
    }
    // Apple encoders label the alpha plane with the HEVC auxiliary URN,
    // which AV1 readers ignore; relabel it rather than drop transparency.
    let relabelled = standard_alpha(bytes)?;
    let apple_alpha = relabelled.is_some();
    let data: std::borrow::Cow<'_, [u8]> = match relabelled {
        Some(owned) => std::borrow::Cow::Owned(owned),
        None => std::borrow::Cow::Borrowed(bytes),
    };
    let parsed = avif_parse::read_avif(&mut &data[..])
        .map_err(|_| invalid("The AVIF image could not be read."))?;
    // The coded frame must also fit before any decoder allocation.
    let coded = parsed
        .primary_item_metadata()
        .map_err(|_| invalid("The AVIF image stream could not be read."))?;
    admit(coded.max_frame_width.get(), coded.max_frame_height.get())?;
    let alpha = parsed.alpha_item.is_some();
    if apple_alpha && !alpha {
        return Err(invalid("The AVIF image's transparency could not be read."));
    }
    drop(parsed);
    let (width, height) = properties.display_size();
    Ok(LazyDecoder {
        width,
        height,
        alpha,
        icc,
        deep,
        turn: Orientation::NoTransforms,
        decode: Box::new(move || {
            let image = av1_pixels(&data)?;
            if (image.width(), image.height()) != (properties.width, properties.height) {
                return Err(invalid("The AVIF image size differs from its header."));
            }
            Ok(properties.apply(image))
        }),
    })
}

/// Decodes a single-image AVIF to 8-bit RGB or RGBA, in a child process when
/// the running program offers one.
fn av1_pixels(data: &[u8]) -> Result<DynamicImage, Error> {
    crate::isolate::av1(data).unwrap_or_else(|| av1_in_process(data))
}

pub(crate) fn av1_in_process(data: &[u8]) -> Result<DynamicImage, Error> {
    let failed = || invalid("The AVIF image could not be decoded.");
    let decoder = avif_decode::Decoder::from_avif(data).map_err(|_| failed())?;
    let image = match decoder.to_image().map_err(|_| failed())? {
        avif_decode::Image::Rgb8(i) => {
            let (w, h) = (i.width() as u32, i.height() as u32);
            let raw = i.pixels().flat_map(|p| [p.r, p.g, p.b]).collect();
            DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, raw).ok_or(Error::InvalidOutput)?)
        }
        avif_decode::Image::Rgba8(i) => {
            let (w, h) = (i.width() as u32, i.height() as u32);
            let raw = i.pixels().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
            DynamicImage::ImageRgba8(RgbaImage::from_raw(w, h, raw).ok_or(Error::InvalidOutput)?)
        }
        avif_decode::Image::Rgb16(i) => {
            let (w, h) = (i.width() as u32, i.height() as u32);
            let raw = i.pixels().flat_map(|p| [p.r, p.g, p.b]).collect();
            DynamicImage::ImageRgb16(
                image::ImageBuffer::from_raw(w, h, raw).ok_or(Error::InvalidOutput)?,
            )
        }
        avif_decode::Image::Rgba16(i) => {
            let (w, h) = (i.width() as u32, i.height() as u32);
            let raw = i.pixels().flat_map(|p| [p.r, p.g, p.b, p.a]).collect();
            DynamicImage::ImageRgba16(
                image::ImageBuffer::from_raw(w, h, raw).ok_or(Error::InvalidOutput)?,
            )
        }
        avif_decode::Image::Gray8(i) => {
            let (w, h) = (i.width() as u32, i.height() as u32);
            let raw = i
                .pixels()
                .flat_map(|p| {
                    let v = p.value();
                    [v, v, v]
                })
                .collect();
            DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, raw).ok_or(Error::InvalidOutput)?)
        }
        avif_decode::Image::Gray16(i) => {
            let (w, h) = (i.width() as u32, i.height() as u32);
            let raw = i
                .pixels()
                .flat_map(|p| {
                    let v = eight(p.value(), 16);
                    [v, v, v]
                })
                .collect();
            DynamicImage::ImageRgb8(RgbImage::from_raw(w, h, raw).ok_or(Error::InvalidOutput)?)
        }
    };
    Ok(image)
}

// Tiled AVIF -------------------------------------------------------------------------

/// A picture stored as a grid of separately coded tiles, as Apple devices
/// store large AVIF images. Each tile is its AV1 stream.
struct Grid {
    columns: u32,
    colour: Vec<Vec<u8>>,
    alpha: Option<Vec<Vec<u8>>>,
}
impl Grid {
    fn assemble(&self, properties: &ItemProperties) -> Result<DynamicImage, Error> {
        let (width, height) = (properties.width, properties.height);
        let colour = self.plane(&self.colour, width, height)?;
        let Some(alpha) = &self.alpha else {
            return Ok(DynamicImage::ImageRgb8(colour));
        };
        let alpha = self.plane(alpha, width, height)?;
        Ok(DynamicImage::ImageRgba8(RgbaImage::from_fn(
            width,
            height,
            |x, y| {
                let [r, g, b] = colour.get_pixel(x, y).0;
                image::Rgba([r, g, b, alpha.get_pixel(x, y).0[0]])
            },
        )))
    }
    fn plane(&self, tiles: &[Vec<u8>], width: u32, height: u32) -> Result<RgbImage, Error> {
        let mut canvas = RgbImage::new(width, height);
        let mut size = None;
        for (index, stream) in tiles.iter().enumerate() {
            // The container's size and depth are not read back; the decoder
            // takes both, and the colour matrix, from the AV1 stream.
            let tile =
                av1_pixels(&avif_serialize::serialize_to_vec(stream, None, 1, 1, 8))?.into_rgb8();
            let size = *size.get_or_insert(tile.dimensions());
            let rows = tiles.len() as u32 / self.columns;
            if tile.dimensions() != size
                || u64::from(size.0) * u64::from(self.columns) < u64::from(width)
                || u64::from(size.1) * u64::from(rows) < u64::from(height)
            {
                return Err(invalid("The image's tiles do not cover it."));
            }
            let index = index as u32;
            image::imageops::replace(
                &mut canvas,
                &tile,
                i64::from(index % self.columns) * i64::from(size.0),
                i64::from(index / self.columns) * i64::from(size.1),
            );
        }
        Ok(canvas)
    }
}

/// An item's bytes, from the file or from the metadata box's own data.
fn item_data(file: &[u8], meta: &[u8], item: u32) -> Result<Vec<u8>, Error> {
    let incomplete = || invalid("The image is incomplete.");
    let iloc = child(meta, b"iloc")?.ok_or_else(|| invalid("The image has no item locations."))?;
    let version = *iloc.first().ok_or_else(incomplete)?;
    let sizes = *iloc.get(4).ok_or_else(incomplete)?;
    let more = *iloc.get(5).ok_or_else(incomplete)?;
    let (offset_size, length_size, base_size) = (
        usize::from(sizes >> 4),
        usize::from(sizes & 15),
        usize::from(more >> 4),
    );
    let index_size = if version >= 1 {
        usize::from(more & 15)
    } else {
        0
    };
    let value = |at: usize, n: usize| -> Result<u64, Error> {
        Ok(match n {
            0 => 0,
            4 => u64::from(be32(iloc, at)?),
            8 => (u64::from(be32(iloc, at)?) << 32) | u64::from(be32(iloc, at + 4)?),
            _ => return Err(invalid("Unsupported item location size.")),
        })
    };
    let wide = version >= 2;
    let count = if wide {
        be32(iloc, 6)?
    } else {
        u32::from(be16(iloc, 6)?)
    };
    let mut at = if wide { 10 } else { 8 };
    for _ in 0..count.min(100_000) {
        let id = if wide {
            be32(iloc, at)?
        } else {
            u32::from(be16(iloc, at)?)
        };
        at += if wide { 4 } else { 2 };
        let method = if version >= 1 {
            at += 2;
            be16(iloc, at - 2)? & 15
        } else {
            0
        };
        at += 2;
        let base = value(at, base_size)?;
        at += base_size;
        let extents = be16(iloc, at)?;
        at += 2;
        let source = match method {
            0 => file,
            1 => child(meta, b"idat")?.ok_or_else(incomplete)?,
            _ => return Err(Error::Unsupported),
        };
        let mut data = Vec::new();
        for _ in 0..extents {
            at += index_size;
            let offset = value(at, offset_size)?;
            at += offset_size;
            let length = value(at, length_size)?;
            at += length_size;
            if id != item {
                continue;
            }
            let start = base.checked_add(offset).ok_or_else(incomplete)?;
            let end = if length == 0 {
                source.len() as u64
            } else {
                start.checked_add(length).ok_or_else(incomplete)?
            };
            data.extend_from_slice(
                source
                    .get(start as usize..end as usize)
                    .ok_or_else(incomplete)?,
            );
            // Extents may repeat a range; the whole item still fits the file.
            if data.len() > file.len() {
                return Err(incomplete());
            }
        }
        if id == item {
            return Ok(data);
        }
    }
    Err(incomplete())
}

/// The four-character type of every item.
fn item_types(meta: &[u8]) -> Result<std::collections::HashMap<u32, [u8; 4]>, Error> {
    let iinf = child(meta, b"iinf")?.ok_or_else(|| invalid("The image lists no items."))?;
    let start = if iinf.first() == Some(&0) { 6 } else { 8 };
    let mut types = std::collections::HashMap::new();
    for entry in Boxes(iinf.get(start..).unwrap_or_default()) {
        let (kind, body) = entry?;
        let version = body.first().copied().unwrap_or(0);
        if &kind != b"infe" || version < 2 {
            continue;
        }
        let (id, at) = if version == 2 {
            (u32::from(be16(body, 4)?), 8)
        } else {
            (be32(body, 4)?, 10)
        };
        if let Some(code) = body.get(at..at + 4) {
            types.insert(id, code.try_into().unwrap());
        }
    }
    Ok(types)
}

/// An item reference: its kind, the item it is from and those it points to.
type Reference = ([u8; 4], u32, Vec<u32>);

fn references(meta: &[u8]) -> Result<Vec<Reference>, Error> {
    let Some(iref) = child(meta, b"iref")? else {
        return Ok(Vec::new());
    };
    let wide = iref.first() != Some(&0);
    let mut found = Vec::new();
    for entry in Boxes(iref.get(4..).unwrap_or_default()) {
        let (kind, body) = entry?;
        let id = |at: usize| -> Result<u32, Error> {
            if wide {
                be32(body, at)
            } else {
                be16(body, at).map(u32::from)
            }
        };
        let step = if wide { 4 } else { 2 };
        let count = usize::from(be16(body, step)?);
        let to = (0..count)
            .map(|n| id(step + 2 + n * step))
            .collect::<Result<Vec<_>, _>>()?;
        found.push((kind, id(0)?, to));
    }
    Ok(found)
}

/// The tiles of a grid picture, or `None` when the picture is not tiled.
fn grid(file: &[u8]) -> Result<Option<Grid>, Error> {
    let Some(meta) = child(file, b"meta")? else {
        return Ok(None);
    };
    let meta = meta.get(4..).unwrap_or_default();
    let primary = primary_item(meta)?;
    let types = item_types(meta)?;
    if types.get(&primary) != Some(b"grid") {
        return Ok(None);
    }
    let broken = || invalid("The image's tile layout could not be read.");
    let layout = item_data(file, meta, primary)?;
    let (rows, columns) = match layout.get(2..4) {
        Some([r, c]) => (u32::from(*r) + 1, u32::from(*c) + 1),
        _ => return Err(broken()),
    };
    let references = references(meta)?;
    let mut total = 0usize;
    let mut tiles = |of: u32| -> Result<Vec<Vec<u8>>, Error> {
        let ids = references
            .iter()
            .find(|(kind, from, _)| kind == b"dimg" && *from == of)
            .map(|(_, _, to)| to)
            .filter(|to| to.len() == (rows * columns) as usize)
            .ok_or_else(broken)?;
        ids.iter()
            .map(|id| {
                if types.get(id) != Some(b"av01") {
                    return Err(Error::Unsupported);
                }
                let data = item_data(file, meta, *id)?;
                // Repeated tiles may not multiply the file's size.
                total += data.len();
                if total > file.len() {
                    return Err(broken());
                }
                Ok(data)
            })
            .collect()
    };
    let colour = tiles(primary)?;
    let mut alpha = None;
    for (kind, from, to) in &references {
        if kind != b"auxl" || !to.contains(&primary) {
            continue;
        }
        let is_alpha = associated(meta, *from)?.iter().any(|(kind, body)| {
            kind == b"auxC"
                && body
                    .get(4..)
                    .is_some_and(|urn| urn.starts_with(HEVC_ALPHA) || urn.starts_with(AV1_ALPHA))
        });
        if is_alpha {
            alpha = Some(tiles(*from)?);
        }
    }
    Ok(Some(Grid {
        columns,
        colour,
        alpha,
    }))
}

// JPEG XL ----------------------------------------------------------------------------

pub(crate) fn jxl(bytes: &[u8]) -> Result<LazyDecoder<'_>, Error> {
    let tracker = jxl_oxide::AllocTracker::with_limit(decode_bytes() as usize * 4);
    let mut image = jxl_oxide::JxlImage::builder()
        .alloc_tracker(tracker)
        .read(bytes)
        .map_err(|_| invalid("The JPEG XL image could not be read."))?;
    let (coded_w, coded_h) = (image.width(), image.height());
    admit(coded_w, coded_h)?;
    let deep = false;
    let format = image.pixel_format();
    if format.has_black() {
        return Err(Error::Colour);
    }
    let alpha = format.has_alpha();
    let gray = format.is_grayscale();
    // Images described by well-known encodings, HDR ones included, render as
    // sRGB; an embedded ICC profile is handed to the shared colour path.
    let icc = match image.original_icc() {
        Some(icc) => Some(icc.to_vec()),
        None => {
            if !gray {
                image.request_color_encoding(jxl_oxide::EnumColourEncoding::srgb(
                    jxl_oxide::RenderingIntent::Relative,
                ));
            }
            None
        }
    };
    let orientation = image.image_header().metadata.orientation;
    let (width, height) = if orientation >= 5 {
        (coded_h, coded_w)
    } else {
        (coded_w, coded_h)
    };
    Ok(LazyDecoder {
        width,
        height,
        alpha,
        icc,
        deep,
        turn: Orientation::NoTransforms,
        decode: Box::new(move || {
            let render = image
                .render_frame(0)
                .map_err(|_| invalid("The JPEG XL image could not be decoded."))?;
            let mut stream = render.stream();
            let (w, h, channels) = (stream.width(), stream.height(), stream.channels() as usize);
            let mut samples = vec![0u8; w as usize * h as usize * channels];
            stream.write_to_buffer(&mut samples);
            let image = match (channels, gray) {
                (1, true) => DynamicImage::ImageLuma8(
                    image::GrayImage::from_raw(w, h, samples).ok_or(Error::InvalidOutput)?,
                ),
                (2, true) => DynamicImage::ImageLumaA8(
                    image::GrayAlphaImage::from_raw(w, h, samples).ok_or(Error::InvalidOutput)?,
                ),
                (3, false) => DynamicImage::ImageRgb8(
                    RgbImage::from_raw(w, h, samples).ok_or(Error::InvalidOutput)?,
                ),
                (4, false) => DynamicImage::ImageRgba8(
                    RgbaImage::from_raw(w, h, samples).ok_or(Error::InvalidOutput)?,
                ),
                _ => return Err(Error::Colour),
            };
            Ok(image)
        }),
    })
}

// JPEG 2000 ----------------------------------------------------------------------------

/// The contiguous codestream: the whole of a raw J2K file, or the `jp2c` box.
fn jp2_codestream(bytes: &[u8]) -> Result<&[u8], Error> {
    if bytes.starts_with(&[0xff, 0x4f]) {
        return Ok(bytes);
    }
    for item in Boxes(bytes) {
        let (kind, body) = item?;
        if &kind == b"jp2c" {
            return Ok(body);
        }
    }
    Err(invalid("The JPEG 2000 file has no image data."))
}

pub(crate) fn jp2(bytes: &[u8]) -> Result<LazyDecoder<'_>, Error> {
    // JPEG 2000 decodes progressively, so a cut file still yields a blurred
    // image. Require the end-of-codestream marker rather than accept that.
    if !jp2_codestream(bytes)?.ends_with(&[0xff, 0xd9]) {
        return Err(invalid("The JPEG 2000 image is incomplete."));
    }
    let settings = hayro_jpeg2000::DecodeSettings::default();
    let header = hayro_jpeg2000::Image::new(bytes, &settings)
        .map_err(|_| invalid("The JPEG 2000 image could not be read."))?;
    let (width, height) = (header.width(), header.height());
    admit(width, height)?;
    let alpha = header.has_alpha();
    let deep = false;
    let mut inks = None;
    let icc = match header.color_space() {
        hayro_jpeg2000::ColorSpace::Gray
        | hayro_jpeg2000::ColorSpace::RGB
        | hayro_jpeg2000::ColorSpace::Unknown {
            num_channels: 1 | 3,
        } => None,
        hayro_jpeg2000::ColorSpace::Icc {
            profile,
            num_channels: 1 | 3,
        } => Some(profile.clone()),
        hayro_jpeg2000::ColorSpace::Icc {
            profile,
            num_channels: 4,
        } => {
            inks = Some(Some(profile.clone()));
            None
        }
        hayro_jpeg2000::ColorSpace::CMYK => {
            inks = Some(None);
            None
        }
        _ => return Err(Error::Colour),
    };
    let channels = header.color_space().num_channels() as usize + usize::from(alpha);
    drop(header);
    Ok(LazyDecoder {
        width,
        height,
        alpha,
        icc,
        deep,
        turn: Orientation::NoTransforms,
        decode: Box::new(move || {
            let image = hayro_jpeg2000::Image::new(bytes, &settings)
                .map_err(|_| invalid("The JPEG 2000 image could not be read."))?;
            let mut context = hayro_jpeg2000::DecoderContext::default();
            let decoded = image
                .decode(&mut context)
                .map_err(|_| invalid("The JPEG 2000 image could not be decoded."))?;
            let samples = decoded.data_u8();
            let pixels = width as usize * height as usize;
            if samples.len() != pixels * channels {
                return Err(invalid("The JPEG 2000 image has an unexpected layout."));
            }
            if let Some(profile) = inks {
                let ink: Vec<u8> = samples
                    .chunks_exact(channels)
                    .flat_map(|p| &p[..4])
                    .copied()
                    .collect();
                let mut image =
                    RgbImage::from_raw(width, height, inks_to_screen(&ink, profile.as_deref())?)
                        .map(DynamicImage::ImageRgb8)
                        .ok_or(Error::InvalidOutput)?;
                if alpha {
                    let mut clear = image.into_rgba8();
                    for (p, from) in clear.pixels_mut().zip(samples.chunks_exact(channels)) {
                        p.0[3] = from[4];
                    }
                    image = DynamicImage::ImageRgba8(clear);
                }
                return Ok(image);
            }
            Ok(match channels {
                1 => DynamicImage::ImageLuma8(
                    image::GrayImage::from_raw(width, height, samples)
                        .ok_or(Error::InvalidOutput)?,
                ),
                2 => DynamicImage::ImageLumaA8(
                    image::GrayAlphaImage::from_raw(width, height, samples)
                        .ok_or(Error::InvalidOutput)?,
                ),
                3 => DynamicImage::ImageRgb8(
                    RgbImage::from_raw(width, height, samples).ok_or(Error::InvalidOutput)?,
                ),
                4 => DynamicImage::ImageRgba8(
                    RgbaImage::from_raw(width, height, samples).ok_or(Error::InvalidOutput)?,
                ),
                _ => return Err(Error::Colour),
            })
        }),
    })
}

/// Recognise the containers handled here from their leading bytes.
pub(crate) fn sniff(bytes: &[u8]) -> Option<crate::Format> {
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brands = &bytes[8..bytes.len().min(64)];
        let has = |b: &[u8; 4]| brands.as_chunks::<4>().0.iter().any(|c| c == b);
        if has(b"avif") {
            return Some(crate::Format::Avif);
        }
        if has(b"jxl ") {
            return Some(crate::Format::Jxl);
        }
        if HEIF_BRANDS.iter().any(|b| has(b)) {
            return Some(crate::Format::Heif);
        }
    }
    if bytes.starts_with(&[0xff, 0x0a]) || bytes.starts_with(b"\x00\x00\x00\x0cJXL \r\n\x87\n") {
        return Some(crate::Format::Jxl);
    }
    if bytes.starts_with(b"\x00\x00\x00\x0cjP  \r\n\x87\n")
        || bytes.starts_with(&[0xff, 0x4f, 0xff, 0x51])
    {
        return Some(crate::Format::Jp2);
    }
    None
}

// EXIF ---------------------------------------------------------------------------------

/// The TIFF-structured EXIF payload of an AVIF/HEIF `Exif` item or a JPEG XL
/// `Exif` box, without its 4-byte header offset. `None` when there is none.
pub(crate) fn exif(bytes: &[u8], format: crate::Format) -> Result<Option<&[u8]>, Error> {
    if format == crate::Format::Jp2 {
        return jp2_exif(bytes);
    }
    let payload = match format {
        crate::Format::Jxl => {
            let mut found = None;
            if bytes.starts_with(b"\x00\x00\x00\x0cJXL ") {
                for item in Boxes(bytes) {
                    let (kind, body) = item?;
                    if &kind == b"brob" && body.starts_with(b"Exif") {
                        return Err(invalid(
                            "This JPEG XL file stores its EXIF compressed, which Filewirl can't read yet.",
                        ));
                    }
                    if &kind == b"Exif" {
                        if found.is_some() {
                            return Err(invalid("The image has more than one EXIF block."));
                        }
                        found = Some(body);
                    }
                }
            }
            found
        }
        _ => isobmff_exif(bytes)?,
    };
    let Some(payload) = payload else {
        return Ok(None);
    };
    let offset = be32(payload, 0)? as usize;
    let tiff = payload
        .get(4 + offset..)
        .ok_or_else(|| invalid("The EXIF block is truncated."))?;
    let tiff = tiff.strip_prefix(b"Exif\0\0").unwrap_or(tiff);
    if !(tiff.starts_with(b"II*\0") || tiff.starts_with(b"MM\0*")) {
        return Err(invalid("The EXIF block is malformed."));
    }
    Ok(Some(tiff))
}
fn isobmff_exif(file: &[u8]) -> Result<Option<&[u8]>, Error> {
    let Some(meta) = child(file, b"meta")? else {
        return Ok(None);
    };
    let meta = meta
        .get(4..)
        .ok_or_else(|| invalid("Truncated metadata box."))?;
    // Item ids whose type is Exif.
    let Some(iinf) = child(meta, b"iinf")? else {
        return Ok(None);
    };
    let version = *iinf
        .first()
        .ok_or_else(|| invalid("Truncated item list."))?;
    let entries = if version == 0 {
        iinf.get(6..)
    } else {
        iinf.get(8..)
    }
    .ok_or_else(|| invalid("Truncated item list."))?;
    let mut ids = Vec::new();
    for item in Boxes(entries) {
        let (kind, body) = item?;
        if &kind != b"infe" || body.first().copied().unwrap_or(0) < 2 {
            continue;
        }
        let (id, at) = if body[0] == 2 {
            (u32::from(be16(body, 4)?), 8)
        } else {
            (be32(body, 4)?, 10)
        };
        if body.get(at..at + 4) == Some(b"Exif") {
            ids.push(id);
        }
    }
    let Some(&id) = ids.first() else {
        return Ok(None);
    };
    if ids.len() > 1 {
        return Err(invalid("The image has more than one EXIF block."));
    }
    let iloc = child(meta, b"iloc")?.ok_or_else(|| invalid("The image has no item locations."))?;
    let version = *iloc
        .first()
        .ok_or_else(|| invalid("Truncated item locations."))?;
    let sizes = *iloc
        .get(4)
        .ok_or_else(|| invalid("Truncated item locations."))?;
    let more = *iloc
        .get(5)
        .ok_or_else(|| invalid("Truncated item locations."))?;
    let (offset_size, length_size, base_size) = (sizes >> 4, sizes & 15, more >> 4);
    let index_size = if version >= 1 { more & 15 } else { 0 };
    let read = |at: &mut usize, n: u8| -> Result<u64, Error> {
        let value = match n {
            0 => 0,
            4 => u64::from(be32(iloc, *at)?),
            8 => {
                let hi = u64::from(be32(iloc, *at)?);
                (hi << 32) | u64::from(be32(iloc, *at + 4)?)
            }
            _ => return Err(invalid("Unsupported item location size.")),
        };
        *at += usize::from(n);
        Ok(value)
    };
    let mut at = 6;
    let count = if version < 2 {
        let v = u32::from(be16(iloc, at)?);
        at += 2;
        v
    } else {
        let v = be32(iloc, at)?;
        at += 4;
        v
    };
    for _ in 0..count.min(100_000) {
        let item = if version < 2 {
            let v = u32::from(be16(iloc, at)?);
            at += 2;
            v
        } else {
            let v = be32(iloc, at)?;
            at += 4;
            v
        };
        let method = if version >= 1 {
            let v = be16(iloc, at)? & 15;
            at += 2;
            v
        } else {
            0
        };
        at += 2; // data reference index
        let base = read(&mut at, base_size)?;
        let extents = be16(iloc, at)?;
        at += 2;
        let mut spans = Vec::new();
        for _ in 0..extents {
            read(&mut at, index_size)?;
            let offset = read(&mut at, offset_size)?;
            let length = read(&mut at, length_size)?;
            spans.push((offset, length));
        }
        if item != id {
            continue;
        }
        if method != 0 || spans.len() != 1 {
            return Err(invalid("This EXIF block layout is not supported yet."));
        }
        let (offset, length) = spans[0];
        let start = base
            .checked_add(offset)
            .ok_or_else(|| invalid("Malformed EXIF location."))?;
        let end = start
            .checked_add(length)
            .ok_or_else(|| invalid("Malformed EXIF location."))?;
        if length == 0 || length > 4 * 1024 * 1024 {
            return Err(invalid("The EXIF block exceeds its supported bounds."));
        }
        return file
            .get(start as usize..end as usize)
            .map(Some)
            .ok_or_else(|| invalid("The EXIF block is truncated."));
    }
    Err(invalid("The EXIF block has no location."))
}

/// EXIF in a JP2 `uuid` box tagged `JpgTiffExif->JP2`, as cameras and
/// editors write it. Raw codestreams carry no metadata.
fn jp2_exif(bytes: &[u8]) -> Result<Option<&[u8]>, Error> {
    if !bytes.starts_with(b"\x00\x00\x00\x0cjP  ") {
        return Ok(None);
    }
    let mut found = None;
    for item in Boxes(bytes) {
        let (kind, body) = item?;
        if &kind == b"uuid" && body.starts_with(b"JpgTiffExif->JP2") {
            if found.is_some() {
                return Err(invalid("The image has more than one EXIF block."));
            }
            let tiff = &body[16..];
            let tiff = tiff.strip_prefix(b"Exif\0\0").unwrap_or(tiff);
            if !(tiff.starts_with(b"II*\0") || tiff.starts_with(b"MM\0*")) {
                return Err(invalid("The EXIF block is malformed."));
            }
            found = Some(tiff);
        }
    }
    Ok(found)
}

const HEVC_ALPHA: &[u8] = b"urn:mpeg:hevc:2015:auxid:1";
const AV1_ALPHA: &[u8] = b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha";

/// A box's kind, start, header length and end within its file.
type Span = ([u8; 4], usize, usize, usize);
/// Child boxes of `file[from..to]`.
fn spans(file: &[u8], from: usize, to: usize) -> Result<Vec<Span>, Error> {
    let mut out = Vec::new();
    let mut at = from;
    for item in Boxes(&file[from..to]) {
        let (kind, body) = item?;
        let body_start = body.as_ptr() as usize - file.as_ptr() as usize;
        let end = body_start + body.len();
        out.push((kind, at, body_start - at, end));
        at = end;
    }
    Ok(out)
}

fn first(boxes: &[Span], kind: &[u8; 4]) -> Option<(usize, usize, usize)> {
    boxes.iter().find(|b| &b.0 == kind).map(|b| (b.1, b.2, b.3))
}

/// Grows the size field of the box at `start` by `by` bytes.
fn grow(out: &mut [u8], start: usize, header: usize, by: u64) -> Result<(), Error> {
    if header == 16 {
        let size = u64::from_be_bytes(out[start + 8..start + 16].try_into().unwrap());
        out[start + 8..start + 16].copy_from_slice(&(size + by).to_be_bytes());
    } else {
        let size = u32::from_be_bytes(out[start..start + 4].try_into().unwrap());
        if size != 0 {
            let size = u32::try_from(u64::from(size) + by)
                .map_err(|_| invalid("Malformed image container."))?;
            out[start..start + 4].copy_from_slice(&size.to_be_bytes());
        }
    }
    Ok(())
}

/// A copy of an AVIF whose HEVC-labelled alpha properties carry the AV1
/// alpha URN, with box sizes and item offsets moved to match. `None` when
/// no property needs relabelling.
fn standard_alpha(file: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let top = spans(file, 0, file.len())?;
    let Some((ms, mh, me)) = first(&top, b"meta") else {
        return Ok(None);
    };
    let meta = spans(file, ms + mh + 4, me)?;
    let Some((ps, ph, pe)) = first(&meta, b"iprp") else {
        return Ok(None);
    };
    let Some((cs, ch, ce)) = first(&spans(file, ps + ph, pe)?, b"ipco") else {
        return Ok(None);
    };
    let hits: Vec<_> = spans(file, cs + ch, ce)?
        .into_iter()
        .filter(|b| {
            let urn = b.1 + b.2 + 4;
            &b.0 == b"auxC"
                && file
                    .get(urn..b.3)
                    .is_some_and(|v| v.starts_with(HEVC_ALPHA))
                && file.get(urn + HEVC_ALPHA.len()) == Some(&0)
        })
        .collect();
    if hits.is_empty() {
        return Ok(None);
    }
    let step = (AV1_ALPHA.len() - HEVC_ALPHA.len()) as u64;
    let total = step * hits.len() as u64;
    let mut out = file.to_vec();
    // Item data after the property list moves; data inside it cannot be relocated.
    let (ls, lh, le) =
        first(&meta, b"iloc").ok_or_else(|| invalid("The image has no item locations."))?;
    for (at, size) in iloc_offsets(file, ls + lh, le)? {
        let read = |b: &[u8]| -> u64 {
            if size == 4 {
                u64::from(u32::from_be_bytes(b[at..at + 4].try_into().unwrap()))
            } else {
                u64::from_be_bytes(b[at..at + 8].try_into().unwrap())
            }
        };
        let value = read(file);
        if value >= ce as u64 {
            let moved = value + total;
            if size == 4 {
                let moved =
                    u32::try_from(moved).map_err(|_| invalid("Malformed image container."))?;
                out[at..at + 4].copy_from_slice(&moved.to_be_bytes());
            } else {
                out[at..at + 8].copy_from_slice(&moved.to_be_bytes());
            }
        } else if value >= cs as u64 {
            return Err(invalid("The AVIF image's transparency could not be read."));
        }
    }
    grow(&mut out, ms, mh, total)?;
    grow(&mut out, ps, ph, total)?;
    grow(&mut out, cs, ch, total)?;
    for hit in &hits {
        grow(&mut out, hit.1, hit.2, step)?;
    }
    let mut result = Vec::with_capacity(out.len() + total as usize);
    let mut copied = 0;
    for hit in &hits {
        let urn = hit.1 + hit.2 + 4;
        result.extend_from_slice(&out[copied..urn]);
        result.extend_from_slice(AV1_ALPHA);
        copied = urn + HEVC_ALPHA.len();
    }
    result.extend_from_slice(&out[copied..]);
    Ok(Some(result))
}

/// The `meta` box's children in a HEIF file.
#[cfg(any(windows, test))]
fn meta_spans(file: &[u8]) -> Result<Vec<Span>, Error> {
    let top = spans(file, 0, file.len())?;
    let (start, header, end) =
        first(&top, b"meta").ok_or_else(|| invalid("The image has no properties."))?;
    spans(file, start + header + 4, end)
}

/// A copy of a HEIF file whose rotation and mirroring properties say "none",
/// for a decoder that applies them itself. No box changes size.
#[cfg(any(windows, test))]
pub(crate) fn without_turns(file: &[u8]) -> Result<Vec<u8>, Error> {
    let mut out = file.to_vec();
    let meta = meta_spans(file)?;
    let Some((ps, ph, pe)) = first(&meta, b"iprp") else {
        return Ok(out);
    };
    let Some((cs, ch, ce)) = first(&spans(file, ps + ph, pe)?, b"ipco") else {
        return Ok(out);
    };
    for (kind, start, header, end) in spans(file, cs + ch, ce)? {
        let body = start + header;
        if (&kind == b"irot" || &kind == b"imir") && end == body + 1 {
            // A mirror has no "none", so it becomes a turn by nothing.
            out[start + 4..start + 8].copy_from_slice(b"irot");
            out[body] = 0;
        }
    }
    Ok(out)
}

/// A copy of a HEIF file whose main picture is the transparency plane of the
/// original's. `None` when it has no such plane.
#[cfg(any(windows, test))]
pub(crate) fn alpha_as_primary(file: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let boxes = meta_spans(file)?;
    let Some((ms, mh, me)) = first(&spans(file, 0, file.len())?, b"meta") else {
        return Ok(None);
    };
    let meta = &file[ms + mh + 4..me];
    let primary = primary_item(meta)?;
    let Some(iref) = child(meta, b"iref")? else {
        return Ok(None);
    };
    let wide = iref.first().is_some_and(|v| *v >= 1);
    let id = |data: &[u8], at: usize| -> Result<u32, Error> {
        if wide {
            be32(data, at)
        } else {
            be16(data, at).map(u32::from)
        }
    };
    let size = if wide { 4 } else { 2 };
    for entry in Boxes(iref.get(4..).unwrap_or_default()) {
        let (kind, body) = entry?;
        if &kind != b"auxl" {
            continue;
        }
        let from = id(body, 0)?;
        let count = usize::from(be16(body, size)?);
        let targets = (0..count)
            .map(|i| id(body, size + 2 + i * size))
            .collect::<Result<Vec<_>, _>>()?;
        let is_alpha = associated(meta, from)?.iter().any(|(kind, body)| {
            kind == b"auxC"
                && body
                    .get(4..)
                    .is_some_and(|urn| urn.starts_with(HEVC_ALPHA) || urn.starts_with(AV1_ALPHA))
        });
        if !is_alpha || !targets.contains(&primary) {
            continue;
        }
        let (start, header, _) =
            first(&boxes, b"pitm").ok_or_else(|| invalid("The image has no primary item."))?;
        let mut out = file.to_vec();
        let at = start + header + 4;
        if file[start + header] == 0 {
            let small = u16::try_from(from).map_err(|_| Error::Unsupported)?;
            out[at..at + 2].copy_from_slice(&small.to_be_bytes());
        } else {
            out[at..at + 4].copy_from_slice(&from.to_be_bytes());
        }
        return Ok(Some(out));
    }
    Ok(None)
}

/// Positions and widths of the absolute file offsets in an `iloc` body
/// (construction method 0 only).
fn iloc_offsets(file: &[u8], from: usize, to: usize) -> Result<Vec<(usize, usize)>, Error> {
    let iloc = &file[from..to];
    let version = *iloc
        .first()
        .ok_or_else(|| invalid("Truncated item locations."))?;
    let sizes = *iloc
        .get(4)
        .ok_or_else(|| invalid("Truncated item locations."))?;
    let more = *iloc
        .get(5)
        .ok_or_else(|| invalid("Truncated item locations."))?;
    let (offset_size, length_size, base_size) = (
        usize::from(sizes >> 4),
        usize::from(sizes & 15),
        usize::from(more >> 4),
    );
    let index_size = if version >= 1 {
        usize::from(more & 15)
    } else {
        0
    };
    for n in [offset_size, length_size, base_size, index_size] {
        if ![0, 4, 8].contains(&n) {
            return Err(invalid("Unsupported item location size."));
        }
    }
    let value = |at: usize, n: usize| -> Result<u64, Error> {
        Ok(match n {
            0 => 0,
            4 => u64::from(be32(iloc, at)?),
            _ => (u64::from(be32(iloc, at)?) << 32) | u64::from(be32(iloc, at + 4)?),
        })
    };
    let mut at = 6;
    let count = if version < 2 {
        at += 2;
        u32::from(be16(iloc, 6)?)
    } else {
        at += 4;
        be32(iloc, 6)?
    };
    let mut out = Vec::new();
    for _ in 0..count.min(100_000) {
        at += if version < 2 { 2 } else { 4 };
        let method = if version >= 1 {
            at += 2;
            be16(iloc, at - 2)? & 15
        } else {
            0
        };
        at += 2;
        let base_at = at;
        let base = value(at, base_size)?;
        at += base_size;
        let extents = be16(iloc, at)?;
        at += 2;
        for _ in 0..extents {
            at += index_size;
            if method == 0 {
                if base_size > 0 && base > 0 {
                    // Extent offsets are relative to the base; move the base once.
                } else if offset_size > 0 {
                    out.push((from + at, offset_size));
                } else {
                    return Err(invalid("Unsupported item location."));
                }
            }
            at += offset_size + length_size;
        }
        if method == 0 && base_size > 0 && base > 0 {
            out.push((from + base_at, base_size));
        }
    }
    if at > iloc.len() {
        return Err(invalid("Truncated item locations."));
    }
    Ok(out)
}

// HEIF -----------------------------------------------------------------------------------

const HEIF_BRANDS: [&[u8; 4]; 8] = [
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1",
];
/// Brands that declare an image sequence rather than a still image.
const HEIF_SEQUENCES: [&[u8; 4]; 3] = [b"msf1", b"hevc", b"hevx"];

/// Whether the file's major or compatible brands include one of `brands`.
fn declares(bytes: &[u8], brands: &[&[u8; 4]]) -> bool {
    match Boxes(bytes).next() {
        Some(Ok((kind, ftyp))) if &kind == b"ftyp" && ftyp.len() >= 8 => {
            std::iter::once(&ftyp[..4])
                .chain(ftyp[8..].as_chunks::<4>().0.iter().map(|c| c.as_slice()))
                .any(|b| brands.iter().any(|want| b == want.as_slice()))
        }
        _ => false,
    }
}

/// Whether an alpha auxiliary image is declared, under either the AV1/HEIF
/// or the HEVC name.
fn declares_alpha(file: &[u8]) -> Result<bool, Error> {
    let Some(meta) = child(file, b"meta")? else {
        return Ok(false);
    };
    let meta = meta
        .get(4..)
        .ok_or_else(|| invalid("Truncated metadata box."))?;
    let Some(iprp) = child(meta, b"iprp")? else {
        return Ok(false);
    };
    let Some(ipco) = child(iprp, b"ipco")? else {
        return Ok(false);
    };
    for item in Boxes(ipco) {
        let (kind, body) = item?;
        if &kind == b"auxC"
            && let Some(urn) = body.get(4..)
            && (urn.starts_with(HEVC_ALPHA) || urn.starts_with(AV1_ALPHA))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What the pixels the platform codec returns mean. ImageIO draws into the
/// space it is given, so it does the conversions that need more than a matrix.
pub(crate) fn heif_colour(properties: &ItemProperties) -> SourceColour {
    match properties.colour() {
        colour @ (SourceColour::Matrix(_) | SourceColour::Table(_)) => colour,
        _ if cfg!(target_os = "macos") => SourceColour::Screen,
        colour => colour,
    }
}

/// Whether the file is an image sequence, not only a still picture.
pub(crate) fn is_sequence(bytes: &[u8]) -> bool {
    declares(bytes, &[b"avis"])
        || (declares(bytes, &HEIF_SEQUENCES) && !declares(bytes, &[b"mif1", b"heic", b"heix"]))
}
/// Whether a JPEG XL file shows several pictures one after another.
pub(crate) fn jxl_is_animated(bytes: &[u8]) -> bool {
    contained(|| {
        jxl_oxide::JxlImage::builder()
            .alloc_tracker(jxl_oxide::AllocTracker::with_limit(
                decode_bytes() as usize * 4,
            ))
            .read(bytes)
            .map(|image| image.num_loaded_keyframes() > 1)
            .map_err(|_| Error::Unsupported)
    })
    .unwrap_or(false)
}

/// HEIC/HEIF still images. Headers are read here; pixels come from the
/// platform codec, which callers run only in the worker process.
pub(crate) fn heif(bytes: &[u8]) -> Result<LazyDecoder<'_>, Error> {
    let properties = item_properties(bytes)?;
    admit(properties.width, properties.height)?;
    // Platform decoders fill missing data with blank pixels; refuse a cut file.
    items_within(bytes)?;
    let colour = heif_colour(&properties);
    let deep = matches!(colour, SourceColour::Hdr { .. });
    let icc = colour.icc().map(<[u8]>::to_vec);
    let alpha = declares_alpha(bytes)?;
    if !crate::system_codec::heif_available() {
        return Err(crate::system_codec::unavailable());
    }
    let (width, height) = properties.display_size();
    let profile = icc.clone();
    Ok(LazyDecoder {
        width,
        height,
        alpha,
        icc,
        deep,
        turn: Orientation::NoTransforms,
        decode: Box::new(move || {
            // ImageIO applies the clean aperture itself.
            let (stored_width, stored_height) = properties.clean_size();
            let stored = crate::system_codec::decode_heif(
                bytes,
                stored_width,
                stored_height,
                alpha,
                profile.as_deref(),
            )?;
            Ok(properties.apply(stored))
        }),
    })
}

/// Checks that every file-offset item extent in `iloc` lies inside the file.
fn items_within(file: &[u8]) -> Result<(), Error> {
    let incomplete = || invalid("The image is incomplete.");
    let Some(meta) = child(file, b"meta")? else {
        return Err(incomplete());
    };
    let meta = meta.get(4..).ok_or_else(incomplete)?;
    let iloc = child(meta, b"iloc")?.ok_or_else(|| invalid("The image has no item locations."))?;
    let version = *iloc.first().ok_or_else(incomplete)?;
    let sizes = *iloc.get(4).ok_or_else(incomplete)?;
    let more = *iloc.get(5).ok_or_else(incomplete)?;
    let (offset_size, length_size, base_size) = (
        usize::from(sizes >> 4),
        usize::from(sizes & 15),
        usize::from(more >> 4),
    );
    let index_size = if version >= 1 {
        usize::from(more & 15)
    } else {
        0
    };
    let value = |at: usize, n: usize| -> Result<u64, Error> {
        Ok(match n {
            0 => 0,
            4 => u64::from(be32(iloc, at)?),
            8 => (u64::from(be32(iloc, at)?) << 32) | u64::from(be32(iloc, at + 4)?),
            _ => return Err(invalid("Unsupported item location size.")),
        })
    };
    let mut at = 6;
    let count = if version < 2 {
        at += 2;
        u32::from(be16(iloc, 6)?)
    } else {
        at += 4;
        be32(iloc, 6)?
    };
    for _ in 0..count.min(100_000) {
        at += if version < 2 { 2 } else { 4 };
        let method = if version >= 1 {
            at += 2;
            be16(iloc, at - 2)? & 15
        } else {
            0
        };
        at += 2;
        let base = value(at, base_size)?;
        at += base_size;
        let extents = be16(iloc, at)?;
        at += 2;
        for _ in 0..extents {
            at += index_size;
            let offset = value(at, offset_size)?;
            at += offset_size;
            let length = value(at, length_size)?;
            at += length_size;
            let end = base
                .checked_add(offset)
                .and_then(|v| v.checked_add(length))
                .ok_or_else(incomplete)?;
            if method == 0 && end > file.len() as u64 {
                return Err(incomplete());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        Transform, alpha_as_primary, child, clean_aperture, item_properties, primary_item,
        without_turns,
    };
    use crate::Error;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/tests/fixtures/modern/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn a_heif_copy_without_turns_keeps_its_stored_shape() {
        let mut turned = fixture("gps.heic");
        // Whatever turn the fixture has, give it a quarter turn.
        let at = turned.windows(4).position(|w| w == b"irot").unwrap();
        turned[at + 4] = 1;
        let before = item_properties(&turned).unwrap();
        let copy = without_turns(&turned).unwrap();
        assert_eq!(copy.len(), turned.len());
        let after = item_properties(&copy).unwrap();
        assert_ne!(before.display_size(), after.display_size());
        assert_eq!(after.display_size(), after.clean_size());
        // A mirror becomes a turn by nothing.
        let mut mirrored = turned.clone();
        mirrored[at..at + 4].copy_from_slice(b"imir");
        assert_eq!(without_turns(&mirrored).unwrap(), copy);
    }

    #[test]
    fn the_transparency_plane_can_be_made_the_main_picture() {
        let file = fixture("alpha.heic");
        let copy = alpha_as_primary(&file).unwrap().unwrap();
        let main = |f: &[u8]| {
            let meta = child(f, b"meta").unwrap().unwrap()[4..].to_vec();
            primary_item(&meta).unwrap()
        };
        assert_ne!(main(&file), main(&copy));
        assert_eq!(
            item_properties(&file).unwrap().display_size(),
            item_properties(&copy).unwrap().display_size()
        );
        assert!(alpha_as_primary(&fixture("gps.heic")).unwrap().is_none());
    }

    fn clap(fields: [i64; 8]) -> Vec<u8> {
        fields
            .iter()
            .flat_map(|&v| (v as i32 as u32).to_be_bytes())
            .collect()
    }

    #[test]
    fn clean_aperture_is_read_as_a_whole_pixel_rectangle() {
        // An odd 31×23 image coded as 32×24: centre offset −1/2 each way.
        assert_eq!(
            clean_aperture(&clap([31, 1, 23, 1, -1, 2, -1, 2]), 32, 24).unwrap(),
            Transform::Crop(0, 0, 31, 23)
        );
        // Centred 100×50 inside 120×80.
        assert_eq!(
            clean_aperture(&clap([100, 1, 50, 1, 0, 1, 0, 1]), 120, 80).unwrap(),
            Transform::Crop(10, 15, 100, 50)
        );
        // Moved right by 10 and up by 15: flush with the top-right corner.
        assert_eq!(
            clean_aperture(&clap([100, 1, 50, 1, 10, 1, -15, 1]), 120, 80).unwrap(),
            Transform::Crop(20, 0, 100, 50)
        );
        // Fractional sizes, zero denominators and rectangles outside the image.
        assert!(matches!(
            clean_aperture(&clap([201, 2, 50, 1, 0, 1, 0, 1]), 120, 80),
            Err(Error::Unsupported)
        ));
        assert!(clean_aperture(&clap([100, 0, 50, 1, 0, 1, 0, 1]), 120, 80).is_err());
        assert!(clean_aperture(&clap([100, 1, 50, 1, 11, 1, 0, 1]), 120, 80).is_err());
        // A truncated property.
        assert!(clean_aperture(&clap([100, 1, 50, 1, 0, 1, 0, 1])[..16], 120, 80).is_err());
    }
}
