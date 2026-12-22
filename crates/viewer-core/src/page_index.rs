//! One page's readback, put in the order its tree asks for it.
//!
//! Every element of a page is named, placed and laid into lines from the same lists — the codes
//! the page drew, §14.7.5.2's sequences, §14.9's substitutions, what §8.11 hid — and each of them
//! asks for the few entries its own content items mean. Everything here is worked out **once a
//! tree** and then looked up, because a list searched once an element costs their product, and a
//! page of small cells makes that product the time a screen reader waits (ADR 9760).

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::accessibility::Described;
use pdf_model::content::ContentIndex;
use pdf_syntax::ObjectId;

use crate::accessibility::Languages;
use crate::intervals::Intervals;
use crate::open::Readback;
use crate::select::{Glyphs, Hidden};

/// The lookups over one page's [`Readback`].
pub(crate) struct PageIndex<'a> {
    /// The page's text.
    pub(crate) text: &'a str,
    /// §14.7.5's content items, by what an element names them by.
    pub(crate) content: ContentIndex<'a>,
    /// The page's character codes, by where each reads back.
    pub(crate) glyphs: Glyphs<'a>,
    /// The bytes whose codes §8.11 hid, which no element speaks (ADR 7149).
    pub(crate) hidden: Hidden,
    /// The language §14.9.2.3 puts each byte in.
    pub(crate) languages: Languages,
    /// The objects the page does not show, which [`crate::accessibility::withhold_hidden`] reads:
    /// those §8.11 hid every time the page met them, and those the caller adds — an annotation
    /// §12.5.3's flags or a hide action keep off the screen, or one a person deleted (ADR 9757).
    pub(crate) withheld: BTreeSet<ObjectId>,
    /// §14.9's substitutions, in the order the interpreter recorded them.
    described: &'a [Described],
    /// Where each of those stands.
    described_at: Intervals,
    /// How many of the forms §8.11 skipped carry each identifier in a `BDC` of their own
    /// (ADR 7286).
    skipped: BTreeMap<i64, usize>,
}

impl<'a> PageIndex<'a> {
    /// The lookups over `readback`.
    pub(crate) fn of(readback: &'a Readback) -> Self {
        let mut skipped: BTreeMap<i64, usize> = BTreeMap::new();
        for mcid in readback.hidden_identifiers.values().flatten() {
            let count = skipped.entry(*mcid).or_default();
            *count = count.saturating_add(1);
        }
        Self {
            text: &readback.text,
            content: ContentIndex::of(&readback.marked, &readback.objects),
            glyphs: Glyphs::of(&readback.placed),
            hidden: Hidden::of(&readback.text, &readback.placed),
            languages: Languages::of(&readback.described),
            withheld: readback.hidden_objects.clone(),
            described: &readback.described,
            described_at: Intervals::of(readback.described.iter().map(|item| &item.range)),
            skipped,
        }
    }

    /// The substitutions stated over some of the bytes from `start` to `end`, in the order they
    /// were recorded, which is what [`pdf_model::accessibility::speech`] reads their nesting from.
    pub(crate) fn described(
        &self,
        start: usize,
        end: usize,
    ) -> impl Iterator<Item = &'a Described> {
        let described = self.described;
        self.described_at
            .touching(&(start..end))
            .into_iter()
            .filter_map(move |at| described.get(at))
    }

    /// How many of the forms §8.11 skipped carry this identifier.
    pub(crate) fn skipped_forms_carrying(&self, mcid: i64) -> usize {
        self.skipped.get(&mcid).copied().unwrap_or(0)
    }
}
