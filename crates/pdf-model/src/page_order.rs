//! The order a person gave the pages of an open document, over the order its file states.
//!
//! ISO 32000-2 §7.7.3.1 has the page tree define "the ordering of pages in the document", and the
//! tree is the file's, which does not change while the document is open. What a person deletes,
//! moves, turns and duplicates is this list instead: which page stands at each place. It is part of
//! [`crate::view::ViewState`], [`crate::page::Pages`] answers through it, and a save writes the tree
//! that says the same (ADR 11675).
//!
//! **Two numbers.** A bare `usize` is a place in what is open, everywhere in this program. The place a
//! page has in its file is a [`PageOfFile`], made here alone; only a list turns one into the other.
//! What stays with a page whatever its place is its [`PageSource`].

use crate::page_label::PageLabels;

/// A page by its number in the file, from 0, with the pages added to the document numbered on behind
/// the file's last.
///
/// Not the number a person sees once the order has changed: that one is a plain `usize`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PageOfFile(usize);

impl PageOfFile {
    /// The page `index` of the file's own tree.
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Its number, for a reader of the file.
    pub(crate) const fn index(self) -> usize {
        self.0
    }
}

/// Which page one is, wherever it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageSource {
    /// A page of the file.
    File(PageOfFile),
    /// A page added to the document, counted from the first: an import's or a duplicate.
    Added(usize),
}

/// One place of an order, and the page put there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    /// The page that stands there.
    pub(crate) source: PageSource,
    /// The quarter turns clockwise it was given, from 0 to 3, over what its file states.
    pub(crate) turned: u8,
    /// Whose label it bears where labels stay with their pages: its own, or its original's where it
    /// is a duplicate.
    pub(crate) labelled: PageOfFile,
}

/// The pages of what is open, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageOrder {
    places: Vec<Placed>,
}

/// What is done to pages, each of them by what it is and not by where it stands: an entry of an edit
/// log does the same whatever was done before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageDeed {
    /// They are taken out.
    Delete,
    /// They are turned clockwise by so many quarter turns.
    Turn(u8),
    /// Each gets a second one like it behind it.
    Duplicate,
    /// They stand, in the order they have, before this page, or behind the last where it is `None`.
    Before(Option<PageSource>),
    /// Each gets a second one like it, and those stand, in the order the pages have, before this page or
    /// behind the last.
    CopyBefore(Option<PageSource>),
}

/// Why pages stay as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageRefusal {
    /// None of them is in the document.
    NoSuchPage,
    /// They are all there are. ISO 32000-2's Table 30 asks for a page in the tree.
    TheLastPage,
    /// The document is divided into §14.12's parts, each a range from one page to another.
    DocumentParts,
    /// The page at this place, from 0, holds fields of a form, and two fields of one name are one
    /// field (§12.7.4.2).
    HoldsFields(usize),
    /// What was done on the page at this place could not be read back to be copied.
    Uncopied(usize),
}

impl std::fmt::Display for PageRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSuchPage => f.write_str("no such page is in the document"),
            Self::TheLastPage => f.write_str("a document keeps at least one page"),
            Self::DocumentParts => f.write_str(
                "the pages of this document are divided into parts, each from one page to another, \
                 so they can be turned and not moved, deleted or duplicated",
            ),
            Self::HoldsFields(index) => write!(
                f,
                "page {} has fields of a form on it, and a second field of the same name would be \
                 the same field, so the page is not duplicated",
                index.saturating_add(1)
            ),
            Self::Uncopied(index) => write!(
                f,
                "page {} could not be duplicated with what was done on it",
                index.saturating_add(1)
            ),
        }
    }
}

impl std::error::Error for PageRefusal {}

impl PageOrder {
    /// The `own` pages of a file and the `added` behind them, as they stand before anything is done.
    pub(crate) fn of(own: usize, added: usize) -> Self {
        let own_pages = (0..own).map(|index| PageSource::File(PageOfFile(index)));
        let places = own_pages
            .chain((0..added).map(PageSource::Added))
            .enumerate()
            .map(|(index, source)| Placed {
                source,
                turned: 0,
                labelled: PageOfFile(index),
            })
            .collect();
        Self { places }
    }

    /// How many pages are open.
    pub(crate) fn len(&self) -> usize {
        self.places.len()
    }

    /// Every place, in order.
    pub(crate) fn places(&self) -> &[Placed] {
        &self.places
    }

    /// Where `source` stands.
    pub(crate) fn place_of(&self, source: PageSource) -> Option<usize> {
        self.places.iter().position(|place| place.source == source)
    }

    /// Whether `source` is a page of what is open.
    pub(crate) fn holds(&self, source: PageSource) -> bool {
        self.place_of(source).is_some()
    }

    /// Puts an added page behind the last one, numbered `labelled` for its label.
    pub(crate) fn push(&mut self, added: usize, labelled: usize) {
        self.places.push(Placed {
            source: PageSource::Added(added),
            turned: 0,
            labelled: PageOfFile(labelled),
        });
    }

    /// Puts the added page `copy` behind `original`, turned no further than its own dictionary says.
    pub(crate) fn duplicate(&mut self, original: PageSource, copy: usize) {
        let Some(at) = self.place_of(original) else {
            return;
        };
        let Some(labelled) = self.places.get(at).map(|place| place.labelled) else {
            return;
        };
        self.places.insert(
            at.saturating_add(1),
            Placed {
                source: PageSource::Added(copy),
                turned: 0,
                labelled,
            },
        );
    }

    /// Takes `pages` out.
    pub(crate) fn delete(&mut self, pages: &[PageSource]) {
        self.places.retain(|place| !pages.contains(&place.source));
    }

    /// Turns `pages` clockwise by `quarters`.
    pub(crate) fn turn(&mut self, pages: &[PageSource], quarters: u8) {
        for place in &mut self.places {
            if pages.contains(&place.source) {
                // Both below four, so the sum is.
                place.turned = (place.turned % 4).saturating_add(quarters % 4) % 4;
            }
        }
    }

    /// Puts `pages` before `before`, in the order they stand in, or behind the last. Before one of
    /// themselves is before the next page that stays.
    pub(crate) fn put_before(&mut self, pages: &[PageSource], before: Option<PageSource>) {
        let from = before.and_then(|before| self.place_of(before));
        let anchor = from.and_then(|from| {
            self.places
                .iter()
                .skip(from)
                .find(|place| !pages.contains(&place.source))
                .map(|place| place.source)
        });
        let (taken, mut rest): (Vec<Placed>, Vec<Placed>) = self
            .places
            .iter()
            .partition(|place| pages.contains(&place.source));
        let at = anchor
            .and_then(|anchor| rest.iter().position(|place| place.source == anchor))
            // not a repair: with no page to stand before, they go behind all of them.
            .unwrap_or(rest.len());
        rest.splice(at..at, taken);
        self.places = rest;
    }

    /// The labels of what is open (ISO 32000-2 §12.4.2), from `file`'s: a page keeps the one it has,
    /// but where the file's only count, and then they count on.
    pub(crate) fn labels(&self, file: &PageLabels) -> PageLabels {
        if file.only_count() {
            return file.clone();
        }
        file.over(self.places.iter().map(|place| place.labelled))
    }
}

#[cfg(test)]
mod tests {
    use super::{PageOfFile, PageOrder, PageSource};

    const fn file(index: usize) -> PageSource {
        PageSource::File(PageOfFile(index))
    }

    fn standing(order: &PageOrder) -> Vec<PageSource> {
        order.places().iter().map(|place| place.source).collect()
    }

    /// Pages moved together keep the order they stand in, wherever they came from.
    #[test]
    fn pages_move_together_in_their_order() {
        let mut order = PageOrder::of(5, 0);
        order.put_before(&[file(3), file(0)], Some(file(2)));
        assert_eq!(
            standing(&order),
            [file(1), file(0), file(3), file(2), file(4)]
        );
        order.put_before(&[file(1)], None);
        assert_eq!(standing(&order).last(), Some(&file(1)));
    }

    /// Before one of themselves is where they are, drawn together.
    #[test]
    fn pages_put_before_one_of_themselves_stay_before_the_next() {
        let mut order = PageOrder::of(4, 0);
        order.put_before(&[file(1), file(2)], Some(file(1)));
        assert_eq!(standing(&order), [file(0), file(1), file(2), file(3)]);
    }

    /// Table 31's `/Rotate` is a multiple of 90 and four quarters are none.
    #[test]
    fn four_quarter_turns_are_none() {
        let mut order = PageOrder::of(1, 0);
        for _ in 0..4 {
            order.turn(&[file(0)], 1);
        }
        assert_eq!(order, PageOrder::of(1, 0));
    }

    /// A duplicate stands behind its original and bears its label.
    #[test]
    fn a_duplicate_stands_behind_its_original() {
        let mut order = PageOrder::of(2, 0);
        order.duplicate(file(0), 0);
        assert_eq!(standing(&order), [file(0), PageSource::Added(0), file(1)]);
        assert_eq!(
            order.places().get(1).map(|place| place.labelled),
            Some(PageOfFile(0))
        );
    }
}
