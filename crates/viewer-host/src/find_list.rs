//! Every place of the words in the find bar: how many there are, which one a person is on, and the list
//! of them by page (ADRs 11480, 11481).
//!
//! Three windows draw it and none of them holds an opinion about it. While words stand in the find bar a
//! window calls [`FindList::attend`] as it places anything and, while [`FindList::wants_a_look`], every
//! [`LOOK`]; then it shows [`FindList::beside_the_words`] in the bar and, where the list is seen, carries
//! [`FindList::take_changes`] into its own, brings [`FindList::take_top`] into sight and shows
//! [`FindList::status`] over it and [`FindList::last_line`] under it.
//!
//! **Nothing is read before words are typed.** A thread then reads page by page ([`walk`]), beside the
//! one that draws, so neither the typing nor a page turned waits for it, and no number is said that is
//! not known: *at least* stands before it until the last page is read.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use viewer_core::{
    Answer, Command, DocumentId, Find, Matching, PageWords, Query, Unsearched, Viewer,
};

use crate::answering::Answering;
pub use crate::comment_list::Change;

pub mod in_a_window;
mod said;
#[cfg(test)]
mod tests;
mod walk;

pub use said::{
    CONFINED, CONFINED_SWITCHES, LIST, LIST_TIP, NOTHING_ASKED, SAME_CAPITALS, SAME_CAPITALS_TIP,
    WHOLE_WORDS, WHOLE_WORDS_TIP,
};

use walk::{Ask, Searched, Walk};

/// How often a window looks at a search that goes on.
pub const LOOK: Duration = Duration::from_millis(100);

/// The most finds the list shows. All are counted.
pub const MOST_FINDS: usize = 100_000;

/// The most bytes of words it holds to show them in.
const MOST_WORDS: usize = 64 << 20;

/// A row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    /// The name of a page, over its finds.
    Heading(usize),
    /// A find: its page, and its place among all of that page's.
    Find(usize, usize),
}

impl RowId {
    /// The page it is of.
    #[must_use]
    pub const fn page(self) -> usize {
        match self {
            Self::Heading(page) | Self::Find(page, _) => page,
        }
    }
}

/// What a row shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// The page the finds below are on, as a person calls it.
    Heading(String),
    /// A find among its words.
    Find(Shown),
}

/// A find among its words. A window shows the three in one run, [`Self::found`] in bold and underlined:
/// which word it is must not hang on a colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The words before it.
    pub before: String,
    /// What was found.
    pub found: String,
    /// The words after it.
    pub after: String,
    /// The whole row for a screen reader, its page first.
    pub spoken: String,
}

/// A page that was searched.
#[derive(Debug, Default)]
struct Held {
    /// How many finds it holds.
    many: usize,
    /// Where those are that the list shows, and the words of the page. Empty past the list's bounds.
    places: Vec<(usize, usize)>,
    words: Option<Arc<PageWords>>,
    unsearched: Option<Unsearched>,
}

/// The finds of one document in one window. See the [module](self).
#[derive(Debug, Default)]
pub struct FindList {
    /// What is looked for, and how.
    words: String,
    matching: Matching,
    walk: Option<Walk>,
    /// [`Viewer::words_count`] as the thread was last asked.
    read_as: u64,
    /// How many pages there are.
    count: usize,
    pages: BTreeMap<usize, Held>,
    /// Every page is searched.
    done: bool,
    /// The operating system refused a thread.
    refused: bool,
    rows: Vec<RowId>,
    changes: Vec<Change>,
    listed: usize,
    weight: usize,
    /// One of the two bounds was met: the rest is counted and not shown.
    full: bool,
    /// The row a window is to bring into sight.
    top: Option<usize>,
    current: Option<(usize, usize)>,
    /// What was selected on the page when it was last looked at.
    selected: Option<(usize, (usize, usize))>,
}

impl FindList {
    /// The finds of `words`, read as `viewer` reads them, brought up to the document in front. Whether
    /// anything a window shows of them may have changed.
    pub fn attend(&mut self, viewer: &Viewer, document: DocumentId, words: &str) -> bool {
        if words.is_empty() {
            return self.forget();
        }
        let matching = viewer.matching();
        let read_as = viewer.words_count(document);
        let anew = self.words != words || self.matching != matching;
        let mut changed = anew;
        if anew || self.read_as != read_as || (self.walk.is_none() && !self.done && !self.refused) {
            let Some(reader) = viewer.words() else {
                return self.forget();
            };
            words.clone_into(&mut self.words);
            self.matching = matching;
            self.read_as = read_as;
            self.count = reader.page_count();
            let near = match Answering::query(viewer, Query::CurrentPage) {
                Answer::Page { index, .. } => index,
                _ => 0,
            };
            self.begins(anew);
            self.look_for(Ask {
                words: words.to_owned(),
                matching,
                reader: Arc::new(reader),
                near,
            });
        }
        changed |= self.take_in();
        changed | self.goes_with(viewer.selected_words(document))
    }

    /// Whether the window is to look again after [`LOOK`], though nothing else happens.
    #[must_use]
    pub const fn wants_a_look(&self) -> bool {
        !self.done && self.walk.is_some()
    }

    /// Nothing is looked for any more, and the pages read are let go. Whether something was.
    pub fn forget(&mut self) -> bool {
        if self.words.is_empty() {
            return false;
        }
        let gone = self.rows.len();
        let mut changes = std::mem::take(&mut self.changes);
        *self = Self::default();
        if gone > 0 {
            changes.push(Change {
                at: 0,
                removed: gone,
                added: 0,
            });
        }
        self.changes = changes;
        true
    }

    /// Everything is counted again. What is shown stays until the new pages come where the words are the
    /// ones they were, so that a list does not flicker at every edit.
    fn begins(&mut self, anew: bool) {
        self.done = false;
        self.refused = false;
        if anew {
            self.replace(0, self.rows.len(), Vec::new());
            self.pages.clear();
            self.listed = 0;
            self.weight = 0;
            self.full = false;
            self.current = None;
            self.selected = None;
            self.top = None;
        }
        while let Some((&last, _)) = self.pages.last_key_value()
            && last >= self.count
        {
            self.put(last, None);
        }
    }

    fn look_for(&mut self, ask: Ask) {
        if let Some(walk) = &self.walk {
            walk.ask(ask);
            return;
        }
        match Walk::begin(ask) {
            Ok(walk) => self.walk = Some(walk),
            Err(error) => {
                self.refused = true;
                crate::say!("note: the finds cannot be counted: {error}");
            }
        }
    }

    /// The pages searched since the last look, as rows.
    fn take_in(&mut self) -> bool {
        let mut any = false;
        while let Some(walk) = &self.walk {
            match walk.arrived() {
                Ok(handful) => {
                    any = true;
                    for page in handful.pages {
                        self.arrives(page);
                    }
                    self.done = handful.done;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    any = true;
                    self.walk = None;
                    self.refused = !self.done;
                }
            }
        }
        any
    }

    fn arrives(&mut self, searched: Searched) {
        let mut held = Held {
            unsearched: searched.unsearched,
            ..Held::default()
        };
        // What the page showed before makes room for what it shows now.
        let (gone, light) = self.pages.get(&searched.page).map_or((0, 0), weigh);
        if let Some((words, mut places)) = searched.found {
            held.many = places.len();
            let room = MOST_FINDS.saturating_sub(self.listed.saturating_sub(gone));
            let weight = self
                .weight
                .saturating_sub(light)
                .saturating_add(words.weight());
            if places.len() > room || weight > MOST_WORDS {
                self.full = true;
            }
            places.truncate(if weight > MOST_WORDS { 0 } else { room });
            if !places.is_empty() {
                held.places = places;
                held.words = Some(words);
            }
        }
        self.put(searched.page, Some(held));
    }

    /// Page `page` as it was searched, or gone; and its rows.
    fn put(&mut self, page: usize, held: Option<Held>) {
        let gone = self.pages.remove(&page);
        let (many, weight) = gone.as_ref().map_or((0, 0), weigh);
        self.listed = self.listed.saturating_sub(many);
        self.weight = self.weight.saturating_sub(weight);
        let rows: Vec<RowId> = held
            .as_ref()
            .filter(|held| !held.places.is_empty())
            .map(|held| {
                std::iter::once(RowId::Heading(page))
                    .chain((0..held.places.len()).map(|nth| RowId::Find(page, nth)))
                    .collect()
            })
            .unwrap_or_default();
        let same = match (&gone, &held) {
            (Some(gone), Some(held)) => {
                gone.places == held.places
                    && match (&gone.words, &held.words) {
                        (Some(was), Some(is)) => Arc::ptr_eq(was, is),
                        (None, None) => true,
                        _ => false,
                    }
            }
            _ => false,
        };
        if let Some(held) = held {
            let (many, weight) = weigh(&held);
            self.listed = self.listed.saturating_add(many);
            self.weight = self.weight.saturating_add(weight);
            self.pages.insert(page, held);
        }
        if !same {
            let from = self.rows.partition_point(|row| row.page() < page);
            let to = self.rows.partition_point(|row| row.page() <= page);
            self.replace(from, to, rows);
        }
    }

    /// The rows from `from` up to `to` replaced by `rows`, and a window told of what differs.
    fn replace(&mut self, from: usize, to: usize, rows: Vec<RowId>) {
        let change = Change {
            at: from,
            removed: to.saturating_sub(from),
            added: rows.len(),
        };
        if change.removed == 0 && change.added == 0 {
            return;
        }
        self.rows.splice(from..to, rows);
        self.changes.push(change);
    }

    /// The find a person is on is the selected one, whether the bar, a key or a row went there.
    fn goes_with(&mut self, selected: Option<(usize, (usize, usize))>) -> bool {
        let known = self
            .current
            .is_some_and(|current| Some(current.0) == selected.map(|(page, _)| page));
        if self.selected == selected && (known || selected.is_none()) {
            return false;
        }
        let at = selected.and_then(|(page, place)| {
            let held = self.pages.get(&page)?;
            let nth = held.places.binary_search(&place).ok()?;
            Some((page, nth))
        });
        // Not remembered while its page is not searched yet, so that it is looked for again.
        if at.is_some() || selected.is_none_or(|(page, _)| self.pages.contains_key(&page)) {
            self.selected = selected;
        }
        if at.is_none() || at == self.current {
            return false;
        }
        self.current = at;
        self.top = self.current();
        true
    }

    /// The rows as they stand.
    #[must_use]
    pub fn rows(&self) -> &[RowId] {
        &self.rows
    }

    /// The row at `at`.
    #[must_use]
    pub fn row(&self, viewer: &dyn Answering, at: usize) -> Option<Row> {
        match *self.rows.get(at)? {
            RowId::Heading(page) => Some(Row::Heading(said::page(viewer, page))),
            RowId::Find(page, nth) => {
                let held = self.pages.get(&page)?;
                let around = held.words.as_ref()?.around(*held.places.get(nth)?);
                Some(Row::Find(said::shown(&said::page(viewer, page), &around)))
            }
        }
    }

    /// What a window's own list has to change, in its order; after it, that list is [`Self::rows`].
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// The row to bring into sight now, because a person went there.
    pub const fn take_top(&mut self) -> Option<usize> {
        self.top.take()
    }

    /// The row a person is on.
    #[must_use]
    pub fn current(&self) -> Option<usize> {
        let (page, nth) = self.current?;
        let heading = self.rows.partition_point(|row| row.page() < page);
        let at = heading.saturating_add(nth).saturating_add(1);
        (self.rows.get(at) == Some(&RowId::Find(page, nth))).then_some(at)
    }

    /// A person went to row `at`: the page goes there, and marks it.
    pub fn choose(&mut self, at: usize) -> Option<Command> {
        let RowId::Find(page, nth) = *self.rows.get(at)? else {
            return None;
        };
        let range = *self.pages.get(&page)?.places.get(nth)?;
        self.current = Some((page, nth));
        Some(Command::Find(Find::Show { page, range }))
    }

    /// The find `by` finds further than the current one; with none, the first of the list.
    #[must_use]
    pub fn stepped(&self, by: isize) -> Option<usize> {
        let mut at = match self.current() {
            Some(current) => current.saturating_add_signed(by).min(self.rows.len()),
            None => 0,
        };
        let is_a_find = |at: usize| matches!(self.rows.get(at), Some(RowId::Find(..)));
        if at >= self.rows.len() {
            at = self.rows.len().checked_sub(1)?;
        }
        if is_a_find(at) {
            return Some(at);
        }
        // The name of a page is passed over the way the step goes, and has a find under it always.
        let back = at
            .checked_sub(1)
            .filter(|&before| by < 0 && is_a_find(before));
        back.or_else(|| at.checked_add(1).filter(|&after| is_a_find(after)))
    }

    /// How many finds there are in the pages searched.
    #[must_use]
    pub fn many(&self) -> usize {
        self.pages
            .values()
            .map(|held| held.many)
            .fold(0, usize::saturating_add)
    }

    /// Which find a person is on, from 1, where every page before it is searched.
    #[must_use]
    pub fn standing(&self) -> Option<usize> {
        let (page, nth) = self.current?;
        let before = self.pages.range(..page);
        // Every page before it is there: as many as its own number.
        let (pages, many) = before.fold((0_usize, 0_usize), |(pages, many), (_, held)| {
            (pages.saturating_add(1), many.saturating_add(held.many))
        });
        (pages == page).then(|| many.saturating_add(nth).saturating_add(1))
    }

    /// Whether every page is searched.
    #[must_use]
    pub const fn is_done(&self) -> bool {
        self.done
    }

    /// Whether the list has nothing to show, as far as is known: `None` while pages are still read.
    #[must_use]
    pub fn is_empty(&self) -> Option<bool> {
        if !self.rows.is_empty() {
            return Some(false);
        }
        (self.words.is_empty() || !self.wants_a_look()).then_some(true)
    }
}

/// How many finds of a page are listed, and how many bytes of words they hold.
fn weigh(held: &Held) -> (usize, usize) {
    (
        held.places.len(),
        held.words.as_ref().map_or(0, |words| words.weight()),
    )
}
