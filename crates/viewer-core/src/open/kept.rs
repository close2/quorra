//! The pages an open document keeps off the screen: those the reader has just left, and those
//! read ahead of the reader (`doc/questions/A1203` and `A2806`, ADRs 4227, 4228, 4245, 10138,
//! 10246).
//!
//! **Which these are.** The owner's answer to Q1203 names two: the next page read ahead
//! so that a turn forward finds it read, and "the page just left as well, so that a turn back is
//! free". Under Table 29's two-page arrangements a turn brings a spread, so both are a spread:
//! up to two pages each, and one under every other arrangement (ADR 4245). Behind the spread just
//! left stand the pages left before it, for as long as the budget has room for them, so that a
//! scroll back over a stretch reads none of it again (ADR 10138). Every other page is read when it
//! arrives.
//!
//! **What keeps one valid is what keeps a page on the screen valid.** An interpretation on the
//! screen is dropped by [`super::Open::stale`] — the ink moved: an edit, a layer, a field, a
//! widget policy — and by [`super::Open::reinterpret`] where §12.5.3's `NoZoom` makes the page a
//! function of the magnification. A kept page carries the ink and the magnification it was read
//! under and is used only where neither has moved for it, or where only its annotations are to be
//! placed again and it holds what they are placed from ([`KeptPage::is_placed_again`], ADR 10405);
//! `stale` takes out the pages the change reaches ([`Kept::reached`], ADR 11264).
//!
//! **What they may hold is the memo's budget, and the pages left come first.** All are charged
//! what their interpretation charged its list and readback (`Interpretation::list_bytes`) against
//! the budget the host set for the document's memo (`Command::MemoBudget`, ADR 4171): the one
//! number a host already states for memory kept across pages, so a host that turns the memo off
//! turns these off with it. They are charged into what the memo leaves of it
//! (`Open::kept_budget`), never beside it, so the memo and these together keep to that one
//! figure (ADR 9201). The spread just left is kept first and the pages read ahead only into what
//! it leaves, so a speculation never displaces what a turn back would find (ADR 4228); a spread
//! is charged as one, the second page of each inside the same figure (ADR 4245). **The pages left
//! earlier take only what those two leave**, and go first, the longest left first: they buy a
//! scroll back over several pages and may cost neither a turn back nor a turn forward its page.
//! They are charged their rasters as well, which the memo may have let go of since: a page just
//! left holds the samples the memo still holds, and a page left long ago may be all that does.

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
    /// What it is charged: its list and readback.
    bytes: usize,
    /// What the rasters its list draws hold, charged once it is no longer of the spread just left.
    rasters: usize,
}

/// The most pages kept from before the spread just left, whatever they are charged.
///
/// The charge counts what a page's interpretation holds, and a blank page's is nothing: this is
/// what bounds the page objects and the search through them for a document of blank pages. At
/// eight pages on the screen, the most an arrangement shows, it is eight screens back.
const MOST_EARLIER: usize = 64;

impl KeptPage {
    /// A page read ahead under `ink` and `magnification`.
    pub(crate) fn ahead(page: usize, read: Read, ink: u64, magnification: Option<f32>) -> Self {
        Self {
            page,
            view_dependent: read.interpretation.view_dependent,
            bytes: read.interpretation.list_bytes,
            rasters: read.interpretation.resident.rasters,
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
            rasters: interpreted.rasters,
            held: Held::Left {
                interpreted,
                replaceable,
                object,
            },
            ink,
            magnification,
        }
    }

    /// What it is charged with the rasters its list draws.
    const fn whole(&self) -> usize {
        self.bytes.saturating_add(self.rasters)
    }

    /// Whether reading the page now, under `ink` and `magnification`, would read what it holds:
    /// the rule a page on the screen keeps its interpretation by.
    pub(crate) fn answers(&self, ink: u64, magnification: Option<f32>) -> bool {
        self.ink == ink && (!self.view_dependent || self.magnification == magnification)
    }

    /// Whether, under the ink it was read under, the page at any magnification is made from what is
    /// held here without its content being read: §12.5.3's annotations are placed again over it
    /// ([`Replaceable`]), as they are for a page on the screen when it is zoomed.
    fn is_placed_again(&self) -> bool {
        match &self.held {
            Held::Ahead(read) => read.replaceable.is_some(),
            Held::Left { replaceable, .. } => replaceable.is_some(),
        }
    }

    /// The page object.
    const fn object(&self) -> &Page {
        match &self.held {
            Held::Ahead(read) => &read.object,
            Held::Left { object, .. } => object,
        }
    }

    /// The page object, and what its annotations are placed again from, where it holds that.
    pub(crate) fn into_placed_again(self) -> Option<(Page, Replaceable)> {
        match self.held {
            Held::Ahead(read) => Some((read.object, read.replaceable?)),
            Held::Left {
                replaceable,
                object,
                ..
            } => Some((object, replaceable?)),
        }
    }
}

/// The spread left and the spread read ahead — one page each under a one-page arrangement, up to
/// two under Table 29's two-page ones (ADR 4245) — and the pages left before them (ADR 10138).
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The pages let go of before [`Self::behind`], the longest left first.
    earlier: Vec<KeptPage>,
    /// The pages the arrangement let go of last, in page order.
    behind: Vec<KeptPage>,
    /// The pages of the next spread read ahead, in the order they were read.
    ahead: Vec<KeptPage>,
    /// The page read ahead that did not fit beside the others, until one of them goes: reading it
    /// again before that would read it for nothing, once for every frame of a scroll.
    no_room_for: Option<usize>,
}

/// What `kept` is charged, together.
fn charged(kept: &[KeptPage]) -> usize {
    kept.iter()
        .fold(0, |sum, kept| sum.saturating_add(kept.bytes))
}

/// What `kept` is charged with its rasters, together: the charge of pages left earlier.
fn charged_whole(kept: &[KeptPage]) -> usize {
    kept.iter()
        .fold(0, |sum, kept| sum.saturating_add(kept.whole()))
}

impl Kept {
    /// Takes page `page` out, where it is kept and still answers for `ink` and `magnification`, or is
    /// to be placed again for them ([`KeptPage::into_placed_again`]). A kept page that is of no more use
    /// is dropped here.
    pub(crate) fn take(
        &mut self,
        page: usize,
        ink: u64,
        magnification: Option<f32>,
    ) -> Option<KeptPage> {
        for kept in [&mut self.behind, &mut self.ahead, &mut self.earlier] {
            if let Some(at) = kept.iter().position(|kept| kept.page == page) {
                return Some(kept.remove(at)).filter(|kept| {
                    kept.answers(ink, magnification) || (kept.ink == ink && kept.is_placed_again())
                });
            }
        }
        None
    }

    /// Whether page `page` is kept and of use under `ink` ([`Self::take`]) at the magnification
    /// `reached_at` answers, so that reading it ahead would be reading it twice. `reached_at` is asked
    /// only where a kept page depends on it.
    pub(crate) fn holds(
        &self,
        page: usize,
        ink: u64,
        reached_at: impl Fn() -> Option<f32>,
    ) -> bool {
        self.behind
            .iter()
            .chain(&self.ahead)
            .chain(&self.earlier)
            .filter(|kept| kept.page == page && kept.ink == ink)
            .any(|kept| {
                !kept.view_dependent || kept.is_placed_again() || kept.magnification == reached_at()
            })
    }

    /// Whether `page` is one read ahead and not one left.
    pub(crate) fn holds_ahead(&self, page: usize) -> bool {
        self.ahead.iter().any(|kept| kept.page == page)
    }

    /// Whether `page` was read ahead beside the pages kept now and found no room.
    pub(crate) fn had_no_room_for(&self, page: usize) -> bool {
        self.no_room_for == Some(page)
    }

    /// Keeps the pages just left. The last `width` of them in page order, `width` being the
    /// arrangement's pages to a row, stand as the spread just left, as many as fit `budget` alone;
    /// the rest of them, and the spread left before, join the pages left earlier. What no longer
    /// fits beside the spread just left is let go ([`Self::fit`]).
    pub(crate) fn leave(&mut self, mut left: Vec<KeptPage>, width: usize, budget: usize) {
        self.no_room_for = None;
        left.sort_by_key(|kept| kept.page);
        for kept in [&mut self.earlier, &mut self.behind, &mut self.ahead] {
            kept.retain(|kept| left.iter().all(|left| left.page != kept.page));
        }
        let surplus = left.len().saturating_sub(width.max(1));
        self.earlier.append(&mut self.behind);
        self.earlier.extend(left.drain(..surplus));
        // One page past the budget by itself would push every other out before it went.
        self.earlier.retain(|kept| kept.whole() <= budget);
        let mut charge = 0_usize;
        left.retain(|kept| {
            charge = charge.saturating_add(kept.bytes);
            charge <= budget
        });
        self.behind = left;
        self.fit(budget);
    }

    /// Keeps a page read ahead beside those of `spread` already read, where it fits beside them
    /// and the spread just left; the pages left earlier make room for it, and a page read ahead of
    /// another spread is let go. Says whether it was kept.
    ///
    /// **It takes the place of the same page read before, one just left among them** (ADR 10405): a
    /// page is read ahead only where what is kept of it is of no more use ([`Self::holds`]), so the
    /// older reading buys no turn back.
    pub(crate) fn read_ahead(&mut self, ahead: KeptPage, spread: &[usize], budget: usize) -> bool {
        self.ahead.retain(|kept| spread.contains(&kept.page));
        let beside = [&self.behind, &self.ahead]
            .into_iter()
            .flatten()
            .filter(|kept| kept.page != ahead.page)
            .fold(ahead.bytes, |sum, kept| sum.saturating_add(kept.bytes));
        if beside > budget {
            self.no_room_for = Some(ahead.page);
            return false;
        }
        for kept in [&mut self.behind, &mut self.ahead, &mut self.earlier] {
            kept.retain(|kept| kept.page != ahead.page);
        }
        self.ahead.push(ahead);
        self.fit_earlier(budget);
        true
    }

    /// Keeps a page whose read ended after the view had moved past it, as the last of the pages
    /// left earlier: the read is spent, and a scroll back over the page finds it (ADR 10139).
    pub(crate) fn came_late(&mut self, late: KeptPage, budget: usize) {
        if late.whole() > budget {
            return;
        }
        for kept in [&mut self.earlier, &mut self.behind, &mut self.ahead] {
            kept.retain(|kept| kept.page != late.page);
        }
        self.earlier.push(late);
        self.fit_earlier(budget);
    }

    /// Lets go of what no longer fits `budget`: the pages left earlier first
    /// ([`Self::fit_earlier`]), then the pages read ahead, the last read first, then the spread
    /// just left, the first in page order first.
    pub(crate) fn fit(&mut self, budget: usize) {
        self.no_room_for = None;
        self.fit_earlier(budget);
        while charged(&self.behind).saturating_add(charged(&self.ahead)) > budget
            && self.ahead.pop().is_some()
        {}
        while charged(&self.behind) > budget && !self.behind.is_empty() {
            self.behind.remove(0);
        }
    }

    /// Lets go of the pages left earlier that no longer fit `budget` beside the spread just left
    /// and the pages read ahead, the longest left first, and of those past [`MOST_EARLIER`].
    ///
    /// Asked by itself after a page is read, whose rasters the memo may have taken in: the memo's
    /// room is the memo's (ADR 9201), and these are what gives it back at once.
    pub(crate) fn fit_earlier(&mut self, budget: usize) {
        let others = charged(&self.behind).saturating_add(charged(&self.ahead));
        let mut charge = others.saturating_add(charged_whole(&self.earlier));
        let mut gone = 0_usize;
        for kept in &self.earlier {
            if charge <= budget && self.earlier.len().saturating_sub(gone) <= MOST_EARLIER {
                break;
            }
            charge = charge.saturating_sub(kept.whole());
            gone = gone.saturating_add(1);
        }
        self.earlier.drain(..gone);
    }

    /// Lets go of each page that `reached` answers for, and has the others be of `ink`: nothing they
    /// draw has changed.
    pub(crate) fn reached(&mut self, ink: u64, reached: impl Fn(&Page) -> bool) {
        self.no_room_for = None;
        for kept in [&mut self.earlier, &mut self.behind, &mut self.ahead] {
            kept.retain_mut(|kept| {
                kept.ink = ink;
                !reached(kept.object())
            });
        }
    }

    /// The list of every page kept, with the page's index.
    #[cfg(test)]
    pub(crate) fn readings(
        &self,
    ) -> impl Iterator<Item = (usize, &pdf_render::display_list::DisplayList)> {
        [&self.earlier, &self.behind, &self.ahead]
            .into_iter()
            .flatten()
            .map(|kept| match &kept.held {
                Held::Ahead(read) => (kept.page, &read.interpretation.display_list),
                Held::Left { interpreted, .. } => (kept.page, &*interpreted.list),
            })
    }

    /// What every page kept is charged, together.
    #[cfg(test)]
    pub(crate) fn charge(&self) -> usize {
        charged(&self.behind)
            .saturating_add(charged(&self.ahead))
            .saturating_add(charged_whole(&self.earlier))
    }

    /// Lets go of every page kept: what the screen's own interpretations were dropped for drops
    /// these.
    pub(crate) fn clear(&mut self) {
        self.no_room_for = None;
        self.earlier.clear();
        self.behind.clear();
        self.ahead.clear();
    }
}
