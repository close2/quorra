//! The pages a transfer function reaches, drawn with it and without it before it goes.
//!
//! ISO 19005-2 and ISO 19005-4 section 6.2.5 forbid the entries, and ISO 32000-2 §10.5 has a
//! function decide what a page shows, so removing one may turn a page into its negative or move
//! no pixel at all. Which of the two it was is a fact about the file that nothing in the archive
//! says once the function is gone. A row naming `evidence` asks for it
//! (`doc/pdf-a-conversion-limits.md` section 4.8, `doc/adr/9817`).
//!
//! The source is drawn twice: as it is, and with the removal and nothing else made in it, so that
//! what is compared is the function's effect and no other rewrite's. Both drawings are this
//! reader's own, by the oracle backend at [`DOTS_PER_INCH`].
//!
//! **A page that was not drawn both ways is never counted as unchanged.** Past a bound, or where
//! this reader stopped inside the page, the page is named with the reason.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::content::{Interpretation, Unsupported};
use pdf_model::{Page, Pages};
use pdf_render::{DisplayList, Raster, Rasterizer as _, TargetSpec};
use pdf_syntax::Document;
use pdf_syntax::object::{Name, Object, ObjectId, Stream};
use render_cpu::CpuRasterizer;

use super::transfer::TransferFunctions;

/// The resolution the pages are compared at: one pixel to a unit of default user space (ISO
/// 32000-2 §8.3.2.3). A choice: the comparison asks whether colours move, and a colour that
/// moves does so at any resolution.
const DOTS_PER_INCH: u16 = 72;

/// The most pages drawn both ways in one conversion. A bound rather than a reading (principle 3),
/// and the one `super::as_drawn`'s proof keeps.
const MOST_PAGES: usize = 256;

/// The most pixels one of the two drawings takes over every page: 256 mebibytes of raster if one
/// page took them all, and about a hundred and thirty-eight letter pages at [`DOTS_PER_INCH`].
/// Two rasters are held at once, so this and not `pdf_transform::Budget::max_pixels` is the bound.
const MOST_PIXELS: u64 = 1 << 26;

/// Why no page was drawn without the function.
const NO_SECOND_FILE: &str = "the document could not be written a second time without the \
     function, so there is nothing to compare the page with";

/// Why no page is compared where the pages that draw through a function are not known.
const PAGES_NOT_KNOWN: &str = "which pages draw through the function is not known, because the walk \
     that finds them stopped at 4194304 names of objects";

/// Why a page past [`MOST_PAGES`] was not drawn.
const PAST_THE_PAGES: &str = "more pages than the 256 this conversion draws both ways reach a \
     transfer function";

/// Why a page past the pixel bounds, or of no size, was not drawn.
const PAST_THE_PIXELS: &str = "the page has no size, or needs more pixels than are left of those \
     this conversion draws both ways";

/// Why a page this reader could not read was not drawn.
const PAGE_NOT_READ: &str = "the page could not be read in both files";

/// Why a page the interpreter or the backend stopped inside was not compared.
const NOT_DRAWN_WHOLE: &str = "this reader reached one of its bounds inside the page and did not \
     draw the whole of it";

/// When a row asks for its pages to be drawn with the transfer function and without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferEvidence {
    /// `evidence = "always"`: every page a function reaches is named with what was found.
    Always,
    /// `evidence = "when-it-changes"`: a page no pixel of which moved is counted, not named.
    WhenItChanges,
}

impl TransferEvidence {
    /// What two rows ask together: the one removal answers both, so the fuller answer is given.
    pub(super) fn and(self, other: Self) -> Self {
        if self == Self::Always { self } else { other }
    }
}

/// What drawing one page with the transfer functions and without them showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WithoutTheFunction {
    /// Every pixel is the same.
    Unchanged,
    /// Some pixels are not.
    Changed {
        /// How many pixels differ.
        pixels: usize,
        /// How many the page has.
        of: usize,
    },
    /// The two drawings were not both made, and why.
    NotDrawn(&'static str),
}

/// One page a removed transfer function reached, and what removing it does to the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageDrawnTwice {
    /// The page, counted from one.
    pub page: usize,
    /// What the two drawings showed.
    pub found: WithoutTheFunction,
}

impl PageDrawnTwice {
    /// The page's line, for the report and the output's own history.
    #[must_use]
    pub fn sentence(&self) -> String {
        self.sentence_to(self.page)
    }

    /// [`Self::sentence`] for the pages from this one to `last`, on each of which the same was
    /// found.
    fn sentence_to(&self, last: usize) -> String {
        let (pages, is, was, changes) = if last > self.page {
            (
                format!("pages {} to {last}", self.page),
                "are",
                "were",
                "change",
            )
        } else {
            (format!("page {}", self.page), "is", "was", "changes")
        };
        match self.found {
            WithoutTheFunction::Unchanged => {
                format!("{pages} {is} the same in every pixel without the function")
            }
            WithoutTheFunction::Changed { pixels, of } => {
                format!("{pages} {changes} in {pixels} of {of} pixels without the function")
            }
            WithoutTheFunction::NotDrawn(why) => {
                format!("{pages} {was} not compared: {why}")
            }
        }
    }
}

/// What the comparison found, over every page a removed function reached.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Comparison {
    /// The pages named, in page order.
    pub(super) named: Vec<PageDrawnTwice>,
    /// The pages drawn both ways and the same, which `when-it-changes` counts and does not name.
    unnamed: usize,
}

impl Comparison {
    /// The comparison as the `xmpMM:History` entry of the removal states it: pages that follow one
    /// another with the same found on each are named together, so that what is past
    /// [`MOST_PAGES`] is one sentence and not one a page.
    pub(super) fn history(&self) -> String {
        let mut out =
            format!("; drawn at {DOTS_PER_INCH} pixels an inch with the function and without it");
        if self.named.is_empty() && self.unnamed == 0 {
            out.push_str(": no page reaches one");
        }
        let runs = self.named.chunk_by(|page, next| {
            next.found == page.found && next.page == page.page.saturating_add(1)
        });
        for (at, run) in runs.enumerate() {
            let [first, ..] = run else { continue };
            let last = run.last().map_or(first.page, |page| page.page);
            let _ = write!(
                out,
                "{} {}",
                if at == 0 { ":" } else { "," },
                first.sentence_to(last)
            );
        }
        if self.unnamed > 0 {
            let _ = write!(
                out,
                "{} {} page(s) are the same in every pixel",
                if self.named.is_empty() { ":" } else { "," },
                self.unnamed
            );
        }
        out
    }
}

/// Every page reaching one of `functions` other than the identity, drawn as the source states it
/// and with the removal made.
pub(super) fn compared(
    document: &Document,
    functions: &TransferFunctions,
    evidence: TransferEvidence,
) -> Comparison {
    let reaching = super::fenced::Reaching::of(document, super::fenced::From::Drawn);
    compared_on(document, functions, evidence, &reaching)
}

/// [`compared`] on the pages `reaching` says a function is on.
fn compared_on(
    document: &Document,
    functions: &TransferFunctions,
    evidence: TransferEvidence,
    reaching: &super::fenced::Reaching,
) -> Comparison {
    let mut out = Comparison::default();
    if reaching.cut {
        out.named = (1..=Pages::new(document).len())
            .map(|page| PageDrawnTwice {
                page,
                found: WithoutTheFunction::NotDrawn(PAGES_NOT_KNOWN),
            })
            .collect();
        return out;
    }
    let reached: BTreeSet<usize> =
        reaching.pages(functions.removed().iter().map(|removed| removed.state));
    if reached.is_empty() {
        return out;
    }
    let after = super::as_drawn::second_file(document, &without(document, functions));
    let (before_pages, after_pages) = (Pages::new(document), after.as_ref().map(Pages::new));
    let mut pixels_left = MOST_PIXELS;
    for (drawn, index) in reached.into_iter().enumerate() {
        let found = match (&after, &after_pages) {
            (Some(after), Some(after_pages)) if drawn < MOST_PAGES => {
                match (before_pages.get(index), after_pages.get(index)) {
                    (Some(was), Some(is)) => {
                        drawn_twice((document, &was), (after, &is), &mut pixels_left)
                    }
                    _ => WithoutTheFunction::NotDrawn(PAGE_NOT_READ),
                }
            }
            (Some(_), Some(_)) => WithoutTheFunction::NotDrawn(PAST_THE_PAGES),
            _ => WithoutTheFunction::NotDrawn(NO_SECOND_FILE),
        };
        if found == WithoutTheFunction::Unchanged && evidence == TransferEvidence::WhenItChanges {
            out.unnamed = out.unnamed.saturating_add(1);
        } else {
            out.named.push(PageDrawnTwice {
                page: index.saturating_add(1),
                found,
            });
        }
    }
    out
}

/// The objects of `document` the removal rewrites, as it writes them and with nothing else changed.
///
/// The same three edits `super::rewrite` makes at the same objects: `TR` and `TransferFunction`
/// removed, `TR2` written Table 57's `Default`.
fn without(document: &Document, functions: &TransferFunctions) -> BTreeMap<ObjectId, Object> {
    let mut at = BTreeMap::new();
    let ids: BTreeSet<ObjectId> = functions
        .at
        .iter()
        .chain(&functions.second)
        .chain(&functions.halftones)
        .copied()
        .collect();
    for id in ids {
        let object = document.get(id);
        let Some(mut dictionary) = object.as_dict().cloned() else {
            continue;
        };
        if functions.at.contains(&id) {
            dictionary.remove("TR");
        }
        if functions.second.contains(&id) {
            dictionary.insert(
                Name::new(&b"TR2"[..]),
                Object::Name(Name::new(&b"Default"[..])),
            );
        }
        if functions.halftones.contains(&id) {
            dictionary.remove("TransferFunction");
        }
        // A threshold array's halftone is a stream (ISO 32000-2 §10.6.5.3), and stays one.
        let edited = match object {
            Object::Stream(stream) => {
                let mut stream = Stream::clone(&stream);
                stream.dict = dictionary;
                Object::Stream(Arc::new(stream))
            }
            _ => Object::Dictionary(dictionary),
        };
        at.insert(id, edited);
    }
    at
}

/// One page drawn from both files, within `pixels_left`.
fn drawn_twice(
    (before, was): (&Document, &Page),
    (after, is): (&Document, &Page),
    pixels_left: &mut u64,
) -> WithoutTheFunction {
    // Nobody watches a conversion, so a page that fans out past the allowance is not compared (ADR
    // 10507).
    let (Ok(was), Ok(is)) = (
        pdf_model::content::interpret_unwatched(before, was),
        pdf_model::content::interpret_unwatched(after, is),
    ) else {
        return WithoutTheFunction::NotDrawn(NOT_DRAWN_WHOLE);
    };
    if stopped_early(&was) || stopped_early(&is) {
        return WithoutTheFunction::NotDrawn(NOT_DRAWN_WHOLE);
    }
    // One list draws one page, so a page the function marks nothing on needs no raster.
    if was.display_list == is.display_list {
        return WithoutTheFunction::Unchanged;
    }
    let was = match drawn(&was.display_list, *pixels_left) {
        Ok(raster) => raster,
        Err(why) => return WithoutTheFunction::NotDrawn(why),
    };
    let is = match drawn(&is.display_list, *pixels_left) {
        Ok(raster) => raster,
        Err(why) => return WithoutTheFunction::NotDrawn(why),
    };
    *pixels_left =
        pixels_left.saturating_sub(u64::from(was.width).saturating_mul(u64::from(was.height)));
    // `RasterFormat::Rgba8`, the one format there is, is four bytes a pixel.
    let ((was, _), (is, _)) = (was.data.as_chunks::<4>(), is.data.as_chunks::<4>());
    let of = was.len();
    let pixels = was.iter().zip(is).filter(|(was, is)| was != is).count();
    if pixels == 0 {
        WithoutTheFunction::Unchanged
    } else {
        WithoutTheFunction::Changed { pixels, of }
    }
}

/// Whether this reader stopped inside the page, so that what it drew is a part of it.
fn stopped_early(page: &Interpretation) -> bool {
    page.unsupported.iter().any(|report| {
        matches!(
            report,
            Unsupported::LimitReached { .. }
                | Unsupported::NestingCycle { .. }
                | Unsupported::ListBytes { .. }
                | Unsupported::ResidentBytes { .. }
        )
    })
}

/// The list drawn by the oracle backend, to no more than `pixels_left` pixels.
fn drawn(list: &DisplayList, pixels_left: u64) -> Result<Raster, &'static str> {
    let target = TargetSpec::for_page(list, f32::from(DOTS_PER_INCH) / 72.0, pixels_left)
        .map_err(|_| PAST_THE_PIXELS)?;
    CpuRasterizer::new()
        .rasterize(list, target)
        .map_err(|_| NOT_DRAWN_WHOLE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_that_stopped_says_no_page_was_compared_and_not_that_none_reaches_a_function() {
        // One page whose resources name a form, and a walk that may keep no name at all.
        let mut pdf = String::from("%PDF-1.7\n");
        let mut at = Vec::new();
        for body in [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Resources << /ExtGState << /G 4 0 R \
             >> >> >>",
            "<< /Type /ExtGState /TR 5 0 R >>",
        ] {
            at.push(pdf.len());
            let _ = write!(pdf, "{} 0 obj\n{body}\nendobj\n", at.len());
        }
        let table = pdf.len();
        pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
        for place in at {
            let _ = writeln!(pdf, "{place:010} 00000 n ");
        }
        let _ = write!(
            pdf,
            "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
        );
        let document = Document::open(pdf.into_bytes()).expect("it opens");
        let within = |most| {
            super::super::fenced::Reaching::within(
                &document,
                super::super::fenced::From::Drawn,
                &super::super::fenced::TakenAlong::default(),
                most,
            )
        };
        assert!(!within(usize::MAX).cut, "a walk with room goes to its end");
        let comparison = compared_on(
            &document,
            &TransferFunctions::default(),
            TransferEvidence::Always,
            &within(0),
        );
        assert_eq!(
            comparison.history(),
            format!(
                "; drawn at 72 pixels an inch with the function and without it: page 1 was not \
                 compared: {PAGES_NOT_KNOWN}"
            )
        );
    }

    /// A page not drawn is said beside the ones that were, and under `when-it-changes` the pages
    /// that are the same are counted (`doc/pdf-a-conversion-limits.md` section 4.8).
    #[test]
    fn a_page_not_drawn_is_named_and_never_counted_among_the_unchanged() {
        let comparison = Comparison {
            named: vec![
                PageDrawnTwice {
                    page: 1,
                    found: WithoutTheFunction::Changed { pixels: 3, of: 9 },
                },
                PageDrawnTwice {
                    page: 4,
                    found: WithoutTheFunction::NotDrawn(PAST_THE_PIXELS),
                },
                PageDrawnTwice {
                    page: 5,
                    found: WithoutTheFunction::NotDrawn(PAST_THE_PIXELS),
                },
            ],
            unnamed: 2,
        };
        assert_eq!(
            comparison.history(),
            format!(
                "; drawn at 72 pixels an inch with the function and without it: page 1 changes \
                 in 3 of 9 pixels without the function, pages 4 to 5 were not compared: \
                 {PAST_THE_PIXELS}, 2 page(s) are the same in every pixel"
            )
        );
    }

    /// A function no page's content reaches moves no page, and the entry says that.
    #[test]
    fn a_function_no_page_reaches_is_said_to_reach_none() {
        assert!(
            Comparison::default()
                .history()
                .ends_with(": no page reaches one")
        );
    }
}
