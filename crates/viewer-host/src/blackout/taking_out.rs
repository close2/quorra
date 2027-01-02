//! What a person is told before what they marked is taken out into a new file (ADR 11451).

use viewer_core::MarkedPage;

use crate::clean::Copying;
use crate::list_dialogue::ListAsked;
use crate::locked::Told;

/// What the dialogue is called.
const TITLE: &str = "Take Out What Is Marked";

/// How many pages the dialogue names. The rest are counted.
const PAGES_NAMED: usize = 6;

/// The dialogue before the removal: where the marks are, and what the document is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakingOut {
    pages: Vec<MarkedPage>,
    told: Told,
    /// The name the new file has unless the person gives another.
    proposed: String,
}

impl TakingOut {
    /// The dialogue for a document called `name`, marked on `pages`; `None` where nothing is marked.
    #[must_use]
    pub fn of(pages: Vec<MarkedPage>, told: Told, path: &std::path::Path) -> Option<Self> {
        (!pages.is_empty()).then(|| Self {
            pages,
            told,
            proposed: Copying::BlackedOut.begins(path).1,
        })
    }

    /// The dialogue as a window shows it. It has no list: its button asks for the place.
    #[must_use]
    pub fn asked(&self) -> ListAsked {
        let mut about = vec![
            self.places(),
            "What stands there is removed and not only covered: letters, pictures and lines. Each place \
             then gets the colour you saw under the pointer."
                .to_owned(),
            "With it go the notes, links and fields that stand there, what a screen reader is told of \
             these places, the small pictures of these pages, and everything the file still holds of \
             earlier versions."
                .to_owned(),
            "The same words elsewhere stay, on other pages, in bookmarks, in the title or in attached \
             files. The new file is searched for them and you are told where they stand."
                .to_owned(),
        ];
        if self.told.signed {
            about.push(crate::clean::NO_SIGNATURES.to_owned());
        }
        if self.told.password {
            about.push("The password stays: the new file opens with the same one.".to_owned());
        }
        if self.told.unwished {
            about.push(crate::locked::UNWISHED.to_owned());
        }
        about.push(format!(
            "This document keeps everything, also the text under the marks. The new file is the one to \
             give away. It is called {} unless you name it otherwise.",
            self.proposed
        ));
        ListAsked {
            title: TITLE.to_owned(),
            about,
            rows: Vec::new(),
            go: crate::clean::GO.to_owned(),
            other: None,
            people: None,
            pages: None,
        }
    }

    /// How many places are marked and on which pages, those the file brought said apart.
    fn places(&self) -> String {
        let mine: usize = self.pages.iter().map(|page| page.mine).sum();
        let in_file: usize = self.pages.iter().map(|page| page.in_file).sum();
        let named: Vec<String> = self
            .pages
            .iter()
            .take(PAGES_NAMED)
            .map(|page| {
                format!(
                    "{} on page {}",
                    page.mine.saturating_add(page.in_file),
                    page.page.saturating_add(1)
                )
            })
            .collect();
        let places = |many: usize| match many {
            1 => "1 place is".to_owned(),
            many => format!("{many} places are"),
        };
        let mut said = format!(
            "{} marked: {}",
            places(mine.saturating_add(in_file)),
            named.join(", ")
        );
        match self.pages.len().saturating_sub(PAGES_NAMED) {
            0 => {}
            1 => said.push_str(", and more on 1 other page"),
            more => said.extend([", and more on ", &more.to_string(), " other pages"]),
        }
        said.push('.');
        match (mine, in_file) {
            (_, 0) => {}
            (0, _) => said.push_str(" This file brought the marks."),
            (_, 1) => said.push_str(" The file brought 1 of them."),
            (_, many) => said.extend([" The file brought ", &many.to_string(), " of them."]),
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use super::{MarkedPage, TakingOut, Told};

    const PLAIN: Told = Told {
        signed: false,
        password: false,
        unwished: false,
    };

    fn asked(pages: &[(usize, usize, usize)], told: Told) -> Vec<String> {
        let pages = pages
            .iter()
            .map(|&(page, mine, in_file)| MarkedPage {
                page,
                mine,
                in_file,
            })
            .collect();
        TakingOut::of(pages, told, std::path::Path::new("/home/ada/letter.pdf"))
            .expect("marks")
            .asked()
            .about
    }

    #[test]
    fn it_says_how_many_places_on_which_pages() {
        let first = |pages: &[_]| asked(pages, PLAIN).swap_remove(0);
        assert_eq!(first(&[(3, 1, 0)]), "1 place is marked: 1 on page 4.");
        assert_eq!(
            first(&[(0, 2, 1), (4, 1, 0)]),
            "4 places are marked: 3 on page 1, 1 on page 5. The file brought 1 of them."
        );
        assert_eq!(
            first(&[(0, 0, 2)]),
            "2 places are marked: 2 on page 1. This file brought the marks."
        );
        let many: Vec<_> = (0..9).map(|page| (page, 1, 0)).collect();
        assert!(first(&many).ends_with("1 on page 6, and more on 3 other pages."));
        assert_eq!(
            TakingOut::of(Vec::new(), PLAIN, std::path::Path::new("a.pdf")),
            None
        );
    }

    /// What will not hold is said where it is so and nowhere else, and the name is one beside the
    /// document and not its own.
    #[test]
    fn what_will_not_hold_is_said_beforehand() {
        let says = |told, words: &str| {
            asked(&[(0, 1, 0)], told)
                .iter()
                .any(|line| line.contains(words))
        };
        assert!(says(PLAIN, "letter.blacked-out.pdf"));
        assert!(!says(PLAIN, "Signatures"));
        assert!(!says(PLAIN, "password"));
        let told = Told {
            signed: true,
            password: true,
            unwished: true,
        };
        assert!(says(told, "no signatures"));
        assert!(says(told, "password stays"));
        assert!(says(told, "asks that nobody changes it"));
    }
}
