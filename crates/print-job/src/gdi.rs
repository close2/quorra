//! RFC 0017 section 3.8's GDI raster transport, `--raster --route gdi`: each sheet the oracle's
//! raster, cut into bands that GDI's `StretchDIBits` takes one call each, with every white band
//! left out, and the spool those calls make counted against `--max-spool` before anything is sent
//! (ADRs 5053 and 5054).
//!
//! **Two kinds of band, two jobs.** A sheet is *drawn* in ADR 4999's bands — full-width windows of
//! the sheet's own device grid, as many rows as [`Options::band_pixels`] holds — so no raster the
//! job draws is past the frame budget. Each drawn band is then *cut* into strips of [`STRIP_ROWS`]
//! rows, the band height RFC 0017 section 2.3's *GDI bands* column was measured at, and a strip is
//! what one `StretchDIBits` call sends:
//!
//! - a strip of white alone is not sent: the sheet is white where nothing is drawn on it;
//! - with [`Encoding::Png`] — a queue whose driver answers `CHECKPNGFORMAT` — a strip is a PNG of
//!   its RGB samples, `BI_PNG`;
//! - with [`Encoding::Uncompressed`], a strip whose every pixel is grey is eight bits a pixel over
//!   a palette of the 256 greys, and any other strip 24 bits a pixel, `BI_RGB`, its rows bottom-up
//!   and padded to four bytes as a device-independent bitmap's are.
//!
//! **The transport's bytes are one artefact** ([`write()`]'s stream), as an XPS package is: what
//! `--dry-run` writes, what [`read()`] reads back for check 3 on any system, and what
//! `print-windows` hands to GDI strip by strip. The stream is this tree's own container, stated
//! here because no standard names one for a sequence of `StretchDIBits` calls:
//!
//! ```text
//!   "QGDIBND1"  dpi (f32, 4 bytes)
//!   sheet:  1 (u32)  width px (u32)  height px (u32)
//!   strip:  2 (u32)  top row (u32)  BITMAPINFOHEADER (40 bytes)  palette  bits
//! ```
//!
//! every integer little-endian, a strip belonging to the sheet before it. The `BITMAPINFOHEADER` is
//! the one `StretchDIBits` is given, field for field
//! (<https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-bitmapinfoheader>).
//!
//! **The spool is counted, not guessed.** GDI records each call in the job's EMF spool as one
//! `EMR_STRETCHDIBITS` record, \[MS-EMF\] section 2.3.1.7: 80 bytes of fixed fields, then the
//! bitmap's header and colour table, then its bits. [`spool_bytes`] is that record's size, and a
//! job's spool is the sum over its strips — every byte of raster the spool holds, which is what
//! Microsoft's KB 919543 says multiplies. A stream past the budget stops being written the moment
//! its count passes it ([`GdiError::PastTheBudget`]), so the memory a refused job takes is the
//! budget's and never the whole job's.

use std::num::NonZeroU64;

use pdf_render::{
    DisplayList, MAX_EXTENT, Raster, RasterFormat, TargetSpec, Transform, whole_pixels,
};

use crate::xps::SheetToWrite;

/// The rows a strip holds: RFC 0017 section 2.3's *GDI bands* column was measured with bands of 64
/// rows, so white-skipping and grey detection are priced at that grain.
pub const STRIP_ROWS: u32 = 64;

/// The stream's first eight bytes.
const MAGIC: &[u8; 8] = b"QGDIBND1";

/// A sheet record's tag.
const SHEET: u32 = 1;

/// A strip record's tag.
const STRIP: u32 = 2;

/// `BITMAPINFOHEADER`'s size, its `biSize`.
const INFO_HEADER: u32 = 40;

/// `EMR_STRETCHDIBITS`' fixed fields, \[MS-EMF\] section 2.3.1.7: `Type`, `Size`, `Bounds`,
/// `xDest`, `yDest`, `xSrc`, `ySrc`, `cxSrc`, `cySrc`, `offBmiSrc`, `cbBmiSrc`, `offBitsSrc`,
/// `cbBitsSrc`, `UsageSrc`, `BitBltRasterOperation`, `cxDest` and `cyDest`.
const EMR_STRETCHDIBITS: u64 = 80;

/// `BI_RGB`: uncompressed samples.
const BI_RGB: u32 = 0;

/// `BI_PNG`: the bits are a PNG image, which a driver takes only where `CHECKPNGFORMAT` said so
/// (<https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-stretchdibits>).
const BI_PNG: u32 = 5;

/// How the strips' samples are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// A PNG a strip, `BI_PNG`: the queue's driver answered `CHECKPNGFORMAT` with yes.
    Png,
    /// Uncompressed samples, grey strips at eight bits: every queue takes them.
    Uncompressed,
}

/// One strip's samples, as `StretchDIBits` is given them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripFormat {
    /// A PNG image of the strip's RGB samples, `biCompression` `BI_PNG`, `biBitCount` 0.
    Png,
    /// 24 bits a pixel, blue, green, red, rows bottom-up and padded to four bytes.
    Rgb24,
    /// 8 bits a pixel over the palette of the 256 greys, rows bottom-up and padded to four bytes.
    Grey8,
}

/// What [`write()`] is asked.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// The resolution every sheet is drawn at, in dots per inch.
    pub dpi: f32,
    /// How the strips are sent.
    pub encoding: Encoding,
    /// The most pixels one drawn band may hold (ADR 4999); `None` draws a sheet whole.
    pub band_pixels: Option<NonZeroU64>,
    /// `--max-spool`: the spool, counted, past which nothing is sent.
    pub budget: NonZeroU64,
}

/// The stream [`write()`] wrote, and what it counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The transport's bytes.
    pub stream: Vec<u8>,
    /// The strips in it.
    pub strips: u64,
    /// The strips of white alone, left out.
    pub white: u64,
    /// The strips sent at eight bits a pixel.
    pub grey: u64,
    /// The bands the oracle drew.
    pub bands: u64,
    /// The spool the strips make: the sum of their `EMR_STRETCHDIBITS` records.
    pub spool: u64,
}

/// Why a stream was not written.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GdiError {
    /// A sheet names a page the job does not hold.
    #[error("sheet {sheet} places page {page}, which the job does not hold")]
    Placement {
        /// One-based.
        sheet: usize,
        /// Zero-based, as the sheet names it.
        page: usize,
    },
    /// A sheet's raster would be past [`MAX_EXTENT`] pixels a side.
    #[error(
        "sheet {sheet} is {width} by {height} points, past {MAX_EXTENT} pixels a side at this resolution"
    )]
    TooLarge {
        /// One-based.
        sheet: usize,
        /// In points.
        width: f32,
        /// In points.
        height: f32,
    },
    /// The oracle did not draw a band.
    #[error("sheet {sheet}: the oracle did not draw it: {reason}")]
    Raster {
        /// One-based.
        sheet: usize,
        /// The rasteriser's own words.
        reason: String,
    },
    /// A strip did not encode as PNG.
    #[error("a strip did not encode as PNG: {0}")]
    Png(String),
    /// The spool counted so far passed the budget: nothing is to be sent.
    #[error(
        "the GDI spool passes --max-spool: {counted} bytes counted by sheet {sheet} of {sheets}, \
         past {budget}"
    )]
    PastTheBudget {
        /// The spool counted when it passed the budget: a floor under the whole job's.
        counted: u64,
        /// The budget.
        budget: u64,
        /// The one-based sheet whose strip passed it.
        sheet: usize,
        /// The sheets in the job.
        sheets: usize,
    },
}

/// Why a stream did not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a GDI band stream: {0}")]
pub struct ReadError(pub String);

/// One strip of a stream, its bits borrowed from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StripRead<'a> {
    /// The sheet row of its first row, from the top.
    pub top: u32,
    /// Pixels across: the sheet's width.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// How its samples are sent.
    pub format: StripFormat,
    /// Its bits, `biSizeImage` of them.
    pub bits: &'a [u8],
}

/// One sheet of a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRead<'a> {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
    /// Its strips, top to bottom; a row in none of them is white.
    pub strips: Vec<StripRead<'a>>,
}

/// A stream, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Stream<'a> {
    /// The resolution its sheets were drawn at.
    pub dpi: f32,
    /// Its sheets, in order.
    pub sheets: Vec<SheetRead<'a>>,
}

impl StripRead<'_> {
    /// `biBitCount`.
    #[must_use]
    pub const fn bit_count(&self) -> u16 {
        match self.format {
            StripFormat::Png => 0,
            StripFormat::Rgb24 => 24,
            StripFormat::Grey8 => 8,
        }
    }

    /// `biCompression`.
    #[must_use]
    pub const fn compression(&self) -> u32 {
        match self.format {
            StripFormat::Png => BI_PNG,
            StripFormat::Rgb24 | StripFormat::Grey8 => BI_RGB,
        }
    }

    /// `biClrUsed`: the 256 greys for a grey strip, none otherwise.
    #[must_use]
    pub const fn colours_used(&self) -> u32 {
        match self.format {
            StripFormat::Grey8 => 256,
            StripFormat::Png | StripFormat::Rgb24 => 0,
        }
    }
}

/// A PNG of one white pixel, written as every PNG strip is, for a driver's `CHECKPNGFORMAT` to be
/// asked about the kind of image the job's strips are before any is drawn.
///
/// # Errors
///
/// [`GdiError::Png`] where the encoder refuses it.
pub fn png_sample() -> Result<Vec<u8>, GdiError> {
    crate::image::encode(1, 1, &[255, 255, 255, 255]).map_err(GdiError::Png)
}

/// The palette of a grey strip, as `RGBQUAD`s: blue, green, red and a reserved zero, grey `i` at
/// index `i`.
#[must_use]
pub fn grey_palette() -> Vec<u8> {
    (0..=255_u8)
        .flat_map(|grey| [grey, grey, grey, 0])
        .collect()
}

/// The spool one strip makes: its `EMR_STRETCHDIBITS` record, \[MS-EMF\] section 2.3.1.7 — the
/// fixed fields, the header, the colour table and the bits, the bits padded to four bytes as every
/// EMF record is.
#[must_use]
pub fn spool_bytes(strip: &StripRead<'_>) -> u64 {
    let bits = u64::try_from(strip.bits.len())
        .unwrap_or(u64::MAX)
        .next_multiple_of(4);
    EMR_STRETCHDIBITS
        .saturating_add(u64::from(INFO_HEADER))
        .saturating_add(u64::from(strip.colours_used()).saturating_mul(4))
        .saturating_add(bits)
}

/// A sheet's raster size at `scale` device pixels a point, each side rounded up so that the raster
/// holds the sheet, by the rounding a page is drawn with ([`whole_pixels`]).
fn sheet_pixels(size: (f32, f32), scale: f32) -> Option<(u32, u32)> {
    let extent = |points: f32| {
        let pixels = whole_pixels(points, scale);
        (pixels.is_finite() && pixels >= 1.0 && pixels <= f64::from(MAX_EXTENT)).then(|| {
            // Within 1..=2^24 by the test above, so the conversion is exact.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked to lie within 1..=MAX_EXTENT just above"
            )]
            let whole = pixels as u32;
            whole
        })
    };
    Some((extent(size.0)?, extent(size.1)?))
}

/// The rows a drawn band of a sheet `width` pixels across holds under `budget`: ADR 4999's
/// `budget / width`, at least one, and a whole number of strips where it holds one, so that a
/// strip never straddles two bands.
fn band_rows(width: u32, height: u32, budget: Option<NonZeroU64>) -> u32 {
    let Some(budget) = budget else {
        return height.max(1);
    };
    let rows = budget
        .get()
        .checked_div(u64::from(width))
        .unwrap_or(u64::MAX);
    let rows = u32::try_from(rows)
        .unwrap_or(u32::MAX)
        .clamp(1, height.max(1));
    if rows >= STRIP_ROWS && rows < height {
        rows.saturating_sub(rows % STRIP_ROWS)
    } else {
        rows
    }
}

/// A coordinate in device pixels, rounded down and held to `0..=limit`.
fn pixel_floor(value: f32, limit: u32) -> u32 {
    let value = f64::from(value).floor().clamp(0.0, f64::from(limit));
    // Clamped to 0..=limit just above, so the conversion is exact.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=limit just above"
    )]
    let whole = value as u32;
    whole
}

/// [`pixel_floor`], rounded up.
fn pixel_ceil(value: f32, limit: u32) -> u32 {
    let value = f64::from(value).ceil().clamp(0.0, f64::from(limit));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=limit just above"
    )]
    let whole = value as u32;
    whole
}

/// Writes `sheets` of `pages` as a GDI band stream, as `options` asks.
///
/// A sheet's device grid is the sheet at `options.dpi`, flipped about its top edge as a page's is
/// (`TargetSpec::for_page`); a page on it is placed as the XPS writer places it, its lower-left
/// corner at the cell's origin and scaled by the cell's scale (ADR 4869), and drawn by the oracle
/// in the window of the band that its cell covers, over the white of the paper.
///
/// # Errors
///
/// [`GdiError::PastTheBudget`] the moment the spool counted passes `options.budget`; the others
/// where a sheet cannot be drawn or a strip encoded.
pub fn write(
    pages: &[&DisplayList],
    sheets: &[SheetToWrite],
    options: &Options,
) -> Result<Written, GdiError> {
    let scale = options.dpi / 72.0;
    let mut written = Written {
        stream: MAGIC.to_vec(),
        strips: 0,
        white: 0,
        grey: 0,
        bands: 0,
        spool: 0,
    };
    written
        .stream
        .extend_from_slice(&options.dpi.to_bits().to_le_bytes());
    for (index, sheet) in sheets.iter().enumerate() {
        let number = index.saturating_add(1);
        let (width, height) = sheet_pixels(sheet.size, scale).ok_or(GdiError::TooLarge {
            sheet: number,
            width: sheet.size.0,
            height: sheet.size.1,
        })?;
        for word in [SHEET, width, height] {
            written.stream.extend_from_slice(&word.to_le_bytes());
        }
        let rows = band_rows(width, height, options.band_pixels);
        let mut top = 0_u32;
        while top < height {
            let bottom = top.saturating_add(rows).min(height);
            let band = draw_band(pages, sheet, number, (width, height), (top, bottom), scale)?;
            written.bands = written.bands.saturating_add(1);
            cut(
                &band,
                (width, top),
                (number, sheets.len()),
                options,
                &mut written,
            )?;
            top = bottom;
        }
    }
    Ok(written)
}

/// The oracle's RGBA of the sheet's rows `top..bottom`, every cell drawn in its window and
/// composited over white, so each pixel is opaque.
fn draw_band(
    pages: &[&DisplayList],
    sheet: &SheetToWrite,
    number: usize,
    (width, height): (u32, u32),
    (top, bottom): (u32, u32),
    scale: f32,
) -> Result<Vec<u8>, GdiError> {
    let rows = bottom.saturating_sub(top);
    let length = usize::try_from(u64::from(width).saturating_mul(u64::from(rows)))
        .unwrap_or(usize::MAX)
        .saturating_mul(4);
    let mut band = vec![255_u8; length];
    for cell in &sheet.cells {
        let list = pages.get(cell.page).ok_or(GdiError::Placement {
            sheet: number,
            page: cell.page,
        })?;
        // The cell's lower-left corner at its origin, the page scaled by its scale, then the
        // sheet's flip about its own top edge.
        let to_sheet = Transform::new(
            scale * cell.scale,
            0.0,
            0.0,
            -scale * cell.scale,
            scale * cell.origin.0,
            scale * (sheet.size.1 - cell.origin.1),
        );
        let left = pixel_floor(scale * cell.origin.0, width);
        let right = pixel_ceil(
            scale * (cell.origin.0 + cell.scale * list.page_size.width),
            width,
        );
        let cell_top = pixel_floor(
            scale * (sheet.size.1 - cell.origin.1 - cell.scale * list.page_size.height),
            height,
        );
        let cell_bottom = pixel_ceil(scale * (sheet.size.1 - cell.origin.1), height);
        let (from, to) = (cell_top.max(top), cell_bottom.min(bottom));
        if right <= left || to <= from {
            continue;
        }
        let window = render_cpu::Shown {
            left,
            top: from,
            width: right.saturating_sub(left),
            height: to.saturating_sub(from),
        };
        let raster = render_cpu::CpuRasterizer::new()
            .rasterize_window(
                list,
                TargetSpec {
                    width,
                    height,
                    transform: to_sheet,
                },
                window,
            )
            .map_err(|error| GdiError::Raster {
                sheet: number,
                reason: error.to_string(),
            })?;
        over_white(&raster, &mut band, width, (left, from.saturating_sub(top)));
    }
    Ok(band)
}

/// `raster` composited over white into `band`, a raster `width` pixels across, at `(left, row)`.
fn over_white(raster: &Raster, band: &mut [u8], width: u32, (left, row): (u32, u32)) {
    let stride = usize::try_from(width)
        .unwrap_or(usize::MAX)
        .saturating_mul(4);
    let across = usize::try_from(raster.width)
        .unwrap_or(usize::MAX)
        .saturating_mul(4);
    let start = usize::try_from(left)
        .unwrap_or(usize::MAX)
        .saturating_mul(4);
    let first = usize::try_from(row).unwrap_or(usize::MAX);
    for (at, source) in raster.data.chunks_exact(across.max(4)).enumerate() {
        let offset = first
            .saturating_add(at)
            .saturating_mul(stride)
            .saturating_add(start);
        let Some(target) = band.get_mut(offset..offset.saturating_add(across)) else {
            continue;
        };
        for (to, from) in target
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(source.as_chunks::<4>().0)
        {
            let alpha = u16::from(from[3]);
            let under = 255_u16.saturating_sub(alpha);
            for channel in 0..3 {
                // c·a + 255·(1 − a), rounded, in eight-bit levels: at most 255 · 255 + 127.
                let level = u16::from(from[channel])
                    .saturating_mul(alpha)
                    .saturating_add(255_u16.saturating_mul(under))
                    .saturating_add(127)
                    / 255;
                to[channel] = u8::try_from(level).unwrap_or(u8::MAX);
            }
            to[3] = 255;
        }
    }
}

/// Cuts `band`, a raster `width` pixels across whose first row is the sheet's `top`, into strips,
/// appending each that is not white to the stream; `sheet` is the one-based sheet of `sheets`.
fn cut(
    band: &[u8],
    (width, top): (u32, u32),
    (sheet, sheets): (usize, usize),
    options: &Options,
    written: &mut Written,
) -> Result<(), GdiError> {
    let stride = usize::try_from(width)
        .unwrap_or(usize::MAX)
        .saturating_mul(4);
    let per_strip = stride.saturating_mul(usize::try_from(STRIP_ROWS).unwrap_or(usize::MAX));
    for (at, strip) in band.chunks(per_strip.max(1)).enumerate() {
        let rows = u32::try_from(strip.len().checked_div(stride).unwrap_or(0)).unwrap_or(0);
        if rows == 0 {
            continue;
        }
        if strip.iter().all(|&level| level == 255) {
            written.white = written.white.saturating_add(1);
            continue;
        }
        let grey = strip
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]);
        let (format, bits) = match options.encoding {
            Encoding::Png => match crate::image::encode(width, rows, strip) {
                Ok(png) => (StripFormat::Png, png),
                Err(error) => return Err(GdiError::Png(error)),
            },
            Encoding::Uncompressed if grey => (StripFormat::Grey8, dib(strip, width, true)),
            Encoding::Uncompressed => (StripFormat::Rgb24, dib(strip, width, false)),
        };
        let strip_top = top.saturating_add(
            u32::try_from(at)
                .unwrap_or(u32::MAX)
                .saturating_mul(STRIP_ROWS),
        );
        let read = StripRead {
            top: strip_top,
            width,
            height: rows,
            format,
            bits: &bits,
        };
        written.spool = written.spool.saturating_add(spool_bytes(&read));
        if written.spool > options.budget.get() {
            return Err(GdiError::PastTheBudget {
                counted: written.spool,
                budget: options.budget.get(),
                sheet,
                sheets,
            });
        }
        if format == StripFormat::Grey8 {
            written.grey = written.grey.saturating_add(1);
        }
        written.strips = written.strips.saturating_add(1);
        append(&mut written.stream, &read, options.dpi);
    }
    Ok(())
}

/// A strip's RGBA as a device-independent bitmap's bits: rows bottom-up, each padded to four
/// bytes, at eight bits of grey or 24 of blue, green and red.
fn dib(strip: &[u8], width: u32, grey: bool) -> Vec<u8> {
    let across = usize::try_from(width).unwrap_or(usize::MAX);
    let row_bytes = if grey {
        across
    } else {
        across.saturating_mul(3)
    };
    let padded = row_bytes.next_multiple_of(4);
    let mut bits = Vec::with_capacity(
        padded.saturating_mul(
            strip
                .len()
                .checked_div(across.saturating_mul(4))
                .unwrap_or(0),
        ),
    );
    for row in strip.chunks_exact(across.saturating_mul(4).max(4)).rev() {
        for pixel in row.as_chunks::<4>().0 {
            if grey {
                bits.push(pixel[0]);
            } else {
                bits.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
            }
        }
        bits.resize(
            bits.len().saturating_add(padded.saturating_sub(row_bytes)),
            0,
        );
    }
    bits
}

/// One strip record: its tag, its top row, its `BITMAPINFOHEADER`, its palette and its bits.
fn append(stream: &mut Vec<u8>, strip: &StripRead<'_>, dpi: f32) {
    let per_metre = (f64::from(dpi) / 0.0254)
        .round()
        .clamp(0.0, f64::from(i32::MAX));
    // Clamped to 0..=i32::MAX just above.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to 0..=i32::MAX just above"
    )]
    let per_metre = per_metre as i32;
    for word in [STRIP, strip.top, INFO_HEADER] {
        stream.extend_from_slice(&word.to_le_bytes());
    }
    stream.extend_from_slice(&i32::try_from(strip.width).unwrap_or(i32::MAX).to_le_bytes());
    stream.extend_from_slice(
        &i32::try_from(strip.height)
            .unwrap_or(i32::MAX)
            .to_le_bytes(),
    );
    stream.extend_from_slice(&1_u16.to_le_bytes());
    stream.extend_from_slice(&strip.bit_count().to_le_bytes());
    stream.extend_from_slice(&strip.compression().to_le_bytes());
    stream.extend_from_slice(
        &u32::try_from(strip.bits.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    stream.extend_from_slice(&per_metre.to_le_bytes());
    stream.extend_from_slice(&per_metre.to_le_bytes());
    stream.extend_from_slice(&strip.colours_used().to_le_bytes());
    stream.extend_from_slice(&0_u32.to_le_bytes());
    if strip.format == StripFormat::Grey8 {
        stream.extend_from_slice(&grey_palette());
    }
    stream.extend_from_slice(strip.bits);
}

/// A little-endian reader over a stream, each read naming what it read on failure.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, count: usize, what: &str) -> Result<&'a [u8], ReadError> {
        let end = self.at.saturating_add(count);
        let taken = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| ReadError(format!("the stream ends inside {what}")))?;
        self.at = end;
        Ok(taken)
    }

    fn word(&mut self, what: &str) -> Result<u32, ReadError> {
        let bytes = self.take(4, what)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn half(&mut self, what: &str) -> Result<u16, ReadError> {
        let bytes = self.take(2, what)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }
}

/// Reads a stream [`write()`] wrote — only what it writes, as `xps::read` reads only the writer's
/// package (ADR 4428).
///
/// # Errors
///
/// A [`ReadError`] naming the first thing that is not what [`write()`] writes.
pub fn read(stream: &[u8]) -> Result<Stream<'_>, ReadError> {
    let mut cursor = Cursor {
        bytes: stream,
        at: 0,
    };
    if cursor.take(8, "the magic")? != MAGIC {
        return Err(ReadError("the magic is not QGDIBND1".to_owned()));
    }
    let dpi = f32::from_bits(cursor.word("the resolution")?);
    if !(dpi.is_finite() && dpi > 0.0) {
        return Err(ReadError(
            "the resolution is not finite and positive".to_owned(),
        ));
    }
    let mut sheets: Vec<SheetRead<'_>> = Vec::new();
    while cursor.at < stream.len() {
        match cursor.word("a record's tag")? {
            SHEET => {
                let width = cursor.word("a sheet's width")?;
                let height = cursor.word("a sheet's height")?;
                if width == 0
                    || height == 0
                    || i32::try_from(width).is_err()
                    || i32::try_from(height).is_err()
                {
                    return Err(ReadError(
                        "a sheet of no pixels or past i32::MAX".to_owned(),
                    ));
                }
                sheets.push(SheetRead {
                    width,
                    height,
                    strips: Vec::new(),
                });
            }
            STRIP => {
                let strip = read_strip(&mut cursor)?;
                let sheet = sheets
                    .last_mut()
                    .ok_or_else(|| ReadError("a strip before any sheet".to_owned()))?;
                if strip.width != sheet.width
                    || strip.height == 0
                    || strip
                        .top
                        .checked_add(strip.height)
                        .is_none_or(|bottom| bottom > sheet.height)
                {
                    return Err(ReadError(format!(
                        "a strip of {} by {} at row {} does not lie in its sheet of {} by {}",
                        strip.width, strip.height, strip.top, sheet.width, sheet.height
                    )));
                }
                sheet.strips.push(strip);
            }
            tag => return Err(ReadError(format!("a record tagged {tag}"))),
        }
    }
    Ok(Stream { dpi, sheets })
}

/// One strip record after its tag.
fn read_strip<'a>(cursor: &mut Cursor<'a>) -> Result<StripRead<'a>, ReadError> {
    let top = cursor.word("a strip's top row")?;
    if cursor.word("biSize")? != INFO_HEADER {
        return Err(ReadError("a biSize other than 40".to_owned()));
    }
    let width = cursor.word("biWidth")?;
    let height = cursor.word("biHeight")?;
    if i32::try_from(width).is_err() || i32::try_from(height).is_err() || width == 0 || height == 0
    {
        return Err(ReadError(
            "a strip of no rows or a negative size".to_owned(),
        ));
    }
    let planes = cursor.half("biPlanes")?;
    let bit_count = cursor.half("biBitCount")?;
    let compression = cursor.word("biCompression")?;
    let size = cursor.word("biSizeImage")?;
    cursor.take(8, "biXPelsPerMeter and biYPelsPerMeter")?;
    let colours = cursor.word("biClrUsed")?;
    cursor.take(4, "biClrImportant")?;
    let format = match (planes, bit_count, compression, colours) {
        (1, 0, BI_PNG, 0) => StripFormat::Png,
        (1, 24, BI_RGB, 0) => StripFormat::Rgb24,
        (1, 8, BI_RGB, 256) => StripFormat::Grey8,
        other => {
            return Err(ReadError(format!(
                "a header (planes, bits, compression, colours) of {other:?}"
            )));
        }
    };
    if format == StripFormat::Grey8 && cursor.take(1024, "the palette")? != grey_palette() {
        return Err(ReadError("a palette that is not the 256 greys".to_owned()));
    }
    let bits = cursor.take(
        usize::try_from(size).unwrap_or(usize::MAX),
        "a strip's bits",
    )?;
    let strip = StripRead {
        top,
        width,
        height,
        format,
        bits,
    };
    if let Some(expected) = row_bytes(&strip).map(|row| row.saturating_mul(height_of(&strip)))
        && expected != bits.len()
    {
        return Err(ReadError(format!(
            "a strip of {} bytes where its rows hold {expected}",
            bits.len()
        )));
    }
    Ok(strip)
}

/// An uncompressed strip's bytes a row, padded; `None` for a PNG strip.
fn row_bytes(strip: &StripRead<'_>) -> Option<usize> {
    let across = usize::try_from(strip.width).unwrap_or(usize::MAX);
    match strip.format {
        StripFormat::Png => None,
        StripFormat::Rgb24 => Some(across.saturating_mul(3).next_multiple_of(4)),
        StripFormat::Grey8 => Some(across.next_multiple_of(4)),
    }
}

fn height_of(strip: &StripRead<'_>) -> usize {
    usize::try_from(strip.height).unwrap_or(usize::MAX)
}

/// The sheet a stream's sheet records, as the RGBA raster a reader of the stream sees: white, and
/// each strip's samples where it lies.
///
/// # Errors
///
/// A [`ReadError`] where a PNG strip does not decode to the strip's size.
pub fn sheet_raster(sheet: &SheetRead<'_>) -> Result<Raster, ReadError> {
    let across = usize::try_from(sheet.width).unwrap_or(usize::MAX);
    let stride = across.saturating_mul(4);
    let mut data =
        vec![255_u8; stride.saturating_mul(usize::try_from(sheet.height).unwrap_or(usize::MAX))];
    for strip in &sheet.strips {
        let rows: Vec<Vec<u8>> = match (strip.format, row_bytes(strip)) {
            (StripFormat::Png, _) => {
                let budget = stride.saturating_mul(height_of(strip));
                let (width, height, rgba) = crate::image::decode(strip.bits, budget)
                    .map_err(|error| ReadError(format!("a PNG strip: {error}")))?;
                if (width, height) != (strip.width, strip.height) {
                    return Err(ReadError(format!(
                        "a PNG strip of {width} by {height} where its header says {} by {}",
                        strip.width, strip.height
                    )));
                }
                rgba.chunks_exact(stride.max(4))
                    .map(<[u8]>::to_vec)
                    .collect()
            }
            (format, Some(padded)) => strip
                .bits
                .chunks_exact(padded.max(1))
                .rev()
                .map(|row| {
                    if format == StripFormat::Grey8 {
                        row.iter()
                            .take(across)
                            .flat_map(|&grey| [grey, grey, grey, 255])
                            .collect()
                    } else {
                        row.as_chunks::<3>()
                            .0
                            .iter()
                            .take(across)
                            .flat_map(|bgr| [bgr[2], bgr[1], bgr[0], 255])
                            .collect()
                    }
                })
                .collect(),
            (_, None) => Vec::new(),
        };
        let first = usize::try_from(strip.top).unwrap_or(usize::MAX);
        for (at, row) in rows.iter().enumerate() {
            let offset = first.saturating_add(at).saturating_mul(stride);
            if let (Some(target), Some(source)) = (
                data.get_mut(offset..offset.saturating_add(stride)),
                row.get(..stride),
            ) {
                target.copy_from_slice(source);
            }
        }
    }
    Ok(Raster {
        width: sheet.width,
        height: sheet.height,
        format: RasterFormat::Rgba8,
        data,
    })
}
