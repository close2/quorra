//! ISO 32000-2 §8.7.3.1 and §8.6.8: a coloured tiling pattern's cell starts from the state its
//! parent content stream — the stream whose `scn` selected it — began with, and runs its own
//! colours even where the mark it paints is a `d1` glyph (ADRs 8062, 8063).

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

/// A stream object: `dict`'s entries, a `/Length`, and `content`.
fn stream(dict: &str, content: &str) -> String {
    format!(
        "<< {dict} /Length {} >>\nstream\n{content}\nendstream",
        content.len().saturating_add(1)
    )
}

/// A document whose objects are numbered from 1 in the order given; object 1 is the catalog,
/// 2 the page tree and 3 the one page, which the caller writes.
fn document(objects: &[String]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index + 1);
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

/// Page one of `document` drawn at one pixel per unit of a 100 × 100 media box.
fn render(document: &Document) -> pdf_render::Raster {
    let page = pdf_model::Pages::new(document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .with_medium(pdf_render::Medium::NONE)
        .rasterize(&list, target)
        .expect("supported")
}

/// The pixel whose centre is at page coordinates (`x` + ½, `y` + ½).
fn pixel(raster: &pdf_render::Raster, x: u32, y: u32) -> (u8, u8, u8, u8) {
    let row = raster.height - 1 - y;
    let at = ((row * raster.width + x) as usize) * 4;
    (
        raster.data[at],
        raster.data[at + 1],
        raster.data[at + 2],
        raster.data[at + 3],
    )
}

/// A coloured (`/PaintType 1`) tiling pattern stepping every 20 units, cell box 20 × 20.
fn coloured_pattern(cell: &str) -> String {
    stream(
        "/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 20 20] /XStep 20 /YStep 20 \
         /Resources << >>",
        cell,
    )
}

/// A page showing code `a` of a Type 3 font whose one glyph is `glyph`, at 100 points from the
/// origin, so glyph space's 0..1000 is the page's 0..100; the fill is the coloured pattern whose
/// cell is `cell`, selected on the page before the text object.
fn glyph_painted_with_a_pattern(glyph: &str, cell: &str) -> Document {
    let content = "/Pattern cs /P0 scn BT /T3 100 Tf 0 0 Td (a) Tj ET";
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Pattern << /P0 5 0 R >> /Font << /T3 6 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream("", content),
        coloured_pattern(cell),
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 7 0 R >> \
         /Encoding << /Type /Encoding /Differences [97 /a] >> \
         /FirstChar 97 /LastChar 97 /Widths [1000] /Resources << >> >>"
            .to_owned(),
        stream("", glyph),
    ])
}

/// ISO 32000-2 Table 111's `d1`: the glyph's colour "shall be determined by the graphics state
/// in effect each time this glyph is painted by a text-showing operator", and that colour is a
/// coloured pattern, which §8.7.3.2 says "explicitly sets the colour of each graphical element
/// it paints". The cell's `0 0 1 rg` is the pattern's, not the glyph description's, so §8.6.8's
/// restriction on the description does not reach it: the glyph is blue where the cell paints
/// and clear in the cell's gap.
#[test]
fn a_d1_glyph_painted_with_a_coloured_pattern_shows_the_cells_own_colour() {
    let raster = render(&glyph_painted_with_a_pattern(
        "1000 0 0 0 1000 1000 d1 0 0 1000 1000 re f",
        "0 0 1 rg 0 0 10 10 re f",
    ));
    assert_eq!(
        pixel(&raster, 5, 5),
        (0, 0, 255, 255),
        "the cell's own blue paints the glyph"
    );
    assert_eq!(
        pixel(&raster, 15, 15).3,
        0,
        "and the cell's gap stays clear, so the paint is the pattern"
    );
}

/// The same with the glyph's body an image mask, which Table 111 admits in a `d1` description
/// ("an image mask is acceptable, since it merely defines a region of the page to be painted
/// with the current colour"): the region is painted with the pattern, cell colour and all.
#[test]
fn a_d1_image_mask_glyph_painted_with_a_coloured_pattern_shows_the_cells_own_colour() {
    let raster = render(&glyph_painted_with_a_pattern(
        "1000 0 0 0 1000 1000 d1 q 1000 0 0 1000 0 0 cm BI /W 1 /H 1 /IM true ID \u{0}\nEI Q",
        "0 0 1 rg 0 0 10 10 re f",
    ));
    assert_eq!(
        pixel(&raster, 5, 5),
        (0, 0, 255, 255),
        "the mask's region is painted with the cell's blue"
    );
    assert_eq!(
        pixel(&raster, 15, 15).3,
        0,
        "and the cell's gap stays clear"
    );
}

/// A page that selects the coloured pattern whose cell is `cell` and then paints it inside a
/// form, after `before` has changed the page's graphics state.
fn pattern_painted_in_a_form(before: &str, cell: &str) -> Document {
    let content = format!("{before} /Pattern cs /P0 scn /Fm0 Do");
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /Pattern << /P0 5 0 R >> /XObject << /Fm0 6 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream("", &content),
        coloured_pattern(cell),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >>",
            "0 0 100 100 re f",
        ),
    ])
}

/// ISO 32000-2 §8.7.3.1's second step installs "the graphics state that was in effect at the
/// beginning of the pattern's parent content stream", and §8.7.2 names that stream for the
/// matrix: the one in which the pattern is defined as a resource and selected — the page here.
/// The page began with §8.4's line width of 1.0, so the cell's stroke at y = 5 is one unit wide
/// even though the page set `4 w` before the form that paints it.
#[test]
fn a_cell_painted_in_a_form_starts_from_the_page_that_selected_it() {
    let raster = render(&pattern_painted_in_a_form("4 w", "0 5 m 20 5 l S"));
    assert!(
        pixel(&raster, 10, 4).3 > 0 || pixel(&raster, 10, 5).3 > 0,
        "the cell's stroke is drawn about y = 5"
    );
    assert_eq!(
        pixel(&raster, 10, 3).3,
        0,
        "one unit wide, from the page's beginning state, not four from the state at the Do"
    );
}

/// …and its fill is the page's beginning one, black, rather than the pattern the state at the
/// `Do` holds — a cell that paints before setting a colour paints black, not itself again.
#[test]
fn a_cell_painted_in_a_form_fills_with_the_pages_beginning_colour() {
    let raster = render(&pattern_painted_in_a_form("", "0 0 10 10 re f"));
    assert_eq!(
        pixel(&raster, 5, 5),
        (0, 0, 0, 255),
        "§8.4's initial black, from the page the pattern was selected on"
    );
    assert_eq!(
        pixel(&raster, 15, 15).3,
        0,
        "and the cell's gap stays clear"
    );
}
