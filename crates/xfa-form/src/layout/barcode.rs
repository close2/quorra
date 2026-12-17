//! A barcode field's symbol, encoded by `xfa_barcode` and placed in its widget (XFA 3.3 chapter
//! 12, pages 418–444, and the `barcode` reference, pages 611–622). What each step does, with its
//! page:
//!
//! - **the data is serialised** (page 424): a two-dimensional symbol takes bytes, the value
//!   written by `charEncoding` (pages 611–612) — UTF-8 where it states none — and then, where
//!   `dataPrep` asks, compressed behind page 614's two-byte header; a linear symbol takes the
//!   characters themselves, its character set being a subset of ASCII (page 436), and refuses
//!   `flateCompress`, which page 614 makes an error for a type that cannot carry arbitrary bytes;
//! - **a linear symbol's narrow bar** (pages 432–436 and 615) is `moduleWidth` where stated; else
//!   the width that fits `dataLength` characters to the widget's width; else the width that fits
//!   the symbol itself to it; and 0.25 mm where the widget has no width. A width the layout
//!   computes is held to page 440's limits for the type, a stated one refused outside them by
//!   `xfa_barcode`; the wide bar is `wideNarrowRatio` times it (page 622);
//! - **its bars' height** (pages 434–435 and 614) is `moduleHeight` where stated; else the
//!   widget's height less the legend's line, no less than page 440's least height; and 5 mm where
//!   the widget has no height;
//! - **its legend** (pages 430–431 and 615–616) is the value, in the field's font, centred on the
//!   symbol above or below its bars; an embedded place is read as the plain one, which page 616
//!   allows where the type has no embedded region and Code 39 has none; `printCheckDigit` is not
//!   read, page 440 ticking it for no type drawn here;
//! - **a two-dimensional symbol's module** (pages 437–438, 442–443 and 615) is `moduleWidth` where
//!   stated; else the largest that fits the symbol to the widget; and 0.25 mm where the widget has
//!   no size. Data Matrix's modules are square (page 442); a PDF417 row is `moduleHeight` where
//!   stated, else it fills the widget's height, never less than ISO/IEC 15438's three modules;
//!   PDF417's matrix is `dataRowCount` by `dataColumnCount`, else `rowColumnRatio`'s, else the
//!   column count the widget's width holds at a stated module width, else the one whose shape is
//!   nearest the widget's (page 438: "the XFA processor picks legal row and column counts");
//! - **where it lies**: at the top-left corner of the region the widget's margin leaves.
//!
//! **Choices where the pages state nothing** (CLAUDE.md principle 5; the ADR of this slice argues
//! each): the symbol's corner; the bars' colour, the field's font colour, which its legend takes
//! by page 734; UTF-16 and UCS-2 serialised big-endian with no byte-order mark, as page 424 writes
//! UTF-8 with none; `none`, the operating system's ambient encoding, serialised as UTF-8 on every
//! system; a two-dimensional symbol drawn without a legend, since neither of its standards
//! defines one and page 430 says most such types support none; and page 614's 5 mm module height
//! for a two-dimensional symbol not applied to PDF417's rows, since pages 432–433 fit the rows to
//! the field and page 437 makes such a height a function of the width. A field with no value
//! draws no symbol.

use std::io::Write as _;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use xfa_barcode::{Checksum, Matrix, Refusal, Symbology, code39, pdf417};

use super::{LineMetrics, Rect, TextRun};
use crate::template::{Barcode, DataPrep, Font, Rgb, TextLocation};

/// Points in a millimetre (page 37).
const MM: f64 = 72.0 / 25.4;
/// Page 615's default module width, and page 435's where the field states no width.
const DEFAULT_MODULE: f64 = 0.25 * MM;
/// Page 435's module height where neither it nor the field's height is stated.
const DEFAULT_HEIGHT: f64 = 5.0 * MM;

/// A barcode as placed: its symbol's dark bars and modules, or why it is not drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedBarcode {
    /// The rectangles to fill, in the layout's coordinates, or the refusal that stands in their
    /// place.
    pub symbol: Result<Vec<Rect>, BarcodeRefusal>,
    /// The colour the bars are filled in: the field's font colour.
    pub colour: Rgb,
}

/// Why a barcode field's symbol is not drawn, each said by name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BarcodeRefusal {
    /// The symbology refused the data, the checksum or the geometry, or is not built.
    #[error("{0}")]
    Symbol(Refusal),
    /// A `type` XFA 3.3's list does not define: a custom type, whose result page 419 leaves to
    /// the application.
    #[error("the barcode type {0:?} is not one XFA 3.3 defines, and custom types are not drawn")]
    Undefined(String),
    /// A `charEncoding` this program does not serialise (pages 611–612).
    #[error("the barcode's character encoding {0:?} is not one this program serialises")]
    Encoding(String),
    /// A character the `charEncoding` cannot serialise.
    #[error("the character encoding {encoding:?} cannot serialise the character {character:?}")]
    Unserialisable {
        /// The encoding, as written.
        encoding: String,
        /// The character.
        character: char,
    },
    /// `flateCompress` asked of a type that cannot encode arbitrary bytes (page 614).
    #[error("{0} cannot encode the compressed bytes dataPrep=\"flateCompress\" writes")]
    Binary(Symbology),
    /// The compressor's own failure, which writing into memory does not meet.
    #[error("the barcode's data could not be compressed: {0}")]
    Compression(String),
}

/// A barcode field's symbol before it is placed: the template's properties and the data,
/// serialised as its dimension takes it.
pub(super) struct Plan {
    barcode: Barcode,
    prepared: Result<(Symbology, Data), BarcodeRefusal>,
    /// The legend's text: the value, for a linear symbol.
    legend: Option<String>,
}

/// The data as its symbol takes it.
enum Data {
    /// A linear symbol, encoded already: it does not depend on the widget's size.
    Linear(xfa_barcode::Linear),
    /// A two-dimensional symbol's bytes, encoded once the widget's size chooses its matrix.
    Bytes(Vec<u8>),
}

impl Plan {
    /// The plan for `barcode` showing `value`.
    pub(super) fn new(barcode: &Barcode, value: &str) -> Self {
        let prepared = prepare(barcode, value);
        let legend = match &prepared {
            Ok((_, Data::Linear(_))) if barcode.text_location != TextLocation::Hidden => {
                Some(value.to_owned())
            }
            _ => None,
        };
        Self {
            barcode: barcode.clone(),
            prepared,
            legend,
        }
    }

    /// The symbol's natural size with its legend, at its stated or default module sizes: the
    /// size a widget with no `w` or `h` of its own grows to (pages 435 and 615).
    pub(super) fn natural(&self, line: LineMetrics) -> (f64, f64) {
        let placed = self.symbol(Rect::default(), line);
        match placed {
            Ok((_, band)) => {
                let legend = if self.legend.is_some() {
                    line.height()
                } else {
                    0.0
                };
                (band.w, band.h + legend)
            }
            Err(_) => (0.0, 0.0),
        }
    }

    /// The symbol placed in `region`, the widget's region less its margin, with its legend set
    /// in `font` measured by `advance`.
    pub(super) fn place(
        &self,
        region: Rect,
        font: &Font,
        line: LineMetrics,
        advance: impl Fn(&str) -> f64,
    ) -> (PlacedBarcode, Option<TextRun>) {
        let colour = font.colour;
        match self.symbol(region, line) {
            Ok((rects, bars)) => {
                let legend = self.legend.as_ref().map(|text| {
                    let width = advance(text);
                    // Page 431: the processor centres the legend in the space provided.
                    let x = bars.x + (bars.w - width) / 2.0;
                    let baseline = match self.barcode.text_location {
                        TextLocation::Above | TextLocation::AboveEmbedded => bars.y - line.descent,
                        _ => bars.bottom() + line.ascent,
                    };
                    TextRun {
                        text: text.clone(),
                        font: font.clone(),
                        x,
                        baseline,
                        advance: width,
                        decoration: super::Decoration::default(),
                        rule: None,
                        page_leader: None,
                        right_to_left: false,
                        neighbours: super::Neighbours::default(),
                    }
                });
                (
                    PlacedBarcode {
                        symbol: Ok(rects),
                        colour,
                    },
                    legend,
                )
            }
            Err(refusal) => (
                PlacedBarcode {
                    symbol: Err(refusal),
                    colour,
                },
                None,
            ),
        }
    }

    /// The symbol's rectangles in `region`, and the band its bars occupy; a region with no size
    /// places it at its natural size.
    fn symbol(&self, region: Rect, line: LineMetrics) -> Result<(Vec<Rect>, Rect), BarcodeRefusal> {
        let (symbology, data) = self.prepared.as_ref().map_err(Clone::clone)?;
        let legend = if self.legend.is_some() {
            line.height()
        } else {
            0.0
        };
        match data {
            Data::Linear(symbol) => linear(&self.barcode, *symbology, symbol, region, legend),
            Data::Bytes(bytes) => matrix(&self.barcode, *symbology, bytes, region),
        }
    }
}

/// The symbology `barcode` types, and `value` as it takes it (page 424).
fn prepare(barcode: &Barcode, value: &str) -> Result<(Symbology, Data), BarcodeRefusal> {
    let symbology = Symbology::from_type(&barcode.kind)
        .ok_or_else(|| BarcodeRefusal::Undefined(barcode.kind.clone()))?;
    if !symbology.is_built() {
        return Err(BarcodeRefusal::Symbol(Refusal::NotBuilt(symbology)));
    }
    if code39::serves(symbology) {
        if barcode.data_prep == DataPrep::FlateCompress {
            return Err(BarcodeRefusal::Binary(symbology));
        }
        // not a repair: page 613 lists the keywords; one it does not list is refused below as
        //   the symbology's checksum refusal would refuse it, `none` standing for the check.
        let checksum = Checksum::from_keyword(&barcode.checksum).unwrap_or(Checksum::None);
        let symbol =
            xfa_barcode::encode(symbology, checksum, value).map_err(BarcodeRefusal::Symbol)?;
        return Ok((symbology, Data::Linear(symbol)));
    }
    let bytes = serialised(value, barcode.char_encoding.as_deref())?;
    let bytes = match barcode.data_prep {
        DataPrep::Unprepared => bytes,
        DataPrep::FlateCompress => compressed(&bytes)?,
    };
    Ok((symbology, Data::Bytes(bytes)))
}

/// `value` serialised by `encoding` (pages 424 and 611–612), the name matched without regard to
/// case; UTF-8 where none is stated.
fn serialised(value: &str, encoding: Option<&str>) -> Result<Vec<u8>, BarcodeRefusal> {
    let Some(encoding) = encoding else {
        return Ok(value.as_bytes().to_vec());
    };
    let unserialisable = |character| BarcodeRefusal::Unserialisable {
        encoding: encoding.to_owned(),
        character,
    };
    let lower = encoding.to_ascii_lowercase();
    match lower.as_str() {
        // `none`: the ambient encoding, which this program takes as UTF-8 everywhere.
        "utf-8" | "none" => Ok(value.as_bytes().to_vec()),
        "utf-16" => Ok(value.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        "ucs-2" => {
            let mut bytes = Vec::with_capacity(value.len().saturating_mul(2));
            for character in value.chars() {
                let unit =
                    u16::try_from(u32::from(character)).map_err(|_| unserialisable(character))?;
                bytes.extend(unit.to_be_bytes());
            }
            Ok(bytes)
        }
        "iso-8859-1" => value
            .chars()
            .map(|character| u8::try_from(character).map_err(|_| unserialisable(character)))
            .collect(),
        _ => Err(BarcodeRefusal::Encoding(encoding.to_owned())),
    }
}

/// `bytes` behind page 614's header, 129 then 1, compressed by RFC 1951 with no predictor.
fn compressed(bytes: &[u8]) -> Result<Vec<u8>, BarcodeRefusal> {
    let failed = |error: std::io::Error| BarcodeRefusal::Compression(error.to_string());
    let mut encoder = DeflateEncoder::new(vec![0x81, 0x01], Compression::default());
    encoder.write_all(bytes).map_err(failed)?;
    encoder.finish().map_err(failed)
}

/// A count as a length: every count here is a symbol's modules, rows or characters, far below
/// 2^32, so the conversion is exact.
fn float(count: usize) -> f64 {
    // not a repair: no count reaches the saturation, which only keeps the conversion total.
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// A linear `symbol` of `symbology` placed in `region` with a legend `legend` tall (pages
/// 432–436, 440 and 614–615): its bars, and the band they occupy.
fn linear(
    barcode: &Barcode,
    symbology: Symbology,
    symbol: &xfa_barcode::Linear,
    region: Rect,
    legend: f64,
) -> Result<(Vec<Rect>, Rect), BarcodeRefusal> {
    let ratio = barcode.wide_narrow_ratio;
    // Page 440: the least narrow width and the least height, in millimetres, by type.
    let (least_width, least_height) = if symbology.name() == "logmars" {
        (0.125, 0.125)
    } else {
        (0.191, 5.0)
    };
    let geometry = |narrow_mm| {
        code39::Geometry { narrow_mm, ratio }
            .check(symbology)
            .map_err(BarcodeRefusal::Symbol)
    };
    let narrow = if let Some(stated) = barcode.module_width {
        geometry(stated / MM)?;
        stated
    } else {
        let (narrows, wides) = symbol.elements.iter().fold((0.0, 0.0), |(n, w), element| {
            if element.wide {
                (n, w + 1.0)
            } else {
                (n + 1.0, w)
            }
        });
        // Page 436: `dataLength` counts the data's characters alone; the framing, the start and
        // stop delimiters and the check character, is the symbol's own, and each Code 39
        // character is six narrow elements, three wide ones and a narrow gap.
        let units = match barcode.data_length {
            Some(length) => {
                let check = symbology.name() != "logmars" && barcode.checksum == "auto";
                let characters = f64::from(length) + if check { 3.0 } else { 2.0 };
                characters * (6.0 + 3.0 * ratio) + (characters - 1.0)
            }
            None => narrows + wides * ratio,
        };
        // not a repair: page 434, the type's range limits how far a fitted symbol grows or
        //   shrinks, and page 433 lets it pass its field.
        let fitted = if region.w > 0.0 && units > 0.0 {
            (region.w / units).clamp(least_width * MM, 1.25 * MM)
        } else {
            DEFAULT_MODULE
        };
        geometry(fitted / MM)?;
        fitted
    };
    let height = match barcode.module_height {
        Some(stated) => stated,
        None if region.h > 0.0 => (region.h - legend).max(least_height * MM),
        None => DEFAULT_HEIGHT,
    };
    let top = match barcode.text_location {
        TextLocation::Above | TextLocation::AboveEmbedded => region.y + legend,
        TextLocation::Below | TextLocation::BelowEmbedded | TextLocation::Hidden => region.y,
    };
    let bars = symbol
        .bars(narrow, ratio)
        .into_iter()
        .map(|bar| Rect {
            x: region.x + bar.x,
            y: top,
            w: bar.width,
            h: height,
        })
        .collect();
    let band = Rect {
        x: region.x,
        y: top,
        w: symbol.width(narrow, ratio),
        h: height,
    };
    Ok((bars, band))
}

/// A two-dimensional symbol of `symbology` for `bytes`, placed in `region` (pages 437–438 and
/// 442–443): its dark modules, and the band they occupy.
fn matrix(
    barcode: &Barcode,
    symbology: Symbology,
    bytes: &[u8],
    region: Rect,
) -> Result<(Vec<Rect>, Rect), BarcodeRefusal> {
    let sized = region.w > 0.0 && region.h > 0.0;
    let refused = BarcodeRefusal::Symbol;
    if symbology.name() != "pdf417" {
        // Data Matrix: square modules, the matrix fixed by the payload (page 442).
        let symbol = xfa_barcode::encode_matrix(symbology, bytes, pdf417::Options::default())
            .map_err(refused)?;
        let module = match barcode.module_width {
            Some(stated) => stated,
            None if sized => (region.w / float(symbol.width)).min(region.h / float(symbol.height)),
            None => DEFAULT_MODULE,
        };
        return Ok(modules(&symbol, region, module, module));
    }
    let compact = barcode.truncate;
    // The start pattern, two row indicators and the stop pattern, or for Compact PDF417 the start,
    // one indicator and the one-module stop (ISO/IEC 15438 clause 5.11 and Annex G).
    let overhead = if compact { 35.0 } else { 69.0 };
    let options = |shape| pdf417::Options {
        // not a repair: a level past 255 is past 8, which the encoder refuses by name.
        level: barcode
            .error_correction_level
            .map(|level| u8::try_from(level).unwrap_or(u8::MAX)),
        shape,
        compact,
    };
    // not a repair: a count past `usize` is past ISO/IEC 15438's 90 rows and 30 columns, which the
    //   encoder refuses by name.
    let count = |count: u32| usize::try_from(count).unwrap_or(usize::MAX);
    let shape = match (
        barcode.data_row_count,
        barcode.data_column_count,
        barcode.row_column_ratio,
        barcode.module_width,
    ) {
        (Some(rows), Some(columns), ..) => pdf417::Shape::Fixed {
            rows: count(rows),
            columns: count(columns),
        },
        (.., Some(ratio), _) => pdf417::Shape::Ratio(ratio),
        // Page 438: the field's width at the stated module width holds so many columns.
        (.., Some(module)) if region.w > 0.0 => {
            let fits = |columns: &usize| (17.0 * float(*columns) + overhead) * module <= region.w;
            // not a repair: a widget narrower than one column takes one, and the symbol passes
            //   it, as page 433 lets a barcode pass its field.
            pdf417::Shape::Columns((1..=30).rev().find(fits).unwrap_or(1))
        }
        _ if sized => nearest(bytes, region, overhead, &options)?,
        _ => pdf417::Shape::Square,
    };
    let (symbol, layout) = pdf417::encode(bytes, options(shape)).map_err(refused)?;
    let rows = float(layout.rows);
    let row = float(pdf417::ROW_HEIGHT);
    let module = match barcode.module_width {
        Some(stated) => stated,
        None if sized => (region.w / float(symbol.width)).min(region.h / (rows * row)),
        None => DEFAULT_MODULE,
    };
    // ISO/IEC 15438 clause 5.8.2: a row is at least three modules high.
    let height = match barcode.module_height {
        Some(stated) => stated,
        None if sized => (region.h / rows).max(row * module),
        None => row * module,
    };
    Ok(modules(&symbol, region, module, height / row))
}

/// PDF417's column count whose symbol, at the least row height, is nearest `region`'s shape
/// (page 438), its data columns tried from 1 to 30 (ISO/IEC 15438 clause 5.2.1).
fn nearest(
    bytes: &[u8],
    region: Rect,
    overhead: f64,
    options: &impl Fn(pdf417::Shape) -> pdf417::Options,
) -> Result<pdf417::Shape, BarcodeRefusal> {
    let wanted = (region.h / region.w).ln();
    let mut best: Option<(f64, usize)> = None;
    let mut first_refusal = None;
    for columns in 1..=30 {
        match pdf417::codewords(bytes, options(pdf417::Shape::Columns(columns))) {
            Ok((_, layout)) => {
                let height = float(layout.rows) * float(pdf417::ROW_HEIGHT);
                let width = 17.0 * float(columns) + overhead;
                let distance = ((height / width).ln() - wanted).abs();
                if best.is_none_or(|(kept, _)| distance < kept) {
                    best = Some((distance, columns));
                }
            }
            Err(refusal) => {
                first_refusal.get_or_insert(refusal);
            }
        }
    }
    match (best, first_refusal) {
        (Some((_, columns)), _) => Ok(pdf417::Shape::Columns(columns)),
        (None, Some(refusal)) => Err(BarcodeRefusal::Symbol(refusal)),
        (None, None) => Ok(pdf417::Shape::Square),
    }
}

/// The dark modules of `symbol` as rectangles from `region`'s corner, each module `across` wide
/// and `down` tall: a row's adjacent dark modules make one rectangle, and a row the same as the
/// one above it lengthens that row's rectangles. The band the symbol occupies is returned beside.
fn modules(symbol: &Matrix, region: Rect, across: f64, down: f64) -> (Vec<Rect>, Rect) {
    let mut rects: Vec<Rect> = Vec::new();
    let mut above: Vec<(usize, usize)> = Vec::new();
    let mut from = 0;
    for row in 0..symbol.height {
        let mut runs = Vec::new();
        let mut start = None;
        for column in 0..=symbol.width {
            match (symbol.is_dark(row, column), start) {
                (true, None) => start = Some(column),
                (false, Some(begun)) => {
                    runs.push((begun, column));
                    start = None;
                }
                _ => {}
            }
        }
        if row > 0 && runs == above {
            for rect in rects.iter_mut().skip(from) {
                rect.h += down;
            }
            continue;
        }
        from = rects.len();
        let y = region.y + float(row) * down;
        rects.extend(runs.iter().map(|&(begun, ended)| Rect {
            x: region.x + float(begun) * across,
            y,
            w: float(ended.saturating_sub(begun)) * across,
            h: down,
        }));
        above = runs;
    }
    let band = Rect {
        x: region.x,
        y: region.y,
        w: float(symbol.width) * across,
        h: float(symbol.height) * down,
    };
    (rects, band)
}

#[cfg(test)]
mod tests {
    //! The serialisation of a two-dimensional symbol's data (pages 424 and 611–614), each
    //! expected byte derived from the page named or from the module's stated choice.

    use std::io::Read as _;

    use flate2::read::DeflateDecoder;

    use super::{BarcodeRefusal, compressed, serialised};

    /// Page 424: UTF-8 without a byte-order mark where `charEncoding` states none; page 611
    /// matches the name without regard to case.
    #[test]
    fn utf_8_is_the_default_and_names_match_in_any_case() {
        assert_eq!(serialised("é", None), Ok(vec![0xC3, 0xA9]));
        assert_eq!(serialised("é", Some("utf-8")), Ok(vec![0xC3, 0xA9]));
        assert_eq!(serialised("é", Some("Iso-8859-1")), Ok(vec![0xE9]));
    }

    /// Page 612's UTF-16 and UCS-2, big-endian with no byte-order mark (the module's choice); UCS-2
    /// holds no character past the Basic Multilingual Plane.
    #[test]
    fn utf_16_and_ucs_2_are_big_endian_and_ucs_2_stops_at_the_plane() {
        assert_eq!(
            serialised("A\u{1F600}", Some("UTF-16")),
            Ok(vec![0x00, 0x41, 0xD8, 0x3D, 0xDE, 0x00])
        );
        assert_eq!(serialised("A", Some("UCS-2")), Ok(vec![0x00, 0x41]));
        assert_eq!(
            serialised("\u{1F600}", Some("UCS-2")),
            Err(BarcodeRefusal::Unserialisable {
                encoding: "UCS-2".to_owned(),
                character: '\u{1F600}',
            })
        );
    }

    /// Page 614: `flateCompress` writes 129, then 1, then RFC 1951's Flate of the data.
    #[test]
    fn flate_compress_writes_its_header_and_then_the_deflated_data() {
        let data = b"The quick brown fox jumps over the lazy dog.".repeat(4);
        let written = compressed(&data).expect("compresses");
        assert_eq!(written.get(..2), Some(&[0x81, 0x01][..]));
        let mut inflated = Vec::new();
        DeflateDecoder::new(written.get(2..).expect("a body"))
            .read_to_end(&mut inflated)
            .expect("inflates");
        assert_eq!(inflated, data);
    }
}
