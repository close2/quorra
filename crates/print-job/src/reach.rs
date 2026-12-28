//! What a printer can mark of a sheet, and where a page goes on account of it.
//!
//! **One rule for every window that prints** (ADRs 9605, 10711). Most printers cannot mark a strip
//! along each edge of the paper, so a page fitted to the whole sheet loses what lies in it. A page
//! that is *fitted* is therefore fitted inside the strips, and a page that is not and passes into
//! one is said to be cut. [`crate::sheet`] places a page on a rectangle; this module says which
//! rectangle.

use crate::sheet::{Cell, PagesPerSheet, Placement, Scaling, as_f32, placement};

/// How far, in points, a page may pass into a strip the printer cannot mark before it is said to be
/// cut: half a point, a sixth of a millimetre.
///
/// A choice. Print systems name a sheet in whole points (A4 is 595 by 842 to them) and a page
/// states its own to finer than that (595.276 by 841.89), so a page on exactly its own paper passes
/// an edge by less than this, and no mark a reader could miss lies there.
const ROUNDED: f32 = 0.5;

/// The strips along a sheet's edges its printer cannot mark, in points: none for a file, a few
/// millimetres for most printers.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HardMargins {
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
}

/// How a sheet lies against the paper its printer's margins are stated for, which is the paper
/// upright, as it is fed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Turn {
    /// The sheet is the paper as it is fed.
    #[default]
    Upright,
    /// Landscape: the sheet's top edge is the paper's left one.
    Landscape,
    /// Portrait, the other way up.
    UpsideDown,
    /// Landscape turned the other way: the sheet's top edge is the paper's right one.
    ReverseLandscape,
    /// Landscape, where the print system does not say which way it turns the paper: a strip is as
    /// wide as the wider of the two that can come to lie there.
    LandscapeEitherWay,
}

impl HardMargins {
    /// These strips, in points. One that is not a positive number is none: a print system that
    /// answers nonsense for an edge has not said that the printer cannot mark it.
    #[must_use]
    pub fn new(top: f32, bottom: f32, left: f32, right: f32) -> Self {
        let stated = |strip: f32| {
            if strip.is_finite() && strip > 0.0 {
                strip
            } else {
                0.0
            }
        };
        Self {
            top: stated(top),
            bottom: stated(bottom),
            left: stated(left),
            right: stated(right),
        }
    }

    /// The strips as they lie on a sheet turned by `turn`, these being the upright paper's.
    #[must_use]
    pub fn turned(self, turn: Turn) -> Self {
        let Self {
            top,
            bottom,
            left,
            right,
        } = self;
        match turn {
            Turn::Upright => self,
            Turn::Landscape => Self {
                top: left,
                bottom: right,
                left: bottom,
                right: top,
            },
            Turn::UpsideDown => Self {
                top: bottom,
                bottom: top,
                left: right,
                right: left,
            },
            Turn::ReverseLandscape => Self {
                top: right,
                bottom: left,
                left: top,
                right: bottom,
            },
            Turn::LandscapeEitherWay => {
                let (across, along) = (left.max(right), top.max(bottom));
                Self {
                    top: across,
                    bottom: across,
                    left: along,
                    right: along,
                }
            }
        }
    }
}

/// Where one page goes on a sheet, and whether the printer can mark all of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnTheSheet {
    /// Where the page is painted, from the sheet's lower-left corner.
    pub cell: Cell,
    /// ISO 32000-2 §12.5.6.22's target media, in the page's own default user space: this page's
    /// portion of the whole sheet, hard margins included.
    pub media: [f32; 4],
    /// What the page is scaled by: as much of the clause's matrix B as a placement without
    /// rotation has.
    pub page_scale: f32,
    /// Whether the page passes into a strip the printer cannot mark, or off the paper, so that its
    /// edges are cut. The window says it ([`cut_at_the_edges`]).
    pub overhangs: bool,
}

/// Where the `index`th page of a sheet goes, on a printer that cannot mark `margins`.
///
/// * A page that is fitted, which every page sharing its sheet is, is fitted to the rectangle
///   inside the margins, and pages sharing a sheet share that rectangle.
/// * A page alone on its sheet at its own size stays centred on the sheet: a person who asked for
///   no scaling asked for no shift either, and a printer's margins are rarely alike on two sides.
/// * Margins that leave no rectangle are no margins: the page is placed on the whole sheet, and
///   that it is cut is said.
///
/// **The media stays the whole sheet's**, because ISO 32000-2 §12.5.6.22's Table 194 takes a
/// watermark's place as a percentage of the target media, and a strip a printer cannot mark is
/// still paper. `None` where [`crate::sheet::cell`] answers none.
#[must_use]
pub fn on_the_sheet(
    paper: (f32, f32),
    margins: HardMargins,
    page: (f32, f32),
    scaling: Scaling,
    per_sheet: PagesPerSheet,
    index: usize,
) -> Option<OnTheSheet> {
    // Several to a sheet, a page at its own size is no larger than its portion (ADR 10039).
    let (alone, scaling) = match (per_sheet, scaling) {
        (PagesPerSheet::One, Scaling::ActualSize) => (true, scaling),
        (_, Scaling::ActualSize) => (false, Scaling::ShrinkToFit),
        _ => (false, scaling),
    };
    // The grid is the sheet's own, so that a sheet's portions and the marked rectangle's are the
    // same ones where the strips make the longer side of the one the shorter side of the other.
    let portion = Portion::of(paper, per_sheet, index)?;
    let on_the_whole_sheet = (paper, (0.0, 0.0));
    let on_what_is_marked = (
        (
            paper.0 - margins.left - margins.right,
            paper.1 - margins.top - margins.bottom,
        ),
        (margins.left, margins.bottom),
    );
    let place = |(extent, corner): ((f32, f32), (f32, f32))| {
        let (size, at) = portion.in_a_rectangle(extent);
        let placed = placement(size, page, scaling, PagesPerSheet::One)?;
        Some((placed, (corner.0 + at.0, corner.1 + at.1)))
    };
    let (placed, corner) = if alone {
        place(on_the_whole_sheet)
    } else {
        place(on_what_is_marked).or_else(|| place(on_the_whole_sheet))
    }?;
    let origin = (corner.0 + placed.inset.0, corner.1 + placed.inset.1);
    let (width, height) = placed.extent;
    let (size, at) = portion.in_a_rectangle(paper);
    let on_its_portion = Placement {
        cell: size,
        inset: (origin.0 - at.0, origin.1 - at.1),
        ..placed
    };
    Some(OnTheSheet {
        cell: Cell {
            origin,
            extent: placed.extent,
        },
        media: on_its_portion.media_in_page_space(),
        page_scale: placed.page_scale,
        overhangs: origin.0 < margins.left - ROUNDED
            || origin.1 < margins.bottom - ROUNDED
            || paper.0 - origin.0 - width < margins.right - ROUNDED
            || paper.1 - origin.1 - height < margins.top - ROUNDED,
    })
}

/// Which portion of a sheet a page has: its column and its row, of a grid of `across` by `up`.
#[derive(Debug, Clone, Copy)]
struct Portion {
    across: f32,
    up: f32,
    column: f32,
    /// Counted from the top, in the order [`crate::sheet::cell`] fills a sheet.
    row: f32,
}

impl Portion {
    /// The `index`th page's, or `None` past the last.
    fn of(paper: (f32, f32), per_sheet: PagesPerSheet, index: usize) -> Option<Self> {
        if index >= per_sheet.count() {
            return None;
        }
        let (across, up) = per_sheet.grid(paper);
        Some(Self {
            across: as_f32(across),
            up: as_f32(up),
            column: as_f32(index.checked_rem(across)?),
            row: as_f32(index.checked_div(across)?),
        })
    }

    /// This portion of a rectangle of `extent`: its size, and its lower-left corner from the
    /// rectangle's.
    fn in_a_rectangle(self, extent: (f32, f32)) -> ((f32, f32), (f32, f32)) {
        let size = (extent.0 / self.across, extent.1 / self.up);
        (
            size,
            (size.0 * self.column, size.1 * (self.up - 1.0 - self.row)),
        )
    }
}

/// What a window says of page `page`, zero-based, whose [`OnTheSheet::overhangs`] is set.
#[must_use]
pub fn cut_at_the_edges(page: usize) -> String {
    format!(
        "page {} is larger at the scaling chosen than the part of the sheet the printer can mark, \
         and is printed centred with its edges cut",
        page.saturating_add(1)
    )
}

#[cfg(test)]
mod tests;
