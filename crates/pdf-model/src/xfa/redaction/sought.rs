//! The values a redaction removed, looked for in what it leaves.
//!
//! A value is restated where a text spells it as words of its own, letter case aside, and not where
//! it is the middle of a longer word. Each value is filed under its first word, so a text is read
//! once however many values were removed.

use std::collections::HashMap;

use super::Removed;

/// One removed value.
struct Value<'f> {
    /// The value, in lower case.
    text: String,
    /// Where its first word starts in it.
    word: usize,
    /// The field it was removed from.
    field: &'f str,
}

/// The removed values, by the first word of each.
pub(super) struct Sought<'f> {
    by_word: HashMap<String, Vec<Value<'f>>>,
}

impl<'f> Sought<'f> {
    pub(super) fn new(removed: &'f [Removed]) -> Self {
        let mut by_word: HashMap<String, Vec<Value<'f>>> = HashMap::new();
        for entry in removed {
            for value in &entry.values {
                let text = value.to_lowercase();
                // `lines` keeps only a value that holds a letter or a digit, so there is one.
                let Some((word, first)) = words(&text).next() else {
                    continue;
                };
                let first = first.to_owned();
                let filed = by_word.entry(first).or_default();
                if filed.iter().all(|other| other.text != text) {
                    filed.push(Value {
                        text,
                        word,
                        field: &entry.field,
                    });
                }
            }
        }
        Self { by_word }
    }

    /// The field whose removed value `text` restates, where it restates one.
    pub(super) fn held(&self, text: &str) -> Option<&'f str> {
        if self.by_word.is_empty() || text.trim().is_empty() {
            return None;
        }
        let text = text.to_lowercase();
        words(&text).find_map(|(at, word)| {
            self.by_word
                .get(word)?
                .iter()
                .find(|value| {
                    at.checked_sub(value.word)
                        .and_then(|start| text.get(start..))
                        .and_then(|from| from.strip_prefix(value.text.as_str()))
                        .is_some_and(|after| !after.starts_with(char::is_alphanumeric))
                })
                .map(|value| value.field)
        })
    }
}

/// The runs of letters and digits of `text`, each with where it starts.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let start = rest.find(char::is_alphanumeric)?;
        let (_, from) = rest.split_at(start);
        let end = from
            .find(|character: char| !character.is_alphanumeric())
            // not a repair: the last word ends where the text does.
            .unwrap_or(from.len());
        let (word, after) = from.split_at(end);
        // `from` is a tail of `text`, so this is where it starts.
        let at = text.len().saturating_sub(from.len());
        rest = after;
        Some((at, word))
    })
}

#[cfg(test)]
mod tests {
    use super::super::Removed;
    use super::Sought;

    #[test]
    fn a_value_is_found_as_words_of_its_own() {
        let removed = [
            Removed {
                field: "a".to_owned(),
                values: vec!["-5 Main St.".to_owned(), "Jo".to_owned()],
            },
            Removed {
                field: "b".to_owned(),
                values: vec!["Jo Smith".to_owned()],
            },
        ];
        let sought = Sought::new(&removed);
        assert_eq!(sought.held("at -5 main st., flat 2"), Some("a"));
        assert_eq!(sought.held("at 5 Main St."), None);
        assert_eq!(sought.held("JO"), Some("a"));
        assert_eq!(sought.held("Joan, Banjo"), None);
        assert_eq!(sought.held("x"), None);
    }
}
