//! ISO 32000-2 §9.4.4: a Type 3 font this reader refuses for want of `/CharProcs` or `/Encoding`
//! still moves the text matrix by its `/Widths` through its `/FontMatrix`, and the refusal is
//! still said (ADR 8064).

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture or an out-of-range pixel should fail loudly, \
              and the fixtures are small enough that no index can overflow"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

const GENEROUS: u64 = 1 << 30;

/// A page that shows `(a)` in `/T3`, whose dictionary is `refused`, then `(b)` in `/T4`, a
/// Type 3 font whose one glyph is a 1000-unit square at `/FontMatrix` 0.001: at 10 points, a
/// 10 × 10 box wherever the text matrix has reached.
fn fixture(refused: &str) -> Document {
    let content = "BT /T3 10 Tf 10 10 Td (a) Tj /T4 10 Tf (b) Tj ET";
    let glyph = "1000 0 d0 0 0 1000 1000 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Font << /T3 5 0 R /T4 6 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n{refused}\nendobj\n\
         6 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /b 7 0 R >> \
         /Encoding << /Type /Encoding /Differences [98 /b] >> \
         /FirstChar 98 /LastChar 98 /Widths [1000] >>\nendobj\n\
         7 0 obj\n<< /Length {} >>\nstream\n{glyph}\nendstream\nendobj\n",
        content.len() + 1,
        glyph.len() + 1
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
    Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
}

/// Whether the pixel whose centre is at page (`x` + ½, 15 + ½) is painted, and the reports.
fn painted_at(document: &Document, x: u32) -> (bool, String) {
    let page = pdf_model::Pages::new(document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(document, &page);
    let reported = format!("{:?}", interpretation.unsupported);
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    let row = raster.height - 1 - 15;
    let at = ((row * raster.width + x) as usize) * 4;
    (raster.data[at + 3] > 0, reported)
}

/// `/Widths [500]` at `/FontMatrix` 0.001 and 10 points is §9.4.4's displacement of 5 units, so
/// `(b)` begins at x = 15 and its box covers 15..25: painted at 22, clear at 12.
fn assert_advanced_by_five(refused: &str, why: &str) {
    let document = fixture(refused);
    let (at_twelve, reported) = painted_at(&document, 12);
    let (at_twenty_two, _) = painted_at(&document, 22);
    assert!(
        reported.contains("/T3 is a Type 3 font"),
        "the refusal is still said: {reported}"
    );
    assert!(
        at_twenty_two && !at_twelve,
        "{why}: (b) starts 5 units on, past the refused (a)'s width"
    );
}

#[test]
fn a_type3_font_with_no_char_procs_still_advances_by_its_widths() {
    assert_advanced_by_five(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
         /FontMatrix [0.001 0 0 0.001 0 0] \
         /Encoding << /Type /Encoding /Differences [97 /a] >> \
         /FirstChar 97 /LastChar 97 /Widths [500] >>",
        "no /CharProcs",
    );
}

#[test]
fn a_type3_font_with_no_encoding_still_advances_by_its_widths() {
    assert_advanced_by_five(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << >> \
         /FirstChar 97 /LastChar 97 /Widths [500] >>",
        "no /Encoding",
    );
}

/// The stated choice's other half: with no `/FontMatrix`, no glyph space is stated for the
/// widths to be read in, so no advance is invented and `(b)` begins where `(a)` did.
#[test]
fn a_type3_font_with_no_font_matrix_keeps_no_advance() {
    let document = fixture(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
         /CharProcs << >> /Encoding << /Type /Encoding /Differences [97 /a] >> \
         /FirstChar 97 /LastChar 97 /Widths [500] >>",
    );
    let (at_twelve, reported) = painted_at(&document, 12);
    assert!(
        reported.contains("no /FontMatrix"),
        "refused by name: {reported}"
    );
    assert!(at_twelve, "(b) begins at x = 10, where (a) did");
}
