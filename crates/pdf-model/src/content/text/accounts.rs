//! What a page's codes got out of each font, kept per font rather than per resource name.
//!
//! ISO 32000-2 §7.8.3 scopes a resource name to the dictionary that defines it, and §8.10.1 gives
//! a form `XObject` a resource dictionary of its own, so a page's `/F1` and a form's `/F1` are two
//! fonts as often as they are one. An account kept under the name adds the two together, and a
//! form's font that drew nothing then goes unsaid because the page's drew something (ADR 9712).

use std::collections::BTreeMap;

use super::Coverage;
use crate::content::font::FontOrigin;

/// One font's coverage, with the name the page's report calls the font by.
#[derive(Debug, Clone)]
struct Account {
    /// The name the first show through the font selected it by.
    name: String,
    /// What the page's codes got out of it.
    coverage: Coverage,
}

/// Every font the page has shown text through, and what its codes got out of each, by which font
/// of the file it is.
#[derive(Debug, Clone, Default)]
pub(in crate::content) struct FontAccounts(BTreeMap<FontOrigin, Account>);

impl FontAccounts {
    /// Whether no text has been shown through any font.
    pub(in crate::content) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The account of the font `origin` says was selected, opened under `name` where this is the
    /// first show through it.
    ///
    /// One lookup, whichever way the file states the font, and no allocation but where an account
    /// is opened: a page names two or three fonts and shows thousands of strings through them, and
    /// an allocation per string cost **2.2%** of interpretation on the specification's own page.
    pub(super) fn of(&mut self, origin: &FontOrigin, name: &str) -> &mut Coverage {
        &mut self
            .0
            .entry(origin.clone())
            .or_insert_with(|| Account {
                name: name.to_owned(),
                coverage: Coverage::default(),
            })
            .coverage
    }

    /// Every account with its font and the name its report uses, in the order of the names.
    ///
    /// Two fonts under one name keep the order of their objects, and two stated directly that of
    /// their digests, so that the page's reports come in an order the file alone decides.
    pub(in crate::content) fn into_named(self) -> Vec<(FontOrigin, String, Coverage)> {
        let mut named: Vec<(FontOrigin, String, Coverage)> = self
            .0
            .into_iter()
            .map(|(origin, account)| (origin, account.name, account.coverage))
            .collect();
        named.sort_by(|(_, one, _), (_, other, _)| one.cmp(other));
        named
    }
}

impl Coverage {
    /// Counts one code whose glyph the repair of `program` could not supply, with what the repair
    /// says of itself.
    pub(super) fn lose(&mut self, program: &pdf_font::LoadedFont) {
        self.empty = self.empty.saturating_add(1);
        self.lost = self.lost.saturating_add(1);
        if self.shortfall.is_none() {
            self.shortfall = program.repair_shortfall();
        }
    }

    /// Counts one code whose glyph the evaluator refused, keeping the first refusal's reason.
    pub(super) fn refuse(&mut self, refusal: pdf_font::OutlineRefused) {
        self.empty = self.empty.saturating_add(1);
        self.refused = self.refused.saturating_add(1);
        if self.refusal.is_none() {
            self.refusal = Some(refusal);
        }
    }

    /// Adds what one show string got out of the font to what the page has got out of it.
    pub(super) fn add(&mut self, counted: Self) {
        self.drawn = self.drawn.saturating_add(counted.drawn);
        self.empty = self.empty.saturating_add(counted.empty);
        self.uncovered = self.uncovered.saturating_add(counted.uncovered);
        self.unreached = self.unreached.saturating_add(counted.unreached);
        self.described_empty = self.described_empty.saturating_add(counted.described_empty);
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
        if self.outline_free.is_none() {
            self.outline_free = counted.outline_free;
        }
    }
}

#[cfg(test)]
pub(in crate::content) mod tests {
    //! Two fonts of one resource name are two accounts (ADR 9712).

    use std::cell::Cell;

    use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

    use super::{Coverage, FontAccounts, FontOrigin};
    use crate::content::font::FontKey;

    thread_local! {
        /// How often the entries of a font stated directly have been read, on this thread, to say
        /// which font it is.
        static READ: Cell<usize> = const { Cell::new(0) };
    }

    /// Counts one reading of such a font's entries.
    pub(in crate::content) fn read_stated_font() {
        READ.set(READ.get().saturating_add(1));
    }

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

    /// The font a resource dictionary states directly as `/F1`, called `base`.
    fn stated(base: &str) -> FontOrigin {
        let mut dictionary = Dictionary::new();
        dictionary.insert(
            Name::new(b"BaseFont".to_vec()),
            Object::Name(Name::new(base.as_bytes().to_vec())),
        );
        FontOrigin::stated("F1", &dictionary)
    }

    /// The counts of every account, with its name.
    fn accounts(accounts: FontAccounts) -> Vec<(String, u32, u32)> {
        accounts
            .into_named()
            .into_iter()
            .map(|(_, name, coverage)| (name, coverage.drawn, coverage.empty))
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
        let mut accounts = accounts(fonts);
        accounts.sort();
        assert_eq!(accounts, [("F1".to_owned(), 0, 2), ("F1".to_owned(), 5, 0)]);
    }

    /// CLAUDE.md principle 3's bound on a file's own sizes: which font a font stated directly is
    /// gets settled where the font is selected, so its entries are read as often as `Tf` selects it
    /// and not once more for each string shown through it (ADR 9925).
    #[test]
    fn a_font_stated_directly_is_read_where_it_is_selected_and_at_no_show() {
        for shows in [500, 1] {
            let content = format!("BT /F1 12 Tf 10 10 Td\n{}ET", "(a) Tj\n".repeat(shows));
            let body = format!(
                "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                 3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
                 /Resources << /Font << /F1 << /Type /Font /Subtype /Type1 \
                 /BaseFont /Helvetica >> >> >> >>\nendobj\n\
                 4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
                 trailer\n<< /Root 1 0 R >>\n%%EOF\n",
                content.len()
            );
            // No cross-reference table: §7.5.4's is rebuilt from the objects, which the count is
            // not about.
            let document = Document::open(body.into_bytes()).expect("the fixture opens");
            let page = crate::Pages::new(&document).get(0).expect("one page");
            READ.set(0);
            let shown = crate::interpret(&document, &page);
            assert_eq!(shown.text.matches('a').count(), shows);
            assert_eq!(READ.get(), 1, "{shows} strings shown under one Tf");
        }
    }
}
