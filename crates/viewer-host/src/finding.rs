//! A search through the document: the command a find bar sends, and the sentence each step of it
//! says (ADR 5069).
//!
//! The search itself is `viewer-core`'s plan ([`viewer_core::Command::Find`]), a page at a time,
//! and it crosses a confined worker's pipe as any command does. What a window adds is a needle, a
//! direction and a sentence per [`viewer_core::Event::Searched`] — the same in every window, so it
//! is written here once rather than once per window, which is where two windows stop agreeing.

use viewer_core::{Command, Find, FindDirection, Found};

/// The command that starts a search for `needle`, or nothing where the needle is empty.
#[must_use]
pub fn start(needle: &str, backward: bool) -> Option<Command> {
    if needle.is_empty() {
        return None;
    }
    Some(Command::Find(Find::Start {
        needle: needle.to_owned(),
        direction: if backward {
            FindDirection::Backward
        } else {
            FindDirection::Forward
        },
    }))
}

/// The search one document has running, as its window counts it.
///
/// **A document's and not a window's**, because the plan it counts is the document's: `viewer-core`
/// answers [`viewer_core::Find::Continue`] for the document in front, so a count left in a window's
/// own fields would ask a tab that has no plan for steps that never come, for ever. It waits
/// with its tab and goes on when the tab comes back (ADR 9765).
///
/// It keeps its own needle, because the bar's text may be typed over while the pages are read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    /// What is looked for; empty for Annex O's `search`, whose words are the core's.
    needle: String,
    /// How many pages are still to be read, zero when there are none.
    pages_left: usize,
}

impl Search {
    /// The search for `needle` that [`start`]'s command begins, before its first step has answered.
    #[must_use]
    pub fn of(needle: &str) -> Self {
        Self {
            needle: needle.to_owned(),
            pages_left: 0,
        }
    }

    /// A step has answered, with this many pages left to read.
    pub const fn heard(&mut self, remaining: usize) {
        self.pages_left = remaining;
    }

    /// Whether pages are left to read, which is when a window asks for the next step.
    #[must_use]
    pub const fn runs(&self) -> bool {
        self.pages_left > 0
    }

    /// What is looked for.
    #[must_use]
    pub fn needle(&self) -> &str {
        &self.needle
    }
}

/// The steps of a search in a window whose document a confined worker reads: which of the worker's
/// answers are steps of a search somebody began, so that only those are followed by the next.
///
/// An honest plan reads a page a step, so what is left falls at every one; it rises only where a
/// search begins, which the person does, or the fragment a document was opened at (Annex O's
/// `search`). A step past either answers nothing, and a window that went on after it would be kept
/// asking by the worker for as long as the worker liked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Steps {
    /// How many pages the search still has to read.
    left: usize,
    /// Whether a search has begun whose first step has not answered.
    begun: bool,
}

impl Steps {
    /// A search begins, or a document opens that may begin one.
    pub const fn begins(&mut self) {
        self.begun = true;
    }

    /// The search ends, answering whether it was running.
    pub const fn ends(&mut self) -> bool {
        self.begun = false;
        std::mem::replace(&mut self.left, 0) > 0
    }

    /// A step has answered with `remaining` pages to read; answers whether it is one of a search
    /// that was begun. The first is held to the most pages a document has, and the origin's page is
    /// read twice.
    pub const fn heard(&mut self, remaining: usize) -> bool {
        let next = remaining < self.left;
        let first = self.begun && remaining <= pdf_model::page::MOST_PAGES.saturating_add(1);
        if !next {
            self.begun = false;
        }
        self.left = if next || first { remaining } else { 0 };
        next || first
    }

    /// Whether pages are left to read, which is when a window asks for the next step.
    #[must_use]
    pub const fn runs(&self) -> bool {
        self.left > 0
    }
}

/// What a window says where the process that read a document went while a search was reading it: the
/// plan went with it, and the process started in its place has none to go on with. Not started
/// again by itself, because the page it was reading may be what ended the first.
pub const CUT_SHORT: &str =
    "the search ended with the process that was reading the document; search again to go on";

/// What a step of the search for `needle` says: where it found the needle, that the document does
/// not hold it, or how many pages are left to read.
///
/// An empty needle is Annex O's `search`, which a document's address began and whose words stay
/// with the core, so the sentence says where they came from.
#[must_use]
pub fn searched(needle: &str, found: Option<&Found>, remaining: usize, wrapped: bool) -> String {
    let named = if needle.is_empty() {
        "what the document's address searches for".to_owned()
    } else {
        format!("{needle:?}")
    };
    match found {
        Some(found) => format!(
            "found {named} on page {}{}",
            found.page.saturating_add(1),
            if wrapped { " (wrapped)" } else { "" }
        ),
        None if remaining == 0 => format!("{named} is not in this document"),
        None => format!("searching for {named}: {remaining} page(s) left"),
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, Find, FindDirection, Found};

    use super::{Search, Steps, searched, start};

    /// A worker's step is followed by the next only in a search that was begun, and only while what
    /// is left falls: one unasked, one that stays where it is and one past any document's pages go
    /// no further.
    #[test]
    fn only_a_search_that_was_begun_goes_on() {
        let mut steps = Steps::default();
        assert!(!steps.heard(1), "nobody began one");
        assert!(!steps.runs());
        steps.begins();
        assert!(steps.heard(3) && steps.heard(2) && steps.runs());
        assert!(!steps.heard(2), "no page was read");
        assert!(!steps.runs());
        steps.begins();
        assert!(!steps.heard(usize::MAX), "no document has as many pages");
        // Typed again while the first search's step is out: its answer comes first.
        steps.begins();
        assert!(steps.heard(5));
        steps.begins();
        assert!(steps.heard(4) && steps.heard(5) && steps.heard(4));
        assert!(steps.heard(0) && !steps.runs() && !steps.ends());
    }

    /// An empty needle starts nothing; a needle starts a search the way the bar points.
    #[test]
    fn a_needle_starts_a_search_and_an_empty_one_does_not() {
        assert!(start("", false).is_none());
        assert!(matches!(
            start("word", true),
            Some(Command::Find(Find::Start { needle, direction: FindDirection::Backward }))
                if needle == "word"
        ));
    }

    /// The three things a step can say, page numbers counted from one.
    #[test]
    fn each_step_says_where_it_is() {
        let found = Found {
            page: 2,
            range: (0, 4),
        };
        assert_eq!(
            searched("word", Some(&found), 0, true),
            "found \"word\" on page 3 (wrapped)"
        );
        assert_eq!(
            searched("word", None, 0, false),
            "\"word\" is not in this document"
        );
        assert_eq!(
            searched("word", None, 7, false),
            "searching for \"word\": 7 page(s) left"
        );
    }

    /// Annex O's `search` runs under no needle of the window's, and its sentence says so rather
    /// than naming an empty string.
    #[test]
    fn a_search_the_address_asked_for_is_named_as_one() {
        assert_eq!(
            searched("", None, 0, false),
            "what the document's address searches for is not in this document"
        );
    }

    /// A search asks for steps from the first answer that leaves pages to the one that leaves none.
    #[test]
    fn a_search_runs_while_its_steps_leave_pages() {
        let mut search = Search::of("word");
        assert!(!search.runs(), "nothing has answered yet");
        search.heard(3);
        assert!(search.runs());
        search.heard(0);
        assert!(!search.runs());
        assert_eq!(search.needle(), "word");
    }
}
