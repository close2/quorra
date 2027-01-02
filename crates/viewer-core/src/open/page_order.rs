//! The open document once a person has changed the order of its pages (ADR 11675).
//!
//! What this crate keeps by a page's number is a number of what was open. When the order changes, each
//! of them follows its page or goes, and what the file says by page — its labels, its outline, where
//! each page object stands — is asked again through the order.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use pdf_model::outline::{Outline, Sections};
use pdf_model::page_label::PageLabels;
use pdf_model::page_order::{PageDeed, PageRefusal, PageSource};
use pdf_syntax::ObjectId;

use super::{Done, Open};
use crate::command::Viewing;
use crate::page_work::{LedThere, PageWork, WhichPages};

/// What the file says by page, as the order of a person's has it: each read when it is asked for.
#[derive(Debug, Default)]
pub(crate) struct InOrder {
    pub(super) labels: OnceLock<PageLabels>,
    pub(super) outline: OnceLock<Outline>,
    pub(super) indices: OnceLock<BTreeMap<ObjectId, usize>>,
    pub(super) sections: OnceLock<Sections>,
}

/// Which page stood at each place, and how it was turned, before something that may change it.
pub(super) struct Stood(Option<Vec<(PageSource, u8)>>);

/// The pages of what is open changed, and nothing was said of it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rearranged {
    /// Whether the page in front is the one it was, wherever it stands now. Else it went, and another is in
    /// front.
    pub(crate) same_in_front: bool,
    /// Where the page of each place stands now, or nothing where it went.
    pub(crate) went: Vec<Option<usize>>,
}

impl Open {
    /// The pages `which` names, by what stays with them.
    fn page_sources(&self, which: &WhichPages) -> Vec<PageSource> {
        let pages = self.pages();
        match which {
            WhichPages::InFront => pages.source(self.page_index).into_iter().collect(),
            WhichPages::These(places) => {
                let mut places = places.clone();
                places.sort_unstable();
                places.dedup();
                places
                    .into_iter()
                    .filter_map(|place| pages.source(place))
                    .collect()
            }
        }
    }

    /// What `work` on `which` comes to, named by the pages themselves.
    pub(super) fn page_work(&self, which: &WhichPages, work: PageWork) -> Option<Done> {
        let sources = self.page_sources(which);
        let pages = self.pages();
        let places: Vec<usize> = sources
            .iter()
            .filter_map(|source| pages.place_of(*source))
            .collect();
        let (first, last) = (*places.iter().min()?, *places.iter().max()?);
        let deed = match work {
            PageWork::Delete => PageDeed::Delete,
            // A turn is a whole number of quarters, below four.
            PageWork::Turn(turn) => {
                PageDeed::Turn(u8::try_from(turn.degrees() / 90).unwrap_or_default())
            }
            PageWork::Duplicate => PageDeed::Duplicate,
            PageWork::Up => PageDeed::Before(pages.source(first.saturating_sub(1))),
            // Before the one behind the next one.
            PageWork::Down => PageDeed::Before(pages.source(last.saturating_add(2))),
            PageWork::Before(place) => PageDeed::Before(pages.source(place)),
            PageWork::CopyBefore(place) => PageDeed::CopyBefore(pages.source(place)),
        };
        Some(Done::Pages {
            pages: sources,
            deed,
        })
    }

    /// Why `work` would leave the pages as they are, in words.
    pub(crate) fn page_work_refused(&self, which: &WhichPages, work: PageWork) -> Option<String> {
        let Some(Done::Pages { pages, deed }) = self.page_work(which, work) else {
            return Some(format!("{}: nothing was changed", PageRefusal::NoSuchPage));
        };
        // A copy of the state is asked, so that what refuses is what does it.
        match self.view.clone().do_to_pages(&self.document, &pages, deed) {
            Ok(true) => None,
            Ok(false) => Some("the pages stand like that already: nothing was changed".to_owned()),
            Err(refusal) => Some(format!("{refusal}: nothing was changed")),
        }
    }

    /// Which page stands where now, for [`Self::follow_the_pages`]. Asked before the log is played or
    /// added to, and costs nothing where no entry of it changes the order.
    pub(super) fn standing_pages(&self, coming: Option<&Done>) -> Stood {
        let comes = coming.is_some_and(|done| matches!(done, Done::Pages { .. }));
        if !comes && (coming.is_some() || !self.rearranges_pages()) {
            return Stood(None);
        }
        Stood(Some(self.each_standing()))
    }

    /// The page at each place, and how a person turned it.
    fn each_standing(&self) -> Vec<(PageSource, u8)> {
        let pages = self.pages();
        (0..pages.len())
            .filter_map(|place| Some((pages.source(place)?, pages.turned(place))))
            .collect()
    }

    /// Everything held by a page's number follows its page to where it stands now, or goes with it.
    /// What a window has to be told is left in [`Self::rearranged`].
    pub(super) fn follow_the_pages(&mut self, stood: Stood) {
        let Stood(Some(before)) = stood else {
            return;
        };
        self.in_order = self.view.has_page_order().then(Box::default);
        let after = self.each_standing();
        if before == after {
            return;
        }
        let places: HashMap<PageSource, usize> = after
            .iter()
            .enumerate()
            .map(|(place, (source, _))| (*source, place))
            .collect();
        let moved: Vec<Option<usize>> = before
            .iter()
            .map(|(source, _)| places.get(source).copied())
            .collect();
        let front = moved.get(self.page_index).copied().flatten();
        // Where it went, the next of those behind it that stayed came in its place.
        let came = front
            .or_else(|| moved.iter().skip(self.page_index).find_map(|place| *place))
            .unwrap_or_else(|| after.len().saturating_sub(1));
        let to = |place: usize| moved.get(place).copied().flatten();
        let view = |view: Viewing| {
            Some(Viewing {
                page: to(view.page)?,
                ..view
            })
        };
        self.history.follow(view);
        self.visible = self.visible.iter().filter_map(|page| to(*page)).collect();
        self.not_ahead.clear();
        self.files_of = None;
        for chosen in [&mut self.selection, &mut self.pending_selection] {
            // What is selected across pages is selected still where they stand behind one another as
            // they did.
            let across = chosen.as_ref().and_then(|chosen| {
                let (from, until) = (to(chosen.from.page)?, to(chosen.to.page)?);
                let was = chosen.to.page.cmp(&chosen.from.page);
                let apart = chosen.to.page.abs_diff(chosen.from.page);
                (until.cmp(&from) == was && until.abs_diff(from) == apart && apart <= 1)
                    .then_some((from, until))
            });
            match (chosen.as_mut(), across) {
                (Some(chosen), Some((from, until))) => {
                    chosen.from.page = from;
                    chosen.to.page = until;
                }
                _ => *chosen = None,
            }
        }
        self.selects_all_of = self.selects_all_of.and_then(to);
        self.highlights.retain_mut(|lit| match to(lit.page) {
            Some(page) => {
                lit.page = page;
                true
            }
            None => false,
        });
        self.page_index = came;
        self.on_screen.clear();
        self.every_page_is_stale();
        self.rearranged = Some(Rearranged {
            same_in_front: front.is_some(),
            went: moved,
        });
    }

    /// What leads to the pages `done` takes out, asked before it does, with the pages its links are on by
    /// what stays with them; nothing for anything else done.
    pub(crate) fn what_leads_there(&self, done: &Done) -> Option<pdf_model::view::LedThere> {
        match done {
            Done::Pages {
                pages,
                deed: PageDeed::Delete,
            } => Some(self.view.leads_to(&self.document, pages)),
            _ => None,
        }
    }

    /// The same once it is done, with the pages by where they stand.
    pub(crate) fn what_led_there(&self, led: &pdf_model::view::LedThere) -> LedThere {
        let pages = self.pages();
        LedThere {
            links: led.links,
            bookmarks: led.bookmarks,
            on: led
                .from
                .iter()
                .filter_map(|page| pages.place_of(*page))
                .collect(),
        }
    }
}
