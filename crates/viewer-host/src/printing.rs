//! What a print dialogue opens with, and at what resolution the pages are drawn.
//!
//! **Two things every window with a printer needs and no toolkit supplies.** The first is §12.2's
//! half of Table 147: eight of that table's entries are about printing, and the clause makes every
//! one of them a statement about a dialogue rather than about a page. The second is the resolution
//! — a number RFC 0004 fixes with a budget, and one no clause states at all.
//!
//! It is here rather than in [`viewer_core`] for this crate's standing reason: a print dialogue is
//! chrome, `GtkPrintOperation` against `QPrinter` against an IPP attribute is what a print system
//! is, and which sentence each of them is obeying is not. And it is here rather than in a host
//! because the third copy is where two windows stop agreeing.
//!
//! # What §12.2 asks of a dialogue, in its own words
//!
//! §12.2 introduces the dictionary as one "controlling the way the document shall be presented on
//! the screen or in print", and Table 147 states its eight print entries as *defaults a dialogue
//! opens with* rather than as instructions. [`Defaults`] is those eight gathered, and nothing here
//! decides anything with them: a host hands them to its print system, a person changes what they
//! like, and what comes back is the job. That is the clause's own arrangement — each of the five
//! that are about a dialogue names the value it opens at — and the one entry that goes further
//! says so, which is [`Defaults::scaling_enforced`].
//!
//! ADR 1180.

mod losses;
pub mod on_paper;
mod sheet_drawing;
mod standing;

pub use losses::{
    Held, NOT_COUNTED_YET, PRINT_LOSSES, PRINT_LOSSES_TITLE, PrintLosses, STOPPED_UNCOUNTED,
    counted, hold, hold_counted, print_losses,
};
pub use print_job::job::Loss;
pub use print_job::reach::{HardMargins, OnTheSheet, Turn, cut_at_the_edges, on_the_sheet};
pub use print_job::sheet::{
    Cell, PagePaper, PagesPerSheet, Placement, Scaling, cell, paper_for_page, placement,
};
pub use sheet_drawing::{Drawn, POLL, PrintedSheet, PrintingPage, SheetDrawing};
pub use standing::{AsItStands, as_it_stands};

use pdf_model::page::Boundary;
use pdf_model::viewer_preferences::{Duplex, PrintScaling, ViewerPreferences};
use viewer_core::{Fidelity, Sheet};

/// What a window says of a change a print job holds until it ends: a tab chosen or closed, a
/// file arriving, a press — anything that would move the document in front, which is the one the
/// job prints (ADRs 4351, 4363).
pub const HELD: &str = "the document is printing; this waits until the print job ends";

/// Dots per inch a printed page is drawn at where the print system reports none.
///
/// **A documented choice and not a reading**: no clause in ISO 32000-2 states a resolution for a
/// printed page, because the standard describes marks and not devices. 300 is the field's
/// rasterise-for-print floor and RFC 0004 §3 is where it was chosen, against the alternatives that
/// exist: a screen-grade 150 loses the difference a printer can show, and a device-native 1200
/// quadruples the pixels of every page for a difference contone raster of text does not carry.
pub const DEFAULT_DPI: f32 = 300.0;

/// The narrowest resolution a printed page is drawn at.
///
/// Below this a printed page is visibly a screen picture, which is the one thing Route B may not
/// cost — RFC 0004 §3.
pub const MIN_DPI: f32 = 150.0;

/// The widest.
///
/// **A stated, revisable budget rather than a limit of the arithmetic.** Doubling this doubles
/// each axis and quadruples the pixels of every page in the job, and at 600 an A4 page is already
/// 4960 × 7016. RFC 0004 §3 is where it was chosen and where raising it would be argued.
pub const MAX_DPI: f32 = 600.0;

/// How many points there are to an inch — §8.3.2.3's default user space unit.
///
/// > 1/72 inch
///
/// which is what makes a resolution in dots per inch and a scale in pixels per unit the same
/// number divided by this one.
const POINTS_PER_INCH: f32 = 72.0;

/// The scale one page is drawn at, from whatever the print system said its resolution is.
///
/// `None` is a print system that reported nothing, under which [`DEFAULT_DPI`] stands. Anything
/// outside [`MIN_DPI`]..=[`MAX_DPI`] is clamped to it rather than refused: a printer that reports
/// 1200 is a printer, and a job it would take four times as long to draw is still the job the
/// person asked for at the resolution this program has a budget for.
///
/// A resolution that is not a finite positive number is [`DEFAULT_DPI`], because a print system
/// that answered `NaN` has said nothing rather than something strange.
#[must_use]
pub fn scale(dpi: Option<f32>) -> f32 {
    let dpi = dpi.filter(|dpi| dpi.is_finite() && *dpi > 0.0);
    dpi.unwrap_or(DEFAULT_DPI).clamp(MIN_DPI, MAX_DPI) / POINTS_PER_INCH
}

/// The sheet a page is placed on, for a page printed at its own size at the sheet's corner.
///
/// §12.5.6.22 measures Table 194's percentages from "the origin of the media (e.g., printed
/// page)", and [`Sheet::media`] is that rectangle in default user space. `width` and `height` are
/// the paper's dimensions in points, which is what every print system in reach reports: GTK's
/// `PaperSize` and Qt's `QPageSize` both answer in points, and IPP's media dimensions are
/// hundredths of a millimetre a caller converts.
///
/// **The page's own corner is the origin here**, which is the case §12.5.6.22 calls "the usual
/// case where the PDF page size equals the media size" read one step out: this program places a
/// page on the sheet unscaled and unrotated, so the matrix the clause asks to be cancelled is the
/// identity but for that translation. A host that scales a page onto the sheet — shrink-to-fit,
/// n-up — states the rest of that sentence through [`placed`] instead.
#[must_use]
pub fn sheet(width: f32, height: f32, dpi: Option<f32>) -> Sheet {
    Sheet {
        media: Some([0.0, 0.0, width.max(0.0), height.max(0.0)]),
        scale: scale(dpi),
        page_scale: 1.0,
    }
}

/// The scale a printed page is drawn at once §7.6.4.2's Table 22 bit 12 has been asked.
///
/// **This is the implementation-dependent algorithm the cell hands to a processor**, written
/// down rather than left unchosen (ADR 1203). Table 22:
///
/// > When this bit is clear (and bit 3 is set), printing shall be limited to a low- level
/// > representation of the appearance, possibly of degraded quality.
///
/// What leaves this program is a raster of the page, so the resolution is the thing that decides
/// whether "a faithful digital copy of the PDF content could be generated" from it — and
/// [`MIN_DPI`] is the low-level representation because it is this module's own floor: the
/// narrowest resolution a printed page is drawn at at all, below which RFC 0004 §3 says a
/// printed page is visibly a screen picture. Choosing the floor rather than a number invented
/// for the occasion is what keeps the degradation a *statement* rather than a second budget.
///
/// The second half of the algorithm is [`destination_refused`], because a job written to a file
/// is a document whatever its resolution.
#[must_use]
pub fn scale_at(fidelity: Fidelity, dpi: Option<f32>) -> f32 {
    match fidelity {
        Fidelity::Faithful => scale(dpi),
        Fidelity::Degraded => MIN_DPI / POINTS_PER_INCH,
    }
}

/// What a print job says of a page the viewer answered no print page for
/// ([`viewer_core::Query::PrintPage`]): an index the document has not got, a page asked outside a
/// granted job, or one whose marks will not fit a raster at the job's resolution. The core leaves
/// the refusal to the host ("silent in this crate and loud in the host"), so every host says this
/// one sentence, the job's last word naming the page as the status line did (review 2473-W08,
/// ADR 8635).
#[must_use]
pub fn not_to_print(page: usize) -> String {
    format!(
        "page {} did not print: the document has no such page to print, or its marks need more \
         memory than this print job may have",
        page.saturating_add(1)
    )
}

/// Why a destination that writes a document may not be offered, where it may not.
///
/// `None` is a job Table 22 bit 12 left alone, which is every job where the document withholds
/// nothing or this reader said not to obey it.
///
/// **The destination is the half of bit 12 the resolution cannot answer.** A print-to-file
/// destination produces exactly what the cell's own words describe — "a representation from which
/// a faithful digital copy of the PDF content could be generated" — at any resolution at all, so
/// degrading the pixels and then writing them into a document would obey the bit in one direction
/// and not the other. A host that has such a destination refuses it by name and says why; one
/// that has none has nothing to do here, which is how the windows stay level (ADR 1203).
#[must_use]
pub fn destination_refused(fidelity: Fidelity) -> Option<&'static str> {
    match fidelity {
        Fidelity::Faithful => None,
        Fidelity::Degraded => Some(
            "this document does not permit printing to a file (§7.6.4.2, Table 22 bit 12);              printing to a printer goes ahead at the lowest resolution this program draws at",
        ),
    }
}

/// The sheet a job of these pages on this paper is going onto — §12.5.6.22's media and its B.
///
/// **The media is the *cell* and not the paper**, which is the clause's own instruction for
/// n-up: the annotations "shall be positioned as if the dimensions of the printed page were
/// limited to a single portion of the page". For one page per sheet the cell is the paper and
/// this is [`sheet`] with a scale mode applied.
///
/// The rectangle is stated in the *page's* own default user space, so the page's origin is at
/// (0, 0) and the cell's corners fall wherever the placement put them — which is how the
/// translation term of the clause's B sentence is carried by the value rather than computed from
/// it. [`Sheet::page_scale`] is what is left of B, and [`Cell`] is the same placement said the
/// other way round, for a host that has to paint it.
///
/// `scale` is pixels per default user space unit at the printer's resolution, from [`scale`] or
/// [`scale_at`]; the raster is multiplied by the page's own scale so that a page drawn at half
/// size costs a quarter of the pixels and still lands on the paper at the printer's resolution.
///
/// A paper or a page with no extent gives the page back at its own size against the paper, which
/// is [`sheet`]'s answer: there is no placement to compute and nothing a print system said that
/// this could honour.
#[must_use]
pub fn placed(
    paper: (f32, f32),
    page: (f32, f32),
    scaling: Scaling,
    per_sheet: PagesPerSheet,
    scale: f32,
) -> Sheet {
    let Some(placement) = placement(paper, page, scaling, per_sheet) else {
        return Sheet {
            media: Some([0.0, 0.0, paper.0.max(0.0), paper.1.max(0.0)]),
            scale,
            page_scale: 1.0,
        };
    };
    // The cell in the page's own space, which is §12.5.6.22's media for every cell of the grid.
    Sheet {
        media: Some(placement.media_in_page_space()),
        scale: scale * placement.page_scale,
        page_scale: placement.page_scale,
    }
}

/// The sheet a page placed by [`on_the_sheet`] is drawn against, at `scale` pixels per default
/// user space unit, with the raster multiplied by the page's own scale as [`placed`]'s is.
#[must_use]
pub fn sheet_of(on: &OnTheSheet, scale: f32) -> Sheet {
    Sheet {
        media: Some(on.media),
        scale: scale * on.page_scale,
        page_scale: on.page_scale,
    }
}

/// The job of a window that is showing what would print without having a printer.
///
/// Table 193's other branch, stated rather than guessed: "\[i]f the dimensions of the target media
/// are not known at the time of drawing, drawing shall be done relative to the dimensions
/// specified by the page's MediaBox entry". A sheet size invented here would put a fixed print
/// watermark somewhere no printer chose.
#[must_use]
#[expect(
    clippy::doc_markdown,
    reason = "verbatim quotation: Table 193 spells MediaBox without backticks"
)]
pub fn unknown_sheet(dpi: Option<f32>) -> Sheet {
    Sheet {
        media: None,
        scale: scale(dpi),
        page_scale: 1.0,
    }
}

/// §12.2's Table 147, as a print dialogue's opening state.
///
/// Every field is what the *document* asked for, and a person changes any of them. What this type
/// is for is that all four windows open their dialogue on the same eight answers, read once from
/// the same clause, rather than each reading Table 147 for itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Defaults {
    /// `/PrintScaling`: whether the dialogue opens on the processor's own scaling or on none.
    ///
    /// §12.2, Table 147:
    ///
    /// > The page scaling option that shall be selected when a print dialogue is displayed for
    /// > this document.
    ///
    /// [`PrintScaling::AppDefault`] leaves the choice to the host, which is the entry's own
    /// meaning — "the interactive PDF processor's default print scaling".
    pub scaling: PrintScaling,
    /// Table 148's `/Enforce`: whether `/PrintScaling` may be changed at all.
    ///
    /// The one entry of Table 147 that is more than a default, and `pdf_model` has already applied
    /// its condition — it holds only where `/PrintScaling` states a valid value other than
    /// `AppDefault`, which is Table 148's own wording.
    ///
    /// **A document telling a reader what they may not change is a restriction, and
    /// `CLAUDE.md` makes those the reader's**: whether it is obeyed is the reader's level for
    /// `pdf_model::restriction::Operation::OverridePreference`, answered once by `viewer_core` as
    /// `Event::Printing`'s `scaling_held` (ADR 2840), and [`Self::held_note`] is what a host says
    /// where it holds.
    pub scaling_enforced: bool,
    /// `/Duplex`: the paper handling option the dialogue opens with.
    ///
    /// `None` is Table 147's own "implementation dependent", which is a different answer from a
    /// stated default and leaves the choice to the print system.
    pub duplex: Option<Duplex>,
    /// `/PickTrayByPDFSize`: whether the input tray is chosen from the page size.
    ///
    /// `None` is "implementation dependent" again.
    pub pick_tray_by_page_size: Option<bool>,
    /// `/PrintPageRange`: pairs of first and last page, **one-based as the clause writes them**.
    ///
    /// Kept one-based because §12.2, Table 147's own NOTE says so:
    ///
    /// > Although PrintPageRange uses 1-based page numbering, other features of PDF use
    /// > zero-based page numbering.
    ///
    /// A converted value would be indistinguishable from the other kind at the point of use.
    /// Empty where the document states none. A pair whose last page comes before its first names
    /// no page and is left out; [`Self::within`] holds the rest to the pages the document has.
    pub page_range: Vec<(i64, i64)>,
    /// `/NumCopies`: how many copies the dialogue opens with, where the document says.
    ///
    /// `None` is "implementation dependent", and it is also the answer for a count below one,
    /// which names no copy to print. A count of one or more is the document's, unclamped: Table 147
    /// names no limit, and what a count cannot be carried as is each host's to say where it has its
    /// person — a dialogue shows the count before anything is sent, and the winit panel says a count
    /// past RFC 8011's `copies` on its card (ADR 9441).
    pub copies: Option<i64>,
    /// `/PrintArea`, **deprecated in PDF 2.0**: the boundary a printed page is rendered to.
    ///
    /// Carried rather than applied, and the deprecation is why: the entry is in the table, a
    /// twenty-year-old document may state it, and what a host does with a deprecated preference is
    /// a host's decision to take with it in hand rather than one this crate takes by dropping it.
    pub area: Boundary,
    /// `/PrintClip`, **deprecated in PDF 2.0**: the boundary printed contents are clipped to.
    pub clip: Boundary,
}

impl Defaults {
    /// Table 147's print half, read off the preferences `viewer_core::Query::Preferences` answered.
    ///
    /// A document with no `/ViewerPreferences` dictionary answers with
    /// [`ViewerPreferences::default`], which is Table 147's own defaults — so this needs no branch
    /// for a document that states nothing, and a host needs none either.
    #[must_use]
    pub fn of(preferences: &ViewerPreferences) -> Self {
        Self {
            scaling: preferences.print_scaling,
            scaling_enforced: preferences.enforce_print_scaling,
            duplex: preferences.duplex,
            pick_tray_by_page_size: preferences.pick_tray_by_pdf_size,
            page_range: preferences
                .print_page_range
                .iter()
                .copied()
                .filter(|&(first, last)| first <= last)
                .collect(),
            copies: preferences.num_copies.filter(|&copies| copies >= 1),
            area: preferences.print_area,
            clip: preferences.print_clip,
        }
    }

    /// These defaults with `/PrintPageRange` held to a document of `pages` pages.
    ///
    /// §12.2, Table 147 states that "\[t]he first page of the PDF file shall be denoted by 1", so a
    /// range runs from 1 to the page count: a pair that begins past the last page names none of
    /// them and is left out, and a pair that ends past it ends at it. Both hosts open their
    /// dialogue on what this leaves.
    #[must_use]
    pub fn within(mut self, pages: usize) -> Self {
        let last_page = i64::try_from(pages).unwrap_or(i64::MAX);
        self.page_range = self
            .page_range
            .into_iter()
            .filter(|&(first, _)| first <= last_page)
            .map(|(first, last)| (first, last.min(last_page)))
            .collect();
        self
    }

    /// Whether this page — **one-based**, as `/PrintPageRange` counts — is in the document's range.
    ///
    /// `true` for every page where the document states no range, which is Table 147's own answer:
    /// the entry is optional and its absence is not a range of nothing.
    #[must_use]
    pub fn in_page_range(&self, page: i64) -> bool {
        self.page_range.is_empty()
            || self
                .page_range
                .iter()
                .any(|&(first, last)| page >= first && page <= last)
    }

    /// What a host says where the reader's level holds the print scaling to the document's.
    ///
    /// `held` is `Event::Printing`'s `scaling_held`, the reader's level for
    /// `pdf_model::restriction::Operation::OverridePreference` answered by `viewer_core` (ADR
    /// 2840). `None` where it does not hold, because at `warn` the core's `Event::Warned` has said
    /// what the document asked and at `off` nothing is owed. It is said before the dialogue opens,
    /// and the dialogue then locks its scaling control to [`Self::held_scaling`] (ADR 2908).
    #[must_use]
    pub fn held_note(&self, held: bool) -> Option<&'static str> {
        (held && self.scaling_enforced).then_some(
            "this document enforces its print scaling (ISO 32000-2 §12.2, Table 147's /Enforce) \
             and your level obeys it: the dialogue opens on the scaling it states, and the print \
             keeps it, but that a page too large for its part of a sheet shared by several is \
             printed smaller",
        )
    }

    /// The scaling a print dialogue must keep, where the reader's level holds it.
    ///
    /// `held` is `Event::Printing`'s `scaling_held` (ADR 2840). `Some` only where it is true and
    /// the document's `/Enforce` names `/PrintScaling`, and then it is the document's own
    /// `/PrintScaling`: §12.2, Table 147's `/Enforce` names preferences "that shall not be
    /// overridden by subsequent selections in the application user interface". Table 148 admits
    /// the name only where that entry states a valid value other than `AppDefault`, so the one
    /// answer today is [`PrintScaling::NoScaling`]; it is read from the document rather than
    /// assumed, so that the hosts and the C caller keep what the file states. `None` leaves the
    /// scaling the reader's. Each window locks its own control to it (ADR 2908).
    #[must_use]
    pub fn held_scaling(&self, held: bool) -> Option<PrintScaling> {
        (held && self.scaling_enforced).then_some(self.scaling)
    }

    /// Whether the dialogue's [`TRAY_BY_PAGE_SIZE`] box opens checked.
    ///
    /// §12.2, Table 147's `/PickTrayByPDFSize`:
    ///
    /// > This setting influences only the preset values used to populate the print dialogue
    /// > presented by an interactive PDF processor. If PickTrayByPDFSize is true, the check box in
    /// > the print dialogue associated with input paper tray shall be checked.
    ///
    /// Checked where the document states `true`. Unchecked where it states `false`, and where it
    /// states nothing, whose "\[d]efault value: implementation dependent" is this program's
    /// choice: the paper a person picked in the dialogue stays the paper of every page unless the
    /// document asked otherwise (ADR 2919). Either way the box is the person's to change.
    #[must_use]
    pub fn tray_by_page_size(&self) -> bool {
        self.pick_tray_by_page_size == Some(true)
    }
}

/// The label of the print dialogue's box that §12.2's `/PickTrayByPDFSize` presets.
///
/// Table 147 names the box by what it does — "whether the PDF page size shall be used to select
/// the input paper tray" — and every window that prints shows these words, so that the three say
/// one thing (ADR 2919).
pub const TRAY_BY_PAGE_SIZE: &str = "Choose the paper source by each page's size";

/// What a print dialogue says beside its scaling where the scaling is actual size and several pages
/// share a sheet: one of them is then no larger than its part of the sheet ([`placement`], ADR 10039),
/// which is not what the setting's name says.
pub const ACTUAL_SIZE_SHARED: &str = "Several pages a sheet: a page larger than its part of the \
                                      sheet is printed smaller, at actual size too";

/// Which of the pages chosen a job prints, by the number each has in the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageSet {
    /// Every page chosen.
    #[default]
    All,
    /// Those with an odd number, the document's first page being number 1.
    Odd,
    /// Those with an even number.
    Even,
}

impl PageSet {
    /// Whether the page `index`, zero-based, is one of these.
    #[must_use]
    pub fn holds(self, index: usize) -> bool {
        match self {
            Self::All => true,
            // The document's first page is number 1 and index 0.
            Self::Odd => index.is_multiple_of(2),
            Self::Even => !index.is_multiple_of(2),
        }
    }
}

/// How a job's pages are laid out: what a print dialogue settles beside the pages themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrangement {
    /// Which of the pages chosen print.
    pub set: PageSet,
    /// How many pages this program draws on one page of the spool.
    pub per_sheet: PagesPerSheet,
    /// How many of the spool's pages the print system puts on one side of the paper, one after
    /// another. Zero is one.
    pub on_a_side: usize,
    /// Whether the paper is printed on both sides.
    pub two_sided: bool,
    /// Whether the last sheet prints first.
    pub last_first: bool,
}

impl Default for Arrangement {
    /// Every page, one to a side, on one side, from the first.
    fn default() -> Self {
        Self {
            set: PageSet::All,
            per_sheet: PagesPerSheet::One,
            on_a_side: 1,
            two_sided: false,
            last_first: false,
        }
    }
}

/// Where one page of a job goes: which page, and which cell of the spool's page it is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The page, zero-based, or nothing for a page of the spool that is left blank.
    pub page: Option<usize>,
    /// The cell, zero-based, as [`cell`] counts them: the first starts a new page of the spool.
    pub index: usize,
}

/// `pages`, zero-based and in the document's order, as the spool of a job laid out by
/// `arrangement` holds them, from its first page to its last (ADR 9864).
///
/// **The sheets turn, not the pages on them.** A reversed job is one for a printer that stacks its
/// sheets face up, and what it promises is a stack that reads forwards. A sheet is what
/// `two_sided` and `on_a_side` make it, so a reversed two-sided job of four pages is 3, 4, 1, 2;
/// two pages side by side read left to right in either order.
///
/// A sheet the document's end leaves short is filled with blank pages where another follows it,
/// which only a reversed job's does: without them the next sheet's first page would print on this
/// one's back.
#[must_use]
pub fn spooled(pages: &[usize], arrangement: Arrangement) -> Vec<Place> {
    let printed: Vec<usize> = pages
        .iter()
        .copied()
        .filter(|&page| arrangement.set.holds(page))
        .collect();
    let drawn: Vec<&[usize]> = printed.chunks(arrangement.per_sheet.count()).collect();
    let sides = if arrangement.two_sided { 2 } else { 1 };
    let a_sheet = arrangement.on_a_side.max(1).saturating_mul(sides);
    let mut sheets: Vec<&[&[usize]]> = drawn.chunks(a_sheet).collect();
    if arrangement.last_first {
        sheets.reverse();
    }
    let last = sheets.len().saturating_sub(1);
    let mut places = Vec::new();
    for (at, sheet) in sheets.into_iter().enumerate() {
        for cells in sheet {
            places.extend(cells.iter().enumerate().map(|(index, &page)| Place {
                page: Some(page),
                index,
            }));
        }
        if at < last {
            let blank = Place {
                page: None,
                index: 0,
            };
            places.extend(std::iter::repeat_n(
                blank,
                a_sheet.saturating_sub(sheet.len()),
            ));
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::{
        Arrangement, DEFAULT_DPI, Defaults, MAX_DPI, MIN_DPI, POINTS_PER_INCH, PageSet,
        PagesPerSheet, Scaling, TRAY_BY_PAGE_SIZE, cell, destination_refused, paper_for_page,
        placed, scale, scale_at, sheet, spooled, unknown_sheet,
    };
    use pdf_model::viewer_preferences::{Duplex, PrintScaling, ViewerPreferences};
    use viewer_core::Fidelity;

    /// The spool as a table reads it: each page's number, 0 for a blank one, with its cell.
    fn table(pages: &[usize], arrangement: Arrangement) -> Vec<(usize, usize)> {
        spooled(pages, arrangement)
            .into_iter()
            .map(|place| {
                (
                    place.page.map_or(0, |page| page.saturating_add(1)),
                    place.index,
                )
            })
            .collect()
    }

    /// The page numbers alone, for a job this program draws one page to a sheet of.
    fn numbers(pages: &[usize], arrangement: Arrangement) -> Vec<usize> {
        table(pages, arrangement)
            .into_iter()
            .map(|(number, _)| number)
            .collect()
    }

    /// A reversed job prints its last sheet first, and a sheet of two pages still reads left to
    /// right; the odd page out is alone on the document's last sheet, which is the first printed.
    #[test]
    fn a_reversed_job_turns_its_sheets_and_not_the_pages_on_them() {
        let order = |per_sheet, last_first| {
            table(
                &[0, 1, 4],
                Arrangement {
                    per_sheet,
                    last_first,
                    ..Arrangement::default()
                },
            )
        };
        assert_eq!(order(PagesPerSheet::One, false), [(1, 0), (2, 0), (5, 0)]);
        assert_eq!(order(PagesPerSheet::One, true), [(5, 0), (2, 0), (1, 0)]);
        assert_eq!(order(PagesPerSheet::Two, false), [(1, 0), (2, 1), (5, 0)]);
        assert_eq!(order(PagesPerSheet::Two, true), [(5, 0), (1, 0), (2, 1)]);
    }

    /// On both sides of the paper the leaf is what turns, its front before its back; a last leaf
    /// with one page has a blank back, or page 1 would print there. Forwards nothing follows that
    /// leaf, so nothing is added.
    #[test]
    fn a_reversed_job_on_both_sides_turns_its_leaves() {
        let both = |last_first| Arrangement {
            two_sided: true,
            last_first,
            ..Arrangement::default()
        };
        assert_eq!(numbers(&[0, 1, 2, 3], both(true)), [3, 4, 1, 2]);
        assert_eq!(numbers(&[0, 1, 2], both(true)), [3, 0, 1, 2]);
        assert_eq!(numbers(&[0, 1, 2], both(false)), [1, 2, 3]);
        // One leaf, whichever end it is counted from.
        assert_eq!(numbers(&[0], both(true)), [1]);
        // Five pages, two drawn to a side: the leaf of page 5 alone, then that of 1 to 4.
        let two_up = Arrangement {
            per_sheet: PagesPerSheet::Two,
            ..both(true)
        };
        assert_eq!(
            table(&[0, 1, 2, 3, 4], two_up),
            [(5, 0), (0, 0), (1, 0), (2, 1), (3, 0), (4, 1)]
        );
    }

    /// Odd and even are the page's number in the document, whatever was chosen and in whichever
    /// order the job prints; counted by the place in a reversed spool they would change over.
    #[test]
    fn odd_and_even_are_the_document_s_numbers_in_either_order() {
        let set = |set, last_first| Arrangement {
            set,
            last_first,
            ..Arrangement::default()
        };
        let four = [0, 1, 2, 3];
        assert_eq!(numbers(&four, set(PageSet::Odd, false)), [1, 3]);
        assert_eq!(numbers(&four, set(PageSet::Odd, true)), [3, 1]);
        assert_eq!(numbers(&four, set(PageSet::Even, true)), [4, 2]);
        // Pages 2 to 5, whose first place holds an even page.
        assert_eq!(numbers(&[1, 2, 3, 4], set(PageSet::Odd, false)), [3, 5]);
        // The odd pages of seven on both sides, last leaf first: 5 and 7, then 1 and 3.
        let leaves = Arrangement {
            two_sided: true,
            ..set(PageSet::Odd, true)
        };
        assert_eq!(numbers(&[0, 1, 2, 3, 4, 5, 6], leaves), [5, 7, 1, 3]);
        // Page 2 alone has no odd page in it.
        assert_eq!(numbers(&[1], set(PageSet::Odd, true)), [] as [usize; 0]);
    }

    /// Where the print system puts several of the spool's pages on a side, what turns is all the
    /// pages it will put on one sheet, and the short one keeps its empty cells.
    #[test]
    fn a_reversed_job_keeps_together_what_the_print_system_puts_on_a_side() {
        let four_up = |two_sided| Arrangement {
            on_a_side: 4,
            two_sided,
            last_first: true,
            ..Arrangement::default()
        };
        let six = [0, 1, 2, 3, 4, 5];
        assert_eq!(numbers(&six, four_up(false)), [5, 6, 0, 0, 1, 2, 3, 4]);
        // On both sides the six pages are one sheet, which nothing follows.
        assert_eq!(numbers(&six, four_up(true)), [1, 2, 3, 4, 5, 6]);
    }

    /// The clamp is RFC 0004 §3's budget, and both ends of it hold.
    #[test]
    fn a_reported_resolution_is_clamped_to_the_budget_and_an_unreported_one_is_the_default() {
        assert!((scale(None) - DEFAULT_DPI / POINTS_PER_INCH).abs() < f32::EPSILON);
        assert!((scale(Some(1200.0)) - MAX_DPI / POINTS_PER_INCH).abs() < f32::EPSILON);
        assert!((scale(Some(72.0)) - MIN_DPI / POINTS_PER_INCH).abs() < f32::EPSILON);
        // Inside the budget the printer's own number stands, which is the case the clamp exists
        // to leave alone — without this the two above would pass for a function that answered 300
        // whatever it was told.
        assert!((scale(Some(600.0)) - MAX_DPI / POINTS_PER_INCH).abs() < f32::EPSILON);
        assert!((scale(Some(400.0)) - 400.0 / POINTS_PER_INCH).abs() < f32::EPSILON);
        // A print system that answered with nothing usable has said nothing.
        assert!((scale(Some(f32::NAN)) - DEFAULT_DPI / POINTS_PER_INCH).abs() < f32::EPSILON);
        assert!((scale(Some(-100.0)) - DEFAULT_DPI / POINTS_PER_INCH).abs() < f32::EPSILON);
    }

    /// §12.5.6.22's media is the sheet's own rectangle, with its corner at the origin.
    #[test]
    fn a_sheet_is_the_papers_rectangle_in_default_user_space() {
        let a4 = sheet(595.0, 842.0, Some(300.0));
        assert_eq!(a4.media, Some([0.0, 0.0, 595.0, 842.0]));
        assert!((a4.scale - 300.0 / POINTS_PER_INCH).abs() < f32::EPSILON);
        // Table 193's other branch is an answer and not an absence, so it keeps the resolution.
        let unknown = unknown_sheet(Some(300.0));
        assert_eq!(unknown.media, None);
        assert!((unknown.scale - a4.scale).abs() < f32::EPSILON);
    }

    /// §7.6.4.2's Table 22 bit 12, as this module carries it out: a floor and a destination.
    ///
    /// **The pair is what makes it a reading rather than a clamp.** A degraded job that was only
    /// drawn smaller would still write a file a faithful copy could be generated from, which is
    /// the cell's own subject — "a representation from which a faithful digital copy of the PDF
    /// content could be generated" — so the destination is refused beside it (ADR 1203).
    #[test]
    fn a_withheld_bit_12_draws_at_the_floor_and_refuses_a_destination_that_writes_a_document() {
        // Faithful is the unchanged function, at every one of its three answers.
        for dpi in [None, Some(1200.0), Some(400.0)] {
            assert!((scale_at(Fidelity::Faithful, dpi) - scale(dpi)).abs() < f32::EPSILON);
        }
        // Degraded is the floor whatever the printer reported, including a printer that reported
        // *less* than the floor — which the clamp would already have raised.
        for dpi in [None, Some(1200.0), Some(400.0), Some(72.0)] {
            assert!(
                (scale_at(Fidelity::Degraded, dpi) - MIN_DPI / POINTS_PER_INCH).abs()
                    < f32::EPSILON,
                "{dpi:?}"
            );
        }
        assert_eq!(destination_refused(Fidelity::Faithful), None);
        let refusal = destination_refused(Fidelity::Degraded).expect("a sentence");
        assert!(
            refusal.contains("Table 22 bit 12"),
            "the refusal names the position it comes from: {refusal}"
        );
    }

    /// §12.5.6.22's two post-EXAMPLE bullets, as a placement a host can paint and a core can read.
    ///
    /// The n-up bullet fixes both halves: the annotations "shall be printed at the specified size
    /// and shall be positioned as if the dimensions of the printed page were limited to a single
    /// portion of the page". So the media is the *cell* and the factor is the page's, and the two
    /// have to agree — a cell a host painted into and a media the core measured percentages
    /// against that disagreed would put a watermark somewhere no printer chose.
    ///
    /// A4 in points, two up: the sheet's longer axis is halved, so each cell is 595 x 421 and a
    /// 595 x 842 page fits at exactly half size.
    #[test]
    fn an_n_up_sheet_places_each_page_in_its_own_cell_at_the_factor_the_core_cancels() {
        let paper = (595.0, 842.0);
        let page = (595.0, 842.0);
        let job = placed(
            paper,
            page,
            Scaling::ShrinkToFit,
            PagesPerSheet::Two,
            300.0 / POINTS_PER_INCH,
        );
        assert!(
            (job.page_scale - 0.5).abs() < f32::EPSILON,
            "half of each axis"
        );
        // The cell in the page's own space: 595 x 421 of paper at half size is 1190 x 842 of
        // page, and the page sits at its corner because it fills the cell in one axis and the
        // other is exactly its own height.
        let media = job.media.expect("a sheet somebody chose");
        assert!((media[2] - media[0] - 1190.0).abs() < 0.01, "{media:?}");
        assert!((media[3] - media[1] - 842.0).abs() < 0.01, "{media:?}");
        // The raster is the page's own scale times the printer's, so a page drawn at half size
        // costs a quarter of the pixels and still lands at the printer's resolution.
        assert!((job.scale - 150.0 / POINTS_PER_INCH).abs() < f32::EPSILON);

        // The two cells tile the paper's longer axis and neither overlaps the other.
        let first = cell(paper, page, Scaling::ShrinkToFit, PagesPerSheet::Two, 0).expect("a cell");
        let second =
            cell(paper, page, Scaling::ShrinkToFit, PagesPerSheet::Two, 1).expect("a cell");
        assert!((first.extent.0 - 297.5).abs() < 0.01, "{first:?}");
        assert!((first.extent.1 - 421.0).abs() < 0.01, "{first:?}");
        assert_eq!(first.extent, second.extent, "one size for every cell");
        assert!(
            (first.origin.1 - 421.0).abs() < 0.01,
            "the top row: {first:?}"
        );
        assert!(
            (second.origin.1 - 0.0).abs() < 0.01,
            "the bottom row: {second:?}"
        );
        assert!(
            cell(paper, page, Scaling::ShrinkToFit, PagesPerSheet::Two, 2).is_none(),
            "a third page on a sheet that holds two"
        );
    }

    /// One page per sheet at its own size is what [`sheet`] already built, and the three modes
    /// differ only where the page and the paper differ.
    #[test]
    fn a_single_page_placed_at_its_own_size_is_the_clauses_usual_case() {
        let paper = (595.0, 842.0);
        let unscaled = placed(
            paper,
            paper,
            Scaling::ShrinkToFit,
            PagesPerSheet::One,
            300.0 / POINTS_PER_INCH,
        );
        assert_eq!(unscaled.media, sheet(595.0, 842.0, Some(300.0)).media);
        assert!((unscaled.page_scale - 1.0).abs() < f32::EPSILON);

        // A page twice the paper: shrinking halves it, actual size leaves it alone and hanging
        // over the edge, and fitting is shrinking here because the page is the larger.
        let large = (1190.0, 1684.0);
        let modes = [
            (Scaling::ActualSize, 1.0),
            (Scaling::ShrinkToFit, 0.5),
            (Scaling::FitToPage, 0.5),
        ];
        for (mode, expected) in modes {
            let job = placed(paper, large, mode, PagesPerSheet::One, 1.0);
            assert!((job.page_scale - expected).abs() < f32::EPSILON, "{mode:?}");
        }
        // And a page half the paper: only fitting enlarges it, which is the difference between
        // the two modes that are otherwise the same.
        let small = (297.5, 421.0);
        for (mode, expected) in [(Scaling::ShrinkToFit, 1.0), (Scaling::FitToPage, 2.0)] {
            let job = placed(paper, small, mode, PagesPerSheet::One, 1.0);
            assert!((job.page_scale - expected).abs() < f32::EPSILON, "{mode:?}");
        }
        // Nothing usable said is the page at its own size against the paper, rather than a
        // placement of zero — a print system that answered nothing has not asked for anything.
        let nothing = placed(
            (0.0, 842.0),
            paper,
            Scaling::FitToPage,
            PagesPerSheet::Four,
            1.0,
        );
        assert!((nothing.page_scale - 1.0).abs() < f32::EPSILON);
        assert!(
            cell(
                (0.0, 842.0),
                paper,
                Scaling::FitToPage,
                PagesPerSheet::Four,
                0
            )
            .is_none()
        );
    }

    /// Table 147's `/NumCopies` and `/PrintPageRange` as a dialogue opens on them: a count below
    /// one is no count, a huge one is carried as stated, a reversed pair is left out, and the
    /// rest is held to the pages the document has — "\[t]he first page of the PDF file shall be
    /// denoted by 1", so no range names a page past the last.
    #[test]
    fn copies_and_ranges_open_a_dialogue_a_printer_can_follow() {
        let copies = |num_copies| {
            Defaults::of(&ViewerPreferences {
                num_copies,
                ..ViewerPreferences::default()
            })
            .copies
        };
        assert_eq!(copies(Some(0)), None);
        assert_eq!(copies(Some(-3)), None);
        assert_eq!(copies(Some(1)), Some(1));
        assert_eq!(copies(Some(2_147_483_647)), Some(2_147_483_647));

        let ten_pages = Defaults::of(&ViewerPreferences {
            print_page_range: vec![(5, 2), (1, 999), (11, 12)],
            ..ViewerPreferences::default()
        })
        .within(10);
        assert_eq!(ten_pages.page_range, vec![(1, 10)]);
    }

    /// Table 147's print half reaches a dialogue entry by entry, and its absence is its defaults.
    #[test]
    fn table_147s_print_entries_are_what_a_dialogue_opens_with() {
        let silent = Defaults::of(&ViewerPreferences::default());
        assert_eq!(silent.scaling, PrintScaling::AppDefault);
        assert!(!silent.scaling_enforced);
        assert_eq!(
            silent.duplex, None,
            "Table 147's own implementation dependent"
        );
        assert_eq!(silent.pick_tray_by_page_size, None);
        assert_eq!(silent.page_range, [] as [(i64, i64); 0]);
        assert_eq!(silent.copies, None);
        // A document stating no range has not stated a range of nothing, so every page is in it.
        assert!(silent.in_page_range(1) && silent.in_page_range(9999));
        assert_eq!(silent.held_note(true), None);

        let stated = Defaults::of(&ViewerPreferences {
            print_scaling: PrintScaling::NoScaling,
            enforce_print_scaling: true,
            duplex: Some(Duplex::FlipLongEdge),
            pick_tray_by_pdf_size: Some(true),
            print_page_range: vec![(2, 4), (9, 9)],
            num_copies: Some(3),
            ..ViewerPreferences::default()
        });
        assert_eq!(stated.scaling, PrintScaling::NoScaling);
        assert!(stated.scaling_enforced);
        assert_eq!(stated.duplex, Some(Duplex::FlipLongEdge));
        assert_eq!(stated.pick_tray_by_page_size, Some(true));
        assert_eq!(stated.copies, Some(3));
        // ADR 10039: a page is made smaller for a sheet it shares, enforced or not, so the sentence
        // does not promise the scaling there.
        assert!(
            stated
                .held_note(true)
                .is_some_and(|note| note.contains("shared by several"))
        );
        assert_eq!(
            stated.held_note(false),
            None,
            "a level that does not hold says nothing here; the core's events say the rest"
        );
        // Table 147's `/Enforce`: the value held is the document's own `/PrintScaling`, and
        // only where the level holds it and the document enforces it.
        assert_eq!(stated.held_scaling(true), Some(PrintScaling::NoScaling));
        assert_eq!(stated.held_scaling(false), None);
        assert_eq!(silent.held_scaling(true), None);
        // One-based, inclusive at both ends, and the gap between the pairs is a gap.
        for (page, inside) in [(1, false), (2, true), (4, true), (5, false), (9, true)] {
            assert_eq!(
                stated.in_page_range(page),
                inside,
                "page {page} against {:?}",
                stated.page_range
            );
        }
    }

    /// §12.2, Table 147's `/PickTrayByPDFSize`: "\[i]f PickTrayByPDFSize is true, the check box
    /// in the print dialogue associated with input paper tray shall be checked" — and a `false` or
    /// a silence leaves it unchecked, the second being the "implementation dependent" default
    /// this program chose (ADR 2919).
    #[test]
    #[expect(
        clippy::doc_markdown,
        reason = "verbatim quotation: Table 147 spells PickTrayByPDFSize without backticks"
    )]
    fn the_tray_box_opens_checked_only_where_the_document_asks() {
        for (stated, checked) in [(Some(true), true), (Some(false), false), (None, false)] {
            let defaults = Defaults::of(&ViewerPreferences {
                pick_tray_by_pdf_size: stated,
                ..ViewerPreferences::default()
            });
            assert_eq!(defaults.tray_by_page_size(), checked, "{stated:?}");
        }
        assert!(TRAY_BY_PAGE_SIZE.contains("page's size"));
    }

    /// A page chooses paper of its own size, turned where it is wider than tall, so that the page
    /// lands on it at its own size — §12.5.6.22's "usual case".
    #[test]
    fn a_page_chooses_paper_of_its_own_size() {
        let upright = paper_for_page(595.0, 842.0);
        assert_eq!(
            (upright.short, upright.long, upright.landscape),
            (595.0, 842.0, false)
        );
        assert_eq!(upright.as_placed(), (595.0, 842.0));
        let turned = paper_for_page(842.0, 595.0);
        assert_eq!(
            (turned.short, turned.long, turned.landscape),
            (595.0, 842.0, true)
        );
        assert_eq!(
            turned.as_placed(),
            (842.0, 595.0),
            "the media as the page sees it"
        );
        let square = paper_for_page(400.0, 400.0);
        assert!(
            !square.landscape,
            "a square page is not wider than it is tall"
        );
    }
}
