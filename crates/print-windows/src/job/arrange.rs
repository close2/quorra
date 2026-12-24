//! Where each page lands on paper: the scale, the pages per sheet, and the paper each sheet asks
//! for (RFC 0017 section 4.2's `--scale`, `--n-up`, `--paper=auto` and `--tray auto`, ADR 4869).
//!
//! **The arithmetic is not here.** Where a page goes in a cell, and how large, is
//! [`print_job::sheet`]'s, the one the windows' dialogues place their pages by; this module only
//! decides which of its answers a job takes — from the reader's options, else ISO 32000-2 §12.2
//! Table 147, else this program's default — and hands the writer one sheet per piece of paper.

use pdf_model::viewer_preferences::PrintScaling;
use print_job::sheet::{PagesPerSheet, Scaling, cell, paper_for_page, placement};
use print_job::ticket::SheetMedia;
use print_job::xps::{PlacedPage, SheetToWrite};

use crate::settings::{Chosen, Source};

/// The scale a job draws its pages at, and the sentence the report says about it.
///
/// §12.2, Table 147's `/PrintScaling` is "\[t]he page scaling option that shall be selected when a
/// print dialogue is displayed for this document", and the entry adds: "If the print dialogue is
/// suppressed and its parameters are provided from some other source, this entry nevertheless
/// shall be honoured." A silent job is that case, so the document's entry is the job's default —
/// `None` is [`Scaling::ActualSize`], and `AppDefault` this program's own,
/// [`Scaling::ShrinkToFit`] — and the reader's `--scale` is a selection over it, as a dialogue's
/// would be. Where the document's `/Enforce` names `/PrintScaling` and the reader's level for
/// `OverridePreference` obeys it (`held`, `Event::Printing`'s `scaling_held`, ADR 2840), the
/// document's scale stays and the report says that the option was not taken.
pub(super) fn scaling(
    option: Option<Scaling>,
    document: PrintScaling,
    enforced: bool,
    held: bool,
) -> (Chosen<Scaling>, Option<String>) {
    let stated = match document {
        PrintScaling::NoScaling => Some(Scaling::ActualSize),
        PrintScaling::AppDefault => None,
    };
    if held && enforced {
        let kept = stated.unwrap_or_default();
        let note = option.filter(|asked| *asked != kept).map(|asked| {
            format!(
                "--scale {} not taken: this document enforces its print scaling (ISO 32000-2 \
                 §12.2, Table 147's /Enforce) and your level obeys it, so the scale stays {}",
                word(asked),
                word(kept)
            )
        });
        return (
            Chosen {
                value: Some(kept),
                from: Source::Document,
            },
            note,
        );
    }
    let chosen = crate::settings::choose(option, stated);
    let chosen = Chosen {
        value: Some(chosen.value.unwrap_or_default()),
        from: chosen.from,
    };
    (chosen, None)
}

/// The option's own word for a scale.
pub(super) fn word(scaling: Scaling) -> &'static str {
    match scaling {
        Scaling::ActualSize => "actual",
        Scaling::ShrinkToFit => "shrink",
        Scaling::FitToPage => "fit",
    }
}

/// The report's words for the scale the pages were placed at: the scaling's own word, and where
/// it is actual size and pages sharing a sheet were made smaller for it, which ones were not kept to
/// it.
///
/// Table 147's `None` "indicates no page scaling", and a drawing measured off the paper is measured
/// by what this says, so it is read from the placements and not from the setting (ADR 10039).
pub(super) fn placed_at(scaling: Scaling, arranged: &Arranged, per_sheet: PagesPerSheet) -> String {
    let smallest = arranged
        .media
        .iter()
        .map(|page| page.page_scale)
        .fold(1.0_f32, f32::min);
    if scaling != Scaling::ActualSize || smallest >= 1.0 {
        return word(scaling).to_owned();
    }
    let smaller = arranged
        .media
        .iter()
        .filter(|page| page.page_scale < 1.0)
        .count();
    format!(
        "{} where a page fits its part of the sheet; {smaller} of {} page(s) are larger and are \
         printed smaller, down to {:.1} %, because {} pages share a sheet",
        word(scaling),
        arranged.media.len(),
        smallest * 100.0,
        per_sheet.count()
    )
}

/// The paper a job's sheets are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SheetPaper {
    /// One paper for every sheet, `width` by `height` points.
    One((f32, f32)),
    /// Each page on paper of its own size, which its sheet asks for (§12.2 Table 147's
    /// `/PickTrayByPDFSize`, `viewer_host::printing::paper_for_page`).
    ByPage,
    /// No paper is known — no `--paper`, and a queue whose paper this tree has no size for, or no
    /// queue: each page is its own sheet at its own size, and the printer places it.
    Unknown,
}

/// Why a job's pages cannot be put on sheets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unplaceable(pub(super) String);

/// What one page's interpretation is told of the paper it lands on (ADR 4902): §12.5.6.22's
/// target media in the page's own default user space, and the scale of the clause's matrix B.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PageMedia {
    /// The cell the page is placed in, as [`print_job::sheet::Placement::media_in_page_space`]
    /// states it; `None` is Table 193's "not known", where no paper is.
    pub(super) media: Option<[f32; 4]>,
    /// What the page is scaled by on the sheet, `1.0` at its own size.
    pub(super) page_scale: f32,
}

impl PageMedia {
    /// A page at its own size: on paper of its own size where `media` says so, else on none known.
    const fn own(media: Option<[f32; 4]>) -> Self {
        Self {
            media,
            page_scale: 1.0,
        }
    }
}

/// A job's pages on its sheets: what the writer places, and what each page is drawn against.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Arranged {
    /// One per piece of paper, in order.
    pub(super) sheets: Vec<SheetToWrite>,
    /// One per page, in the order the pages were selected.
    pub(super) media: Vec<PageMedia>,
}

/// The sheets pages of `sizes` go onto — each page's `viewer_core::Query::PrintSize`, asked before
/// it is drawn: [`print_job::sheet::cell`] for each page, `per_sheet` to a sheet, in the order the
/// pages were selected, and the cell each page is drawn against.
///
/// # Errors
///
/// [`Unplaceable`] where several pages a sheet are asked for with no one paper to divide — none
/// known, or each page's own — since the grid is a division of one sheet.
pub(super) fn sheets(
    sizes: &[(f32, f32)],
    paper: SheetPaper,
    scaling: Scaling,
    per_sheet: PagesPerSheet,
) -> Result<Arranged, Unplaceable> {
    let own = |index: usize, size: (f32, f32)| SheetToWrite {
        size,
        cells: vec![PlacedPage {
            page: index,
            origin: (0.0, 0.0),
            scale: 1.0,
        }],
        media: None,
    };
    let paper = match paper {
        SheetPaper::One(paper) => paper,
        SheetPaper::ByPage | SheetPaper::Unknown if per_sheet != PagesPerSheet::One => {
            return Err(Unplaceable(format!(
                "--n-up {} divides one paper into cells, and {}: name the paper with --paper",
                per_sheet.count(),
                if paper == SheetPaper::ByPage {
                    "--paper=auto gives each page paper of its own size"
                } else {
                    "this job knows no paper"
                }
            )));
        }
        SheetPaper::ByPage => {
            let (sheets, media) = sizes
                .iter()
                .enumerate()
                .map(|(index, &(width, height))| {
                    // The page's own paper, turned as the page is; the page lands on it at its
                    // own size, which is §12.5.6.22's "usual case".
                    let placed = paper_for_page(width, height).as_placed();
                    let mut sheet = own(index, placed);
                    sheet.media = Some(SheetMedia::of_sheet(placed.0, placed.1));
                    (sheet, PageMedia::own(Some([0.0, 0.0, placed.0, placed.1])))
                })
                .unzip();
            return Ok(Arranged { sheets, media });
        }
        SheetPaper::Unknown => {
            let (sheets, media) = sizes
                .iter()
                .enumerate()
                .map(|(index, &size)| (own(index, size), PageMedia::own(None)))
                .unzip();
            return Ok(Arranged { sheets, media });
        }
    };
    let mut arranged = Arranged {
        sheets: Vec::new(),
        media: Vec::new(),
    };
    for (index, &page) in sizes.iter().enumerate() {
        let position = index.checked_rem(per_sheet.count()).unwrap_or(0);
        if position == 0 {
            arranged.sheets.push(SheetToWrite {
                size: paper,
                cells: Vec::new(),
                media: None,
            });
        }
        let (Some(at), Some(placement)) = (
            cell(paper, page, scaling, per_sheet, position),
            placement(paper, page, scaling, per_sheet),
        ) else {
            return Err(Unplaceable(format!(
                "page {} is {page:?} points and the paper {paper:?}: one of them has no extent",
                index.saturating_add(1)
            )));
        };
        if let Some(sheet) = arranged.sheets.last_mut() {
            sheet.cells.push(PlacedPage {
                page: index,
                origin: at.origin,
                scale: placement.page_scale,
            });
        }
        arranged.media.push(PageMedia {
            media: Some(placement.media_in_page_space()),
            page_scale: placement.page_scale,
        });
    }
    Ok(arranged)
}

#[cfg(test)]
mod tests {
    use super::*;

    use print_job::ticket::{MediaSize, Orientation, Paper};

    // §12.2, Table 147: "If the print dialogue is suppressed and its parameters are provided from
    // some other source, this entry nevertheless shall be honoured."
    #[test]
    fn a_silent_job_takes_the_documents_print_scaling_unless_the_reader_selects_another() {
        let (stated, _) = scaling(None, PrintScaling::NoScaling, false, false);
        assert_eq!(stated.value, Some(Scaling::ActualSize));
        assert_eq!(stated.from, Source::Document);
        let (program, _) = scaling(None, PrintScaling::AppDefault, false, false);
        assert_eq!(program.value, Some(Scaling::ShrinkToFit));
        let (selected, unheld) = scaling(
            Some(Scaling::FitToPage),
            PrintScaling::NoScaling,
            true,
            false,
        );
        assert_eq!(
            (selected.value, selected.from, unheld),
            (Some(Scaling::FitToPage), Source::Option, None)
        );
        let (enforced, said) = scaling(
            Some(Scaling::FitToPage),
            PrintScaling::NoScaling,
            true,
            true,
        );
        assert_eq!(enforced.value, Some(Scaling::ActualSize));
        assert!(said.is_some_and(|note| note.contains("/Enforce")));
    }

    // Two A5 pages on A4 landscape: the sheet's longer axis is split, each cell is 421 by 595
    // points, and an A5 page (420 by 595) fits it unscaled, centred.
    #[test]
    fn two_pages_a_sheet_share_one_paper_in_cells_left_to_right() {
        let a5 = (419.528, 595.276);
        let Arranged { sheets, media } = sheets(
            &[a5, a5, a5],
            SheetPaper::One((841.89, 595.276)),
            Scaling::ShrinkToFit,
            PagesPerSheet::Two,
        )
        .expect("one paper");
        assert_eq!(sheets.len(), 2);
        let first = &sheets[0];
        assert_eq!(first.cells.len(), 2);
        assert_eq!(sheets[1].cells.len(), 1);
        assert!((first.cells[0].scale - 1.0).abs() < 1e-6);
        assert!(first.cells[0].origin.0.abs() < 1.0);
        assert!((first.cells[1].origin.0 - 420.945).abs() < 1.0);
        assert_eq!(media.len(), 3);
    }

    // ADR 10039: two Letter pages on a Letter sheet each have half of it, 612 by 396 points, so they are
    // at half their size, and a report that said actual size would have a drawing measured wrong.
    #[test]
    fn the_report_states_the_scale_pages_that_share_a_sheet_are_placed_at() {
        let letter = (612.0, 792.0);
        let said = |sizes: &[(f32, f32)], per_sheet| {
            let arranged = sheets(
                sizes,
                SheetPaper::One(letter),
                Scaling::ActualSize,
                per_sheet,
            )
            .expect("one paper");
            placed_at(Scaling::ActualSize, &arranged, per_sheet)
        };
        let shared = said(&[letter, (200.0, 200.0)], PagesPerSheet::Two);
        assert!(shared.contains("1 of 2 page(s)"), "{shared}");
        assert!(shared.contains("down to 50.0 %"), "{shared}");
        assert_eq!(said(&[(200.0, 200.0); 2], PagesPerSheet::Two), "actual");
        assert_eq!(said(&[(1224.0, 1584.0)], PagesPerSheet::One), "actual");
        let (_, held) = scaling(
            Some(Scaling::FitToPage),
            PrintScaling::NoScaling,
            true,
            true,
        );
        assert!(
            held.is_some_and(|note| !note.contains("print at")),
            "what the pages print at is the placements' to say"
        );
    }

    #[test]
    fn several_pages_a_sheet_need_one_paper() {
        let page = (612.0, 792.0);
        for paper in [SheetPaper::ByPage, SheetPaper::Unknown] {
            assert!(sheets(&[page], paper, Scaling::FitToPage, PagesPerSheet::Four).is_err());
        }
    }

    // `/PickTrayByPDFSize`: a landscape page asks for its own paper, turned: 11 by 8.5 inches is
    // Letter lying on its long side.
    #[test]
    fn a_page_by_its_own_size_asks_for_its_own_paper() {
        let Arranged { sheets, media } = sheets(
            &[(792.0, 612.0)],
            SheetPaper::ByPage,
            Scaling::ShrinkToFit,
            PagesPerSheet::One,
        )
        .expect("one page a sheet");
        assert_eq!(sheets[0].size, (792.0, 612.0));
        assert_eq!(
            sheets[0].media,
            Some(SheetMedia {
                size: MediaSize::Named(Paper::Letter),
                orientation: Orientation::Landscape,
            })
        );
        assert_eq!(media, [PageMedia::own(Some([0.0, 0.0, 792.0, 612.0]))]);
    }
}
