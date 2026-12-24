//! What a `ui`'s `barcode` says about the symbol it draws (XFA 3.3 pages 611–622): its type, how
//! its data is serialised, and the module and legend properties chapter 12 places it by. What is
//! read, with its page:
//!
//! - `type`, matched without regard to case (page 616), as written;
//! - `charEncoding` (pages 611–612), as written, matched without regard to case where it is used,
//!   and `dataPrep` (pages 613–614), `none` or `flateCompress`;
//! - `checksum` (pages 612–613), `none` where absent;
//! - `moduleWidth` and `moduleHeight` (pages 614–615), kept absent where absent, because pages
//!   432–436 fit a symbol to its field exactly where the template states neither; `dataLength`
//!   (page 613);
//! - `wideNarrowRatio` (pages 621–622), `wide[:narrow]`, 3 where absent;
//! - `textLocation` (pages 615–616), `below` where absent, and `printCheckDigit` (page 615);
//! - `errorCorrectionLevel`, `dataRowCount`, `dataColumnCount`, `rowColumnRatio` and `truncate`
//!   (pages 613–616), the two-dimensional properties.
//!
//! `startChar`, `endChar`, `upsMode` and `encrypt` are not read: page 440's table allows no start
//! or end character to a symbology this program draws, `upsMode` is `upsMaxicode`'s, and
//! encryption is a submission's (page 426), not a drawing's.

use xfa_barcode::Checksum;

use crate::xml::Element;

use super::super::Noted;
use super::super::geometry::measurement;
use super::super::note;

/// How the data is prepared before it is written as a barcode: `dataPrep` (pages 613–614).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataPrep {
    /// `none`, the default: the data as supplied.
    #[default]
    Unprepared,
    /// `flateCompress`: a two-byte header, 129 and 1, then the data compressed by RFC 1951's
    /// Flate with no predictor.
    FlateCompress,
}

/// Where the human-readable legend lies: `textLocation` (pages 615–616).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextLocation {
    /// `below`, the default.
    #[default]
    Below,
    /// `above`.
    Above,
    /// `belowEmbedded`: the text's baseline on the bars' bottom.
    BelowEmbedded,
    /// `aboveEmbedded`: the text's top on the bars' top.
    AboveEmbedded,
    /// `none`: no legend.
    Hidden,
}

/// A `ui`'s `barcode` element (pages 611–622).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Barcode {
    /// `type`, as written; page 616 makes it mandatory and case-insensitive.
    pub kind: String,
    /// `charEncoding`, as written; `None` where absent, which page 424 serialises as UTF-8.
    pub char_encoding: Option<String>,
    /// `dataPrep`.
    pub data_prep: DataPrep,
    /// `checksum`; `none` where absent or not a keyword of page 613, the last of which is noted.
    pub checksum: Checksum,
    /// `moduleWidth` in points, where stated.
    pub module_width: Option<f64>,
    /// `moduleHeight` in points, where stated.
    pub module_height: Option<f64>,
    /// `dataLength`, where stated as a whole number.
    pub data_length: Option<u32>,
    /// `wideNarrowRatio` as one number, the wide over the narrow (page 622); 3 where absent.
    pub wide_narrow_ratio: f64,
    /// `textLocation`.
    pub text_location: TextLocation,
    /// `printCheckDigit`.
    pub print_check_digit: bool,
    /// `errorCorrectionLevel`, where stated as a whole number.
    pub error_correction_level: Option<u32>,
    /// `dataRowCount`, where stated as a whole number.
    pub data_row_count: Option<u32>,
    /// `dataColumnCount`, where stated as a whole number.
    pub data_column_count: Option<u32>,
    /// `rowColumnRatio`, where stated, read by `wideNarrowRatio`'s grammar.
    pub row_column_ratio: Option<f64>,
    /// `truncate`.
    pub truncate: bool,
}

impl Barcode {
    /// Reads the `barcode` element `element`.
    pub(crate) fn of(element: &Element, noted: &mut Vec<Noted>) -> Self {
        let stated = |name: &str| {
            element
                .attribute(name)
                .map(str::trim)
                .filter(|value| !value.is_empty())
        };
        let mut whole = |name: &str| {
            let value = stated(name)?;
            let read = value.parse::<u32>().ok();
            if read.is_none() {
                note(noted, Noted::AttributeUnusable);
            }
            read
        };
        let data_length = whole("dataLength");
        let error_correction_level = whole("errorCorrectionLevel");
        let data_row_count = whole("dataRowCount");
        let data_column_count = whole("dataColumnCount");
        let mut length = |name: &str| {
            let value = stated(name)?;
            let read = measurement(value).filter(|&length| length > 0.0);
            if read.is_none() {
                note(noted, Noted::AttributeUnusable);
            }
            read
        };
        let module_width = length("moduleWidth");
        let module_height = length("moduleHeight");
        let mut proportion = |name: &str| {
            let value = stated(name)?;
            let read = ratio(value);
            if read.is_none() {
                note(noted, Noted::AttributeUnusable);
            }
            read
        };
        // Page 622: the ratio is 3:1 where the template states none.
        // not a repair: page 622 states the default.
        let wide_narrow_ratio = proportion("wideNarrowRatio").unwrap_or(3.0);
        let row_column_ratio = proportion("rowColumnRatio");
        let mut flag = |name: &str| match stated(name) {
            None | Some("0") => false,
            Some("1") => true,
            Some(_) => {
                note(noted, Noted::AttributeUnusable);
                false
            }
        };
        let print_check_digit = flag("printCheckDigit");
        let truncate = flag("truncate");
        let mut word = |name: &str, table: &[&str]| match stated(name) {
            None => 0,
            Some(value) => table
                .iter()
                .position(|word| *word == value)
                .unwrap_or_else(|| {
                    note(noted, Noted::AttributeUnusable);
                    0
                }),
        };
        let data_prep = match word("dataPrep", &["none", "flateCompress"]) {
            1 => DataPrep::FlateCompress,
            _ => DataPrep::Unprepared,
        };
        let text_location = match word(
            "textLocation",
            &["below", "above", "aboveEmbedded", "belowEmbedded", "none"],
        ) {
            1 => TextLocation::Above,
            2 => TextLocation::AboveEmbedded,
            3 => TextLocation::BelowEmbedded,
            4 => TextLocation::Hidden,
            _ => TextLocation::Below,
        };
        // Page 613 names `none` the default, and a keyword it does not list is noted.
        let checksum = stated("checksum").map_or(Checksum::None, |keyword| {
            Checksum::from_keyword(keyword).unwrap_or_else(|| {
                note(noted, Noted::AttributeUnusable);
                Checksum::None
            })
        });
        Self {
            // not a repair: page 616 makes `type` mandatory; an absent one is carried empty, and
            //   the layout refuses it as a type XFA 3.3 does not define.
            kind: stated("type").unwrap_or_default().to_owned(),
            char_encoding: stated("charEncoding").map(str::to_owned),
            data_prep,
            checksum,
            module_width,
            module_height,
            data_length,
            wide_narrow_ratio,
            text_location,
            print_check_digit,
            error_correction_level,
            data_row_count,
            data_column_count,
            row_column_ratio,
            truncate,
        }
    }
}

/// A ratio as page 622 writes one, `wide[:narrow]`, each a positive number and the second 1
/// where absent: `2.5:1`, `2.5` and `5:2` are the same ratio.
fn ratio(text: &str) -> Option<f64> {
    let (wide, narrow) = match text.split_once(':') {
        Some((wide, narrow)) => (wide, Some(narrow)),
        None => (text, None),
    };
    // not a repair: a number that does not read is no ratio, and the caller notes it.
    let positive = |text: &str| {
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value > 0.0)
    };
    let wide = positive(wide)?;
    // not a repair: page 622, an absent denominator is 1.
    let narrow = match narrow {
        Some(narrow) => positive(narrow)?,
        None => 1.0,
    };
    Some(wide / narrow)
}
