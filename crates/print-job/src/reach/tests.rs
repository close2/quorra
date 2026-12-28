//! Where a page goes on a printer that cannot mark the whole sheet, by the arithmetic alone.

use super::{HardMargins, OnTheSheet, Turn, on_the_sheet};
use crate::sheet::{PagesPerSheet, Scaling, cell, placement};

const A4: (f32, f32) = (595.0, 842.0);
const LANDSCAPE: (f32, f32) = (842.0, 595.0);
const SCALINGS: [Scaling; 3] = [
    Scaling::ActualSize,
    Scaling::ShrinkToFit,
    Scaling::FitToPage,
];
const COUNTS: [PagesPerSheet; 3] = [PagesPerSheet::One, PagesPerSheet::Two, PagesPerSheet::Four];
const NEAR: f32 = 0.01;

/// An upright paper whose four strips all differ.
fn uneven() -> HardMargins {
    HardMargins::new(12.0, 36.0, 14.0, 18.0)
}

/// Whether the page lies inside what `margins` leave of `paper`.
fn is_marked(on: &OnTheSheet, paper: (f32, f32), margins: HardMargins) -> bool {
    let (x, y) = on.cell.origin;
    let (width, height) = on.cell.extent;
    x >= margins.left - NEAR
        && y >= margins.bottom - NEAR
        && x + width <= paper.0 - margins.right + NEAR
        && y + height <= paper.1 - margins.top + NEAR
}

/// A file's sheet has no strips, and a page on it lands where [`cell`] and [`placement`] put it.
#[test]
fn a_sheet_without_margins_is_placed_as_before() {
    for paper in [A4, LANDSCAPE] {
        for page in [A4, LANDSCAPE, (200.0, 300.0), (1191.0, 1684.0)] {
            for scaling in SCALINGS {
                for per_sheet in COUNTS {
                    let shared = placement(paper, page, scaling, per_sheet).expect("placed");
                    for index in 0..per_sheet.count() {
                        let plain = cell(paper, page, scaling, per_sheet, index).expect("a cell");
                        let on = on_the_sheet(
                            paper,
                            HardMargins::default(),
                            page,
                            scaling,
                            per_sheet,
                            index,
                        )
                        .expect("a place");
                        let what = format!("{paper:?} {page:?} {scaling:?} {per_sheet:?} {index}");
                        for (here, there) in [
                            (on.cell.origin.0, plain.origin.0),
                            (on.cell.origin.1, plain.origin.1),
                            (on.cell.extent.0, plain.extent.0),
                            (on.cell.extent.1, plain.extent.1),
                            (on.page_scale, shared.page_scale),
                        ]
                        .into_iter()
                        .chain(on.media.into_iter().zip(shared.media_in_page_space()))
                        {
                            assert!((here - there).abs() < NEAR, "{what}: {on:?} {plain:?}");
                        }
                    }
                }
            }
        }
    }
}

/// A page the size of its sheet, and one larger, are fitted inside the strips: alone, and beside
/// others, whatever the scaling, and however the sheet is turned. Nothing of them is cut.
#[test]
fn a_fitted_page_is_fitted_to_what_the_printer_marks() {
    for (paper, turn) in [
        (A4, Turn::Upright),
        (A4, Turn::UpsideDown),
        (LANDSCAPE, Turn::Landscape),
        (LANDSCAPE, Turn::ReverseLandscape),
        (LANDSCAPE, Turn::LandscapeEitherWay),
    ] {
        let margins = uneven().turned(turn);
        for page in [A4, LANDSCAPE, (1191.0, 1684.0)] {
            for scaling in SCALINGS {
                for per_sheet in COUNTS {
                    if (scaling, per_sheet) == (Scaling::ActualSize, PagesPerSheet::One) {
                        continue;
                    }
                    for index in 0..per_sheet.count() {
                        let on = on_the_sheet(paper, margins, page, scaling, per_sheet, index)
                            .expect("a place");
                        assert!(
                            is_marked(&on, paper, margins) && !on.overhangs,
                            "{turn:?} {page:?} {scaling:?} {per_sheet:?} {index}: {on:?}"
                        );
                    }
                }
            }
        }
    }
}

/// The strips go round with the paper. A landscape sheet whose top edge is the paper's left one
/// has the paper's bottom along its left edge; turned the other way, along its right.
#[test]
fn the_margins_turn_with_the_sheet() {
    let upright = uneven();
    assert_eq!(upright.turned(Turn::Upright), upright);
    assert_eq!(
        upright.turned(Turn::Landscape),
        HardMargins::new(14.0, 18.0, 36.0, 12.0)
    );
    assert_eq!(
        upright.turned(Turn::ReverseLandscape),
        upright.turned(Turn::Landscape).turned(Turn::UpsideDown)
    );
    assert_eq!(
        upright.turned(Turn::Landscape).turned(Turn::Landscape),
        upright.turned(Turn::UpsideDown),
        "two quarter turns are a half"
    );
    let either = upright.turned(Turn::LandscapeEitherWay);
    assert_eq!(either, HardMargins::new(18.0, 18.0, 36.0, 36.0));
}

/// ISO 32000-2 §12.5.6.22's Table 194 takes percentages of the target media, which stays the
/// sheet, or this page's portion of it, whatever its printer can mark.
#[test]
fn the_media_is_the_sheets_portion_and_not_what_is_marked() {
    for (per_sheet, portion) in [
        (PagesPerSheet::One, A4),
        (PagesPerSheet::Two, (595.0, 421.0)),
        (PagesPerSheet::Four, (297.5, 421.0)),
    ] {
        for index in 0..per_sheet.count() {
            let on = on_the_sheet(A4, uneven(), A4, Scaling::ShrinkToFit, per_sheet, index)
                .expect("a place");
            let [left, bottom, right, top] = on.media.map(|value| value * on.page_scale);
            assert!(
                (right - left - portion.0).abs() < NEAR && (top - bottom - portion.1).abs() < NEAR,
                "{per_sheet:?} {index}: {on:?}"
            );
            // The media's corner lies on a line of the sheet's grid.
            let corner = (on.cell.origin.0 + left, on.cell.origin.1 + bottom);
            for (at, step) in [(corner.0, portion.0), (corner.1, portion.1)] {
                let lines = at / step;
                assert!((lines - lines.round()).abs() < NEAR, "{index}: {corner:?}");
            }
        }
    }
}

/// At its own size a page alone on its sheet stays centred on the paper, and what a strip takes
/// of it is said; a page the strips do not reach is not said to be cut.
#[test]
fn a_page_at_its_own_size_is_not_moved_and_its_loss_is_said() {
    let place = |margins, page| {
        on_the_sheet(
            A4,
            margins,
            page,
            Scaling::ActualSize,
            PagesPerSheet::One,
            0,
        )
        .expect("a place")
    };
    let full = place(uneven(), A4);
    assert_eq!((full.cell.origin, full.cell.extent), ((0.0, 0.0), A4));
    assert!(full.overhangs);
    assert!(!place(uneven(), (500.0, 700.0)).overhangs);
    assert!(place(HardMargins::default(), (842.0, 1191.0)).overhangs);
    // A4 as a producer states it, on A4 as a print system does.
    assert!(!place(HardMargins::default(), (595.276, 841.89)).overhangs);
}

/// A printer whose strips meet or pass each other leaves no rectangle: the page is on the sheet
/// and the loss is said. A strip that is no number is none.
#[test]
fn margins_that_leave_nothing_are_no_margins() {
    for (top, bottom, left, right) in [
        (500.0, 500.0, 0.0, 0.0),
        (0.0, 0.0, 400.0, 400.0),
        (0.0, 0.0, 595.0, 0.0),
        (f32::MAX, f32::MAX, f32::MAX, f32::MAX),
    ] {
        let margins = HardMargins::new(top, bottom, left, right);
        for per_sheet in COUNTS {
            for scaling in SCALINGS {
                for index in 0..per_sheet.count() {
                    let on = on_the_sheet(A4, margins, A4, scaling, per_sheet, index)
                        .expect("a place on the sheet");
                    assert!(
                        is_marked(&on, A4, HardMargins::default())
                            && on.media.iter().all(|edge| edge.is_finite()),
                        "{margins:?}: {on:?}"
                    );
                    if per_sheet == PagesPerSheet::One {
                        assert!(on.overhangs, "{margins:?}: {on:?}");
                    }
                }
            }
        }
    }
    for nonsense in [f32::NAN, f32::INFINITY, -20.0] {
        assert_eq!(
            HardMargins::new(nonsense, nonsense, nonsense, nonsense),
            HardMargins::default()
        );
    }
    let nothing = on_the_sheet(
        (0.0, 842.0),
        uneven(),
        A4,
        Scaling::ShrinkToFit,
        PagesPerSheet::One,
        0,
    );
    assert_eq!(nothing, None, "a sheet of no extent holds no page");
}
