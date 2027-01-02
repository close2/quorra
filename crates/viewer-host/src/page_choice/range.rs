//! *Page Range…*: pages as a person types them.

use std::collections::BTreeSet;

use crate::list_dialogue::{Judged, ListAsked, ListRow, Role};

/// What was typed names a page that is not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchPages {
    /// The word of it that names none.
    word: String,
}

impl std::fmt::Display for NoSuchPages {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "There is no page “{}”.", self.word)
    }
}

/// The pages `typed` names of a document of `count`, where `labels` are their names in the order they stand
/// in: *iii-4, 7, 12-*, parted by commas, semicolons or spaces.
///
/// A word is the name the document gives a page (ISO 32000-2 §12.4.2) before it is a number: what stands
/// under the picture is what a person types. Where two pages have one name it is the first. A number without
/// such a page counts from the first page of the document. A dash without an end goes to the last page, and one
/// without a beginning starts at the first.
///
/// # Errors
///
/// The first word that names no page.
pub fn pages_of(
    typed: &str,
    labels: &[String],
    count: usize,
) -> Result<BTreeSet<usize>, NoSuchPages> {
    let one = |word: &str| {
        labels
            .iter()
            .take(count)
            .position(|label| label == word)
            .or_else(|| {
                let number: usize = word.parse().ok()?;
                number.checked_sub(1).filter(|page| *page < count)
            })
    };
    let last = count.saturating_sub(1);
    // Spaces round a dash part nothing.
    let mut together = typed.replace(['–', '—'], "-");
    for apart in [" -", "- "] {
        while together.contains(apart) {
            together = together.replace(apart, "-");
        }
    }
    let mut pages = BTreeSet::new();
    for word in together
        .split([',', ';', ' ', '\t', '\n'])
        .filter(|word| !word.is_empty())
    {
        if let Some(page) = one(word) {
            pages.insert(page);
            continue;
        }
        // A name may hold a dash itself, so every one of them may be the one that means *to*.
        let range = word.match_indices('-').find_map(|(at, _)| {
            let (from, to) = (word.get(..at)?, word.get(at.saturating_add(1)..)?);
            if from.is_empty() && to.is_empty() {
                return None;
            }
            let from = if from.is_empty() { 0 } else { one(from)? };
            let to = if to.is_empty() { last } else { one(to)? };
            Some((from, to))
        });
        let (from, to) = range.filter(|_| count > 0).ok_or_else(|| NoSuchPages {
            word: word.to_owned(),
        })?;
        pages.extend(super::between(from, to));
    }
    Ok(pages)
}

/// What a document calls its pages, and the dialogue that asks for some of them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PagesByName {
    labels: std::sync::Arc<[String]>,
}

impl PagesByName {
    /// Of a document whose pages are called `labels`, in the order they stand in.
    pub fn of(labels: impl Iterator<Item = String>) -> Self {
        Self {
            labels: labels.collect(),
        }
    }

    /// The pages `typed` names ([`pages_of`]).
    ///
    /// # Errors
    ///
    /// The first word that names no page.
    pub fn named(&self, typed: &str) -> Result<BTreeSet<usize>, NoSuchPages> {
        pages_of(typed, &self.labels, self.labels.len())
    }

    /// The dialogue.
    #[must_use]
    pub fn asked(&self) -> ListAsked {
        ListAsked {
            title: "Choose a Page Range".to_owned(),
            about: vec![
                "Type the pages as they are called under their pictures, for example 3-7, 12. A dash at the \
                 end goes to the last page."
                    .to_owned(),
            ],
            rows: vec![ListRow {
                title: "Pages".to_owned(),
                sentence: String::new(),
                role: Role::Line,
                further: false,
            }],
            go: "Choose".to_owned(),
            pages: Some(self.clone()),
            ..ListAsked::default()
        }
    }

    /// What is said under the line of `typed`, and whether it can be taken.
    #[must_use]
    pub fn judged(&self, typed: &str) -> Judged {
        match self.named(typed) {
            Ok(pages) if pages.is_empty() => Judged {
                says: String::new(),
                good: false,
            },
            Ok(pages) => Judged {
                says: super::pages_chosen(pages.len(), self.labels.len()),
                good: true,
            },
            Err(why) => Judged {
                says: why.to_string(),
                good: false,
            },
        }
    }
}
