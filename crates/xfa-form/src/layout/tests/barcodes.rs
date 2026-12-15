//! Barcode fields (XFA 3.3 chapter 12 and the `barcode` reference, pages 611–622): each symbol
//! encoded by `xfa_barcode`, each expected size derived from the page the test names. Every field
//! here lies at the content area's origin with no margin of its own, so its widget's region is
//! its extent.

use xfa_barcode::{Checksum, Refusal, Symbology, pdf417};

use super::super::{BarcodeRefusal, Rect};
use super::{laid, named, near};

/// Points in a millimetre (page 37).
const MM: f64 = 72.0 / 25.4;

/// The symbol of the field named `name` in a form whose body is `body`.
fn bars(body: &str, name: &str) -> Vec<Rect> {
    let (template, layout) = laid(body);
    let node = named(&template, &layout, name);
    let barcode = node.barcode.as_ref().expect("a barcode is placed");
    barcode.symbol.clone().expect("the symbol is drawn")
}

/// The refusal standing for the symbol of the field named `name`.
fn refused(body: &str, name: &str) -> BarcodeRefusal {
    let (template, layout) = laid(body);
    let node = named(&template, &layout, name);
    let barcode = node.barcode.as_ref().expect("a barcode is placed");
    barcode.symbol.clone().expect_err("the symbol is refused")
}

/// A Code 39 field `name` of `attributes` on the field and `barcode` on the barcode, showing
/// `value`, its font 10 points.
fn code39(name: &str, attributes: &str, barcode: &str, value: &str) -> String {
    format!(
        "<field name=\"{name}\" {attributes}><ui><barcode type=\"code3Of9\" {barcode}/></ui>\
         <font size=\"10pt\"/><value><text>{value}</text></value></field>"
    )
}

fn left(rects: &[Rect]) -> f64 {
    rects
        .iter()
        .map(|rect| rect.x)
        .fold(f64::INFINITY, f64::min)
}

fn right(rects: &[Rect]) -> f64 {
    rects.iter().map(|rect| rect.right()).fold(0.0, f64::max)
}

fn top(rects: &[Rect]) -> f64 {
    rects
        .iter()
        .map(|rect| rect.y)
        .fold(f64::INFINITY, f64::min)
}

fn bottom(rects: &[Rect]) -> f64 {
    rects.iter().map(|rect| rect.bottom()).fold(0.0, f64::max)
}

/// `*A*`: three Code 39 characters of six narrow and three wide elements, two narrow gaps
/// between them — 47 narrow widths at page 622's default ratio of 3 — and five bars each.
const A_UNITS: f64 = 47.0;

/// Page 615: a stated `moduleWidth` is the narrow bar's width, and page 622's default ratio, 3:1,
/// makes the wide bar three times it.
#[test]
fn a_stated_module_width_is_the_narrow_bar_and_the_wide_is_three_of_it() {
    let rects = bars(
        &code39(
            "B",
            "w=\"3in\" h=\"1in\"",
            "moduleWidth=\"1mm\" textLocation=\"none\"",
            "A",
        ),
        "B",
    );
    assert_eq!(rects.len(), 15);
    for rect in &rects {
        assert!(
            near(rect.w, MM) || near(rect.w, 3.0 * MM),
            "{rect:?} is neither 1 mm nor 3 mm wide"
        );
    }
    assert!(near(left(&rects), 0.0));
    assert!(near(right(&rects), A_UNITS * MM));
    // Page 615: a linear symbol's bars grow to the field's height where `moduleHeight` is absent.
    assert!(near(top(&rects), 0.0) && near(bottom(&rects), 72.0));
}

/// Page 622: `wideNarrowRatio` is `wide[:narrow]`; `5:2` is 2.5.
#[test]
fn a_ratio_of_five_to_two_makes_the_wide_bar_two_and_a_half_narrow() {
    let rects = bars(
        &code39(
            "B",
            "w=\"3in\" h=\"1in\"",
            "moduleWidth=\"1mm\" wideNarrowRatio=\"5:2\" textLocation=\"none\"",
            "A",
        ),
        "B",
    );
    assert!(rects.iter().any(|rect| near(rect.w, 2.5 * MM)));
    // Six narrow and three wide elements a character, and two gaps: 18 + 22.5 + 2.
    assert!(near(right(&rects), 42.5 * MM));
}

/// Page 432: where the template states neither module size, the processor fits the symbol and its
/// legend to the field; page 431 centres the legend, below the bars by default (page 615).
#[test]
fn an_unstated_module_fits_the_symbol_and_its_legend_to_the_field() {
    let (template, layout) = laid(&code39("B", "w=\"47mm\" h=\"20mm\"", "", "A"));
    let node = named(&template, &layout, "B");
    let rects = node
        .barcode
        .as_ref()
        .and_then(|barcode| barcode.symbol.clone().ok())
        .expect("drawn");
    assert!(near(right(&rects), 47.0 * MM), "{}", right(&rects));
    // The legend's line is the font's size in the test's metrics: 10 points.
    assert!(near(bottom(&rects), 20.0 * MM - 10.0));
    let legend = node.text.last().expect("a legend");
    assert_eq!(legend.text, "A");
    assert!(near(legend.baseline, 20.0 * MM - 10.0 + 8.0));
    assert!(near(legend.x, (47.0 * MM - 5.0) / 2.0));
}

/// Page 616: `above` sets the legend over the bars, and `none` sets none.
#[test]
fn the_legend_lies_where_text_location_puts_it() {
    let (template, layout) = laid(&code39(
        "B",
        "w=\"47mm\" h=\"20mm\"",
        "textLocation=\"above\"",
        "A",
    ));
    let node = named(&template, &layout, "B");
    let rects = node
        .barcode
        .as_ref()
        .and_then(|barcode| barcode.symbol.clone().ok())
        .expect("drawn");
    assert!(near(top(&rects), 10.0) && near(bottom(&rects), 20.0 * MM));
    let legend = node.text.last().expect("a legend");
    assert!(near(legend.baseline, 8.0));
    let (template, layout) = laid(&code39(
        "B",
        "w=\"47mm\" h=\"20mm\"",
        "textLocation=\"none\"",
        "A",
    ));
    assert_eq!(named(&template, &layout, "B").text, Vec::new());
}

/// Page 436: `dataLength` sizes the narrow bar for so many characters across the field, so a
/// shorter value does not fill it. Two characters framed by the delimiters are four Code 39
/// characters, 4 × 15 + 3 = 63 narrow widths.
#[test]
fn data_length_sizes_the_bar_for_its_characters() {
    let rects = bars(
        &code39("B", "w=\"63mm\" h=\"1in\"", "dataLength=\"2\"", "A"),
        "B",
    );
    assert!(near(right(&rects), A_UNITS * MM), "{}", right(&rects));
}

/// Page 435: a field with neither a width nor a `moduleWidth` takes 0.25 mm, and one with neither a
/// height nor a `moduleHeight` 5 mm; the field grows to the symbol and its legend.
#[test]
fn an_unsized_field_takes_the_default_module_and_height() {
    let (template, layout) = laid(&code39("B", "", "", "A"));
    let node = named(&template, &layout, "B");
    let rects = node
        .barcode
        .as_ref()
        .and_then(|barcode| barcode.symbol.clone().ok())
        .expect("drawn");
    assert!(near(right(&rects), A_UNITS * 0.25 * MM));
    assert!(near(bottom(&rects), 5.0 * MM));
    assert!(near(node.extent.w, A_UNITS * 0.25 * MM));
    assert!(near(node.extent.h, 5.0 * MM + 10.0));
}

/// Page 440: Code 39's narrow bar is 0.191 mm to 1.25 mm. A stated width outside it is refused by
/// name; a width fitted to a narrow field is held at the least, and the symbol passes the field
/// (page 433).
#[test]
fn page_440_limits_the_narrow_bar() {
    let refusal = refused(
        &code39("B", "w=\"3in\" h=\"1in\"", "moduleWidth=\"0.1mm\"", "A"),
        "B",
    );
    assert!(matches!(
        refusal,
        BarcodeRefusal::Symbol(Refusal::Geometry { .. })
    ));
    let rects = bars(&code39("B", "w=\"5mm\" h=\"1in\"", "", "A"), "B");
    assert!(near(right(&rects), A_UNITS * 0.191 * MM));
}

/// Page 613's `auto` checksum adds Code 39's check character; `code3Of9extended` writes a
/// lower-case letter as two characters; `logmars` is Code 39 (page 1565). Each symbol is the one
/// `xfa_barcode` encodes, at the stated width.
#[test]
fn each_code_39_symbology_draws_the_symbol_it_encodes() {
    for (kind, checksum, value) in [
        ("code3Of9", "auto", "AB"),
        ("code3Of9extended", "none", "ab"),
        ("logmars", "none", "A-1"),
    ] {
        let body = format!(
            "<field name=\"B\" w=\"6in\" h=\"1in\"><ui><barcode type=\"{kind}\" \
             checksum=\"{checksum}\" moduleWidth=\"0.5mm\"/></ui><value><text>{value}</text>\
             </value></field>"
        );
        let symbology = Symbology::from_type(kind).expect("defined");
        let checksum = Checksum::from_keyword(checksum).expect("listed");
        let symbol = xfa_barcode::encode(symbology, checksum, value).expect("encodes");
        let expected = symbol.bars(0.5 * MM, 3.0);
        let rects = bars(&body, "B");
        assert_eq!(rects.len(), expected.len(), "{kind}");
        for (rect, bar) in rects.iter().zip(&expected) {
            assert!(near(rect.x, bar.x) && near(rect.w, bar.width), "{kind}");
        }
    }
}

/// Page 442: Data Matrix's modules are square and its matrix fixed by the payload; page 432 fits
/// the symbol to the field, so the module is the largest the field holds.
#[test]
fn a_data_matrix_is_fitted_to_its_field_in_square_modules() {
    let rects = bars(
        "<field name=\"D\" w=\"2in\" h=\"1in\"><ui><barcode type=\"dataMatrix\"/></ui><value>\
         <text>ABC</text></value></field>",
        "D",
    );
    let symbol = xfa_barcode::encode_matrix(
        Symbology::from_type("dataMatrix").expect("defined"),
        b"ABC",
        pdf417::Options::default(),
    )
    .expect("encodes");
    assert_eq!(symbol.width, symbol.height);
    let module = 72.0 / f64::from(u32::try_from(symbol.height).expect("small"));
    assert!(near(right(&rects), 72.0) && near(bottom(&rects), 72.0));
    let dark: f64 = rects.iter().map(|rect| rect.w * rect.h).sum();
    let count = symbol.dark.iter().filter(|&&dark| dark).count();
    let expected = f64::from(u32::try_from(count).expect("small")) * module * module;
    assert!((dark - expected).abs() < 1e-6, "{dark} {expected}");
}

/// Page 438: given the field's width and a module width, the processor picks a PDF417 column
/// count the width holds: 130 modules hold three data columns (17 × 3 + 69 = 120) and not four.
#[test]
fn pdf417_takes_the_columns_its_field_s_width_holds() {
    let rects = bars(
        "<field name=\"P\" w=\"130pt\" h=\"2in\"><ui><barcode type=\"pdf417\" moduleWidth=\"1pt\"/>\
         </ui><value><text>The quick brown fox jumps over the lazy dog.</text></value></field>",
        "P",
    );
    assert!(near(left(&rects), 0.0));
    // The stop pattern ends in a bar (ISO/IEC 15438 Table 1).
    assert!(near(right(&rects), 120.0), "{}", right(&rects));
}

/// Pages 613–614: `dataRowCount` and `dataColumnCount` fix the matrix, padded; page 616's
/// `truncate` drops the right-hand indicator and stop to one bar (Compact PDF417).
#[test]
fn pdf417_s_stated_rows_and_columns_fix_its_matrix() {
    let fixed = |truncate: &str| {
        bars(
            &format!(
                "<field name=\"P\" w=\"4in\" h=\"2in\"><ui><barcode type=\"pdf417\" \
                 moduleWidth=\"1pt\" moduleHeight=\"3pt\" dataRowCount=\"10\" \
                 dataColumnCount=\"2\" truncate=\"{truncate}\"/></ui><value><text>Hi</text>\
                 </value></field>"
            ),
            "P",
        )
    };
    let full = fixed("0");
    assert!(near(right(&full), 17.0 * 2.0 + 69.0));
    assert!(near(bottom(&full), 30.0));
    let compact = fixed("1");
    assert!(near(right(&compact), 17.0 * 2.0 + 35.0));
}

/// Page 419 leaves an unsupported type's result to the application, which says it by name: a
/// type XFA 3.3 defines and this program does not build, and a custom one. Page 614 makes
/// `flateCompress` an error for a type that cannot carry arbitrary bytes; pages 611–612 list
/// encodings an implementation may not support.
#[test]
fn what_is_not_drawn_is_refused_by_name() {
    let field = |barcode: &str, value: &str| {
        format!(
            "<field name=\"R\" w=\"2in\" h=\"1in\"><ui><barcode {barcode}/></ui><value><text>\
             {value}</text></value></field>"
        )
    };
    assert_eq!(
        refused(&field("type=\"QRCode\"", "A"), "R"),
        BarcodeRefusal::Symbol(Refusal::NotBuilt(
            Symbology::from_type("QRCode").expect("defined")
        ))
    );
    assert_eq!(
        refused(&field("type=\"ourOwn\"", "A"), "R"),
        BarcodeRefusal::Undefined("ourOwn".to_owned())
    );
    assert!(matches!(
        refused(
            &field("type=\"code3Of9\" dataPrep=\"flateCompress\"", "A"),
            "R"
        ),
        BarcodeRefusal::Binary(_)
    ));
    assert_eq!(
        refused(
            &field("type=\"pdf417\" charEncoding=\"Shift-JIS\"", "A"),
            "R"
        ),
        BarcodeRefusal::Encoding("Shift-JIS".to_owned())
    );
    assert_eq!(
        refused(
            &field(
                "type=\"dataMatrix\" charEncoding=\"iso-8859-1\"",
                "\u{20ac}"
            ),
            "R"
        ),
        BarcodeRefusal::Unserialisable {
            encoding: "iso-8859-1".to_owned(),
            character: '\u{20ac}',
        }
    );
}

/// Page 182: a field with no value shows nothing, so no symbol is drawn.
#[test]
fn a_barcode_field_with_no_value_draws_no_symbol() {
    let (template, layout) =
        laid("<field name=\"E\" w=\"2in\" h=\"1in\"><ui><barcode type=\"code3Of9\"/></ui></field>");
    assert!(named(&template, &layout, "E").barcode.is_none());
    assert!(layout.declined.is_empty(), "{:?}", layout.declined);
}

/// Page 877: a `draw` may hold a `ui`, which only controls how its content is presented — here
/// its fixed value drawn as a Code 39 symbol, fitted to the draw as page 432 fits a field's.
#[test]
fn a_draw_s_barcode_ui_draws_its_value_as_a_symbol() {
    let (template, layout) = laid(
        "<draw name=\"D\" w=\"47mm\" h=\"20mm\"><ui><barcode type=\"code3Of9\" \
         textLocation=\"none\"/></ui><value><text>A</text></value></draw>",
    );
    let node = named(&template, &layout, "D");
    let rects = node
        .barcode
        .as_ref()
        .and_then(|barcode| barcode.symbol.clone().ok())
        .expect("drawn");
    assert_eq!(rects.len(), 15);
    assert!(near(right(&rects), 47.0 * MM));
    assert_eq!(node.text, Vec::new());
}
