//! The panels the header names, which are [`Tab::ALL`]'s.
//!
//! `QUORRA_TAB_*` is a published list, so a panel keeps its number: they do not move with the order the
//! toolkit windows have, where the comments are third and the finds behind them, and here both are last
//! (ADRs 11422, 11513).

use viewer_host::Tab;

/// The panels in the order of `QUORRA_TAB_*`.
pub const TABS: [Tab; 8] = [
    Tab::Contents,
    Tab::Pages,
    Tab::Layers,
    Tab::Files,
    Tab::Articles,
    Tab::Document,
    Tab::Comments,
    Tab::Finds,
];

/// Where the panel of the document's own facts stands, which *Changes* is a part of.
pub(crate) const DOCUMENT: usize = 5;

/// The `QUORRA_TAB_*` of a panel.
#[must_use]
pub const fn number(tab: Tab) -> usize {
    match tab {
        Tab::Contents => 0,
        Tab::Pages => 1,
        Tab::Layers => 2,
        Tab::Files => 3,
        Tab::Articles => 4,
        Tab::Document => DOCUMENT,
        Tab::Comments => 6,
        Tab::Finds => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::{TABS, number};
    use viewer_host::Tab;

    /// Every panel has the number its place in the list is.
    #[test]
    fn the_numbers_are_the_places() {
        for tab in Tab::ALL {
            assert_eq!(
                Some(number(*tab)),
                TABS.iter().position(|named| named == tab)
            );
        }
    }
}
