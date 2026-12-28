//! Where a page lands on a sheet of paper: the scale modes, the pages per sheet, and the paper a
//! page asks for by its own size (RFC 0004 §6, ISO 32000-2 §12.2 Table 147's `/PrintScaling` and
//! `/PickTrayByPDFSize`).
//!
//! **One arrangement for every printer this tree drives.** The windows' dialogues
//! (`viewer_host::printing`, which re-exports these) and the windowless printer (`print-windows`)
//! place pages by the same arithmetic, so a page set at "fit" on two sheets per page lands at the
//! same point whichever program printed it (ADR 4869). It lives in this crate because both depend
//! on it and neither on the other.

/// RFC 0004 §6's scale modes: how large a page is drawn on the sheet it is placed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scaling {
    /// The page at its own size, whether or not it fits the paper. §12.2's `/PrintScaling` `None`.
    ///
    /// Several to a sheet, a page larger than its cell is made as small as the cell: at its own
    /// size it would lie over the pages beside it (ADR 10039).
    ActualSize,
    /// The page at its own size unless it is too large, and then just small enough.
    ///
    /// The default, and the field's: a page that already fits is not touched, so a document
    /// printed on the paper it was written for is unscaled and §12.5.6.22's matrix B stays the
    /// identity.
    #[default]
    ShrinkToFit,
    /// The page as large as fits, enlarging a small one.
    FitToPage,
}

/// How many pages go on one sheet — RFC 0004 §6's 1, 2 and 4.
///
/// **The grid is a convention and no clause states one.** §12.5.6.22 says only what happens to a
/// watermark "\[w]hen n -up printing is selected", leaving what n-up *is* to the processor; this
/// splits the sheet's longer axis for two and both axes for four, which keeps each cell's
/// proportions as near the sheet's as the count allows. Written down as a choice (ADR 1204).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PagesPerSheet {
    /// One page per sheet: the cell is the sheet.
    #[default]
    One,
    /// Two, side by side across the sheet's longer axis.
    Two,
    /// Four, two by two.
    Four,
}

impl PagesPerSheet {
    /// How many pages one sheet takes.
    #[must_use]
    pub const fn count(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
        }
    }

    /// How the sheet is divided, as (across, up) for a sheet of these proportions.
    pub(crate) fn grid(self, paper: (f32, f32)) -> (usize, usize) {
        match self {
            Self::One => (1, 1),
            Self::Two if paper.0 >= paper.1 => (2, 1),
            Self::Two => (1, 2),
            Self::Four => (2, 2),
        }
    }
}

/// Where one page of an n-up sheet goes, in points from the paper's lower-left corner.
///
/// What a host paints into: the raster of that page, scaled to `extent`, with its lower-left
/// corner at `origin`. The cells are filled left to right and top to bottom, which is the reading
/// order every print system in reach uses and which no clause states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// The page's lower-left corner on the paper, in points.
    pub origin: (f32, f32),
    /// How large the page is drawn there, in points.
    pub extent: (f32, f32),
}

/// Where the `index`th page of a sheet is painted, for the same job `viewer_host::printing::placed` described.
///
/// `None` for an index past what this many pages per sheet holds, and for a paper or a page with
/// no extent.
#[must_use]
pub fn cell(
    paper: (f32, f32),
    page: (f32, f32),
    scaling: Scaling,
    per_sheet: PagesPerSheet,
    index: usize,
) -> Option<Cell> {
    if index >= per_sheet.count() {
        return None;
    }
    let placement = placement(paper, page, scaling, per_sheet)?;
    let (across, _) = per_sheet.grid(paper);
    // `across` is 1 or 2 by construction — [`PagesPerSheet::grid`] returns no other value — so
    // neither of these can divide by zero; `checked_*` says so rather than a comment alone.
    let column = index.checked_rem(across)?;
    let row = index.checked_div(across)?.checked_add(1)?;
    Some(Cell {
        origin: (
            as_f32(column) * placement.cell.0 + placement.inset.0,
            // Filled top to bottom, and the paper's origin is its lower-left corner, so row 0 is
            // the topmost one and its cell's own lower edge is one cell below the paper's top.
            paper.1 - as_f32(row) * placement.cell.1 + placement.inset.1,
        ),
        extent: placement.extent,
    })
}

/// One sheet's arrangement, with the cell's position on the paper left out.
///
/// The three facts every cell of a grid shares: how large a cell is, how far inside it the page
/// sits, and what the page was scaled by to fit. The cell's own corner is the only thing that
/// differs between them, which is why `viewer_host::printing::placed` needs none of it and [`cell`] adds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// A cell's size in points.
    pub cell: (f32, f32),
    /// The page's lower-left corner within its cell, in points.
    pub inset: (f32, f32),
    /// How large the page is drawn, in points.
    pub extent: (f32, f32),
    /// §12.5.6.22's B, as much of it as a placement without rotation has.
    pub page_scale: f32,
}

impl Placement {
    /// The page's cell as §12.5.6.22's target media, in the page's own default user space.
    ///
    /// The clause's n-up sentence positions a fixed print watermark "as if the dimensions of the
    /// printed page were limited to a single portion of the page", so the media is the cell and
    /// not the paper. Stated in the page's space, with the page's origin at (0, 0): the cell's
    /// corner is as far from the page's origin as the page sits from the cell's, divided by what
    /// the page is scaled by, which carries the translation term of the clause's matrix B in the
    /// value. Which cell of the sheet it is does not enter — every cell of a grid places its page
    /// the same way inside itself. `viewer_core::Sheet::media` is this rectangle (ADR 4902).
    #[must_use]
    pub fn media_in_page_space(&self) -> [f32; 4] {
        let back = |value: f32| value / self.page_scale;
        let (left, bottom) = (-back(self.inset.0), -back(self.inset.1));
        [
            left,
            bottom,
            left + back(self.cell.0),
            bottom + back(self.cell.1),
        ]
    }
}

/// The arrangement of one sheet, or `None` where nothing usable was said.
///
/// A paper or a page with no extent is a print system that answered nothing rather than a job
/// with a placement of zero, so the caller falls back to the page at its own size.
#[must_use]
pub fn placement(
    paper: (f32, f32),
    page: (f32, f32),
    scaling: Scaling,
    per_sheet: PagesPerSheet,
) -> Option<Placement> {
    let usable = |value: f32| value.is_finite() && value > 0.0;
    if !usable(paper.0) || !usable(paper.1) || !usable(page.0) || !usable(page.1) {
        return None;
    }
    let (across, up) = per_sheet.grid(paper);
    let cell = (paper.0 / as_f32(across), paper.1 / as_f32(up));
    let fit = (cell.0 / page.0).min(cell.1 / page.1);
    let page_scale = match scaling {
        Scaling::ActualSize if per_sheet == PagesPerSheet::One => 1.0,
        Scaling::ActualSize | Scaling::ShrinkToFit => fit.min(1.0),
        Scaling::FitToPage => fit,
    };
    if !usable(page_scale) {
        return None;
    }
    let extent = (page.0 * page_scale, page.1 * page_scale);
    // Centred in the cell, which is what every print system in reach does and what no clause
    // states. A page larger than its cell insets negatively, which is the page hanging over the
    // edge — the honest arithmetic for `ActualSize` on paper too small for the page.
    Some(Placement {
        cell,
        inset: ((cell.0 - extent.0) / 2.0, (cell.1 - extent.1) / 2.0),
        extent,
        page_scale,
    })
}

/// A small count as a coordinate. Exact: a grid is never more than a handful of cells.
#[expect(
    clippy::cast_precision_loss,
    reason = "a grid's dimension is 1 or 2, and every integer below 2^24 is exact in an f32"
)]
pub(crate) fn as_f32(value: usize) -> f32 {
    value as f32
}

/// The paper one page is printed on where the dialogue's `viewer_host::printing::TRAY_BY_PAGE_SIZE` box is checked.
///
/// §12.2, Table 147's `/PickTrayByPDFSize` is "whether the PDF page size shall be used to select
/// the input paper tray". **A print system chooses a tray by the size of the paper a sheet asks
/// for**, so the sheet asks for the page's own size: a page `width` by `height` default user space
/// units — `viewer_core::Query::PrintSize`, `/Rotate` already applied — goes onto paper of its
/// shorter side by its longer, turned to landscape where the page is wider than it is tall. Both
/// toolkits name a paper by its portrait size and an orientation, which is why the answer has that
/// shape; the tray holding that paper is then the print system's to find, and the clause's last
/// sentence is what it says where it cannot: "This setting has no effect on operating systems that
/// do not provide the ability to pick the input tray by size."
///
/// The page lands on its own paper at its own size, so §12.5.6.22's matrix B is the identity —
/// the clause's "usual case where the PDF page size equals the media size" — whatever scaling the
/// dialogue offered.
#[must_use]
pub fn paper_for_page(width: f32, height: f32) -> PagePaper {
    PagePaper {
        short: width.min(height),
        long: width.max(height),
        landscape: width > height,
    }
}

/// One page's own paper, as [`paper_for_page`] chooses it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PagePaper {
    /// The paper's shorter side, in points.
    pub short: f32,
    /// Its longer side, in points.
    pub long: f32,
    /// Whether the page is wider than it is tall, so that the paper is turned.
    pub landscape: bool,
}

impl PagePaper {
    /// The sheet as §12.5.6.22 measures it: the media rectangle as the page sees it, landscape
    /// already turned, the page at its own corner and size.
    #[must_use]
    pub fn as_placed(self) -> (f32, f32) {
        if self.landscape {
            (self.long, self.short)
        } else {
            (self.short, self.long)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PagesPerSheet, Scaling, cell, placement};

    /// US Letter, in points.
    const LETTER: (f32, f32) = (612.0, 792.0);

    /// ADR 10039: at actual size, two Letter pages on a Letter sheet each stay in their own half,
    /// which is 612 by 396 points, so neither covers the other. One to a sheet, and a page small
    /// enough for its cell, are at their own size.
    #[test]
    fn pages_that_share_a_sheet_at_actual_size_do_not_lie_over_each_other() {
        let at = |index| {
            cell(
                LETTER,
                LETTER,
                Scaling::ActualSize,
                PagesPerSheet::Two,
                index,
            )
            .expect("both pages are placed")
        };
        let (upper, lower) = (at(0), at(1));
        assert!(
            upper.origin.1 >= lower.origin.1 + lower.extent.1 - 0.01,
            "{upper:?} {lower:?}"
        );
        let scale = |page, per_sheet| {
            placement(LETTER, page, Scaling::ActualSize, per_sheet)
                .expect("the page is placed")
                .page_scale
        };
        assert!((scale(LETTER, PagesPerSheet::Two) - 0.5).abs() < 1e-6);
        assert!((scale((200.0, 200.0), PagesPerSheet::Two) - 1.0).abs() < 1e-6);
        assert!((scale((1224.0, 1584.0), PagesPerSheet::One) - 1.0).abs() < 1e-6);
    }
}
