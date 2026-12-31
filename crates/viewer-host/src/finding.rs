//! A search through the document: the command a find bar sends, and the sentence each step of it
//! says (ADR 5069).
//!
//! The search itself is `viewer-core`'s plan ([`viewer_core::Command::Find`]), a page at a time,
//! and it crosses a confined worker's pipe as any command does. What a window adds is a needle, a
//! direction and a sentence per [`viewer_core::Event::Searched`] — the same in every window, so it
//! is written here once rather than once per window, which is where two windows stop agreeing.

use std::collections::VecDeque;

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
    /// Whether every page was read and none holds the words.
    nowhere: bool,
}

impl Search {
    /// The search for `needle` that [`start`]'s command begins, before its first step has answered.
    #[must_use]
    pub fn of(needle: &str) -> Self {
        Self {
            needle: needle.to_owned(),
            pages_left: 0,
            nowhere: false,
        }
    }

    /// A step has answered, with this many pages left to read.
    pub const fn heard(&mut self, remaining: usize) {
        self.pages_left = remaining;
    }

    /// The last page was read and the words are in none.
    pub const fn found_nowhere(&mut self) {
        self.nowhere = true;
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

/// The steps of the searches in a window whose document a confined worker reads: which of the worker's
/// answers is a step of which search, so that only a search somebody began is gone on with.
///
/// **An answer is known by the command it answers** (ADR 10556). `viewer-core` answers each
/// [`Find::Start`] once, and each [`Find::Continue`] of a plan that has pages left once, in the order
/// they were sent. So what is counted is what was sent ([`Self::sent`]), one exchange at a time: two
/// searches begun before the first has answered are two, each with its own words.
///
/// An honest plan reads a page a step, so what is left falls at every one. A step nobody asked for, or
/// one that leaves as much as before, is nothing: a window that went on after it would be kept asking by
/// the worker for as long as the worker liked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Steps {
    /// The search that has answered last, while it has pages left.
    running: Option<Search>,
    /// What the exchange that is out asks, in the order it asks it.
    asked: VecDeque<Asked>,
}

/// One answer a [`Steps`] waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    /// The first step of a search for these words.
    First(String),
    /// The next step of the search that runs.
    Next,
}

impl Steps {
    /// `commands` are what the exchange that goes out now carries.
    pub fn sent(&mut self, commands: &[Command]) {
        self.asked = commands
            .iter()
            .filter_map(|command| match command {
                Command::Find(Find::Start { needle, .. }) => Some(Asked::First(needle.clone())),
                Command::Find(Find::Continue) => Some(Asked::Next),
                _ => None,
            })
            .collect();
    }

    /// Another document has opened: a search of the one before is over, and this one may begin its own
    /// (Annex O's `search`), whose words stay with the core.
    pub fn opens(&mut self) {
        self.running = None;
        self.asked = VecDeque::from([Asked::First(String::new())]);
    }

    /// The searches end, answering whether one was running or had not answered yet. What was sent of
    /// them is still answered and is nothing to anybody.
    pub fn ends(&mut self) -> bool {
        let waited = self
            .asked
            .drain(..)
            .any(|asked| matches!(asked, Asked::First(needle) if !needle.is_empty()));
        self.running.take().is_some() || waited
    }

    /// A step has answered with `remaining` pages to read; answers what was looked for, or `None`
    /// where it is no step of a search that was begun. The first is held to the most pages a document
    /// has, and the origin's page is read twice.
    pub fn heard(&mut self, remaining: usize) -> Option<String> {
        let mut search = match self.asked.pop_front()? {
            Asked::First(needle) => {
                self.running = None;
                (remaining <= pdf_model::page::MOST_PAGES.saturating_add(1))
                    .then(|| Search::of(&needle))?
            }
            Asked::Next => self
                .running
                .take()
                .filter(|search| remaining < search.pages_left)?,
        };
        search.heard(remaining);
        let needle = search.needle.clone();
        self.running = Some(search).filter(Search::runs);
        Some(needle)
    }

    /// The whole exchange is read: answers whether the search that answered last has pages left, which
    /// is when a window asks for its next step. A next step that was asked for and has not come is one
    /// the worker has no plan for any more, and that search is over.
    pub fn answered(&mut self) -> bool {
        if self.asked.drain(..).any(|asked| asked == Asked::Next) {
            self.running = None;
        }
        self.runs()
    }

    /// Whether the search that answered last has pages left to read.
    #[must_use]
    pub const fn runs(&self) -> bool {
        self.running.is_some()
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
/// **It speaks of the document's text and not of the document**: a page that is only a picture holds
/// words nobody here can read, and this sentence is said by windows that do not know of one (ADR 11482).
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
        None if remaining == 0 => format!("{named} is not in this document's text"),
        None => format!("searching for {named}: {remaining} page(s) left"),
    }
}

/// What a find bar says beside the words `needle` typed into it: how many places on the page shown
/// hold them and which of those is marked, that the page or the document has none, or how far the
/// search has come. Empty for a bar with nothing in it.
///
/// `on_the_page` counts the occurrences on the page and `standing` is the marked one's place among
/// them, from 0. `page` is the page's place, from 0. `search` is the document's, whose words are
/// the ones last looked for.
///
/// For a window without [`crate::find_list`], which counts the document's: **the count here is the
/// page's**, since the pages after it are read only until one holds the words.
#[must_use]
pub fn beside_the_words(
    needle: &str,
    page: usize,
    (on_the_page, standing): (usize, Option<usize>),
    search: &Search,
) -> String {
    if needle.is_empty() {
        return String::new();
    }
    let page = page.saturating_add(1);
    let searched = search.needle() == needle;
    if searched && search.runs() {
        return format!("Looking, {} page(s) left", search.pages_left);
    }
    match (on_the_page, standing) {
        (0, _) if searched && search.nowhere => "Not in this document's text".to_owned(),
        (0, _) => format!("Not on page {page}. Enter looks further"),
        (of, Some(at)) => format!("{} of {of} on page {page}", at.saturating_add(1)),
        (of, None) => format!("{of} on page {page}"),
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::{Command, Find, FindDirection, Found};

    use super::{Search, Steps, beside_the_words, searched, start};

    /// The bar's sentence says a count only of what was counted, and says nothing found plainly.
    #[test]
    fn a_bar_says_how_many_and_which_and_that_there_is_none() {
        let mut search = Search::of("word");
        let said = |search: &Search, counted| beside_the_words("word", 11, counted, search);
        assert_eq!(said(&search, (7, Some(2))), "3 of 7 on page 12");
        assert_eq!(said(&search, (7, None)), "7 on page 12");
        assert_eq!(
            said(&search, (0, None)),
            "Not on page 12. Enter looks further",
            "found elsewhere, and the person turned to a page without it"
        );
        search.heard(40);
        assert_eq!(said(&search, (0, None)), "Looking, 40 page(s) left");
        search.heard(0);
        search.found_nowhere();
        assert_eq!(said(&search, (0, None)), "Not in this document's text");
        let other = Search::of("another");
        assert_eq!(
            said(&other, (0, None)),
            "Not on page 12. Enter looks further"
        );
        assert_eq!(beside_the_words("", 0, (0, None), &other), "");
    }

    /// The command that begins a search for `needle`.
    fn begin(needle: &str) -> Command {
        start(needle, false).expect("a needle that is not empty")
    }

    /// What `steps` heard was looked for.
    fn heard(steps: &mut Steps, remaining: usize) -> Option<&'static str> {
        match steps.heard(remaining).as_deref() {
            Some("one") => Some("one"),
            Some("two") => Some("two"),
            Some("") => Some(""),
            _ => None,
        }
    }

    /// A worker's step is followed by the next only in a search that was begun, and only while what
    /// is left falls: one unasked, one that stays where it is and one past any document's pages go
    /// no further.
    #[test]
    fn only_a_search_that_was_begun_goes_on() {
        let next = [Command::Find(Find::Continue)];
        let mut steps = Steps::default();
        assert_eq!(heard(&mut steps, 1), None, "nobody began one");
        steps.sent(&[Command::Save]);
        assert_eq!(heard(&mut steps, 1), None, "nor with this");
        steps.sent(&[begin("one")]);
        assert_eq!(heard(&mut steps, 3), Some("one"));
        assert!(steps.runs());
        assert_eq!(heard(&mut steps, 2), None, "one command, one answer");
        assert!(steps.runs(), "and it spoils nothing");
        steps.sent(&next);
        assert_eq!(heard(&mut steps, 2), Some("one"));
        steps.sent(&next);
        assert_eq!(heard(&mut steps, 2), None, "no page was read");
        assert!(!steps.runs());
        steps.sent(&[begin("one")]);
        assert_eq!(heard(&mut steps, usize::MAX), None, "no such document");
        assert!(!steps.runs());
    }

    /// Finding 3404-C02. Enter twice, before the first has answered: found on this page and then four
    /// pages to read, and as many left twice over. Each is heard, and the second goes on.
    #[test]
    fn a_search_begun_before_the_first_answers_is_heard() {
        for (first, second) in [(0, 4), (99, 99), (2, 0)] {
            let mut steps = Steps::default();
            steps.sent(&[begin("one"), begin("two")]);
            assert_eq!(heard(&mut steps, first), Some("one"));
            assert_eq!(heard(&mut steps, second), Some("two"));
            assert_eq!(steps.runs(), second > 0);
        }
    }

    /// A new word typed while a step of the first search is out: the step is the old word's, and what
    /// follows the new one's.
    #[test]
    fn a_new_word_during_a_search_is_not_the_old_one() {
        let mut steps = Steps::default();
        steps.sent(&[begin("one")]);
        assert_eq!(heard(&mut steps, 9), Some("one"));
        steps.sent(&[Command::Find(Find::Continue), begin("two")]);
        assert_eq!(heard(&mut steps, 8), Some("one"));
        assert_eq!(heard(&mut steps, 9), Some("two"));
        steps.sent(&[Command::Find(Find::Continue)]);
        assert_eq!(heard(&mut steps, 8), Some("two"));
        assert!(steps.answered());
        // A worker with no plan answers nothing, and is not asked for ever.
        steps.sent(&[Command::Find(Find::Continue)]);
        assert!(!steps.answered());
    }

    /// The bar closed while a step is out: the step is nobody's, and uses up nothing of the next
    /// search. A search that ends before its first answer was one all the same.
    #[test]
    fn a_step_of_a_search_that_ended_is_not_the_next_ones() {
        let mut steps = Steps::default();
        steps.sent(&[begin("one")]);
        assert!(steps.ends(), "it had not answered");
        assert_eq!(heard(&mut steps, 5), None);
        steps.sent(&[begin("two")]);
        assert_eq!(heard(&mut steps, 5), Some("two"));
        assert!(steps.ends() && !steps.ends());
    }

    /// Annex O's `search` begins as a document opens, or does not: then nothing was cut short.
    #[test]
    fn a_document_that_opens_may_begin_one_search() {
        let mut steps = Steps::default();
        steps.opens();
        assert_eq!(heard(&mut steps, 5), Some(""));
        assert_eq!(heard(&mut steps, 4), None);
        steps.opens();
        assert!(!steps.ends());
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
            "\"word\" is not in this document's text"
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
            "what the document's address searches for is not in this document's text"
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
