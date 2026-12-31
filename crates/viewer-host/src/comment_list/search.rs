//! What is typed over the list, and what it may go on as (ADR 11379).
//!
//! Plain words, each of which must be somewhere in the comment, its answers, the marked words or a
//! name; `by:Ada` or `by:"Ada Lovelace"`; `kind:highlight`; `is:open` and `is:done`,
//! neither of which is said of a place to be blacked out. All must hold.

use std::collections::BTreeMap;

use super::entry::{Entry, folded};

/// The most ways to go on that are offered at once.
const MOST_OFFERED: usize = 6;

/// A search as it is asked of each comment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Sought {
    words: Vec<String>,
    by: Vec<String>,
    kinds: Vec<String>,
    open: Option<bool>,
}

/// One way to go on with what is typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What it is called.
    pub label: String,
    /// What the line holds once it is taken.
    pub text: String,
}

/// `text` in its parts: apart at white space, but not within quotation marks, which are left out.
fn parts(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut quoted = false;
    for letter in text.chars() {
        match letter {
            '"' => quoted = !quoted,
            space if space.is_whitespace() && !quoted => {
                if !part.is_empty() {
                    parts.push(std::mem::take(&mut part));
                }
            }
            other => part.push(other),
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

impl Sought {
    pub(super) fn of(text: &str) -> Self {
        let mut sought = Self::default();
        for part in parts(&folded(text)) {
            match part.split_once(':') {
                // Half typed: it asks nothing yet, and the list does not jump about under the hand.
                Some(("by" | "kind" | "is", "")) => {}
                Some(("by", name)) => sought.by.push(name.to_owned()),
                Some(("kind", kind)) => sought.kinds.push(kind.to_owned()),
                Some(("is", "open")) => sought.open = Some(true),
                Some(("is", "done")) => sought.open = Some(false),
                _ => sought.words.push(part),
            }
        }
        sought
    }

    /// Whether it asks for nothing, so that every comment is shown.
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether `entry` is what is looked for.
    pub(super) fn finds(&self, entry: &Entry) -> bool {
        self.open
            .is_none_or(|open| !entry.to_black_out && open == entry.open)
            && self.words.iter().all(|word| entry.sought.contains(word))
            && self.by.iter().all(|by| folded(&entry.who).contains(by))
            && self
                .kinds
                .iter()
                .all(|kind| folded(entry.kind).starts_with(kind.as_str()))
    }
}

/// How `text` may go on, from the names and the kinds there are: what its last word begins, or with
/// nothing typed the ones there are most of.
pub(super) fn offers<'a>(text: &str, entries: impl Iterator<Item = &'a Entry>) -> Vec<Offer> {
    let last = text
        .char_indices()
        .rfind(|(_, letter)| letter.is_whitespace())
        .map_or(0, |(at, space)| at.saturating_add(space.len_utf8()));
    let (before, word) = text.split_at_checked(last).unwrap_or((text, ""));
    let word = folded(word);
    // Quotation marks open: the name is being written out by hand.
    if text.matches('"').count() % 2 == 1 {
        return Vec::new();
    }
    let (asks, word) = match word.split_once(':') {
        Some((asks @ ("by" | "kind" | "is"), rest)) => (asks, rest.to_owned()),
        _ => ("", word),
    };
    // A comment on the way to its next word has nothing begun in it.
    if asks.is_empty() && word.is_empty() && !text.trim().is_empty() {
        return Vec::new();
    }
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries {
        for (counted, of) in [(&mut names, entry.who.as_str()), (&mut kinds, entry.kind)] {
            let many = counted.entry(of).or_default();
            *many = many.saturating_add(1);
        }
    }
    let begun = |of: &str| {
        folded(of)
            .split(|letter: char| !letter.is_alphanumeric())
            .any(|part| part.starts_with(&word))
            || folded(of).starts_with(&word)
    };
    let quoted = |of: &str| {
        if of.contains(char::is_whitespace) {
            format!("\"{of}\"")
        } else {
            of.to_owned()
        }
    };
    let most_first = |counted: BTreeMap<&str, usize>| {
        let mut most: Vec<(&str, usize)> = counted
            .into_iter()
            .filter(|(of, _)| !of.is_empty() && begun(of))
            .collect();
        most.sort_by_key(|(_, many)| std::cmp::Reverse(*many));
        most.into_iter()
            .map(|(of, _)| of.to_owned())
            .collect::<Vec<_>>()
    };
    let states = [("Not done yet", "open"), ("Done", "done")]
        .into_iter()
        .filter(|(_, is)| matches!(asks, "" | "is") && is.starts_with(&word))
        .map(|(label, is)| (label.to_owned(), format!("is:{is}")));
    let names = most_first(names)
        .into_iter()
        .filter(|_| matches!(asks, "" | "by"))
        .map(|name| {
            // A name's own quotation marks would end it early.
            let written = quoted(&name.replace('"', ""));
            (format!("By {name}"), format!("by:{written}"))
        });
    let kinds = most_first(kinds)
        .into_iter()
        .filter(|_| matches!(asks, "" | "kind"))
        .map(|kind| (kind.clone(), format!("kind:{}", quoted(&folded(&kind)))));
    states
        .chain(names.take(3))
        .chain(kinds)
        .take(MOST_OFFERED)
        .map(|(label, asked)| Offer {
            label,
            text: format!("{before}{asked} "),
        })
        .collect()
}
