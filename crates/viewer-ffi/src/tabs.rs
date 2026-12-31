//! The panels the header names, which are [`Tab::ALL`]'s but one (ADR 11481).
//!
//! `QUORRA_TAB_*` is a published list, so a panel keeps its number: they do not move with the order the
//! toolkit windows have, and the list of the comments, third there, is the last here (ADR 11422). The
//! list of every find has no number and no rows in the header, so a window of this library neither offers
//! its tab nor is told of it, and its row in the menu is dimmed for [`NO_FINDS`].

use viewer_host::Tab;

/// The panels in the order of `QUORRA_TAB_*`.
pub const TABS: [Tab; 7] = [
    Tab::Contents,
    Tab::Pages,
    Tab::Layers,
    Tab::Files,
    Tab::Articles,
    Tab::Document,
    Tab::Comments,
];

/// Where the panel of the document's own facts stands, which *Changes* is a part of.
pub(crate) const DOCUMENT: usize = 5;

/// Why the list of finds is not in a window of this library.
pub(crate) const NO_FINDS: &str = "This window does not list the places it finds. Find Next goes \
     from one to the next.";

/// The `QUORRA_TAB_*` of a panel, or nothing for one the header does not name.
#[must_use]
pub const fn number(tab: Tab) -> Option<usize> {
    match tab {
        Tab::Contents => Some(0),
        Tab::Pages => Some(1),
        Tab::Layers => Some(2),
        Tab::Files => Some(3),
        Tab::Articles => Some(4),
        Tab::Document => Some(DOCUMENT),
        Tab::Comments => Some(6),
        Tab::Finds => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{TABS, number};
    use viewer_host::Tab;

    /// Every panel but the list of the finds has the number its place in the list is.
    #[test]
    fn the_numbers_are_the_places() {
        for tab in Tab::ALL {
            assert_eq!(number(*tab), TABS.iter().position(|named| named == tab));
        }
        assert_eq!(number(Tab::Finds), None);
    }
}
