//! What a page's codes got out of each font, kept per font rather than per resource name.
//!
//! ISO 32000-2 §7.8.3 scopes a resource name to the dictionary that defines it, and §8.10.1 gives
//! a form `XObject` a resource dictionary of its own, so a page's `/F1` and a form's `/F1` are two
//! fonts as often as they are one. An account kept under the name adds the two together, and a
//! form's font that drew nothing then goes unsaid because the page's drew something (ADR 9712).

use std::collections::BTreeMap;

use pdf_syntax::Dictionary;

use super::Coverage;
use crate::content::font::{FontKey, FontOrigin};

/// One font's coverage, with the name the page's report calls the font by.
#[derive(Debug, Clone)]
struct Account {
    /// The name the first show through the font selected it by.
    name: String,
    /// What the page's codes got out of it.
    coverage: Coverage,
}

/// Every font the page has shown text through, and what its codes got out of each.
#[derive(Debug, Clone, Default)]
pub(in crate::content) struct FontAccounts {
    /// Fonts the file states as objects, by the object, and the substitute for a null entry.
    keyed: BTreeMap<FontKey, Account>,
    /// Fonts a resource dictionary states directly, which have no identity but what they state:
    /// by name, and under one name by the dictionary.
    stated: BTreeMap<String, Vec<(Dictionary, Coverage)>>,
}

impl FontAccounts {
    /// Whether no text has been shown through any font.
    pub(in crate::content) fn is_empty(&self) -> bool {
        self.keyed.is_empty() && self.stated.is_empty()
    }

    /// The account of the font `origin` says was selected, opened under `name` where this is the
    /// first show through it.
    ///
    /// One lookup, and no allocation but where an account is opened: a page names two or three
    /// fonts and shows thousands of strings through them, and an allocation per string cost
    /// **2.2%** of interpretation on the specification's own page. A font stated directly is
    /// compared by its entries, which is slower and which no document of the corpus reaches
    /// (`Interpreter::load_font`).
    pub(super) fn of(&mut self, origin: &FontOrigin, name: &str) -> &mut Coverage {
        match origin {
            FontOrigin::Keyed(key) => {
                &mut self
                    .keyed
                    .entry(key.clone())
                    .or_insert_with(|| Account {
                        name: name.to_owned(),
                        coverage: Coverage::default(),
                    })
                    .coverage
            }
            FontOrigin::Stated(dictionary) => {
                let under_name = self.stated.entry(name.to_owned()).or_default();
                let known = under_name
                    .iter()
                    .position(|(stated, _)| stated == dictionary);
                let at = if let Some(at) = known {
                    at
                } else {
                    under_name.push((dictionary.clone(), Coverage::default()));
                    under_name.len().saturating_sub(1)
                };
                &mut under_name[at].1
            }
        }
    }

    /// Every account with the name its report uses, in the order of the names.
    ///
    /// Two fonts under one name keep the order of their objects, so that the page's reports come
    /// in an order the file alone decides.
    pub(in crate::content) fn into_named(self) -> Vec<(String, Coverage)> {
        let mut named: Vec<(String, Coverage)> = self
            .keyed
            .into_values()
            .map(|account| (account.name, account.coverage))
            .collect();
        for (name, fonts) in self.stated {
            named.extend(
                fonts
                    .into_iter()
                    .map(|(_, coverage)| (name.clone(), coverage)),
            );
        }
        named.sort_by(|(one, _), (other, _)| one.cmp(other));
        named
    }
}

impl Coverage {
    /// Adds what one show string got out of the font to what the page has got out of it.
    pub(super) fn add(&mut self, counted: Self) {
        self.drawn = self.drawn.saturating_add(counted.drawn);
        self.empty = self.empty.saturating_add(counted.empty);
        self.uncovered = self.uncovered.saturating_add(counted.uncovered);
        self.unreached = self.unreached.saturating_add(counted.unreached);
        self.lost = self.lost.saturating_add(counted.lost);
        self.refused = self.refused.saturating_add(counted.refused);
        self.both_flags |= counted.both_flags;
        if self.first_unreached.is_none() {
            self.first_unreached = counted.first_unreached;
        }
        if self.shortfall.is_none() {
            self.shortfall = counted.shortfall;
        }
        if self.refusal.is_none() {
            self.refusal = counted.refusal;
        }
        if self.cycle.is_none() {
            self.cycle = counted.cycle;
        }
        if self.outline_free.is_none() {
            self.outline_free = counted.outline_free;
        }
    }
}

#[cfg(test)]
mod tests {
    //! Two fonts of one resource name are two accounts (ADR 9712).

    use pdf_syntax::{Dictionary, Name, Object, ObjectId};

    use super::{Coverage, FontAccounts, FontKey, FontOrigin};

    /// A show string that drew `drawn` codes and found no outline for `empty`.
    fn counted(drawn: u32, empty: u32) -> Coverage {
        Coverage {
            drawn,
            empty,
            ..Coverage::default()
        }
    }

    /// The font object `number` states.
    fn object(number: u32) -> FontOrigin {
        FontOrigin::Keyed(FontKey::Referenced(ObjectId {
            number,
            generation: 0,
        }))
    }

    /// The font a resource dictionary states directly, called `base`.
    fn stated(base: &str) -> FontOrigin {
        let mut dictionary = Dictionary::new();
        dictionary.insert(
            Name::new(b"BaseFont".to_vec()),
            Object::Name(Name::new(base.as_bytes().to_vec())),
        );
        FontOrigin::Stated(dictionary)
    }

    /// The counts of every account, with its name.
    fn accounts(accounts: FontAccounts) -> Vec<(String, u32, u32)> {
        accounts
            .into_named()
            .into_iter()
            .map(|(name, coverage)| (name, coverage.drawn, coverage.empty))
            .collect()
    }

    /// §7.8.3 scopes the name to its dictionary, so what tells the two fonts apart is the object
    /// each names, and one object met under two names is one font.
    #[test]
    fn an_account_is_the_fonts_and_not_the_names() {
        let mut fonts = FontAccounts::default();
        assert!(fonts.is_empty());
        fonts.of(&object(5), "F1").add(counted(1, 0));
        fonts.of(&object(6), "F1").add(counted(0, 2));
        fonts.of(&object(6), "F0").add(counted(0, 3));
        assert!(!fonts.is_empty());
        assert_eq!(
            accounts(fonts),
            [("F1".to_owned(), 1, 0), ("F1".to_owned(), 0, 5)]
        );
    }

    /// A font stated directly is told apart by what it states.
    #[test]
    fn two_fonts_stated_directly_under_one_name_are_two_accounts() {
        let mut fonts = FontAccounts::default();
        fonts.of(&stated("One"), "F1").add(counted(1, 0));
        fonts.of(&stated("Two"), "F1").add(counted(0, 2));
        fonts.of(&stated("One"), "F1").add(counted(4, 0));
        assert_eq!(
            accounts(fonts),
            [("F1".to_owned(), 5, 0), ("F1".to_owned(), 0, 2)]
        );
    }
}
