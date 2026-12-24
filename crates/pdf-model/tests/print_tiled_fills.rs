//! What a print interpretation records of a path, not a glyph, filled with a tiling pattern (ISO
//! 32000-2 §8.7.3, ADR 5031): the path, its transform and its rule (§8.5.3.3), and what the tiling
//! expanded — and that a page drawn for the screen, and a path filled inside another tiling's cell,
//! record none of it.
//!
//! Expected values follow from the clauses: `f*` fills under the even-odd rule (§8.5.3.3.3), and
//! the tiles are cut to the path's interior; Table 74's `/XStep`, `/YStep` and `/BBox` are the
//! lattice and the box; a pattern's cell is a content stream of its own (§8.7.3.1), whose fills
//! are the tiling's commands, not the page's.
#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and the \
              offsets and indices below are the small ones this file wrote"
)]

use std::fmt::Write as _;

use pdf_model::optional_content::Purpose;
use pdf_model::view::ViewState;
use pdf_render::{Command, FillRule, TiledPart};
use pdf_syntax::Document;

/// One page whose content is `content`, with the coloured tiling `/P` (whose cell is `cell` and
/// which may use `/Q` itself) and the coloured tiling `/Q`, a red square in a four-unit box.
fn document(content: &str, cell: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Font << /F1 6 0 R >> /Pattern << /P 5 0 R /Q 7 0 R >> >> \
         /Contents 4 0 R >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len() + 1
        ),
        format!(
            "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 \
             /BBox [0 0 10 10] /XStep 10 /YStep 10 /Resources << /Pattern << /Q 7 0 R >> >> \
             /Length {} >>\nstream\n{cell}\nendstream",
            cell.len() + 1
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 4 4] /XStep 4 /YStep 4 /Resources << >> /Length 28 >>\n\
         stream\n0.8 0.1 0.1 rg 1 1 2 2 re f\nendstream"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        writeln!(out, "{} 0 obj\n{object}\nendobj", index + 1).expect("write object");
    }
    let xref = out.len();
    writeln!(out, "xref\n0 {}\n0000000000 65535 f ", objects.len() + 1).expect("xref");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("offset");
    }
    write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    )
    .expect("trailer");
    out.into_bytes()
}

fn interpret(bytes: Vec<u8>, purpose: Purpose) -> pdf_model::content::Interpretation {
    let document = Document::open(bytes).expect("the fixture parses");
    assert!(!document.was_recovered(), "the fixture's offsets are exact");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let mut view = ViewState::of(&document);
    view.set_purpose(purpose);
    pdf_model::content::interpret_with(&document, &page, &view)
}

/// Whether `command` is drawn inside `clip`.
fn inside(
    list: &pdf_render::DisplayList,
    command: &Command,
    clip: Option<pdf_render::ClipId>,
) -> bool {
    let mut at = command.clip();
    while let Some(id) = at {
        if Some(id) == clip {
            return true;
        }
        at = list.clip(id).and_then(|link| link.parent);
    }
    false
}

/// A ring filled with `f*` and a coloured cell of a blue and a green square.
const RING: &str = "/Pattern cs /P scn 40 40 200 100 re 100 70 60 40 re f*";
const CELL: &str = "0.1 0.2 0.7 rg 1 1 4 4 re f 0.1 0.6 0.2 rg 6 6 3 3 re f";

#[test]
fn a_printed_path_filled_with_a_tiling_records_its_rule_its_tiles_and_its_cell() {
    let printed = interpret(document(RING, CELL), Purpose::Print);
    assert_eq!(printed.tiled_fills.len(), 1, "{:?}", printed.tiled_fills);
    let fill = &printed.tiled_fills[0];
    assert_eq!(
        fill.part,
        TiledPart::Fill(FillRule::EvenOdd),
        "`f*` is §8.5.3.3.3's rule"
    );
    let region = printed
        .display_list
        .clip(fill.tiling.region_clip.expect("a fill's region is a clip"))
        .expect("the region's clip is the list's");
    assert_eq!(region.fill_rule, FillRule::EvenOdd);
    assert_eq!(*fill.outline, region.path, "the region is the path's own");
    assert_eq!(fill.tiling.step, (10.0, 10.0), "Table 74's steps");
    assert_eq!(fill.tiling.bbox, Some([0.0, 0.0, 10.0, 10.0]));
    let tiles = &printed.display_list.commands()[fill.tiling.commands.clone()];
    assert!(!tiles.is_empty(), "the tiles are recorded");
    assert!(
        tiles
            .iter()
            .all(|command| inside(&printed.display_list, command, fill.tiling.region_clip)),
        "every tile is cut to the path's interior"
    );
    assert!(!fill.tiling.cell.is_empty(), "the cell as drawn once");
    assert!(printed.glyph_marks.is_empty(), "no glyph was shown");
}

#[test]
fn a_page_drawn_for_the_screen_records_no_tiled_fill() {
    let viewed = interpret(document(RING, CELL), Purpose::View);
    assert!(
        viewed.tiled_fills.is_empty(),
        "nothing is marked for the screen"
    );
    let printed = interpret(document(RING, CELL), Purpose::Print);
    assert_eq!(
        viewed.display_list.commands(),
        printed.display_list.commands(),
        "the record changes nothing the list draws"
    );
}

/// A cell that fills a square with `/Q`: the path inside the cell is the cell's command, which the
/// tiling copies and folds after a record would be taken, so only the page's own fill records.
#[test]
fn a_path_filled_inside_a_tilings_cell_records_nothing() {
    let printed = interpret(
        document(RING, "/Pattern cs /Q scn 1 1 8 8 re f"),
        Purpose::Print,
    );
    assert_eq!(printed.tiled_fills.len(), 1, "{:?}", printed.tiled_fills);
    assert_eq!(
        printed.tiled_fills[0].part,
        TiledPart::Fill(FillRule::EvenOdd)
    );
}

/// Text in the same tiling is a glyph's record (ADR 4981), not a path's.
#[test]
fn text_in_a_tiling_records_glyphs_and_no_tiled_fill() {
    let printed = interpret(
        document("/Pattern cs /P scn BT /F1 48 Tf 40 120 Td (Ab) Tj ET", CELL),
        Purpose::Print,
    );
    assert!(printed.tiled_fills.is_empty(), "{:?}", printed.tiled_fills);
    assert_eq!(
        printed
            .glyph_marks
            .iter()
            .filter(|glyph| glyph.tiling.is_some())
            .count(),
        2
    );
}

/// The tiled fill or stroke records of `printed` that are strokes, each with its stroke and shape.
fn strokes(
    printed: &pdf_model::content::Interpretation,
) -> Vec<(
    &pdf_render::TiledFill,
    &pdf_render::Stroke,
    pdf_render::SoftMaskId,
)> {
    printed
        .tiled_fills
        .iter()
        .filter_map(|fill| match &fill.part {
            TiledPart::Stroke { stroke, shape } => Some((fill, stroke, *shape)),
            TiledPart::Fill(_) => None,
        })
        .collect()
}

/// ADR 5045: a path stroked with a tiling (§8.7.2 makes the pattern the stroke's colour) records
/// its stroke and the shape its tiles are cut to — one group, shaped by an alpha mask whose one
/// command strokes the very outline the record names (§11.5.2) — and no clip is the region.
#[test]
fn a_printed_path_stroked_with_a_tiling_records_its_stroke_and_its_shape() {
    const CLIPPED_STROKE: &str = "20 20 100 100 re W n /Pattern CS /P SCN 6 w 40 40 200 100 re S";
    let printed = interpret(document(CLIPPED_STROKE, CELL), Purpose::Print);
    let strokes = strokes(&printed);
    assert_eq!(strokes.len(), 1, "{:?}", printed.tiled_fills);
    let (fill, stroke, shape) = strokes[0];
    assert!(
        (stroke.width - 6.0).abs() < 1e-6,
        "the `w` the stroke ran under"
    );
    let list = &printed.display_list;
    let [Command::Group { mask, commands, .. }] = &list.commands()[fill.tiling.commands.clone()]
    else {
        panic!(
            "one group: {:?}",
            &list.commands()[fill.tiling.commands.clone()]
        );
    };
    assert_eq!(*mask, Some(shape), "the group is shaped by the stroke");
    assert!(!commands.is_empty(), "the tiles are the group's");
    let mask = list.soft_mask(shape).expect("the shape is the list's");
    let [Command::Stroke { path, .. }] = mask.commands.as_slice() else {
        panic!("one stroke: {:?}", mask.commands);
    };
    assert!(
        std::sync::Arc::ptr_eq(path, &fill.outline),
        "the record's own outline"
    );
    assert!(
        fill.tiling.region_clip.is_some(),
        "the page's clip is in force"
    );
    assert!(
        commands
            .iter()
            .all(|command| inside(list, command, fill.tiling.region_clip)),
        "the tiles are inside the clip in force"
    );
    assert!(!fill.tiling.cell.is_empty(), "the cell as drawn once");
    let viewed = interpret(document(CLIPPED_STROKE, CELL), Purpose::View);
    assert!(
        viewed.tiled_fills.is_empty(),
        "nothing is marked for the screen"
    );
    assert_eq!(viewed.display_list.commands(), list.commands());
}

/// `B` with the tiling as both colours records the fill and the stroke, each its own part.
#[test]
fn a_path_filled_and_stroked_with_a_tiling_records_both_parts() {
    let printed = interpret(
        document(
            "/Pattern cs /P scn /Pattern CS /P SCN 4 w 40 40 200 100 re B",
            CELL,
        ),
        Purpose::Print,
    );
    let parts: Vec<bool> = printed
        .tiled_fills
        .iter()
        .map(|fill| matches!(fill.part, TiledPart::Stroke { .. }))
        .collect();
    assert_eq!(parts, [false, true], "{:?}", printed.tiled_fills);
}

/// A glyph stroked with a tiling (§9.3.6's mode 1) records its stroke as a path's, the outline in
/// user space; and a glyph filled and stroked with it (mode 2) keeps its fill's record on its mark
/// beside the stroke's.
#[test]
fn a_glyph_stroked_with_a_tiling_records_its_stroke_and_keeps_its_fills_record() {
    let stroked = interpret(
        document(
            "/Pattern CS /P SCN 2 w BT /F1 48 Tf 1 Tr 40 120 Td (A) Tj ET",
            CELL,
        ),
        Purpose::Print,
    );
    assert_eq!(strokes(&stroked).len(), 1, "{:?}", stroked.tiled_fills);
    assert!(
        stroked
            .glyph_marks
            .iter()
            .all(|glyph| glyph.tiling.is_none())
    );
    // ADR 5061: the glyph only stroked is marked, by the very outline its stroke's record names,
    // so that a print states its text.
    let [mark] = stroked.glyph_marks.as_slice() else {
        panic!("one mark: {:?}", stroked.glyph_marks);
    };
    assert!(!mark.filled, "mode 1 does not fill");
    assert!(
        mark.stroke
            .as_ref()
            .is_some_and(|path| std::sync::Arc::ptr_eq(path, &stroked.tiled_fills[0].outline)),
        "the mark names the stroke's record"
    );
    assert_eq!(stroked.unmarked_glyphs.total(), 0);
    let both = interpret(
        document(
            "/Pattern cs /P scn /Pattern CS /P SCN 2 w BT /F1 48 Tf 2 Tr 40 120 Td (A) Tj ET",
            CELL,
        ),
        Purpose::Print,
    );
    assert_eq!(strokes(&both).len(), 1, "{:?}", both.tiled_fills);
    assert_eq!(
        both.glyph_marks
            .iter()
            .filter(|glyph| glyph.tiling.is_some())
            .count(),
        1,
        "the fill's record stays the glyph's"
    );
    assert!(
        both.glyph_marks
            .iter()
            .all(|glyph| glyph.filled && glyph.stroke.is_some()),
        "mode 2 fills and strokes"
    );
}
