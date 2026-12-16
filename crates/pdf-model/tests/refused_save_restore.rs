//! ISO 32000-2 §8.4.2: a `q` this reader refuses past `MAX_STATE_DEPTH` is still paired with its
//! own `Q`, so every other level restores the state its own `q` saved (ADR 8061).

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

/// A one-page document of a 100 × 100 media box whose content is `content`.
fn page(content: &str) -> Document {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len().saturating_add(1)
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

/// The centre pixel of page one, and what the interpretation reported.
fn centre(document: &Document) -> ((u8, u8, u8), String) {
    let page = pdf_model::Pages::new(document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(document, &page);
    let reported = format!("{:?}", interpretation.unsupported);
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    let raster = CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported");
    let at = (50 * raster.width as usize + 50) * 4;
    (
        (raster.data[at], raster.data[at + 1], raster.data[at + 2]),
        reported,
    )
}

/// The finding's fixture: 255 `q` under blue, a 256th that saves red, a 257th refused under
/// green, then the refused one's `Q` and the 256th's `Q`.
///
/// §8.4.2: "The Q operator shall restore the entire graphics state to its former value by
/// popping it from the stack." The 256th `Q` restores what the 256th `q` pushed, which is red;
/// the refused `q` pushed nothing, so its `Q` takes nothing off. The fill after both is red.
/// Popping one level early leaves the blue the 255th `q` saved.
#[test]
fn a_refused_saves_restore_leaves_the_level_outside_it_in_force() {
    let mut content = String::from("0 0 1 rg\n");
    content.push_str(&"q\n".repeat(255));
    content.push_str("1 0 0 rg q 0 1 0 rg q Q Q 0 0 100 100 re f\n");
    let (colour, reported) = centre(&page(&content));
    assert!(
        reported.contains("MAX_STATE_DEPTH"),
        "the 257th q is still refused by name: {reported}"
    );
    assert_eq!(
        colour,
        (255, 0, 0),
        "the 256th level's own red, restored by its own Q"
    );
}

/// The levels outside the refusal keep their pairing to the outermost one. Under green, 300
/// levels each set blue after their `q`; 299 `Q`s then close all but the first level, whose state
/// is the blue it set — §8.4.2's "former value" of the second `q`. Pairing a refused `q`'s `Q`
/// with an admitted level instead closes the first level too and leaves the green it began under.
#[test]
fn every_level_outside_a_refusal_restores_its_own_state() {
    let mut content = String::from("0 1 0 rg\n");
    content.push_str(&"q 0 0 1 rg\n".repeat(300));
    content.push_str(&"Q\n".repeat(299));
    content.push_str("0 0 100 100 re f\n");
    let (colour, reported) = centre(&page(&content));
    assert!(
        reported.contains("MAX_STATE_DEPTH"),
        "the 44 q past the bound are refused by name: {reported}"
    );
    assert_eq!(
        colour,
        (0, 0, 255),
        "the first level is still open, and its own blue is in force"
    );
}
