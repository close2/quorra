//! ISO 32000-2 §8.10.2, Table 93: a form's `/BBox` and `/Matrix` are read by place.
//!
//! Each number of the two arrays means what its place says, so an item that is no number is a
//! place the file left unstated and never one the next number moves into (ADR 9883).

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and the fixture's lengths are a \
              page's"
)]

use std::fmt::Write as _;

use pdf_render::{Command, Point};
use pdf_syntax::Document;

/// A page of 100 units that draws one form, whose dictionary holds `entries` and whose content
/// fills the unit square at the form's origin.
fn page(entries: &str) -> Vec<u8> {
    let content = "0 0 1 1 re f";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R \
         /Resources << /XObject << /F 5 0 R >> >> >>"
            .to_owned(),
        "<< /Length 5 >>\nstream\n/F Do\nendstream".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form {entries} /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let size = objects.len() + 1;
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Whether the form's one mark is clipped, and where its origin lands on the page.
fn mark(entries: &str) -> (bool, Point) {
    let document = Document::open(page(entries)).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpreted = pdf_model::interpret(&document, &page);
    interpreted
        .display_list
        .commands()
        .iter()
        .find_map(|command| match command {
            Command::Fill {
                transform, clip, ..
            } => Some((clip.is_some(), transform.apply(Point::new(0.0, 0.0)))),
            _ => None,
        })
        .expect("the form's square")
}

/// `[0 0 null 50 80]` read with the `null` passed over is the box `0 0 50 80`, which no place of
/// the array states. The box is unusable, and the form is drawn unclipped as one that states none.
#[test]
fn a_box_with_an_item_that_is_no_number_is_no_box() {
    let (stated, _) = mark("/BBox [0 0 50 80]");
    assert!(stated, "a box of four numbers clips");
    let (absent, _) = mark("");
    assert!(!absent, "a form with no box is not clipped");
    let (shifted, _) = mark("/BBox [0 0 null 50 80]");
    assert!(!shifted, "a number does not move into the place before it");
    let (long, _) = mark("/BBox [0 0 50 80 null]");
    assert!(long, "the four places are stated");
}

/// The same of the six places of `/Matrix`: `[1 0 0 1 null 30 40]` states no fifth number, and
/// moves nothing by the sixth and seventh.
#[test]
fn a_matrix_with_an_item_that_is_no_number_is_no_matrix() {
    let box_ = "/BBox [0 0 50 80]";
    let origin = |matrix: &str| mark(&format!("{box_} /Matrix {matrix}")).1;
    let (_, unmoved) = mark(box_);
    assert_ne!(origin("[1 0 0 1 30 40]"), unmoved);
    assert_eq!(origin("[1 0 0 1 null 30 40]"), unmoved);
    assert_eq!(origin("[1 0 0 1 30 40 null]"), origin("[1 0 0 1 30 40]"));
}
