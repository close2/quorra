//! A Windows bitmap (BMP) decoded into straight RGBA: the format an XFA `image` names
//! `image/bmp`.
//!
//! **Why a BMP is read at all.** XFA 3.3 leaves the set of image formats to the processor (page
//! 1502, "The set of image formats supported by an XFA processor is application dependent") and
//! names the formats its producer's products handle "in all image contexts": "\[JPEG\], \[PNG\],
//! \[TIFF\], \[GIF\] and \[BMP\]" (page 1234). Its own example of image data in the data DOM is a BMP
//! (page 147, Example 4.27), and Designer writes a template's embedded pictures as BMPs.
//!
//! **What defines the format.** XFA's bibliography says "Microsoft has never released a
//! specification for the Windows BMP format" and points at the structures Microsoft publishes
//! instead: "BITMAPFILEHEADER, BITMAPINFOHEADER, BITMAPV4HEADER and BITMAPV5HEADER". This module
//! reads them as Microsoft's `wingdi.h` documentation states them (all fields little-endian):
//!
//! - the file header's fourteen bytes: `bfType` (the two bytes `BM`), `bfSize`, two reserved
//!   words, and `bfOffBits`, the offset from the start of the file to the bitmap's bits;
//! - the information header after it, whose first field `biSize` is its own length — 40 for
//!   `BITMAPINFOHEADER` — then `biWidth`, `biHeight`, `biPlanes` (which must be 1), `biBitCount`,
//!   `biCompression`, `biSizeImage`, `biXPelsPerMeter`, `biYPelsPerMeter`, `biClrUsed` and
//!   `biClrImportant`;
//! - the colour table after the header, one `RGBQUAD` (blue, green, red, a reserved byte) an
//!   entry: `biClrUsed` entries, or for an indexed bitmap that states 0 as many as its bits
//!   address;
//! - the bits, one row a scan line, each row padded with zeros to a multiple of four bytes; a
//!   positive `biHeight` stores the bottom row first and a negative one the top row first; at 24
//!   bits a pixel each pixel is three bytes, blue, green and red; at 1, 4 and 8 bits each is an
//!   index into the colour table, the leftmost pixel in a byte's high-order bits.
//!
//! **What is decoded** is what the census's documents hold and what reading them needs
//! (ADR 8637): `BITMAPINFOHEADER`, uncompressed (`BI_RGB`), at 1, 4, 8 and 24 bits a pixel, in
//! either row order. Every other header, compression and depth is declined by its name in
//! [`BmpError`], never guessed at.
//!
//! **One repair.** Bitmaps Designer embeds in templates state `bfOffBits` 0, which would place
//! the bits on the file header itself. What follows their headers is the colour table and the
//! rows, the layout of a packed bitmap — Microsoft's `BITMAPINFO` followed by its bits, the form a
//! bitmap takes without a file header — so the bits are read where a packed bitmap's begin, after
//! the colour table, and [`Bitmap::offset_unstated`] says so for the caller to record (ADR 8638).
//!
//! **Budgets** (CLAUDE.md principle 3): no more than the caller's bound of pixels, and nothing
//! allocated before the rows are known to be in the data, so the output is never more than 32
//! times the input (1 bit a pixel into four bytes).

/// The file header's length: `BITMAPFILEHEADER`'s fourteen bytes.
const FILE_HEADER: u64 = 14;

/// `BITMAPINFOHEADER`'s `biSize`.
const INFO_HEADER: u32 = 40;

/// A decoded bitmap.
#[derive(Debug, Clone, PartialEq)]
pub struct Bitmap {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Straight RGBA, four bytes a pixel, the top row first; alpha is 255, since a `BI_RGB`
    /// bitmap has no alpha.
    pub rgba: Vec<u8>,
    /// Samples an inch across and down, where `biXPelsPerMeter` and `biYPelsPerMeter` both state
    /// a positive resolution.
    pub resolution: Option<(f64, f64)>,
    /// Whether the file header stated `bfOffBits` 0 and the bits were read after the colour
    /// table, where a packed bitmap's begin: a repair the caller records (ADR 8638).
    pub offset_unstated: bool,
}

/// Why a BMP was not decoded, each worded to follow "holds".
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BmpError {
    /// The data ends inside the file header or the information header.
    #[error("a BMP that ends inside its headers")]
    Headers,
    /// The data does not begin with `bfType`'s `BM`.
    #[error("data that does not begin with a BMP's BM")]
    NotBmp,
    /// An information header this decoder does not read.
    #[error(
        "a BMP whose information header is {0} bytes ({name}), which this decoder does not read",
        name = header_name(*.0)
    )]
    Header(u32),
    /// A `biPlanes` other than 1.
    #[error("a BMP of {0} planes, where biPlanes must be 1")]
    Planes(u16),
    /// A compression this decoder does not read.
    #[error(
        "a BMP compressed by {name} (biCompression {0}), which this decoder does not read",
        name = compression_name(*.0)
    )]
    Compression(u32),
    /// A pixel depth this decoder does not read.
    #[error("a BMP of {0} bits a pixel, which this decoder does not read")]
    Depth(u16),
    /// A width or height that is zero or negative where it may not be.
    #[error("a BMP {0} by {1} pixels, which is no image")]
    Size(i32, i32),
    /// More pixels than the caller's bound.
    #[error("a BMP of {0} by {1} pixels, past the bound")]
    TooLarge(u32, u32),
    /// An indexed bitmap whose `biClrUsed` is more than its bits address.
    #[error("a BMP whose colour table states {0} entries, more than {1} bits a pixel index")]
    Table(u32, u16),
    /// A stated `bfOffBits` inside the headers or the colour table.
    #[error("a BMP whose file header places its bits at byte {0}, inside its headers")]
    Offset(u32),
    /// The data ends before the colour table or the last row does.
    #[error("a BMP that ends before its last row")]
    Short,
    /// A pixel's index past the colour table.
    #[error("a BMP whose pixel index {0} names no entry of its {1}-entry colour table")]
    Index(u8, usize),
}

/// The structure a `biSize` names, for a decline.
fn header_name(size: u32) -> &'static str {
    match size {
        12 => "BITMAPCOREHEADER",
        108 => "BITMAPV4HEADER",
        124 => "BITMAPV5HEADER",
        _ => "no structure the format names",
    }
}

/// The constant a `biCompression` names, for a decline (`wingdi.h`'s values).
fn compression_name(code: u32) -> &'static str {
    match code {
        1 => "BI_RLE8",
        2 => "BI_RLE4",
        3 => "BI_BITFIELDS",
        4 => "BI_JPEG",
        5 => "BI_PNG",
        11 => "BI_CMYK",
        12 => "BI_CMYKRLE8",
        13 => "BI_CMYKRLE4",
        _ => "no constant the format names",
    }
}

/// The information header's fields this decoder reads.
struct Info {
    width: u32,
    height: u32,
    bottom_up: bool,
    depth: u16,
    table_entries: u32,
    resolution: Option<(f64, f64)>,
}

/// Decodes `bytes`, a whole BMP file, to no more than `max_pixels` pixels.
///
/// # Errors
///
/// [`BmpError`]: a header, compression or depth not read, a malformed header, a bitmap past the
/// bound, or data that ends early.
pub fn decode(bytes: &[u8], max_pixels: u64) -> Result<Bitmap, BmpError> {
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
) -> Result<Bitmap, BmpError> {
    let file = bytes.get(..14).ok_or(BmpError::Headers)?;
    if file.get(..2) != Some(b"BM".as_slice()) {
        return Err(BmpError::NotBmp);
    }
    let stated_offset = u32_at(file, 10).ok_or(BmpError::Headers)?;
    let info = info(bytes.get(14..).ok_or(BmpError::Headers)?, max_pixels)?;
    // The colour table follows the 40-byte header; its entries are four bytes each.
    let table_start = FILE_HEADER.saturating_add(u64::from(INFO_HEADER));
    let table_end = table_start.saturating_add(u64::from(info.table_entries).saturating_mul(4));
    let (offset, offset_unstated) = match stated_offset {
        0 => (table_end, true),
        stated if u64::from(stated) < table_end => return Err(BmpError::Offset(stated)),
        stated => (u64::from(stated), false),
    };
    let table = if info.depth <= 8 {
        palette(slice(bytes, table_start, table_end)?)
    } else {
        Vec::new()
    };
    // Each row is padded to a multiple of four bytes; the last row's padding is never read.
    let row_bits = u64::from(info.width).saturating_mul(u64::from(info.depth));
    let stride = row_bits.div_ceil(32).saturating_mul(4);
    let row_bytes = row_bits.div_ceil(8);
    let rows_end = offset
        .saturating_add(stride.saturating_mul(u64::from(info.height).saturating_sub(1)))
        .saturating_add(row_bytes);
    if usize::try_from(rows_end).map_or(true, |end| end > bytes.len()) {
        return Err(BmpError::Short);
    }
    // Four bytes a pixel, the pixels within `max_pixels` (`info`) and their rows inside the data.
    let pixels = u64::from(info.width).saturating_mul(u64::from(info.height));
    let reserved = usize::try_from(pixels.saturating_mul(4))
        .map_err(|_| BmpError::TooLarge(info.width, info.height))?;
    *taken = pixels;
    let mut rgba = Vec::with_capacity(reserved);
    for row in 0..info.height {
        let stored = if info.bottom_up {
            info.height.saturating_sub(1).saturating_sub(row)
        } else {
            row
        };
        let start = offset.saturating_add(stride.saturating_mul(u64::from(stored)));
        let bits = slice(bytes, start, start.saturating_add(row_bytes))?;
        if info.depth == 24 {
            rgba.extend(
                bits.as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|&[blue, green, red]| [red, green, blue, 255]),
            );
        } else {
            indexed_row(bits, info.width, info.depth, &table, &mut rgba)?;
        }
    }
    Ok(Bitmap {
        width: info.width,
        height: info.height,
        rgba,
        resolution: info.resolution,
        offset_unstated,
    })
}

/// Reads `BITMAPINFOHEADER` from `header`, declining what this decoder does not read.
fn info(header: &[u8], max_pixels: u64) -> Result<Info, BmpError> {
    let size = u32_at(header, 0).ok_or(BmpError::Headers)?;
    if size != INFO_HEADER {
        return Err(BmpError::Header(size));
    }
    let field = |at: usize| u32_at(header, at).ok_or(BmpError::Headers);
    let half = |at: usize| u16_at(header, at).ok_or(BmpError::Headers);
    // `biWidth` and `biHeight` are signed LONGs.
    let width = i32::from_le_bytes(field(4)?.to_le_bytes());
    let height = i32::from_le_bytes(field(8)?.to_le_bytes());
    let planes = half(12)?;
    let depth = half(14)?;
    let compression = field(16)?;
    let per_metre = (
        i32::from_le_bytes(field(24)?.to_le_bytes()),
        i32::from_le_bytes(field(28)?.to_le_bytes()),
    );
    let colours_used = field(32)?;
    if planes != 1 {
        return Err(BmpError::Planes(planes));
    }
    if compression != 0 {
        return Err(BmpError::Compression(compression));
    }
    if !matches!(depth, 1 | 4 | 8 | 24) {
        return Err(BmpError::Depth(depth));
    }
    let (Ok(across), false) = (u32::try_from(width), height == 0) else {
        return Err(BmpError::Size(width, height));
    };
    if across == 0 {
        return Err(BmpError::Size(width, height));
    }
    let down = height.unsigned_abs();
    if u64::from(across).saturating_mul(u64::from(down)) > max_pixels {
        return Err(BmpError::TooLarge(across, down));
    }
    let table_entries = if depth <= 8 {
        let addressed = 1_u32.wrapping_shl(u32::from(depth));
        match colours_used {
            0 => addressed,
            used if used > addressed => return Err(BmpError::Table(used, depth)),
            used => used,
        }
    } else {
        colours_used
    };
    let resolution = match per_metre {
        // A metre is 1000 / 25.4 inches.
        (x, y) if x > 0 && y > 0 => Some((f64::from(x) * 0.0254, f64::from(y) * 0.0254)),
        _ => None,
    };
    Ok(Info {
        width: across,
        height: down,
        bottom_up: height > 0,
        depth,
        table_entries,
        resolution,
    })
}

/// The colour table's entries, each `RGBQUAD`'s blue, green and red as RGB.
fn palette(table: &[u8]) -> Vec<[u8; 3]> {
    table
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[blue, green, red, _]| [red, green, blue])
        .collect()
}

/// One row of `width` indices of `depth` bits each, the leftmost in a byte's high-order bits,
/// appended to `rgba` through `table`.
fn indexed_row(
    bits: &[u8],
    width: u32,
    depth: u16,
    table: &[[u8; 3]],
    rgba: &mut Vec<u8>,
) -> Result<(), BmpError> {
    // `depth` is 1, 4 or 8 (`info` declines the rest), so each shift is under 8.
    let (shifts, mask): (&[u32], u8) = match depth {
        1 => (&[7, 6, 5, 4, 3, 2, 1, 0], 0b1),
        4 => (&[4, 0], 0b1111),
        _ => (&[0], 0xFF),
    };
    let indices = bits.iter().flat_map(|&byte| {
        shifts
            .iter()
            .map(move |&shift| byte.wrapping_shr(shift) & mask)
    });
    for (index, _) in indices.zip(0..width) {
        let [red, green, blue] = *table
            .get(usize::from(index))
            .ok_or(BmpError::Index(index, table.len()))?;
        rgba.extend([red, green, blue, 255]);
    }
    Ok(())
}

/// `bytes[start..end]`, or [`BmpError::Short`] where the data ends first.
fn slice(bytes: &[u8], start: u64, end: u64) -> Result<&[u8], BmpError> {
    let start = usize::try_from(start).map_err(|_| BmpError::Short)?;
    let end = usize::try_from(end).map_err(|_| BmpError::Short)?;
    bytes.get(start..end).ok_or(BmpError::Short)
}

/// The little-endian `DWORD` at `at`.
fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    let &[a, b, c, d] = bytes.get(at..end)? else {
        return None;
    };
    Some(u32::from_le_bytes([a, b, c, d]))
}

/// The little-endian `WORD` at `at`.
fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let end = at.checked_add(2)?;
    let &[a, b] = bytes.get(at..end)? else {
        return None;
    };
    Some(u16::from_le_bytes([a, b]))
}

#[cfg(test)]
mod tests;
