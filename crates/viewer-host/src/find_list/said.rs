//! What the search says: the number in the bar, the lines over and under the list, and its rows.

use viewer_core::{Around, Query, Unsearched};

use super::{FindList, MOST_FINDS, Shown};
use crate::answering::Answering;

/// What the switch for whole words is called.
pub const WHOLE_WORDS: &str = "Whole words";

/// What it does.
pub const WHOLE_WORDS_TIP: &str = "Finds the word only where it stands by itself, not inside a longer \
                                   one.";

/// What the switch for capitals is called.
pub const SAME_CAPITALS: &str = "Same capitals";

/// What it does.
pub const SAME_CAPITALS_TIP: &str = "Finds the word only with the same capital and small letters as \
                                     you typed.";

/// What the button that opens the list is called.
pub const LIST: &str = "List";

/// What it does.
pub const LIST_TIP: &str = "Lists every place, page by page, with the words around it.";

/// What the list says while nothing is looked for.
pub const NOTHING_ASKED: &str =
    "Type a word in the find bar, and every place of it is listed here.";

/// What it says in a window whose viewer runs confined, which has no reading of the words on its wire.
pub const CONFINED: &str = "The list of finds is not available in a confined window.";

/// Why the switches do nothing where the words of the pages are in another process.
pub const CONFINED_SWITCHES: &str = "Not available in a confined window.";

/// Page `page`, as a person calls it.
pub(super) fn page(viewer: &dyn Answering, page: usize) -> String {
    match viewer.query(Query::PageLabel(page)) {
        viewer_core::Answer::Label(label) => crate::noting::reading::name(Some(&label)),
        _ => format!("Page {}", page.saturating_add(1)),
    }
}

/// A find among its words, less the characters that would hide or turn what follows them.
pub(super) fn shown(page: &str, around: &Around) -> Shown {
    let plain = |text: &str| -> String {
        text.chars()
            .filter(|&letter| !crate::untrusted::escaped(letter))
            .collect()
    };
    let (before, found, after) = (
        plain(&around.before),
        plain(&around.found),
        plain(&around.after),
    );
    Shown {
        spoken: format!("{page}: {before}{found}{after}"),
        before,
        found,
        after,
    }
}

/// `many` of something.
fn counted(many: usize, one: &str, more: &str) -> String {
    match many {
        1 => format!("1 {one}"),
        many => format!("{many} {more}"),
    }
}

impl FindList {
    /// What stands beside the words in the bar: *3 of 41*, *3 of at least 17* while pages are read, or
    /// that there is none, which is never said of a document with pages that cannot be searched without
    /// saying so. Empty for a bar with nothing in it.
    #[must_use]
    pub fn beside_the_words(&self) -> String {
        if self.words.is_empty() {
            return String::new();
        }
        if self.refused {
            return "Not counted".to_owned();
        }
        let many = self.many();
        match (self.standing(), many) {
            (_, 0) if !self.done => "Looking\u{2026}".to_owned(),
            (_, 0) => match self.unsearched_pages() {
                0 => "Not in this document".to_owned(),
                pages => format!(
                    "Not found, but {} cannot be searched",
                    counted(pages, "page", "pages")
                ),
            },
            (Some(at), many) if self.done => format!("{at} of {many}"),
            (Some(at), many) => format!("{at} of at least {many}"),
            (None, many) if self.done => format!("{many} found"),
            (None, many) => format!("at least {many}"),
        }
    }

    /// The line over the list: what was looked for, how often it is there, and how far the reading is.
    #[must_use]
    pub fn status(&self) -> String {
        if self.words.is_empty() {
            return NOTHING_ASKED.to_owned();
        }
        let on = self.pages.values().filter(|held| held.many > 0).count();
        let mut said = match (self.many(), self.done) {
            (0, false) => "Nothing yet".to_owned(),
            (0, true) => "Not found".to_owned(),
            (many, done) => format!(
                "{}{} on {}",
                if done { "" } else { "at least " },
                counted(many, "place", "places"),
                counted(on, "page", "pages")
            ),
        };
        if self.refused {
            said.push_str(". The rest could not be read");
        } else if !self.done {
            said = format!("{said}, {} of {} pages read", self.pages.len(), self.count);
        }
        if self.full {
            said = format!("{said}. The list shows the first {MOST_FINDS} it came to");
        }
        said
    }

    /// The line under the list: what could not be searched, and why. Empty where everything could.
    #[must_use]
    pub fn last_line(&self, viewer: &dyn Answering) -> String {
        let of = |why: Unsearched| {
            let mut pages = self
                .pages
                .iter()
                .filter(move |(_, held)| held.unsearched == Some(why))
                .map(|(page, _)| *page);
            let first = pages.next();
            first.map(|first| (first, pages.count().saturating_add(1)))
        };
        let mut said = Vec::new();
        if let Some((first, many)) = of(Unsearched::OnlyPictures) {
            let first = page(viewer, first);
            said.push(match many {
                1 => format!("{first} is only a picture: words on it cannot be found."),
                many => format!(
                    "{many} pages are only pictures, the first is {}: words on them cannot be found.",
                    small(&first)
                ),
            });
        }
        if let Some((first, many)) = of(Unsearched::NamelessLetters) {
            let first = page(viewer, first);
            said.push(match many {
                1 => format!(
                    "{first} has letters the file does not name: words in them cannot be found."
                ),
                many => format!(
                    "{many} pages have letters the file does not name, the first is {}: words in \
                     them cannot be found.",
                    small(&first)
                ),
            });
        }
        said.join(" ")
    }

    /// How many pages cannot be searched, or not all of.
    fn unsearched_pages(&self) -> usize {
        self.pages
            .values()
            .filter(|held| held.unsearched.is_some())
            .count()
    }
}

/// The name of a page inside a sentence.
fn small(page: &str) -> String {
    page.strip_prefix("Page ")
        .map_or_else(|| page.to_owned(), |number| format!("page {number}"))
}
