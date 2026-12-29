//! Moving between ISO 32000-2 Table 29's six arrangements, which is a host's job and not a clause's.
//!
//! §7.7.2's `/PageLayout` row states the layout that "shall be used when the document is opened"
//! and names six values; it says nothing whatever about a reader changing their mind afterwards.
//! So an *order* over the six is a user interface — this project's choice, written down as one —
//! and `viewer_core::Command::Layout` is how a host says which one the reader has moved to.
//!
//! **It is here because three hosts want the same function**, and three copies of it are three
//! chances to disagree. Which key cycles is a toolkit's — a `gdk::Key`, a `Qt::Key`, a
//! `winit::keyboard::Key::Character` — and *what the next arrangement is* is not, which is this
//! crate's whole test for what belongs in it (ADR 0246).

use pdf_model::viewer_preferences::PageLayout;

/// The next of Table 29's six arrangements, in the order the table itself states them.
///
/// A cycle rather than a list with an end, so that one key reaches all six and the sixth press
/// returns to where it started. Table 29 prints them `SinglePage`, `OneColumn`, `TwoColumnLeft`,
/// `TwoColumnRight`, `TwoPageLeft`, `TwoPageRight`, and following the table's own order is the
/// one choice here that is not arbitrary.
#[must_use]
pub const fn next_layout(layout: PageLayout) -> PageLayout {
    match layout {
        PageLayout::SinglePage => PageLayout::OneColumn,
        PageLayout::OneColumn => PageLayout::TwoColumnLeft,
        PageLayout::TwoColumnLeft => PageLayout::TwoColumnRight,
        PageLayout::TwoColumnRight => PageLayout::TwoPageLeft,
        PageLayout::TwoPageLeft => PageLayout::TwoPageRight,
        PageLayout::TwoPageRight => PageLayout::SinglePage,
    }
}

/// The place of an arrangement in Table 29's order, for a caller that numbers them.
#[must_use]
pub const fn layout_index(layout: PageLayout) -> usize {
    match layout {
        PageLayout::SinglePage => 0,
        PageLayout::OneColumn => 1,
        PageLayout::TwoColumnLeft => 2,
        PageLayout::TwoColumnRight => 3,
        PageLayout::TwoPageLeft => 4,
        PageLayout::TwoPageRight => 5,
    }
}

/// What a person calls an arrangement: the label of its menu entry, in every window.
#[must_use]
pub const fn layout_name(layout: PageLayout) -> &'static str {
    match layout {
        PageLayout::SinglePage => "Single Page",
        PageLayout::OneColumn => "Continuous",
        PageLayout::TwoPageLeft => "Two Pages",
        PageLayout::TwoColumnLeft => "Two Pages, Continuous",
        PageLayout::TwoPageRight => "Two Pages, Cover Alone",
        PageLayout::TwoColumnRight => "Two Pages, Cover Alone, Continuous",
    }
}

/// What a window says when the arrangement changes, which a short document does not show by itself.
#[must_use]
pub fn layout_note(layout: PageLayout) -> String {
    format!("Page Layout: {}", layout_name(layout))
}

#[cfg(test)]
mod tests {
    use pdf_model::viewer_preferences::PageLayout;

    use super::next_layout;

    /// Six presses reach all six and come back, which is what makes one key enough.
    #[test]
    fn the_cycle_visits_every_arrangement_once_and_returns() {
        let mut seen = Vec::new();
        let mut layout = PageLayout::SinglePage;
        for place in 0..6 {
            assert_eq!(super::layout_index(layout), place);
            seen.push(layout);
            layout = next_layout(layout);
        }
        assert_eq!(layout, PageLayout::SinglePage, "the sixth press comes home");
        assert_eq!(
            seen,
            vec![
                PageLayout::SinglePage,
                PageLayout::OneColumn,
                PageLayout::TwoColumnLeft,
                PageLayout::TwoColumnRight,
                PageLayout::TwoPageLeft,
                PageLayout::TwoPageRight,
            ],
            "Table 29's own order"
        );
    }
}
