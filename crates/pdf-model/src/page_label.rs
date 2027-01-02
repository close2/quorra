//! ISO 32000-2 §12.4.2's page labels.
//!
//! A page has an *index*, which is its position and always runs from zero, and it may also
//! have a *label*, which is what a reader sees beside it. The clause keeps them apart in as
//! many words:
//!
//! > Page labels and page indices need not coincide: the indices shall be fixed, running
//! > consecutively through the document starting from 0 for the first page, but the labels
//! > may be specified in any way that is appropriate for the particular document.
//!
//! The document divides itself into *labelling ranges*, each starting at a page index and
//! running to the start of the next, and each stating a numbering style, a prefix and a first
//! value. The ranges live in the catalog's `/PageLabels`, which is §7.9.7's number tree.
//!
//! # Why this is here and not in `viewer-ui`
//!
//! A label is a string computed from the document and from nothing else — no window, no font,
//! no device. It is the one part of clause 12's navigation half with no user-interface
//! question in it, which is why `CLAUDE.md` names it in scope beside outlines and
//! destinations, and why it can be finished here while the panel that would show it does not
//! exist.

use pdf_syntax::{Dictionary, Document, Name, Object, Site, tree};

use crate::displayed_text::DisplayedText;

/// The most times the letters style repeats its letter; a larger value is numbered in decimal,
/// and the bound is logged (ADR 3967).
///
/// Table 161 bounds `/St` below by 1 and nowhere above, so the budget is this program's
/// (`CLAUDE.md` principle 3): `/S /A /St 4294967295` is a conforming range whose letters run to
/// 165 million characters and whose Roman numerals to 4.3 million. With this bound and
/// [`Style::largest`]'s 3999 for Roman numerals, no numeric portion is longer than sixty-four
/// characters, and a label list at this reader's page-tree bound of 2^20 pages holds at most
/// 64 MiB of numerals; ranges of letters end at their 1664th page.
const MAX_LETTER_REPEATS: u32 = 64;

/// The numbering styles Table 161's `/S` defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    /// `D`: decimal Arabic numerals.
    Decimal,
    /// `R` and `r`: Roman numerals, upper and lower case.
    Roman { upper: bool },
    /// `A` and `a`: letters, "A to Z for the first 26 pages, AA to ZZ for the next 26".
    Letters { upper: bool },
}

impl Style {
    /// Reads Table 161's `/S`, or `None` for a range that states no style.
    ///
    /// There is no default, and the clause is explicit about what that means: "if no S entry
    /// is present, page labels shall consist solely of a label prefix with no numeric
    /// portion" — so every page of such a range carries the *same* label, which its own NOTE
    /// spells out with `Contents`.
    fn read(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"D" => Self::Decimal,
            b"R" => Self::Roman { upper: true },
            b"r" => Self::Roman { upper: false },
            b"A" => Self::Letters { upper: true },
            b"a" => Self::Letters { upper: false },
            _ => return None,
        })
    }

    /// Table 161's name for this style, as `/S` states it.
    fn name(self) -> &'static [u8] {
        match self {
            Self::Decimal => b"D",
            Self::Roman { upper: true } => b"R",
            Self::Roman { upper: false } => b"r",
            Self::Letters { upper: true } => b"A",
            Self::Letters { upper: false } => b"a",
        }
    }

    /// The largest value this style writes; a larger one is written in decimal (ADR 3967).
    ///
    /// Decimal writes every value `/St` can hold, in at most ten characters. The subtractive
    /// Roman notation's seven numerals end at 3999, whose longest spelling below it is the
    /// fifteen characters of `MMMDCCCLXXXVIII`; past it the notation has no symbol and only a run
    /// of `M` grows. Letters repeat one letter `(value - 1) / 26 + 1` times, so
    /// [`MAX_LETTER_REPEATS`] of them end at the value 26 times that.
    fn largest(self) -> u32 {
        match self {
            Self::Decimal => u32::MAX,
            Self::Roman { .. } => 3999,
            Self::Letters { .. } => 26 * MAX_LETTER_REPEATS,
        }
    }

    /// The numeric portion of a label: `value` in this style up to [`Self::largest`], and in
    /// Table 161's decimal style past it (ADR 3967).
    fn numeral(self, value: u32) -> String {
        if self.within_the_bound(value) {
            self.render(value)
        } else {
            Self::Decimal.render(value)
        }
    }

    /// Whether this style writes `value` itself rather than handing it to decimal.
    fn within_the_bound(self, value: u32) -> bool {
        value <= self.largest()
    }

    /// Renders one number in this style.
    fn render(self, value: u32) -> String {
        match self {
            Self::Decimal => value.to_string(),
            Self::Roman { upper } => roman(value, upper),
            Self::Letters { upper } => letters(value, upper),
        }
    }

    /// The value whose rendering is exactly `text`, if there is one.
    ///
    /// Read loosely and then checked by [`Self::render`], so that only this style's own spelling
    /// of a value matches — `004`, `iiii` and `AB` are no page's label.
    fn parse(self, text: &str) -> Option<u32> {
        // not a repair: a label the user typed is parsed here, not a value the file states.
        let value = match self {
            Self::Decimal => text.parse().ok()?,
            Self::Roman { .. } => {
                text.chars()
                    .rev()
                    .try_fold((0_u32, 0_u32), |(sum, largest), numeral| {
                        let amount = match numeral.to_ascii_lowercase() {
                            'i' => 1,
                            'v' => 5,
                            'x' => 10,
                            'l' => 50,
                            'c' => 100,
                            'd' => 500,
                            'm' => 1000,
                            _ => return None,
                        };
                        if amount < largest {
                            Some((sum.checked_sub(amount)?, largest))
                        } else {
                            Some((sum.checked_add(amount)?, amount))
                        }
                    })?
                    .0
            }
            Self::Letters { .. } => {
                let first = text.chars().next();
                match first {
                    None => 0,
                    Some(letter) if letter.is_ascii_alphabetic() => {
                        let index =
                            u32::from(letter.to_ascii_lowercase()).saturating_sub(u32::from('a'));
                        // not a repair: a count of characters of a typed label, not a value the
                        // file states.
                        let repeats = u32::try_from(text.chars().count()).ok()?;
                        repeats
                            .checked_sub(1)?
                            .checked_mul(26)?
                            .checked_add(index)?
                            .checked_add(1)?
                    }
                    Some(_) => return None,
                }
            }
        };
        (self.render(value) == text).then_some(value)
    }
}

/// Table 161's letters: `A` to `Z`, then `AA` to `ZZ`, then `AAA` and so on.
///
/// **Not base 26.** The clause says "A to Z for the first 26 pages, AA to ZZ for the next 26",
/// so the twenty-seventh page is `AA` rather than `AB`: the letter is `(n − 1) mod 26` and the
/// *repeat count* is `⌈n ÷ 26⌉`. Base 26 would give `AA` at 27 by coincidence and `AB` at 28,
/// where the clause gives `BB`.
///
/// **This is the amended standard's reading.** Issue #593 inserts "AAA to ZZZ for the next 26,
/// AAAA to ZZZZ for the next 26," into Table 161's `A` and `a` rows, which is this function's
/// arithmetic written out; the PDF TWG agreed it, and Issue #432, which would have struck `ZZ` for
/// `AZ` (the odometer), was closed as its duplicate. The sponsored PDF's errata overlay predates
/// that settlement and still shows both (ADR 3018); `doc/errata-read.md` places them.
fn letters(value: u32, upper: bool) -> String {
    if value == 0 {
        return String::new();
    }
    // not a repair: a letter and a repeat count computed from a page number, not values the file
    // states.
    let index = value.saturating_sub(1) % 26;
    let repeats = value.saturating_sub(1).saturating_div(26).saturating_add(1);
    let base = if upper { b'A' } else { b'a' };
    let letter = char::from(base.saturating_add(u8::try_from(index).unwrap_or(0)));
    std::iter::repeat_n(letter, usize::try_from(repeats).unwrap_or(1)).collect()
}

/// Roman numerals, in the subtractive form every reader expects.
///
/// The clause names the style and states no algorithm, so this is the conventional one:
/// the standard's own example runs `i, ii, iii, iv`, which the additive form would spell
/// `iiii`. Zero has no Roman numeral and produces nothing, which is the same answer
/// [`letters`] gives it.
fn roman(value: u32, upper: bool) -> String {
    /// The subtractive pairs, largest first, which is what makes `iv` rather than `iiii`.
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];

    let mut left = value;
    let mut out = String::new();
    for (amount, numeral) in NUMERALS {
        while left >= amount {
            out.push_str(numeral);
            left = left.saturating_sub(amount);
        }
    }
    if upper { out.to_uppercase() } else { out }
}

/// What ISO 32000-2 §12.4.2's Table 161 states for one page: the entries of a labelling range
/// that begins at that page and says what the page's own range says of it.
///
/// A writer that restates a page's label as these entries keeps the producer's statement — its
/// style and its value — rather than [`PageLabels::label`]'s spelling of it, which is this
/// reader's and is bounded by it (ADR 3967, ADR 8672).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLabelEntry {
    /// `/S`, the numbering style's name, or `None` where the range states none: "if no S entry
    /// is present, page labels shall consist solely of a label prefix with no numeric portion".
    pub style: Option<&'static [u8]>,
    /// `/P`, the label prefix, decoded; empty where the range states none.
    pub prefix: String,
    /// `/St` for this page: the range's own start plus the page's offset within the range, since
    /// "\[p]ages within a range shall be numbered sequentially in ascending order".
    pub start: u64,
}

/// One labelling range: where it starts and what it says.
#[derive(Debug, Clone)]
struct Range {
    /// The page index this range begins at, which is its key in the number tree.
    first: i64,
    style: Option<Style>,
    prefix: String,
    /// Table 161's `/St`, "the value of the numeric portion for the first page label in the
    /// range … which shall be greater than or equal to 1. Default value: 1."
    start: u32,
}

impl Range {
    /// One range from its page label dictionary, the key it is filed at being its first page.
    fn read(
        document: &Document,
        first: i64,
        dict: &Dictionary,
        prefixes: &mut DisplayedText,
    ) -> Self {
        Self {
            first,
            style: document
                .get_key(dict, "S")
                .as_name()
                .and_then(|name| Style::read(name.as_bytes())),
            prefix: prefix(document, dict, prefixes),
            // "shall be greater than or equal to 1. Default value: 1." A file writing zero, a
            // negative value or no integer has said something the clause forbids, and the
            // default is the only value it names.
            start: start(document, dict),
        }
    }

    /// The label of page `index`, which this range covers.
    fn label(&self, index: i64) -> String {
        let mut label = self.prefix.clone();
        if let Some(style) = self.style {
            // "Pages within a range shall be numbered sequentially in ascending order",
            // starting at `/St`.
            // not a repair: an offset this program computes from page indices, not a value the file
            // states.
            let offset = u32::try_from(index.saturating_sub(self.first)).unwrap_or(0);
            label.push_str(&style.numeral(self.start.saturating_add(offset)));
        }
        label
    }
}

/// A document's page labels, read once.
///
/// Built eagerly from the number tree and then answered by binary search, because a document
/// has as many ranges as it has numbering styles — a handful — and never as many as it has
/// pages. That is the one place §7.9.7's efficiency argument does not apply, and the reason
/// `tree::number_pairs` exists beside `tree::lookup`.
#[derive(Debug, Clone, Default)]
pub struct PageLabels {
    ranges: Vec<Range>,
}

impl PageLabels {
    /// Reads the catalog's `/PageLabels`, which is absent from most documents.
    ///
    /// An absent entry is not an error and not a defect: a document that states no labels has
    /// none, and [`Self::label`] then answers `None` for every page rather than inventing the
    /// index as a label. Deciding what to show for a page with no label is a viewer's
    /// question, and this crate does not answer viewers' questions.
    #[must_use]
    pub fn read(document: &Document) -> Self {
        let Ok(catalog) = document.catalog() else {
            return Self::default();
        };
        let entry = document.get_key(&catalog, "PageLabels");
        let Some(root) = entry.as_dict() else {
            return Self::default();
        };
        // Bounded in the walk, and a cut recorded on the document rather than read as a tree
        // that holds no more (ADR 5689).
        let collected = tree::number_pairs_within(
            root,
            &|object| document.resolve(object),
            tree::MAX_TREE_PAIRS,
        );
        if let Some(cut) = collected.cut {
            document.record_cut(cut);
        }
        // One allowance of decoded text over every range's `/P`: a prefix may be a reference, so
        // one long string named by every range was decoded once per range (review 2497, D05).
        let mut prefixes = DisplayedText::new();
        let mut ranges: Vec<Range> = collected
            .pairs
            .into_iter()
            .filter_map(|(first, value)| {
                Some(Range::read(
                    document,
                    first,
                    value.as_dict()?,
                    &mut prefixes,
                ))
            })
            .collect();
        // The clause requires the keys to be ascending; a file that wrote them otherwise is
        // sorted here rather than refused, because the ranges' *order* is the only thing that
        // decides which one a page falls in and nothing else in the file states it.
        ranges.sort_by_key(|range| range.first);
        let _ = prefixes.end(document);
        let labels = Self { ranges };
        if labels.passes_a_bound(crate::Pages::new(document).len()) {
            document.record_repair(&crate::repair::PAGE_LABEL_PAST_A_BOUND, Site::WholeFile);
        }
        labels
    }

    /// Whether a page of a document of `pages` pages is numbered past [`Style::largest`] of its
    /// range's style, which [`Self::label`] writes in decimal instead (ADR 3967).
    ///
    /// A range's last page is the one before the next range's first, and the last range's is the
    /// document's last. `pages` is the page tree's count as [`crate::Pages`] reads it — `/Count`
    /// where it is believed, the leaves counted where it is absent or unusable — because that is
    /// the count every caller of [`Self::label`] asks by; the root's `/Count` read raw stood at
    /// zero where it was absent, and the last range's pages were then never asked about (ADR 9318).
    /// Each style's rendering grows with the value, so the range's last value is the one asked
    /// about.
    fn passes_a_bound(&self, pages: usize) -> bool {
        // not a repair: a page count this reader computed, past `i64` only on no real machine.
        let count = i64::try_from(pages).unwrap_or(i64::MAX);
        self.ranges.iter().enumerate().any(|(at, range)| {
            let Some(style) = range.style else {
                return false;
            };
            let end = self
                .ranges
                .get(at.saturating_add(1))
                .map_or(count, |next| next.first);
            // not a repair: an offset this program computes from page indices.
            let offset = u32::try_from(end.saturating_sub(range.first).saturating_sub(1))
                .unwrap_or(if end > range.first { u32::MAX } else { 0 });
            !style.within_the_bound(range.start.saturating_add(offset))
        })
    }

    /// The label of one page, read by one descent of the number tree rather than by reading every
    /// range: what [`Self::read`] then [`Self::label`] answer, for the page the document opens at.
    ///
    /// **Why there are two reads**: a document's open names its first page by its label, and
    /// nothing else of the labels is wanted before that page is drawn. Reading every range is
    /// linear in the ranges, and a file may state one a page, so the open would pay for every
    /// page to label one (CLAUDE.md, "a 500-page document must reach its first page no slower
    /// than a 5-page one"; review 2309's P09, ADR 9351). The descent is `pdf_syntax::tree`'s
    /// [`number_floor`](pdf_syntax::tree::number_floor), and it resolves one range.
    ///
    /// **A tree that does not state its order is read whole**, through [`Self::read`]: the
    /// descent trusts `/Limits` and sortedness only where it has checked them, and a file that
    /// breaks either is answered as the whole read answers it. So the two reads agree on every
    /// file, and what only the whole read records — a range numbered past a bound, a bound of the
    /// tree's walk — is recorded when the whole read runs.
    #[must_use]
    pub fn label_of_one(document: &Document, index: usize) -> Option<String> {
        let Ok(catalog) = document.catalog() else {
            return None;
        };
        let entry = document.get_key(&catalog, "PageLabels");
        let root = entry.as_dict()?;
        // not a repair: a page index of this reader's, not a value the file states.
        let key = i64::try_from(index).ok()?;
        match tree::number_floor(root, key, &|object| document.resolve(object)) {
            tree::Floor::Found(first, Object::Dictionary(dict)) => {
                let mut prefixes = DisplayedText::new();
                let range = Range::read(document, first, &dict, &mut prefixes);
                let _ = prefixes.end(document);
                Some(range.label(key))
            }
            tree::Floor::Below => None,
            // A value that is no dictionary is a range the whole read leaves out, so the page
            // falls in the range before it; that and an unsaid order are the whole read's.
            tree::Floor::Found(..) | tree::Floor::Unsaid => Self::read(document).label(index),
        }
    }

    /// The label for a page index, or `None` where the document states none.
    ///
    /// §12.4.2:
    ///
    /// > The tree shall include a value for page index 0.
    ///
    /// A file that omits it leaves every page before its first range unlabelled, which is what
    /// this returns — the alternative would be extending the first range backwards, which no
    /// sentence supports.
    #[must_use]
    pub fn label(&self, index: usize) -> Option<String> {
        // not a repair: a page index of this reader's, not a value the file states.
        let index = i64::try_from(index).ok()?;
        // The last range whose first page is at or before this one.
        let at = self.ranges.partition_point(|range| range.first <= index);
        Some(self.ranges.get(at.checked_sub(1)?)?.label(index))
    }

    /// The Table 161 entries that restate the label of a page index, or `None` where the document
    /// states none for it.
    ///
    /// The same range [`Self::label`] reads, answered as the file stated it: the style by its
    /// name and the value in full, so that no bound of this reader's enters what a writer emits.
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<PageLabelEntry> {
        // not a repair: a page index of this reader's, not a value the file states.
        let index = i64::try_from(index).ok()?;
        let at = self.ranges.partition_point(|range| range.first <= index);
        let range = self.ranges.get(at.checked_sub(1)?)?;
        // not a repair: an offset this program computes from page indices, not a value the file
        // states; the range's first page is at or before `index`, so it is not negative.
        let offset = u64::try_from(index.saturating_sub(range.first)).unwrap_or(0);
        Some(PageLabelEntry {
            style: range.style.map(Style::name),
            prefix: range.prefix.clone(),
            start: u64::from(range.start).saturating_add(offset),
        })
    }

    /// The first page index of `pages` whose label is `label`, or `None` where none has it.
    ///
    /// The inverse of [`Self::label`], computed per range rather than by walking pages: a range's
    /// pages carry its prefix followed by consecutive values of its style from `/St`, so a label
    /// names at most one page of each range, and that page is found from the value alone. The
    /// ranges are in page order, so the first range holding the label holds its first page.
    #[must_use]
    pub fn index_of(&self, label: &str, pages: usize) -> Option<usize> {
        // not a repair: a page count of this reader's, not a value the file states.
        let pages = i64::try_from(pages).ok()?;
        self.ranges.iter().enumerate().find_map(|(at, range)| {
            let end = self
                .ranges
                .get(at.saturating_add(1))
                .map_or(pages, |next| next.first.min(pages));
            let rest = label.strip_prefix(range.prefix.as_str())?;
            let index = match range.style {
                // Every page of a range with no style is labelled by its prefix alone.
                None => rest.is_empty().then_some(range.first)?,
                Some(style) => {
                    // The decimal spelling a value past the bound is labelled with, and only
                    // for such a value (ADR 3967).
                    let value = style
                        .parse(rest)
                        .filter(|value| style.within_the_bound(*value))
                        .or_else(|| {
                            Style::Decimal
                                .parse(rest)
                                .filter(|value| !style.within_the_bound(*value))
                        })?;
                    range
                        .first
                        .checked_add(i64::from(value.checked_sub(range.start)?))?
                }
            };
            // not a repair: a page index this program computed from a label being looked up, not a
            // value the file states.
            (index >= range.first.max(0) && index < end)
                .then(|| usize::try_from(index).ok())
                .flatten()
        })
    }

    /// Whether these say no more than how many pages there are before one: none are stated, or one
    /// range of decimal numbers without a prefix covers the whole document (ADR 11675).
    pub(crate) fn only_count(&self) -> bool {
        match self.ranges.as_slice() {
            [] => true,
            [only] => {
                only.first <= 0
                    && matches!(only.style, Some(Style::Decimal))
                    && only.prefix.is_empty()
            }
            _ => false,
        }
    }

    /// The labels of pages that stand in another order than the one these are of: page `n` of the
    /// answer bears the label of the `n`th of `pages`, and pages that go on numbering as their
    /// neighbour does are one range.
    ///
    /// A page these state no label for bears an empty one, since a range ends only where the next
    /// begins.
    pub(crate) fn over(&self, pages: impl Iterator<Item = crate::page_order::PageOfFile>) -> Self {
        let mut ranges: Vec<Range> = Vec::new();
        for (first, page) in pages.enumerate() {
            // not a repair: page indices of this reader's, not values the file states.
            let (Ok(first), Ok(of)) = (i64::try_from(first), i64::try_from(page.index())) else {
                break;
            };
            let at = self.ranges.partition_point(|range| range.first <= of);
            let stated = at.checked_sub(1).and_then(|at| self.ranges.get(at));
            let new = stated.map_or_else(
                || Range {
                    first,
                    style: None,
                    prefix: String::new(),
                    start: 1,
                },
                |range| Range {
                    first,
                    style: range.style,
                    prefix: range.prefix.clone(),
                    // not a repair: an offset this program computes from page indices.
                    start: range
                        .start
                        .saturating_add(u32::try_from(of.saturating_sub(range.first)).unwrap_or(0)),
                },
            );
            let goes_on = ranges.last().is_some_and(|last| {
                // not a repair: as above.
                let offset = u32::try_from(first.saturating_sub(last.first)).unwrap_or(0);
                last.style == new.style
                    && last.prefix == new.prefix
                    && (new.style.is_none() || last.start.saturating_add(offset) == new.start)
            });
            if !goes_on {
                ranges.push(new);
            }
        }
        Self { ranges }
    }

    /// The number tree of these (§7.9.7), for a catalog's `/PageLabels`: one `/Nums` array, each range
    /// under the page it begins at.
    pub(crate) fn number_tree(&self) -> Dictionary {
        let mut nums = Vec::with_capacity(self.ranges.len().saturating_mul(2));
        for range in &self.ranges {
            let mut entry = Dictionary::new();
            if let Some(style) = range.style {
                entry.insert(Name::new(&b"S"[..]), Object::Name(Name::new(style.name())));
                if range.start != 1 {
                    entry.insert(
                        Name::new(&b"St"[..]),
                        Object::Integer(i64::from(range.start)),
                    );
                }
            }
            if !range.prefix.is_empty() {
                entry.insert(
                    Name::new(&b"P"[..]),
                    Object::String(
                        pdf_syntax::text_string::encode_text_string(&range.prefix).into(),
                    ),
                );
            }
            nums.push(Object::Integer(range.first));
            nums.push(Object::Dictionary(entry));
        }
        let mut tree = Dictionary::new();
        tree.insert(Name::new(&b"Nums"[..]), Object::Array(nums.into()));
        tree
    }

    /// Whether the document states any labels at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }
}

/// Table 161's `/St`: "The value of the numeric portion for the first page label in the range.
/// Subsequent pages shall be numbered sequentially from this value, which shall be greater than
/// or equal to 1. Default value: 1."
///
/// An `/St` of another type, or below 1, is read as that default and logged as
/// `PAGE_LABEL_ENTRY_UNUSABLE`.
fn start(document: &Document, dict: &Dictionary) -> u32 {
    let stated = document.get_key(dict, "St");
    let usable = document
        .integer(&stated, Site::WholeFile)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value >= 1);
    usable.unwrap_or_else(|| {
        if !stated.is_null() {
            document.record_repair(&crate::repair::PAGE_LABEL_ENTRY_UNUSABLE, Site::WholeFile);
        }
        1
    })
}

/// Table 161's `/P`, "\[t]he label prefix for page labels in this range", charged to the
/// read's allowance of decoded text before it is decoded (ADR 4455): a range past it, and every
/// one after it, is read with no prefix, and the cut is recorded once the read ends.
///
/// A *text string*, so §7.9.2.2's three encodings apply and `pdf_syntax::text_string` is what
/// decodes them — the same function §12.7.4.3's field values use, which is why a prefix in
/// UTF-16BE works without anything here knowing that it is.
fn prefix(document: &Document, dict: &Dictionary, text: &mut DisplayedText) -> String {
    match document.get_key(dict, "P") {
        // not a repair: a prefix past the allowance is the read's cut, recorded by its end.
        Object::String(bytes) if !text.admits(bytes.len(), Site::WholeFile) => String::new(),
        Object::String(bytes) => document.text_string(&bytes, Site::WholeFile),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{PageLabels, Range, Style, letters, roman};

    /// `index_of` is `label`'s inverse on every page, including the clause's own example's ranges,
    /// a range with no style, a range with `/St`, and a label that ends past the document.
    #[test]
    fn index_of_inverts_label_on_every_page() {
        let range = |first, style, prefix: &str, start| Range {
            first,
            style,
            prefix: prefix.to_owned(),
            start,
        };
        let labels = PageLabels {
            ranges: vec![
                range(0, Some(Style::Roman { upper: false }), "", 1),
                range(4, Some(Style::Decimal), "", 1),
                range(7, Some(Style::Decimal), "A-", 8),
                range(40, None, "Index", 1),
                range(42, Some(Style::Letters { upper: true }), "", 1),
                range(5000, Some(Style::Roman { upper: true }), "", 1),
            ],
        };
        let pages = 6000;
        let mut found = std::collections::BTreeMap::new();
        for index in 0..pages {
            let label = labels.label(index).expect("every page is labelled");
            found.entry(label).or_insert(index);
        }
        for (label, first) in &found {
            assert_eq!(labels.index_of(label, pages), Some(*first), "{label}");
        }
        assert_eq!(labels.index_of("v", pages), None, "page 4 is labelled 1");
        assert_eq!(
            labels.index_of("004", pages),
            None,
            "not the decimal style's spelling"
        );
        assert_eq!(
            labels.index_of("AB", pages),
            None,
            "not Table 161's letters"
        );
        assert_eq!(labels.index_of("A-7", pages), None, "below the range's /St");
        assert_eq!(labels.index_of("MI", pages), None, "past the last page");
        assert_eq!(labels.index_of("Index", pages), Some(40));
    }

    /// A one-page document whose `/PageLabels` states one range, `range`.
    fn labelled(range: &str) -> pdf_syntax::Document {
        let body = format!(
            "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 {range}] >> \
             >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n\
             trailer\n<< /Root 1 0 R /Size 4 >>\n%%EOF\n"
        );
        pdf_syntax::Document::open(body.into_bytes()).expect("the fixture opens")
    }

    /// Table 161 bounds `/St` below by 1 and nowhere above, so `/S /A /St 4294967295` is a
    /// conforming range whose first label is 165 million letters. The numeric portion is held to
    /// `MAX_NUMERIC_CHARACTERS`, past which the page is numbered in Table 161's decimal style and
    /// the bound is logged on the repair channel (ADR 3967).
    #[test]
    fn a_huge_start_does_not_build_a_huge_label() {
        for (range, expected) in [
            ("<< /S /A /St 4294967295 >>", "4294967295"),
            ("<< /S /r /P (p-) /St 4294967295 >>", "p-4294967295"),
        ] {
            let document = labelled(range);
            let labels = PageLabels::read(&document);
            let label = labels.label(0).expect("page one is labelled");
            assert_eq!(label, expected, "{range}");
            assert!(
                document
                    .repairs()
                    .iter()
                    .any(|repair| repair.class.name == "model/page-label-past-a-bound"),
                "{range}: the bound is said"
            );
            assert_eq!(
                labels.index_of(&label, 1),
                Some(0),
                "{range}: and it inverts"
            );
        }
        // Inside the bound nothing changes and nothing is said.
        let document = labelled("<< /S /A /St 27 >>");
        assert_eq!(PageLabels::read(&document).label(0).as_deref(), Some("AA"));
        assert!(
            !document
                .repairs()
                .iter()
                .any(|repair| repair.class.name.starts_with("model/page-label")),
            "{:?}",
            document.repair_classes()
        );
    }

    /// A page tree root stating no `/Count` has its leaves counted by the page tree, and the
    /// last range is bounded by that count: the second of two pages numbered from 3999 in Roman
    /// numerals is written `4000`, and the bound is said. Read against the raw `/Count`, the
    /// range ended at zero pages and nothing was said.
    #[test]
    fn the_bound_is_asked_of_the_pages_the_tree_holds() {
        let body = "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums \
                    [0 << /S /R /St 3999 >>] >> >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids \
                    [3 0 R 4 0 R] >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox \
                    [0 0 10 10] >>\nendobj\n4 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox \
                    [0 0 10 10] >>\nendobj\ntrailer\n<< /Root 1 0 R /Size 5 >>\n%%EOF\n";
        let document =
            pdf_syntax::Document::open(body.as_bytes().to_vec()).expect("the fixture opens");
        assert_eq!(crate::Pages::new(&document).len(), 2);
        let labels = PageLabels::read(&document);
        assert_eq!(labels.label(0).as_deref(), Some("MMMCMXCIX"));
        assert_eq!(labels.label(1).as_deref(), Some("4000"));
        assert!(
            document
                .repairs()
                .iter()
                .any(|repair| repair.class.name == "model/page-label-past-a-bound"),
            "{:?}",
            document.repair_classes()
        );
    }

    /// The clause's own example: "a document with pages labelled i, ii, iii, iv, 1, 2, 3, A-8,
    /// A-9". The first four are what a *subtractive* Roman numeral gives; the additive form
    /// would spell the fourth `iiii`, so the example is what chooses the algorithm.
    #[test]
    fn roman_numerals_are_subtractive() {
        let lower = |n| roman(n, false);
        assert_eq!(
            [lower(1), lower(2), lower(3), lower(4)],
            ["i", "ii", "iii", "iv"]
        );
        assert_eq!(roman(1990, true), "MCMXC");
        assert_eq!(roman(0, true), "", "zero has no Roman numeral");
    }

    /// "A to Z for the first 26 pages, AA to ZZ for the next 26, and so on" — which is **not**
    /// base 26, and this is the assertion that separates them.
    #[test]
    fn letters_repeat_rather_than_carrying() {
        assert_eq!(letters(1, true), "A");
        assert_eq!(letters(26, true), "Z");
        assert_eq!(letters(27, true), "AA", "the next 26 begin at AA");
        // Base 26 would give `AB` here. The clause gives `BB`.
        assert_eq!(letters(28, true), "BB");
        assert_eq!(letters(52, true), "ZZ");
        assert_eq!(letters(53, false), "aaa");
    }

    /// Table 161 lists five style names and no default, so anything else is no style at all —
    /// and a range with no style labels every one of its pages identically, which the clause's
    /// own NOTE about a `Contents` prefix describes.
    #[test]
    fn only_the_five_named_styles_are_styles() {
        for name in [b"D".as_slice(), b"R", b"r", b"A", b"a"] {
            assert!(Style::read(name).is_some(), "{name:?}");
        }
        for name in [b"d".as_slice(), b"I", b"1", b"", b"Decimal"] {
            assert!(Style::read(name).is_none(), "{name:?}");
        }
    }
}
