//! Where each character the page shows actually is.
//!
//! `Interpretation::text_layer` is the geometry `Interpretation::text` does not have: one entry
//! per character code, carrying the range of the readback it produced and the quadrilateral its
//! glyph occupies. Nothing in ISO 32000-2 asks for it — selecting text is not something the
//! standard describes — so what can be checked is not a clause but a set of invariants, and the
//! invariants are what a defect in this would break.
//!
//! Five things are asserted here, and each of them fails against a different mistake:
//!
//! - **the spans tile the readback in order**, which fails if a code's text is recorded against
//!   the wrong code, or if §14.8.2.5.3's reversal pairs a piece with another glyph's box;
//! - **the boxes are on the page**, which fails if the text rendering matrix is composed in the
//!   wrong order;
//! - **a line of horizontal text advances along x and shares its y**, which fails if the box is
//!   built in the wrong space — glyph space rather than text space, most obviously;
//! - **the invisible text of an OCR layer is placed too**, which is the case the layer exists
//!   for and the one a "draw it and remember where" implementation would miss;
//! - **text on an optional-content layer that is off is placed too**, which fails if hiding a
//!   section is taken to remove its codes rather than its marks — and the redaction, which counts
//!   this layer's entries against its own walk of the content, would then miss them.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pdf_model::content::{Placed, Presence, interpret};
use pdf_model::{Interpretation, Pages};
use pdf_syntax::Document;

/// A document committed in `doc/`, which every checkout has.
fn committed(name: &str) -> Document {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc")
        .join(name);
    let bytes =
        std::fs::read(&path).unwrap_or_else(|e| panic!("{} is committed: {e}", path.display()));
    Document::open(bytes).unwrap()
}

/// One letter-size page whose only content is a line of text in the standard 14 Helvetica under
/// Table 104's mode 3, "Neither fill nor stroke text (invisible)", which is what an OCR layer under
/// a scanned page is.
fn invisible_text_page() -> Vec<u8> {
    text_page(
        "",
        "",
        "BT /F1 12 Tf 3 Tr 72 700 Td (Scanned words) Tj ET",
        &[],
    )
}

/// One letter-size page showing a line of text inside a §8.11.3.2 marked-content section whose
/// optional content group the default configuration turns off (Table 101's `/OFF`).
fn off_layer_text_page() -> Vec<u8> {
    text_page(
        "/OCProperties << /OCGs [6 0 R] /D << /OFF [6 0 R] >> >>",
        "/Properties << /Hidden 6 0 R >>",
        "/OC /Hidden BDC BT /F1 12 Tf 72 700 Td (Hidden words) Tj ET EMC",
        &["<< /Type /OCG /Name (hidden) >>".to_owned()],
    )
}

/// A one-page document over the standard 14 Helvetica as `/F1`: `catalog` and `resources` are
/// added to the catalog and the page's resources, and `extra` are objects 6 onwards.
fn text_page(catalog: &str, resources: &str, content: &str, extra: &[String]) -> Vec<u8> {
    page_in_font(
        catalog,
        resources,
        content,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        extra,
    )
}

/// A one-page document whose `/F1` is the font dictionary `font`, object 5; `extra` are
/// objects 6 onward.
fn page_in_font(
    catalog: &str,
    resources: &str,
    content: &str,
    font: &str,
    extra: &[String],
) -> Vec<u8> {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
             /Resources << /Font << /F1 5 0 R >> {resources} >> /Contents 4 0 R >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        font.to_owned(),
    ];
    objects.extend_from_slice(extra);
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        write!(pdf, "{number} 0 obj\n{object}\nendobj\n").expect("String write");
    }
    let xref = pdf.len();
    let size = objects.len().saturating_add(1);
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("String write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("String write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    )
    .expect("String write");
    pdf.into_bytes()
}

/// Interprets a page of a document.
fn page(document: &Document, index: usize) -> Interpretation {
    let pages = Pages::new(document);
    let page = pages.get(index).expect("the page exists");
    interpret(document, &page)
}

/// The mid-point of a placement's box.
fn centre(placed: &Placed) -> (f32, f32) {
    let quad = placed.quad;
    (
        f32::midpoint(
            f32::midpoint(quad[0], quad[2]),
            f32::midpoint(quad[4], quad[6]),
        ),
        f32::midpoint(
            f32::midpoint(quad[1], quad[3]),
            f32::midpoint(quad[5], quad[7]),
        ),
    )
}

#[test]
fn every_span_is_in_order_and_inside_the_readback() {
    // The readback and the layer are built by one pass over one string of codes, so a span that
    // runs backwards, overlaps its neighbour or points past the end is a pairing that has come
    // apart — which is precisely what §14.8.2.5.3's reversed strings could do and what nothing
    // else in the tree would notice.
    for name in [
        "PDF20_AN001-BPC.pdf",
        "PDF20_AN002-AF.pdf",
        "Tagged-PDF-Best-Practice-Guide.pdf",
    ] {
        let document = committed(name);
        let interpretation = page(&document, 0);
        assert!(!interpretation.text_layer.is_empty(), "{name} shows text");
        let mut previous = 0;
        for placed in &interpretation.text_layer {
            assert!(placed.span.start >= previous, "{name}: out of order");
            assert!(placed.span.end >= placed.span.start, "{name}: backwards");
            assert!(
                interpretation.text.get(placed.span.clone()).is_some(),
                "{name}: {:?} is not a character boundary of the readback",
                placed.span
            );
            previous = placed.span.end;
        }
        assert!(previous <= interpretation.text.len());
    }
}

#[test]
fn the_boxes_are_on_the_page_and_read_left_to_right() {
    // The specification note is set in horizontal writing on an A4 page, so two things must be
    // true of every run of it: the glyphs are inside the page, and consecutive glyphs of one
    // word advance along x at a constant y. A box built in the wrong space — or a text rendering
    // matrix composed the wrong way round — breaks both.
    let document = committed("PDF20_AN001-BPC.pdf");
    let interpretation = page(&document, 0);
    let size = interpretation.display_list.page_size;

    for placed in &interpretation.text_layer {
        let (x, y) = centre(placed);
        assert!(
            (0.0..=size.width).contains(&x) && (0.0..=size.height).contains(&y),
            "{:?} is off a {size:?} page",
            centre(placed)
        );
    }

    // The first run of at least four consecutive placements whose readback is all alphabetic —
    // a word — and what it must look like.
    let word: Vec<&Placed> = interpretation
        .text_layer
        .windows(4)
        .find(|window| {
            window.iter().all(|placed| {
                interpretation.text[placed.span.clone()]
                    .chars()
                    .all(char::is_alphabetic)
                    && !placed.span.is_empty()
            })
        })
        .expect("the page has a word on it")
        .iter()
        .collect();
    for pair in word.windows(2) {
        let (first, second) = (centre(pair[0]), centre(pair[1]));
        assert!(second.0 > first.0, "a word advances: {first:?} {second:?}");
        assert!(
            (second.1 - first.1).abs() < 0.01,
            "on one line: {first:?} {second:?}"
        );
    }
}

#[test]
fn a_glyphs_box_is_as_wide_as_its_advance_and_as_tall_as_the_font() {
    // The box is the advance by the font's own reach above and below the baseline (Table 120's
    // `/Ascent` and `/Descent`), mapped by §9.4.4's text rendering matrix. On an unrotated page
    // at the default scale that makes each box exactly the glyph's advance wide, so the boxes of
    // a word abut: the right edge of one is the left edge of the next, with no gap and no
    // overlap. That is a stronger statement than "increasing x" and it is what a caret between
    // two characters needs.
    let document = committed("PDF20_AN001-BPC.pdf");
    let (mut abutting, mut comparable) = (0, 0);
    for index in 0..5 {
        let interpretation = page(&document, index);
        for pair in interpretation.text_layer.windows(2) {
            let (left, right) = (pair[0].quad, pair[1].quad);
            // Same line, same size: only then are the two boxes comparable.
            if (left[1] - right[1]).abs() > 0.01 || (left[5] - right[5]).abs() > 0.01 {
                continue;
            }
            comparable += 1;
            if (left[2] - right[0]).abs() < 0.01 {
                abutting += 1;
            }
        }
    }
    // **Not most of them**, and the number is worth writing down: 1485 of 5898 on this document,
    // because §9.3.2's character spacing and a `TJ` array's own offsets both move the next glyph
    // and this producer uses both heavily. What makes the assertion discriminating is the
    // counterfactual, which was measured rather than assumed: giving every box the em width
    // instead of the glyph's advance takes it to **0 of 5898**.
    println!("{abutting} of {comparable} consecutive pairs abut");
    assert!(comparable > 4000, "enough pairs to mean something");
    assert!(
        abutting > 1000,
        "{abutting} of {comparable} pairs abut; the em-box mistake gives none at all"
    );
}

#[test]
fn invisible_text_is_placed_too() {
    // Rendering mode 3 draws nothing, and an OCR layer under a scanned page is nothing but mode
    // 3 — which is the text a person most wants to select. The page is built here rather than
    // taken from a corpus, so the test runs on every checkout and cannot pass by finding no file.
    let document = Document::open(invisible_text_page()).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's offsets are exact");
    let interpretation = page(&document, 0);
    assert!(
        !interpretation.text.is_empty(),
        "the page reads back as text"
    );
    assert_eq!(
        interpretation.glyphs, 0,
        "and marks the page with no glyphs at all"
    );
    assert!(
        !interpretation.text_layer.is_empty(),
        "so a layer built from what was *drawn* would be empty"
    );
    assert!(
        interpretation
            .text_layer
            .iter()
            .all(|placed| placed.presence == Presence::Shown),
        "and invisible is not hidden: §9.3.6's mode 3 is content the page shows (ADR 7125)"
    );
    let size = interpretation.display_list.page_size;
    for placed in &interpretation.text_layer {
        let (x, y) = centre(placed);
        assert!(
            (0.0..=size.width).contains(&x) && (0.0..=size.height).contains(&y),
            "{:?} is off a {size:?} page",
            centre(placed)
        );
    }
}

#[test]
fn text_on_a_layer_that_is_off_is_read_back_and_placed_but_not_drawn() {
    // §8.11.3.1 hides what a section *draws* and nothing else, and every code the page shows has
    // a placement: the redaction (`pdf-transform`'s `redact`) reads this layer one entry per code
    // and holds its own walk of the content to the same count, so a code left out here would be
    // a code the redaction cannot find — and text on a layer that is off is text a redaction must
    // remove (A834). ADR 5557 has the argument, and what it leaves a window to decide.
    let document = Document::open(off_layer_text_page()).expect("the fixture opens");
    assert!(!document.was_recovered(), "the fixture's offsets are exact");
    let interpretation = page(&document, 0);
    assert_eq!(
        interpretation.glyphs, 0,
        "the layer is off, so nothing is drawn"
    );
    assert!(
        interpretation.text.contains("Hidden words"),
        "the codes still read back: {:?}",
        interpretation.text
    );
    assert_eq!(
        interpretation.text_layer.len(),
        "Hidden words".len(),
        "and every code the page showed is placed"
    );
    // ADR 7125: each entry says §8.11 hid it, so a window can leave it out of what a pointer
    // reaches while the redaction still finds it here.
    assert!(
        interpretation
            .text_layer
            .iter()
            .all(|placed| placed.presence == Presence::HiddenByOptionalContent),
        "every hidden code says so"
    );
}

/// A Type 3 font stating `bbox` under `/FontMatrix [0.001 0 0 0.001 0 0]`, with one glyph `a`
/// that paints nothing, shown at 20 points from (100, 400); the first placement's lowest and
/// highest y.
fn type3_reach(bbox: &str) -> (f32, f32) {
    let font = format!(
        "<< /Type /Font /Subtype /Type3 /FontBBox {bbox} /FontMatrix [0.001 0 0 0.001 0 0] \
         /CharProcs << /a 7 0 R >> /Encoding 6 0 R /FirstChar 97 /LastChar 97 /Widths [500] >>"
    );
    let extra = [
        "<< /Type /Encoding /Differences [97 /a] >>".to_owned(),
        "<< /Length 8 >>\nstream\n500 0 d0\nendstream".to_owned(),
    ];
    let bytes = page_in_font("", "", "BT /F1 20 Tf 100 400 Td (a) Tj ET", &font, &extra);
    let document = Document::open(bytes).expect("the document opens");
    let interpretation = page(&document, 0);
    let placed = interpretation
        .text_layer
        .first()
        .expect("the glyph is placed");
    let ys = [
        placed.quad[1],
        placed.quad[3],
        placed.quad[5],
        placed.quad[7],
    ];
    let low = ys.iter().copied().fold(f32::INFINITY, f32::min);
    let high = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    (low - 400.0, high - 400.0)
}

#[test]
fn a_type3_glyphs_box_reaches_as_far_as_its_font_bbox() {
    // ISO 32000-2 §9.6.4 Table 110 requires `/FontBBox` of a Type 3 font, "expressed in the glyph
    // coordinate system"; `/FontMatrix` carries it to text space. [0 -200 500 700] at 0.001 and
    // 20 points reaches -200 × 0.001 × 20 = -4 below the baseline and 700 × 0.001 × 20 = 14 above
    // it, where the em box gave 0 and 20.
    let (low, high) = type3_reach("[0 -200 500 700]");
    assert!((low + 4.0).abs() < 1e-3, "reaches {low} below, not -4");
    assert!((high - 14.0).abs() < 1e-3, "reaches {high} above, not 14");
    // §7.9.5: a rectangle is "any two diagonally opposite corners", so the corners in the
    // other order state the same box.
    let (low, high) = type3_reach("[500 700 0 -200]");
    assert!((low + 4.0).abs() < 1e-3 && (high - 14.0).abs() < 1e-3);
}

#[test]
fn a_type3_font_bbox_of_four_zeros_says_nothing_of_its_reach() {
    // Table 110: "If all four elements of the rectangle are zero, a PDF processor shall make no
    // assumptions about glyph sizes based on the font bounding box." The em box stands, as a
    // documented choice (`Type3Font::extent`): one em above the baseline, nothing below.
    let (low, high) = type3_reach("[0 0 0 0]");
    assert!(low.abs() < 1e-3, "reaches {low} below, not 0");
    assert!((high - 20.0).abs() < 1e-3, "reaches {high} above, not 20");
}
