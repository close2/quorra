//! ISO 32000-2 §12.7.4.3's variable text, checked by where the ink lands.
//!
//! Every assertion here is about a *position* or an *absence*, never about a glyph's shape.
//! The `/DA` strings below name `/Helv`, which no fixture embeds, so the glyphs come from
//! whatever sans-serif face this machine has installed (`pdf-font`'s `substitute`) — their
//! outlines differ from one machine to the next and their advances come from the font
//! program. What does not differ is the clause: left-justified text starts at the left edge,
//! right-justified text ends at the right one, a comb field puts one character per cell, and a
//! password field shows something other than its value. So the fixtures are built to make the
//! *rule* visible and the tolerances are wide enough that a different face cannot break them.
//!
//! Trap 8's converse applies and is the reason this file exists at all: the corpus contains no
//! comb field with a value, no right-quadded field and no password field, so these rules are
//! defended by nothing else.

#![expect(
    clippy::expect_used,
    reason = "a test's failure is its purpose, and these helpers run outside #[test] bodies \
              where `allow-panic-in-tests` does not reach"
)]

use std::fmt::Write as _;

use pdf_model::view::Entered;
use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// Pixel budget, far above the 200×100 pages these tests build.
const GENEROUS: u64 = 1 << 30;

/// The page every fixture draws on, in points.
const PAGE: (u32, u32) = (200, 100);

/// Assembles a one-page PDF with an interactive form, one widget, and a `/DR` naming `/Helv`.
///
/// `form` and `annotation` are written verbatim into the interactive form dictionary and the
/// widget annotation, which is what lets one builder serve a text field, a comb field or a
/// check box. Standalone `/FreeText` annotations use `standalone_annotation_pdf` below.
fn pdf_with(form: &str, annotation: &str) -> Vec<u8> {
    pdf_with_appearance(form, annotation, "0 0 1 rg 0 0 10 10 re f")
}

/// The same, with the stored appearance stream's contents given.
fn pdf_with_appearance(form: &str, annotation: &str, appearance: &str) -> Vec<u8> {
    pdf_with_font(form, annotation, appearance, "", "")
}

/// A standalone annotation with the same default resources, but no field entry.
fn standalone_annotation_pdf(form: &str, annotation: &str) -> Vec<u8> {
    standalone_annotation_pdf_with_appearance(form, annotation, "0 0 1 rg 0 0 10 10 re f")
}

/// The standalone annotation variant with a supplied stored appearance.
fn standalone_annotation_pdf_with_appearance(
    form: &str,
    annotation: &str,
    appearance: &str,
) -> Vec<u8> {
    pdf_with_field_list(form, annotation, appearance, "", "", "")
}

/// The same, with further objects written after the seven every fixture has.
///
/// `extra` is object definitions, each ending `endobj\n`, numbered from 8 — which is what lets
/// an entry the standard types as "a text string (or ... a stream)" be given in its second form.
fn pdf_with_objects(annotation: &str, extra: &str) -> Vec<u8> {
    pdf_with_font("", annotation, "0 0 1 rg 0 0 10 10 re f", "", extra)
}

/// The same again, with a font descriptor given to the `/Helv` the `/DR` defines.
///
/// §9.8.1's Table 120 is where a field's baseline comes from when the document states one, and
/// the standard 14 the other fixtures name have no descriptor at all — so this is the only way
/// to put those two entries in front of the layout. `descriptor` is written verbatim into a
/// dictionary the font's `/FontDescriptor` reaches.
fn pdf_with_descriptor(annotation: &str, descriptor: &str) -> Vec<u8> {
    pdf_with_font(
        "",
        annotation,
        "0 0 1 rg 0 0 10 10 re f",
        &format!(
            "/FontDescriptor << /Type /FontDescriptor /FontName /Helvetica /Flags 32 \
             /ItalicAngle 0 /StemV 80 /FontBBox [-100 -300 1000 900] {descriptor} >>"
        ),
        "",
    )
}

/// The one builder the three above share, with entries added to the `/DR` font dictionary.
fn pdf_with_font(
    form: &str,
    annotation: &str,
    appearance: &str,
    font: &str,
    extra: &str,
) -> Vec<u8> {
    pdf_with_field_list(form, annotation, appearance, font, extra, "5 0 R")
}

/// Give standalone annotations an empty field list while retaining their font resources.
fn pdf_with_field_list(
    form: &str,
    annotation: &str,
    appearance: &str,
    font: &str,
    extra: &str,
    fields: &str,
) -> Vec<u8> {
    let (width, height) = PAGE;
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm \
         << /Fields [{fields}] /DR << /Font << /Helv 7 0 R >> >> {form} >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n{annotation}\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 160 30] /Length {} >>\n\
         stream\n{appearance}\nendstream\nendobj\n\
         7 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
         /Encoding /WinAnsiEncoding {font} >>\nendobj\n{extra}",
        appearance.len().saturating_add(1)
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Interprets a fixture, returning what it reported and the marks it made.
fn draw(bytes: Vec<u8>) -> (Vec<String>, pdf_render::Raster) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    assert!(
        !document.was_recovered(),
        "fixture has exact cross references"
    );
    assert!(!document.cross_reference_chain_was_cut());
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    let reports = interpretation
        .unsupported
        .iter()
        .map(|item| format!("{item:?}"))
        .collect();

    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    (reports, raster)
}

/// Rasterises one page against a viewer state a person has changed.
///
/// [`draw`] with the state the document opens in; this one is what a test about §12.7.5.2.3's
/// `/V` needs, because the whole question is what the picture does when a value is replaced.
fn draw_with(
    document: &Document,
    page: &pdf_model::Page,
    view: &pdf_model::view::ViewState,
) -> pdf_render::Raster {
    let list = pdf_model::content::interpret_with(document, page, view).display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported")
}

/// Every column, in PDF x, that any glyph reached.
fn inked_columns(raster: &pdf_render::Raster) -> Vec<u32> {
    (0..raster.width)
        .filter(|x| (0..raster.height).any(|y| opacity(raster, *x, y) > 0))
        .collect()
}

/// A pixel's opacity, addressed in raster rows rather than PDF's upward y.
fn opacity(raster: &pdf_render::Raster, x: u32, row: u32) -> u8 {
    let index = (row.saturating_mul(raster.width).saturating_add(x) as usize).saturating_mul(4);
    raster.data[index.saturating_add(3)]
}

/// Every row, in PDF y, that any glyph reached.
fn inked_rows(raster: &pdf_render::Raster) -> Vec<u32> {
    (0..raster.height)
        .filter(|row| (0..raster.width).any(|x| opacity(raster, x, *row) > 0))
        // The raster's rows run downward and PDF's y runs upward.
        .map(|row| raster.height.saturating_sub(1).saturating_sub(row))
        .collect()
}

/// A page coordinate as the `f32` every question in this crate's vocabulary takes.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a /Rect's midpoint, which §7.7.3.3 bounds far below an f32's exact range"
)]
fn f64_as_f32(value: f64) -> f32 {
    value as f32
}

/// Table 166's `/Contents` as §7.9.2.2's text string, read out of a saved file.
fn contents_of(document: &Document, dict: &pdf_syntax::Dictionary) -> Option<String> {
    match document.get_key(dict, "Contents") {
        pdf_syntax::Object::String(bytes) => Some(pdf_syntax::text_string::text_string(&bytes)),
        _ => None,
    }
}

/// The leftmost and rightmost inked column, which is what quadding moves.
fn ink_span(raster: &pdf_render::Raster) -> (u32, u32) {
    let columns = inked_columns(raster);
    assert!(!columns.is_empty(), "nothing was drawn at all");
    (
        columns.first().copied().unwrap_or_default(),
        columns.last().copied().unwrap_or_default(),
    )
}

/// A text field filling most of the page, with the value, quadding and flags given.
fn text_field(value: &str, quadding: &str, flags: &str) -> Vec<u8> {
    pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
             /T (field) /V ({value}) /DA (/Helv 12 Tf 0 g) {quadding} {flags} >>"
        ),
    )
}

/// Table 228's `/Q`: left starts at the left edge, right ends at the right one.
///
/// The rule the clause states in full — "0 Left-justified 1 Centred 2 Right-justified" — and
/// the one place a measurement of the string's own width becomes visible on the page. A
/// reader that ignores `/Q` draws all three identically, which is what this catches.
#[test]
fn quadding_moves_the_line_within_its_box() {
    let (_, left) = draw(text_field("Hi", "/Q 0", ""));
    let (_, centred) = draw(text_field("Hi", "/Q 1", ""));
    let (_, right) = draw(text_field("Hi", "/Q 2", ""));

    let (left_start, left_end) = ink_span(&left);
    let (centre_start, centre_end) = ink_span(&centred);
    let (right_start, right_end) = ink_span(&right);

    // §12.5.4's default border is one point wide and drawn inside `/Rect`, so the text box
    // runs from 21 to 179.
    assert!(
        (20..=24).contains(&left_start),
        "left-justified text starts at the left edge, not {left_start}"
    );
    assert!(
        (175..=179).contains(&right_end),
        "right-justified text ends at the right edge, not {right_end}"
    );
    assert!(
        centre_start > left_start && centre_end < right_end,
        "centred text sits between the two: {centre_start}..{centre_end}"
    );
    // The three are the same string, so they must be the same width to within one pixel of
    // rounding. A layout that measured differently per quadding would fail here.
    let widths = [
        left_end - left_start,
        centre_end - centre_start,
        right_end - right_start,
    ];
    assert!(
        widths.iter().max().unwrap_or(&0) - widths.iter().min().unwrap_or(&0) <= 1,
        "one string, three widths: {widths:?}"
    );
}

/// A size of zero is auto-sized, and the result fits (§12.7.4.3).
///
/// > A zero value for size means that the font shall be auto-sized : its size shall be
/// > computed as an implementation dependent function.
///
/// The function is ours, so what is asserted is the property the clause implies rather than
/// any particular number: a value too long for its box at a stated size still fits when the
/// size is left to the processor, and a *longer* value is set smaller than a shorter one.
#[test]
fn a_zero_size_is_auto_sized_until_the_value_fits() {
    let long = "The quick brown fox jumps over the lazy dog again and again and again";
    let (reports, raster) = draw(pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
             /T (field) /V ({long}) /DA (/Helv 0 Tf 0 g) >>"
        ),
    ));
    assert!(reports.is_empty(), "{reports:?}");
    let (start, end) = ink_span(&raster);
    assert!(
        start >= 20 && end <= 180,
        "auto-sized text escaped its box: {start}..{end}"
    );

    let (_, short) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V (Hi) /DA (/Helv 0 Tf 0 g) >>",
    ));
    assert!(
        inked_rows(&short).len() > inked_rows(&raster).len(),
        "a shorter value must be set larger, not smaller"
    );
}

/// §12.7.4.3: the `/DA` string "shall include a Tf (text font) operator along with its two
/// operands, font and size". A `Tf` with no size is auto-sized as a size of zero is, and the
/// reading is logged as `model/field-entry-unusable` (ADR 3757); the stated zero is not.
#[test]
fn a_tf_with_no_size_is_auto_sized_and_logged() {
    let logged = |default_appearance: &str| {
        let document = Document::open(pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
                 /T (field) /V (Hi) /DA ({default_appearance}) >>"
            ),
        ))
        .expect("the fixture is a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let interpretation = pdf_model::interpret(&document, &page);
        assert!(
            interpretation.unsupported.is_empty(),
            "{:?}",
            interpretation.unsupported
        );
        document
            .repairs()
            .iter()
            .any(|repair| repair.class.name == pdf_model::repair::FIELD_ENTRY_UNUSABLE.name)
    };
    assert!(logged("/Helv Tf 0 g"));
    assert!(!logged("/Helv 0 Tf 0 g"));
}

/// §12.7.5.3: a field's value may be held in a stream, and both spellings draw one picture.
///
/// Issue #392 (published on pdf-issues.pdfa.org, ISO approved) opens the sentence with a
/// condition, *If the field has a value other than null, the field's text shall be held* —
///
/// > field's text shall be held in a text string (or, beginning with PDF 1.5, a stre am) in the
/// > V (value) entry of the field dictionary. The contents of this text string or stream shall
/// > be used to construct an appearance stream for displaying the field
///
/// The second form is §7.9.3's text stream — "whose unencoded bytes shall meet the same
/// requirements as a text string ... with respect to encoding, byte order, and lead bytes" — so
/// the two fixtures below differ in nothing but where the characters are written, and the
/// assertion is that the marks are the same to the pixel. A reader that knows only the string
/// form draws no glyph and reports nothing at all, so the comparison fails with an empty column
/// list against the string fixture's — which is what says the value was *read*, rather than only
/// that something was drawn.
///
/// The stream is `/Filter /FlateDecode`-free on purpose: the clause's *unencoded* bytes are what
/// carry the text, and putting a filter here would test the filter table rather than this rule.
#[test]
fn a_field_value_held_in_a_stream_draws_what_the_string_form_draws() {
    let stored = "Widget";
    let (string_reports, from_string) = draw(pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
             /T (field) /V ({stored}) /DA (/Helv 12 Tf 0 g) >>"
        ),
    ));
    assert!(string_reports.is_empty(), "{string_reports:?}");

    let (stream_reports, from_stream) = draw(pdf_with_objects(
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V 8 0 R /DA (/Helv 12 Tf 0 g) >>",
        &format!(
            "8 0 obj\n<< /Length {} >>\nstream\n{stored}\nendstream\nendobj\n",
            stored.len()
        ),
    ));
    assert!(stream_reports.is_empty(), "{stream_reports:?}");

    assert_eq!(
        inked_columns(&from_stream),
        inked_columns(&from_string),
        "one value, two spellings, one picture"
    );
    assert_eq!(
        inked_rows(&from_stream),
        inked_rows(&from_string),
        "one value, two spellings, one picture"
    );
}

/// Table 231 bit 13: a multiline field wraps, and the lines run downward.
#[test]
fn a_multiline_value_wraps_into_lines_that_run_down_the_box() {
    let value = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
    let (reports, raster) = draw(pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 10 100 90] /F 4 /FT /Tx /Ff 4096 \
             /T (field) /V ({value}) /DA (/Helv 10 Tf 0 g) >>"
        ),
    ));
    assert!(reports.is_empty(), "{reports:?}");

    // Wrapping is visible as height, not as gaps: at ten points the lines sit 10.83 apart
    // (§12.7.5.3's own example spaces them at 13/12 of the size) and consecutive lines can
    // touch, so what distinguishes three lines from one is that the ink is three lines tall.
    let rows = inked_rows(&raster);
    let top = rows.iter().max().copied().unwrap_or_default();
    let bottom = rows.iter().min().copied().unwrap_or_default();
    assert!(
        top - bottom >= 25,
        "three lines of ten-point text span at least 25 points, not {}",
        top - bottom
    );
    // And the first line starts at the top of the box, which is what makes several lines run
    // *down* rather than being centred as one line is.
    assert!(
        top >= 80,
        "the first line should start near the top, not {top}"
    );

    let (start, end) = ink_span(&raster);
    assert!(
        start >= 20 && end <= 100,
        "a wrapped line escaped its box: {start}..{end}"
    );
}

/// One shown code of a page: what it reads as, and its box as `[left, bottom, right, top]`.
type ShownCode = (String, [f32; 4]);

/// The codes a page shows, in the order they are shown, gathered into lines by their boxes' feet.
fn shown_lines(bytes: Vec<u8>) -> Vec<Vec<ShownCode>> {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "{:?}",
        interpretation.unsupported
    );
    let mut lines: Vec<Vec<ShownCode>> = Vec::new();
    for placed in &interpretation.text_layer {
        let text = interpretation
            .text
            .get(placed.span.clone())
            .expect("a span of the text")
            .to_owned();
        let [x0, y0, x1, _, _, y2, ..] = placed.quad;
        let code = (text, [x0, y0, x1, y2]);
        match lines.last_mut() {
            Some(line)
                if line
                    .last()
                    .is_some_and(|(_, last)| (last[1] - y0).abs() < 0.01) =>
            {
                line.push(code);
            }
            _ => lines.push(vec![code]),
        }
    }
    lines
}

/// The left and right edge of what a line shows, the spaces it ends in left out.
fn seen_edges(line: &[ShownCode]) -> (f32, f32) {
    let first = line.first().expect("a line shows something");
    let last = line
        .iter()
        .rfind(|(text, _)| text != " ")
        .expect("a line shows a letter");
    (first.1[0], last.1[2])
}

/// Table 228's `/Q` places what a line of a wrapped value shows, not the space it was broken after.
///
/// `1` is centred and `2` right-justified, of a text whose line ends are this processor's own
/// layout (§12.7.4.3 gives it no rule). The space at a break is nothing a person sees, so the
/// lines of one value reach one right edge, and share one middle, with or without it.
#[test]
fn a_wrapped_lines_last_space_is_not_quadded() {
    let edges = |quadding: u8| -> Vec<(f32, f32)> {
        let lines = shown_lines(pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 10 100 90] /F 4 /FT /Tx /Ff 4096 \
                 /T (field) /V (alpha beta gamma) /Q {quadding} /DA (/Helv 10 Tf 0 g) >>"
            ),
        ));
        lines.iter().map(|line| seen_edges(line)).collect()
    };
    let right = edges(2);
    let [first, second] = right.as_slice() else {
        panic!("the value wraps once: {right:?}");
    };
    assert!(
        (first.1 - second.1).abs() < 0.01,
        "both lines end at one edge: {right:?}"
    );
    let centred = edges(1);
    let [first, second] = centred.as_slice() else {
        panic!("the value wraps once: {centred:?}");
    };
    assert!(
        ((first.0 + first.1) - (second.0 + second.1)).abs() < 0.02,
        "both lines have one middle: {centred:?}"
    );
}

/// A size this processor chooses fits the lines at the leading the `/DA` states.
///
/// §12.7.4.3 leaves a size of zero to "an implementation dependent function"; the lines it is
/// chosen for are then laid §9.3.5's leading apart, which `TL` states whatever the size. At 18
/// points the value would wrap to three lines, whose last lies below a box 60 high at 30 apart.
#[test]
fn an_automatic_size_is_chosen_at_the_leading_the_lines_are_laid_at() {
    let field = |value: &str| {
        shown_lines(pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 20 120 80] /F 4 /FT /Tx /Ff 4096 \
                 /T (field) /V ({value}) /DA (/Helv 0 Tf 30 TL 0 g) >>"
            ),
        ))
    };
    let lines = field("alpha beta gamma delta");
    assert_eq!(
        lines.len(),
        2,
        "two lines are what 30 apart leaves room for"
    );
    for (text, [_, bottom, ..]) in lines.iter().flatten() {
        assert!(*bottom >= 20.0, "{text:?} stands in the box: {bottom}");
    }

    // Four lines of the value's own are 90 apart at any size, so no size brings them in: the
    // text keeps the size it has with no leading stated rather than the smallest there is.
    let broken = field("a\\nb\\nc\\nd");
    let (_, [_, bottom, _, top]) = broken
        .first()
        .and_then(|line| line.first())
        .expect("the first line is shown");
    assert!(top - bottom > 8.0, "the type is legible: {bottom}..{top}");
}

/// §12.7.5.3's Table 231 bit 25: a comb field puts one character in each `/MaxLen` cell.
///
/// > If set, the field shall be automatically divided into as many equally spaced positions,
/// > or combs , as the value of MaxLen , and the text is laid out into those combs.
///
/// Four characters in eight cells across 160 points is one character every 20 points, so the
/// ink must reach past the middle of the box and stop well before its right edge — which
/// plain left-justified text of four characters at this size would not do.
#[test]
fn a_comb_field_spreads_one_character_per_cell() {
    let (reports, raster) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /Ff 16777216 \
         /MaxLen 8 /T (field) /V (1234) /DA (/Helv 12 Tf 0 g) >>",
    ));
    assert!(reports.is_empty(), "{reports:?}");

    let (start, end) = ink_span(&raster);
    assert!(
        (20..=30).contains(&start),
        "the first character belongs in the first cell, not at {start}"
    );
    assert!(
        (85..=105).contains(&end),
        "four of eight cells reach the middle of the box, not {end}"
    );

    // The proof that they are *spread*: four characters at 12 points run about 27 points
    // when set normally, and four cells of 20 points run 80.
    let (_, plain) = draw(text_field("1234", "", ""));
    let (plain_start, plain_end) = ink_span(&plain);
    assert!(
        end - start > (plain_end - plain_start) * 2,
        "the comb must be far wider than the same string set normally"
    );
}

/// §12.7.5.3's Table 231 bit 14: a password field shows something other than what it holds.
///
/// > Characters typed from the keyboard shall instead be echoed in some unreadable form, such
/// > as asterisks or bullet characters.
///
/// The same value with and without the flag must not produce the same marks. Asserting only
/// the difference — rather than which substitute is used — keeps the test about the clause,
/// which names two acceptable ones and requires neither.
#[test]
fn a_password_field_does_not_echo_its_value() {
    let (_, plain) = draw(text_field("secret", "", ""));
    let (reports, hidden) = draw(text_field("secret", "", "/Ff 8192"));
    assert!(reports.is_empty(), "{reports:?}");
    assert_ne!(
        plain.data, hidden.data,
        "a password field drew its value as it stands"
    );
    assert!(
        !inked_columns(&hidden).is_empty(),
        "a password field must still show that it holds something"
    );
}

/// §12.7.5.3's Table 231 bit 14, second sentence: what a person types is not written to the file.
///
/// > NOTE To protect password confidentiality, it is imperative that PDF processors never store
/// > the value of the text field in the PDF file if this flag is set.
///
/// A NOTE is informative and this one is obeyed anyway, because the alternative is a person's
/// password in somebody's file in clear text. The proof is taken **from the saved bytes**: the
/// same edit on the same fixture with and without the flag, read back through a second
/// `Document`, so what is asserted is what a next reader sees rather than what this program
/// intended. `withheld` names the field, because the refusal has to be one a host can say.
#[test]
fn a_password_fields_typed_value_is_not_written_into_the_file() {
    let typed = "hunter2";
    for (flags, kept) in [("", true), ("/Ff 8192", false)] {
        let document =
            Document::open(text_field("", "", flags)).expect("the fixture is a valid PDF");
        let mut view = pdf_model::view::ViewState::of(&document);
        assert_eq!(
            view.set_field(&document, "field", &Entered::Text(typed.to_owned())),
            1,
            "the fixture has one widget for the field"
        );
        let written = view.save(&document).expect("the fixture can be written");
        // **Searched for in the bytes**, not read back through `field_value`: that answer is
        // Table 231 bit 14's bullets for a password field whether or not the characters reached
        // the file, so an assertion on it would pass while the secret sat in the update. The
        // fixture is unencrypted, so a `/V` that was written is there to be found.
        let present = written
            .bytes
            .windows(typed.len())
            .any(|run| run == typed.as_bytes());
        assert_eq!(present, kept, "flags {flags:?}: the characters in the file");
        let reopened = Document::open(written.bytes).expect("what was written is a PDF");
        let read_back = pdf_model::view::ViewState::of(&reopened)
            .field_value(&reopened, "field")
            .expect("a text field states a value");
        if kept {
            assert_eq!(read_back.text, typed, "an ordinary field keeps its value");
            assert!(written.withheld.is_empty(), "{:?}", written.withheld);
        } else {
            assert!(read_back.text.is_empty(), "{:?}", read_back.text);
            assert_eq!(written.withheld, vec!["field".to_owned()]);
        }
    }
}

/// The `/DA` string's colour operators reach the text (§12.7.4.3, Table 228).
///
/// Issue #318 (published on pdf-issues.pdfa.org, ISO approved) names the string a *byte* string,
/// so the clause reads *The default appearance byte string (DA) contains any graphics state or
/// text state operators needed to establish the graphics state parameters, such as text size and
/// colour*.
#[test]
fn the_default_appearance_strings_colour_is_the_texts_colour() {
    // **Asserted as a difference between two colours rather than as a pixel count.** The count
    // is a property of the substitute face — "Hi" at 12 points in Liberation Sans, which
    // `/Helvetica` resolves to on every machine (ADR 0133), gives nine strongly-red pixels, and
    // another face gives another number, while the clause is honoured either way.
    let field = |colour: &str| {
        let (reports, raster) = draw(pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
                 /T (field) /V (Hi) /DA ({colour} /Helv 12 Tf) >>"
            ),
        ));
        assert!(reports.is_empty(), "{reports:?}");
        let mut red = 0_usize;
        let mut blue = 0_usize;
        for row in 0..raster.height {
            for x in 0..raster.width {
                let index =
                    (row.saturating_mul(raster.width).saturating_add(x) as usize).saturating_mul(4);
                let (r, g, b, a) = (
                    raster.data[index],
                    raster.data[index.saturating_add(1)],
                    raster.data[index.saturating_add(2)],
                    raster.data[index.saturating_add(3)],
                );
                if a > 200 && g < 60 {
                    if r > 200 && b < 60 {
                        red = red.saturating_add(1);
                    }
                    if b > 200 && r < 60 {
                        blue = blue.saturating_add(1);
                    }
                }
            }
        }
        (red, blue)
    };

    let (red_when_red, blue_when_red) = field("1 0 0 rg");
    let (red_when_blue, blue_when_blue) = field("0 0 1 rg");
    assert!(red_when_red > 0, "the /DA's red never reached the glyphs");
    assert!(
        blue_when_blue > 0,
        "the /DA's blue never reached the glyphs"
    );
    assert_eq!(blue_when_red, 0, "red text drew blue pixels");
    assert_eq!(red_when_blue, 0, "blue text drew red pixels");
    assert_eq!(
        red_when_red, blue_when_blue,
        "the same value in two colours drew different shapes"
    );
}

/// A `/DA` naming a font the `/DR` does not define draws the value anyway, and says so.
///
/// §12.7.4.3 makes the match a requirement — "The specified font value shall match a resource
/// name in the Font entry of the default resource dictionary" — and states no recovery for a
/// document that breaks it. What it *does* state is that the value goes on the page, so the
/// field is drawn in a stand-in and the report names the font the `/DR` lacked: two true
/// statements where a refusal would make one false page (ADR 0112). Six corpus documents write
/// such a `/DA`, five of them naming `/Helv`.
#[test]
fn a_font_the_default_resources_lack_is_stood_in_for_and_named() {
    let (reports, raster) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V (Hi) /DA (/Nope 12 Tf 0 g) >>",
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(
        reports[0].contains("/Nope") && reports[0].contains("/DR"),
        "the report must name the font and where it was looked for: {reports:?}"
    );
    assert!(
        !inked_columns(&raster).is_empty(),
        "and the value must still be on the page"
    );
}

/// A `/DA` naming one of the fourteen conventional abbreviations is not a stand-in.
///
/// The same malformation as the test above — §12.7.4.3's "[t]he specified font value shall match
/// a resource name in the Font entry of the default resource dictionary", broken — and a
/// different answer, because `/Helv` is not an arbitrary resource name. The fourteen four-letter
/// abbreviations are a bijection with §9.6.2.2's fourteen font programs, and this binary carries
/// all fourteen (ADR 0133). So the value is drawn in the face the name means, from the binary,
/// and nothing is owed: five corpus documents name `/Helv` and none of them defines it.
///
/// **What it buys is stated in ADR 0133's terms**: those pages reproduce on a machine with no
/// fonts installed, where a stand-in chosen by family match would draw them in whatever sans
/// face the machine happened to offer.
#[test]
fn a_da_naming_a_standard_fourteen_abbreviation_is_drawn_from_the_binary() {
    let (reports, raster) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V (Hi) /DA (/Helv 12 Tf 0 g) >>",
    ));
    assert!(reports.is_empty(), "nothing is owed: {reports:?}");
    assert!(!inked_columns(&raster).is_empty(), "and it is on the page");

    // And the narrowness is the point: a name that is not one of the fourteen still stands in
    // and still says so.
    let (reports, _) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V (Hi) /DA (/Helvetical 12 Tf 0 g) >>",
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
}

/// A no-break space is written as a space, because the encoding gives it no code of its own.
///
/// Annex D's note 6 — under §9.6.5.2's Latin character set — says the space U+0020 is *also*
/// encoded at 240 octal in `WinAnsiEncoding`, that Windows Code Page 1252 associates that code
/// with the non-breaking space U+00A0, and that a producer meaning the second must say so with a
/// `/Differences` array naming `nonbreakingspace`.
///
/// So a `/V` holding U+00A0 — `bug1871353.pdf`'s does, nine of them between two letters — has a
/// character §12.7.4.3 must write and the encoding cannot spell. The two characters differ only
/// in where a line may break, and this module breaks on the value's own white space before any
/// code exists; what the alternative costs is the whole field, because a font this program
/// inferred may not fall short.
#[test]
fn a_no_break_space_is_drawn_as_a_space() {
    let (reports, raster) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V <FEFF004100A000A00042> /DA (/Helv 12 Tf 0 g) >>",
    ));
    assert!(reports.is_empty(), "{reports:?}");
    let columns = inked_columns(&raster);
    assert!(!columns.is_empty(), "A and B are drawn");
    // Two no-break spaces between the letters, so the gap is wider than one glyph.
    let (first, last) = ink_span(&raster);
    assert!(
        last.saturating_sub(first) > 20,
        "the spaces take room: {first}..{last}"
    );
}

/// A stand-in draws the whole value or none of it, never part.
///
/// The asymmetry is the finding, and `freetext_no_appearance.pdf` is where it came from: its
/// value is a paragraph of Arabic, and a Latin stand-in draws its spaces and full stops and
/// nothing else — a scatter of dots on an otherwise empty page, which is trap 1's archetype and
/// worse than the blank a refusal leaves. Where the *document* names the font, a code it lacks
/// is reported and the rest is drawn, because there the shortfall is the document's own choice.
///
/// **Which of the two outcomes this machine gets is a property of this machine**, and that is
/// why the assertion is the equivalence rather than the blank. None of §9.6.2.2's compiled-in
/// faces has Arabic, and since ADR 0270 a substituted face is chosen by whether it covers the
/// characters the encoding names — here an invented `/Differences` naming four Arabic glyphs —
/// so a machine
/// with an Arabic face draws the value in full and a machine without one still declines. What
/// holds on both, and is what the test is for, is that the two go together: ink exactly when
/// nothing was owed for a missing code.
#[test]
fn a_stand_in_draws_the_whole_value_or_none_of_it() {
    let (reports, raster) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V <FEFF0627064406220646> /DA (/Nope 12 Tf 0 g) >>",
    ));
    // The `/DR` that does not define `/Nope` is reported either way: that is the document's
    // defect and no face on any machine changes it.
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("/Nope"), "{reports:?}");
    let fell_short = reports[0].contains("states no code for");
    assert_eq!(
        inked_columns(&raster).is_empty(),
        fell_short,
        "a value a stand-in cannot show may not be shown in part: {reports:?}"
    );
}

/// Whether this machine offers a face covering every character `text` displays once shaped.
///
/// The same question `variable_text` asks before it sets a value no compiled-in face can draw —
/// `pdf_font::shaping::displayed_characters` and `pdf_font::substitute::installed_covering`, in
/// the sans-serif family `/Helv` names — so the test asks `pdf-font` rather than reading the
/// shape of a refusal (ADR 1154).
fn machine_offers_a_face_covering(text: &str) -> bool {
    machine_face_covering(text, false).is_some()
}

/// The face [`machine_offers_a_face_covering`] asks about, in the bold weight where `bold`.
fn machine_face_covering(text: &str, bold: bool) -> Option<std::sync::Arc<[u8]>> {
    let paragraphs = pdf_font::shaping::Paragraphs::new(text);
    let wanted = pdf_font::shaping::displayed_characters(text, paragraphs.as_ref())?;
    let wanted: Vec<char> = wanted.keys().copied().collect();
    let request = pdf_font::substitute::Request {
        family: pdf_font::substitute::Family::SansSerif,
        bold,
        italic: false,
        standard: false,
    };
    pdf_font::substitute::installed_covering(request, &wanted)
}

/// The sentence a fixture needing a machine face for Arabic prints where this machine has none.
const NO_ARABIC_FACE: &str = "skipped: no face on this machine covers the Arabic value's \
                              shaped characters";

/// The Arabic free text annotation is drawn whole (§12.5.6.6, §12.7.4.3).
///
/// `freetext_no_appearance.pdf` is a paragraph of Arabic under `/DA (/Helv 10 Tf 0 g)`, no `/AP`
/// and no `/DR`. §12.5.6.6 sends its `/Contents` through §12.7.4.3 — "the PDF processor shall
/// construct an appearance stream dynamically at rendering time" — and drawing it takes the three
/// things ADR 0348 listed together: a face with Arabic glyphs, which none of §9.6.2.2's
/// compiled-in fourteen has, so one is asked of the machine; each letter's joined form, from the
/// Unicode Standard's cursive joining (ADR 1414); and the right-to-left order, from UAX #9 (ADR
/// 1413). The page reports nothing: `/Helv` denotes Helvetica, so the name is not the file's
/// defect, and the value is drawn whole.
///
/// Where the machine offers no face covering the value, the refusal is the one this module has
/// always given — the value not drawn at all rather than in part — and the test says so and
/// stops, because what it would then be measuring is the font catalogue.
#[test]
fn the_arabic_free_text_is_drawn_joined_and_right_to_left() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/freetext_no_appearance.pdf");
    let Ok(bytes) = std::fs::read(path) else {
        // The pdf.js corpus is an optional submodule; without it there is nothing to open.
        return;
    };
    let document = Document::open(bytes.clone()).expect("the witness opens");
    let annotation = document.get(pdf_syntax::ObjectId {
        number: 17,
        generation: 0,
    });
    let value = annotation
        .as_dict()
        .and_then(|annotation| contents_of(&document, annotation))
        .expect("the witness's /Contents");
    let (reports, raster) = draw(bytes);
    if !machine_offers_a_face_covering(&value) {
        assert!(
            reports
                .iter()
                .any(|report| report.contains("not drawn at all")),
            "{reports:?}"
        );
        println!("{NO_ARABIC_FACE}");
        return;
    }
    assert!(reports.is_empty(), "{reports:?}");
    assert!(
        !inked_columns(&raster).is_empty(),
        "the value is drawn, and drawn whole"
    );
}

/// The codes a constructed appearance shows, read out of its `Tj` operands in stream order.
///
/// §7.3.4.2's literal string, with the escapes `variable_text::show` writes: the three that
/// shall be escaped and a three-digit octal escape for every byte outside printable ASCII.
fn shown_bytes(content: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    for line in content.split(|byte| *byte == b'\n') {
        let Some(operand) = line
            .strip_suffix(b") Tj")
            .and_then(|line| line.strip_prefix(b"("))
        else {
            continue;
        };
        let mut bytes = Vec::new();
        let mut rest = operand.iter().copied();
        while let Some(byte) = rest.next() {
            if byte != b'\\' {
                bytes.push(byte);
                continue;
            }
            match rest.next() {
                Some(first) if first.is_ascii_digit() => {
                    let digits = [Some(first), rest.next(), rest.next()];
                    let value = digits
                        .iter()
                        .map(|digit| digit.map(|digit| u32::from(digit.wrapping_sub(b'0'))))
                        .try_fold(0_u32, |value, digit| {
                            digit.map(|digit| value.wrapping_mul(8).wrapping_add(digit))
                        })
                        .and_then(|value| u8::try_from(value).ok())
                        .expect("a three-digit octal escape");
                    bytes.push(value);
                }
                Some(escaped) => bytes.push(escaped),
                None => {}
            }
        }
        lines.push(bytes);
    }
    lines
}

/// The glyph indices one constructed free text appearance shows, one vector per line, and the
/// face program they index.
///
/// The codes are the CIDs the content stream shows, which are the machine face's own glyph
/// indices; the program the written font embeds is §9.9.2's subset of that face (ADR 1425), so the
/// face the indices are read against is the one the machine offers for `displayed` in the weight
/// the fixtures' `/HeBo` names.
fn shown_glyphs(annotation: &str, displayed: &str) -> (Vec<Vec<u16>>, std::sync::Arc<[u8]>) {
    let bytes = standalone_annotation_pdf("", annotation);
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let annotation = document.get(pdf_syntax::ObjectId {
        number: 5,
        generation: 0,
    });
    let written = pdf_model::appearance::for_annotation(
        &document,
        annotation.as_dict().expect("the annotation"),
    )
    .expect("a free text annotation is constructed");
    // The face is written into the file, subset and embedded, so nothing is owed (ADR 1425).
    assert_eq!(written.owed, None);
    let stream = match &written.stream {
        pdf_syntax::Object::Stream(stream) => Some(stream),
        _ => None,
    }
    .expect("a form XObject");
    let font = stream
        .dict
        .get("Resources")
        .and_then(pdf_syntax::Object::as_dict)
        .and_then(|resources| resources.get("Font"))
        .and_then(pdf_syntax::Object::as_dict)
        .and_then(|fonts| fonts.iter().next().map(|(_, font)| font.clone()))
        .expect("the invented font is among the resources");
    assert!(
        font.as_dict()
            .and_then(|font| font.get("DescendantFonts"))
            .and_then(pdf_syntax::Object::as_array)
            .and_then(<[pdf_syntax::Object]>::first)
            .and_then(pdf_syntax::Object::as_dict)
            .and_then(|descendant| descendant.get("FontDescriptor"))
            .and_then(pdf_syntax::Object::as_dict)
            .is_some_and(|descriptor| descriptor.get("FontFile2").is_some()),
        "the face is embedded in the invented font"
    );
    let program =
        machine_face_covering(displayed, true).expect("the caller asked the machine first");
    let glyphs = shown_bytes(&stream.data)
        .iter()
        .map(|codes| {
            codes
                .chunks(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]))
                .collect()
        })
        .collect();
    (glyphs, program)
}

/// An Arabic value is shaped, ligated and displayed right to left as the UCD's tables state.
///
/// Expectations worked by hand from `data/unicode/`, not read off any renderer:
///
/// - `سلام` is SEEN, LAM, ALEF, MEEM. `DerivedJoiningType.txt` makes seen, lam and meem `D` and
///   alef `R`, so the seen joins the lam (rule R6, initial: `UnicodeData.txt`'s FEB3 is
///   `<initial> 0633`), the lam sits between the seen and the alef (R4, medial) and the alef
///   joins the lam (R2, final), and ligature rule L2 makes that `(LAM-ALEF) r` — FEFC,
///   `<final> 0644 0627`. The alef does not join on its left, so the meem is isolated (R7), its
///   nominal character.
/// - `BidiCharacterTest.txt`'s algorithm puts the paragraph at level 1 by P2 and P3 (the first
///   strong character is AL) and every character at 1, so rule L2 reverses the line: meem,
///   lam-alef, seen, from the left.
/// - Followed by ` 123`, W2 makes the European digits Arabic numbers after an AL, I2 raises them
///   to level 2 and the space between is a neutral between R and AN, level 1 (N1) — so L2 leaves
///   the digits reading left to right, at the left end of the line: `1 2 3`, space, then the word.
#[test]
fn an_arabic_value_is_shaped_and_displayed_as_the_ucd_tables_state() {
    let annotation = |value: &str| {
        format!(
            "<< /Type /Annot /Subtype /FreeText /Rect [10 10 190 90] /F 4 \
             /DA (/HeBo 12 Tf 0 g) /Contents <FEFF{value}> >>"
        )
    };
    let word = "\u{633}\u{644}\u{627}\u{645}";
    if !machine_offers_a_face_covering(&format!("{word} 123")) {
        println!("{NO_ARABIC_FACE}");
        return;
    }
    let (glyphs, program) = shown_glyphs(&annotation("0633064406270645"), word);
    let glyph = |character: char| {
        pdf_font::shaping::face::glyph(&program, character)
            .expect("the face covers what the value displays")
            .0
    };
    assert_eq!(
        glyphs,
        [vec![glyph('\u{645}'), glyph('\u{fefc}'), glyph('\u{feb3}')]]
    );

    let (glyphs, program) = shown_glyphs(
        &annotation("06330644062706450020003100320033"),
        &format!("{word} 123"),
    );
    let glyph = |character: char| {
        pdf_font::shaping::face::glyph(&program, character)
            .expect("the face covers what the value displays")
            .0
    };
    assert_eq!(
        glyphs,
        [vec![
            glyph('1'),
            glyph('2'),
            glyph('3'),
            glyph(' '),
            glyph('\u{645}'),
            glyph('\u{fefc}'),
            glyph('\u{feb3}'),
        ]]
    );
}

/// A right-to-left value too long for its box wraps at its spaces, and each line is displayed
/// in its own order.
///
/// Ten copies of `سلام` separated by spaces, in a box a few words wide. The wrap is this layout's
/// rule — break at the last space that fits, and inside a word only where the word alone is wider
/// than the line — so every line is whole words: the hand-worked `[meem, lam-alef, seen]` of the
/// shaping test, separated by space glyphs, with a line's trailing space set back to the paragraph
/// level by UAX #9's rule L1 and so displayed at the line's left end.
#[test]
fn a_wrapped_right_to_left_value_breaks_between_words() {
    let words = ["\u{633}\u{644}\u{627}\u{645}"; 10].join(" ");
    if !machine_offers_a_face_covering(&words) {
        println!("{NO_ARABIC_FACE}");
        return;
    }
    let value = words.encode_utf16().fold(String::new(), |mut out, unit| {
        let _ = write!(out, "{unit:04X}");
        out
    });
    let (glyphs, program) = shown_glyphs(
        &format!(
            "<< /Type /Annot /Subtype /FreeText /Rect [10 10 90 90] /F 4 \
             /DA (/HeBo 12 Tf 0 g) /Contents <FEFF{value}> >>"
        ),
        &words,
    );
    let glyph = |character: char| {
        pdf_font::shaping::face::glyph(&program, character)
            .expect("the face covers what the value displays")
            .0
    };
    let word = [glyph('\u{645}'), glyph('\u{fefc}'), glyph('\u{feb3}')];
    let space = glyph(' ');
    assert!(glyphs.len() > 1, "the value wraps: {glyphs:?}");
    let mut drawn = 0;
    for line in &glyphs {
        let trimmed: Vec<u16> = line
            .iter()
            .copied()
            .skip_while(|glyph| *glyph == space)
            .collect();
        for piece in trimmed.split(|glyph| *glyph == space) {
            assert_eq!(piece, word, "a line holds whole words: {line:?}");
            drawn += 1;
        }
    }
    assert_eq!(drawn, 10, "every word is drawn once");
}

/// A value set in a face from this machine is saved with that face subset and embedded (§9.9.1,
/// §9.9.2, §7.3.8.1).
///
/// The font written around the face is the drawing's, with the program cut to the glyphs the
/// value displays and §9.9.2's six-letter tag before its name; every stream in it is an object of
/// its own, which is §7.3.8.1's "[a]ll streams shall be indirect objects". So the field is not
/// owed, Table 224's `/NeedAppearances` is not set, and the name the drawing gives the face does
/// not reach the file (ADR 1425). `tests/machine_face_written.rs` re-opens such a file with no
/// machine face and draws it.
#[test]
fn a_value_set_in_a_machine_face_is_written_subset_and_embedded() {
    let typed = "\u{633}\u{644}\u{627}\u{645}";
    if !machine_offers_a_face_covering(typed) {
        println!("{NO_ARABIC_FACE}");
        return;
    }
    let document = Document::open(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /T (field) \
         /DA (/HeBo 12 Tf 0 g) >>",
    ))
    .expect("the fixture is a valid PDF");
    let mut view = pdf_model::view::ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "field", &Entered::Text(typed.to_owned())),
        1
    );
    let written = view.save(&document).expect("the fixture can be written");
    assert!(
        written.unconstructed.is_empty(),
        "{:?}",
        written.unconstructed
    );
    let name = b"VariableTextMachineFace";
    assert!(
        !written.bytes.windows(name.len()).any(|run| run == name),
        "the drawing's name for the face does not reach the file"
    );
    let saved = Document::open(written.bytes).expect("the save re-opens");
    let (program, length1) = (1..64)
        .map(|number| saved.get(pdf_syntax::ObjectId::new(number, 0)))
        .find_map(|object| {
            let stream = object.as_stream()?;
            let length1 = stream.dict.get("Length1")?.as_integer()?;
            Some((saved.decoded_stream_data(stream)?, length1))
        })
        .expect("the program is an indirect stream stating Length1");
    assert_eq!(usize::try_from(length1).ok(), Some(program.len()));
    let tables = pdf_font::embedding::sfnt_tables(&program).expect("an sfnt");
    assert!(tables.carries_all(&[*b"glyf", *b"head", *b"hhea", *b"hmtx", *b"loca", *b"maxp"]));
    assert!(!tables.carries(b"cmap"), "§9.9.1: no cmap under a CIDFont");
}

/// `/Q` names sides of the box, and a right-to-left value is quadded to the side it names.
///
/// Table 228: "0 Left-justified 1 Centred 2 Right-justified", with no word about a paragraph's
/// direction — so a right-to-left value under `/Q 0` starts at the box's left edge and under `/Q
/// 2` ends at its right one, exactly as a left-to-right value does (ADR 1413).
#[test]
fn a_right_to_left_value_is_quadded_to_the_side_q_names() {
    let value = "0633064406270645";
    if !machine_offers_a_face_covering("\u{633}\u{644}\u{627}\u{645}") {
        println!("{NO_ARABIC_FACE}");
        return;
    }
    let span = |quadding: u8| {
        let (reports, raster) = draw(standalone_annotation_pdf(
            "",
            &format!(
                "<< /Type /Annot /Subtype /FreeText /Rect [10 10 190 90] /F 4 /Q {quadding} \
                 /DA (/HeBo 12 Tf 0 g) /Contents <FEFF{value}> >>"
            ),
        ));
        assert!(reports.is_empty(), "{reports:?}");
        ink_span(&raster)
    };
    let (left, _) = span(0);
    let (_, right) = span(2);
    assert!(
        left < 40,
        "/Q 0 starts the line at the box's left side: {left}"
    );
    assert!(right > 160, "/Q 2 ends it at the box's right side: {right}");
}

/// A check box shows Table 192's caption only in its on state (§12.7.5.2.3).
///
/// The clause makes `/AS` decide, so the two fixtures differ in nothing but that name. An
/// implementation that drew the caption unconditionally would tick every box on the page.
#[test]
fn a_check_box_shows_its_caption_only_when_it_is_on() {
    let box_of = |state: &str| {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 60 70] /F 4 /FT /Btn \
                 /T (box) /V /{state} /AS /{state} /MK << /CA (4) >> /DA (/Helv 12 Tf 0 g) >>"
            ),
        )
    };
    let (on_reports, on) = draw(box_of("Yes"));
    let (off_reports, off) = draw(box_of("Off"));

    assert!(on_reports.is_empty(), "{on_reports:?}");
    assert!(off_reports.is_empty(), "{off_reports:?}");
    assert!(
        !inked_columns(&on).is_empty(),
        "a box that is on must show its caption"
    );
    assert!(
        inked_columns(&off).is_empty(),
        "a box that is off must show nothing"
    );
}

/// A person checking a box changes what the page draws (§12.7.5.2.3).
///
/// > The value of the V key shall also be the value of the AS key. If they are not equal, then the
/// > value of the AS key shall be used instead of the V key to determine which appearance to use.
///
/// **A `shall` that binds both directions.** If the file's `/AS` always decided, a reader that
/// changed `/V` would leave `/AS` behind and the widget would go on drawing the state it was
/// saved in. The sentence binds both entries
/// together, and the processor that changes one is the one that has to carry the other; ADR 0235
/// records the reading.
///
/// Two fixtures, because the two halves of the clause meet the value by different routes: a box
/// with an `/AP` state subdictionary picks a stream by name, and one with none has
/// `crate::appearance` construct Table 192's `/CA` caption. Both were wrong and both are checked
/// here.
#[test]
fn checking_a_box_draws_the_state_the_new_value_names() {
    let stored = pdf_with_appearance(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 60 70] /F 4 /FT /Btn \
         /T (box) /V /Off /AS /Off /AP << /N << /Yes 6 0 R >> >> >>",
        "0 0 1 rg 0 0 20 20 re f",
    );
    let constructed = pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 60 70] /F 4 /FT /Btn \
         /T (box) /V /Off /AS /Off /MK << /CA (4) >> /DA (/Helv 12 Tf 0 g) >>",
    );
    for (what, bytes) in [
        ("a stored /AP state", stored),
        ("a /CA caption", constructed),
    ] {
        let document = Document::open(bytes).expect("the fixture is a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let mut view = pdf_model::view::ViewState::of(&document);
        let before = draw_with(&document, &page, &view);
        assert!(
            inked_columns(&before).is_empty(),
            "{what}: the box starts off and shows nothing"
        );

        // What a host sends: the name §12.7.5.2.3 makes `/V`, which `pdf_model::form` answers
        // with as the widget's on state. Nothing else in the file could tell it that string.
        assert_eq!(
            view.set_field(&document, "box", &Entered::Text("Yes".to_owned())),
            1,
            "{what}: one widget takes the value"
        );
        let after = draw_with(&document, &page, &view);
        assert!(
            !inked_columns(&after).is_empty(),
            "{what}: a checked box shows its on state"
        );

        // And back off again, which is the same rule with §12.7.5.2.4's default in it.
        assert_eq!(
            view.set_field(&document, "box", &Entered::Text("Off".to_owned())),
            1
        );
        assert!(
            inked_columns(&draw_with(&document, &page, &view)).is_empty(),
            "{what}: unchecking it takes the mark away"
        );
    }
}

/// A check box that is on with no `/AP` and no caption states a tick and shows none.
#[test]
fn a_check_box_with_nothing_to_draw_says_so() {
    let (reports, _) = draw(pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 60 70] /F 4 /FT /Btn \
         /T (box) /V /Yes /AS /Yes >>",
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("12.7.5.2.3"), "{reports:?}");
}

/// §12.5.6.6: a free text annotation's `/Contents` is its appearance.
#[test]
fn a_free_text_annotation_draws_its_contents() {
    let (reports, raster) = draw(standalone_annotation_pdf(
        "",
        "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 \
         /Contents (visible) /DA (/Helv 12 Tf 0 g) /Border [0 0 0] >>",
    ));
    assert!(reports.is_empty(), "{reports:?}");
    let (start, end) = ink_span(&raster);
    assert!(
        start >= 20 && end <= 180,
        "the text escaped the annotation: {start}..{end}"
    );
}

/// Table 177's `/RC` generates the appearance where the file states no `/Contents` (§12.5.6.6).
///
/// > A rich text string (see Adobe XML Architecture, XML Forms Architecture (XFA) Specification,
/// > version 3.3 ) that shall be used to generate the appearance of the annotation.
///
/// A `shall` about this annotation's own marks, which is what separates it from the entry of the
/// same name on Table 172: the NOTE beside it says "[a]s freetext annotations do not have an open
/// state this cannot apply to the popup window". The characters are taken and the XFA markup is
/// not, which is ADR 0199's reading applied to the second of the standard's two `/RC` entries.
/// Nothing in the corpus reaches this — 22 free text annotations state `/RC` and every one of
/// them also states `/Contents` (`examples/markup_text_census`) — so this test is the whole
/// defence. ADR 0224.
#[test]
fn a_free_text_annotations_rich_text_draws_where_it_states_no_contents() {
    let (reports, raster) = draw(standalone_annotation_pdf(
        "",
        "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 \
         /RC (<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>visible</p></body>) \
         /DA (/Helv 12 Tf 0 g) /Border [0 0 0] >>",
    ));
    assert!(reports.is_empty(), "{reports:?}");
    let (start, end) = ink_span(&raster);
    assert!(
        start >= 20 && end <= 180,
        "the rich text escaped the annotation: {start}..{end}"
    );
}

/// `/Contents` outranks a disagreeing `/RC`, which is §12.5.6.2 read for this subtype.
///
/// > When both Contents and RC entries are present, it is expected that the contents of both
/// > entries are textually equivalent.
///
/// Expected rather than required, so the two can disagree — and where they do, the clause's own
/// first group says which is the text: a free text annotation's "Contents entry specifies the
/// displayed text". The disagreement is said (ADR 1635). The fixture makes them disagree in
/// *width*, which is the only thing a raster can be asked: a one-character `/Contents` beside a
/// long `/RC` must ink like the short one.
#[test]
fn a_free_text_annotations_contents_outranks_its_rich_text() {
    let (reports, raster) = draw(standalone_annotation_pdf(
        "",
        "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 /Contents (i) \
         /RC (<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>wwwwwwwwwwwwwwww</p></body>) \
         /DA (/Helv 12 Tf 0 g) /Border [0 0 0] >>",
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(
        reports[0].contains("/RC") && reports[0].contains("/Contents"),
        "{reports:?}"
    );
    let (start, end) = ink_span(&raster);
    let width = end.saturating_sub(start);
    assert!(
        width < 20,
        "the /Contents is one narrow character; /RC must not have been laid out: {start}..{end}"
    );
}

/// Table 224's `/NeedAppearances` rewrites the `/Tx` region and leaves the rest (§12.7.4.3).
///
/// > The interactive PDF processor shall then replace the existing contents of the appearance
/// > stream from … BMC to the matching EMC with the corresponding new contents
///
/// > If the existing appearance stream contains no marked-content with tag … the new contents
/// > shall be appended to the end of the original stream.
///
/// Two fixtures differing in one thing — whether the blue square sits inside the marked-content
/// pair — and the clause gives them opposite answers. A reader that rebuilt the appearance from
/// `/MK` instead would erase the square in both, and one that ignored the flag would show the
/// value in neither.
#[test]
fn need_appearances_rewrites_the_marked_content_region_and_keeps_the_rest() {
    let field = |appearance: &str| {
        pdf_with_appearance(
            "/NeedAppearances true",
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
             /T (field) /V (Hi) /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>",
            appearance,
        )
    };

    let (inside_reports, inside) = draw(field("/Tx BMC 0 0 1 rg 0 0 160 30 re f EMC"));
    assert!(inside_reports.is_empty(), "{inside_reports:?}");
    assert!(
        !is_blue(&inside),
        "marks inside /Tx BMC … EMC are replaced by the new value"
    );
    assert!(
        !inked_columns(&inside).is_empty(),
        "the value must be drawn"
    );

    let (outside_reports, outside) = draw(field("0 0 1 rg 0 0 160 30 re f"));
    assert!(outside_reports.is_empty(), "{outside_reports:?}");
    assert!(
        is_blue(&outside),
        "marks outside the pair survive; the new contents are appended"
    );

    // "to the matching EMC": a pair nested inside the region closes first, and the square after
    // it is still the region's. A replacement that stopped at the first EMC would keep it.
    let (nested_reports, nested) =
        draw(field("/Tx BMC /Span BMC EMC 0 0 1 rg 0 0 160 30 re f EMC"));
    assert!(nested_reports.is_empty(), "{nested_reports:?}");
    assert!(
        !is_blue(&nested),
        "the region runs to the EMC matching /Tx, past a nested pair's"
    );
}

/// The flag does not reach a button, because §12.7.5.2.3 puts its appearance in `/AP`.
///
/// §12.7.4.3's subject is a field whose text "is not known until viewing time". A check box
/// has no such text — its value selects among stored appearance streams — so regenerating one
/// would throw away artwork the file does state in exchange for nothing the clause asks for.
#[test]
fn need_appearances_does_not_reach_a_button() {
    let (reports, raster) = draw(pdf_with_appearance(
        "/NeedAppearances true",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Btn \
         /T (field) /V /Hi /AS /Hi /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>",
        "/Tx BMC 0 0 1 rg 0 0 160 30 re f EMC",
    ));
    assert!(reports.is_empty(), "{reports:?}");
    assert!(
        is_blue(&raster),
        "a button's appearance is its /AP, whatever /NeedAppearances says"
    );
}

/// Whether anything on the page is the fixtures' blue.
fn is_blue(raster: &pdf_render::Raster) -> bool {
    (0..raster.height)
        .flat_map(|row| (0..raster.width).map(move |x| (x, row)))
        .any(|(x, row)| {
            let index =
                (row.saturating_mul(raster.width).saturating_add(x) as usize).saturating_mul(4);
            raster.data[index.saturating_add(2)] > 200
                && raster.data[index] < 60
                && raster.data[index.saturating_add(3)] > 200
        })
}

/// §12.7.6.3: a reset-form action draws the field's *default* value instead of its value.
///
/// The clause is a display change, not only a data one: it "shall set the value of the V entry
/// in the field dictionary to that of the DV entry", and §12.7.4.3 lays out whatever that entry
/// holds. So the same page, drawn twice from the same file, differs by exactly one action —
/// which is the property `ViewState` exists for, and the reason nothing is written back to the
/// document.
///
/// Two fields, because the clause states two outcomes: one with a `/DV`, whose text changes, and
/// one without, whose "V entry shall be removed" and which then draws nothing at all.
#[test]
fn a_reset_form_action_draws_the_default_value_instead_of_the_value() {
    let with_default = pdf_with(
        "/NeedAppearances false",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (f) /V (typed) /DV (default) \
         /Rect [20 40 180 70] /DA (/Helv 12 Tf 0 g) >>",
    );
    let document = Document::open(with_default).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");

    let before = pdf_model::interpret(&document, &page);
    let mut state = pdf_model::view::ViewState::of(&document);
    let action = pdf_model::action::read(
        &document,
        &pdf_syntax::Object::Dictionary({
            let mut dict = pdf_syntax::Dictionary::new();
            dict.insert(
                pdf_syntax::Name::new(b"S".to_vec()),
                pdf_syntax::Object::Name(pdf_syntax::Name::new(b"ResetForm".to_vec())),
            );
            dict
        }),
    );
    state.perform_all(&document, &action);
    let after = pdf_model::content::interpret_with(&document, &page, &state);

    assert!(
        before.glyphs > 0 && after.glyphs > 0,
        "both draw text, or this machine has no sans-serif face and the test is vacuous"
    );
    assert_ne!(
        before.glyphs, after.glyphs,
        "\"typed\" and \"default\" are different numbers of glyphs, so the marks differ"
    );

    // The other outcome: no `/DV` anywhere, so the value is *removed* and nothing is laid out.
    let without_default = pdf_with(
        "/NeedAppearances false",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (f) /V (typed) \
         /Rect [20 40 180 70] /DA (/Helv 12 Tf 0 g) >>",
    );
    let document = Document::open(without_default).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let mut state = pdf_model::view::ViewState::of(&document);
    state.perform_all(&document, &action);
    let after = pdf_model::content::interpret_with(&document, &page, &state);
    assert!(
        pdf_model::interpret(&document, &page).glyphs > 0,
        "the field draws its value before the reset"
    );
    assert_eq!(
        after.glyphs, 0,
        "and after it draws nothing, which is what \"its V entry shall be removed\" means \
         for a program that does not write to the file"
    );
}

/// §12.5.6.19's Table 192 `/R`: a widget's contents are turned inside `/Rect`.
///
/// > The number of degrees by which the widget annotation shall be rotated counterclockwise
/// > relative to the page. The value shall be a multiple of 90. Default value: 0 .
///
/// The measurement is the *shape of the ink*, because that is what a quarter turn changes and
/// nothing else about the fixture does. A line of text in a wide, short field is wider than it
/// is tall; turned a quarter, it is taller than it is wide — and it still lands inside `/Rect`,
/// which is the half a rotation is easy to get wrong.
#[test]
fn a_widgets_contents_turn_by_table_192s_r() {
    let field = |rotation: &str| {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 80] /F 4 /FT /Tx \
                 /T (field) /V (Illlllllll) /DA (/Helv 10 Tf 0 g) /MK << {rotation} >> >>"
            ),
        )
    };

    let (reports, upright) = draw(field(""));
    assert!(reports.is_empty(), "{reports:?}");
    let (columns, rows) = (inked_columns(&upright), inked_rows(&upright));
    let (wide, tall) = (span(&columns), span(&rows));
    assert!(
        wide > tall,
        "a line of text is wider than it is tall: {wide}x{tall}"
    );

    let (reports, turned) = draw(field("/R 90"));
    assert!(
        reports.is_empty(),
        "a quarter turn is drawn, not refused: {reports:?}"
    );
    let (columns, rows) = (inked_columns(&turned), inked_rows(&turned));
    assert!(
        span(&rows) > span(&columns),
        "turned a quarter it is taller than it is wide: {}x{}",
        span(&columns),
        span(&rows)
    );
    // §12.5.5: an appearance is "rendered inside the annotation rectangle", and the turn must
    // not take it out of one.
    assert!(
        columns.first().copied().unwrap_or_default() >= 20
            && columns.last().copied().unwrap_or_default() <= 180,
        "inside /Rect's x range: {:?}..{:?}",
        columns.first(),
        columns.last()
    );
    assert!(
        rows.iter().min().copied().unwrap_or_default() >= 20
            && rows.iter().max().copied().unwrap_or_default() <= 80,
        "inside /Rect's y range: {:?}..{:?}",
        rows.iter().min(),
        rows.iter().max()
    );

    // A half turn keeps the box and reverses the direction, so the ink is still wide — and it is
    // in a different place, because left-justified text starts at the other end.
    let (reports, half) = draw(field("/R 180"));
    assert!(reports.is_empty(), "{reports:?}");
    assert!(span(&inked_columns(&half)) > span(&inked_rows(&half)));
    assert_ne!(
        ink_span(&half),
        ink_span(&upright),
        "a half turn is not the identity for text"
    );

    // "The value shall be a multiple of 90" is a requirement on the file, so 45 is not a
    // rotation this could draw and is refused by name rather than rounded.
    let (reports, _) = draw(field("/R 45"));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("multiple of 90"), "{reports:?}");
}

/// The extent of a list of inked coordinates, or 0 where nothing was drawn.
///
/// `max − min` rather than `last − first`: `inked_rows` returns PDF y, which runs the other way
/// from the raster's rows, so the list it produces is descending.
fn span(values: &[u32]) -> u32 {
    let (Some(low), Some(high)) = (values.iter().min(), values.iter().max()) else {
        return 0;
    };
    high.saturating_sub(*low)
}

/// A one-page fixture holding one `Ch` widget, with the entries the caller spells added to it.
///
/// The `/Rect` is 160 × 30 at 12 points of leading, so three options are more than it holds —
/// which is the arrangement §12.7.5.4 calls "a scrollable list box" and the one Table 234's
/// `/TI` exists for.
fn choice_field(entries: &str) -> Vec<u8> {
    choice_field_sized("/Helv 12 Tf 0 g", entries)
}

/// The same, with the `/DA` given — which is the entry a test about auto-sizing has to move.
///
/// A parameter rather than another entry in `entries`, because §7.3.7 gives a dictionary "an
/// associative table containing pairs of objects" and this tree's parser answers a duplicated
/// key with the first of the two: a fixture appending a second `/DA` would state a size and be
/// laid out at the first one, silently, and this test suite spent a round finding that out.
fn choice_field_sized(default_appearance: &str, entries: &str) -> Vec<u8> {
    pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Ch \
             /T (choice) /DA ({default_appearance}) {entries} >>"
        ),
    )
}

/// ISO 32000-2 §12.7.5.4: a combo box draws its value, and a list box draws its `/Opt` array.
///
/// > The Opt array specifies the list of options in the choice field, each of which shall be
/// > represented by a text string that shall be displayed on the screen.
///
/// The two halves of the clause are one bit apart, which is why they are one test. A combo box
/// shows its *value* in an edit box, so it is a text field with a different `/FT`; a list box
/// shows the *options*, and Table 233 bit 20 fixes their order — "PDF readers shall display the
/// options in the order in which they occur in the Opt array".
///
/// The clause states the options outright and names the selection without stating its
/// appearance, so the options are drawn, the selected one is highlighted in a colour this program
/// chose, and the report says the colour is ours (ADR 1323) — checked by name, because a report
/// that fired for some other reason would satisfy "something was reported".
#[test]
fn a_combo_box_draws_its_value_and_a_list_box_draws_its_options() {
    let options = "/V (Beta) /Opt [(Alpha) (Beta) (Gamma)]";

    // Bit 18 is the combo flag, which is 1 << 17.
    let (reports, raster) = draw(choice_field(&format!("{options} /Ff 131072")));
    assert!(
        !inked_columns(&raster).is_empty(),
        "a combo box draws its value like a text field: {reports:?}"
    );
    assert!(
        reports.is_empty(),
        "and reports nothing while doing it: {reports:?}"
    );

    let (reports, text) = read_back(choice_field(options));
    assert_eq!(
        text.replace('\n', " ").trim(),
        "Alpha Beta Gamma",
        "a list box draws every option, in the array's own order"
    );
    let named = reports.iter().any(|report| report.contains("selects"));
    assert!(
        named,
        "and says that the mark over the one the value selects is this program's: {reports:?}"
    );
}

/// The raster rows, top down, in which some pixel is exactly the list box's selection highlight.
fn highlighted_rows(raster: &pdf_render::Raster) -> Vec<u32> {
    let [r, g, b] = pdf_model_highlight();
    (0..raster.height)
        .filter(|row| (0..raster.width).any(|x| rgba_at(raster, x, *row) == [r, g, b, 255]))
        .collect()
}

/// The RGBA at raster pixel `(x, row)`, rows counted down from the top.
fn rgba_at(raster: &pdf_render::Raster, x: u32, row: u32) -> [u8; 4] {
    let at = (row.saturating_mul(raster.width).saturating_add(x) as usize).saturating_mul(4);
    raster
        .data
        .get(at..at.saturating_add(4))
        .and_then(|pixel| pixel.try_into().ok())
        .unwrap_or_default()
}

/// `variable_text::SELECTION_HIGHLIGHT` in eight bits: `0.6 0.75 0.9 rg`, each component's exact
/// `f32` value times 255 and rounded to the nearest level, half away from zero — the level the
/// oracle writes where an opaque paint covers a pixel wholly (ADRs 2311, 2357). The blue is 229,
/// not 230: `0.9` in `f32` is 0.899 999 976…, whose product with 255 is 229.499 99…, below the half.
fn pdf_model_highlight() -> [u8; 3] {
    [0.6_f32, 0.75, 0.9].map(level)
}

/// The level nearest `component`'s exact value, half away from zero (ADR 2311): twice the level is
/// the floor of `510 c` in `f64`, where a 24-bit significand times 510 is exact, halved rounding up.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a component in 0..=1 puts the doubled level in 0..=510 and the level in 0..=255"
)]
fn level(component: f32) -> u8 {
    let doubled = (f64::from(component) * 510.0).floor() as u32;
    doubled.div_ceil(2) as u8
}

/// §12.7.5.4's selection is marked, in a colour this program chose.
///
/// > A choice field shall have a field type of Ch that contains several text items, one or more
/// > of which shall be selected as the field value.
///
/// The clause names the selection and states no appearance for it, which `doc/questions/A72`
/// puts on the near side of its bound: the quantity is chosen, written down and reported (ADR
/// 1323). What is held here is what the clause does state — *which* items are selected, the
/// value's — rather than the colour, which is ours: the band moves down when the value names a
/// later option, two bands appear for §12.7.5.4's array of values under Table 233 bit 22, no band
/// appears for the null that "indicat[es] that no item is currently selected", and an option
/// Table 234's `/TI` has scrolled out of the window marks nothing.
#[test]
fn a_list_boxs_selected_options_are_highlighted_behind_their_text() {
    let options = "/Opt [(Alpha) (Beta) (Gamma)]";
    let rows = |entries: &str| {
        let (reports, raster) = draw(choice_field(&format!("{options} {entries}")));
        (reports, highlighted_rows(&raster), raster)
    };

    let (reports, none, _) = rows("");
    assert!(
        none.is_empty(),
        "nothing selected, nothing marked: {reports:?}"
    );
    assert!(reports.is_empty(), "and nothing reported: {reports:?}");

    let (reports, alpha, raster) = rows("/V (Alpha)");
    let (_, beta, _) = rows("/V (Beta)");
    assert!(
        !alpha.is_empty() && !beta.is_empty(),
        "a selection is marked: {reports:?}"
    );
    assert!(
        alpha.iter().max() < beta.iter().min(),
        "the second option's band lies below the first's: {alpha:?} then {beta:?}"
    );
    assert!(
        reports
            .iter()
            .any(|report| report.contains("this program chose")),
        "and the report says the mark is this program's: {reports:?}"
    );
    // The text is drawn over the band, not under it: some pixel of the band's rows is ink.
    assert!(
        alpha
            .iter()
            .any(|row| (0..raster.width).any(|x| rgba_at(&raster, x, *row)[..3] == [0, 0, 0])),
        "the selected option's glyphs are drawn over its highlight"
    );

    // Table 233 bit 22, MultiSelect, is 1 << 21: two values, two separate bands.
    let (_, both, _) = rows("/Ff 2097152 /V [(Alpha) (Gamma)]");
    let gaps = both.windows(2).filter(|pair| pair[1] > pair[0] + 1).count();
    assert_eq!(
        gaps, 1,
        "Alpha and Gamma are marked and Beta between them is not: {both:?}"
    );

    let (_, scrolled, _) = rows("/V (Alpha) /TI 1");
    assert!(
        scrolled.is_empty(),
        "an option above the top index is not on the page and marks nothing: {scrolled:?}"
    );
}

/// §12.7.5.4 makes each element of `/Opt` "a text string that shall be displayed", one option of
/// the list; a label holding a line break is still one row, so the options after it keep their rows
/// and the highlight stays on the option the value selects (review 2332, M05; ADR 3956).
#[test]
fn a_list_box_label_with_a_line_break_keeps_one_row() {
    let rows = |options: &str| {
        let (reports, raster) = draw(choice_field(&format!("/V (Gamma) /Opt [{options}]")));
        (reports, highlighted_rows(&raster))
    };
    let (_, plain) = rows("(Alpha) (Gamma)");
    let (reports, broken) = rows("(Al\\npha) (Gamma)");
    assert!(!plain.is_empty(), "the control marks its selection");
    assert_eq!(
        broken, plain,
        "the second option's highlight is where it is without the break: {reports:?}"
    );
    let (_, text) = read_back(choice_field("/Opt [(Al\\npha) (Gamma)]"));
    assert_eq!(text.lines().count(), 2, "two options, two rows: {text:?}");
}

/// Table 234's `/TI`: "the index in the Opt array of the first option visible in the list".
///
/// The entry only means something where the array is longer than the box shows, which is what
/// makes it the clause's own statement that a list box is a *window* onto its options. Three
/// values, and the third is the one a hand-written fixture would never think of: the default,
/// an index inside the array, and one past its end — where obeying the entry literally would
/// erase what §12.7.5.4 says shall be displayed, so it is clamped to the last option instead
/// (ADR 0111's rule about an optional entry).
#[test]
fn the_top_index_says_which_option_the_list_starts_at() {
    let with = |entry: &str| {
        read_back(choice_field(&format!(
            "/V (Gamma) /Opt [(Alpha) (Beta) (Gamma)] {entry}"
        )))
        .1
        .replace('\n', " ")
        .trim()
        .to_owned()
    };

    assert_eq!(with(""), "Alpha Beta Gamma", "the table's default is 0");
    assert_eq!(with("/TI 1"), "Beta Gamma", "and the list starts there");
    assert_eq!(
        with("/TI 9"),
        "Gamma",
        "an index the array does not have scrolls to its end rather than emptying the list"
    );
}

/// Table 234's own answer for a choice field that states no `/Opt` (ISO 32000-2 §12.7.5.4).
///
/// > If this entry is not present, no choices should be presented to the user.
///
/// So an empty list box is the entry's absence working, not a shortfall — nothing is drawn and
/// nothing is owed. And §12.7.5.4 gives `/V` the default null, "indicating that no item is
/// currently selected": with the options present and nothing selected there is no mark to make,
/// so the list draws and reports nothing either. Trap 11's rule, on the report's own condition.
#[test]
fn a_list_box_reports_only_what_the_clause_leaves_unsaid() {
    let (reports, raster) = draw(choice_field("/V (Beta)"));
    assert!(
        inked_columns(&raster).is_empty(),
        "no /Opt, so no choices are presented: {reports:?}"
    );
    assert!(reports.is_empty(), "and none is owed: {reports:?}");

    let (reports, text) = read_back(choice_field("/Opt [(Alpha) (Beta)]"));
    assert_eq!(
        text.replace('\n', " ").trim(),
        "Alpha Beta",
        "the options are drawn with no value selecting any of them"
    );
    assert!(
        reports.is_empty(),
        "and nothing is owed, because there is no selection to mark: {reports:?}"
    );
}

/// Choosing an item rebuilds the list box's appearance, which is where this was owed.
///
/// §12.7.4.3's own NOTE names the case: "scrollable list boxes whose contents are determined
/// interactively at the time the document is displayed". Every list box in the pdf.js corpus
/// states an `/AP`, so the *file's* picture is right for a document nobody has touched — and
/// this program has been able to choose an item since `Edit::SetField` learned to carry indices
/// (ADR 0248), after which the page went on showing the producer's stream and the clause's
/// splice could not be performed. The fixture makes that visible by filling the `/Tx` region
/// with a blue square: what the page shows before the choice is the file's own marks, and what
/// it shows after is §12.7.5.4's array in their place.
#[test]
fn choosing_an_item_replaces_the_stored_list_with_the_clauses_own_options() {
    let bytes = pdf_with_appearance(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Ch /T (choice) \
         /Opt [(Alpha) (Beta)] /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>",
        "/Tx BMC 0 0 1 rg 0 0 160 30 re f EMC",
    );
    // No `/V`: a stored value whose stream shows none of it is ADR 4342's repair, which
    // `viewer-core`'s `print_field_values` holds, and the file's own marks are this test's
    // starting point.
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");

    let mut view = pdf_model::view::ViewState::of(&document);
    let untouched = pdf_model::interpret(&document, &page);
    assert!(
        untouched.text.trim().is_empty() && is_blue(&draw_with(&document, &page, &view)),
        "an untouched document shows the stream its producer wrote: {:?}",
        untouched.text
    );
    assert!(untouched.unsupported.is_empty(), "{untouched:?}");

    let applied = view.set_field(&document, "choice", &Entered::Chosen(vec![1]));
    assert_eq!(applied, 1, "one widget takes the choice");
    assert!(
        !is_blue(&draw_with(&document, &page, &view)),
        "and the marks inside /Tx BMC … EMC give way to the new contents"
    );

    let chosen = pdf_model::content::interpret_with(&document, &page, &view);
    assert_eq!(
        chosen.text.replace('\n', " ").trim(),
        "Alpha Beta",
        "and a document whose value a person changed shows the options"
    );
    let reports: Vec<String> = chosen
        .unsupported
        .iter()
        .map(|item| format!("{item:?}"))
        .collect();
    assert!(
        reports.iter().any(|report| report.contains("selects")),
        "with the mark over the chosen one named as this program's: {reports:?}"
    );
}

/// §12.7.4.3's auto-sizing fits the options Table 234's `/TI` makes visible, not the whole array.
///
/// > A zero value for size means that the font shall be auto-sized : its size shall be computed
/// > as an implementation dependent function.
///
/// The clause hands the function over and this tree gives every shape the same one — the largest
/// size at which what is laid out fits the box — so what decides a list box's size is *which
/// options are laid out*, and `/TI` decides that: "the index in the Opt array of the first
/// option visible in the list". A reader that laid out the whole array and scrolled afterwards
/// would size a scrolled list exactly as it sizes an unscrolled one, which is what this
/// discriminates. Same array, same box, one entry apart.
#[test]
fn auto_sizing_a_list_box_fits_the_options_the_top_index_shows() {
    let options = (0..20).fold(String::new(), |mut all, index| {
        let _ = write!(all, "(Item{index}) ");
        all
    });
    let at = |top: &str| {
        let (reports, raster) = draw(choice_field_sized(
            "/Helv 0 Tf 0 g",
            &format!("/Opt [{options}] {top}"),
        ));
        (reports, span(&inked_columns(&raster)))
    };

    // The ink's *width* rather than its height, and the fixture is why: twenty options in a
    // 30-point box are set small enough that their rows touch, so a band of ink says nothing
    // about one line. `Item18` and `Item19` are the widest option in both fixtures, so how far
    // across the box the ink reaches is the size, measured on the axis the lines do not share.
    let (whole, narrow) = at("");
    let (scrolled, wide) = at("/TI 18");
    assert!(
        narrow > 0,
        "twenty options are drawn at some size: {whole:?}"
    );
    assert!(
        wide > narrow.saturating_mul(2),
        "and the two the /TI leaves are drawn far larger: {narrow} then {wide}, {scrolled:?}"
    );
}

/// A long auto-sized list box shows fewer of its options rather than smaller ones (review 2332,
/// M06).
///
/// §12.7.4.3 leaves the size to "an implementation dependent function", and fitting every option
/// from `/TI` on into the box sets sixty of them in a 100-point box at about a point and a half.
/// The floor is this tree's choice (`variable_text::LIST_BOX_FLOOR`, six points), so what is
/// derived here is only its consequence: each glyph's box is Helvetica's reach (Table 120's
/// `/Ascent` 718 and `/Descent` -207 in the standard 14's metrics) times a size of at least six,
/// about 5.5 points tall, and the first row laid out is still the one `/TI` names.
#[test]
fn an_auto_sized_list_box_of_many_options_stays_readable() {
    let options = (0..60).fold(String::new(), |mut all, index| {
        let _ = write!(all, "(Item{index}) ");
        all
    });
    let bytes = pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 140 140] /F 4 /FT /Ch \
             /T (choice) /DA (/Helv 0 Tf 0 g) /Opt [{options}] /TI 5 >>"
        ),
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    let first = interpretation
        .text_layer
        .first()
        .expect("the options are laid out");
    let tall = [first.quad[1], first.quad[3], first.quad[5], first.quad[7]];
    let height = tall.iter().copied().fold(f32::NEG_INFINITY, f32::max)
        - tall.iter().copied().fold(f32::INFINITY, f32::min);
    assert!(
        height > 5.0,
        "a row is {height} points tall, where the floor gives about 5.5"
    );
    assert!(
        interpretation.text.starts_with("Item5"),
        "the first row is the option /TI names: {:?}",
        interpretation.text.get(..40)
    );
}

/// What §12.7.5.4's options put on the page, and what the page says it could not do.
///
/// The readback rather than the ink, because the question is *which* strings were laid out and
/// no measurement of pixels can say that (ADR 0299's rule, one clause over).
fn read_back(bytes: Vec<u8>) -> (Vec<String>, String) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    let reports = interpretation
        .unsupported
        .iter()
        .map(|item| format!("{item:?}"))
        .collect();
    (reports, interpretation.text.clone())
}

/// What a person typing into one field reaches the page as.
///
/// The readback rather than the ink, because what is being checked here is *which characters*
/// were laid out and no measurement of pixels can say that.
fn typed(bytes: Vec<u8>, value: &str) -> (usize, String) {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let mut view = pdf_model::view::ViewState::of(&document);
    let applied = view.set_field(&document, "field", &Entered::Text(value.to_owned()));
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::content::interpret_with(&document, &page, &view);
    (applied, interpretation.text.clone())
}

/// The longest prefix of `value` the readback holds, which is what "no further text" leaves.
///
/// The readback puts a line break between two lines the layout wrapped and the value's own space
/// stays at the end of the first, so dropping the breaks turns the readback back into the run of
/// characters that was accepted.
fn prefix_shown(value: &str, shown: &str) -> usize {
    let shown = shown.replace('\n', "");
    value
        .char_indices()
        .map(|(at, character)| at.saturating_add(character.len_utf8()))
        .take_while(|end| {
            value
                .get(..*end)
                .is_some_and(|prefix| shown.contains(prefix))
        })
        .last()
        .unwrap_or_default()
}

/// §12.7.5.3's Table 231 bit 24: a field that may not scroll stops accepting text when it is full.
///
/// > If set, the field shall not scroll (horizontally for single-line fields, vertically for
/// > multiple-line fields) to accommodate more text than fits within its annotation rectangle.
/// > Once the field is full, no further text shall be accepted for interactive form filling
///
/// Two sentences and only the second binds a reader — a `shall` about *accepting* text, which is
/// this tree's to obey because `set_field` makes it a program a person fills a field with
/// (ADR 0120). The same value goes into the same box twice and the
/// fixtures differ in one flag, so this is a test of the clause rather than of a layout: with
/// the bit clear the value is taken whole and the box clips it, with the bit set the value is
/// cut where the box ends and the characters past that were never accepted.
#[test]
fn a_field_that_may_not_scroll_takes_only_what_fits() {
    let long = "the quick brown fox jumps over the lazy dog";

    let (applied, shown) = typed(text_field("", "", ""), long);
    assert_eq!(applied, 1);
    assert!(
        shown.contains(long),
        "with the flag clear the whole value is accepted: {shown:?}"
    );

    // Bit 24 is 1 << 23.
    let (applied, shown) = typed(text_field("", "", "/Ff 8388608"), long);
    assert_eq!(
        applied, 1,
        "the field still accepts text, just not all of it"
    );
    let kept = prefix_shown(long, &shown);
    assert!(
        kept > 0 && kept < long.len(),
        "a proper, non-empty prefix of the value: {kept} of {}",
        long.len()
    );
    // 160 points of twelve-point Helvetica is a little over twenty characters, and the bound is
    // stated as a range because the face is whatever this machine substitutes (see this file's
    // own header). What the clause decides is that it is *not* all forty-two.
    assert!(
        (10..40).contains(&kept),
        "roughly a box's worth of characters, not {kept}"
    );
}

/// The same sentence for a character typed before the end of a full field: it is the "further text",
/// and what the field held already stays to its last character (ADR 10052).
#[test]
fn a_field_that_may_not_scroll_keeps_its_text_where_more_is_entered_before_it() {
    let document =
        Document::open(text_field("", "", "/Ff 8388608")).expect("the fixture is a valid PDF");
    let mut view = pdf_model::view::ViewState::of(&document);
    let mut enter = |text: &str| {
        view.set_field(&document, "field", &Entered::Text(text.to_owned()));
        view.field_value(&document, "field")
            .map_or_default(|shown| shown.text)
    };
    let full = enter("the quick brown fox jumps over the lazy dog");
    assert_eq!(enter(&format!("WWW{full}")), full);
}

/// The right edge of the last code shown on page one after `value` is typed into its field.
fn right_edge_of_typed(bytes: Vec<u8>, value: &str) -> f32 {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let mut view = pdf_model::view::ViewState::of(&document);
    assert_eq!(
        view.set_field(&document, "field", &Entered::Text(value.to_owned())),
        1
    );
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::content::interpret_with(&document, &page, &view)
        .text_layer
        .iter()
        .map(|placed| placed.quad[2])
        .fold(f32::MIN, f32::max)
}

/// What a field that may not scroll accepts is measured in the box, and the style, it is drawn in.
///
/// §12.7.5.3's Table 231 bit 24, "no further text shall be accepted" once the field is full, and
/// "full" is the rectangle the text is laid out in. Three things make that another width than
/// `/Rect`'s less the border's: a bevelled border, whose relief is part of the border (§12.5.4 draws it
/// "completely inside the annotation rectangle"); a stored appearance, whose `/BBox` §12.5.5 maps
/// onto the rectangle; and a rich text field's `/DS`, whose size the `/DA` does not state.
#[test]
fn a_field_that_may_not_scroll_is_full_where_its_text_reaches_its_box() {
    let long = "the quick brown fox jumps over the lazy dog";
    let field = |entries: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 120 70] /F 4 /FT /Tx /T (field) \
             /V () {entries} >>"
        )
    };

    // Four points of border and four of relief at each side leave 28 to 112.
    let relief = right_edge_of_typed(
        pdf_with(
            "",
            &field("/Ff 8388608 /BS << /S /B /W 4 >> /MK << /BC [0 0 0] >> /DA (/Helv 12 Tf 0 g)"),
        ),
        long,
    );
    assert!(
        relief > 95.0 && relief <= 112.01,
        "the text ends inside the relief: {relief}"
    );

    // The stored stream's box is 160 wide and drawn at half its size, from 20 to 100.
    let stored = right_edge_of_typed(
        pdf_with_appearance(
            "",
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 100 55] /F 4 /FT /Tx /T (field) \
             /V () /Ff 8388608 /DA (/Helv 12 Tf 0 g) /AP << /N 6 0 R >> >>",
            "/Tx BMC EMC",
        ),
        long,
    );
    assert!(
        stored > 90.0 && stored <= 100.01,
        "the text fills the stream's box and ends inside it: {stored}"
    );

    // Bits 24 and 26: 1 << 23 and 1 << 25.
    let styled = right_edge_of_typed(
        pdf_with(
            "",
            &field("/Ff 41943040 /DS (font: 20pt Helvetica) /DA (/Helv 6 Tf 0 g)"),
        ),
        long,
    );
    assert!(
        styled > 90.0 && styled <= 120.01,
        "the text ends inside the box at the size it is drawn in: {styled}"
    );
}

/// The same flag on a multiline field, where §12.7.5.3's Table 231 bit 24 names the other axis:
/// "horizontally for single-line fields, vertically for multiple-line fields".
///
/// One axis per shape is the whole of the sentence's parenthesis, so the fixture is a box that
/// is wide enough for any of these words and tall enough for two lines of them: the value is cut
/// where the *lines* run out and not where a line does.
#[test]
fn a_multiline_field_that_may_not_scroll_stops_at_the_last_line_that_fits() {
    let value = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi \
                 omicron pi rho sigma tau upsilon phi chi psi omega";
    // Bit 13 (multiline, 1 << 12) with bit 24 (1 << 23).
    let field = |flags: &str| {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx {flags} \
                 /T (field) /DA (/Helv 10 Tf 0 g) >>"
            ),
        )
    };

    let (_, whole) = typed(field("/Ff 4096"), value);
    assert_eq!(
        prefix_shown(value, &whole),
        value.len(),
        "with the flag clear the whole value is accepted: {whole:?}"
    );

    let (_, shown) = typed(field("/Ff 8392704"), value);
    let kept = prefix_shown(value, &shown);
    assert!(
        kept > 0 && kept < value.len(),
        "a proper, non-empty prefix of the value: {kept} of {}",
        value.len()
    );
    // Thirty points holds two lines of ten-point text at 13/12 leading and not three, and this
    // value takes five or so lines of this box's width — so what comes back is about two of
    // them, stated as a range because the face is whatever this machine substitutes.
    assert!(
        (30..90).contains(&kept),
        "about two lines' worth of characters, not {kept}"
    );
}

/// Where the caret goes, measured against the ink the same fixture draws.
///
/// **The standard states no caret** — §12.5.6.11's caret *annotation* is a different object, a
/// mark left in a document to say text was edited there — so what is checked here is not a
/// clause but the one relation that makes a text cursor mean anything: it stands where the next
/// character will be drawn. §12.7.4.3 is what decides that, since it is what lays the value out,
/// and the assertions below compare the caret against the marks that layout produced (ADR 0211).
fn caret_of(bytes: Vec<u8>, offset: usize) -> [f32; 4] {
    caret_in(bytes, offset, (100.0, 55.0))
}

/// The same, from a point the caller chooses inside the widget's `/Rect`.
fn caret_in(bytes: Vec<u8>, offset: usize, at: (f32, f32)) -> [f32; 4] {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let view = pdf_model::view::ViewState::of(&document);
    view.caret_at(&document, &page, at.0, at.1, offset)
        .expect("the widget under the point lays text out")
}

#[test]
fn a_caret_stands_where_the_next_character_will_be_drawn() {
    // `/Rect [20 40 180 70]`, left-justified, three characters at twelve points.
    let field = || text_field("abc", "", "");
    let (_, raster) = draw(field());
    let (first_ink, last_ink) = ink_span(&raster);

    let start = caret_of(field(), 0);
    let end = caret_of(field(), 3);

    // A caret has no width: both ends share an x, which is what lets a host stroke it at
    // whatever thickness its platform draws a text cursor at.
    assert!(
        (start[0] - start[2]).abs() < 0.001 && (end[0] - end[2]).abs() < 0.001,
        "a caret is a vertical segment: {start:?} {end:?}"
    );
    // Before the first character it is at the box's left edge, which is where the first glyph
    // starts — `/Rect`'s own edge inset by §12.5.4's border width, which this widget states
    // as the Table 168 default of 1.
    assert!(
        (start[0] - 21.0).abs() < 0.5,
        "the caret before a left-justified value sits at the left edge, not {}",
        start[0]
    );
    #[expect(
        clippy::cast_precision_loss,
        reason = "a column index on a 200-point page"
    )]
    let (first_ink, last_ink) = (first_ink as f32, last_ink as f32);
    assert!(
        (start[0] - first_ink).abs() < 2.0,
        "and within a pixel or two of the first mark at {first_ink}: {}",
        start[0]
    );
    // After the last character it is past the last mark and no further than one glyph beyond
    // it — the advance of a character rather than the width of its ink.
    assert!(
        end[0] > last_ink && end[0] < last_ink + 12.0,
        "the caret after the value stands just past the last mark at {last_ink}, not {}",
        end[0]
    );
    // And the segment spans one line: the standard 14 have no font descriptor, so
    // `variable_text`'s documented three-to-one split of the em is what states the ascent and
    // the descent, and at twelve points that is twelve points from end to end.
    let height = end[3] - end[1];
    assert!(
        (height - 12.0).abs() < 0.01,
        "one em of a twelve-point line, not {height}"
    );
}

#[test]
fn a_caret_in_an_empty_field_is_where_the_first_character_will_go() {
    // The case the layout skips when it is only drawing: an empty field draws nothing, and it
    // still has somewhere the next character goes — which is the whole of what a person clicking
    // into an untouched field is shown.
    let empty = caret_of(text_field("", "", ""), 0);
    let filled = caret_of(text_field("abc", "", ""), 0);
    assert!(
        (empty[0] - filled[0]).abs() < 0.001 && (empty[1] - filled[1]).abs() < 0.001,
        "an empty field's caret is where the same field's first character would be: \
         {empty:?} against {filled:?}"
    );
}

#[test]
fn a_caret_follows_the_quadding_the_field_states() {
    // Table 228's `/Q`: with the value centred, the place the *next* character goes moves with
    // the line rather than staying at the box's edge. Both carets are taken at the end of the
    // same value, so the only difference between them is the clause.
    let left = caret_of(text_field("abc", "/Q 0", ""), 3);
    let centred = caret_of(text_field("abc", "/Q 1", ""), 3);
    let right = caret_of(text_field("abc", "/Q 2", ""), 3);
    assert!(
        left[0] < centred[0] && centred[0] < right[0],
        "left {left:?}, centred {centred:?}, right {right:?}"
    );
    // Right-justified text ends at the right edge of the box, so the caret after the last
    // character stands there.
    assert!(
        (right[0] - 179.0).abs() < 0.5,
        "the caret after a right-justified value sits at the right edge, not {}",
        right[0]
    );
}

#[test]
fn a_caret_in_a_multiline_field_moves_down_a_line_at_a_time() {
    // Table 231 bit 13 with a value that wraps: an offset in the second line's characters puts
    // the caret on the second line, which is lower and further left than the end of the first.
    let value = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
    let field = || {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 10 100 90] /F 4 /FT /Tx /Ff 4096 \
                 /T (field) /V ({value}) /DA (/Helv 10 Tf 0 g) >>"
            ),
        )
    };
    let first = caret_in(field(), 0, (60.0, 50.0));
    let last = caret_in(field(), value.len(), (60.0, 50.0));
    assert!(
        last[1] < first[1] - 10.0,
        "the end of a wrapped value is at least one line below its start: {first:?} {last:?}"
    );
    assert!(
        first[1] > 70.0,
        "and a multiline field's first line starts at the top of its box, not {}",
        first[1]
    );
}

#[test]
fn a_caret_in_a_comb_field_stands_at_the_next_cell() {
    // Table 231 bit 25 divides the box into `/MaxLen` positions, so the place the next character
    // goes is a *cell* rather than a gap between glyphs: eight cells across the 158 points inside
    // `/Rect [20 40 180 70]`'s border are 19.75 apart, and each caret is one cell on from the
    // last.
    let comb = || {
        pdf_with(
            "",
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /Ff 16777216 \
             /MaxLen 8 /T (field) /V (1234) /DA (/Helv 12 Tf 0 g) >>",
        )
    };
    let cells: Vec<f32> = (0..5).map(|at| caret_of(comb(), at)[0]).collect();
    for pair in cells.windows(2) {
        let step = pair[1] - pair[0];
        assert!(
            (step - 19.75).abs() < 0.01,
            "one comb of 19.75 points, not {step} ({cells:?})"
        );
    }
}

/// Which byte a point inside a value names, from the same fixtures the caret is measured on.
///
/// The caret's inverse, and **the standard states neither**: nothing in ISO 32000-2 describes a
/// text cursor, a click that places one or a selection inside a field's value. What is checked is
/// therefore the relation the two halves have to each other rather than a clause — an offset fed
/// to `caret_at` gives a place, and that place fed back to `offset_at` gives the offset (ADR
/// 0225).
fn offset_at(bytes: Vec<u8>, point: (f32, f32)) -> usize {
    offset_in(bytes, point, (100.0, 55.0))
}

/// The same, naming the widget from a point the caller chooses.
fn offset_in(bytes: Vec<u8>, point: (f32, f32), at: (f32, f32)) -> usize {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let view = pdf_model::view::ViewState::of(&document);
    view.offset_at(&document, &page, at, point)
        .expect("the widget under the point lays text out")
}

/// The shapes covering a range of a value, in default user space.
fn selection_of(bytes: Vec<u8>, from: usize, to: usize) -> Vec<[f32; 8]> {
    selection_in(bytes, from, to, (100.0, 55.0))
}

/// The same, naming the widget from a point the caller chooses.
fn selection_in(bytes: Vec<u8>, from: usize, to: usize, at: (f32, f32)) -> Vec<[f32; 8]> {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let view = pdf_model::view::ViewState::of(&document);
    view.field_selection(&document, &page, at, (from, to))
        .expect("the widget under the point lays text out")
}

#[test]
fn a_point_names_the_byte_whose_caret_stands_there() {
    // The round trip, over every position of the value: the caret for an offset is a place, and
    // that place names the offset again. Anything that moved the glyphs without moving the
    // boundaries — or the other way round — breaks this and nothing else in the file.
    let field = || text_field("abc", "", "");
    for offset in 0..=3 {
        let caret = caret_of(field(), offset);
        let middle = f32::midpoint(caret[1], caret[3]);
        assert_eq!(
            offset_at(field(), (caret[0], middle)),
            offset,
            "the caret at {offset} is at {caret:?}, and that point names {offset} again"
        );
    }
}

#[test]
fn a_point_outside_the_value_names_the_end_it_is_nearest() {
    // **Nearest rather than inside**, which is the choice a point in the empty part of a field
    // forces: a press a host has already decided belongs to the field has to leave the cursor
    // somewhere. `/Rect [20 40 180 70]` holds three characters at the left, so the right half of
    // the box is past the value entirely.
    let field = || text_field("abc", "", "");
    assert_eq!(offset_at(field(), (175.0, 55.0)), 3, "past the last glyph");
    assert_eq!(offset_at(field(), (21.0, 55.0)), 0, "before the first");
    // And an empty field answers the only offset it has rather than refusing, which is what a
    // click into an untouched field is.
    assert_eq!(offset_at(text_field("", "", ""), (100.0, 55.0)), 0);
}

#[test]
fn a_point_in_a_multiline_field_names_the_line_it_landed_on() {
    // Table 231 bit 13, with the same wrapped value the caret test uses: a point on the second
    // line names a byte after the first line's characters, which is the case a host cannot work
    // out for itself — where `wrap` broke the value is this crate's alone.
    let value = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
    let field = || {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 10 100 90] /F 4 /FT /Tx /Ff 4096 \
                 /T (field) /V ({value}) /DA (/Helv 10 Tf 0 g) >>"
            ),
        )
    };
    let first = caret_in(field(), 0, (60.0, 50.0));
    let second_line = first[1] - 12.0;
    let offset = offset_in(field(), (25.0, second_line), (60.0, 50.0));
    assert!(
        offset > 0 && offset < value.len(),
        "a point on the second line is inside the value, not {offset}"
    );
    // And it is where the caret goes back to: the two agree on the line as well as on the byte.
    // The caret is a segment from the line's descent to its ascent, so what "the same line" means
    // is that the point is between its ends.
    let back = caret_in(field(), offset, (60.0, 50.0));
    assert!(
        back[1] <= second_line && second_line <= back[3],
        "the offset a second-line point named puts the caret back on that line: {back:?} \
         against {second_line}"
    );
    assert!(
        back[1] < first[1],
        "and below the first line: {back:?} against {first:?}"
    );
}

#[test]
fn a_point_in_a_comb_field_names_the_cell_it_landed_on() {
    // Table 231 bit 25's eight cells of 19.75 points across `/Rect [20 40 180 70]`, so the third
    // cell begins at 20 + 1 + 2 × 19.75 = 60.5 and a point in the middle of it names the byte
    // that cell holds.
    let comb = || {
        pdf_with(
            "",
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /Ff 16777216 \
             /MaxLen 8 /T (field) /V (1234) /DA (/Helv 12 Tf 0 g) >>",
        )
    };
    for cell in 0..4_usize {
        #[expect(clippy::cast_precision_loss, reason = "four cells")]
        let middle = 21.0 + (cell as f32 + 0.5) * 19.75;
        assert_eq!(
            offset_at(comb(), (middle, 55.0)),
            cell,
            "the middle of cell {cell} names the character in it"
        );
    }
}

#[test]
fn a_selection_covers_the_glyphs_between_two_offsets() {
    // One shape for a single-line value, and it runs from the caret at one end to the caret at
    // the other — the two are the same arithmetic, which is the property that keeps a highlight
    // under the text a person swept rather than beside it.
    let field = || text_field("abc", "", "");
    let start = caret_of(field(), 1);
    let end = caret_of(field(), 3);
    let quads = selection_of(field(), 1, 3);
    assert_eq!(quads.len(), 1, "one line, one shape: {quads:?}");
    let quad = quads[0];
    let (left, right) = (quad[0].min(quad[2]), quad[0].max(quad[2]));
    assert!(
        (left - start[0]).abs() < 0.001 && (right - end[0]).abs() < 0.001,
        "the shape runs between the two carets: {quad:?} against {start:?} and {end:?}"
    );
    // And it is as tall as the caret is, so a host draws a highlight the height of its cursor.
    let (low, high) = (quad[1].min(quad[5]), quad[1].max(quad[5]));
    assert!(
        (high - low - (start[3] - start[1])).abs() < 0.001,
        "the shape is one line tall: {quad:?} against {start:?}"
    );
    // Two equal offsets select nothing, which is what a caret is: the shapes are absent rather
    // than a rectangle of no width, because a host draws the caret itself for that.
    assert_eq!(selection_of(field(), 2, 2), [] as [[f32; 8]; 0]);
    // The order of the two ends does not change what is between them.
    let backwards = selection_of(field(), 3, 1);
    assert_eq!(backwards.len(), 1);
    assert!((backwards[0][0] - quad[0]).abs() < 0.001);
}

#[test]
fn a_selection_across_a_wrap_is_one_shape_per_line() {
    // **The case that makes this a question of its own rather than two carets.** A host holding
    // both ends of a selection could join them itself on one line; where §12.7.5.3's Multiline
    // flag let `wrap` break the value, the lines between the ends are this crate's to name.
    let value = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
    let field = || {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 10 100 90] /F 4 /FT /Tx /Ff 4096 \
                 /T (field) /V ({value}) /DA (/Helv 10 Tf 0 g) >>"
            ),
        )
    };
    let whole = selection_in(field(), 0, value.len(), (60.0, 50.0));
    assert!(
        whole.len() > 1,
        "a wrapped value selected end to end covers every line it wrapped onto: {whole:?}"
    );
    // Each shape is a line further down the box than the one before it, in the order the lines
    // are shown.
    for pair in whole.windows(2) {
        assert!(
            pair[1][1] < pair[0][1],
            "the shapes run down the box: {pair:?}"
        );
    }
}

/// An annotation a person drew, typed into, and asked where the cursor is (§12.5.6.6).
///
/// **The three questions ADR 0211 and ADR 0225 answered for a field, asked of an annotation.**
/// §12.5.6.6 sends its own subtype to §12.7.4.3 — "[s]ubclause 12.7.4.3, 'Variable text',
/// describes the process of using these entries to generate the appearance of the text in these
/// annotations" — so the layout is the same layout and the caret is the same arithmetic; what this
/// pins is that the *way in* reaches it. Nothing in the corpus can: no document contains an
/// annotation this program added, by construction.
#[test]
fn a_free_text_annotation_a_person_added_answers_the_carets_three_questions() {
    let bytes = standalone_annotation_pdf("", "<< /Type /Annot /Subtype /Link /Rect [0 0 1 1] >>");
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let id = page
        .id
        .expect("a page reached through the tree is an object");
    let mut view = pdf_model::view::ViewState::of(&document);
    let annotation = view
        .add_free_text(&document, id, [20.0, 40.0, 180.0, 70.0], "abc", [0.0; 3])
        .expect("a rectangle with area is something to write in");

    // Inside the rectangle, which is what names the annotation — the same rule `Query::FieldAt`
    // and every question beside it follow.
    let at = (100.0, 55.0);
    let start = view
        .caret_at(&document, &page, at.0, at.1, 0)
        .expect("the annotation under the point lays text out");
    let end = view
        .caret_at(&document, &page, at.0, at.1, 3)
        .expect("and at the end of its text");
    assert!(
        (start[0] - start[2]).abs() < 0.001,
        "a caret is a vertical segment: {start:?}"
    );
    assert!(
        (start[0] - 20.0).abs() < 0.5,
        "Table 177 states no border inset for the text, so a left-quadded line starts at /Rect's \
         own left edge, not {}",
        start[0]
    );
    assert!(
        end[0] > start[0],
        "three characters later the caret has moved right: {start:?} {end:?}"
    );

    // The inverse, which is what a click needs: an offset handed back as a point comes back as
    // the offset (ADR 0225's round trip, on the other subtype).
    for offset in 0..=3 {
        let caret = view
            .caret_at(&document, &page, at.0, at.1, offset)
            .expect("a caret at every boundary of the value");
        let middle = (
            f32::midpoint(caret[0], caret[2]),
            f32::midpoint(caret[1], caret[3]),
        );
        assert_eq!(
            view.offset_at(&document, &page, at, middle),
            Some(offset),
            "the point the caret stands at names the byte it stands before"
        );
    }

    // And a selection over the whole of it is one line's worth of shape.
    let shapes = view
        .field_selection(&document, &page, at, (0, 3))
        .expect("a range of the annotation's own text");
    assert_eq!(shapes.len(), 1, "one line, one shape: {shapes:?}");

    // Then what a person typed reaches the page, and it is the text they typed rather than the
    // empty box they drew.
    assert!(view.set_free_text(&document, annotation, "abcdef"));
    let raster = draw_with(&document, &page, &view);
    let (first, last) = ink_span(&raster);
    assert!(
        first >= 20 && last <= 180,
        "the text escaped the annotation: {first}..{last}"
    );
    let wider = last;
    assert!(view.set_free_text(&document, annotation, "a"));
    let (_, last) = ink_span(&draw_with(&document, &page, &view));
    assert!(
        last < wider,
        "one character inks less far than six: {last} against {wider}"
    );
}

/// The **file's own** free text annotation, retyped, redrawn and written back (§12.5.6.6, §7.5.6).
///
/// Three claims in one fixture, because they are one mechanism seen at three places:
///
/// - **The stored appearance is set aside.** Table 177 makes the file's own `/AP` decisive over
///   its `/DA` — "[t]he annotation dictionary's AP entry, if present, shall take precedence over
///   the DA entry" — and that is a precedence between two things the *file* says about one text.
///   Once a person has changed the text, the stream describes an annotation that no longer exists,
///   and §12.5.6.6 states where the appearance comes from instead: "12.7.4.3, 'Variable text',
///   describes the process of using these entries to generate the appearance of the text in these
///   annotations". The fixture's stored stream fills the whole rectangle, so a page still drawing
///   it is unmistakable.
/// - **The saved file says what the viewer showed**, which is the assertion that makes the other
///   two worth having: the update is read back through a second `Document` and drawn, and its ink
///   is compared with the ink of the state that was saved.
/// - **Replaced rather than spliced.** §12.7.4.3's closing paragraph appends where a stream holds
///   no `/Tx` marked content, which for this subtype would draw the new text on top of the old —
///   56 of the corpus's 67 free text appearance streams have no such region
///   (`examples/free_text_census`). The fixture's stream has none either, so an append would leave
///   the block behind.
#[test]
fn a_free_text_annotation_the_file_states_is_retyped_redrawn_and_written_back() {
    let bytes = standalone_annotation_pdf_with_appearance(
        "",
        "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 /Contents (the producer's) \
         /DA (/Helv 12 Tf 0 g) /Border [0 0 0] /AP << /N 6 0 R >> >>",
        // The producer's own appearance, and deliberately nothing like text: a solid block over
        // the whole rectangle, with no `/Tx` marked-content region to splice into.
        "0 0 0 rg 0 0 160 30 re f",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annotation = pdf_syntax::ObjectId::new(5, 0);

    let stored = draw_with(&document, &page, &pdf_model::view::ViewState::of(&document));
    let filled = inked_columns(&stored).len();
    assert!(
        filled >= 150,
        "the file's own appearance fills its rectangle: {filled} columns"
    );

    let mut view = pdf_model::view::ViewState::of(&document);
    assert_eq!(
        view.free_text_at(&document, &page, 100.0, 55.0),
        Some((annotation, "the producer's".to_owned())),
        "a point inside the rectangle names the file's own annotation and what it says"
    );
    assert_eq!(
        view.free_text_ink(&document, &page, 100.0, 55.0),
        Some([0.0; 3]),
        "its `/DA` says `0 g`"
    );
    assert!(
        view.set_free_text(&document, annotation, "i"),
        "an annotation the file states takes the text"
    );
    assert!(
        !view.set_free_text(&document, pdf_syntax::ObjectId::new(3, 0), "i"),
        "the page is not a free text annotation"
    );

    let retyped = draw_with(&document, &page, &view);
    let narrow = inked_columns(&retyped).len();
    assert!(
        narrow < 20,
        "one character replaces the block rather than joining it: {narrow} columns"
    );

    // §7.5.6, and the assertion the other two exist for: what the next reader sees.
    let written = view.save(&document).expect("the fixture can be written");
    assert!(written.unappeared.is_empty(), "{:?}", written.unappeared);
    let reopened = Document::open(written.bytes).expect("what was written is a PDF");
    let reopened_page = pdf_model::Pages::new(&reopened).get(0).expect("page one");
    let dict = reopened
        .get(annotation)
        .as_dict()
        .cloned()
        .expect("the annotation was replaced rather than removed");
    assert_eq!(
        contents_of(&reopened, &dict).as_deref(),
        Some("i"),
        "Table 166's /Contents is what the person typed"
    );
    let saved = draw_with(
        &reopened,
        &reopened_page,
        &pdf_model::view::ViewState::of(&reopened),
    );
    assert_eq!(
        inked_columns(&saved),
        inked_columns(&retyped),
        "the saved file draws the annotation the viewer was drawing"
    );
}

/// A retyped note's saved file states one text, not two (review 2379-N01, ADR 5560).
///
/// Table 172's `/RC` is "\[a] rich text string … that shall be displayed in the popup window when
/// the annotation is opened", Table 177's is the one that "shall be used to generate the
/// appearance", and §12.5.6.2's NOTE 1 expects either to say what `/Contents` says. A retyping
/// that wrote `/Contents` and left the producer's `/RC` handed the next reader the text the person
/// replaced. Both kinds of note are retyped and saved here, and each reopened dictionary states no
/// `/RC`; the free text keeps its `/DS`, the style its new appearance was drawn in.
#[test]
fn a_retyped_note_leaves_no_rich_text_saying_the_old_words() {
    let rich = "/RC (<?xml version=\"1.0\"?><body xmlns=\"http://www.w3.org/1999/xhtml\"><p>old</p></body>)";
    for (subtype, extra) in [
        (
            "FreeText",
            "/DA (/Helv 12 Tf 0 g) /DS (font: Helvetica 12pt)",
        ),
        ("Text", ""),
    ] {
        let bytes = standalone_annotation_pdf_with_appearance(
            "",
            &format!(
                "<< /Type /Annot /Subtype /{subtype} /Rect [20 40 180 70] /F 4 /Contents (old) \
                 {rich} {extra} /Border [0 0 0] /AP << /N 6 0 R >> >>"
            ),
            "0 0 0 rg 0 0 10 10 re f",
        );
        let document = Document::open(bytes).expect("the fixture is a valid PDF");
        let annotation = pdf_syntax::ObjectId::new(5, 0);
        let mut view = pdf_model::view::ViewState::of(&document);
        let took = if subtype == "FreeText" {
            view.set_free_text(&document, annotation, "new")
        } else {
            view.set_note_text(&document, annotation, "new")
        };
        assert!(took, "the {subtype} annotation takes the text");
        let written = view.save(&document).expect("the fixture can be written");
        let reopened = Document::open(written.bytes).expect("what was written is a PDF");
        let dict = reopened
            .get(annotation)
            .as_dict()
            .cloned()
            .expect("the annotation was replaced rather than removed");
        assert_eq!(
            contents_of(&reopened, &dict).as_deref(),
            Some("new"),
            "{subtype}: Table 166's /Contents is what the person typed"
        );
        assert!(
            dict.get("RC").is_none(),
            "{subtype}: no rich text still says the replaced words: {:?}",
            dict.get("RC")
        );
        if subtype == "FreeText" {
            assert!(dict.get("DS").is_some(), "the default style stays");
        }
    }
}

/// The same edit on a **producer's** annotation rather than on a fixture (§12.5.6.6, §7.5.6).
///
/// Trap 4, one clause over: the fixture above is written by the test that reads it, and
/// `tracemonkey_freetext.pdf` is written by Firefox — its annotation states `/Rect [446.4 509.1
/// 504.3 529]`, `/DA (/Helv 10 Tf 0 g)`, `/Contents (Hello World)` and an `/AP` whose stream this
/// program did not compose. What is asserted is what a next reader sees: the annotation is found by
/// a point on its own page, retyped, written, reopened, and read back.
#[test]
fn a_corpus_documents_own_free_text_annotation_is_retyped_and_written_back() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/tracemonkey_freetext.pdf");
    let Ok(bytes) = std::fs::read(&path) else {
        println!("skipped: the doc/pdf.js submodule is not checked out");
        return;
    };
    let document = Document::open(bytes).expect("tracemonkey_freetext.pdf opens");
    let pages = pdf_model::Pages::new(&document);
    let mut view = pdf_model::view::ViewState::of(&document);

    // The point is taken from the *document* rather than from the code under test, which is trap
    // 12a's rule: the annotation's own rectangle names its middle.
    let (index, annotation, before) = (0..pages.len())
        .find_map(|index| {
            let page = pages.get(index)?;
            let annots = document.get_key(&page.dict, "Annots");
            let id = annots
                .as_array()?
                .iter()
                .filter_map(pdf_syntax::Object::as_reference)
                .find(|id| {
                    document
                        .get(*id)
                        .as_dict()
                        .map(|dict| document.get_key(dict, "Subtype"))
                        .and_then(|subtype| {
                            subtype.as_name().map(|name| name.as_bytes() == b"FreeText")
                        })
                        .unwrap_or(false)
                })?;
            let dict = document.get(id).as_dict().cloned()?;
            let rect = document.get_key(&dict, "Rect");
            let mut corners = rect
                .as_array()?
                .iter()
                .filter_map(|value| document.resolve(value).as_number());
            let (x0, y0, x1, y1) = (
                corners.next()?,
                corners.next()?,
                corners.next()?,
                corners.next()?,
            );
            // A page coordinate, so the narrowing is exact for anything a `/MediaBox` admits.
            let middle = (
                f64_as_f32(f64::midpoint(x0, x1)),
                f64_as_f32(f64::midpoint(y0, y1)),
            );
            let (found, text) = view.free_text_at(&document, &page, middle.0, middle.1)?;
            (found == id).then_some((index, id, text))
        })
        .expect("the document states a free text annotation with a rectangle");
    assert_eq!(before, "Hello World", "the producer's own text");

    assert!(view.set_free_text(&document, annotation, "reread"));
    let written = view.save(&document).expect("the document can be written");
    assert!(written.unappeared.is_empty(), "{:?}", written.unappeared);

    let reopened = Document::open(written.bytes).expect("what was written is a PDF");
    let page = pdf_model::Pages::new(&reopened)
        .get(index)
        .expect("the page the annotation is on");
    let dict = reopened
        .get(annotation)
        .as_dict()
        .cloned()
        .expect("the annotation survives");
    assert_eq!(contents_of(&reopened, &dict).as_deref(), Some("reread"));
    // And a reader that never heard of this edit draws the new text, because the appearance was
    // replaced with it: the file's own `/AP` is what Table 177 makes decisive.
    let interpretation = pdf_model::interpret(&reopened, &page);
    assert!(
        interpretation.text.contains("reread"),
        "the page reads back the new note: {:?}",
        interpretation.text
    );
}

/// Table 167's bit 8 and bit 10 are not the same flag, and the table says so (§12.5.3).
///
/// **A pair of fixtures differing only in that rule**, which is trap 8's shape and is the only way
/// to see this one: the corpus's 73 free text annotations carry bit 10 once and bit 8 three times,
/// never on the same annotation, and no document at all pairs them (`examples/free_text_census`).
///
/// §12.5.3's Table 167, bit 8:
///
/// > If set, do not allow the annotation to be deleted or its properties (including position and
/// > size) to be modified by the user.
///
/// and bit 10:
///
/// > If set, do not allow the contents of the annotation to be modified by the user.
///
/// Bit 8's row goes on to say — in prose here rather than as a quotation, because `doc/md/`'s
/// conversion splits *changes* into "chang es" and the sentence cannot be checked against it —
/// that the flag does not restrict changes to the annotation's contents, naming a form field's
/// value as the example. The PDF has the word whole; `pdftotext -layout` is where that was
/// settled, which is the handover's rule for a gate that accuses the standard of a gap.
///
/// So one of the two restricts this operation and the other explicitly does not — and what either
/// produces is a **reason** rather than a refusal, because `CLAUDE.md` makes obeying a document's
/// restrictions the reader's own policy. `pdf_model` is asked, `viewer_core` decides.
#[test]
fn table_167s_locked_flag_is_not_its_locked_contents_flag() {
    use pdf_model::restriction::{Operation, Restriction, asserted};

    let annotation = pdf_syntax::ObjectId::new(5, 0);
    // 4 is Table 167 bit 3, Print, which both carry so that the two files differ in one bit only.
    for (flags, expected) in [
        (4 | (1 << 9), vec![Restriction::AnnotationLocked]),
        (4 | (1 << 7), Vec::new()),
    ] {
        let document = Document::open(standalone_annotation_pdf(
            "",
            &format!(
                "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F {flags} \
                 /Contents (locked?) /DA (/Helv 12 Tf 0 g) /Border [0 0 0] >>"
            ),
        ))
        .expect("the fixture is a valid PDF");
        assert_eq!(
            asserted(&document, Operation::Annotate, None, Some(annotation)),
            expected,
            "/F {flags}"
        );
        // And the model itself does neither: a refusal at the point of the operation could never
        // become `CLAUDE.md`'s *ask*, which is what `crate::restriction` exists to keep possible.
        let mut view = pdf_model::view::ViewState::of(&document);
        assert!(
            view.set_free_text(&document, annotation, "typed"),
            "/F {flags}: the flag is read where a host can apply a policy to it, not here"
        );
    }
}

/// A note whose text a person removed draws nothing, and does not fall back to Table 177's `/RC`.
///
/// The distinction [`pdf_model::view::AnnotationView::contents`] exists for. `/RC` is the file's
/// *second* statement of the same text — §12.5.6.2 NOTE 1 makes the two "textually equivalent" —
/// so a reader that fell back to it would answer an empty note with the producer's words. That is
/// the same rule §12.7.6.3 states for a field: "its V entry shall be removed", and a cleared value
/// is not an untouched one.
#[test]
fn clearing_a_free_text_annotation_does_not_uncover_its_rich_text() {
    let document = Document::open(standalone_annotation_pdf(
        "",
        "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 /Contents (mmmmmmmmmm) \
         /RC (wwwwwwwwww) /DA (/Helv 12 Tf 0 g) /Border [0 0 0] >>",
    ))
    .expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annotation = pdf_syntax::ObjectId::new(5, 0);

    let mut view = pdf_model::view::ViewState::of(&document);
    assert!(
        !inked_columns(&draw_with(&document, &page, &view)).is_empty(),
        "the file's own text is drawn"
    );
    assert!(view.set_free_text(&document, annotation, ""));
    assert!(
        inked_columns(&draw_with(&document, &page, &view)).is_empty(),
        "an emptied note draws nothing at all"
    );

    // And the saved file says the same: no `/Contents`, and an appearance that draws nothing —
    // §12.5.2's Table 166 asks a writer for the dictionary, and Table 177 makes the stream decisive
    // over `/DA`, so it must not draw the producer's words.
    let written = view.save(&document).expect("the fixture can be written");
    let reopened = Document::open(written.bytes).expect("what was written is a PDF");
    let dict = reopened
        .get(annotation)
        .as_dict()
        .cloned()
        .expect("replaced");
    assert!(
        contents_of(&reopened, &dict).is_none_or(|text| text.is_empty()),
        "the note is empty in the file too"
    );
    let appearances = reopened.get_key(&dict, "AP");
    let normal = reopened.get_key(
        appearances.as_dict().expect("an appearance dictionary"),
        "N",
    );
    let content = reopened
        .decoded_stream_data(normal.as_stream().expect("its /N is a stream"))
        .expect("the stream decodes");
    assert!(
        content.iter().all(u8::is_ascii_whitespace),
        "and its appearance stream draws nothing it no longer says"
    );
}

/// A free text annotation carrying whatever Table 177 entries the caller states.
///
/// One builder for the callout tests below, so that a pair of fixtures differs in the entry
/// under test and in nothing else — trap 8's shape, and the only shape available here: **no
/// corpus document states a `/CL` at all**, on any page, which `examples/free_text_census`
/// counts. The `/Rect` is `[20 40 180 70]` and every callout below runs in the empty half of the
/// page under it, so the marks the callout makes and the marks the text makes never meet.
fn callout_annotation(entries: &str) -> Vec<u8> {
    pdf_with_field_list(
        "",
        &format!(
            "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 /Contents (visible) \
             /DA (/Helv 12 Tf 0 g) /Border [0 0 0] {entries} >>"
        ),
        "",
        "",
        "",
        "",
    )
}

/// Every point below the annotation's rectangle that a mark reached, in PDF coordinates.
///
/// The text sits at y 40 and above, so this is the callout's ink and nothing else.
fn callout_ink(raster: &pdf_render::Raster) -> Vec<(u32, u32)> {
    let mut points = Vec::new();
    for y in 0..38 {
        for x in 0..raster.width {
            let row = raster.height.saturating_sub(1).saturating_sub(y);
            if opacity(raster, x, row) > 0 {
                points.push((x, y));
            }
        }
    }
    points
}

/// Table 177's `/CL` drawn: two points make a straight line and three bend at the knee.
///
/// ISO 32000-2 §12.5.6.6, Table 177:
///
/// > Six numbers [ x 1 y 1 x 2 y 2 x 3 y 3 ] represent the starting, knee point, and ending
/// > coordinates of the line in default user space, as shown in "Figure 79 - Free text
/// > annotation with callout". Four numbers [ x 1 y 1 x 2 y 2 ] represent the starting and
/// > ending coordinates of the line.
///
/// The pair differs in that sentence alone. Both start at (30, 10) and end at (60, 40); the
/// three-point one puts its knee at (30, 25), so its first leg is the vertical x = 30 while the
/// straight one is at x = 40 by the time it reaches y = 20. Each fixture is inked where the other
/// is not, which is what makes this a test of the rule rather than of "something was drawn".
///
/// **It is also the check that a callout is not clipped to `/Rect`.** The whole line lies below
/// the annotation's rectangle, and ADR 0193's rule is why it survives: this entry's coordinates
/// are "in default user space", exactly as §12.5.6.7's `/L` is, so `/Rect` is not a box the marks
/// are inside.
#[test]
fn a_callout_lines_knee_is_where_its_third_pair_of_coordinates_puts_it() {
    let (straight_reports, straight) =
        draw(callout_annotation("/IT /FreeTextCallout /CL [30 10 60 40]"));
    let (bent_reports, bent) = draw(callout_annotation(
        "/IT /FreeTextCallout /CL [30 10 30 25 60 40]",
    ));
    assert!(straight_reports.is_empty(), "{straight_reports:?}");
    assert!(bent_reports.is_empty(), "{bent_reports:?}");

    let straight = callout_ink(&straight);
    let bent = callout_ink(&bent);
    assert!(
        straight.contains(&(40, 20)) && !straight.contains(&(30, 20)),
        "the two-point line runs diagonally: {straight:?}"
    );
    assert!(
        bent.contains(&(30, 20)) && !bent.contains(&(40, 20)),
        "the three-point line goes up from its start before it turns: {bent:?}"
    );
}

/// Table 177's `/LE` puts one of Table 179's shapes at (x1, y1) and nowhere else.
///
/// ISO 32000-2 §12.5.6.6, Table 177:
///
/// > The name shall specify the line ending style for the endpoint defined by the pairs of
/// > coordinates ( x 1 , y 1 ).
///
/// So the pair below states the same `/CL` and differs in `/LE` alone: the ending adds marks
/// around the *start*, which is Figure 79's arrow tip, and adds none around the end that meets
/// the note. Table 179's shapes are §12.5.6.7's and are drawn by the same code, so what this
/// asserts is the wiring — one name rather than an array of two, and the endpoint the table
/// names.
#[test]
fn a_callouts_line_ending_decorates_the_end_the_table_names() {
    let plain = callout_ink(&draw(callout_annotation("/IT /FreeTextCallout /CL [30 10 60 40]")).1);
    let (reports, arrowed) = draw(callout_annotation(
        "/IT /FreeTextCallout /CL [30 10 60 40] /LE /ClosedArrow",
    ));
    assert!(reports.is_empty(), "{reports:?}");
    let arrowed = callout_ink(&arrowed);

    let extra: Vec<(u32, u32)> = arrowed
        .iter()
        .copied()
        .filter(|point| !plain.contains(point))
        .collect();
    assert!(!extra.is_empty(), "the ending marks the page");
    for (x, y) in extra {
        assert!(
            x < 40 && y < 20,
            "every mark the ending added is at the start (30, 10), not at the end (60, 40): \
             ({x}, {y})"
        );
    }
}

/// Table 177 makes `/CL` meaningful under one intent, and the other two draw nothing.
///
/// Table 177 gives `/IT` three values with `FreeText` the default, and says of the third that the
/// annotation "is intended to function as a click-to-type or typewriter object and **no callout
/// line is drawn**". So the same six numbers mean a line under one intent and nothing under the
/// others — and nothing is *reported* under the others either, because a report names what this
/// program owes and the table owes a mark only where it says one is meaningful (trap 11).
#[test]
fn a_callout_line_is_drawn_only_under_the_intent_that_makes_it_meaningful() {
    let line = "/CL [30 10 30 25 60 40] /LE /OpenArrow";
    let asked = draw(callout_annotation(&format!("/IT /FreeTextCallout {line}")));
    assert!(asked.1.width > 0 && !callout_ink(&asked.1).is_empty());

    for intent in ["/IT /FreeTextTypeWriter ", "/IT /FreeText ", ""] {
        let (reports, raster) = draw(callout_annotation(&format!("{intent}{line}")));
        assert!(
            callout_ink(&raster).is_empty(),
            "{intent:?} draws no callout line"
        );
        assert!(
            reports.is_empty(),
            "and owes nothing for an entry the table calls meaningless: {reports:?}"
        );
    }
}

/// `/RD` insets the text and leaves the callout where the page put it.
///
/// Table 177 states the two in different spaces on purpose: the inner rectangle "is where the
/// annotation's text should be displayed", while `/CL`'s numbers are "in default user space". The
/// pair below states the same callout and differs in `/RD` alone, so the text moves and the line
/// does not — which is the entry that makes a `/Rect` big enough for both readable at all.
#[test]
fn a_free_texts_inner_rectangle_moves_its_text_and_not_its_callout() {
    let line = "/IT /FreeTextCallout /CL [30 10 30 25 60 40]";
    let (_, flush) = draw(callout_annotation(line));
    let (_, inset) = draw(callout_annotation(&format!("{line} /RD [40 0 0 0]")));

    assert_eq!(
        callout_ink(&flush),
        callout_ink(&inset),
        "the callout is in the page's space and `/RD` says nothing about it"
    );
    let (flush, inset) = (inked_columns(&flush), inked_columns(&inset));
    let leftmost = |columns: &[u32]| columns.iter().copied().min().expect("something was drawn");
    assert!(
        leftmost(&inset) > leftmost(&flush),
        "and the text starts forty points further in: {:?} against {:?}",
        leftmost(&inset),
        leftmost(&flush)
    );
}

/// A free text annotation's text is given what its border leaves of the inner rectangle.
///
/// Table 177: "[t]he inner rectangle is where the annotation's text should be displayed", and the
/// border is "applied to the border of the inner rectangle"; §12.5.4 draws a border "completely
/// inside" the rectangle it borders. So a border six points wide paints the rectangle's outer six
/// points, and the text — whose caret stands where the first glyph is drawn — begins six points
/// further in than it does with no border, and no further (ADR 8713).
#[test]
fn a_free_texts_text_begins_inside_its_border() {
    let note = |border: &str| {
        pdf_with_field_list(
            "",
            &format!(
                "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 /Contents (visible) \
                 /DA (/Helv 12 Tf 0 g) {border} >>"
            ),
            "",
            "",
            "",
            "",
        )
    };
    let plain = caret_in(note("/Border [0 0 0]"), 0, (100.0, 55.0));
    let bordered = caret_in(note("/Border [0 0 6]"), 0, (100.0, 55.0));
    assert!(
        (bordered[0] - plain[0] - 6.0).abs() < 0.01,
        "the text starts the border's width further in: {bordered:?} against {plain:?}"
    );
}

/// What the callout refuses, and that it refuses out loud while still drawing what it can.
///
/// Two shapes of malformed statement, each named rather than guessed at (trap 5):
///
/// - **A `/CL` of five numbers.** Table 177 states "[a]n array of four or six numbers", and which
///   of five a reader should keep is not something the table answers.
/// - **A `/LE` outside Table 179.** The table's ten names are the whole of it, and the default
///   `None` answers an *absent* entry rather than an unreadable one — so the line is still drawn
///   and the ending is what is named, which is ADR 0075's rule applied one entry over.
#[test]
fn a_callout_this_reader_cannot_read_is_named_rather_than_invented() {
    let (reports, raster) = draw(callout_annotation(
        "/IT /FreeTextCallout /CL [30 10 30 25 60]",
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("/CL"), "{reports:?}");
    assert!(
        callout_ink(&raster).is_empty(),
        "and no line is drawn from a prefix of it"
    );
    assert!(
        !inked_columns(&raster).is_empty(),
        "while the note itself still says what it says"
    );

    let (reports, raster) = draw(callout_annotation(
        "/IT /FreeTextCallout /CL [30 10 30 25 60 40] /LE /Wedge",
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("/LE"), "{reports:?}");
    let drawn = callout_ink(&raster);
    let plain = callout_ink(
        &draw(callout_annotation(
            "/IT /FreeTextCallout /CL [30 10 30 25 60 40]",
        ))
        .1,
    );
    assert_eq!(
        drawn, plain,
        "the line is drawn without the ending it named"
    );
}

/// A text field whose `/DR` font states the descriptor given, at 24 points in a 60-point box.
///
/// One helper for the four tests below because the arithmetic they check is one arithmetic and
/// its inputs must not drift: §12.5.4's default border is one point wide and drawn inside
/// `/Rect`, so the box the text is laid out in is `[21 21 179 79]` and 58 points tall. A single
/// line is centred in it, which puts the baseline at `21 + (58 + 24(A − D))/2 − 24A`, or
/// **50 − 12(A + D)** for a pair `(A, D)` in ems — so a pair that raises `A + D` moves the
/// baseline *down*, by twelve points per em.
///
/// The value has no descender on purpose: with `HI` the topmost inked row is the baseline plus a
/// cap height, so a difference between two fixtures drawn in the same face is exactly the
/// difference between their baselines, and the face this machine substitutes cancels out.
fn field_with_descriptor(descriptor: &str) -> Vec<u8> {
    pdf_with_descriptor(
        "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 80] /F 4 /FT /Tx \
         /T (field) /V (HI) /DA (/Helv 24 Tf 0 g) >>",
        descriptor,
    )
}

/// The topmost row any glyph reached, in PDF y.
fn ink_top(bytes: Vec<u8>) -> u32 {
    let (_, raster) = draw(bytes);
    let rows = inked_rows(&raster);
    *rows.iter().max().expect("the value was drawn")
}

/// A pair no measurement of a face could produce is answered by the em-relative split.
///
/// ISO 32000-2 §9.8.1's Table 120 defines `/Ascent` as "[t]he maximum height above the baseline
/// reached by glyphs in this font" and `/Descent` as "[t]he maximum depth below the baseline
/// reached by glyphs in this font", both in glyph space — so `/Ascent 4000 /Descent -1140` is a
/// line five ems tall, which is a number in the wrong unit rather than a face. The old guard
/// asked only that the pair straddle the baseline and believed it, which put this field's
/// baseline at 50 − 12 × 2.86 = 15.7 points: *below its own rectangle*, where the clause's own
/// clip then took most of the value away. `pdf_font::measured_extent` refuses it and the split
/// answers, which is the same picture as a descriptor stating nothing at all (ADR 0216, 0240).
#[test]
fn a_fields_baseline_ignores_a_descriptor_that_cannot_be_a_measurement() {
    let refused = ink_top(field_with_descriptor("/Ascent 4000 /Descent -1140"));
    let silent = ink_top(field_with_descriptor(""));
    assert_eq!(
        refused, silent,
        "a pair the band refuses draws where a descriptor stating neither entry does"
    );
}

/// A pair the band believes is believed to the number, which is the control on the one above.
///
/// `/Ascent 1200 /Descent -300` is a 1.5 em line, inside the band, and `A + D` is 0.9 against the
/// split's 0.5 — so the baseline sits 12 × 0.4 = 4.8 points lower. A band that threw away true
/// statements would draw this at the same height as the fixture with no descriptor at all.
#[test]
fn a_fields_baseline_follows_a_descriptor_the_band_believes() {
    let stated = ink_top(field_with_descriptor("/Ascent 1200 /Descent -300"));
    let silent = ink_top(field_with_descriptor(""));
    let dropped = silent.saturating_sub(stated);
    assert!(
        (4..=6).contains(&dropped),
        "the stated pair moves the baseline 4.8 points down, not {dropped}"
    );
}

/// Table 120's sign convention is a convention, and a positive `/Descent` states a depth.
///
/// ISO 32000-2 §9.8.1's Table 120, on `/Descent`:
///
/// > The maximum depth below the baseline reached by glyphs in this font.
///
/// Issue #190 (published on pdf-issues.pdfa.org, ISO approved) adds the sentence that follows:
/// *The value shall be a number less than or equal to zero.*
///
/// Two sentences: the first defines a depth, which is a magnitude, and the second is how to write
/// it down. `/Ascent 905 /Descent 211` is Arial's real metrics with the second broken, so it is
/// read as the pair the first states — and the strongest form of that claim is that it draws
/// *identically* to the same file with the sign put back. The old guard refused it and the split
/// stood in, 2.3 points away. **A choice and not a clause**, argued in ADR 0216 and shared with a
/// field's baseline here. Errata Collection 3 (Issue #190) keeps both sentences' shape — the
/// amended floor is *less than or equal to zero*, and its inserted NOTE says font programs
/// write descenders in either sign while *PDF always expects negative values* — so the file
/// this fixture models is still malformed and the repair is still a repair.
#[test]
fn a_fields_baseline_reads_a_positive_descent_as_the_depth_it_states() {
    let unsigned = ink_top(field_with_descriptor("/Ascent 905 /Descent 211"));
    let signed = ink_top(field_with_descriptor("/Ascent 905 /Descent -211"));
    assert_eq!(
        unsigned, signed,
        "a descent written without its sign is the same face as one written with it"
    );
}

/// A `/Descent` of zero is a face whose glyphs stop at the baseline, not a face that said nothing.
///
/// Since Errata Collection 3 (Issue #190) that is the entry's own floor — *less than or equal to
/// zero* — rather than this program's reading of the published "negative number".
/// The old guard asked for `descent < 0` and fell back on `/Ascent 1000 /Descent 0`, which states
/// a line of exactly one em — §9.2.2's own nominal line, "arranged so that the nominal height of
/// tightly spaced lines of text is 1 unit". `A + D` is 1.0 against the split's 0.5, so believing
/// it puts the baseline six points lower.
#[test]
fn a_fields_baseline_reads_a_zero_descent_as_a_face_with_no_descenders() {
    let stated = ink_top(field_with_descriptor("/Ascent 1000 /Descent 0"));
    let silent = ink_top(field_with_descriptor(""));
    let dropped = silent.saturating_sub(stated);
    assert!(
        (5..=7).contains(&dropped),
        "a one-em line moves the baseline six points down, not {dropped}"
    );
}

// ---------------------------------------------------------------------------------------------
// A composite `/DA` font (§9.7, §12.7.4.3)
//
// **Trap 8's territory, and measured to be so**: `examples/variable_text_census` finds no corpus
// document whose `/DA` names a Type 0 font, so every rule below is defended by these fixtures and
// by nothing else. They come in pairs differing in one entry, which is the only construction that
// says *which* rule a difference is about.
//
// The descendant embeds no font program, deliberately. §9.7.4.2's substituted route is reached
// through `/ToUnicode`, so the glyph *shapes* are this machine's — and the **advances are not**:
// `/W` and `/DW` are the document's own statement (§9.7.4.3), so every position asserted here is
// the file's arithmetic rather than the installed face's.
// ---------------------------------------------------------------------------------------------

/// A one-page form whose `/DR` defines one composite font, assembled from §9.7's own parts.
///
/// `encoding` is written verbatim as Table 119's `/Encoding` — a predefined name, or `7 0 R` for
/// the `CMap` stream this writes. An empty `to_unicode` omits the entry rather than writing an
/// empty stream, because the absence is what one of the fixtures below is about.
fn composite_form(
    annotation: &str,
    encoding: &str,
    cmap: &str,
    to_unicode: &str,
    descendant: &str,
) -> Vec<u8> {
    let (width, height) = PAGE;
    let unicode_entry = if to_unicode.is_empty() {
        ""
    } else {
        "/ToUnicode 8 0 R"
    };
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] \
         /DR << /Font << /Comp 6 0 R >> >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] \
         /Resources << >> /Contents 4 0 R /Annots [5 0 R] >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n\
         5 0 obj\n{annotation}\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Helvetica /Encoding {encoding} \
         /DescendantFonts [9 0 R] {unicode_entry} >>\nendobj\n\
         7 0 obj\n<< /Type /CMap /CMapName /Fixture-H \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         /Length {} >>\nstream\n{cmap}\nendstream\nendobj\n\
         8 0 obj\n<< /Length {} >>\nstream\n{to_unicode}\nendstream\nendobj\n\
         9 0 obj\n<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Helvetica \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         {descendant} >>\nendobj\n",
        cmap.len().saturating_add(1),
        to_unicode.len().saturating_add(1)
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// An embedded `CMap` file (§9.7.5.3) with one codespace range and one `cidrange`.
fn cmap_program(codespace: &str, cid_range: &str) -> String {
    format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Fixture-H def\n/CMapType 1 def\n/WMode 0 def\n\
         1 begincodespacerange\n{codespace}\nendcodespacerange\n\
         1 begincidrange\n{cid_range}\nendcidrange\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    )
}

/// A `/ToUnicode` `CMap` (§9.10.3) mapping one run of codes to consecutive characters.
fn to_unicode_program(codespace: &str, bf_range: &str) -> String {
    format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         1 begincodespacerange\n{codespace}\nendcodespacerange\n\
         1 beginbfrange\n{bf_range}\nendbfrange\n\
         endcmap\nend\nend\n"
    )
}

/// Whether this machine can stand in for a composite fixture's `/Comp` font.
///
/// §9.7.4.2 leaves a composite font with no embedded program reachable only by character, so
/// `pdf-font` takes its stand-in from an `sfnt` face the machine offers and never from the
/// compiled-in fourteen. A machine with none refuses `/Comp` before any `/DA` is laid out, and
/// what the tests below would then be measuring is the font catalogue. Object 6 is the `/Type0`
/// font [`composite_form`] writes. ADR 1154.
fn machine_offers_a_face_for(fixture: &[u8]) -> bool {
    let document = Document::open(fixture.to_vec()).expect("the fixture is a valid PDF");
    let font = document.get(pdf_syntax::ObjectId {
        number: 6,
        generation: 0,
    });
    let Some(font) = font.as_dict() else {
        return true;
    };
    pdf_font::LoadedFont::machine_offers_a_substitute(&document, font)
}

/// The sentence a composite fixture prints where this machine cannot stand in for its font.
const NO_FACE: &str = "skipped: no sfnt face on this machine can stand in for the fixture's \
                       composite font";

/// The widget every composite fixture below hangs the same value on.
const COMPOSITE_WIDGET: &str = "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 \
                                /FT /Tx /T (field) /V (AB) /DA (/Comp 12 Tf 0 g) >>";

/// The same two glyphs, spelled in one-byte codes and in two-byte codes (§9.7.6.2).
///
/// > A sequence of one or more bytes shall be extracted from the string and matched against the
/// > codespace ranges in the CMap. That is, the first byte shall be matched against 1-byte
/// > codespace ranges; if no match is found, a second byte shall be extracted, and the 2-byte
/// > code shall be matched against 2-byte codespace ranges.
///
/// §12.7.4.3 has this processor *write* the string, so the sentence has to be obeyed in reverse:
/// the codespace decides how many bytes the code for a character occupies, and the same two
/// characters are a two-byte string in one of these files and a four-byte string in the other.
///
/// **The pair differs in one thing** — the bounds of the `begincodespacerange`, carried through
/// the `cidrange` and the `bfrange`, which state codes of that same length — while the CIDs, the
/// widths and the value are identical. So the picture must be identical too, and it is the
/// picture that is asserted rather than the bytes: a reader that wrote one byte where the
/// codespace asks for two produces a string that decodes to entirely different codes.
#[test]
fn a_composite_da_fonts_codes_are_as_long_as_its_codespace_says() {
    let narrow_fixture = composite_form(
        COMPOSITE_WIDGET,
        "7 0 R",
        &cmap_program("<00> <FF>", "<41> <5A> 1"),
        &to_unicode_program("<00> <FF>", "<41> <5A> <0041>"),
        "/DW 1000 /W [1 [500 500]]",
    );
    if !machine_offers_a_face_for(&narrow_fixture) {
        println!("{NO_FACE}");
        return;
    }
    let (narrow_reports, narrow) = draw(narrow_fixture);
    let (wide_reports, wide) = draw(composite_form(
        COMPOSITE_WIDGET,
        "7 0 R",
        &cmap_program("<0000> <FFFF>", "<0041> <005A> 1"),
        &to_unicode_program("<0000> <FFFF>", "<0041> <005A> <0041>"),
        "/DW 1000 /W [1 [500 500]]",
    ));

    assert!(narrow_reports.is_empty(), "{narrow_reports:?}");
    assert!(wide_reports.is_empty(), "{wide_reports:?}");
    let (start, end) = ink_span(&narrow);
    assert_eq!(
        (start, end),
        ink_span(&wide),
        "one value, two codespaces, two different places"
    );
    // **The span says whose advances placed the glyphs.** The pen starts at the box's left edge
    // and moves 500/1000 of an em at 12 points, which is the document's `/W`; the right edge is
    // the second glyph's own outline, which is this machine's face. A reader that took the
    // advances from the face instead — Helvetica's `A` is 722 — would put the pair five points
    // further along, which is outside this range and inside a generous one.
    assert!(
        (20..=22).contains(&start) && (29..=35).contains(&end),
        "the /W widths did not place the two glyphs: {start}..{end}"
    );
}

/// A composite font whose codes stand for nothing reports rather than drawing (§9.10.2).
///
/// The same file as the one-byte fixture above with the `/ToUnicode` entry removed, which is the
/// only difference. A CID is an index into the descendant's own glyphs, so with no program
/// embedded and no registered collection named there is nothing a character can be turned into
/// — §9.7.4.2's "CIDs shall not participate in glyph selection" from one side and §9.10.2 from
/// the other. Trap 5: the field draws nothing and the page says why.
#[test]
fn a_composite_da_font_that_names_no_characters_is_reported() {
    let (reports, raster) = draw(composite_form(
        COMPOSITE_WIDGET,
        "7 0 R",
        &cmap_program("<00> <FF>", "<41> <5A> 1"),
        "",
        "/DW 1000 /W [1 [500 500]]",
    ));
    assert!(
        reports.iter().any(|report| report.contains("/Comp")),
        "the font that could not be used is not named: {reports:?}"
    );
    assert!(
        inked_columns(&raster).is_empty(),
        "nothing can be drawn for a value no code spells"
    );
}

/// A `/DA` naming a vertical composite font is refused by name (§9.7.5.1).
///
/// > A CMap shall specify the writing mode … for any CIDFont with which the CMap is combined.
/// > The writing mode determines which metrics shall be used when glyphs are painted from that
/// > font.
///
/// §12.7.4.3's layout here places glyphs along one axis and measures them with §9.4.4's `w0`;
/// a `CMap` in writing mode 1 says that is the wrong displacement and that each glyph sits at
/// `-v` from the position. Drawing it horizontally would be a confident wrong mark rather than
/// a partial one, so the whole appearance is refused — which also leaves a document's own
/// stored stream standing where it has one.
///
/// The pair differs in one byte of one name: Table 116's two Identity `CMap`s differ only in
/// their writing mode.
#[test]
fn a_vertical_composite_da_font_is_refused_and_says_which() {
    let identity_unicode = to_unicode_program("<0000> <FFFF>", "<0041> <005A> <0041>");
    if !machine_offers_a_face_for(&composite_form(
        COMPOSITE_WIDGET,
        "/Identity-H",
        "",
        &identity_unicode,
        "/DW 1000 /W [65 [500 500]]",
    )) {
        println!("{NO_FACE}");
        return;
    }
    let (horizontal_reports, horizontal) = draw(composite_form(
        COMPOSITE_WIDGET,
        "/Identity-H",
        "",
        &identity_unicode,
        "/DW 1000 /W [65 [500 500]]",
    ));
    let (vertical_reports, vertical) = draw(composite_form(
        COMPOSITE_WIDGET,
        "/Identity-V",
        "",
        &identity_unicode,
        "/DW 1000 /W [65 [500 500]]",
    ));

    assert!(horizontal_reports.is_empty(), "{horizontal_reports:?}");
    assert!(
        !inked_columns(&horizontal).is_empty(),
        "the horizontal half of the pair has to draw, or the pair proves nothing"
    );
    assert!(
        vertical_reports
            .iter()
            .any(|report| report.contains("writing mode 1") && report.contains("/Comp")),
        "a vertical /DA font must be refused by name: {vertical_reports:?}"
    );
    assert!(
        inked_columns(&vertical).is_empty(),
        "a refusal draws nothing rather than drawing along the wrong axis"
    );
}

/// A free text annotation stating no text at all, so that every mark on the page is its border.
///
/// `/Rect` is the callout fixtures' `[20 40 180 70]` and `/Contents` is absent, which
/// [`pdf_model::appearance`] lays out as nothing — leaving §12.5.4's border as the only thing the
/// construction can draw. Trap 8's shape again: `examples/free_text_census` counts **six** corpus
/// free text annotations with no appearance stream, every one of them stating `/Border` and four
/// of them stating a width of zero, so no corpus page can distinguish these cases.
fn bordered_annotation(entries: &str) -> Vec<u8> {
    standalone_annotation_pdf(
        "",
        &format!(
            "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 \
             /DA (/Helv 12 Tf 0 g) {entries} >>"
        ),
    )
}

/// How many rows the border crosses at the middle of the rectangle: its top edge plus its bottom.
///
/// A rectangular outline at x = 100 is two runs of the border's own width, so this is twice the
/// width in pixels and grows with it — which is what makes it a test of §12.5.4's width rather
/// than of "something was drawn".
fn edges_at_middle(raster: &pdf_render::Raster) -> usize {
    (0..raster.height)
        .filter(|row| opacity(raster, 100, *row) > 0)
        .count()
}

/// §12.5.4's border is drawn round a free text annotation, at the width its entries state.
///
/// ISO 32000-2 §12.5.4:
///
/// > If neither the Border nor the BS entry is present, the border shall be drawn as a solid line
/// > with a width of 1 point.
///
/// and Table 166, on the entry that overrides it: "if the border width is 0, no border is drawn",
/// with "[i]f an annotation dictionary includes the BS entry, then the Border entry is ignored".
/// Four fixtures differing in those entries alone:
///
/// - **neither** — the sentence above fires, and one point of border appears;
/// - **`/Border [0 0 0]`** — a producer saying there is no border, and there is none;
/// - **`/Border [0 0 6]`** — six times the default, and six times the pixels;
/// - **`/Border [0 0 0] /BS << /W 6 >>`** — the two disagreeing, where Table 166 says `/BS` wins.
///
/// The colour is this program's choice and is not what these assert; see `free_text_border`'s
/// doc comment for what black is taken from and why the standard states nothing here.
#[test]
fn a_free_texts_border_is_drawn_at_the_width_its_entries_state() {
    let (default_reports, defaulted) = draw(bordered_annotation(""));
    let (none_reports, none) = draw(bordered_annotation("/Border [0 0 0]"));
    let (wide_reports, wide) = draw(bordered_annotation("/Border [0 0 6]"));
    let (style_reports, styled) = draw(bordered_annotation("/Border [0 0 0] /BS << /W 6 >>"));
    for reports in [
        &default_reports,
        &none_reports,
        &wide_reports,
        &style_reports,
    ] {
        assert!(reports.is_empty(), "{reports:?}");
    }

    assert!(
        inked_rows(&none).is_empty(),
        "a stated width of zero draws no border at all"
    );
    let thin = edges_at_middle(&defaulted);
    assert!(
        (2..=4).contains(&thin),
        "§12.5.4's default is one point on each of two edges: {thin}"
    );
    let thick = edges_at_middle(&wide);
    assert!(
        thick >= 10 && thick > thin,
        "six points of border cover six times the rows: {thick} against {thin}"
    );
    assert_eq!(
        edges_at_middle(&styled),
        thick,
        "Table 166: a stated /BS is what a /Border beside it is ignored in favour of"
    );
}

/// Table 169's cloudy border is drawn as scallops, and the note under it is drawn either way.
///
/// §12.5.4 gives this subtype the entry — "Beginning with PDF 1.6, free text annotations may also
/// have a BE entry" — and Table 169 says the border "should be drawn as a series of convex curved
/// line segments in a manner that simulates the appearance of a cloud". The scallops sit inside
/// the rectangle exactly where the straight border did, so what tells the two apart is a corner:
/// a straight six-point border inks `/Rect`'s own corner `(20, 40)`, and a cloud, whose nearest
/// cusp is nine points in from it — the line's own six of radius, plus half its width — leaves it
/// bare (ADR 1057).
#[test]
fn a_free_texts_cloudy_border_is_scalloped_rather_than_refused() {
    let (reports, cloudy) = draw(bordered_annotation("/Border [0 0 6] /BE << /S /C >>"));
    assert!(
        reports.is_empty(),
        "a cloud is drawn rather than named: {reports:?}"
    );
    let (_, straight) = draw(bordered_annotation("/Border [0 0 6]"));
    let row = |y: u32| cloudy.height.saturating_sub(1).saturating_sub(y);
    assert!(
        opacity(&straight, 20, row(40)) > 0,
        "a straight border inks the corner"
    );
    assert_eq!(
        opacity(&cloudy, 20, row(40)),
        0,
        "a cloud has no corner to ink"
    );
    assert!(
        !inked_rows(&cloudy).is_empty(),
        "and the scallops are on the page"
    );

    let (told, drawn) = draw(standalone_annotation_pdf(
        "",
        "<< /Type /Annot /Subtype /FreeText /Rect [20 40 180 70] /F 4 /Contents (visible) \
         /DA (/Helv 12 Tf 0 g) /Border [0 0 6] /BE << /S /C >> >>",
    ));
    assert!(told.is_empty(), "{told:?}");
    assert!(
        !inked_rows(&drawn).is_empty(),
        "the note is drawn under its cloud"
    );
}

/// Table 192's three captions are chosen by what the pointer is doing.
///
/// `/CA` is "the widget annotation's normal caption , which shall be displayed when it is not
/// interacting with the user", `/RC` "shall be displayed when the user rolls the cursor into its
/// active area without pressing the mouse button", and `/AC` "when the mouse button is pressed
/// within its active area" — §12.5.5's three conditions again, so the state that picks among
/// `/N`, `/R` and `/D` picks among these.
///
/// The assertion is an *extent* rather than a glyph, for this file's standing reason: the three
/// captions are one, ten and twenty characters of the same letter, so which one was laid out is
/// the width of the ink. `/H /N` is Table 191's "[n]o highlighting", without which the down state
/// would paint §11.3.5.2's inversion over the whole rectangle and ink every column.
///
/// **No corpus document states `/RC` or `/AC`**, over all 974 — `examples/push_button_census` —
/// so this fixture is the only thing defending the rule (trap 8).
#[test]
fn table_192s_three_captions_are_chosen_by_what_the_pointer_is_doing() {
    let bytes = pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 80] /F 4 /H /N /FT /Btn /Ff 65536 \
         /T (go) /DA (/Helv 10 Tf 0 g) \
         /MK << /CA (I) /RC (IIIIIIIIII) /AC (IIIIIIIIIIIIIIIIIIII) >> >>",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let widget = pdf_syntax::ObjectId {
        number: 5,
        generation: 0,
    };
    let width = |pointer: Option<pdf_model::view::Pointer>| {
        let mut state = pdf_model::view::ViewState::of(&document);
        state.set_pointer(pointer.map(|pointer| (widget, pointer)));
        span(&inked_columns(&draw_with(&document, &page, &state)))
    };

    let normal = width(None);
    let rollover = width(Some(pdf_model::view::Pointer::Over));
    let down = width(Some(pdf_model::view::Pointer::Down));
    assert!(
        normal < rollover && rollover < down,
        "one letter, then ten, then twenty: {normal} < {rollover} < {down}"
    );

    // The entry the file does not state: a push-button with only `/CA` keeps drawing it in every
    // state rather than losing its caption the moment a pointer crosses it (ADR 1090).
    let bytes = pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 80] /F 4 /H /N /FT /Btn /Ff 65536 \
         /T (go) /DA (/Helv 10 Tf 0 g) /MK << /CA (IIIIIIIIII) >> >>",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let width = |pointer: Option<pdf_model::view::Pointer>| {
        let mut state = pdf_model::view::ViewState::of(&document);
        state.set_pointer(pointer.map(|pointer| (widget, pointer)));
        span(&inked_columns(&draw_with(&document, &page, &state)))
    };
    assert_eq!(
        width(Some(pdf_model::view::Pointer::Over)),
        width(None),
        "no /RC: the normal caption"
    );
    assert_eq!(
        width(Some(pdf_model::view::Pointer::Down)),
        width(None),
        "no /AC: the normal caption"
    );
}

/// Table 192's `/TP 2` and `/TP 3` lay the caption out in its own third of the rectangle.
///
/// "Caption below the icon" and "Caption above the icon" name the side and no share of it; the
/// share is a third, this program's choice (ADR 1299). The `/Rect` is 60 points tall from y = 20,
/// so the band below runs to y = 40 and the band above from y = 60, and the caption's ink stays
/// inside its band — which is §12.7.4.3's layout given the band as its box.
#[test]
fn a_caption_beside_its_icon_is_laid_out_in_its_own_third() {
    for (code, band) in [(2, 20..=41), (3, 59..=80)] {
        let (_, raster) = draw(pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 80] /F 4 /FT /Btn \
                 /Ff 65536 /T (go) /DA (/Helv 10 Tf 0 g) /MK << /CA (Go) /TP {code} >> >>"
            ),
        ));
        let rows = inked_rows(&raster);
        assert!(!rows.is_empty(), "/TP {code}: the caption is drawn");
        assert!(
            rows.iter().all(|row| band.contains(row)),
            "/TP {code}: every inked row is inside {band:?}: {rows:?}"
        );
    }
}

/// Table 192's `/RC` and `/AC` are "push-button fields only", and a check box keeps its `/CA`.
///
/// The table exempts exactly one of its eleven entries from that scope: "[u]nlike the remaining
/// entries listed in this Table, which apply only to widget annotations associated with
/// push-button fields …, the CA entry may be used with any type of button field, including check
/// boxes … and radio buttons". So a check box under a pressed pointer draws `/CA`, and an `/AC`
/// written on one is an entry its field type does not have.
#[test]
fn a_check_box_keeps_its_own_caption_under_every_pointer_state() {
    let bytes = pdf_with(
        "",
        "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 80] /F 4 /H /N /FT /Btn \
         /T (tick) /V /Yes /AS /Yes /DA (/Helv 10 Tf 0 g) \
         /MK << /CA (I) /AC (IIIIIIIIIIIIIIIIIIII) >> >>",
    );
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let widget = pdf_syntax::ObjectId {
        number: 5,
        generation: 0,
    };
    let width = |pointer: Option<pdf_model::view::Pointer>| {
        let mut state = pdf_model::view::ViewState::of(&document);
        state.set_pointer(pointer.map(|pointer| (widget, pointer)));
        span(&inked_columns(&draw_with(&document, &page, &state)))
    };
    assert_eq!(
        width(Some(pdf_model::view::Pointer::Down)),
        width(None),
        "a check box has one caption, and the twenty-letter /AC is not it"
    );
}

/// A text field whose `/DA` states `tm` as its text matrix, right-justified.
///
/// The same fixture [`text_field`] builds with one operator added, so the twin that states the
/// identity differs from the scaled one in six numbers and nothing else (trap 8).
fn matrix_field(tm: &str) -> Vec<u8> {
    matrix_field_quadded(tm, 2)
}

/// The same, with Table 228's `/Q` given — which is the entry that makes a mirror visible.
fn matrix_field_quadded(tm: &str, quadding: u8) -> Vec<u8> {
    pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
             /T (field) /V (Hi) /DA (/Helv 12 Tf 0 g {tm} Tm) /Q {quadding} >>"
        ),
    )
}

#[expect(
    clippy::doc_markdown,
    reason = "the doc quotes Table 231 verbatim, and a quotation is not marked up"
)]
/// A comb field of six cells holding two characters, with the `/DA` matrix given.
///
/// Table 231 bit 25 "[m]ay be set only if the MaxLen entry is present", so the fixture states one.
fn comb_matrix_field(tm: &str) -> Vec<u8> {
    pdf_with(
        "",
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
             /T (field) /V (Hi) /MaxLen 6 /Ff 16777216 \
             /DA (/Helv 12 Tf 0 g {tm} Tm) /Q 0 >>"
        ),
    )
}

/// The tallest run of ink, top to bottom, as a count of rows.
fn ink_height(raster: &pdf_render::Raster) -> u32 {
    let rows = inked_rows(raster);
    assert!(!rows.is_empty(), "nothing was drawn at all");
    rows.iter()
        .max()
        .copied()
        .unwrap_or_default()
        .saturating_sub(rows.iter().min().copied().unwrap_or_default())
}

/// §12.7.4.3's `Tm`: the text is measured in the space the matrix scales *from*.
///
/// > If this operator is present, the interactive PDF processor shall replace the horizontal and
/// > vertical translation components with positioning values it determines to be appropriate,
/// > based on the field value, the quadding ( Q ) attribute, and any layout rules it employs.
///
/// The translation is replaced and the rest of the matrix stands, so a glyph advance of `w` is
/// `2w` wide once it is drawn. "Appropriate" positioning values are therefore ones measured
/// against a box divided by that pair — and the visible test of it is `/Q 2`, which the clause
/// makes end the line at the right edge of the box: a layout that measured unscaled advances
/// puts the *start* of the line there instead and the text runs `w` past the edge.
///
/// §12.5.4's default border is one point wide and drawn inside `/Rect`, so the box runs 21..179.
#[test]
fn a_da_whose_text_matrix_scales_is_measured_in_the_space_it_scales_from() {
    let (plain, one) = draw(matrix_field("1 0 0 1 0 0"));
    let (reported, two) = draw(matrix_field("2 0 0 2 0 0"));

    let (one_start, one_end) = ink_span(&one);
    let (two_start, two_end) = ink_span(&two);

    assert!(
        (175..=179).contains(&one_end),
        "the unscaled twin ends at the right edge, not {one_end}"
    );
    assert!(
        (175..=179).contains(&two_end),
        "and so does the scaled one, which is the whole of what Q states: {two_end}"
    );
    let (thin, wide) = (one_end - one_start, two_end - two_start);
    assert!(
        wide >= thin.saturating_mul(2).saturating_sub(2)
            && wide <= thin.saturating_mul(2).saturating_add(2),
        "the drawn line is twice as wide, because the matrix stands: {thin} then {wide}"
    );
    assert!(
        plain.is_empty() && reported.is_empty(),
        "neither is owed anything now: {plain:?} {reported:?}"
    );

    // And the glyphs are twice as tall, which is the other half of the pair and the half a
    // horizontal-only fix would leave wrong.
    let rows = |raster: &pdf_render::Raster| {
        let rows = inked_rows(raster);
        rows.iter().max().copied().unwrap_or_default()
            - rows.iter().min().copied().unwrap_or_default()
    };
    let (short, tall) = (rows(&one), rows(&two));
    assert!(
        tall >= short.saturating_mul(2).saturating_sub(2)
            && tall <= short.saturating_mul(2).saturating_add(2),
        "and twice as tall: {short} then {tall}"
    );
}

/// A `Tm` that turns a quarter lays the line down the box, because the clause left it standing.
///
/// ISO 32000-2 §12.7.4.3:
///
/// > If this operator is present, the interactive PDF processor shall replace the horizontal and
/// > vertical translation components with positioning values it determines to be appropriate,
/// > based on the field value, the quadding ( Q ) attribute, and any layout rules it employs.
///
/// `0 1 −1 0` sends text space's x-axis to the appearance's y, so the line of text runs *up* the
/// widget and the room it has is the widget's height. Laid out in the space the matrix maps from,
/// that is the same arithmetic as an upright line in a box whose sides were exchanged — which is
/// the whole of ADR 1130's argument, and what the picture has to show: the ink is taller than it
/// is wide, and the unturned twin is wider than it is tall.
#[test]
fn a_da_whose_text_matrix_turns_a_quarter_runs_the_line_up_the_box() {
    let (upright_owed, upright) = draw(matrix_field("1 0 0 1 0 0"));
    let (turned_owed, turned) = draw(matrix_field("0 1 -1 0 0 0"));

    let (left, right) = ink_span(&upright);
    assert!(
        right - left > ink_height(&upright),
        "the unturned line is wider than it is tall: {} by {}",
        right - left,
        ink_height(&upright)
    );
    let (left, right) = ink_span(&turned);
    assert!(
        ink_height(&turned) > right - left,
        "and the turned one is taller than it is wide: {} by {}",
        right - left,
        ink_height(&turned)
    );
    // `/Q 2` ends the line at the box's far end, and a quarter turn counterclockwise makes that
    // the *top*. §12.5.4's default border is one point wide and inside `/Rect`, so 41..69.
    let top = inked_rows(&turned)
        .iter()
        .max()
        .copied()
        .unwrap_or_default();
    assert!(
        (64..=69).contains(&top),
        "the right-quadded line ends at the top of the box, not {top}"
    );
    assert!(
        upright_owed.is_empty() && turned_owed.is_empty(),
        "neither is owed anything now: {upright_owed:?} {turned_owed:?}"
    );
}

/// A `Tm` with a negative element mirrors the layout, quadding and all.
///
/// The translation is replaced and the rest stands, so `−1 0 0 1` makes every advance run
/// leftwards. Laying out in the space it maps from and carrying the position forward puts a
/// right-quadded line at the *left* edge of the box, running back towards it — which is what a
/// mirror does to a line of text and is exactly what a layout that measured unmirrored advances
/// could not produce.
#[test]
fn a_da_whose_text_matrix_mirrors_puts_the_quadded_line_at_the_other_edge() {
    let (plain_owed, plain) = draw(matrix_field("1 0 0 1 0 0"));
    let (mirror_owed, mirror) = draw(matrix_field("-1 0 0 1 0 0"));

    let (plain_start, plain_end) = ink_span(&plain);
    let (mirror_start, mirror_end) = ink_span(&mirror);
    assert!(
        (175..=179).contains(&plain_end),
        "the unmirrored line ends at the right edge, not {plain_end}"
    );
    assert!(
        (21..=25).contains(&mirror_start),
        "and the mirrored one starts at the left edge, not {mirror_start}"
    );
    let (plain_width, mirror_width) = (plain_end - plain_start, mirror_end - mirror_start);
    assert!(
        plain_width.abs_diff(mirror_width) <= 2,
        "the same line, the same width: {plain_width} then {mirror_width}"
    );
    assert!(
        plain_owed.is_empty() && mirror_owed.is_empty(),
        "neither is owed anything now: {plain_owed:?} {mirror_owed:?}"
    );
}

/// A `Tm` that shears keeps the line on its axis and leans the glyphs across it.
///
/// `1 0 0.5 1` leaves text space's x-axis alone, so the line still runs along the box's width and
/// the advances are unchanged; what moves is where the line *lands*, by `0.5 ·` the baseline. The
/// layout answers that by starting the line that much earlier — `Room::at` — so a
/// left-quadded line still begins at the box's left edge, and the lean is in the glyphs rather
/// than in the position. A layout that ignored the shear would put the whole line to the right of
/// where the box states, which is what the second assertion measures.
#[test]
fn a_da_whose_text_matrix_shears_keeps_the_line_where_the_box_states() {
    let (plain_owed, plain) = draw(matrix_field_quadded("1 0 0 1 0 0", 0));
    let (shear_owed, shear) = draw(matrix_field_quadded("1 0 0.5 1 0 0", 0));

    let (plain_start, _) = ink_span(&plain);
    let (shear_start, _) = ink_span(&shear);
    assert!(
        (21..=25).contains(&plain_start) && shear_start.abs_diff(plain_start) <= 2,
        "both lines start at the box's left edge: {plain_start} then {shear_start}"
    );
    // The lean itself: the glyphs' tops sit right of their feet, by half the height between them.
    let rows = inked_rows(&shear);
    let (low, high) = (
        rows.iter().min().copied().unwrap_or_default(),
        rows.iter().max().copied().unwrap_or_default(),
    );
    let leftmost = |row: u32| {
        let scan = shear.height.saturating_sub(1).saturating_sub(row);
        (0..shear.width).find(|x| opacity(&shear, *x, scan) > 0)
    };
    let (foot, head) = (leftmost(low), leftmost(high));
    match (foot, head) {
        (Some(foot), Some(head)) => assert!(
            head > foot,
            "the glyph tops lean right of their feet: {foot} then {head}"
        ),
        other => panic!("both ends of the sheared text are inked: {other:?}"),
    }
    assert!(
        plain_owed.is_empty() && shear_owed.is_empty(),
        "neither is owed anything now: {plain_owed:?} {shear_owed:?}"
    );
}

#[expect(
    clippy::doc_markdown,
    reason = "the doc quotes Table 231 verbatim, and a quotation is not marked up"
)]
/// A comb's cells carry the `/DA`'s own matrix, because §12.7.4.3 replaces the translation only.
///
/// Table 231 bit 25 divides the box "into as many equally spaced positions, or combs, as the
/// value of MaxLen", so the cells are the box's whichever space it is measured in — and the
/// matrix is what decides how big the character inside one is drawn. Six cells either way; twice
/// the glyph under `2 0 0 2`, and nothing owed, where the matrix used to be dropped and reported.
#[test]
fn a_comb_fields_cells_carry_the_das_own_matrix() {
    let (plain_owed, plain) = draw(comb_matrix_field("1 0 0 1 0 0"));
    let (scaled_owed, scaled) = draw(comb_matrix_field("2 0 0 2 0 0"));

    let (short, tall) = (ink_height(&plain), ink_height(&scaled));
    assert!(
        tall >= short.saturating_mul(2).saturating_sub(2)
            && tall <= short.saturating_mul(2).saturating_add(2),
        "the scaled comb's characters are twice as tall: {short} then {tall}"
    );
    // The cells are the box's own, so the first character still sits in the first cell of six —
    // 158 points wide inside the border, so the cell is 26 and the glyph is centred in it.
    let (plain_start, _) = ink_span(&plain);
    let (scaled_start, _) = ink_span(&scaled);
    assert!(
        (21..=47).contains(&plain_start) && (21..=47).contains(&scaled_start),
        "both start inside the first of six cells: {plain_start} then {scaled_start}"
    );
    assert!(
        plain_owed.is_empty() && scaled_owed.is_empty(),
        "neither is owed anything now: {plain_owed:?} {scaled_owed:?}"
    );
}

/// A `Tm` that turns the line off both of the box's axes ends it where its room ends.
///
/// ISO 32000-2 §12.7.4.3:
///
/// > If this operator is present, the interactive PDF processor shall replace the horizontal and
/// > vertical translation components with positioning values it determines to be appropriate,
/// > based on the field value, the quadding ( Q ) attribute, and any layout rules it employs.
///
/// The translation is replaced and the rest of the matrix stands, so the line runs along
/// wherever the linear part sends text space's x-axis — and the room it has is what the box
/// leaves on *that* line, which is the box's own side only when the two agree. Carry the box
/// back through the linear part and it becomes a parallelogram whose horizontal chord at a given
/// baseline is that room, in closed form at every baseline (ADR 1247).
///
/// Half a right angle is the case where the chord is not a side of the box, and `/Q 2` is what
/// makes the difference visible: the line ends where its room ends, and a line at 45° leaves this
/// box through the **top** rather than through the right-hand side. So the upright twin's ink
/// stops at the right edge and the turned one's stops well short of it, at the top edge instead.
/// §12.5.4's default border is one point wide and drawn inside `/Rect [20 40 180 70]`, so the box
/// runs 21..179 by 41..69.
#[test]
fn a_da_whose_text_matrix_turns_off_both_axes_ends_the_line_where_its_room_ends() {
    let (upright_owed, upright) = draw(matrix_field("1 0 0 1 0 0"));
    let (turned_owed, turned) = draw(matrix_field("0.7071 0.7071 -0.7071 0.7071 0 0"));

    let (_, upright_end) = ink_span(&upright);
    assert!(
        (175..=179).contains(&upright_end),
        "the upright line ends at the right edge of the box, not {upright_end}"
    );

    let (_, turned_end) = ink_span(&turned);
    assert!(
        turned_end < 130,
        "the turned line does not end at the right edge, because its room does not reach it: \
         {turned_end}"
    );
    let top =
        |raster: &pdf_render::Raster| inked_rows(raster).iter().max().copied().unwrap_or_default();
    assert!(
        (64..=69).contains(&top(&turned)),
        "it ends at the top edge, which is where a line at 45° leaves this box: {}",
        top(&turned)
    );
    assert!(
        top(&upright) < 64,
        "and the upright twin, laid out along the box's own width, does not reach it: {}",
        top(&upright)
    );
    assert!(
        upright_owed.is_empty() && turned_owed.is_empty(),
        "neither is owed anything now: {upright_owed:?} {turned_owed:?}"
    );
}

/// Each wrapped line of a turned field gets the room the box leaves *that* line.
///
/// The chord is the same length on every line under a scale, a mirror, a quarter turn or a shear,
/// and a different length on every line under any other turn — so a block of wrapped lines is
/// where the two readings part. Measuring every line against the box's own width would hand each
/// of them far more room than the box leaves at its baseline, and the clip §12.7.4.3's `BBox`
/// puts round the stream would then cut off most of what was drawn.
///
/// What that comes to is counted rather than argued: the same value, the same size and the same
/// box, upright and turned. A layout that gives each line its own room draws the whole value both
/// times, so the two ink counts differ only by what a rasteriser makes of diagonal stems; one
/// that does not loses most of the glyphs to the clip.
#[test]
fn a_turned_matrixs_wrapped_lines_each_get_the_room_the_box_leaves_them() {
    let field = |tm: &str| {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 15 180 90] /F 4 /FT /Tx /Ff 4096 \
                 /T (field) /V (one two three four five six seven eight nine ten) \
                 /DA (/Helv 8 Tf 0 g {tm} Tm) /Q 0 >>"
            ),
        )
    };
    let ink = |raster: &pdf_render::Raster| {
        let mut count = 0_u32;
        for y in 0..raster.height {
            for x in 0..raster.width {
                if opacity(raster, x, y) > 0 {
                    count = count.saturating_add(1);
                }
            }
        }
        count
    };
    let (upright_owed, upright) = draw(field("1 0 0 1 0 0"));
    let (turned_owed, turned) = draw(field("0.7071 0.7071 -0.7071 0.7071 0 0"));
    let (plain, diagonal) = (ink(&upright), ink(&turned));
    assert!(
        diagonal >= plain.saturating_mul(3) / 4,
        "the turned block draws the whole value, not the fraction of it a line measured against \
         the box's width would leave inside the clip: {plain} upright, {diagonal} turned"
    );
    assert!(
        upright_owed.is_empty() && turned_owed.is_empty(),
        "neither is owed anything now: {upright_owed:?} {turned_owed:?}"
    );
}

/// A `Tm` whose linear part has no inverse draws what its producer stated, which is nothing, and
/// says why. ISO 32000-2 §12.7.4.3:
///
/// > If this operator is present, the interactive PDF processor shall replace the horizontal and
/// > vertical translation components with positioning values it determines to be appropriate,
/// > based on the field value, the quadding ( Q ) attribute, and any layout rules it employs.
///
/// The translation is the processor's and the rest of the matrix is the producer's. A singular
/// linear part sends the whole plane onto a line — `1 2 2 4` onto one through the origin, `1 0 2 0`
/// onto the x-axis, and all zeros onto the origin itself — so every translation is as appropriate
/// as another, and the value is positioned where it would be in the box's own space. The glyphs
/// written under the producer's four numbers enclose no area, and the report says why
/// (`Owed::SingularTextMatrix`). What each marks is §10.7.4's: a glyph carried onto a line along
/// a page axis is that line, a pixel wide — "A zero-width or zero-height rectangle paints a line 1
/// pixel wide" (ADR 1348); one carried onto a line across the axes is the band of one device
/// pixel along it (ADR 1360); one carried onto a point is the device pixel under that point, as a
/// point flat in its own space is (ADR 2330).
#[test]
fn a_da_whose_text_matrix_has_no_inverse_says_it_flattens_every_glyph() {
    for (tm, a_line) in [
        ("1 2 2 4 0 0", None),
        ("1 0 2 0 0 0", Some(true)),
        ("0 0 0 0 0 0", Some(false)),
    ] {
        let (reported, raster) = draw(matrix_field(tm));
        assert!(
            reported.iter().any(|note| note.contains("has no inverse")),
            "{tm} flattens every glyph and says so, got {reported:?}"
        );
        let rows: std::collections::BTreeSet<u32> = (0..raster.height)
            .filter(|&row| (0..raster.width).any(|x| opacity(&raster, x, row) > 0))
            .collect();
        match a_line {
            Some(true) => assert!(
                rows.len() == 1,
                "{tm} carries every glyph onto one horizontal line, which is one row: {rows:?}"
            ),
            Some(false) => assert!(
                rows.len() == 1 && inked_columns(&raster).len() == 1,
                "{tm} maps every glyph onto a point, which is the one pixel under it: {rows:?}"
            ),
            None => assert!(
                rows.len() > 1 && !inked_columns(&raster).is_empty(),
                "{tm} carries every glyph onto a line across the axes, a band along it: {rows:?}"
            ),
        }
    }

    // **And the matrix still reaches the stream**, which is the half a refusal would have cost:
    // the clause replaces the translation and nothing else, so a singular `Tm` is written as the
    // producer stated it and the positions inside it are measured in the box's own space.
    let (upright, _) = draw(matrix_field("1 0 0 1 0 0"));
    assert!(upright.is_empty(), "the control owes nothing: {upright:?}");
}

/// §12.7.5.3's Table 231 bit 26 makes the value rich text, and this tree draws its formatting.
///
/// §12.7.4.3 states what a processor owes such a field:
///
/// > For these fields, the following conventions are not used, and the entire annotation
/// > appearance shall be regenerated each time the value is changed.
///
/// and Table 228's `/RV` is the "rich text string, as described in Adobe XML Architecture, XML
/// Forms Architecture (XFA) Specification, version 3.3", which is held and is what
/// `pdf_model`'s rich layout reads (ADRs 1634, 1635). So the `<b>` an `/RV` states sets the
/// value in the bold face, wider than the plain one, and nothing is owed. `tests/rich_text.rs`
/// holds every element and property; this fixture is the one that reaches the field through its
/// `/NeedAppearances` regeneration.
#[test]
fn a_rich_text_fields_formatting_is_drawn() {
    // Bit 26 is 1 << 25 = 33554432.
    let field = |rv: &str| {
        pdf_with_appearance(
            "/NeedAppearances true",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
                 /Ff 33554432 /T (field) /V (Hi) {rv} /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>"
            ),
            "/Tx BMC EMC",
        )
    };
    let (reports, bold) = draw(field("/RV (<body><p><b>Hi</b></p></body>)"));
    assert!(reports.is_empty(), "the formatting is applied: {reports:?}");
    let (_, plain) = draw(field(""));
    let width = |raster: &pdf_render::Raster| {
        let (start, end) = ink_span(raster);
        end.saturating_sub(start)
    };
    assert!(
        width(&bold) > width(&plain),
        "Helvetica-Bold's advances are wider than Helvetica's"
    );
}

/// The flag with no `/RV` owes nothing: the file states no formatting to lose.
///
/// Bit 26's second sentence is the one that puts it there — "[i]f the field has a value, the RV
/// entry of the field dictionary … shall specify the rich text string" — so a field setting the
/// flag and stating no `/RV` has its whole value in `/V`, and drawing that is drawing everything
/// its producer wrote. A report here would be trap 11's: a condition no clause states.
#[test]
fn a_rich_text_field_stating_no_rv_owes_nothing() {
    let (reports, _) = draw(pdf_with_appearance(
        "/NeedAppearances true",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx /Ff 33554432 \
         /T (field) /V (Hi) /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>",
        "/Tx BMC EMC",
    ));
    assert!(reports.is_empty(), "{reports:?}");
}

/// The control the other two need: an `/RV` on a field whose bit 26 is clear owes nothing.
///
/// Table 228's `/RV` is common to every field containing variable text, so a producer may state
/// one without setting the flag — and it is bit 26, not the entry, that makes the *value* rich
/// text. A sweep keyed on the entry alone would name this field, which is why it is here.
#[test]
fn an_rv_without_the_rich_text_flag_owes_nothing() {
    let (reports, _) = draw(pdf_with_appearance(
        "/NeedAppearances true",
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
         /T (field) /V (Hi) /RV (<body><p><b>Hi</b></p></body>) /AP << /N 6 0 R >> \
         /DA (/Helv 12 Tf 0 g) >>",
        "/Tx BMC EMC",
    ));
    assert!(reports.is_empty(), "{reports:?}");
}

/// The flag reaches a field whose `/Ff` and `/RV` are two links up its `/Parent` chain.
///
/// Table 226 makes `/Ff` inheritable and Table 228 does not mark `/RV` so — but a widget merged
/// with its field is the common shape, and a widget that is a `/Kids` entry of the field
/// dictionary is the other one, where both entries sit above it. The walk is the field's own
/// chain either way, which is what this fixture holds: neither entry is on the annotation, and the
/// bold the `/RV` states is drawn.
#[test]
fn a_rich_text_fields_flag_and_rv_are_found_up_the_parent_chain() {
    let field = |rv: &str| {
        pdf_with_objects(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /Parent 8 0 R >>",
            &format!(
                "8 0 obj\n<< /FT /Tx /Ff 33554432 /T (field) /V (Hi) {rv} \
                 /DA (/Helv 12 Tf 0 g) >>\nendobj\n"
            ),
        )
    };
    let (reports, bold) = draw(field("/RV (<body><p><b>Hi</b></p></body>)"));
    assert!(reports.is_empty(), "{reports:?}");
    let (_, plain) = draw(field(""));
    let width = |raster: &pdf_render::Raster| {
        let (start, end) = ink_span(raster);
        end.saturating_sub(start)
    };
    assert!(
        width(&bold) > width(&plain),
        "the /RV above the widget is read"
    );
}

/// A rich text value is drawn as the characters it encloses, not as the markup that encloses
/// them.
///
/// Two sentences decide it and neither is about formatting. Table 231 bit 26 says what such a
/// value *is* — "the value of this field shall be a rich text string" — and §12.7.5.3 says what
/// a processor does with it:
///
/// > The contents of this text string or stream shall be used to construct an appearance stream
/// > for displaying the field
///
/// The contents of a rich text string are its character data. Before ADR 1197 the whole of the
/// markup went to the layout, so a conforming PDF 2.0 field drew its own angle brackets across
/// the page; the walk that takes the characters is the one §12.5.6.6's `/RC` already used.
///
/// The fixture is a *picture* and its control differs in one thing: the same two characters
/// written plain. A field that laid out its markup inks far wider than one that laid out `Hi`,
/// so the two ink spans agreeing is the assertion — and each of the two ways to get this wrong
/// (drawing the markup, dropping the characters) fails it.
#[test]
fn a_rich_text_values_markup_is_drawn_as_the_characters_it_encloses() {
    let field = |value: &str| {
        pdf_with_appearance(
            "/NeedAppearances true",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
                 /Ff 33554432 /T (field) /V {value} /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>"
            ),
            "/Tx BMC EMC",
        )
    };
    let (reports, markup) = draw(field(
        "(<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>Hi</p></body>)",
    ));
    let (_, plain) = draw(field("(Hi)"));
    assert!(
        reports.is_empty(),
        "markup with no style of its own owes nothing: {reports:?}"
    );
    assert_eq!(
        ink_span(&markup),
        ink_span(&plain),
        "the rich text value must draw the characters its markup encloses"
    );
}

/// A rich text value holding a reference XML 1.0 does not define is read with the reference kept
/// as the characters it is written in, and that reading is logged as `model/rich-text-malformed`,
/// as the `/RC` walk logs it (ADR 3795, ADR 3803): XML 1.0 section 4.1's well-formedness
/// constraint "Entity Declared" makes `&nbsp;` with no declaration no well-formed markup. The
/// control is the same value with `&amp;`, which section 4.6 predefines, and logs nothing.
#[test]
fn a_rich_text_values_undefined_reference_is_logged() {
    let logged = |reference: &str| {
        let document = Document::open(pdf_with_appearance(
            "/NeedAppearances true",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx \
                 /Ff 33554432 /T (field) /V (<body xmlns=\"http://www.w3.org/1999/xhtml\">\
                 <p>A{reference}B</p></body>) /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>"
            ),
            "/Tx BMC EMC",
        ))
        .expect("the fixture is a valid PDF");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        let _ = pdf_model::interpret(&document, &page);
        document
            .repairs()
            .iter()
            .any(|repair| repair.class.name == pdf_model::repair::RICH_TEXT_MALFORMED.name)
    };
    assert!(logged("&nbsp;"));
    assert!(!logged("&amp;"));
}

/// A value the flag calls rich text and the parser cannot is drawn as it stands.
///
/// Bit 26's `shall` binds the *file*, and a file that sets the flag over plain characters — the
/// shape a producer writes when it keeps the flat text beside the markup — has still stated the
/// characters the field shows. Reading a LESS-THAN SIGN in such a value as the start of an
/// element would lose everything after it, which is ADR 0111's rule in this clause's terms: a
/// malformed declaration may not erase what the clause states. The control is the same value
/// under a clear flag, and the two must ink identically.
#[test]
fn a_rich_text_value_that_is_not_markup_is_drawn_as_it_stands() {
    let field = |flags: &str| {
        pdf_with_appearance(
            "/NeedAppearances true",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /FT /Tx {flags} \
                 /T (field) /V (a < b) /AP << /N 6 0 R >> /DA (/Helv 12 Tf 0 g) >>"
            ),
            "/Tx BMC EMC",
        )
    };
    let (reports, flagged) = draw(field("/Ff 33554432"));
    let (_, unflagged) = draw(field(""));
    assert!(
        reports.is_empty(),
        "a value that is not a rich text string states no formatting to lose: {reports:?}"
    );
    assert_eq!(
        ink_span(&flagged),
        ink_span(&unflagged),
        "the value is not markup, so the flag may not change what is drawn"
    );
}

/// A value that *is* markup under a clear flag is drawn as it stands, for the same reason.
///
/// The control the test above needs from the other side: bit 26 is what makes a value a rich
/// text string, so a field that does not set it has a value of plain characters however those
/// characters look. A reader that sniffed the markup instead of reading the flag would draw this
/// field's `<p>Hi</p>` as `Hi` and would be reading a producer's text as a producer's instruction.
#[test]
fn markup_in_a_value_whose_rich_text_flag_is_clear_is_drawn_as_it_stands() {
    let field = |flags: &str| {
        pdf_with_appearance(
            "/NeedAppearances true",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 40 300 70] /F 4 /FT /Tx {flags} \
                 /T (field) /V (<p>Hi</p>) /AP << /N 6 0 R >> /DA (/Helv 8 Tf 0 g) >>"
            ),
            "/Tx BMC EMC",
        )
    };
    let (_, clear) = draw(field(""));
    let (_, set) = draw(field("/Ff 33554432"));
    let width = |raster: &pdf_render::Raster| {
        let (start, end) = ink_span(raster);
        end.saturating_sub(start)
    };
    assert!(
        width(&clear) > width(&set),
        "with the flag clear the markup is the value's own characters and is wider than the \
         two characters it encloses: {} against {}",
        width(&clear),
        width(&set)
    );
}

/// Table 228's `/DS` styles a rich text field's value where the file states no `/RV`.
///
/// The entry is a "default style string, as described in Adobe XML Architecture, XML Forms
/// Architecture (XFA) Specification, version 3.3", and a value with no markup of its own is
/// drawn in it: here a size three times the `/DA`'s, which inks three times as tall.
#[test]
fn a_rich_text_fields_default_style_string_is_drawn() {
    let field = |ds: &str| {
        pdf_with(
            "",
            &format!(
                "<< /Type /Annot /Subtype /Widget /Rect [20 20 180 90] /F 4 /FT /Tx \
                 /Ff 33554432 /T (field) /V (Hi) {ds} /DA (/Helv 12 Tf 0 g) >>"
            ),
        )
    };
    let (reports, styled) = draw(field("/DS (font-size:36pt)"));
    assert!(reports.is_empty(), "{reports:?}");
    let (_, plain) = draw(field(""));
    let height = |raster: &pdf_render::Raster| {
        let rows = inked_rows(raster);
        let top = rows.iter().max().copied().unwrap_or_default();
        top.saturating_sub(rows.iter().min().copied().unwrap_or_default())
    };
    assert!(
        height(&styled) > height(&plain) * 2,
        "the default style's size is drawn"
    );
}

/// §12.7.4.1's range of inheritance is not limited: a value stated four thousand and ninety-six
/// links above the widget, sixteen times the bound this crate once kept, is the field's and drawn.
///
/// > An interactive PDF processor shall not limit the range of inheritance for field dictionaries
///
/// The control for the cycle below: the same construction with a top, so what the cycle's report
/// measures is the cycle and not the depth (trap 8, ADR 2448).
#[test]
fn a_parent_chain_deeper_than_any_bound_is_read_to_its_end() {
    let mut extra =
        String::from("8 0 obj\n<< /FT /Tx /T (deep) /V (Hi) /DA (/Helv 12 Tf 0 g) >>\nendobj\n");
    let links = 4096;
    for object in 0..links {
        let parent = 8 + object;
        let _ = write!(
            extra,
            "{} 0 obj\n<< /Parent {parent} 0 R >>\nendobj\n",
            parent + 1
        );
    }
    let (reports, raster) = draw(pdf_with_objects(
        &format!(
            "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /Parent {} 0 R >>",
            8 + links
        ),
        &extra,
    ));
    assert!(reports.is_empty(), "{reports:?}");
    assert!(
        !inked_columns(&raster).is_empty(),
        "the value four thousand and ninety-six links up is still the field's"
    );
}

/// A `/Parent` chain that returns to a field it has passed is named rather than followed: it is
/// no hierarchy, so the widget refuses with a sentence saying so instead of drawing the empty field
/// a walk that gave up in silence would produce.
#[test]
fn a_parent_chain_that_returns_to_a_field_it_passed_is_named_rather_than_followed() {
    let extra = "8 0 obj\n<< /FT /Tx /T (loop) /V (Hi) /DA (/Helv 12 Tf 0 g) /Parent 10 0 R >>\n\
                 endobj\n\
                 9 0 obj\n<< /Parent 8 0 R >>\nendobj\n\
                 10 0 obj\n<< /Parent 9 0 R >>\nendobj\n";
    let (reports, _) = draw(pdf_with_objects(
        "<< /Type /Annot /Subtype /Widget /Rect [20 40 180 70] /F 4 /Parent 10 0 R >>",
        extra,
    ));
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(
        reports[0].contains("/Parent chain returns to a field it has already passed"),
        "the cycle names itself: {reports:?}"
    );
}

/// §12.7.5.4's own EXAMPLE, encoded so that the clause's example is what is tested (habit 39).
///
/// The standard prints it as `<</FT /Ch /Ff … /T (Body Color) /V (Blue) /Opt [(Red) (My
/// favourite color) (Blue)] >>`, with the flags elided — so the fixture is the example twice,
/// once in each form the elided bit chooses between. As a **list box** every option is drawn,
/// in the array's own order, and which of them `/V` names is reported and not marked. As a
/// **combo box** what is drawn is the value, which the clause makes "a text string representing
/// the selected item, as given in the field dictionary's Opt array".
///
/// The example is a better fixture than an invented one for a reason the names carry: its value
/// is the *third* option and its second option is the longest, so a reader drawing the first
/// option, or indexing `/Opt` by something other than the value, gets a different answer here
/// and the same answer on a list of equal-length labels.
#[test]
fn the_clauses_own_choice_field_example_draws_both_ways() {
    let example = "/T (Body Color) /V (Blue) /Opt [(Red) (My favourite color) (Blue)]";

    let (reports, text) = read_back(choice_field(example));
    assert_eq!(
        text.replace('\n', " ").trim(),
        "Red My favourite color Blue",
        "a list box draws every option of the example's /Opt, in its own order"
    );
    assert!(
        reports.iter().any(|report| report.contains("selects")),
        "and says which of them /V names is not marked: {reports:?}"
    );

    // Bit 18 is the combo flag, which is 1 << 17.
    let (reports, text) = read_back(choice_field(&format!("{example} /Ff 131072")));
    assert_eq!(
        text.replace('\n', " ").trim(),
        "Blue",
        "a combo box draws the value, which is the example's third option"
    );
    assert!(reports.is_empty(), "{reports:?}");
}
