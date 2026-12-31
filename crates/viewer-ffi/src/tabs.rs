//! The panels the header names, which are fewer than [`Tab::ALL`]'s (ADR 11378).
//!
//! The lists of every comment and of every find have no `QUORRA_TAB_*` and no rows in the header, so a
//! window of this library neither offers their tabs nor is told of them, and their rows in the menu are
//! dimmed for [`NO_LIST`] and [`NO_FINDS`]. The numbers here are the header's own and do not move with the toolkit windows' order.

use viewer_host::Tab;

/// The panels in the order of `QUORRA_TAB_*`.
pub const TABS: [Tab; 6] = [
    Tab::Contents,
    Tab::Pages,
    Tab::Layers,
    Tab::Files,
    Tab::Articles,
    Tab::Document,
];

/// Where the panel of the document's own facts stands, which *Changes* is a part of.
pub(crate) const DOCUMENT: usize = 5;

/// Why the list of every comment is not in a window of this library.
pub(crate) const NO_LIST: &str = "This window does not list the comments. Each note opens in its \
     own window on the page.";

/// Why the list of finds is not in a window of this library either.
pub(crate) const NO_FINDS: &str = "This window does not list the places it finds. Find Next goes \
     from one to the next.";

/// The `QUORRA_TAB_*` of a panel, or nothing for one the header does not name.
#[must_use]
pub const fn number(tab: Tab) -> Option<usize> {
    match tab {
        Tab::Contents => Some(0),
        Tab::Pages => Some(1),
        Tab::Comments | Tab::Finds => None,
        Tab::Layers => Some(2),
        Tab::Files => Some(3),
        Tab::Articles => Some(4),
        Tab::Document => Some(DOCUMENT),
    }
}

#[cfg(test)]
mod tests {
    use super::{TABS, number};
    use viewer_host::Tab;

    /// Every panel but the lists of the comments and of the finds has the number its place in the list is.
    #[test]
    fn the_numbers_are_the_places() {
        for tab in Tab::ALL {
            assert_eq!(number(*tab), TABS.iter().position(|named| named == tab));
        }
        assert_eq!(number(Tab::Comments), None);
        assert_eq!(number(Tab::Finds), None);
    }
}
