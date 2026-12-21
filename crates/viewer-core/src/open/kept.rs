//! The pages an open document keeps off the screen: those the reader has just left, and those
//! read ahead of the reader while the screen was still (`doc/questions/A1203`, ADRs 4227, 4228,
//! 4245).
//!
//! **Why only these.** The owner's answer to Q1203 names them: the next page read in idle time
//! so that a turn forward finds it read, and "the page just left as well, so that a turn back is
//! free". Under Table 29's two-page arrangements a turn brings a spread, so both are a spread:
//! up to two pages each, and one under every other arrangement (ADR 4245). Every other page is
//! read when it arrives, as before; a person who jumps elsewhere pays what a jump always cost.
//!
//! **What keeps one valid is what keeps a page on the screen valid.** An interpretation on the
//! screen is dropped by [`super::Open::stale`] — the ink moved: an edit, a layer, a field, a
//! widget policy — and by [`super::Open::reinterpret`] where §12.5.3's `NoZoom` makes the page a
//! function of the magnification. A kept page carries the ink and the magnification it was read
//! under and is used only where neither has moved for it; `stale` empties this outright.
//!
//! **What they may hold is the memo's budget, and the pages left come first.** All are charged
//! what their interpretation charged its list and readback (`Interpretation::list_bytes`) against
//! the budget the host set for the document's memo (`Command::MemoBudget`, ADR 4171): the one
//! number a host already states for memory kept across pages, so a host that turns the memo off
//! turns these off with it. They are charged into what the memo leaves of it
//! (`Open::kept_budget`), never beside it, so the memo and these together keep to that one
//! figure (ADR 9201). The pages left are kept first and the pages read ahead only into what
//! they leave, so a speculation never displaces what a turn back would find (ADR 4228); a spread
//! is charged as one, the second page of each inside the same figure (ADR 4245).

use pdf_model::Page;

use super::{Interpreted, Read, Replaceable};

/// What one kept page holds.
#[expect(
    clippy::large_enum_variant,
    reason = "both variants hold one page's interpretation, in two wrappings of different size; \
              boxing the larger moves the difference onto the other rather than removing it, and a \
              kept page is one per page the memo holds"
)]
pub(crate) enum Held {
    /// A page read ahead, exactly as its read came back: installed on arrival through the path a
    /// read made then would take (`Viewer::install`), so it says what such a read says.
    Ahead(Read),
    /// A page the arrangement let go of, as it stood on the screen.
    Left {
        /// Its interpretation.
        interpreted: Interpreted,
        /// What §12.5.3's annotations can be re-placed from, where the page held one.
        replaceable: Option<Replaceable>,
        /// The page object.
        object: Page,
    },
}

impl std::fmt::Debug for Held {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Ahead(_) => "Ahead",
            Self::Left { .. } => "Left",
        })
    }
}

/// One page kept off the screen, with what decides whether it is still the page.
#[derive(Debug)]
pub(crate) struct KeptPage {
    /// The page's index.
    pub(crate) page: usize,
    /// What it holds.
    pub(crate) held: Held,
    /// [`super::Open::ink`] when it was read.
    ink: u64,
    /// The magnification its view stated when it was read.
    magnification: Option<f32>,
    /// Whether the magnification decides what it draws (§12.5.3's `NoZoom`).
    view_dependent: bool,
    /// What it is charged.
    bytes: usize,
}

impl KeptPage {
    /// A page read ahead under `ink` and `magnification`.
    pub(crate) fn ahead(page: usize, read: Read, ink: u64, magnification: Option<f32>) -> Self {
        Self {
            page,
            view_dependent: read.interpretation.view_dependent,
            bytes: read.interpretation.list_bytes,
            held: Held::Ahead(read),
            ink,
            magnification,
        }
    }

    /// A page the arrangement let go of, read under `ink` and `magnification`.
    pub(crate) fn left(
        page: usize,
        (interpreted, replaceable, object): (Interpreted, Option<Replaceable>, Page),
        ink: u64,
        magnification: Option<f32>,
    ) -> Self {
        Self {
            page,
            view_dependent: interpreted.view_dependent,
            bytes: interpreted.bytes,
            held: Held::Left {
                interpreted,
                replaceable,
                object,
            },
            ink,
            magnification,
        }
    }

    /// Whether reading the page now, under `ink` and `magnification`, would read what it holds:
    /// the rule a page on the screen keeps its interpretation by.
    fn answers(&self, ink: u64, magnification: Option<f32>) -> bool {
        self.ink == ink && (!self.view_dependent || self.magnification == magnification)
    }
}

/// The spread left and the spread read ahead: one page each under a one-page arrangement, up to
/// two under Table 29's two-page ones (ADR 4245).
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The pages the arrangement let go of last, in page order.
    behind: Vec<KeptPage>,
    /// The pages of the next spread read ahead, in the order they were read.
    ahead: Vec<KeptPage>,
}

/// What `kept` is charged, together.
fn charged(kept: &[KeptPage]) -> usize {
    kept.iter()
        .fold(0, |sum, kept| sum.saturating_add(kept.bytes))
}

impl Kept {
    /// Takes page `page` out, where it is kept and still answers for `ink` and `magnification`.
    /// A kept page that no longer answers is dropped here.
    pub(crate) fn take(
        &mut self,
        page: usize,
        ink: u64,
        magnification: Option<f32>,
    ) -> Option<KeptPage> {
        for kept in [&mut self.behind, &mut self.ahead] {
            if let Some(at) = kept.iter().position(|kept| kept.page == page) {
                return Some(kept.remove(at)).filter(|kept| kept.answers(ink, magnification));
            }
        }
        None
    }

    /// Whether page `page` is kept and answers for `ink` and `magnification`, so that reading it
    /// ahead would be reading it twice.
    pub(crate) fn holds(&self, page: usize, ink: u64, magnification: Option<f32>) -> bool {
        self.behind
            .iter()
            .chain(&self.ahead)
            .any(|kept| kept.page == page && kept.answers(ink, magnification))
    }

    /// Keeps the pages just left — the last `width` of them in page order, `width` being the
    /// arrangement's pages to a row — in place of those left before, as many as fit `budget`
    /// alone, and lets the pages read ahead go where they no longer fit beside them.
    pub(crate) fn leave(&mut self, mut left: Vec<KeptPage>, width: usize, budget: usize) {
        left.sort_by_key(|kept| kept.page);
        let surplus = left.len().saturating_sub(width.max(1));
        left.drain(..surplus);
        self.ahead
            .retain(|ahead| left.iter().all(|left| left.page != ahead.page));
        let mut charge = 0_usize;
        left.retain(|kept| {
            charge = charge.saturating_add(kept.bytes);
            charge <= budget
        });
        self.behind = left;
        self.fit(budget);
    }

    /// Keeps a page read ahead beside those of `spread` already read, where it fits beside them
    /// and the pages left; a page read ahead of another spread is let go. Says whether it was
    /// kept.
    pub(crate) fn read_ahead(&mut self, ahead: KeptPage, spread: &[usize], budget: usize) -> bool {
        self.ahead.retain(|kept| spread.contains(&kept.page));
        if self.behind.iter().any(|behind| behind.page == ahead.page)
            || charged(&self.behind)
                .saturating_add(charged(&self.ahead))
                .saturating_add(ahead.bytes)
                > budget
        {
            return false;
        }
        self.ahead.retain(|kept| kept.page != ahead.page);
        self.ahead.push(ahead);
        true
    }

    /// Lets go of what no longer fits `budget`: the pages read ahead first, the last read first,
    /// then the pages left, the first in page order first.
    pub(crate) fn fit(&mut self, budget: usize) {
        while charged(&self.behind).saturating_add(charged(&self.ahead)) > budget
            && self.ahead.pop().is_some()
        {}
        while charged(&self.behind) > budget && !self.behind.is_empty() {
            self.behind.remove(0);
        }
    }

    /// What every page kept is charged, together.
    #[cfg(test)]
    pub(crate) fn charge(&self) -> usize {
        charged(&self.behind).saturating_add(charged(&self.ahead))
    }

    /// Lets go of every page kept: what the screen's own interpretations were dropped for drops
    /// these.
    pub(crate) fn clear(&mut self) {
        self.behind.clear();
        self.ahead.clear();
    }
}
