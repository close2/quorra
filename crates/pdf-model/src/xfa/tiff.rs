//! A TIFF decoded into straight RGBA: the format an XFA `image` names `image/tiff` or
//! `image/tif`.
//!
//! **Why a TIFF is read at all.** XFA 3.3 leaves the set of image formats to the processor (page
//! 1502) and names the formats its producer's products handle "in all image contexts", among them
//! "\[TIFF\]" (page 1234), whose bibliography entry is "TIFF™ Revision 6.0 Final — June 3, 1992.
//! Adobe Systems, Inc., 1992." That document is this decoder's definition, and the census's
//! documents carry TIFFs Designer embedded (ADR 8813).
//!
//! **What TIFF 6.0 states, as this module reads it** (paraphrased; the section numbers are the
//! revision's):
//!
//! - the header (section 2): two bytes of byte order, `II` for least significant byte first and
//!   `MM` for most, the number 42 in that order, and the offset of the first image file directory
//!   (IFD);
//! - an IFD: a two-byte count of entries, then twelve bytes each — the tag, the field type, the
//!   count of values, and the values themselves where they fit in four bytes, or else the offset
//!   of the values — then the offset of the next IFD. The types read here are `BYTE` (1),
//!   `SHORT` (3), `LONG` (4) and `RATIONAL` (5, two `LONG`s);
//! - the image's rows are stored in strips (sections 3 and 15): `RowsPerStrip` rows each, the last
//!   strip holding what remains, at `StripOffsets` with `StripByteCounts` bytes, each row beginning
//!   on a byte boundary, the samples of a pixel adjacent (`PlanarConfiguration` 1) and the
//!   highest-order bit of a byte first (`FillOrder` 1);
//! - `PhotometricInterpretation` (sections 3 to 5): 0 `WhiteIsZero` and 1 `BlackIsZero` for a
//!   bilevel or greyscale image, 2 for RGB at eight bits a sample, 3 for a palette image whose
//!   `ColorMap` holds all the red values, then the green, then the blue, `2**BitsPerSample` of
//!   each, sixteen bits each, 0 the minimum intensity and 65535 the maximum;
//! - `Orientation` (section 8) says which side of the picture the first stored row and the first
//!   stored column lie on, in eight values, 1 (the top and the left) the default: the pixels are
//!   turned as it says, and for 5 to 8, which lay the rows down the picture's sides, the width and
//!   the height and their resolutions change places;
//! - `Compression` (sections 3, 9, 13 and the Adobe supplements): 1 no compression, 5 LZW, 32773
//!   `PackBits`, and 8 (32946 in the files written before the code was assigned) Deflate; LZW and
//!   Deflate strips may be differenced by `Predictor` 2, the horizontal differencing of section 14.
//!
//! **What is decoded** is what the census's documents hold and what reading them needs: the first
//! image of either byte order, stored in strips, bilevel or greyscale at 1, 2, 4 and 8 bits, RGB at
//! 8, or a palette at 1, 2, 4 and 8, uncompressed or by LZW, Deflate or `PackBits`, with or without
//! horizontal differencing. LZW and Deflate are the decoders a PDF's `LZWDecode` and `FlateDecode`
//! go through ([`pdf_syntax::filter`]), since ISO 32000-2 §7.4.4 states the same two codes — TIFF's
//! LZW is the code with `/EarlyChange` 1, and its `Predictor` 2 is §7.4.4.4's TIFF predictor.
//! Every other compression (the CCITT codes, JPEG), photometric interpretation, depth, tiles,
//! separate planes, `FillOrder` 2, extra samples and a sample format other than unsigned integers
//! is declined by its name in [`TiffError`], never guessed at. A file of several images (a
//! multi-page TIFF) is read for its first, the one section 2 calls "the first IFD": an XFA image
//! is one picture, and nothing in XFA asks for a page of a TIFF by number.
//!
//! **Budgets** (CLAUDE.md principle 3): no more than the caller's bound of pixels, checked from
//! the directory before a strip is read; each strip's decoding is held to the bytes its rows need
//! (the decoders refuse past it), so a small file cannot claim a large allocation.

use pdf_syntax::filter;
use pdf_syntax::parser::Limits;

/// A decoded TIFF.
#[derive(Debug, Clone, PartialEq)]
pub struct Tiff {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Straight RGBA, four bytes a pixel, the top row first; alpha is 255, since extra samples
    /// are declined.
    pub rgba: Vec<u8>,
    /// Samples an inch across and down, where `XResolution` and `YResolution` both state a
    /// positive resolution in a `ResolutionUnit` of inches or centimetres.
    pub resolution: Option<(f64, f64)>,
}

/// Why a TIFF was not decoded, each worded to follow "holds".
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TiffError {
    /// The data does not begin with `II` or `MM` and 42.
    #[error("data that does not begin with a TIFF's byte order and 42")]
    NotTiff,
    /// The first IFD, or one of its entries' values, lies outside the data.
    #[error("a TIFF whose image file directory lies outside its data")]
    Directory,
    /// A field the image cannot be read without is absent.
    #[error("a TIFF that states no {0}")]
    Missing(&'static str),
    /// A field is present with a type, count or value TIFF 6.0 does not give it.
    #[error("a TIFF whose {0} field is malformed")]
    Field(&'static str),
    /// A compression this decoder does not read.
    #[error(
        "a TIFF compressed by {name} (Compression {0}), which this decoder does not read",
        name = compression_name(*.0)
    )]
    Compression(u32),
    /// A photometric interpretation this decoder does not read.
    #[error(
        "a TIFF whose PhotometricInterpretation is {name} ({0}), which this decoder does not read",
        name = photometric_name(*.0)
    )]
    Photometric(u32),
    /// A depth or a number of samples this decoder does not read for the interpretation.
    #[error(
        "a TIFF of {samples} samples a pixel at {bits} bits a sample under PhotometricInterpretation \
         {photometric}, which this decoder does not read"
    )]
    Depth {
        /// `PhotometricInterpretation`.
        photometric: u32,
        /// `SamplesPerPixel`.
        samples: u32,
        /// `BitsPerSample`'s first value.
        bits: u32,
    },
    /// An image stored in tiles.
    #[error("a TIFF stored in tiles, which this decoder does not read")]
    Tiled,
    /// `PlanarConfiguration` 2.
    #[error(
        "a TIFF stored in separate planes (PlanarConfiguration 2), which this decoder does not read"
    )]
    Planar,
    /// `FillOrder` 2.
    #[error(
        "a TIFF whose bits fill each byte from its low end (FillOrder 2), which this decoder does not read"
    )]
    FillOrder,
    /// A `SampleFormat` other than unsigned integers.
    #[error("a TIFF whose samples are of SampleFormat {0}, which this decoder does not read")]
    SampleFormat(u32),
    /// Extra samples, alpha among them.
    #[error("a TIFF with extra samples a pixel (ExtraSamples), which this decoder does not read")]
    ExtraSamples,
    /// A `Predictor` other than 1 and 2, or 2 where no compression differences.
    #[error("a TIFF whose Predictor is {0}, which this decoder does not read")]
    Predictor(u32),
    /// A width or height of zero.
    #[error("a TIFF {0} by {1} pixels, which is no image")]
    Size(u32, u32),
    /// An `Orientation` that is none of the eight.
    #[error("a TIFF whose Orientation is {0}, which is none of the eight TIFF 6.0 states")]
    Orientation(u32),
    /// More pixels than the caller's bound.
    #[error("a TIFF of {0} by {1} pixels, past the bound")]
    TooLarge(u32, u32),
    /// Fewer strips than the rows need, or offsets and byte counts that do not pair.
    #[error("a TIFF whose strips do not cover its rows")]
    Strips,
    /// A strip lies outside the data.
    #[error("a TIFF whose strip {0} lies outside its data")]
    StripOutside(usize),
    /// A strip's compressed data did not decode, or decoded short of its rows.
    #[error("a TIFF whose strip {0} did not decode to its rows")]
    Undecoded(usize),
    /// A palette image's `ColorMap` is not `3 * 2**BitsPerSample` values.
    #[error("a TIFF whose ColorMap is not three times two to the power of its bits a sample")]
    ColorMap,
}

/// The scheme a `Compression` code names, for a decline (TIFF 6.0 and its supplements).
fn compression_name(code: u32) -> &'static str {
    match code {
        2 => "CCITT modified Huffman",
        3 => "CCITT T.4",
        4 => "CCITT T.6",
        6 => "the old JPEG of section 22",
        7 => "JPEG",
        _ => "no scheme TIFF 6.0 names",
    }
}

/// The interpretation a `PhotometricInterpretation` code names, for a decline.
fn photometric_name(code: u32) -> &'static str {
    match code {
        4 => "transparency mask",
        5 => "separated (CMYK)",
        6 => "YCbCr",
        8 => "CIELab",
        _ => "no interpretation TIFF 6.0 names",
    }
}

/// The byte order the header states.
#[derive(Debug, Clone, Copy)]
enum Order {
    /// `II`: least significant byte first.
    Little,
    /// `MM`: most significant byte first.
    Big,
}

impl Order {
    /// The `SHORT` at `at`.
    fn u16_at(self, bytes: &[u8], at: usize) -> Option<u16> {
        let &[a, b] = bytes.get(at..at.checked_add(2)?)? else {
            return None;
        };
        Some(match self {
            Self::Little => u16::from_le_bytes([a, b]),
            Self::Big => u16::from_be_bytes([a, b]),
        })
    }

    /// The `LONG` at `at`.
    fn u32_at(self, bytes: &[u8], at: usize) -> Option<u32> {
        let &[a, b, c, d] = bytes.get(at..at.checked_add(4)?)? else {
            return None;
        };
        Some(match self {
            Self::Little => u32::from_le_bytes([a, b, c, d]),
            Self::Big => u32::from_be_bytes([a, b, c, d]),
        })
    }
}

/// Reads one value of a field's type at an offset.
type ReadValue = fn(Order, &[u8], usize) -> Option<u32>;

/// The first IFD's entries, read against the data they point into.
struct Directory<'a> {
    bytes: &'a [u8],
    order: Order,
    /// Each entry's offset in `bytes`.
    entries: Vec<usize>,
}

impl Directory<'_> {
    /// The entry for `tag`: its field type, count, and the offset of its values.
    fn entry(&self, tag: u16) -> Result<Option<(u16, u32, usize)>, TiffError> {
        let Some(&at) = self
            .entries
            .iter()
            .find(|&&at| self.order.u16_at(self.bytes, at) == Some(tag))
        else {
            return Ok(None);
        };
        let field_type = self
            .order
            .u16_at(self.bytes, at.saturating_add(2))
            .ok_or(TiffError::Directory)?;
        let count = self
            .order
            .u32_at(self.bytes, at.saturating_add(4))
            .ok_or(TiffError::Directory)?;
        let size: u64 = match field_type {
            1 => 1,
            3 => 2,
            4 => 4,
            5 => 8,
            // Any other type is none this module reads a field in.
            _ => return Ok(Some((field_type, count, 0))),
        };
        let length = size.saturating_mul(u64::from(count));
        // Values that fit in four bytes are in the entry itself (section 2).
        let values = if length <= 4 {
            at.saturating_add(8)
        } else {
            let offset = self
                .order
                .u32_at(self.bytes, at.saturating_add(8))
                .ok_or(TiffError::Directory)?;
            usize::try_from(offset).map_err(|_| TiffError::Directory)?
        };
        let end = u64::try_from(values)
            .map_err(|_| TiffError::Directory)?
            .saturating_add(length);
        if usize::try_from(end).map_or(true, |end| end > self.bytes.len()) {
            return Err(TiffError::Directory);
        }
        Ok(Some((field_type, count, values)))
    }

    /// The unsigned integers `tag` states — `BYTE`, `SHORT` or `LONG` — or `None` where it is
    /// absent.
    fn integers(&self, tag: u16, name: &'static str) -> Result<Option<Vec<u32>>, TiffError> {
        let Some((field_type, count, at)) = self.entry(tag)? else {
            return Ok(None);
        };
        let (size, read): (usize, ReadValue) = match field_type {
            1 => (1, |_, bytes, at| bytes.get(at).copied().map(u32::from)),
            3 => (2, |order, bytes, at| order.u16_at(bytes, at).map(u32::from)),
            4 => (4, |order, bytes, at| order.u32_at(bytes, at)),
            _ => return Err(TiffError::Field(name)),
        };
        // `entry` checked that all `count` values lie in the data, so the vector is no longer
        // than the data is.
        (0..usize::try_from(count).map_err(|_| TiffError::Field(name))?)
            .map(|index| {
                read(
                    self.order,
                    self.bytes,
                    at.saturating_add(index.saturating_mul(size)),
                )
                .ok_or(TiffError::Directory)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }

    /// The one unsigned integer `tag` states, `default` where it is absent.
    fn integer(&self, tag: u16, name: &'static str, default: u32) -> Result<u32, TiffError> {
        match self.integers(tag, name)?.as_deref() {
            None => Ok(default),
            Some(&[value]) => Ok(value),
            Some(_) => Err(TiffError::Field(name)),
        }
    }

    /// The one `RATIONAL` `tag` states, as a number, or `None` where it is absent or states a
    /// zero denominator.
    fn rational(&self, tag: u16) -> Result<Option<f64>, TiffError> {
        let Some((field_type, count, at)) = self.entry(tag)? else {
            return Ok(None);
        };
        if field_type != 5 || count != 1 {
            return Ok(None);
        }
        let numerator = self.order.u32_at(self.bytes, at);
        let denominator = self.order.u32_at(self.bytes, at.saturating_add(4));
        Ok(match (numerator, denominator) {
            (Some(numerator), Some(denominator)) if denominator > 0 => {
                Some(f64::from(numerator) / f64::from(denominator))
            }
            _ => None,
        })
    }
}

/// How a pixel's samples become a colour.
enum Colour {
    /// One sample, 0 white (`WhiteIsZero`) or 0 black (`BlackIsZero`).
    Grey { white_is_zero: bool },
    /// Three samples of eight bits.
    Rgb,
    /// One sample, an index into `ColorMap`'s entries, each brought to eight bits.
    Palette(Vec<[u8; 3]>),
}

/// Decodes `bytes`, a whole TIFF file, to no more than `max_pixels` pixels.
///
/// # Errors
///
/// [`TiffError`]: a compression, interpretation, depth or arrangement not read, a malformed
/// directory, an image past the bound, or strips that end early or do not decode.
pub fn decode(bytes: &[u8], max_pixels: u64) -> Result<Tiff, TiffError> {
    decode_counting(bytes, max_pixels, &mut 0)
}

/// [`decode`], `taken` holding the pixels it made room for, whether or not it then
/// finished; zero where the header alone refused the file.
///
/// # Errors
///
/// [`decode`]'s.
pub(crate) fn decode_counting(
    bytes: &[u8],
    max_pixels: u64,
    taken: &mut u64,
) -> Result<Tiff, TiffError> {
    let order = match bytes.get(..2) {
        Some(b"II") => Order::Little,
        Some(b"MM") => Order::Big,
        _ => return Err(TiffError::NotTiff),
    };
    if order.u16_at(bytes, 2) != Some(42) {
        return Err(TiffError::NotTiff);
    }
    let first = order.u32_at(bytes, 4).ok_or(TiffError::NotTiff)?;
    let first = usize::try_from(first).map_err(|_| TiffError::Directory)?;
    let count = order.u16_at(bytes, first).ok_or(TiffError::Directory)?;
    let entries: Vec<usize> = (0..usize::from(count))
        .map(|index| {
            first
                .saturating_add(2)
                .saturating_add(index.saturating_mul(12))
        })
        .collect();
    if entries
        .last()
        .is_some_and(|&last| last.saturating_add(12) > bytes.len())
    {
        return Err(TiffError::Directory);
    }
    let directory = Directory {
        bytes,
        order,
        entries,
    };

    let width = directory
        .integer(256, "ImageWidth", 0)
        .and_then(|w| (w > 0).then_some(w).ok_or(TiffError::Missing("ImageWidth")))?;
    let height = directory.integer(257, "ImageLength", 0).and_then(|h| {
        (h > 0)
            .then_some(h)
            .ok_or(TiffError::Missing("ImageLength"))
    })?;
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    if pixels > max_pixels {
        return Err(TiffError::TooLarge(width, height));
    }
    let Layout {
        colour,
        compression,
        predictor,
        samples,
        bits,
    } = layout(&directory)?;
    let orientation = directory.integer(274, "Orientation", 1)?;
    if !(1..=8).contains(&orientation) {
        return Err(TiffError::Orientation(orientation));
    }

    // `samples` is 1 or 3 and `bits` at most 8, so a row's bits are at most 24 times its width.
    let row_bytes = u64::from(width)
        .saturating_mul(u64::from(samples.saturating_mul(bits)))
        .div_ceil(8);
    let (rows_per_strip, strips_usize, offsets, counts) = strips(&directory, height)?;

    let reserved = usize::try_from(pixels.saturating_mul(4))
        .map_err(|_| TiffError::TooLarge(width, height))?;
    *taken = pixels;
    let mut rgba = Vec::with_capacity(reserved);
    let strip_bound = usize::try_from(row_bytes.saturating_mul(u64::from(rows_per_strip)))
        .map_err(|_| TiffError::TooLarge(width, height))?;
    let row_len = usize::try_from(row_bytes).map_err(|_| TiffError::TooLarge(width, height))?;
    for (index, (&offset, &count)) in offsets.iter().zip(&counts).take(strips_usize).enumerate() {
        let first_row = u32::try_from(index)
            .map_err(|_| TiffError::Strips)?
            .saturating_mul(rows_per_strip);
        let rows = rows_per_strip.min(height.saturating_sub(first_row));
        let needed = row_len.saturating_mul(usize::try_from(rows).map_err(|_| TiffError::Strips)?);
        let start = usize::try_from(offset).map_err(|_| TiffError::StripOutside(index))?;
        let end = start
            .checked_add(usize::try_from(count).map_err(|_| TiffError::StripOutside(index))?)
            .ok_or(TiffError::StripOutside(index))?;
        let stored = bytes
            .get(start..end)
            .ok_or(TiffError::StripOutside(index))?;
        let strip = unpacked(stored, compression, strip_bound, needed)
            .ok_or(TiffError::Undecoded(index))?;
        let strip = if predictor == 2 {
            undifferenced(&strip, samples, bits, width).ok_or(TiffError::Undecoded(index))?
        } else {
            strip
        };
        // `row_len` is at least one byte, since the width and the bits a pixel are.
        for row in strip.chunks_exact(row_len.max(1)) {
            pixel_row(row, width, bits, &colour, &mut rgba);
        }
    }

    let stored = Tiff {
        width,
        height,
        rgba,
        resolution: resolution(&directory)?,
    };
    Ok(turned(stored, orientation))
}

/// `stored`, its pixels in the order the file stores them, as `orientation` lays them out (TIFF
/// 6.0 section 8): 2 is mirrored left to right, 3 turned by 180 degrees, 4 mirrored top to
/// bottom; from 5 on the stored rows are the picture's columns.
fn turned(stored: Tiff, orientation: u32) -> Tiff {
    if orientation == 1 {
        return stored;
    }
    // Whether the first stored row and column lie at the end of the axis they count along.
    let row_from_end = matches!(orientation, 3 | 4 | 6 | 7);
    let column_from_end = matches!(orientation, 2 | 3 | 7 | 8);
    let on_side = orientation >= 5;
    let (across, down) = (stored.width, stored.height);
    let (width, height) = if on_side {
        (down, across)
    } else {
        (across, down)
    };
    let pixels = stored.rgba.as_chunks::<4>().0;
    let mut rgba = Vec::with_capacity(stored.rgba.len());
    for y in 0..height {
        for x in 0..width {
            let (row, column) = if on_side { (x, y) } else { (y, x) };
            let from_end = |at: u32, count: u32| count.saturating_sub(at).saturating_sub(1);
            let row = if row_from_end {
                from_end(row, down)
            } else {
                row
            };
            let column = if column_from_end {
                from_end(column, across)
            } else {
                column
            };
            let at = u64::from(row)
                .saturating_mul(u64::from(across))
                .saturating_add(u64::from(column));
            // not a repair: the strips cover every row (`strips`), so every pixel is stored.
            let pixel = usize::try_from(at)
                .ok()
                .and_then(|at| pixels.get(at))
                .copied()
                .unwrap_or_default();
            rgba.extend(pixel);
        }
    }
    Tiff {
        width,
        height,
        rgba,
        resolution: stored
            .resolution
            .map(|(x, y)| if on_side { (y, x) } else { (x, y) }),
    }
}

/// `RowsPerStrip`, no more than the image's rows (its default, `2**32 - 1`, is the whole image in
/// one strip), the strips the rows need, and each strip's offset and byte count.
fn strips(
    directory: &Directory<'_>,
    height: u32,
) -> Result<(u32, usize, Vec<u32>, Vec<u32>), TiffError> {
    let stated = directory.integer(278, "RowsPerStrip", u32::MAX)?;
    if stated == 0 {
        return Err(TiffError::Field("RowsPerStrip"));
    }
    let rows_per_strip = stated.min(height);
    let strips = usize::try_from(height.div_ceil(rows_per_strip)).map_err(|_| TiffError::Strips)?;
    let offsets = directory
        .integers(273, "StripOffsets")?
        .ok_or(TiffError::Missing("StripOffsets"))?;
    let counts = directory
        .integers(279, "StripByteCounts")?
        .ok_or(TiffError::Missing("StripByteCounts"))?;
    if offsets.len() != counts.len() || offsets.len() < strips {
        return Err(TiffError::Strips);
    }
    Ok((rows_per_strip, strips, offsets, counts))
}

/// How the image's samples are stored and what they mean, from the fields that say so.
struct Layout {
    colour: Colour,
    compression: u32,
    predictor: u32,
    samples: u32,
    bits: u32,
}

/// Reads the arrangement, compression, depth and interpretation, declining what this decoder does
/// not read.
fn layout(directory: &Directory<'_>) -> Result<Layout, TiffError> {
    if directory.entry(322)?.is_some() || directory.entry(324)?.is_some() {
        return Err(TiffError::Tiled);
    }
    if directory.integer(284, "PlanarConfiguration", 1)? != 1 {
        return Err(TiffError::Planar);
    }
    if directory.integer(266, "FillOrder", 1)? != 1 {
        return Err(TiffError::FillOrder);
    }
    if let Some(formats) = directory.integers(339, "SampleFormat")?
        && let Some(&format) = formats.iter().find(|&&format| format != 1)
    {
        return Err(TiffError::SampleFormat(format));
    }
    if directory.entry(338)?.is_some() {
        return Err(TiffError::ExtraSamples);
    }
    let compression = directory.integer(259, "Compression", 1)?;
    if !matches!(compression, 1 | 5 | 8 | 32773 | 32946) {
        return Err(TiffError::Compression(compression));
    }
    let predictor = directory.integer(317, "Predictor", 1)?;
    match (predictor, compression) {
        (1, _) | (2, 5 | 8 | 32946) => {}
        _ => return Err(TiffError::Predictor(predictor)),
    }

    let samples = directory.integer(277, "SamplesPerPixel", 1)?;
    let bits = match directory.integers(258, "BitsPerSample")?.as_deref() {
        None => 1,
        Some(&[first, ref rest @ ..]) if rest.iter().all(|&other| other == first) => first,
        Some(_) => return Err(TiffError::Field("BitsPerSample")),
    };
    let photometric = directory
        .integer(262, "PhotometricInterpretation", u32::MAX)
        .and_then(|p| {
            (p != u32::MAX)
                .then_some(p)
                .ok_or(TiffError::Missing("PhotometricInterpretation"))
        })?;
    let depth = TiffError::Depth {
        photometric,
        samples,
        bits,
    };
    let colour = match (photometric, samples, bits) {
        (0 | 1, 1, 1 | 2 | 4 | 8) => Colour::Grey {
            white_is_zero: photometric == 0,
        },
        (2, 3, 8) => Colour::Rgb,
        (3, 1, 1 | 2 | 4 | 8) => Colour::Palette(colour_map(directory, bits)?),
        (0..=3, _, _) => return Err(depth),
        _ => return Err(TiffError::Photometric(photometric)),
    };

    Ok(Layout {
        colour,
        compression,
        predictor,
        samples,
        bits,
    })
}

/// A strip's stored bytes brought to its rows' bytes, `needed` of them: copied where it is not
/// compressed, decoded where it is, each decoder held to `bound` bytes. `None` where the data
/// does not decode, decodes short of `needed`, or stops before its end-of-information code.
fn unpacked(stored: &[u8], compression: u32, bound: usize, needed: usize) -> Option<Vec<u8>> {
    let limits = Limits {
        max_stream_len: bound,
        ..Limits::DEFAULT
    };
    let mut decoded = match compression {
        1 => stored.get(..needed)?.to_vec(),
        32773 => pack_bits(stored, needed)?,
        _ => {
            let name: &[u8] = if compression == 5 {
                b"LZWDecode"
            } else {
                b"FlateDecode"
            };
            // A strip cut short of its end-of-information code, or one decoding past `bound`,
            // is refused whole rather than drawn as far as it goes.
            // not a repair: a refusal, which the caller says as `TiffError::Undecoded`.
            let decoded = filter::decode_reported(name, stored, None, limits).ok()?;
            if decoded.damage.is_some() {
                return None;
            }
            decoded.data.to_vec()
        }
    };
    if decoded.len() < needed {
        return None;
    }
    // A last strip a writer filled to `RowsPerStrip` rows carries rows past the image's end.
    decoded.truncate(needed);
    Some(decoded)
}

/// Section 14's horizontal differencing undone, row by row: §7.4.4.4's TIFF predictor, the same
/// definition.
fn undifferenced(strip: &[u8], samples: u32, bits: u32, width: u32) -> Option<Vec<u8>> {
    // not a repair: a `u32` that a `usize` cannot hold is refused, as `TiffError::Undecoded`.
    let samples = usize::try_from(samples).ok()?;
    // not a repair: the same refusal.
    let bits = usize::try_from(bits).ok()?;
    // not a repair: the same refusal.
    let width = usize::try_from(width).ok()?;
    Some(filter::apply_predictor(strip, 2, samples, bits, width)?.to_vec())
}

/// TIFF 6.0 section 9's `PackBits`, decoded until `needed` bytes: a header byte `n` from 0 to 127
/// copies the next `n + 1` bytes, from -1 to -127 repeats the next byte `1 - n` times, and -128 is
/// a no-operation. `None` where the data ends first.
fn pack_bits(stored: &[u8], needed: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(needed);
    let mut rest = stored;
    while out.len() < needed {
        let (&header, after) = rest.split_first()?;
        let header = i8::from_ne_bytes([header]);
        rest = match header {
            0..=127 => {
                let length = usize::from(header.unsigned_abs()).saturating_add(1);
                let literal = after.get(..length)?;
                out.extend_from_slice(literal);
                after.get(length..)?
            }
            -127..=-1 => {
                let (&byte, after) = after.split_first()?;
                let length = usize::from(header.unsigned_abs()).saturating_add(1);
                out.extend(std::iter::repeat_n(byte, length));
                after
            }
            _ => after,
        };
    }
    out.truncate(needed);
    Some(out)
}

/// A palette image's `ColorMap`, its sixteen-bit values brought to eight bits.
fn colour_map(directory: &Directory<'_>, bits: u32) -> Result<Vec<[u8; 3]>, TiffError> {
    let values = directory
        .integers(320, "ColorMap")?
        .ok_or(TiffError::Missing("ColorMap"))?;
    // `bits` is at most 8 here, so the table has at most 256 entries.
    let entries = 1_usize.checked_shl(bits).ok_or(TiffError::ColorMap)?;
    // Each entry is a `SHORT`, 0 to 65535; a larger value is no intensity section 5 defines.
    if values.len() != entries.saturating_mul(3) || values.iter().any(|&value| value > 65535) {
        return Err(TiffError::ColorMap);
    }
    let (red, rest) = values.split_at(entries);
    let (green, blue) = rest.split_at(entries);
    // 65535 is the maximum intensity, so 65535 / 257 = 255 is the eight-bit maximum.
    // not a repair: every value is at most 65535 (checked above), so the quotient fits a byte.
    let eight = |value: u32| u8::try_from(value / 257).unwrap_or(u8::MAX);
    Ok(red
        .iter()
        .zip(green)
        .zip(blue)
        .map(|((&r, &g), &b)| [eight(r), eight(g), eight(b)])
        .collect())
}

/// One row of `width` pixels appended to `rgba`.
fn pixel_row(row: &[u8], width: u32, bits: u32, colour: &Colour, rgba: &mut Vec<u8>) {
    if let Colour::Rgb = colour {
        rgba.extend(
            row.as_chunks::<3>()
                .0
                .iter()
                // not a repair: a `u32` fits a `usize` on every target this program builds for.
                .take(usize::try_from(width).unwrap_or(usize::MAX))
                .flat_map(|&[red, green, blue]| [red, green, blue, 255]),
        );
        return;
    }
    // `bits` is 1, 2, 4 or 8 here (`decode` declines the rest), so each shift is under 8 and the
    // scale takes a sample's maximum to 255.
    let (shifts, mask, scale): (&[u32], u8, u8) = match bits {
        1 => (&[7, 6, 5, 4, 3, 2, 1, 0], 0b1, 255),
        2 => (&[6, 4, 2, 0], 0b11, 85),
        4 => (&[4, 0], 0b1111, 17),
        _ => (&[0], 0xFF, 1),
    };
    let samples = row.iter().flat_map(|&byte| {
        shifts
            .iter()
            .map(move |&shift| byte.wrapping_shr(shift) & mask)
    });
    for (sample, _) in samples.zip(0..width) {
        let [red, green, blue] = match colour {
            Colour::Grey { white_is_zero } => {
                // `sample <= mask`, so the product is at most 255.
                let level = sample.wrapping_mul(scale);
                // `!level` is 255 - level: `WhiteIsZero` makes 0 white.
                let level = if *white_is_zero { !level } else { level };
                [level, level, level]
            }
            // A `ColorMap` has `2**bits` entries (`colour_map`), so every sample names one.
            // not a repair: the default is never reached.
            Colour::Palette(table) => table.get(usize::from(sample)).copied().unwrap_or_default(),
            Colour::Rgb => [0, 0, 0],
        };
        rgba.extend([red, green, blue, 255]);
    }
}

/// Samples an inch, where both resolutions are positive and `ResolutionUnit` is 2 (inches,
/// the default) or 3 (centimetres); unit 1 states no absolute unit.
fn resolution(directory: &Directory<'_>) -> Result<Option<(f64, f64)>, TiffError> {
    let per_inch = match directory.integer(296, "ResolutionUnit", 2)? {
        2 => 1.0,
        3 => 2.54,
        _ => return Ok(None),
    };
    let across = directory.rational(282)?;
    let down = directory.rational(283)?;
    Ok(match (across, down) {
        (Some(across), Some(down)) if across > 0.0 && down > 0.0 => {
            Some((across * per_inch, down * per_inch))
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests;
