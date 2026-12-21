//! Type 3 fonts, checked against ISO 32000-2 §9.6.4's own rules one at a time.
//!
//! A Type 3 glyph is a content stream rather than an outline, which puts four rules in
//! places nothing else in this tree exercises: glyph space is the font's own `/FontMatrix`,
//! the widths are in that space, the encoding is the only mapping there is, and a `d1` glyph
//! description states a shape whose colour comes from outside it.
//!
//! These assert against the *display list* rather than against pixels, because each rule is
//! about a number — an advance, a transform, a paint — and a rasterised page answers those
//! only through what it happens to cover. `tests/render_real_pdf.rs` and the corpus oracle
//! cover the other direction: that real documents come out looking right.
//!
//! The fixtures are built from §9.6.4's own EXAMPLE, which defines a two-glyph font of a
//! filled square and a filled triangle. It is worth using verbatim: it is the one Type 3
//! font whose intended appearance the standard itself states.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and these pages are 100 \
              units square where no index can overflow"
)]

use std::fmt::Write as _;

use pdf_render::{Command, Paint};
use pdf_syntax::Document;

/// A one-page fixture using a Type 3 font, with every part of the font under the test's
/// control.
///
/// `font_matrix`, `widths` and the two glyph descriptions are what the individual tests
/// vary; `content` is the page's own content stream, which selects the font and shows text.
struct Fixture<'a> {
    /// Font-level box, in glyph space. The standard example's fill-only glyphs fit this box.
    font_bbox: &'a str,
    font_matrix: &'a str,
    widths: &'a str,
    square: &'a str,
    triangle: &'a str,
    content: &'a str,
    /// The font dictionary's `/Encoding` value, verbatim. This string also supports deliberate
    /// direct-name tolerance cases; conforming Type 3 fixtures use an encoding dictionary.
    encoding: &'a str,
    /// The `/CharProcs` dictionary's body, verbatim, so that a named encoding's glyph names
    /// can be the keys.
    char_procs: &'a str,
}

impl Default for Fixture<'_> {
    /// §9.6.4's EXAMPLE, as written: a 1000-unit glyph space, two glyphs one em wide, a
    /// filled square and a filled triangle.
    fn default() -> Self {
        Self {
            font_bbox: "[0 0 750 750]",
            font_matrix: "[0.001 0 0 0.001 0 0]",
            widths: "[1000 1000]",
            square: "1000 0 0 0 750 750 d1\n0 0 750 750 re f",
            triangle: "1000 0 d0\n0 0 m 375 750 l 750 0 l f",
            content: "BT /FT3 10 Tf 0 0 Td (ab) Tj ET",
            encoding: "6 0 R",
            char_procs: "<< /square 8 0 R /triangle 9 0 R >>",
        }
    }
}

impl Fixture<'_> {
    /// Assembles the fixture into PDF bytes.
    fn build(&self) -> Vec<u8> {
        let Self {
            font_bbox,
            font_matrix,
            widths,
            square,
            triangle,
            content,
            encoding,
            char_procs,
        } = *self;
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << /Font << /FT3 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox {font_bbox} \
             /FontMatrix {font_matrix} /CharProcs 7 0 R /Encoding {encoding} \
             /FirstChar 97 /LastChar 98 /Widths {widths} >>\nendobj\n\
             6 0 obj\n<< /Type /Encoding /Differences [97 /square /triangle] >>\nendobj\n\
             7 0 obj\n{char_procs}\nendobj\n\
             8 0 obj\n<< /Length {} >>\nstream\n{square}\nendstream\nendobj\n\
             9 0 obj\n<< /Length {} >>\nstream\n{triangle}\nendstream\nendobj\n",
            content.len() + 1,
            square.len() + 1,
            triangle.len() + 1,
        );

        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(out.len());
            out.push_str(object);
        }
        let xref_at = out.len();
        let size = offsets.len() + 1;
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

    /// Interprets the fixture's page one.
    fn interpret(&self) -> pdf_model::Interpretation {
        let document = Document::open(self.build()).expect("the fixture is a valid PDF");
        assert!(!document.was_recovered(), "fixture xref offsets are exact");
        let page = pdf_model::Pages::new(&document).get(0).expect("page one");
        pdf_model::interpret(&document, &page)
    }
}

/// Where each fill in a display list is placed, in page units.
fn fill_origins(interpretation: &pdf_model::Interpretation) -> Vec<(f32, f32)> {
    interpretation
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill { transform, .. } => Some((transform.e, transform.f)),
            _ => None,
        })
        .collect()
}

/// The colours the display list's fills paint in.
fn fill_colours(interpretation: &pdf_model::Interpretation) -> Vec<[f32; 4]> {
    interpretation
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                paint: Paint::Solid(colour),
                ..
            } => Some([colour.r, colour.g, colour.b, colour.a]),
            _ => None,
        })
        .collect()
}

/// The unit-square transforms of the images in a display list, in page units.
fn image_transforms(interpretation: &pdf_model::Interpretation) -> Vec<pdf_render::Transform> {
    interpretation
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Image { transform, .. } => Some(*transform),
            _ => None,
        })
        .collect()
}

/// A glyph description is run, and run once per character shown.
///
/// §9.6.4 step c): "Invoke the glyph description." A reader that refuses a Type 3 font outright
/// reports `Text` for the page, so this is the whole feature's floor (ADR 0018).
#[test]
fn each_shown_code_runs_its_glyph_description() {
    let interpretation = Fixture::default().interpret();
    assert!(
        interpretation.is_complete(),
        "a Type 3 font is drawn, not reported: {:?}",
        interpretation.unsupported
    );
    assert_eq!(
        fill_origins(&interpretation).len(),
        2,
        "one fill per glyph, from the two `re f`/`f` descriptions"
    );
}

/// The advance comes from `/Widths` *through* `/FontMatrix`.
///
/// Table 110: the widths "shall be interpreted in glyph space as specified by `FontMatrix`
/// (unlike the widths of a Type 1 font, which are in thousandths of a unit of text space)".
/// The thousandfold difference between the two readings is what this pins: with the
/// conventional matrix a 1000-unit width advances one em, and with a ten-times matrix the
/// same number advances ten.
///
/// It is checked through the *position of the second glyph*, which is the only place an
/// advance is observable, and the transform is the one the second description drew under.
#[test]
fn a_width_advances_through_the_font_matrix() {
    let conventional = Fixture::default().interpret();
    let origins = fill_origins(&conventional);
    assert_eq!(origins.len(), 2);
    // 1000 glyph units × 0.001 × a font size of 10 = 10 page units.
    assert!(
        (origins[1].0 - origins[0].0 - 10.0).abs() < 1e-3,
        "the second glyph should be one em along, and is at {origins:?}"
    );

    let ten_times = Fixture {
        font_matrix: "[0.01 0 0 0.01 0 0]",
        ..Fixture::default()
    }
    .interpret();
    let origins = fill_origins(&ten_times);
    assert_eq!(origins.len(), 2);
    assert!(
        (origins[1].0 - origins[0].0 - 100.0).abs() < 1e-3,
        "a ten-times glyph space advances ten times as far, and gave {origins:?}"
    );
}

/// A `d1` description's colour operators are ignored; a `d0` description's are not.
///
/// Table 111 on `d1`: such a description "should not execute any operators that set the
/// colour ... any use of such operators shall be ignored", and "its colour shall be
/// determined by the graphics state in effect each time this glyph is painted by a
/// text-showing operator". `d0` is the opposite case in the same table — the operator a
/// description uses precisely when it *does* set its own colour.
///
/// The fixture paints the page red and has each glyph try to set blue.
#[test]
fn a_d1_description_takes_its_colour_from_the_page_and_a_d0_one_does_not() {
    let uncoloured = Fixture {
        square: "1000 0 0 0 750 750 d1\n0 0 1 rg\n0 0 750 750 re f",
        content: "1 0 0 rg BT /FT3 10 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();
    assert_eq!(
        fill_colours(&uncoloured),
        vec![[1.0, 0.0, 0.0, 1.0]],
        "a d1 glyph is painted in the colour the text-showing operator was using"
    );

    let coloured = Fixture {
        square: "1000 0 d0\n0 0 1 rg\n0 0 750 750 re f",
        content: "1 0 0 rg BT /FT3 10 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();
    assert_eq!(
        fill_colours(&coloured),
        vec![[0.0, 0.0, 1.0, 1.0]],
        "a d0 glyph specifies its own colour, which is what the operator declares"
    );
}

/// A `d1` glyph description strokes in the *stroking* colour it inherited.
///
/// §9.6.4: "Aside from the CTM, the graphics state shall be inherited from the graphics
/// state at the point of invocation of the text-showing operator that caused the glyph
/// description to be invoked." Both colour parameters are in that state, and each is used
/// by the operation that selects it. Three sentences of the clause say so and none of them
/// is Table 111's singular "[i]ts colour":
///
/// - the sentence listing what a stroking description must set for itself — "the line
///   width, line join, line cap, and dash pattern" — names no colour, because the inherited
///   one is what it gets and §8.6.8 forbids it from stating another;
/// - NOTE 2 is plural: "the text-showing operators are designed to paint glyphs with the
///   current colours";
/// - the clause's own EXAMPLE sets `0.2 0.8 0.0 rg 0.1 0.4 0.0 RG` before each `Tj` for a
///   `d1` `square` glyph whose description is `72 w 0 0 750 750 re B` — a fill *and* a
///   stroke — and Figure 62 draws the border in the second colour.
///
/// `Type3Test.pdf` in `doc/corpora/pdf-differences` puts the case in front of four renderers
/// and the PDF Association's own statement of the correct appearance. `poppler` and
/// `ghostscript` collapse the two colours; `mupdf` and the corpus's reference image do not.
/// ADR 0393.
#[test]
fn an_uncoloured_glyph_strokes_in_the_stroking_colour_it_inherited() {
    let interpretation = Fixture {
        square: "1000 0 5 5 745 745 d1\n50 w\n0 J\n0 j\n[] 0 d\n10 M\n30 30 690 690 re S",
        content: "1 0 0 rg 0 1 0 RG BT /FT3 10 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();

    let strokes: Vec<[f32; 4]> = interpretation
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Stroke {
                paint: Paint::Solid(colour),
                ..
            } => Some([colour.r, colour.g, colour.b, colour.a]),
            _ => None,
        })
        .collect();
    assert_eq!(
        strokes,
        vec![[0.0, 1.0, 0.0, 1.0]],
        "the description strokes, so it strokes in the inherited stroking colour"
    );
}

/// A `d1` description that fills *and* strokes uses both inherited colours, as the clause's
/// own EXAMPLE does.
///
/// §9.6.4's EXAMPLE is this fixture with different numbers: a page stating `rg` and `RG`,
/// and a `d1` `square` whose body is `72 w 0 0 750 750 re B`. One glyph, two colours.
#[test]
fn an_uncoloured_glyph_that_fills_and_strokes_uses_both_inherited_colours() {
    let interpretation = Fixture {
        font_bbox: "[-36 -36 786 786]",
        square: "1000 0 -36 -36 786 786 d1\n72 w\n0 J\n0 j\n[] 0 d\n10 M\n0 0 750 750 re B",
        content: "0.2 0.8 0.0 rg 0.1 0.4 0.0 RG BT /FT3 15 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();

    assert_eq!(
        fill_colours(&interpretation),
        vec![[0.2, 0.8, 0.0, 1.0]],
        "the fill takes the non-stroking colour"
    );
    let strokes: Vec<[f32; 4]> = interpretation
        .display_list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Stroke {
                paint: Paint::Solid(colour),
                ..
            } => Some([colour.r, colour.g, colour.b, colour.a]),
            _ => None,
        })
        .collect();
    assert_eq!(
        strokes,
        vec![[0.1, 0.4, 0.0, 1.0]],
        "and the stroke takes the stroking colour, which is why the EXAMPLE states one"
    );
}

/// A code whose glyph name is not in `/CharProcs` paints nothing and still advances.
///
/// §9.6.4 step b): "If the name is not present as a key in `CharProcs`, no glyph shall be
/// painted." It is not an error, and the width still applies — Table 110 gives `/Widths` an
/// entry for every code in the range whether or not a description exists.
#[test]
fn a_code_with_no_glyph_description_paints_nothing_and_still_advances() {
    let control = Fixture {
        content: "BT /FT3 10 Tf 0 0 Td (ba) Tj ET",
        ..Fixture::default()
    }
    .interpret();
    assert!(
        control.is_complete(),
        "the two-glyph control interprets fully"
    );
    let control_origins = fill_origins(&control);
    assert_eq!(control_origins.len(), 2, "both original CharProcs paint");
    assert!(control_origins[0].0.abs() < 1e-3);
    assert!((control_origins[1].0 - 10.0).abs() < 1e-3);

    let interpretation = Fixture {
        // `/triangle` is dropped from `/CharProcs`, so code 98 names a glyph that is absent.
        content: "BT /FT3 10 Tf 0 0 Td (ba) Tj ET",
        char_procs: "<< /square 8 0 R >>",
        ..Fixture::default()
    }
    .interpret();
    assert!(
        interpretation.is_complete(),
        "a missing glyph is defined behaviour, not a report: {:?}",
        interpretation.unsupported
    );

    let origins = fill_origins(&interpretation);
    assert_eq!(origins.len(), 1, "only the square paints");
    assert!(
        (origins[0].0 - 10.0).abs() < 1e-3,
        "the square follows an advance for the glyph that painted nothing, and is at {origins:?}"
    );
}

/// A `/FontMatrix` with no inverse refuses the font and says the text is not drawn.
///
/// ISO 32000-2 §9.2.4 makes the entry the transformation from glyph space to text space, and
/// a matrix with no inverse is not one: it carries every glyph onto a single point. §9.6.4
/// then makes that matrix the CTM each glyph description runs under, so the descriptions
/// produce marks with no area — which no device can paint and which said nothing about the
/// text they were supposed to be.
///
/// The witness is a producer that wrote a 2048-unit glyph space to two decimal places, which
/// is `[0.00 0 0 -0.00 0 0]` — §8.3.4 NOTE 3's own all-zero example, reached by rounding.
/// `doc/todo/03` has the corpus population; this is the fixture the rule is stated on.
#[test]
fn a_font_matrix_with_no_inverse_refuses_the_font_rather_than_collapsing_its_glyphs() {
    let interpretation = Fixture {
        font_matrix: "[0.00 0 0 -0.00 0 0]",
        ..Fixture::default()
    }
    .interpret();

    assert!(
        fill_origins(&interpretation).is_empty(),
        "no glyph description runs under a matrix that states no glyph space: {:?}",
        fill_origins(&interpretation)
    );

    let detail = interpretation
        .unsupported
        .iter()
        .find_map(|report| match report {
            pdf_model::content::Unsupported::Font { detail } => Some(detail.clone()),
            _ => None,
        })
        .expect("the font is refused and the refusal names it");
    assert!(
        detail.contains("/FT3") && detail.contains("/FontMatrix") && detail.contains("no inverse"),
        "the refusal names the resource, the entry and what is wrong with it: {detail}"
    );
    assert!(
        detail.contains("0 0 0 -0 0 0") || detail.contains("0 0 0 0 0 0"),
        "and it names the six numbers the file states: {detail}"
    );

    assert!(
        interpretation.unsupported.iter().any(|report| matches!(
            report,
            pdf_model::content::Unsupported::Text { operations: 1 }
        )),
        "and the show operation is counted as text the reader does not get: {:?}",
        interpretation.unsupported
    );
    assert!(
        !interpretation.unsupported.iter().any(|report| matches!(
            report,
            pdf_model::content::Unsupported::NoninvertibleMatrix { .. }
        )),
        "and nothing is left to report a bare matrix about: {:?}",
        interpretation.unsupported
    );
}

/// A Type 3 glyph showing itself is refused where it is re-entered rather than recursing forever.
///
/// `ContentStreamCycleType3insideType3.pdf` in the corpus is a file built to do this. A glyph
/// description may legitimately show text in another Type 3 font, so the recursion is real; what
/// §9.6.4's Errata Collection 3 paragraph makes implementation-dependent is a description that
/// "refers to itself directly or indirectly", and that one is refused at its re-entry (ADR 1792).
#[test]
fn a_glyph_that_shows_itself_is_refused_at_its_reentry() {
    let interpretation = Fixture {
        square: "1000 0 d0\nBT /FT3 10 Tf (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();

    assert!(
        interpretation.unsupported.iter().any(|item| matches!(
            item,
            pdf_model::Unsupported::NestingCycle { stream } if stream.contains("/square")
        )),
        "the cycle should be refused naming the glyph it re-enters (ADR 1792): \
         {:?}",
        interpretation.unsupported
    );
}

/// §9.10.2's second method reaches a Type 3 font, and its last resort reaches the rest.
///
/// > If the font is a simple font and the glyph selection algorithm (see 9.6.5, "Character
/// > encoding") uses a glyph name, that name can be looked up in the Adobe Glyph List and Adobe
/// > Glyph List for New Fonts to obtain the corresponding Unicode value.
///
/// A Type 3 font is a simple font and §9.6.4's step b) is a name — "[g]et the glyph name from
/// the Encoding entry" — so the method applies, whatever the argument that the name "names a
/// procedure". It names a procedure *and* a character, and a producer calling one `/colon` has
/// said which.
#[test]
fn a_glyph_name_the_adobe_glyph_list_knows_is_what_the_code_means() {
    let named = Fixture {
        // The two glyphs keep their shapes and take names the list knows.
        content: "BT /FT3 10 Tf 0 0 Td (ab) Tj ET",
        ..Fixture::default()
    };
    let mut bytes = String::from_utf8(named.build()).expect("the fixture is ASCII");
    bytes = bytes.replace(
        "/Differences [97 /square /triangle]",
        "/Differences [97 /A /colon]",
    );
    let document = Document::open(rebuilt(&bytes)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    assert_eq!(pdf_model::interpret(&document, &page).text, "A:");
}

/// And where the name is not in the list, §9.10.2's own permission takes the code.
///
/// > If these methods fail to produce a Unicode value, there is no way to determine what the
/// > character code represents in which case a PDF processor may choose a character code of
/// > their choosing.
///
/// `dvips` names every glyph `aNN` after its own code, which the Adobe Glyph List cannot
/// resolve — `issue918.pdf` is 193 words of English that read back as nothing before this.
#[test]
fn a_name_the_list_does_not_know_leaves_the_code_itself() {
    let bytes = String::from_utf8(Fixture::default().build()).expect("the fixture is ASCII");
    let bytes = bytes.replace(
        "/Differences [97 /square /triangle]",
        "/Differences [97 /a97 /a98]",
    );
    let document = Document::open(rebuilt(&bytes)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    assert_eq!(
        pdf_model::interpret(&document, &page).text,
        "ab",
        "the codes are 97 and 98, which are the printable bytes the choice is bounded to"
    );
}

/// Text a glyph description shows is the glyph, not text of the page.
///
/// §9.6.4 makes a description "a content stream that contains the operators that paint the
/// glyph", so a `Tj` inside one is how the glyph is drawn. `pr4922.pdf` draws its Type 3 glyphs
/// by showing a character of another font, and reading both said every character twice.
#[test]
fn text_shown_inside_a_glyph_description_is_not_read_back() {
    let bytes = String::from_utf8(
        Fixture {
            // The square's description shows a character of the page's own font instead of
            // painting a rectangle, which is `pr4922.pdf`'s shape in four operators.
            square: "1000 0 0 0 750 750 d1\nBT /FT3 10 Tf (b) Tj ET",
            char_procs: "<< /A 8 0 R /colon 9 0 R >>",
            ..Fixture::default()
        }
        .build(),
    )
    .expect("the fixture is ASCII");
    let bytes = bytes.replace(
        "/Differences [97 /square /triangle]",
        "/Differences [97 /A /colon]",
    );
    let document = Document::open(rebuilt(&bytes)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    assert_eq!(
        pdf_model::interpret(&document, &page).text,
        "A:",
        "the description's own show operator is the glyph being painted"
    );
}

/// A code a glyph description shows places no entry in the page's text layer: the page shows the
/// code that invoked the description (§9.6.4's Table 110: the description "constructs and paints
/// the glyph for that character"), so one code the page shows is one entry, whatever its
/// description shows to draw it.
///
/// The same reason as the readback's gate above (ADR 3356). Before the gate the layer held an
/// entry per code the description showed too, an empty span a drag across the glyph highlighted.
#[test]
fn text_shown_inside_a_glyph_description_places_no_text_layer_entry() {
    let bytes = String::from_utf8(
        Fixture {
            square: "1000 0 0 0 750 750 d1\nBT /FT3 10 Tf (b) Tj ET",
            char_procs: "<< /A 8 0 R /colon 9 0 R >>",
            ..Fixture::default()
        }
        .build(),
    )
    .expect("the fixture is ASCII");
    let bytes = bytes.replace(
        "/Differences [97 /square /triangle]",
        "/Differences [97 /A /colon]",
    );
    let document = Document::open(rebuilt(&bytes)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    let spans: Vec<&str> = interpretation
        .text_layer
        .iter()
        .map(|placed| interpretation.text.get(placed.span.clone()).unwrap_or("?"))
        .collect();
    assert_eq!(spans, ["A", ":"], "one entry per code the page shows");
}

/// A glyph description's *own* `/Resources` is searched before the font's and the page's.
///
/// **§7.8.3's first step, and Errata Collection 3 is what put it there** — Issue #128,
/// `/State` `Review` `Completed`, which replaces §9.6.4's two-place rule ("the Resources entry
/// of the Type 3 font dictionary … otherwise … the resource dictionary of the page") with a
/// pointer to §7.8.3 and a four-step search whose first step is "the stream dictionary of that
/// glyph description content stream". `doc/md/` carries neither, because the sponsored copy
/// states EC3 as review markup and the conversion dropped it (ADR 0252, ADR 0253).
///
/// The fixture is built so that only the new step can answer: the square's description says
/// `/X1 Do`, the *glyph stream* names `/X1`, and neither the font dictionary nor the page's
/// resources mention it at all. Under the retired rule the name resolves to nothing and the
/// square is a missing resource; under the amended one it draws.
#[test]
fn a_glyph_description_finds_the_resources_its_own_stream_names() {
    let square = "1000 0 0 0 750 750 d1\n/X1 Do";
    let bytes = String::from_utf8(
        Fixture {
            square,
            ..Fixture::default()
        }
        .build(),
    )
    .expect("the fixture is ASCII");

    // The glyph stream's dictionary gains the `/Resources` §7.8.3 now looks in first, and the
    // form XObject it names is appended as a tenth object.
    let stream_dictionary = format!("8 0 obj\n<< /Length {} >>", square.len() + 1);
    assert!(
        bytes.contains(&stream_dictionary),
        "the fixture's square glyph is object 8 and its length is its own"
    );
    let form = "0 0 300 300 re f";
    let bytes = bytes
        .replace(
            &stream_dictionary,
            &format!(
                "8 0 obj\n<< /Length {} /Resources << /XObject << /X1 10 0 R >> >> >>",
                square.len() + 1
            ),
        )
        .replace(
            "endobj\nxref\n",
            &format!(
                "endobj\n10 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 750 750] \
                 /Length {} >>\nstream\n{form}\nendstream\nendobj\nxref\n",
                form.len() + 1
            ),
        );

    let document = Document::open(rebuilt(&bytes)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the glyph's own resources name /X1, so nothing is missing: {:?}",
        interpretation.unsupported
    );
    assert_eq!(
        fill_origins(&interpretation).len(),
        2,
        "the square is now drawn by the form XObject and the triangle by its own path"
    );
}

/// Errata Collection 3's NOTE 2 for §9.6.4, on the one operator category the ledger denied.
///
/// Issue #111 (`/State` `Review` `Accepted`) inserts below NOTE 1 — in italics rather than as a
/// blockquote, because an erratum's *added* text is in no clause of `doc/md/` and the quotation
/// gate's right-hand side is that conversion: *NOTE 2 Type 3 glyphs can use any PDF operator
/// from any operator category (see "Table 50 - Operator categories" and "Figure 9 - Graphics
/// objects") subject to additional restrictions described in this clause.*
///
/// Table 50's own categories include inline images, which is the case worth a test rather than
/// an assertion: a glyph description whose marks are an inline image is drawn through
/// `pdf_model::inline_image` (ADR 0019). The description declares
/// `d0`, so §8.6.8's restriction — the one NOTE 2's last clause defers to — does not apply and
/// the image is the glyph.
///
/// The rectangle is asymmetric on purpose (trap 13): a transposed placement is a different
/// transform, and a test on a square one could not tell the two apart.
#[test]
fn an_inline_image_is_a_glyph_description_s_marks_like_any_other_operator() {
    let interpretation = Fixture {
        // The image reaches x=950; the other glyph reaches y=750.
        font_bbox: "[0 0 950 750]",
        square: "1000 0 d0\nq 750 0 200 375 0 0 cm\nBI /W 2 /H 2 /CS /G /BPC 8 /F /AHx ID \
                 00ffff00> EI\nQ",
        content: "BT /FT3 10 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();

    assert!(
        interpretation.is_complete(),
        "an inline image inside a glyph description is drawn, not reported: {:?}",
        interpretation.unsupported
    );
    let images = image_transforms(&interpretation);
    assert_eq!(images.len(), 1, "the glyph's one mark is its inline image");
    // The description's `cm` through a 0.001 font matrix at 10-point text: every glyph-space
    // number a hundredth of itself. The shear is what makes the matrix disagree with its own
    // transpose, which a rectangle alone would not.
    let placed = images[0];
    for (got, want, name) in [
        (placed.a, 7.5, "a"),
        (placed.b, 0.0, "b"),
        (placed.c, 2.0, "c"),
        (placed.d, 3.75, "d"),
    ] {
        assert!(
            (got - want).abs() < 1e-4,
            "the image is placed by the description's own matrix, whose {name} is {want}: \
             {placed:?}"
        );
    }
}

/// Table 111's `d1` restriction reaches an inline image, and stops at an image mask.
///
/// §9.6.4, Table 111's `d1` entry:
///
/// > For the same reason, the glyph description shall not include an image; however, an image
/// > mask is acceptable, since it merely defines a region of the page to be painted with the
/// > current colour.
///
/// §8.6.8 is what a reader does about a file that breaks the `shall`: "unless painting an image
/// mask, all image painting operators shall be ignored". So the two halves of this test are one
/// rule seen from both sides, and the second is why the first is not simply "images are dropped
/// inside a glyph description" — which is what a test of the `d1` case alone would establish.
#[test]
fn a_d1_glyph_description_drops_an_image_and_keeps_an_image_mask() {
    let image = Fixture {
        square: "1000 0 0 0 750 750 d1\nq 750 0 0 375 0 0 cm\nBI /W 2 /H 2 /CS /G /BPC 8 /F \
                 /AHx ID 00ffff00> EI\nQ",
        content: "BT /FT3 10 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();
    assert!(
        image_transforms(&image).is_empty(),
        "§8.6.8 ignores an image painting operator inside a `d1` description"
    );

    let mask = Fixture {
        square: "1000 0 0 0 750 750 d1\nq 750 0 0 375 0 0 cm\nBI /W 8 /H 1 /IM true /D [0 1] \
                 /F /AHx ID ff> EI\nQ",
        content: "BT /FT3 10 Tf 0 0 Td (a) Tj ET",
        ..Fixture::default()
    }
    .interpret();
    assert_eq!(
        image_transforms(&mask).len(),
        1,
        "an image mask designates where the inherited colour is painted, so it is not ignored"
    );
}

/// Tolerance test only: this direct-name `/Encoding` violates Type 3 Table 110, which
/// requires an encoding dictionary. It records permissive reader behavior for existing files; it
/// is not valid-input conformance evidence, and ISO does not require acceptance or rejection of
/// this malformed form.
///
/// Table 110's `/Encoding` cell requires a dictionary *of the file*. §9.6.4's step a) is what a
/// processor runs:
///
/// > a) Look up the character code in the font's Encoding entry, as described in 9.6.5,
/// > "Character encoding" to obtain a glyph name.
///
/// and §9.6.5.1 says what may be there:
///
/// > The value of the Encoding entry shall be either a named encoding (the name of one of the
/// > predefined encodings MacRomanEncoding , MacExpertEncoding , or WinAnsiEncoding ) or an
/// > encoding dictionary.
///
/// Taking the first form as no encoding at all and refusing the whole font would cost every glyph
/// on a page (ADR 0892).
#[test]
fn a_named_encoding_maps_codes_to_glyph_names_out_of_annex_d() {
    let interpretation = Fixture {
        encoding: "/WinAnsiEncoding",
        // WinAnsiEncoding names code 97 `/a` and code 98 `/b`, which are the keys §9.6.4's
        // step b) then looks up.
        char_procs: "<< /a 8 0 R /b 9 0 R >>",
        ..Fixture::default()
    }
    .interpret();
    assert!(
        interpretation.is_complete(),
        "a Type 3 font whose /Encoding is a predefined encoding is drawn, not reported: {:?}",
        interpretation.unsupported
    );
    assert_eq!(
        fill_origins(&interpretation).len(),
        2,
        "one fill per glyph, the two codes reaching /a and /b through Annex D's table"
    );
}

/// Tolerance test only: as above, this direct-name `/Encoding` violates Table 110's Type 3
/// dictionary requirement. The known Annex D names discriminate permissive behavior; this is not
/// an assertion that a producer may use the named form.
#[test]
fn a_named_encodings_names_that_char_procs_has_no_key_for_paint_nothing() {
    let interpretation = Fixture {
        encoding: "/WinAnsiEncoding",
        ..Fixture::default()
    }
    .interpret();
    assert!(
        interpretation.is_complete(),
        "§9.6.4 step b) makes an absent key an outcome rather than a failure: {:?}",
        interpretation.unsupported
    );
    assert!(
        fill_origins(&interpretation).is_empty(),
        "/square and /triangle are not what WinAnsiEncoding names codes 97 and 98"
    );
}

/// Tolerance/report-policy test only: this direct-name `/Encoding` violates Type 3 Table
/// 110's required dictionary form. No conformance conclusion follows from refusing this malformed
/// font. For conforming Type 3 inputs, use an encoding dictionary with a complete Differences map.
#[test]
fn an_encoding_name_that_is_not_a_predefined_encoding_is_no_encoding() {
    let interpretation = Fixture {
        encoding: "/NotAnEncoding",
        ..Fixture::default()
    }
    .interpret();
    assert!(
        interpretation
            .unsupported
            .iter()
            .any(|report| format!("{report:?}").contains("/Encoding names no glyph")),
        "an unknown encoding name is reported: {:?}",
        interpretation.unsupported
    );
}

/// Rebuilds a fixture's cross-reference table after a string replacement changed its offsets.
fn rebuilt(source: &str) -> Vec<u8> {
    let body: String = source
        .split_inclusive("endobj\n")
        .filter(|part| part.contains(" 0 obj"))
        .collect();
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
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
