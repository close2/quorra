//! Cross-reference resolution, and recovery when it is broken.
//!
//! # Why recovery is mandatory, not a nicety
//!
//! The cross-reference table maps object numbers to byte offsets, and it is the single
//! most frequently corrupted structure in real PDFs: files are truncated mid-write,
//! concatenated, edited by tools that do not update offsets, or served through
//! transformations that alter line endings. A reader that trusts the table and gives up
//! when it is wrong fails on documents every other viewer opens.
//!
//! So there are two paths. The table is used when it works, and the whole file is scanned
//! for `N G obj` headers when it does not. **Both are bounded**: scanning is linear in
//! file size and the offset table cannot exceed the object count, because unbounded
//! recovery is a denial of service dressed up as robustness.
//!
//! **The scan is half of the second path and not all of it**, because §7.5.7 lets a file store
//! its objects inside a stream instead of at the outermost level, and those have no header to
//! scan for. What this module can do about them is name the object streams it found
//! ([`XrefTable::object_streams`]); entering their contents needs the filter chain and the
//! decryption a table being built cannot have, so it is [`crate::Document`]'s second phase.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use crate::error::{SyntaxError, SyntaxResult};
use crate::file::FileBytes;
use crate::object::{Dictionary, Object, ObjectId};
use crate::parser::{Limits, Parser};
use crate::repair::{self, Repair, RepairClass, RepairLog, Site};
use crate::shared_bytes::SharedBytes;

/// Where an object's bytes are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    /// At a byte offset in the file.
    Offset(usize),
    /// Inside an object stream: which stream, and the index within it.
    ///
    /// PDF 1.5 allows objects to be packed into a compressed stream, so this is not an
    /// exotic case — most modern files use it for everything but the document catalogue.
    InStream {
        /// Object number of the containing object stream.
        stream: u32,
        /// Index of this object within that stream.
        index: u32,
    },
    /// In no byte of the file: an object of the [`crate::Supplement`] the document stands with,
    /// which the update a save writes would hold (ADR 10082).
    Supplied,
}

/// The cross-reference table: object numbers to locations, plus the trailer.
///
/// A free entry is a *deletion* rather than an absence: §7.5.4's `f` entries and §7.5.8.3's
/// type 0 both say the object number names nothing, and recording that is what makes §7.5.6's
/// "most recent copy" rule apply to a removal as well as to a replacement. **Free entries are held
/// as runs and in-use ones apiece** (ADR 3257): a cross-reference stream states a
/// million free entries in a few bytes, and a free entry names nothing a reader keeps, so what the
/// table costs follows the objects the file has rather than the numbers it skips.
///
/// **A lookup reads one record of each section it asks, and the whole table is filed only when a
/// question about the whole chain is asked** (ADR 7485). §7.5.4 NOTE 1 says the fixed-width entry
/// "permits entries in the table to be accessed randomly", and Table 17's records are `/W`'s fixed
/// width, so [`Self::location`] walks the sections newest first and decodes the one record of each
/// that its number falls in; §7.5.6's precedence is then the first section that states the number.
/// What the open read and what a lookup reads are both functions of the file's bytes alone, so the
/// table stays one: the chain filed later gives every number the answer a lookup gave (the test
/// `the_lazy_index_and_the_filed_table_agree` holds the two readings to it).
#[derive(Debug, Clone, Default)]
pub struct XrefTable {
    /// Every section read, in read order — newest first, a hybrid file's `/XRefStm` between its
    /// own section and the older one — each able to answer for one number.
    sections: Vec<Stated>,
    /// The whole chain filed under §7.5.6's precedence, built on the first question that needs
    /// every number (ADR 7485), or at construction for a table that has no sections to ask.
    whole: OnceLock<Whole>,
    trailer: Dictionary,
    /// How the table was obtained, for diagnostics and for the comparison report.
    recovered_by_scan: bool,
    /// Entries a cross-reference *stream* stated and did not carry. See [`Self::entries_lost`].
    entries_lost: u64,
    /// Object streams a scan found, in the order their headers stand in the file.
    ///
    /// Only [`scan_for_objects`] fills this, and it is what [`crate::Document`] reads to enter
    /// §7.5.7's compressed objects into a rebuilt table. A table read from the file itself needs
    /// nothing of the kind: it already says which objects are in which stream.
    object_streams: Vec<u32>,
    /// `(first, count)` ranges the file's own section headers declared and this reader did not
    /// read. See [`Self::declared_and_unread`].
    unread: Vec<(u32, u32)>,
    /// Where each section stands that states something of a number another program may take otherwise,
    /// and the first and last number of each such range. See [`Self::stated_in_doubt_from`].
    in_doubt: Vec<(usize, u32, u32)>,
    /// The highest number a table this one replaced had stated. See [`Self::keep_stated`].
    stated_by_replaced: Option<u32>,
    /// The highest number an in-use entry stated past its own section's `/Size`, which Table 15
    /// has this reader ignore (ADR 5933). See [`Section::ignoring_past_size`].
    stated_past_size: Option<u32>,
    /// Whether the `/Prev` chain stopped at a section the file names and this reader could not
    /// read. See [`Self::chain_cut`].
    chain_cut: bool,
    /// Where each section the chain read begins in the file, in read order. See
    /// [`Self::section_offsets`].
    section_offsets: Vec<usize>,
    /// Where the header stands that every offset of the chain was counted from. See
    /// [`Self::offset_origin`].
    offset_origin: usize,
    /// Whether the section `startxref` names is §7.5.4's table rather than §7.5.8's stream. See
    /// [`Self::newest_section_is_classic`].
    newest_section_classic: Option<bool>,
    /// The repairs reading the cross-reference information needed, which the document takes
    /// when it is built (ADR 3477). See [`Self::repair_log`].
    repairs: RepairLog,
}

impl XrefTable {
    /// The repairs reading this table needed: a rebuild, a chain cut short, a trailer or a
    /// `startxref` found by scanning, a subsection renumbered, and what the lexer and the parser
    /// repaired in the table, its trailer or its stream's dictionary and extent.
    ///
    /// Carried here because the table is read before a [`crate::Document`] exists to record
    /// them; the document copies them into its own log when it is built.
    #[must_use]
    pub const fn repair_log(&self) -> &RepairLog {
        &self.repairs
    }

    /// Records one repair made reading this table.
    pub(crate) fn note(&mut self, class: &'static RepairClass, at: Site) {
        self.repairs.record(Repair::new(class, at));
    }

    /// Records the repairs a lexer or a parser made reading this table's own bytes, each already
    /// at its file offset (ADR 7413).
    fn note_parsed(&mut self, parsed: Vec<Repair>) {
        for repair in parsed {
            self.repairs.record(repair);
        }
    }

    /// Records what reading the section at `at` repaired: the entries it lost, and its own.
    fn note_section(&mut self, section: &Section, at: usize) {
        self.section_offsets.push(at);
        if section.lost > 0 || !section.declared.unread.is_empty() {
            self.note(&repair::XREF_ENTRIES_LOST, Site::Offset(at));
        }
        for class in &section.repaired {
            self.note(class, Site::Offset(at));
        }
        let ranges = section
            .declared
            .unread
            .iter()
            .chain(&section.declared.restated);
        self.in_doubt.extend(
            ranges
                .map(|&(first, count)| (at, first, first.saturating_add(count.saturating_sub(1)))),
        );
        if section
            .repaired
            .iter()
            .any(|class| class.name == repair::XREF_ENTRY_DUPLICATED.name)
        {
            let twice = section.entries.statements().stated_two_ways();
            self.in_doubt
                .extend(twice.into_iter().map(|number| (at, number, number)));
        }
        for repair in &section.parsed {
            self.repairs.record(*repair);
        }
    }

    /// Returns the location of an object, if known.
    #[must_use]
    pub fn location(&self, number: u32) -> Option<Location> {
        match self.filed_or_lazy() {
            Some(whole) => whole.entries.get(&number).copied(),
            None => self.stated(number).and_then(Entry::location),
        }
    }

    /// The whole chain filed, built on the first ask (ADR 7485).
    fn whole(&self) -> &Whole {
        self.whole.get_or_init(|| Whole::of(&self.sections))
    }

    /// The filed table where one exists or a lookup should not walk the sections, and `None`
    /// where a lookup reads one record of each section instead.
    ///
    /// A chain of many sections is filed at its first lookup, because a number every update left
    /// alone is asked of every section before the oldest answers, and past [`LAZY_SECTIONS`] that
    /// walk costs a lookup more than the filing it saves.
    fn filed_or_lazy(&self) -> Option<&Whole> {
        if self.sections.len() > LAZY_SECTIONS {
            return Some(self.whole());
        }
        self.whole.get()
    }

    /// What the sections say of `number`: the entry of the most recent section that states it, in
    /// use or free, and `None` where no section does. §7.5.6 decides by the most recent statement, and the sections are held
    /// newest first, so the first section that states the number answers.
    fn stated(&self, number: u32) -> Option<Entry> {
        self.sections
            .iter()
            .find_map(|section| section.statement(number))
    }

    /// Changes the filed table, filing it first: a scan, a revision laid over and a compressed
    /// object entered all change the whole chain's answer, so they act on [`Whole`].
    fn with_whole_mut<T>(&mut self, change: impl FnOnce(&mut Whole) -> T) -> T {
        // not a repair: the chain filed from its own sections is what a table not yet filed holds.
        let mut whole = self
            .whole
            .take()
            .unwrap_or_else(|| Whole::of(&self.sections));
        let changed = change(&mut whole);
        self.whole = OnceLock::from(whole);
        changed
    }

    /// Returns the trailer dictionary.
    #[must_use]
    pub fn trailer(&self) -> &Dictionary {
        &self.trailer
    }

    /// How many entries this file's cross-reference streams state and do not carry.
    ///
    /// Zero for every file whose streams are as long as their own `/Index` and `/W` say — which
    /// is every well-formed one, because §7.3.8.2 requires the constraints to be consistent. A
    /// non-zero count is the number of object numbers about which the file *intended* to say
    /// something and this reader read nothing: the records present are whole and are the
    /// producer's own, and the ones past the end of the data are absent rather than deleted.
    /// **That distinction is the reason this is counted at all**: everywhere else in this reader
    /// a number with no entry has been deleted (§7.5.6, ADR 0100), and here it has not.
    #[must_use]
    pub fn entries_lost(&self) -> u64 {
        self.entries_lost
    }

    /// Whether the file's own cross-references *mentioned* this object and said nothing about it.
    ///
    /// **This is not the same fact as an absent entry, and the difference is a clause.** §7.5.4
    /// gives a subsection a header stating "the object number of the first object in this
    /// subsection" and "the number of entries in the subsection", and §7.5.8.2's `/Index` states
    /// the same pair for a cross-reference stream. So a file makes two statements about an object
    /// number: the header says an entry for it is here, and the entry says where the object is or
    /// that it is free. Where the first was read and the second was not — a subsection abandoned
    /// mid-way because a field will not lex, a stream whose data stops before its `/Index` does —
    /// the number has been mentioned and not described.
    ///
    /// Everywhere else in this reader a number with no entry names nothing, which is §7.5.6's
    /// deletion rule and ADR 0100's: the statement of absence is §7.5.4's `f` keyword or
    /// §7.5.8.3's type 0, and both are entries that were *read*. A number this returns `true` for
    /// carries neither, so a reader may still take §7.3.10's own header — the object's number
    /// written next to its bytes — without resurrecting anything the file deleted.
    ///
    /// `false` for a number some section did describe, free entries included, so the caller's
    /// order — [`Self::location`] first — cannot be inverted by accident.
    #[must_use]
    pub fn declared_and_unread(&self, number: u32) -> bool {
        !self.describes(number)
            && self.unread.iter().any(|&(first, count)| {
                number >= first
                    && u64::from(number) < u64::from(first).saturating_add(u64::from(count))
            })
    }

    /// Whether some section declared more entries than this reader read, so that
    /// [`Self::declared_and_unread`] may answer `true` for a number.
    #[must_use]
    pub fn left_entries_unread(&self) -> bool {
        !self.unread.is_empty()
    }

    /// The numbers that a section standing at `offset` or after it states an entry for that another
    /// program may read otherwise than this one, as ranges of a first and a last number, ascending
    /// and apart from one another. ISO 32000-2 §7.5.4 has one entry for a number in a section, and one
    /// of two keywords in it. The ranges are of
    ///
    /// * an entry declared and not read ([`Self::declared_and_unread`]), also where an older section
    ///   describes the number;
    /// * a number stated twice in one section with two different entries, of which this reader takes one;
    /// * a subsection whose numbers this reader corrected by the objects its entries lead to, under the
    ///   numbers it declared.
    ///
    /// For a caller that compares two states of a file, where the older entry read in place of the
    /// newer one would tell the object as unchanged.
    #[must_use]
    pub fn stated_in_doubt_from(&self, offset: usize) -> Vec<(u32, u32)> {
        let mut ranges: Vec<(u32, u32)> = self
            .in_doubt
            .iter()
            .filter(|&&(at, _, _)| at >= offset)
            .map(|&(_, first, last)| (first, last))
            .collect();
        ranges.sort_unstable();
        ranges.dedup_by(|next, kept| {
            let is_joined = next.0 <= kept.1.saturating_add(1);
            if is_joined {
                kept.1 = kept.1.max(next.1);
            }
            is_joined
        });
        ranges
    }

    /// Whether a `/Prev` named a section this reader could not read.
    ///
    /// ISO 32000-2 Table 15 makes `/Prev` the byte offset from the beginning of the file to the
    /// beginning of the previous cross-reference section, so a chain that stops at bytes that
    /// are no section has lost the older sections' entries, and the numbers they described
    /// are answered by [`Self::declared_and_unread`] where the trailer states a `/Size`. A table
    /// rebuilt by scanning has no chain and answers `false`; [`Self::recovered_by_scan`] is that
    /// fact.
    #[must_use]
    pub fn chain_cut(&self) -> bool {
        self.chain_cut
    }

    /// Where each cross-reference section this table was read from begins in the file, newest
    /// first; empty for a table rebuilt by scanning, which read no section.
    ///
    /// A header scan of the same file is handed these (`scan_for_objects_in`): bytes the chain
    /// read as a section are the file's structure, so no stream's data runs across them.
    #[must_use]
    pub fn section_offsets(&self) -> &[usize] {
        &self.section_offsets
    }

    /// Returns the number of known objects.
    ///
    /// A number the newest section deleted is not one of them.
    #[must_use]
    pub fn len(&self) -> usize {
        self.whole().entries.len()
    }

    /// Returns `true` if no objects are known.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        // The newest section has nothing newer to outrank it, so one in-use entry of its own
        // answers without filing the chain, which the open asks of every table it reads.
        if self.whole.get().is_none() && self.sections.first().is_some_and(Stated::states_in_use) {
            return false;
        }
        self.whole().entries.is_empty()
    }

    /// Returns every known object number, ascending.
    ///
    /// A deleted number names nothing, so it is not yielded: every caller of this is walking
    /// the file's objects to ask each one a question.
    pub fn object_numbers(&self) -> impl Iterator<Item = u32> {
        self.whole().entries.keys().copied()
    }

    /// The highest object number any cross-reference section of this file stated.
    ///
    /// **Stated, not kept**, and the difference is every number a reader holds no object for.
    /// §7.5.4 gives each subsection a header stating "the object number of the first object in
    /// this subsection and the number of entries in the subsection", so a section states a number
    /// three ways and all three count here: an entry in use, an entry free — §7.5.4's `f` and
    /// §7.5.8.3's type 0, which [`Self::object_numbers`] does not yield — and an entry the header
    /// declared and this reader did not read ([`Self::declared_and_unread`]), which an object's own
    /// header may still resolve. A table rebuilt by scanning keeps the highest number the table it
    /// replaced had stated, because the sections still stand in the file (ADR 2362). An in-use
    /// entry numbered past its section's `/Size` is ignored and still counts here, because the
    /// file's own references may name that number (ADR 5933).
    ///
    /// `None` only for a table that states nothing, which [`crate::Document::empty`]'s is.
    #[must_use]
    pub fn highest_stated_number(&self) -> Option<u32> {
        let whole = self.whole();
        let filed = whole
            .entries
            .keys()
            .next_back()
            .copied()
            .max(whole.free.highest());
        let unread = self
            .unread
            .iter()
            .filter(|(_, count)| *count > 0)
            .map(|&(first, count)| first.saturating_add(count.saturating_sub(1)));
        filed
            .into_iter()
            .chain(unread)
            .chain(self.stated_by_replaced)
            .chain(self.stated_past_size)
            .max()
    }

    /// The highest number of an in-use entry this file's sections stated past the `/Size` they
    /// were read with, and which this reader therefore ignored — ISO 32000-2 §7.5.5, Table 15's
    /// `/Size` row: "Any object in a cross-reference section whose number is greater than this
    /// value shall be ignored and defined to be missing by a PDF reader" (ADR 5933).
    ///
    /// `None` where no section stated one. A table rebuilt by scanning carries the answer of the
    /// table it replaced, as [`Self::highest_stated_number`] does, because the sections that
    /// stated the numbers still stand in the file — so a census can name the documents the
    /// sentence reached whether or not what it left still named a catalogue.
    #[must_use]
    pub fn ignored_past_size(&self) -> Option<u32> {
        self.stated_past_size
    }

    /// The number after every one this file's sections and its `/Size` state.
    ///
    /// §7.5.6 appends an update to a file whose objects stay where they are, so a new object must
    /// take a number nothing in the file has stated, a freed one among them, which §7.5.4 gives a
    /// higher generation at its next use:
    ///
    /// > The entry's generation number shall be incremented by 1 to indicate the generation
    /// > number to be used the next time an object with that object number is created.
    ///
    /// Table 15's `/Size` "shall be 1 greater than the highest object number defined in the PDF
    /// file", and the sections and `/Size` are both asked and the larger wins, because files write
    /// entries past their own `/Size` (ADR 2346 §2) and a `/Size` past their own entries.
    ///
    /// **A new object is not numbered from this** but from
    /// [`crate::Document::next_object_number`], which adds what the file names without defining it
    /// (ADRs 2362 and 10334): a table cannot see that.
    ///
    /// Saturates at `u32::MAX` for a file that states that number.
    #[must_use]
    pub fn past_every_stated_number(&self) -> u32 {
        // A number for a writer's new object, and nothing read takes it.
        // not a repair: a `/Size` that does not read leaves the stated entries to decide.
        let size = self.stated_size().unwrap_or_default();
        self.highest_stated_number()
            // not a repair: no section holds an entry, a count of this reader's, not a value the
            // file states.
            .unwrap_or_default()
            .saturating_add(1)
            .max(size)
    }

    /// Table 15's `/Size` as the trailer states it, where it is a number an object may have.
    fn stated_size(&self) -> Option<u32> {
        self.trailer
            .get("Size")
            .and_then(Object::as_integer)
            // not a repair: a `/Size` that is no number an object may have is none stated, and the
            // stated entries decide.
            .and_then(|size| u32::try_from(size).ok())
    }

    /// Whether this is the file's own table, read whole, under a `/Size` past every number it
    /// states: Table 15's sentence kept, so that the entry says what the file defines.
    pub(crate) fn size_is_past_what_is_stated(&self) -> bool {
        !self.recovered_by_scan
            && !self.chain_cut
            && self.unread.is_empty()
            && self.entries_lost == 0
            && self.stated_size().is_some_and(|size| {
                self.highest_stated_number()
                    .is_none_or(|highest| highest < size)
            })
    }

    /// Every number this file states, as `(first, one past the last)`, in no order and with
    /// repeats: what is in use, what is free, what was declared and not read, and the highest of a
    /// table this one replaced.
    pub(crate) fn stated_spans(&self) -> Vec<(u32, u64)> {
        let one = |number: u32| (number, u64::from(number).saturating_add(1));
        let whole = self.whole();
        let mut spans: Vec<(u32, u64)> = whole.entries.keys().copied().map(one).collect();
        spans.extend(whole.free.runs.iter().map(|(&first, &end)| (first, end)));
        spans.extend(
            self.unread
                .iter()
                .map(|&(first, count)| (first, u64::from(first).saturating_add(u64::from(count)))),
        );
        spans.extend(self.stated_by_replaced.map(one));
        spans.extend(self.stated_past_size.map(one));
        spans
    }

    /// Carries the highest number `replaced` stated into this table, which replaces it.
    ///
    /// A rebuild discards the table it was asked to repair, and the numbers that table stated are
    /// still in the file's sections for any reader that opens it — so a writer must not take them,
    /// and [`Self::ignored_past_size`] still answers for the ones Table 15 had this reader ignore.
    pub(crate) fn keep_stated(&mut self, replaced: &XrefTable) {
        self.stated_by_replaced = self
            .stated_by_replaced
            .max(replaced.highest_stated_number());
        self.stated_past_size = self.stated_past_size.max(replaced.stated_past_size);
    }

    /// The object streams a scan found, earliest in the file first.
    ///
    /// Empty for a table the file's own cross-references produced, and for a scan of a file that
    /// packs nothing. §7.5.7 is what makes a scan able to find these at all: it forbids a stream
    /// object from being stored in an object stream, so every object stream is written at the
    /// outermost level with an `N G obj` header of its own.
    ///
    /// The order is the file's, because that is the only evidence a rebuilt table has about which
    /// of two statements is the more recent (§7.5.6) — the same rule [`scan_for_objects`] applies
    /// to two headers bearing one object number.
    #[must_use]
    pub fn object_streams(&self) -> &[u32] {
        &self.object_streams
    }

    /// Files §7.5.7's compressed objects into a rebuilt table, and says how many it filed.
    ///
    /// **The caller has already weighed each against an ordinary copy by file position**, which
    /// is §7.5.6's rule for a file whose layering is lost — an update is appended, so the copy
    /// further into the file is the more recent (review 2326 F08, ADR 4018):
    ///
    /// > When a PDF reader reads the PDF file, it shall build its cross-reference information in
    /// > such a way that the most recent copy of each object shall be the one accessed from the
    /// > PDF file.
    ///
    /// §7.5.7's sentence on a freed number reads the same under that rule, because the reuse it
    /// permits is written by a later update:
    ///
    /// > If either an object stream or a compressed object is deleted and the object number is
    /// > freed, that object number shall be reused only for an ordinary (uncompressed) object
    /// > other than an object stream.
    ///
    /// So in a table the scan built, what is offered replaces the scan's entry, because the scan
    /// has no sections whose statements could outrank it. In a table whose chain was cut, a
    /// number a section that was read describes is that section's and is not replaced.
    pub(crate) fn enter_compressed(
        &mut self,
        entries: impl IntoIterator<Item = (u32, Location)>,
    ) -> usize {
        let recovered_by_scan = self.recovered_by_scan;
        self.with_whole_mut(|whole| {
            let mut entered = 0_usize;
            for (number, location) in entries {
                if !recovered_by_scan && whole.describes(number) {
                    continue;
                }
                whole.entries.insert(number, location);
                entered = entered.saturating_add(1);
            }
            entered
        })
    }

    /// This table with `numbers` stated by a [`crate::Supplement`], over what the file states of
    /// them: what a §7.5.6 update's own section would do.
    pub(crate) fn supplied(&self, numbers: impl IntoIterator<Item = u32>) -> Self {
        let mut table = self.clone();
        table.with_whole_mut(|whole| {
            for number in numbers {
                whole.entries.insert(number, Location::Supplied);
            }
        });
        table
    }

    /// Returns `true` if this table was rebuilt by scanning rather than read from the file.
    ///
    /// Worth surfacing: a scanned table means the file's own cross-references were unusable,
    /// which is a fact about the document a validator should report even when rendering
    /// succeeds.
    #[must_use]
    pub fn recovered_by_scan(&self) -> bool {
        self.recovered_by_scan
    }

    /// The position in the file that the chain's offsets were counted from: the `%` of the
    /// `%PDF-` header.
    ///
    /// ISO 32000-2 §7.5.2:
    ///
    /// > The PDF file begins with the 5 characters "%PDF-" and byte offsets shall be calculated
    /// > from the PERCENT SIGN (25h).
    ///
    /// NOTE 1 of the same clause allows bytes in front of the header, so the origin is not byte
    /// zero for every file, and a writer that appends to the file states its new offsets from
    /// here as the reader read the old ones (ADR 2960 on the way in, ADR 3249 on the way out).
    /// Zero for a table rebuilt by scanning, which read no stated offset.
    #[must_use]
    pub fn offset_origin(&self) -> usize {
        self.offset_origin
    }

    /// Whether the newest section — the one `startxref` names — is §7.5.4's cross-reference
    /// table (`Some(true)`) or §7.5.8's cross-reference stream (`Some(false)`); `None` for a
    /// table rebuilt by scanning.
    ///
    /// A hybrid-reference file's newest section is a table whatever its `/XRefStm` names, and a
    /// table appended over a file whose older sections are streams is a table too: the merged
    /// trailer's `/Type` would say otherwise in the second case, because the older stream's
    /// dictionary supplies a key the table's trailer does not state.
    #[must_use]
    pub fn newest_section_is_classic(&self) -> Option<bool> {
        self.newest_section_classic
    }

    /// Whether some section described `number`, in use or free.
    fn describes(&self, number: u32) -> bool {
        match self.filed_or_lazy() {
            Some(whole) => whole.describes(number),
            None => self.stated(number).is_some(),
        }
    }

    /// Files every section's entries at once, the first writer of each number winning.
    ///
    /// **The read order carries §7.5.6's rule and this preserves it.** Sections are read newest
    /// first, so for one object number the entry that appears earliest in `stated` is the most
    /// recent copy — which is what "the most recent copy of each object shall be the one accessed
    /// from the PDF file" means for a reader. A stable sort keeps that order among equal numbers
    /// and `dedup_by_key` keeps the first of each run, so the rule is stated once for a whole
    /// file rather than once per entry. A `None` is a *free* entry and is kept rather than
    /// dropped, which is the point rather than an artefact: an update that **deletes** an object
    /// writes a free entry over an in-use one, so a table that dropped free entries would let the
    /// older section's offset win and resurrect the object.
    ///
    /// **Measured, and it is why this is not an `insert` per entry.** ISO 32000-2 has 101 318 of
    /// them, and one searched insert apiece was **40% of `Document::open`** — 523 M of 1307 M
    /// instructions, in `btree/search.rs` and `cmp.rs`. The inputs are already ascending runs (a
    /// section's entries are, and this file has two sections), which is the case Rust's stable
    /// sort merges in one pass, and `BTreeMap`'s `FromIterator` bulk-builds from sorted input
    /// rather than searching for each key. **130.7 M instructions per open before, 76.6 M
    /// after — 41%.** ADR 0180, `cargo run -p pdf-syntax --example callgrind_open`.
    ///
    /// **Free runs take part as runs** (ADR 3257). Each run is painted, in read order, over the
    /// numbers no earlier run covered, so every free number carries the position of its most
    /// recent free statement; an in-use entry then survives only where no free statement made
    /// before it in read order covers its number. Both are sorted by number, so that test is one
    /// walk of the two lists side by side rather than a search per entry.
    fn fill(stated: Statements) -> Whole {
        let Statements { mut in_use, free } = stated;
        // Sections are appended in read order, so the last entry's section is the oldest that
        // stated anything in use.
        let oldest_in_use = in_use.last().map(|filed| filed.section);
        in_use.sort_by_key(|filed| filed.number);
        in_use.dedup_by_key(|filed| filed.number);

        let cover = cover_of(free);
        // A free run deletes an in-use entry only where it was read first, so a file none of
        // whose free statements is newer than its oldest in-use one — every single-section file,
        // and ISO 32000-2's own — pays nothing here.
        let newest_free = cover.iter().map(|run| run.section).min();
        if let (Some(newest_free), Some(oldest_in_use)) = (newest_free, oldest_in_use)
            && newest_free < oldest_in_use
        {
            let mut runs = cover.iter().peekable();
            in_use.retain(|filed| {
                while runs
                    .next_if(|run| run.end() <= u64::from(filed.number))
                    .is_some()
                {}
                !runs
                    .peek()
                    .is_some_and(|run| run.first <= filed.number && run.section < filed.section)
            });
        }
        Whole {
            entries: in_use
                .into_iter()
                .map(|filed| (filed.number, filed.location))
                .collect(),
            free: FreeRuns::of_ascending(&cover),
        }
    }

    /// Lays one section's entries and trailer over this table, the section winning.
    ///
    /// The mirror of [`Self::fill`], for the one caller that walks the `/Prev` chain *forwards*:
    /// applied oldest section first, "the most recent copy of each object shall be the one
    /// accessed from the PDF file" is an overwrite rather than a first-writer-wins sort, and
    /// after each section the table is the one that revision left behind. The trailer is
    /// overwritten the same way, so a key an update restated is the update's.
    ///
    /// A section's free runs are laid before its in-use entries, which is the precedence
    /// [`Self::fill`] gives a number one section states both ways.
    ///
    /// The trailer laid is the section's own: the keys that describe the previous section rather
    /// than the file ([`SECTION_OWN_KEYS`]) are taken off first, so that a revision's `/W` or
    /// `/Prev` is never an older one's. A hybrid-reference file's `/XRefStm` stream is laid with
    /// `trailer` false — its dictionary describes that stream, and §7.5.8.4 makes the table's
    /// trailer the revision's (ADR 9466).
    fn lay_over(&mut self, section: &Section, trailer: bool) {
        let statements = section.entries.statements();
        self.with_whole_mut(|whole| {
            for run in &statements.free {
                let end = run.end();
                let freed: Vec<u32> = whole
                    .entries
                    .range(run.first..)
                    .map(|(&number, _)| number)
                    .take_while(|&number| u64::from(number) < end)
                    .collect();
                for number in freed {
                    whole.entries.remove(&number);
                }
                whole.free.insert(run.first, end);
            }
            for filed in &statements.in_use {
                whole.entries.insert(filed.number, filed.location);
            }
        });
        self.stated_past_size = self.stated_past_size.max(section.past_size);
        if !trailer {
            return;
        }
        for key in SECTION_OWN_KEYS {
            self.trailer.remove(key);
        }
        for (key, value) in section.trailer.iter() {
            self.trailer.insert(key.clone(), value.clone());
        }
    }

    /// Merges trailer keys that are not already present.
    ///
    /// The first trailer merged is taken whole, sharing its entries rather than copying each: the
    /// newest section's, which every open merges first (ADR 9719).
    fn merge_trailer(&mut self, dict: &Dictionary) {
        if self.trailer.is_empty() {
            self.trailer = dict.clone();
            return;
        }
        for (key, value) in dict.iter() {
            if self.trailer.get_by_name(key).is_none() {
                self.trailer.insert(key.clone(), value.clone());
            }
        }
    }

    /// Merges an older section's trailer, found at `at`, under the newer ones already merged,
    /// and records `TRAILER_ENTRY_INHERITED` where it supplies an entry the newer ones left out.
    ///
    /// §7.5.6 requires each update to restate what it inherits:
    ///
    /// > The added trailer shall contain all the entries except the Prev entry (if present) from
    /// > the previous trailer, whether modified or not.
    ///
    /// so an `/Info`, `/Encrypt` or `/ID` found only in an older trailer is one an update left
    /// out. Taking it from the older trailer is the recovery, and the record is that it was one
    /// (ADR 9466). The keys that describe a section rather than the file ([`SECTION_OWN_KEYS`])
    /// are never the newer trailer's to restate.
    fn merge_older_trailer(&mut self, dict: &Dictionary, at: usize) {
        // The trailer is asked before the list: nearly every key of an older trailer is restated,
        // and the list compares a key with twelve names (ADR 9719).
        let inherited = dict.iter().any(|(key, _)| {
            self.trailer.get_by_name(key).is_none()
                && !SECTION_OWN_KEYS
                    .iter()
                    .any(|own| own.as_bytes() == key.as_bytes())
        });
        if inherited {
            self.note(&repair::TRAILER_ENTRY_INHERITED, Site::Offset(at));
        }
        self.merge_trailer(dict);
    }
}

/// The trailer keys that describe one cross-reference section rather than the file: `/Prev` and
/// `/XRefStm`, which point at other sections (§7.5.6, §7.5.8.4), and the keys a cross-reference
/// stream's dictionary holds as a stream (Table 5) and as that stream (Table 17's `/Type`, `/W`
/// and `/Index`).
const SECTION_OWN_KEYS: [&str; 12] = [
    "Prev",
    "XRefStm",
    "Type",
    "W",
    "Index",
    "Length",
    "Filter",
    "DecodeParms",
    "F",
    "FFilter",
    "FDecodeParms",
    "DL",
];

/// How many bytes at the end of the file are searched for `startxref` first.
///
/// §7.5.5 puts it two lines from the end, so this window holds every conforming file's and
/// costs one read of two kilobytes. It is a *first* look rather than a bound: where the end of
/// the file does not carry the keyword, [`find_startxref`] reads further back, because the
/// premise this comment used to state — that a `startxref` further back "is not a trailer, it
/// is a coincidence" — is disproved by a file with a whole second copy of itself appended
/// (ADR 0379).
const STARTXREF_SEARCH_WINDOW: usize = 2048;

/// One in-use entry, with the read position of the section that stated it.
///
/// The position sits in what was the padding of `(u32, Option<Location>)`, so an entry is the 24
/// bytes it always was and [`XrefTable::fill`]'s sort moves no more than it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Filed {
    /// The object number.
    number: u32,
    /// The section's place in read order, newest first.
    section: u32,
    /// Where the object's bytes are.
    location: Location,
}

/// A run of free entries: `count` numbers from `first`, stated by one section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FreeRun {
    /// The first number of the run.
    first: u32,
    /// How many numbers the run holds; never zero.
    count: u32,
    /// The section's place in read order, newest first.
    section: u32,
}

impl FreeRun {
    /// One past the run's last number, as a `u64` so that a run ending at `u32::MAX` has one.
    fn end(self) -> u64 {
        u64::from(self.first).saturating_add(u64::from(self.count))
    }
}

/// What one or more sections state: in-use entries apiece, free entries as runs.
///
/// **A free run is one value however long it is** (ADR 3257). §7.5.4 lets a file state "one entry
/// for each object number from 0 to the maximum object number defined in the PDF file", and
/// §7.5.8.2's `/Index` defaults to `[0 Size]`, so a conforming cross-reference stream may state
/// millions of free entries in a few hundred bytes; an in-use entry is held apiece because it
/// names an object the file must contain, and [`MAX_XREF_ENTRIES`] bounds those.
#[derive(Debug, Clone, Default)]
struct Statements {
    /// In-use entries, in the order the sections state them.
    in_use: Vec<Filed>,
    /// Free runs, in the order the sections state them.
    free: Vec<FreeRun>,
}

impl Statements {
    /// Room for `in_use` in-use entries.
    fn with_capacity(in_use: usize) -> Self {
        Self {
            in_use: Vec::with_capacity(in_use),
            free: Vec::new(),
        }
    }

    /// Appends one entry of `section`, extending the last free run where it continues.
    fn push(&mut self, number: u32, location: Option<Location>, section: u32) {
        if let Some(location) = location {
            self.in_use.push(Filed {
                number,
                section,
                location,
            });
            return;
        }
        if let Some(run) = self.free.last_mut()
            && run.section == section
            && run.end() == u64::from(number)
            && let Some(longer) = run.count.checked_add(1)
        {
            run.count = longer;
            return;
        }
        self.free.push(FreeRun {
            first: number,
            count: 1,
            section,
        });
    }

    /// The numbers these state in two ways: at two places, or at one and as free.
    ///
    /// For one section's statements where two of its subsections overlap, which §7.5.4 forbids.
    fn stated_two_ways(&self) -> Vec<u32> {
        let mut in_use: Vec<(u32, Location)> = self
            .in_use
            .iter()
            .map(|filed| (filed.number, filed.location))
            .collect();
        in_use.sort_by_key(|&(number, _)| number);
        let mut free: Vec<(u32, u32)> = self
            .free
            .iter()
            .map(|run| {
                (
                    run.first,
                    run.first.saturating_add(run.count.saturating_sub(1)),
                )
            })
            .collect();
        free.sort_unstable();
        // The furthest any run up to each reaches, so that one search answers for them all.
        let mut reached = 0;
        for run in &mut free {
            reached = run.1.max(reached);
            run.1 = reached;
        }
        let is_free = |number: u32| {
            free.partition_point(|&(first, _)| first <= number)
                .checked_sub(1)
                .and_then(|before| free.get(before))
                .is_some_and(|&(_, last)| number <= last)
        };
        in_use
            .chunk_by(|(one, _), (other, _)| one == other)
            .filter_map(|stated| {
                let &(number, first) = stated.first()?;
                (is_free(number) || stated.iter().any(|&(_, place)| place != first))
                    .then_some(number)
            })
            .collect()
    }

    /// A classic section's entries, one per number as §7.5.4 writes them.
    fn of_classic(entries: Vec<(u32, Option<Location>)>, section: u32) -> Self {
        let mut statements = Self::with_capacity(entries.len());
        for (number, location) in entries {
            statements.push(number, location, section);
        }
        statements
    }
}

/// How many sections a chain may have and still be asked one section at a time (ADR 7485).
///
/// A lookup asks the sections newest first until one states the number, so an object no update
/// touched costs one record read per section. Page one names a few dozen objects, which a walk of
/// a handful of sections answers for a fraction of what filing the chain costs; a file of hundreds
/// of incremental updates would pay that walk on every object it resolves, so past this many
/// sections the chain is filed at its first lookup, as it was filed at open before ADR 7485.
const LAZY_SECTIONS: usize = 16;

/// How many `/Index` runs one cross-reference stream may state and still be read a record at a time.
///
/// A lookup looks for its number in every run of a section, because two runs may state one
/// number and the first in-use statement wins; a stream of a few runs (ISO 32000-2's has one)
/// is answered in a few comparisons, and one of thousands is filed once, sorted, instead.
const LAZY_RUNS: usize = 64;

/// The decoded cross-reference stream bytes a chain keeps to be read later (ADR 7485).
///
/// A stream kept for lookup holds its records, where a filed one holds an entry per in-use
/// object and nothing per free one (ADR 3257); a chain of streams stating millions of free
/// entries would otherwise hold every one of their bytes for the document's life. Past this many
/// bytes, a section is filed when it is read, which is how every section was read before.
const MAX_RETAINED_RECORD_BYTES: usize = 32 << 20;

/// The whole chain filed under §7.5.6's precedence: the in-use entries that won, each number's most
/// recent statement where it names an object, and every number some section stated free.
///
/// A number may be free and in `entries` at once — an update that reuses a freed number — and
/// `entries` answers where it is; `free` answers only whether the file described it at all.
#[derive(Debug, Clone, Default)]
struct Whole {
    entries: BTreeMap<u32, Location>,
    free: FreeRuns,
}

impl Whole {
    /// Files the sections, given in read order, as [`XrefTable::fill`] files every statement.
    fn of(sections: &[Stated]) -> Self {
        let mut statements = Statements::default();
        for (position, section) in sections.iter().enumerate() {
            // not a repair: at most two sections per `MAX_XREF_SECTIONS` step, so the position fits.
            let position = u32::try_from(position).unwrap_or(u32::MAX);
            section.push_onto(&mut statements, position);
        }
        XrefTable::fill(statements)
    }

    fn describes(&self, number: u32) -> bool {
        self.entries.contains_key(&number) || self.free.contains(number)
    }
}

/// One section's statements, held so that it can answer for one number.
#[derive(Debug, Clone)]
enum Stated {
    /// Filed when read: a classic table, read entry by entry because its 20-byte layout "is
    /// widely got wrong" ([`read_classic_table`]), and a stream past [`LAZY_RUNS`] or
    /// [`MAX_RETAINED_RECORD_BYTES`].
    Indexed(Indexed),
    /// A cross-reference stream's decoded records, read one at a time.
    Records(StreamRecords),
}

impl Stated {
    /// What this section says of `number`, in [`XrefTable::stated`]'s shape.
    fn statement(&self, number: u32) -> Option<Entry> {
        match self {
            Self::Indexed(indexed) => indexed.statement(number),
            Self::Records(records) => records.statement(number),
        }
    }

    /// Whether this section states some number in use.
    fn states_in_use(&self) -> bool {
        match self {
            Self::Indexed(indexed) => !indexed.in_use.is_empty(),
            Self::Records(records) => records.statements().any(|(_, location)| location.is_some()),
        }
    }

    /// The number of in-use entries this section states, which [`MAX_XREF_ENTRIES`] counts.
    fn in_use_count(&self) -> usize {
        match self {
            Self::Indexed(indexed) => indexed.stated_in_use,
            Self::Records(records) => records.in_use_count(),
        }
    }

    fn push_onto(&self, statements: &mut Statements, position: u32) {
        match self {
            Self::Indexed(indexed) => indexed.push_onto(statements, position),
            Self::Records(records) => records.push_onto(statements, position),
        }
    }
}

/// One section's statements sorted by number: the in-use entry that section states first for each
/// number, and the free runs it states, painted into ascending runs that do not overlap.
///
/// Within one section an in-use statement outranks a free one and the earlier of two in-use ones
/// wins, which is the precedence [`XrefTable::fill`] gives statements of one read position.
#[derive(Debug, Clone, Default)]
struct Indexed {
    in_use: Vec<(u32, Location)>,
    free: Vec<FreeRun>,
    /// The in-use entries as read, a number stated twice counted twice: what
    /// [`MAX_XREF_ENTRIES`] was charged for this section.
    stated_in_use: usize,
}

impl Indexed {
    fn of(statements: Statements) -> Self {
        let Statements { mut in_use, free } = statements;
        let stated_in_use = in_use.len();
        in_use.sort_by_key(|filed| filed.number);
        in_use.dedup_by_key(|filed| filed.number);
        Self {
            stated_in_use,
            in_use: in_use
                .into_iter()
                .map(|filed| (filed.number, filed.location))
                .collect(),
            free: cover_of(free),
        }
    }

    fn statement(&self, number: u32) -> Option<Entry> {
        if let Ok(at) = self
            .in_use
            .binary_search_by_key(&number, |&(stated, _)| stated)
        {
            return self
                .in_use
                .get(at)
                .map(|&(_, location)| Entry::At(location));
        }
        let after = self.free.partition_point(|run| run.first <= number);
        after
            .checked_sub(1)
            .and_then(|at| self.free.get(at))
            .is_some_and(|run| u64::from(number) < run.end())
            .then_some(Entry::Deleted)
    }

    fn push_onto(&self, statements: &mut Statements, position: u32) {
        statements
            .in_use
            .extend(self.in_use.iter().map(|&(number, location)| Filed {
                number,
                section: position,
                location,
            }));
        statements.free.extend(self.free.iter().map(|run| FreeRun {
            section: position,
            ..*run
        }));
    }
}

/// A cross-reference stream's decoded data, kept so that a lookup reads the one record its number
/// falls in (ADR 7485).
///
/// §7.5.8.2's records are each `/W`'s sum of bytes wide, and `/Index`'s pairs place each number's
/// record by arithmetic: the `runs` are those pairs as far as the data carries them, each
/// with the record its first number starts at, so a record cut off by the end of the data or
/// numbered past `u32` is in no run. Flate has no random access, so the data is still inflated
/// whole at open; what this saves is the filing, measured in ADR 7485.
#[derive(Clone)]
struct StreamRecords {
    data: Arc<[u8]>,
    row: usize,
    layout: RecordLayout,
    runs: Vec<RecordRun>,
    base: usize,
    /// The section's `/Size`, past which an in-use record is ignored (Table 15, ADR 5933).
    size: Option<u32>,
}

/// One `/Index` pair as read: `count` numbers from `first`, whose records start at `record`.
#[derive(Debug, Clone, Copy)]
struct RecordRun {
    first: u32,
    count: u32,
    record: usize,
}

impl std::fmt::Debug for StreamRecords {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StreamRecords")
            .field("bytes", &self.data.len())
            .field("row", &self.row)
            .field("runs", &self.runs)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
thread_local! {
    /// Records decoded on this thread, which the test of the lazy index counts.
    static RECORDS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl StreamRecords {
    /// Places `index`'s records in `data`, in `/Index`'s order, and answers where the data stopped
    /// carrying whole records — the subsection's place in `/Index` and the record reached — if it
    /// stopped before `/Index` did. A record numbered past `u32` takes its bytes and is in no run,
    /// and so does every record of a pair whose first number is not an object number: §7.5.8.2's
    /// Table 17 makes `/W` what places each subsection —
    ///
    /// > The sum of the items shall be the total length of each entry; it can be used with the
    /// > Index array to determine the starting position of each subsection.
    ///
    /// — so the pair's records still stand between the subsections before and after it, and a
    /// reader that gave them no room would hand every later object another object's record.
    /// [`stream_fields`] records the pair as `XREF_STREAM_FIELDS`.
    fn of(
        data: Arc<[u8]>,
        row: usize,
        layout: RecordLayout,
        index: &[i64],
        base: usize,
    ) -> (Self, Option<Stopped>) {
        // not a repair: this reader's count of the whole records the data carries.
        let total = data.len().checked_div(row).unwrap_or(0);
        let mut cursor = 0_usize;
        let mut runs = Vec::new();
        let mut stopped = None;
        for (pair_index, pair) in index.chunks(2).enumerate() {
            let (Some(&first), Some(&count)) = (pair.first(), pair.get(1)) else {
                break;
            };
            // not a repair: a negative `/Index` count states no records, and what follows are
            // guards on this reader's own counts, which the decoded data bounds.
            let wanted = u64::try_from(count.max(0)).unwrap_or(0);
            let carried =
                wanted.min(u64::try_from(total.saturating_sub(cursor)).unwrap_or(u64::MAX));
            // A first number no object number holds numbers none of the pair's records, which
            // still take their bytes below; `stream_fields` has recorded the pair.
            if let Ok(first) = u32::try_from(first) {
                let numbered =
                    carried.min(u64::from(u32::MAX.saturating_sub(first)).saturating_add(1));
                if numbered > 0 {
                    // not a repair: `numbered` is at most the records the data carries.
                    runs.push(RecordRun {
                        first,
                        count: u32::try_from(numbered).unwrap_or(u32::MAX),
                        record: cursor,
                    });
                }
            }
            // not a repair: guards on this reader's own counts, which the decoded data bounds.
            cursor = cursor.saturating_add(usize::try_from(carried).unwrap_or(usize::MAX));
            if carried < wanted {
                stopped = Some((pair_index, i64::try_from(carried).unwrap_or(i64::MAX)));
                break;
            }
        }
        let records = Self {
            data,
            row,
            layout,
            runs,
            base,
            size: None,
        };
        (records, stopped)
    }

    /// The record at position `at`, counted from the first.
    fn entry(&self, at: usize) -> Option<Entry> {
        #[cfg(test)]
        RECORDS_READ.with(|read| read.set(read.get().saturating_add(1)));
        let start = at.checked_mul(self.row)?;
        let record = self.data.get(start..start.checked_add(self.row)?)?;
        entry_location(record, &self.layout, self.base)
    }

    /// A record's statement once Table 15's `/Size` rule has been applied: `None` where it is an
    /// in-use entry numbered past the section's `/Size`, which this reader ignores.
    fn kept(&self, number: u32, entry: Entry) -> Option<Entry> {
        match entry {
            Entry::At(_) if self.size.is_some_and(|size| number > size) => None,
            kept => Some(kept),
        }
    }

    /// Every numbered record, in the order the stream holds them, with its entry.
    fn records(&self) -> impl Iterator<Item = (u32, Option<Entry>)> + '_ {
        self.records_from(0)
    }

    /// The numbered records from `lowest` up, in the stream's order: a run wholly below `lowest`
    /// is not read at all.
    fn records_from(&self, lowest: u32) -> impl Iterator<Item = (u32, Option<Entry>)> + '_ {
        self.runs.iter().flat_map(move |run| {
            let skip = lowest.saturating_sub(run.first);
            (skip..run.count).map(move |offset| {
                let number = run.first.saturating_add(offset);
                // not a repair: a record's place, which the run's own count bounds.
                let at = usize::try_from(offset)
                    .ok()
                    .and_then(|offset| run.record.checked_add(offset));
                (number, at.and_then(|at| self.entry(at)))
            })
        })
    }

    /// Every statement the section keeps, in the stream's order.
    fn statements(&self) -> impl Iterator<Item = (u32, Option<Location>)> + '_ {
        self.records()
            .filter_map(|(number, entry)| Some((number, self.kept(number, entry?)?.location())))
    }

    /// What this section says of `number`, in [`XrefTable::stated`]'s shape: the first in-use
    /// statement among the runs that hold the number, or free where only free ones do.
    fn statement(&self, number: u32) -> Option<Entry> {
        let mut free = false;
        for run in &self.runs {
            let Some(offset) = number
                .checked_sub(run.first)
                .filter(|&offset| offset < run.count)
            else {
                continue;
            };
            // not a repair: a record's place, which the run's own count bounds.
            let at = usize::try_from(offset)
                .ok()
                .and_then(|offset| run.record.checked_add(offset));
            match at
                .and_then(|at| self.entry(at))
                .and_then(|entry| self.kept(number, entry))
            {
                Some(Entry::At(location)) => return Some(Entry::At(location)),
                Some(Entry::Deleted) => free = true,
                None => {}
            }
        }
        free.then_some(Entry::Deleted)
    }

    fn in_use_count(&self) -> usize {
        self.statements()
            .filter(|(_, location)| location.is_some())
            .count()
    }

    fn push_onto(&self, statements: &mut Statements, position: u32) {
        for (number, location) in self.statements() {
            statements.push(number, location, position);
        }
    }

    /// Whether some record refuses the whole section: a type 1 or 2 entry with no second field,
    /// which Table 18 gives no default ([`entry_location`]). Only a `/W` that gives the second
    /// field no bytes can write one, so every other stream answers without reading a record.
    fn refuses_a_record(&self) -> bool {
        self.layout.fields.get(1).is_some_and(Option::is_none)
            && self.records().any(|(_, entry)| entry.is_none())
    }

    /// Applies Table 15's `/Size` rule (ADR 5933): in-use records numbered past `size` are
    /// ignored from now on, and the highest of them is returned. Only the runs that reach past
    /// `size` are read, which for a stream that keeps to its `/Size` is none.
    fn ignoring_past(&mut self, size: u32) -> Option<u32> {
        self.size = Some(size);
        self.records_from(size.saturating_add(1))
            .filter(|&(number, entry)| number > size && matches!(entry, Some(Entry::At(_))))
            .map(|(number, _)| number)
            .max()
    }

    /// Every statement of the stream, filed now: the shape a section past [`LAZY_RUNS`] or
    /// [`MAX_RETAINED_RECORD_BYTES`] keeps, and the one [`walk_revisions`] lays over.
    fn filed(&self) -> Statements {
        let mut statements = Statements::default();
        self.push_onto(&mut statements, 0);
        statements
    }
}
/// The numbers `free` covers, ascending and disjoint, each run carrying the newest section that
/// stated its numbers free.
///
/// `free` is in read order. Where its runs are already ascending and disjoint — one section's
/// runs always are, since §7.5.8.2 sorts `/Index` and "\[s]ubsections cannot overlap" — they are
/// their own cover. Otherwise each run is painted, newest first, over the numbers no newer run
/// covered.
fn cover_of(free: Vec<FreeRun>) -> Vec<FreeRun> {
    if free
        .windows(2)
        .all(|pair| matches!(pair, [before, after] if before.end() <= u64::from(after.first)))
    {
        return free;
    }
    let mut cover: BTreeMap<u32, (u64, u32)> = BTreeMap::new();
    for run in &free {
        paint_uncovered(&mut cover, run.first, run.end(), run.section);
    }
    cover
        .into_iter()
        // not a repair: a run's length computed from the sections read, not a value the file
        // states.
        .filter_map(|(first, (end, section))| {
            // A painted piece lies inside one of `free`'s runs, whose count was a `u32`.
            let count = u32::try_from(end.saturating_sub(u64::from(first))).ok()?;
            Some(FreeRun {
                first,
                count,
                section,
            })
        })
        .collect()
}

/// Paints `first..end` over `cover` where no earlier run painted it, marking it `section`.
///
/// `cover` maps a run's first number to its end (exclusive, as a `u64` so that a run ending at
/// `u32::MAX` has one) and to the section that painted it; its runs never overlap.
fn paint_uncovered(cover: &mut BTreeMap<u32, (u64, u32)>, first: u32, end: u64, section: u32) {
    let mut at = u64::from(first);
    if let Some((_, &(before_end, _))) = cover.range(..first).next_back() {
        at = at.max(before_end);
    }
    while at < end {
        let Ok(from) = u32::try_from(at) else {
            break;
        };
        match cover
            .range(from..)
            .next()
            .map(|(&start, &(stop, _))| (start, stop))
        {
            Some((start, stop)) if u64::from(start) < end => {
                if u64::from(start) > at {
                    cover.insert(from, (u64::from(start), section));
                }
                at = stop;
            }
            _ => {
                cover.insert(from, (end, section));
                at = end;
            }
        }
    }
}

/// The numbers a file stated free, as disjoint runs: first number to end (exclusive).
///
/// Adjacent runs are joined, so a table of two million free entries in one subsection holds one
/// run (ADR 3257).
#[derive(Debug, Clone, Default)]
struct FreeRuns {
    runs: BTreeMap<u32, u64>,
}

impl FreeRuns {
    /// The runs of `cover`, which is ascending and disjoint, with touching runs joined.
    fn of_ascending(cover: &[FreeRun]) -> Self {
        let mut joined: Vec<(u32, u64)> = Vec::with_capacity(cover.len());
        for run in cover {
            match joined.last_mut() {
                Some((_, end)) if *end == u64::from(run.first) => *end = run.end(),
                _ => joined.push((run.first, run.end())),
            }
        }
        Self {
            runs: joined.into_iter().collect(),
        }
    }

    /// Whether `number` is in a run.
    fn contains(&self, number: u32) -> bool {
        self.runs
            .range(..=number)
            .next_back()
            .is_some_and(|(_, &end)| u64::from(number) < end)
    }

    /// The highest number in any run.
    fn highest(&self) -> Option<u32> {
        self.runs
            .last_key_value()
            // not a repair: the highest number of the runs this reader computed, not a value the
            // file states.
            .and_then(|(_, &end)| u32::try_from(end.saturating_sub(1)).ok())
    }

    /// Adds `first..end`, joining every run it overlaps or touches.
    fn insert(&mut self, first: u32, end: u64) {
        if end <= u64::from(first) {
            return;
        }
        let (mut first, mut end) = (first, end);
        if let Some((&start, &stop)) = self.runs.range(..first).next_back()
            && stop >= u64::from(first)
        {
            first = start;
            end = end.max(stop);
        }
        while let Some((&start, &stop)) = self
            .runs
            .range(first..)
            .next()
            .filter(|&(&start, _)| u64::from(start) <= end)
        {
            self.runs.remove(&start);
            end = end.max(stop);
        }
        self.runs.insert(first, end);
    }
}

/// The most cross-reference sections that will be followed through `/Prev`.
///
/// A file with a genuine chain this long does not exist; one that claims to has a cycle or
/// is trying to make the reader loop. The cycle is also detected directly, so this is a
/// second line of defence rather than the only one.
const MAX_XREF_SECTIONS: usize = 1024;

/// The most in-use entries a file's cross-reference sections may state between them.
///
/// CLAUDE.md principle 3 asks for an explicit memory budget against pathological content, and an
/// in-use entry is the one statement the reader keeps apiece (free ones are runs, [`FreeRun`]), at
/// some fifty bytes between the section that states it and the table that files it. ISO 32000-2
/// sets no number: Table C.1 says only that object numbers "can often be expressed within 32
/// bits". ISO 32000-1 Table C.1 did, as the most indirect objects a writer could expect a reader to
/// accommodate — "indirect object 8,388,607 Maximum number of indirect objects in a PDF file" — and
/// this is that many objects and object 0's entry. It is 83 times the 101 318 entries of the
/// standard's own file, and some 400 MiB at its worst. A file past it is refused by name
/// ([`SyntaxError::LimitExceeded`] naming this constant), never read in part (ADR 3257).
pub(crate) const MAX_XREF_ENTRIES: usize = 1 << 23;

/// How many bytes the cross-reference streams of one chain may decode to between them.
///
/// [`MAX_XREF_ENTRIES`] counts entries in use, and a stream of free entries states none of those
/// while it costs its decoding all the same: a few hundred kilobytes of them inflate to a
/// gigabyte, and a chain has [`MAX_XREF_SECTIONS`] places to put one. So the bytes are counted
/// too, and a chain past them is refused as one past the entries is. Every entry the other bound
/// admits fits here at a hundred and twenty-eight bytes each, where Table 18's three fields are
/// seven or so (ADR 9899).
const MAX_XREF_BYTES: usize = 1 << 30;

/// How far into the file a header is looked for.
///
/// §7.5.2 puts it on the first line; files served through mail gateways acquire junk in front of
/// it, and NOTE 1 licenses that — "\[t]his provision allows for arbitrary bytes preceding the
/// %PDF- without impacting the viability of the PDF file and its byte offsets".
pub(crate) const HEADER_SEARCH_WINDOW: usize = 1024;

/// Reads the cross-reference information for a file, recovering if necessary.
///
/// # Errors
///
/// [`SyntaxError::NoHeader`] if the file has neither header *and* no objects could be
/// found either, [`SyntaxError::NoCrossReferences`] if neither the table nor a scan
/// yields any object, and [`SyntaxError::LimitExceeded`] naming `MAX_XREF_ENTRIES` if the
/// file's sections state more in-use entries than that budget — which is not rebuilt by a scan,
/// because the table the file states is readable and a scan would read a different document.
pub fn read(file: &FileBytes, limits: Limits) -> SyntaxResult<XrefTable> {
    let header_at = header_position(file);

    // A file with no header in the window is read with its offsets counted from byte zero, the
    // origin §7.5.2 would give a header at the first byte; where none stands further in either,
    // that is a repair, `HEADER_MISSING` (ADR 3621).
    let mut replaced = match read_from_startxref(file, header_at.unwrap_or(0), limits, None)? {
        Some(mut table) if !table.is_empty() => {
            if header_at.is_none() && header_past_window(file).is_none() {
                table.note(&repair::HEADER_MISSING, Site::WholeFile);
            }
            return Ok(table);
        }
        unusable => unusable,
    };

    // NOTE 1 of §7.5.2 allows "arbitrary bytes preceding the %PDF-", and states no bound on
    // how many. The window is where a header is looked for first, because that is where every
    // header stands but a few; where the window holds none and the chain read from byte zero
    // failed, the header may stand further in, and the file's offsets are counted from it. A
    // scan instead would find objects the newest section deleted (§7.5.6), so the stated
    // chain is tried from that header before anything is rebuilt (ADR 2960).
    // not a repair: ISO 32000-2 §7.5.2 NOTE 1 admits the bytes before a header that stands
    // past the window, so reading offsets from it is reading the file as it is written.
    let header_at = if header_at.is_some() {
        header_at
    } else {
        let far = header_past_window(file);
        let far_table = match far {
            Some(far) => read_from_startxref(file, far, limits, None)?,
            None => None,
        };
        if let Some(table) = far_table {
            if !table.is_empty() {
                return Ok(table);
            }
            replaced = Some(table);
        }
        far
    };

    // The table was absent, unreadable, or empty. Scan.
    let mut rebuilt = rebuild(file, limits, header_at.is_some())?;
    if header_at.is_none() {
        rebuilt.note(&repair::HEADER_MISSING, Site::WholeFile);
    }
    if let Some(replaced) = &replaced {
        rebuilt.keep_stated(replaced);
        // What reading the stated chain found wrong before it was given up is still a repair
        // this file needed.
        for repair in replaced.repairs.repairs() {
            rebuilt.repairs.record(repair);
        }
    }
    Ok(rebuilt)
}

/// Where the file's header stands, which §7.5.2 makes the origin of every offset in it.
///
/// The header may be preceded by junk — files served through mail gateways acquire it — so the
/// specification's "first line" is relaxed to "somewhere near the start".
///
/// §12.7.8.2.2 gives an FDF file a header of its own — `%FDF-1.n` where a PDF writes `%PDF-n.m`
/// — and §12.7.8.2.1 makes the rest of the file structure clause 7's, §7.5.2's offset rule
/// included. So both markers are looked for and **the earlier one is the header**, which is the
/// only rule that is right about both files: a header is the first line of its file, and a marker
/// standing in front of it is the junk NOTE 1 licenses rather than a second header.
///
/// Ranking the two by *kind* instead is wrong in one direction, and this tree writes the file
/// that proves it: Table 240 bit 14 puts a whole PDF into an FDF as §7.11.4's embedded file
/// stream, so `%PDF-` appears a few hundred bytes into a file whose own header is `%FDF-` at byte
/// zero. Measured from the wrong one, every offset in the table is short by that distance and the
/// document is recovered by scanning — which then finds the *embedded* file's objects. ADR 1066.
///
/// **Asked of each window once, rather than searched for twice.** "The earlier of the two
/// markers" *is* the first window that is either of them, so one pass answers it and stops at the
/// first hit — where two searches cost the whole window however early the header stands, because
/// the second one runs to the end looking for a marker that is not there. Measured under
/// callgrind in both arms: **12 243 instructions on every open**, identical on all five of
/// `doc/checks/launch-path.toml`'s documents, against a row whose whole figure is 1.8 million
/// (ADR 1083).
fn header_position(file: &FileBytes) -> Option<usize> {
    const PDF: [u8; 5] = *b"%PDF-";
    const FDF: [u8; 5] = *b"%FDF-";
    let header_window = file.len().min(HEADER_SEARCH_WINDOW);
    let start = file.read(0..header_window);
    start
        .windows(PDF.len())
        .position(|at| at == PDF || at == FDF)
}

/// The first header past [`HEADER_SEARCH_WINDOW`], asked only once the window held none and the
/// chain read from byte zero failed, so that an intact file never pays for reading itself whole.
fn header_past_window(file: &FileBytes) -> Option<usize> {
    const PDF: [u8; 5] = *b"%PDF-";
    const FDF: [u8; 5] = *b"%FDF-";
    // not a repair: a read error of the file's source, not a value the file states.
    let whole = file.whole().ok()?;
    let from = HEADER_SEARCH_WINDOW.saturating_sub(PDF.len().saturating_sub(1));
    whole
        .get(from..)?
        .windows(PDF.len())
        .position(|at| at == PDF || at == FDF)
        .map(|at| at.saturating_add(from))
}

/// Where one cross-reference section stands, and what its own trailer says.
///
/// **A section's trailer is not the document's trailer, and the difference is a clause.**
/// [`XrefTable::trailer`] is the *merge* the `/Prev` chain produces, which is what a reader
/// resolving `/Root` wants; §7.5.6 requires each appended trailer to restate the previous one's
/// entries itself —
///
/// > The added trailer shall contain all the entries except the Prev entry (if present) from the
/// > previous trailer, whether modified or not.
///
/// — so a caller judging whether a file *states* what the standard requires has to see the
/// section's own dictionary, not the merge. The merge would answer yes for a file whose newest
/// trailer says nothing and whose oldest said everything, and that file has broken the rule.
#[derive(Debug, Clone)]
pub struct SectionRecord {
    /// The byte offset the chain led to: §7.5.4's `xref` keyword, or the `N G obj` header of
    /// §7.5.8's cross-reference stream.
    pub offset: usize,
    /// Whether the section is §7.5.4's classic table, which begins with the `xref` keyword.
    pub classic: bool,
    /// The trailer this section states, before any merge with the sections it points back to.
    pub trailer: Dictionary,
    /// Where this section states object 0 free, the number its entry links to: §7.5.4's head of
    /// "the linked list of free objects", or 0 for an empty list. `None` where the section does
    /// not state object 0, which an update need not restate.
    pub free_list_head: Option<u32>,
}

/// Every cross-reference section `startxref` and the `/Prev` chain name, newest first.
///
/// **Nothing on the opening path calls this**, and that is the point: [`read`] passes `None`
/// where this passes a recorder, so a document that never asks pays one `Option` test per
/// section and no allocation. A caller that does ask — a validator judging §7.5.4's or §7.5.6's
/// own shape — pays a second walk of the chain, which is the same four numbers and the same
/// entries [`read`] already read. Being a second walk rather than a field on [`XrefTable`] is
/// what keeps it off the launch path, which `CLAUDE.md` section 2 makes a requirement rather than a
/// preference.
///
/// Empty where the chain cannot be read at all — the file whose table [`rebuild`] recovered by
/// scanning states no sections, and saying nothing about it is the honest answer rather than
/// reporting the scan's synthesis as though the file had stated it.
///
/// A hybrid-reference file's `/XRefStm` is **not** listed. §7.5.8.4 makes it a stream the same
/// section points at for readers that understand one, not another link in `/Prev`'s chain, and a
/// caller asking which trailers the file appended in what order would be told about a section
/// the file never appended.
#[must_use]
pub fn sections(file: &FileBytes, limits: Limits) -> Vec<SectionRecord> {
    let mut record = Vec::new();
    // `read` logs `HEADER_MISSING` where the file states no header; this lists the sections of
    // the same chain. A chain past the entry budget still names the sections read before it;
    // `read` is the caller that refuses the file.
    let _ = read_from_startxref(file, chain_origin(file, limits), limits, Some(&mut record));
    record
}

/// The origin [`read`] counts the stated chain's offsets from, for the two walks that read the
/// same chain again: the header in the window; where there is none, byte zero; and where the
/// chain read from zero gave nothing, the first header further in (ADR 2960). Without the third,
/// a file with more junk than the window before its header opens through the far header while
/// its revisions and sections are counted from byte zero and found nowhere (ADR 9467).
///
/// Only a file with no header in the window pays a second look, which is the read [`read`]
/// itself made before it went further in.
fn chain_origin(file: &FileBytes, limits: Limits) -> usize {
    if let Some(at) = header_position(file) {
        return at;
    }
    let from_zero = read_from_startxref(file, 0, limits, None);
    if matches!(&from_zero, Ok(Some(table)) if !table.is_empty()) {
        return 0;
    }
    // not a repair: `read` logs `HEADER_MISSING` where no header stands anywhere, and reads
    // from byte zero then as this does.
    header_past_window(file).unwrap_or(0)
}

/// Hands `each` the cross-reference table as every revision of the file left it, oldest first.
///
/// §7.5.6 builds a document out of a chain of revisions, and a reader that wants what one of
/// them *said* — rather than what the file says now — cannot get it from [`read`], whose whole
/// job is to collapse the chain into the newest answer. This walks the same chain once and
/// applies it forwards instead, so the table handed over after the *n*th call is the one a
/// reader opening the file at the *n*th `%%EOF` would have built.
///
/// **One walk, not one per revision.** Each section is read exactly once and laid over an
/// accumulating table ([`XrefTable::lay_over`]), which is the same total work [`read`] does; a
/// caller that asked for each revision's table separately would re-read the whole chain for
/// every link in it, and a file may state 1024 of them ([`MAX_XREF_SECTIONS`]).
///
/// The table's trailer is the *effective* one for that revision — the section's own entries laid
/// over the ones it inherited — which is what §7.5.6's requirement that an added trailer restate
/// the previous one makes it. A hybrid-reference file's `/XRefStm` (§7.5.8.4) is applied before
/// its own section's entries and never announced as a revision of its own: it is a second place
/// the same section states entries, not a second `%%EOF`.
///
/// Nothing is handed over for a file whose chain cannot be read at all — the one [`rebuild`]
/// recovers by scanning states no revisions, and inventing one for it would report this reader's
/// synthesis as something the file said.
pub(crate) fn walk_revisions(file: &FileBytes, limits: Limits, mut each: impl FnMut(&XrefTable)) {
    let base = chain_origin(file, limits);
    let Some((start, _)) = find_startxref(file) else {
        return;
    };
    let mut next = start.saturating_add(base);
    let mut chain: Vec<(Section, Option<Rc<Section>>)> = Vec::new();
    let mut hybrids: BTreeMap<usize, Option<Rc<Section>>> = BTreeMap::new();
    let mut decoded = 0_usize;
    let mut visited = BTreeSet::new();
    // The same budget `read` keeps; a chain past it hands over the revisions before the cut and
    // no table of its own, since `read` has already refused the file by name.
    let mut budget = MAX_XREF_ENTRIES;
    for _ in 0..MAX_XREF_SECTIONS {
        if !visited.insert(next) || next >= file.len() {
            break;
        }
        // `lay_over` applies each section whole, so no section here needs its read position.
        let Ok(Some(section)) = read_section(file, next, base, limits, budget, 0) else {
            break;
        };
        decoded = decoded.saturating_add(section.entries.decoded());
        if decoded > MAX_XREF_BYTES {
            break;
        }
        let section = section.filed();
        budget = budget.saturating_sub(section.entries.in_use_count());
        let hybrid = section
            .trailer
            // A departure here is recorded as `XREF_CHAIN_CUT` by `read_from_startxref`, which
            // reads the same chain.
            .get("XRefStm")
            .and_then(Object::as_integer)
            .and_then(|value| usize::try_from(value).ok())
            .and_then(|at| {
                let at = at.saturating_add(base);
                // One stream any number of sections name is read once.
                hybrids
                    .entry(at)
                    .or_insert_with(|| {
                        let read = read_section(file, at, base, limits, budget, 0).ok()??;
                        decoded = decoded.saturating_add(read.entries.decoded());
                        Some(Rc::new(read.filed()))
                    })
                    .clone()
            });
        if decoded > MAX_XREF_BYTES {
            break;
        }
        if let Some(hybrid) = &hybrid {
            budget = budget.saturating_sub(hybrid.entries.in_use_count());
        }
        // not a repair: the chain `read` reads, which logs `XREF_CHAIN_CUT` where a `/Prev`
        // is not an offset; this walks the same chain's revisions.
        let previous = section
            .trailer
            .get("Prev")
            .and_then(Object::as_integer)
            .and_then(|value| usize::try_from(value).ok());
        chain.push((section, hybrid));
        match previous {
            Some(previous) => next = previous.saturating_add(base),
            None => break,
        }
    }

    let mut table = XrefTable {
        offset_origin: base,
        ..XrefTable::default()
    };
    for (section, hybrid) in chain.into_iter().rev() {
        if let Some(hybrid) = hybrid {
            table.lay_over(&hybrid, false);
        }
        table.lay_over(&section, true);
        table.newest_section_classic = Some(section.classic);
        each(&table);
    }
}

/// Reconstructs a cross-reference table by scanning the file for objects.
///
/// The other half of [`read`], and a public one (ADR 0097) because there is a second reason to
/// reach it: a cross-reference table that *parses* is not thereby a
/// table that *works*. §7.5.5 makes the trailer's `/Root` "the catalog dictionary for the PDF
/// document", so a table leading to no catalog has been disproved by the file itself, whatever it
/// parsed as — and [`crate::Document::open`] rebuilds and tries again rather than refusing. Two
/// corpus documents are exactly that: a table whose offsets a hand edit moved, complete and
/// self-consistent and pointing at the wrong bytes.
///
/// `had_header` decides only which error is reported when nothing is found.
///
/// **A scan reads every byte, so a file on disk is read whole here** ([`FileBytes::whole`]) —
/// once, and kept — and a file the process cannot hold whole is refused by name rather than
/// scanned a window at a time, because a window would read it all twice over and could not
/// carry a header that straddles two. An intact document never reaches this function
/// (ADR 0809).
///
/// **What it returns is the outermost level of the file and no more.** §7.5.7's compressed
/// objects have no header to scan for, and the table this hands back therefore names the object
/// streams themselves and not one object inside them; [`crate::Document::open`] finishes the job
/// with the pairs each stream's own header states. A caller reaching this directly gets the scan
/// alone, which is what its two callers here want.
///
/// # Errors
///
/// [`SyntaxError::NoHeader`] where the file has neither header and no objects could be found,
/// and [`SyntaxError::NoCrossReferences`] where it had one and they still could not.
pub fn rebuild(file: &FileBytes, limits: Limits, had_header: bool) -> SyntaxResult<XrefTable> {
    let input = match file.whole() {
        Ok(input) => input,
        Err(no_room) => {
            return Err(SyntaxError::NoCrossReferences {
                detail: format!(
                    "the cross-reference table was unusable and the file could not be scanned: \
                     {no_room}"
                ),
            });
        }
    };
    // A missing header does not stop this. Files lose their header to transfer damage and
    // to producers that never wrote one, and the objects after it are usually intact — so
    // refusing on the header alone rejects documents both poppler and mupdf recover and
    // read. The header is a diagnosis, not a gate: it only decides which error is reported
    // when nothing is found.
    let (mut table, stream_data) = scan(input, limits, file.shared_from(0), &[]);
    table.recovered_by_scan = true;
    table.note(&repair::XREF_REBUILT, Site::WholeFile);

    if table.is_empty() {
        if !had_header {
            return Err(SyntaxError::NoHeader {
                searched: input.len().min(HEADER_SEARCH_WINDOW),
            });
        }
        return Err(SyntaxError::NoCrossReferences {
            detail: "the cross-reference table was unusable and no object headers were found"
                .to_owned(),
        });
    }

    // A scanned table has no trailer, so find one. Without `/Root` the document cannot be
    // navigated, and the scan is the last chance to locate it.
    //
    // And in a file written entirely with cross-reference streams there is no `trailer`
    // keyword to find, because §7.5.8.1 forbids one:
    //
    // > For PDF files that use cross-reference streams entirely (that is, PDF files that are
    // > not hybrid-reference files; see 7.5.8.4, "Compatibility with applications that do not
    // > support compressed reference streams"), the keywords xref and trailer shall no longer
    // > be used.
    //
    // §7.5.8.2 says where the trailer went in such a file — a cross-reference stream's own
    // dictionary holds Table 15's entries — so that dictionary is the second place to look,
    // and looking is reading the file rather than guessing at it:
    //
    // > Cross-reference streams shall contain the required entries and may contain the
    // > optional entries shown in "Table 17 -Additional entries specific to a cross-reference
    // > stream dictionary" in addition to the entries common to all streams ("Table 5 -Entries
    // > common to all stream dictionaries") and trailer dictionaries ("Table 15 -Entries in the
    // > file trailer dictionary").
    //
    // What this recovers is the whole trailer and not only `/Root`, and `/Encrypt` is the
    // entry that makes it a correctness fix rather than a convenience: without it an encrypted
    // document whose `startxref` is wrong opens as though it were not encrypted, and every
    // string and stream in it comes back as ciphertext that nothing reports (trap 5).
    //
    // **The newest of the two kinds is asked first.** Table 17's `/Prev` lets a file whose
    // original section is a table carry updates written as streams, and §7.5.6 appends each
    // update, so the trailer furthest into the file is the newest whichever kind states it; the
    // other is asked only for a `/Root` the newer one does not name (ADR 9465).
    let mut found: Vec<(usize, Dictionary, Vec<Repair>)> = [
        find_trailer_by_scan(input, limits, &stream_data),
        find_xref_stream_trailer_by_scan(input, limits, &table),
    ]
    .into_iter()
    .flatten()
    .collect();
    found.sort_by_key(|&(at, ..)| std::cmp::Reverse(at));
    for (_, dict, parsed) in found {
        if table.trailer.get("Root").is_some() {
            break;
        }
        table.merge_trailer(&dict);
        table.note_parsed(parsed);
    }
    if table.trailer.get("Root").is_none()
        && let Some(id) = find_catalog_by_scan(input, limits, &table)
    {
        table.note(&repair::CATALOG_FOUND_BY_SCAN, Site::Object(id));
        table.trailer.insert(
            crate::object::Name::new(b"Root".to_vec()),
            Object::Reference(id),
        );
    }

    Ok(table)
}

/// Follows `startxref` and the `/Prev` chain.
///
/// `base` is where ISO 32000-2 §7.5.2 says every offset in the file is measured from:
///
/// > byte offsets shall be calculated from the PERCENT SIGN (25h)
///
/// > NOTE 1 This provision allows for arbitrary bytes preceding the %PDF- without impacting
/// > the viability of the PDF file and its byte offsets.
///
/// So a file with junk in front of its header has a *correct* cross-reference table whose
/// numbers are all short by the junk's length, and adding the header's position back is the
/// whole of the rule. Without it such a file falls through to `scan_for_objects`, which
/// recovers it — differently, and by reading the entire file rather than four numbers. One
/// corpus document has junk before its header, and no valid file can be harmed by this,
/// because a file whose header is at zero adds zero.
///
/// Returns `None` when the chain cannot be read at all, leaving the caller to scan, and
/// [`SyntaxError::LimitExceeded`] when its sections state more in-use entries than
/// [`MAX_XREF_ENTRIES`].
fn read_from_startxref(
    file: &FileBytes,
    base: usize,
    limits: Limits,
    mut record: Option<&mut Vec<SectionRecord>>,
) -> SyntaxResult<Option<XrefTable>> {
    let Some((start, searched)) = find_startxref(file) else {
        return Ok(None);
    };
    let mut next = start.saturating_add(base);
    let mut table = XrefTable {
        offset_origin: base,
        ..XrefTable::default()
    };
    if searched {
        table.note(&repair::STARTXREF_SEARCHED, Site::WholeFile);
    }
    let mut visited = BTreeSet::new();
    // Every section goes to `table.sections` in read order — newest first, and a hybrid file's
    // `/XRefStm` between its own section and the older one it precedes — which is §7.5.6's
    // precedence for a lookup and the order `XrefTable::fill` files the chain in (ADR 7485).
    let mut budget = Budget::default();
    let read_at = |at: usize, position: u32| {
        move |left: usize| read_section(file, at, base, limits, left, position)
    };
    let mut hybrids = BTreeSet::new();
    // The decoded record bytes the sections kept, against `MAX_RETAINED_RECORD_BYTES`.
    let mut retained = 0_usize;
    // Each section's place in that order, which `fill` needs once free entries are runs.
    let mut read_position = 0_u32;
    // Whether the section `next` names is one the file points at and this reader has not read:
    // true from the moment a `/Prev` is followed until the section it names is read, so it is
    // still true where the walk stopped on an unreadable offset, an offset past the file's end or
    // the section cap. `startxref` itself is no `/Prev`, and a table with nothing read is the
    // caller's to rebuild, so it starts false. [`declare_unreached`] turns it into a statement.
    let mut named_and_unread = false;

    for _ in 0..MAX_XREF_SECTIONS {
        // A cycle in the `/Prev` chain would otherwise loop until the section cap, doing
        // real work each time. Every section on a cycle was read, so nothing is unreached.
        if !visited.insert(next) {
            named_and_unread = false;
            table.note(&repair::XREF_CHAIN_CUT, Site::Offset(next));
            break;
        }
        if next >= file.len() {
            table.note(&repair::XREF_CHAIN_CUT, Site::Offset(next));
            break;
        }

        let Some(section) = budget.read(&table.sections, read_at(next, read_position))? else {
            table.note(&repair::XREF_CHAIN_CUT, Site::Offset(next));
            break;
        };
        table.note_section(&section, next);
        let trailer_unread = section.trailer_unread();
        read_position = read_position.saturating_add(1);
        budget.charge(&section.entries)?;
        named_and_unread = false;
        table.newest_section_classic.get_or_insert(section.classic);
        if let Some(record) = record.as_mut() {
            record.push(section.record(next));
        }
        table.stated_past_size = table.stated_past_size.max(section.past_size);
        table.entries_lost = table.entries_lost.saturating_add(section.lost);
        table.unread.extend(section.declared.unread);
        if read_position > 1 {
            table.merge_older_trailer(&section.trailer, next);
        } else {
            table.merge_trailer(&section.trailer);
        }
        table
            .sections
            .push(section.entries.into_stated(&mut retained));

        // A stream a newer section named already was read there, and the newer statement stands
        // for every number it gives; so it is read once however many sections name it.
        if let Some(hybrid) = hybrid_pointer(&mut table, &section.trailer, section.classic, next)
            .filter(|hybrid| hybrids.insert(*hybrid))
        {
            let extra = budget.read(
                &table.sections,
                read_at(hybrid.saturating_add(base), read_position),
            )?;
            if extra.is_none() {
                table.note(
                    &repair::XREF_CHAIN_CUT,
                    Site::Offset(hybrid.saturating_add(base)),
                );
            }
            if let Some(extra) = extra {
                table.note_section(&extra, hybrid.saturating_add(base));
                read_position = read_position.saturating_add(1);
                budget.charge(&extra.entries)?;
                table.stated_past_size = table.stated_past_size.max(extra.past_size);
                table.entries_lost = table.entries_lost.saturating_add(extra.lost);
                table.unread.extend(extra.declared.unread);
                table
                    .sections
                    .push(extra.entries.into_stated(&mut retained));
            }
        }

        // A trailer that did not read states no `/Prev`, and nothing says the chain ends here:
        // §7.5.6 links every update to the section before it through that entry, so the older
        // sections are unreached rather than absent, and their numbers go to their own headers
        // as an unreadable `/Prev`'s do (review 2326 F03, ADR 4017).
        if trailer_unread {
            named_and_unread = true;
            break;
        }
        let Some(stated) = section.trailer.get("Prev") else {
            break;
        };
        named_and_unread = true;
        // A `/Prev` that is not an offset names a section no reader can find.
        let Some(previous) = stated
            .as_integer()
            // A departure here is recorded as `XREF_CHAIN_CUT` by `declare_unreached` (below).
            .and_then(|value| usize::try_from(value).ok())
        else {
            break;
        };
        next = previous.saturating_add(base);
    }

    if named_and_unread {
        declare_unreached(&mut table);
    }
    Ok(Some(table))
}

/// The offset the `/XRefStm` of the section at `at`, whose trailer is `trailer`, names.
///
/// A hybrid-reference file's trailer may carry the entry, the offset of a stream holding entries
/// the table omits, and §7.5.8.4 has a reader that finds no entry for an object in a table's
/// section look in that stream before the section `/Prev` names; so the caller reads it before
/// `/Prev`, and its entries take precedence over older sections. An entry that is not an offset
/// ends the chain there, `XREF_CHAIN_CUT`. Table 19 places the entry in a classic table's trailer
/// only; a cross-reference stream's dictionary naming one is followed the same way and recorded
/// as `XREF_STREAM_HYBRID_POINTER`, since the standard places no such entry there (ADR 9469).
fn hybrid_pointer(
    table: &mut XrefTable,
    trailer: &Dictionary,
    classic: bool,
    at: usize,
) -> Option<usize> {
    let stated = trailer.get("XRefStm")?;
    if !classic {
        table.note(&repair::XREF_STREAM_HYBRID_POINTER, Site::Offset(at));
    }
    let offset = stated
        .as_integer()
        .and_then(|value| usize::try_from(value).ok());
    if offset.is_none() {
        table.note(&repair::XREF_CHAIN_CUT, Site::Offset(at));
    }
    offset
}

/// What is left of [`MAX_XREF_ENTRIES`] as a chain is read.
///
/// A section the open keeps unfiled is charged every record its runs hold, a bound on its in-use
/// entries known without reading one (ADR 7485). Only a section refused against that bound is
/// read again against the exact remainder, so the budget refuses what it refused when every
/// section was filed at open, and a chain far from it never counts a record.
///
/// **A section is counted at most once.** The exact remainder is kept when it is taken, with how
/// many sections it covers, so a later refusal counts only the sections read since: the counting of
/// a chain is one pass over its records however many sections follow the one that spent the bound
/// (ADR 9537).
#[derive(Debug)]
struct Budget {
    left: usize,
    /// Whether `left` is exact, which it is until a section is charged by its bound.
    exact: bool,
    /// The in-use entries of the first `counted` sections, exactly.
    in_use: usize,
    /// How many sections, in read order, `in_use` covers.
    counted: usize,
    /// How many bytes the streams read so far decoded to, against [`MAX_XREF_BYTES`].
    decoded: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            left: MAX_XREF_ENTRIES,
            exact: true,
            in_use: 0,
            counted: 0,
            decoded: 0,
        }
    }
}

impl Budget {
    /// Takes the entries in use of `records` from what is left, and counts what it decoded to.
    fn charge(&mut self, records: &Records) -> SyntaxResult<()> {
        let bound = records.in_use_bound();
        if matches!(records, Records::Stream(_)) && bound > 0 {
            self.exact = false;
        }
        self.left = self.left.saturating_sub(bound);
        self.decode(records)
    }

    /// Counts what `records` decoded to, and refuses the chain that passes [`MAX_XREF_BYTES`].
    fn decode(&mut self, records: &Records) -> SyntaxResult<()> {
        self.decoded = self.decoded.saturating_add(records.decoded());
        if self.decoded > MAX_XREF_BYTES {
            return Err(SyntaxError::LimitExceeded {
                at: 0,
                limit: "MAX_XREF_BYTES",
            });
        }
        Ok(())
    }

    /// Makes `left` exact, by counting the sections of `read_so_far` not yet counted.
    fn settle(&mut self, read_so_far: &[Stated]) {
        self.in_use = read_so_far
            .iter()
            .skip(self.counted)
            .fold(self.in_use, |sum, section| {
                sum.saturating_add(section.in_use_count())
            });
        self.counted = read_so_far.len();
        self.left = MAX_XREF_ENTRIES.saturating_sub(self.in_use);
        self.exact = true;
    }

    /// Reads one section against what is left, and again against the exact remainder where the
    /// bound refused it.
    fn read(
        &mut self,
        read_so_far: &[Stated],
        read: impl Fn(usize) -> SyntaxResult<Option<Section>>,
    ) -> SyntaxResult<Option<Section>> {
        match read(self.left) {
            Err(SyntaxError::LimitExceeded {
                limit: "MAX_XREF_ENTRIES",
                ..
            }) if !self.exact => {
                self.settle(read_so_far);
                read(self.left)
            }
            read_once => read_once,
        }
    }
}

/// Records that the sections before the one a `/Prev` could not reach held the rest of the table.
///
/// ISO 32000-2 Table 15 gives `/Size` as "\[t]he total number of entries in the PDF file's cross
/// -reference table, as defined by the combination of the original section and all update
/// sections", so the newest trailer states how many object numbers the whole chain describes.
/// Annex F says the same of a linearized file, whose first-page trailer is the only newest one
/// and whose `/Prev` is the only way to the main table (§F.3.4):
///
/// > The Size value shall be the combined number of entries in both the first-page
/// > cross-reference table and the main cross-reference table.
///
/// and §F.3.11 puts nearly every object in that main table. When its offset is wrong — the
/// bytes it names are not a section — the file has stated that entries exist for the numbers
/// below `/Size` that no section read describes, and nothing else about them. That is the shape
/// [`XrefTable::declared_and_unread`] answers for a subsection header whose entries did not
/// read: the object's own header (§7.3.10) is the file's remaining statement, and a number that
/// a section read *did* describe — a deletion included — is not asked, so §7.5.6 still decides
/// every number the newer sections mention. The cost is that a number only the unreached section
/// freed is no longer deleted, which nothing in the bytes can tell apart from an object it never
/// described. ADR 2526 has the argument.
///
/// Nothing is recorded where the trailer states no usable `/Size`: a range the file does not
/// state is not one this reader may invent.
fn declare_unreached(table: &mut XrefTable) {
    table.chain_cut = true;
    table.note(&repair::XREF_CHAIN_CUT, Site::WholeFile);
    let size = table
        .trailer
        .get("Size")
        .and_then(Object::as_integer)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    if size > 0 {
        table.unread.push((0, size));
    }
}

/// The object numbers a section's own headers declared otherwise than its entries were read:
/// `(first, count)` pairs, in the section's own order.
#[derive(Debug, Clone, Default)]
struct Declared {
    /// Those whose entries were not read. See [`XrefTable::declared_and_unread`] for what a caller may
    /// do with one and why it is not the same fact as an absent entry.
    unread: Vec<(u32, u32)>,
    /// Each subsection whose numbers [`realigned`] corrected, as the file has it.
    restated: Vec<(u32, u32)>,
}

/// One cross-reference section's entries and trailer.
struct Section {
    /// A classic table's entries in its own order, in-use apiece and free as runs, or a stream's
    /// records not yet filed.
    entries: Records,
    trailer: Dictionary,
    /// Entries §7.5.8's own arithmetic states that the stream's data does not carry.
    ///
    /// Zero for a classic table, whose short subsection is a different shape and is handled
    /// where it is read. See [`read_xref_stream`] for what states the number.
    lost: u64,
    /// What this section's own headers declared and its entries do not bear out.
    declared: Declared,
    /// Whether the section is §7.5.4's classic table, which begins with the `xref` keyword.
    ///
    /// False for §7.5.8's cross-reference stream, which has no such keyword — §7.5.8.1 forbids
    /// it in a file written entirely with streams. Carried so that [`sections`] can hand a
    /// caller the distinction, because a rule about the bytes around `xref` has no subject in a
    /// section that states none.
    classic: bool,
    /// Object 0's link where this section states object 0 free: §7.5.4's head of "the linked
    /// list of free objects", read only so that [`sections`] can hand it to a writer that adds to
    /// the list (ADR 4633). No reader resolves through it.
    free_head: Option<u32>,
    /// The repairs reading this section needed, recorded by the chain's reader at the
    /// section's offset (ADR 3477).
    repaired: Vec<&'static RepairClass>,
    /// The repairs the lexer and the parser made reading the section's own bytes — its table, its
    /// trailer dictionary, its stream's dictionary and extent — each at the offset it was made.
    ///
    /// Offsets into the window [`read_section`] read until it returns, and file offsets after: no
    /// object read here is read again through [`crate::Document`], so this is the one place these
    /// repairs can be kept (ADR 7413). Each class names the clause the bytes depart from, and a
    /// cross-reference stream's dictionary is §7.5.8.2's trailer, so a key written twice there is a
    /// trailer key read once.
    parsed: Vec<Repair>,
    /// The highest number of an in-use entry this section stated past its own `/Size`, which
    /// [`Section::ignoring_past_size`] took out of `entries`.
    past_size: Option<u32>,
}

/// A section's entries as its reader left them.
enum Records {
    /// A classic table's entries, as they were read.
    Classic(Statements),
    /// A cross-reference stream's records, decoded and not yet filed.
    Stream(StreamRecords),
}

impl Records {
    /// Every statement, filed now.
    fn statements(&self) -> Statements {
        match self {
            Self::Classic(statements) => statements.clone(),
            Self::Stream(records) => records.filed(),
        }
    }

    /// How many bytes a stream's data decoded to; a table's entries are read where they stand.
    fn decoded(&self) -> usize {
        match self {
            Self::Classic(_) => 0,
            Self::Stream(records) => records.data.len(),
        }
    }

    fn in_use_count(&self) -> usize {
        match self {
            Self::Classic(statements) => statements.in_use.len(),
            Self::Stream(records) => records.in_use_count(),
        }
    }

    /// At least [`Self::in_use_count`], and known without reading a stream's records: what
    /// the open charges [`MAX_XREF_ENTRIES`] until a section comes near it.
    fn in_use_bound(&self) -> usize {
        match self {
            Self::Classic(statements) => statements.in_use.len(),
            // not a repair: a bound on this reader's count, saturated rather than wrapped.
            Self::Stream(records) => records.runs.iter().fold(0_usize, |sum, run| {
                sum.saturating_add(usize::try_from(run.count).unwrap_or(usize::MAX))
            }),
        }
    }

    /// The shape the table keeps, filing a stream now where keeping its records would pass
    /// [`LAZY_RUNS`] or `retained`'s share of [`MAX_RETAINED_RECORD_BYTES`].
    fn into_stated(self, retained: &mut usize) -> Stated {
        match self {
            Self::Classic(statements) => Stated::Indexed(Indexed::of(statements)),
            Self::Stream(records) => {
                let kept = retained.saturating_add(records.data.len());
                if records.runs.len() <= LAZY_RUNS && kept <= MAX_RETAINED_RECORD_BYTES {
                    *retained = kept;
                    Stated::Records(records)
                } else {
                    Stated::Indexed(Indexed::of(records.filed()))
                }
            }
        }
    }
}

impl Section {
    /// The section with its records filed, which [`walk_revisions`] holds a chain of: filed, a
    /// stream of free records keeps no room for them (ADR 5806).
    fn filed(mut self) -> Self {
        if let Records::Stream(records) = &self.entries {
            let mut statements = records.filed();
            statements.in_use.shrink_to_fit();
            self.entries = Records::Classic(statements);
        }
        self
    }

    /// The section with every in-use entry numbered past its own `/Size` taken out — ISO 32000-2
    /// §7.5.5, Table 15's `/Size` row:
    ///
    /// > Any object in a cross-reference section whose number is greater than this value shall be
    /// > ignored and defined to be missing by a PDF reader.
    ///
    /// "This value" is the `/Size` of the dictionary the section is read with: a classic table's
    /// trailer, and a cross-reference stream's own dictionary, which §7.5.8.2 gives the same `/Size`
    /// entry and which a hybrid-reference file's `/XRefStm` stream carries as well. A free entry
    /// describes no object, so there is nothing to ignore and it stays. A `/Size` that does not read
    /// as a whole number states no value, and nothing is taken out on its account.
    ///
    /// **Ignored is not unstated**: the number is still one the file's references may name, so it
    /// stays in [`XrefTable::highest_stated_number`] and no writer gives it to a new object. The
    /// document is then read from what is left — §7.3.10 makes a reference to a missing object the
    /// null object — and where what is left leads to no catalogue, or nothing is left at all, the
    /// table is damaged and §C.4's rebuild reads the file's objects, as it does for any other
    /// damaged table (ADR 5933).
    fn ignoring_past_size(mut self) -> Self {
        // not a repair: a `/Size` that is not a whole number states no value, and Table 15's
        // sentence takes out nothing on account of a value the dictionary does not state.
        let size = self
            .trailer
            .get("Size")
            .and_then(Object::as_integer)
            .and_then(|size| u32::try_from(size).ok());
        if let Some(size) = size {
            match &mut self.entries {
                Records::Classic(statements) => {
                    self.past_size = statements
                        .in_use
                        .iter()
                        .map(|filed| filed.number)
                        .filter(|&number| number > size)
                        .max();
                    if self.past_size.is_some() {
                        statements.in_use.retain(|filed| filed.number <= size);
                    }
                }
                Records::Stream(records) => self.past_size = records.ignoring_past(size),
            }
        }
        self
    }

    /// What [`sections`] hands a caller of this section, read at `offset`.
    fn record(&self, offset: usize) -> SectionRecord {
        SectionRecord {
            offset,
            classic: self.classic,
            trailer: self.trailer.clone(),
            free_list_head: self.free_head,
        }
    }

    /// Whether this section's trailer could not be read, so that what it says of the sections
    /// before it is unknown rather than nothing.
    fn trailer_unread(&self) -> bool {
        self.repaired
            .iter()
            .any(|class| class.name == repair::TRAILER_UNREADABLE.name)
    }

    /// The section with [`Self::parsed`]'s offsets, counted from the start of the window it was
    /// read from, moved to file offsets: the window begins at `offset`.
    fn placed_at(mut self, offset: usize) -> Self {
        for repair in &mut self.parsed {
            *repair = repair.placed(offset, None);
        }
        self
    }
}

/// How many bytes a cross-reference section's window starts with.
///
/// A classic table is about twenty bytes an entry, so this holds a section of some three
/// thousand objects at the first read; a larger one, or a cross-reference stream whose data is
/// longer, has the window doubled by [`FileBytes::parse_from`] until the parse examined
/// nothing at its end, and the section is read again from the start each time. The cost of
/// that is at most one more parse of the same section than a whole file pays, and it is paid
/// only on disk. Larger would read bytes most files do not have here: the tail of a file is
/// the trailer and the table, not a megabyte of either.
const SECTION_WINDOW: usize = 64 * 1024;

/// How many bytes a look at an object's header — `N G obj` — starts with.
const HEADER_WINDOW: usize = 64;

/// Reads either a classic `xref` table or a cross-reference stream at `offset`.
///
/// `budget` is how many in-use entries the section may state ([`MAX_XREF_ENTRIES`] less what the
/// sections read before it stated); a section past it is refused by name rather than read in
/// part, because a table missing the entries past a cut reads as a different document.
fn read_section(
    file: &FileBytes,
    offset: usize,
    base: usize,
    limits: Limits,
    budget: usize,
    read_position: u32,
) -> SyntaxResult<Option<Section>> {
    let past_budget = || SyntaxError::LimitExceeded {
        at: offset,
        limit: "MAX_XREF_ENTRIES",
    };
    file.parse_from(offset, SECTION_WINDOW, |input, at, _| {
        // A classic table begins with the `xref` keyword.
        let mut lexer = crate::lexer::Lexer::at(input, 0);
        if lexer.next_token() == Some(crate::Token::Keyword(b"xref")) {
            // Twenty bytes an entry (§7.5.4), so the window the table was read from has
            // already bounded what reading it cost; the budget is the same one a stream meets.
            let section =
                match read_classic_table(file, &mut lexer, base, limits, read_position, budget) {
                    Some(section) if section.entries.in_use_count() > budget => Err(past_budget()),
                    section => Ok(section.map(|mut section| {
                        section.parsed.extend_from_slice(lexer.repairs());
                        section.placed_at(at)
                    })),
                };
            return (section, lexer.examined());
        }

        // Otherwise expect `N G obj` introducing a cross-reference stream.
        let mut parser = Parser::at(input, 0, limits);
        let section =
            match parser.parse_indirect_object() {
                Ok((_, object)) => object.as_stream().map_or(Ok(None), |stream| {
                    match read_xref_stream(stream, base, limits, budget) {
                        Some(StreamRead::Read(mut section)) => {
                            section.parsed.extend_from_slice(parser.repairs());
                            Ok(Some((*section).placed_at(at)))
                        }
                        Some(StreamRead::PastBudget) => Err(past_budget()),
                        None => Ok(None),
                    }
                }),
                Err(_) => Ok(None),
            };
        (section, parser.examined())
    })
    .map(|section| section.map(Section::ignoring_past_size))
}

/// Reads a classic `xref` table, with `lexer` positioned just after the keyword.
///
/// The lexer is the caller's so that how far the reading looked comes back with the section:
/// its input is a window of the file where the file is on disk, and [`read_section`] hands the
/// lexer's [`crate::Lexer::examined`] to the window's reader. `file` is for the one thing a
/// window cannot answer, which is what the object at an entry's offset calls itself.
fn read_classic_table(
    file: &FileBytes,
    lexer: &mut crate::lexer::Lexer<'_>,
    base: usize,
    limits: Limits,
    read_position: u32,
    budget: usize,
) -> Option<Section> {
    let mut entries = Vec::new();
    let mut declared = Declared::default();
    let mut repaired: Vec<&'static RepairClass> = Vec::new();
    let mut free_head = None;
    // Each subsection's lowest and highest number, for §7.5.4's one entry per number.
    let mut spans: Vec<(u32, u32)> = Vec::new();

    loop {
        let rewind = lexer.position();
        match lexer.next_token() {
            // A subsection header: first object number and count.
            Some(crate::Token::Integer(first)) => {
                let Some(crate::Token::Integer(count)) = lexer.next_token() else {
                    break;
                };
                let first = u32::try_from(first).ok()?;
                // A count: only a negative or oversized one is refused, which the class names.
                let count = u32::try_from(count).unwrap_or_else(|_| {
                    repaired.push(&repair::XREF_ENTRIES_LOST);
                    0
                });
                let mut subsection = Vec::new();

                for index in 0..count {
                    // Each entry is `oooooooooo ggggg n` — but the fixed 20-byte layout is
                    // widely got wrong, so an entry that does not keep it exactly is tokenised
                    // rather than sliced ([`fixed_entry`] says why the two readings agree).
                    //
                    // A subsection whose declared count overruns the entries actually
                    // present runs straight into whatever follows them, which is normally
                    // the `trailer` keyword. So each abandoned entry rewinds first: reading
                    // on from *after* the offending token steps over that keyword, and the
                    // section then has no trailer, no `/Root`, and no pages — from a
                    // document whose every object is intact. `outline_goto_action.pdf`
                    // declares twelve entries and supplies eleven.
                    let entry_at = lexer.position();
                    // not a repair: the generation an entry states is read from the object's own
                    // header (ISO 32000-2 §7.3.10), which is where `Document` takes it.
                    let Some((position, kind)) = classic_entry(lexer, entry_at) else {
                        note_subsection_reach(lexer, entry_at, count.saturating_sub(index), budget);
                        let read = realigned(file, subsection, &mut declared, &mut repaired);
                        spans.extend(span_of(&read));
                        note_overlapping_subsections(&mut spans, &mut repaired);
                        entries.extend(read);
                        declared
                            .unread
                            .push((first.saturating_add(index), count.saturating_sub(index)));
                        return Some(finish(
                            Statements::of_classic(entries, read_position),
                            declared,
                            lexer,
                            entry_at,
                            limits,
                            repaired,
                            free_head,
                        ));
                    };

                    // `f` marks a free entry: the object number names nothing *in this
                    // section*, and it is recorded as such so that an older section cannot
                    // fill it back in (§7.5.6). The free list's own chain — the next free
                    // object's number, which is what `position` holds here — is a writer's
                    // structure and nothing a reader resolves consults it.
                    let Ok(number) =
                        u32::try_from(u64::from(first).saturating_add(u64::from(index)))
                    else {
                        continue;
                    };
                    if kind == b"n" {
                        if let Ok(position) = usize::try_from(position) {
                            subsection.push((
                                number,
                                Some(Location::Offset(position.saturating_add(base))),
                            ));
                        } else {
                            declared.unread.push((number, 1));
                        }
                    } else if kind == b"f" {
                        if number == 0 {
                            // not a repair: a link no object number holds names no list member,
                            // and no reader resolves through it (ADR 4633).
                            free_head = u32::try_from(position).ok();
                        }
                        subsection.push((number, None));
                    } else {
                        // §7.5.4's third field is "the keyword n" or "the keyword f" and
                        // nothing else, so a run of regular characters that merely begins with
                        // one — `n\x1f`, where the entry's two-byte end-of-line is not one of
                        // the three the clause allows — says neither *in use* nor *free*. It is
                        // therefore an entry this reader did not read rather than a deletion.
                        declared.unread.push((number, 1));
                    }
                }
                let read = realigned(file, subsection, &mut declared, &mut repaired);
                spans.extend(span_of(&read));
                entries.extend(read);
            }
            Some(crate::Token::Keyword(word)) if word == b"trailer" => {
                note_overlapping_subsections(&mut spans, &mut repaired);
                let (trailer, parsed) = trailer_after_keyword(lexer, limits, &mut repaired);
                return Some(Section {
                    entries: Records::Classic(Statements::of_classic(entries, read_position)),
                    trailer,
                    lost: 0,
                    declared,
                    classic: true,
                    free_head,
                    repaired,
                    parsed,
                    past_size: None,
                });
            }
            _ => {
                lexer.seek(rewind);
                break;
            }
        }
    }

    note_overlapping_subsections(&mut spans, &mut repaired);
    let at = lexer.position();
    Some(finish(
        Statements::of_classic(entries, read_position),
        declared,
        lexer,
        at,
        limits,
        repaired,
        free_head,
    ))
}

/// A subsection's lowest and highest number as read: its entries ascend, so the first and the
/// last. Nothing for a subsection that read no entry.
fn span_of(read: &[(u32, Option<Location>)]) -> Option<(u32, u32)> {
    Some((read.first()?.0, read.last()?.0))
}

/// How many bytes one classic entry is: §7.5.4's "\[e]ach entry shall be exactly 20 bytes long,
/// including the end-of-line marker".
const CLASSIC_ENTRY_BYTES: usize = 20;

/// The next classic entry's first field and keyword, read by [`fixed_entry`] where the entry keeps
/// §7.5.4's layout and tokenised otherwise; `None` where three tokens do not make an entry.
fn classic_entry<'a>(
    lexer: &mut crate::lexer::Lexer<'a>,
    entry_at: usize,
) -> Option<(i64, &'a [u8])> {
    if let Some((end, position, kind)) = fixed_entry(lexer.input(), entry_at) {
        lexer.seek(end);
        return Some((position, kind));
    }
    let (
        Some(crate::Token::Integer(position)),
        Some(crate::Token::Integer(_generation)),
        Some(crate::Token::Keyword(kind)),
    ) = (lexer.next_token(), lexer.next_token(), lexer.next_token())
    else {
        return None;
    };
    Some((position, kind))
}

/// One classic entry read by its fixed layout, where it keeps that layout exactly: the offset
/// one past it, its first field, and its keyword.
///
/// ISO 32000-2 §7.5.4:
///
/// > Each entry shall be exactly 20 bytes long, including the end-of-line marker.
///
/// and the in-use entry is `nnnnnnnnnn ggggg n eol`, ten digits, a SPACE, five digits, a SPACE,
/// the keyword, and an end-of-line of "SP CR, SP LF, or CR LF" (the free entry the same with
/// `f`). The entry starts at the first non-white-space byte from `from`, which is where the
/// lexer's next token would start.
///
/// **Where the twenty bytes are exactly that, this is the tokeniser's reading and not a second
/// one**: two integers of plain digits and a one-letter keyword are the three tokens
/// [`crate::Lexer::next_token`] returns for them, with no repair, and the end-of-line it does not
/// consume is white space it skips before the next token. Anything else — a short or long entry,
/// a comment, a sign, a two-byte keyword, another end-of-line — answers `None`, and the caller
/// tokenises the entry, so every repair a malformed entry meets is reached by the tokeniser.
///
/// What it buys, under callgrind (ADR 7749): ITU-T H.264's open, a classic table of 114 685
/// entries, from 110.1 M instructions to 72.0 M with the window already sized by
/// [`note_subsection_reach`], about 330 instructions an entry. What it costs is this function: a
/// second place that knows an entry's shape, held to the tokeniser's answer by
/// `a_fixed_entry_reads_as_its_tokens`.
fn fixed_entry(input: &[u8], from: usize) -> Option<(usize, i64, &'static [u8])> {
    let white = input
        .get(from..)?
        .iter()
        .take_while(|byte| crate::lexer::is_whitespace(**byte))
        .count();
    let start = from.checked_add(white)?;
    let end = start.checked_add(CLASSIC_ENTRY_BYTES)?;
    // not a repair: fewer than twenty bytes left is no fixed entry, and the caller tokenises what
    // is there; a slice of exactly twenty bytes always converts to the array.
    let entry: &[u8; CLASSIC_ENTRY_BYTES] = input.get(start..end)?.try_into().ok()?;
    let [
        offset @ ..,
        b' ',
        g0,
        g1,
        g2,
        g3,
        g4,
        b' ',
        kind @ (b'n' | b'f'),
        e0,
        e1,
    ] = *entry
    else {
        return None;
    };
    let digits = |bytes: &[u8]| bytes.iter().all(u8::is_ascii_digit);
    if !digits(&offset) || !digits(&[g0, g1, g2, g3, g4]) {
        return None;
    }
    if !matches!((e0, e1), (b' ', b'\r' | b'\n') | (b'\r', b'\n')) {
        return None;
    }
    // Ten decimal digits are at most 9 999 999 999, which an `i64` holds.
    let position = offset.iter().try_fold(0_i64, |value, digit| {
        value.checked_mul(10)?.checked_add(i64::from(digit & 0x0f))
    })?;
    let kind: &'static [u8] = if kind == b'n' { b"n" } else { b"f" };
    Some((end, position, kind))
}

/// Says how far a subsection the window ended inside reaches, so that the next window holds it.
///
/// A file on disk is read through a window that [`FileBytes::parse_from`] doubles and reads
/// again from its start whenever the reading used all of it. Doubling alone would read a table
/// of 114 685 entries (ITU-T H.264) from a 64 KiB window up seven times over, about 2.8 times
/// its length. When the entry at `entry_at` does not fit in the bytes present, the subsection's
/// own count says where it ends — `left` entries of [`CLASSIC_ENTRY_BYTES`], and a
/// [`SECTION_WINDOW`] beyond for the trailer — and saying so makes the next window that long
/// rather than twice the last. Under callgrind that open falls from 222.8 M instructions to
/// 110.1 M (ADR 7749).
///
/// It decides nothing about the section: the window is read again from its start, every entry
/// is read by the same rules, and a count the entries do not bear out ends the reading where the
/// entries end. The reach is capped at `budget` entries, which is as many in-use entries as the
/// section may state ([`MAX_XREF_ENTRIES`] less the sections before it), so a header's count
/// alone cannot ask for more bytes than a section the budget accepts could need; past that cap
/// the window doubles.
fn note_subsection_reach(
    lexer: &mut crate::lexer::Lexer<'_>,
    entry_at: usize,
    left: u32,
    budget: usize,
) {
    if entry_at.saturating_add(CLASSIC_ENTRY_BYTES) <= lexer.input().len() {
        return;
    }
    // not a repair: a read plan sized from the subsection's count, capped by the entry budget,
    // and no statement about what the file contains.
    let entries = usize::try_from(left).unwrap_or(usize::MAX).min(budget);
    lexer.note_examined(
        entry_at
            .saturating_add(entries.saturating_mul(CLASSIC_ENTRY_BYTES))
            .saturating_add(SECTION_WINDOW),
    );
}

/// The trailer dictionary that follows the `trailer` keyword at the lexer's cursor, beside the
/// repairs parsing it needed at offsets into the lexer's input (ADR 7413). One that does not read
/// is the empty dictionary, recorded in `repaired` as unreadable.
fn trailer_after_keyword(
    lexer: &mut crate::lexer::Lexer<'_>,
    limits: Limits,
    repaired: &mut Vec<&'static RepairClass>,
) -> (Dictionary, Vec<Repair>) {
    let mut parser = Parser::at(lexer.input(), lexer.position(), limits);
    let trailer = parser
        .parse_object()
        .ok()
        .and_then(|object| object.as_dict().cloned())
        .unwrap_or_else(|| {
            repaired.push(&repair::TRAILER_UNREADABLE);
            Dictionary::default()
        });
    lexer.note_examined(parser.examined());
    (trailer, parser.repairs().to_vec())
}

/// How many of a subsection's in-use entries are checked against the objects they point at.
///
/// The check costs one `N G obj` header read apiece and runs once per subsection, so it is a
/// handful of reads for a whole file: a table has one subsection, an incremental update adds
/// one per revision, and a cross-reference *stream* has none of this at all. Four rather than
/// one because a single witness cannot tell a displaced subsection from a single wrong offset,
/// and rather than all of them because 101 318 header reads on the specification's own PDF is
/// exactly the eager work `CLAUDE.md`'s startup rule forbids.
const SUBSECTION_WITNESSES: usize = 4;

/// Corrects a subsection whose entries are all filed under the wrong object number.
///
/// # The two statements this reconciles
///
/// §7.5.4 says a subsection's header gives "the object number of the first object in this
/// subsection", and that each in-use entry's offset gives "the number of bytes from the
/// beginning of the PDF file to the beginning of the object". §7.3.10 makes the object at
/// that offset begin by naming itself:
///
/// > The definition of an indirect object in a PDF file shall consist of its object number and
/// > generation number (separated by white-space), followed by the value of the object bracketed
/// > between the keywords obj and endobj
///
/// So a file states which object an entry describes **twice**, and where the two disagree by
/// the *same* amount for every entry checked, it is the subsection header that is wrong: the
/// entries are a contiguous run — §7.5.4 requires that — and a run displaced by one is still
/// a run. The object headers win, because each is written next to the bytes it describes.
///
/// # Why a whole subsection rather than an object at a time
///
/// `issue7229.pdf` is the witness and it shows why a per-object repair is not enough. Its
/// first section declares `1 7` and then lists seven entries beginning with object 0's free
/// entry — §7.5.4's "\[t]he first entry in the table (object number 0) shall always be free
/// and shall have a generation number of 65,535" — so every entry is filed one number too
/// high. Repairing only the in-use entries leaves that free entry standing as object 1, and
/// object 1 is the page's image: the page then draws *nothing*, which is worse than the wrong
/// page it drew before. A displacement is a property of the subsection, so the subsection is
/// what gets corrected, free entries included.
///
/// # What it will not do
///
/// Nothing, unless at least two in-use entries agree on the same non-zero displacement. One
/// witness cannot distinguish a misdeclared subsection from a single stale offset, and
/// shifting a whole subsection on that evidence would turn one broken object into all of
/// them.
fn realigned(
    file: &FileBytes,
    subsection: Vec<(u32, Option<Location>)>,
    declared: &mut Declared,
    repaired: &mut Vec<&'static RepairClass>,
) -> Vec<(u32, Option<Location>)> {
    let witnesses: Vec<Option<i64>> = subsection
        .iter()
        .filter_map(|(number, location)| match location {
            Some(Location::Offset(offset)) => Some((*number, *offset)),
            _ => None,
        })
        .take(SUBSECTION_WITNESSES)
        .map(|(number, offset)| {
            header_number_at(file, offset)
                .map(|actual| i64::from(number).saturating_sub(i64::from(actual)))
        })
        .collect();

    if witnesses.len() < 2 {
        return subsection;
    }
    let Some(Some(displacement)) = witnesses.first().copied() else {
        return subsection;
    };
    if displacement == 0 || !witnesses.iter().all(|found| *found == Some(displacement)) {
        return subsection;
    }
    repaired.push(&repair::XREF_SUBSECTION_REALIGNED);
    // The numbers the header gave the entries that were read; one that was not is unread already.
    declared.restated.extend(
        span_of(&subsection)
            .map(|(first, last)| (first, last.saturating_sub(first).saturating_add(1))),
    );

    subsection
        .into_iter()
        .filter_map(|(number, location)| {
            let corrected = i64::from(number).checked_sub(displacement)?;
            u32::try_from(corrected)
                .ok()
                .map(|number| (number, location))
        })
        .collect()
}

/// The object number an indirect object at `offset` gives for itself, per §7.3.10.
///
/// Reads the header alone — two integers and `obj` — rather than parsing the object, because
/// the object may be an 800 KB image and the question is only what it calls itself.
fn header_number_at(file: &FileBytes, offset: usize) -> Option<u32> {
    file.parse_from(offset, HEADER_WINDOW, |input, _, _| {
        let mut lexer = crate::lexer::Lexer::at(input, 0);
        (header_number(&mut lexer), lexer.examined())
    })
}

/// The object number of the `N G obj` header at the lexer's cursor, if one is there.
fn header_number(lexer: &mut crate::lexer::Lexer<'_>) -> Option<u32> {
    let Some(crate::Token::Integer(number)) = lexer.next_token() else {
        return None;
    };
    let Some(crate::Token::Integer(_generation)) = lexer.next_token() else {
        return None;
    };
    let Some(crate::Token::Keyword(keyword)) = lexer.next_token() else {
        return None;
    };
    if keyword != b"obj" {
        return None;
    }
    // not a repair: this asks what an object calls itself, and a number no object can have
    // (§7.3.10) is no header; the realignment it witnesses for logs its own class.
    u32::try_from(number).ok()
}

/// Builds a section, looking for a trailer from `offset` onwards in the lexer's input.
fn finish(
    entries: Statements,
    declared: Declared,
    lexer: &mut crate::lexer::Lexer<'_>,
    offset: usize,
    limits: Limits,
    mut repaired: Vec<&'static RepairClass>,
    free_head: Option<u32>,
) -> Section {
    let (trailer, looked, parsed) = find_trailer_from(lexer.input(), offset, limits);
    lexer.note_examined(looked);
    // The section ended without its `trailer` keyword where §7.5.5 puts it, so what follows
    // was searched for.
    repaired.push(if trailer.is_some() {
        &repair::TRAILER_FOUND_BY_SCAN
    } else {
        &repair::TRAILER_UNREADABLE
    });
    Section {
        entries: Records::Classic(entries),
        trailer: trailer.unwrap_or_default(),
        lost: 0,
        declared,
        classic: true,
        free_head,
        repaired,
        parsed,
        past_size: None,
    }
}

/// Reads a cross-reference stream: PDF 1.5's replacement for the classic table.
///
/// Entries are binary fields whose widths `/W` gives.
///
/// The data is decoded here rather than by the caller, because it cannot be decoded
/// anywhere else: resolving an indirect `/Filter` would need the cross-reference table
/// this function is building. The specification requires a cross-reference stream's own
/// entries to be direct for exactly that reason, so reading them straight from the
/// dictionary is correct as well as necessary.
///
/// These streams are almost always `FlateDecode` with `/Predictor 12`, so this path is the
/// normal one for any PDF written since 1.5 — not an edge case.
fn read_xref_stream(
    stream: &crate::object::Stream,
    base: usize,
    limits: Limits,
    budget: usize,
) -> Option<StreamRead> {
    let mut repaired: Vec<&'static RepairClass> = Vec::new();
    let data = decode_direct(stream, limits, &mut repaired)?;

    let (widths, index) = stream_fields(&stream.dict, &mut repaired)?;

    // Table 17: "[t]he sum of the items shall be the total length of each entry". A sum no
    // integer holds describes no entry, so the section is refused and the file is read by its
    // headers, as a table that cannot be read is; an unchecked sum was a panic under overflow
    // checks from three integers of the file's (review 2490, N11).
    let row = widths
        .iter()
        .try_fold(0_usize, |sum, width| sum.checked_add(*width))?;
    if row == 0 {
        return None;
    }
    // `/W` describes the stream, not the record, so it is resolved into byte ranges once here
    // rather than once per entry. `RecordLayout` says what that was costing.
    let layout = RecordLayout::of(&widths);

    // §7.5.8's own arithmetic for how long this stream is, which Table 17 states of `/W`: "[t]he
    // sum of the items shall be the total length of each entry; it can be used with the Index
    // array to determine the starting position of each subsection." That plus §7.3.8.2's rule
    // for every stream "from whose attributes a length can be inferred" — "[a]ll of these
    // constraints shall be consistent" — makes a short cross-reference stream checkable without
    // knowing whether a filter failed or a producer simply wrote too little.
    let stated: u64 = index
        .chunks(2)
        .filter_map(|pair| pair.get(1).copied())
        // not a repair: the stated count is already clamped non-negative, so the conversion is an
        // arithmetic guard on this reader's total.
        .map(|count| u64::try_from(count.max(0)).unwrap_or(0))
        // Saturating, because three counts of `i64::MAX` pass `u64::MAX`, and the total is only
        // compared with what the data carries, which no saturated total is below (N11's shape).
        .fold(0, u64::saturating_add);
    // not a repair: the number of records the data carries, this reader's count, not a value the
    // file states.
    let carried = u64::try_from(data.len().checked_div(row).unwrap_or(0)).unwrap_or(u64::MAX);
    let lost = stated.saturating_sub(carried);

    // A stream past the budget is refused having cost its decode and no more (ADR 3257), so its
    // in-use records are counted from their type bytes before anything is held. **Only a stream
    // that could be past it is counted** (ADR 3305): no record is read beyond the `/Index` total or
    // the data's end, so where the fewer of those two is within the budget, no stream's in-use
    // entries can pass it. Counting is one more pass over every record — 2.4 M instructions of the
    // 56.4 M that open ISO 32000-2's sponsored edition, 4.2 % — for an answer every file within the
    // budget already has.
    // not a repair: a bound taken from this reader's two counts, not a value the file states.
    let readable = usize::try_from(stated.min(carried)).unwrap_or(usize::MAX);
    if readable > budget && in_use_records(&data, row, &layout, &index) > budget {
        return Some(StreamRead::PastBudget);
    }
    // A type 1 or 2 record whose fields no location here can hold is read as free, and that is a
    // repair. It is looked for in a pass of its own, and only where `/W` makes one possible, so
    // that the records a lookup reads carry no test for it (ADR 3561).
    if layout.can_overflow_a_location() && unrepresentable_records(&data, row, &layout, &index) {
        repaired.push(&repair::XREF_STREAM_RECORD);
    }
    let free_head = object_zero_link(&data, row, &layout, &index);
    // The records are kept, not filed (ADR 7485): a lookup reads the one its number falls in.
    let (records, stopped) = StreamRecords::of(data, row, layout, &index, base);
    if records.refuses_a_record() {
        return None;
    }
    Some(StreamRead::Read(Box::new(Section {
        entries: Records::Stream(records),
        trailer: stream.dict.clone(),
        lost,
        declared: Declared {
            unread: stopped.map_or_else(Vec::new, |(pair_index, reached)| {
                subsections_from(&index, pair_index, reached)
            }),
            restated: Vec::new(),
        },
        classic: false,
        free_head,
        repaired,
        parsed: Vec::new(),
        past_size: None,
    })))
}

/// Where a cross-reference stream's data stopped carrying whole records: the subsection's place
/// in `/Index`, and the record reached in it.
type Stopped = (usize, i64);

/// A cross-reference stream's `/W` and `/Index` (with `/Size` behind the latter's default), read
/// as far as they go, ISO 32000-2 §7.5.8.2 Table 17; `None` where `/W` is not an array of three.
/// A field of the wrong type or shape is a repair, recorded in `repaired`.
fn stream_fields(
    dict: &Dictionary,
    repaired: &mut Vec<&'static RepairClass>,
) -> Option<(Vec<usize>, Vec<i64>)> {
    let mut fields_repaired = false;
    let widths: Vec<usize> = dict
        .get("W")?
        .as_array()?
        .iter()
        .map(|entry| {
            entry
                .as_integer()
                // A departure here sets `fields_repaired`, recorded as `XREF_STREAM_FIELDS`
                // (below).
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or_else(|| {
                    fields_repaired = true;
                    0
                })
        })
        .collect();
    if widths.len() < 3 {
        return None;
    }

    let size = dict
        .get("Size")
        .and_then(Object::as_integer)
        // A departure here is recorded as `XREF_STREAM_FIELDS` (below).
        .and_then(|size| u32::try_from(size).ok());
    fields_repaired |= size.is_none();
    let size = size.unwrap_or(0);

    // `/Index` gives (first, count) pairs; its absence means one subsection from zero.
    let index: Vec<i64> = dict.get("Index").and_then(Object::as_array).map_or_else(
        || vec![0, i64::from(size)],
        |items| {
            let integers: Vec<i64> = items.iter().filter_map(Object::as_integer).collect();
            fields_repaired |= integers.len() != items.len() || !integers.len().is_multiple_of(2);
            integers
        },
    );
    let (misshapen, overlapping) = index_departures(&index);
    fields_repaired |= misshapen;
    if fields_repaired {
        repaired.push(&repair::XREF_STREAM_FIELDS);
    }
    if overlapping {
        repaired.push(&repair::XREF_ENTRY_DUPLICATED);
    }
    Some((widths, index))
}

/// How an `/Index` departs from §7.5.8.2's Table 17, which says of it
///
/// > The first integer shall be the first object number in the subsection; the second integer
/// > shall be the number of entries in the subsection The array shall be sorted in ascending order
/// > by object number. Subsections cannot overlap; an object number shall have no more than one
/// > entry in a section.
///
/// The first answer is whether some pair's first integer is no object number or the pairs are
/// out of order, both `XREF_STREAM_FIELDS`; the second whether two pairs state one number, which
/// is §7.5.4's duplicate entry and `XREF_ENTRY_DUPLICATED` (ADR 9464). An `/Index` kept to the
/// rule costs one pass over its pairs; only one that is not is sorted.
fn index_departures(index: &[i64]) -> (bool, bool) {
    let pairs = || {
        index
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[first, count]| (first, count))
    };
    let misshapen = pairs().any(|(first, _)| u32::try_from(first).is_err())
        || pairs()
            .zip(pairs().skip(1))
            .any(|((before, _), (after, _))| after < before);
    // A pair that states no record states no number, so it overlaps nothing.
    let spans = || {
        pairs()
            .filter(|&(_, count)| count > 0)
            .map(|(first, count)| (first, first.saturating_add(count)))
    };
    let overlap = |(_, end): (i64, i64), (next, _): (i64, i64)| next < end;
    let overlapping = if misshapen {
        let mut sorted: Vec<(i64, i64)> = spans().collect();
        sorted.sort_unstable();
        sorted
            .iter()
            .zip(sorted.iter().skip(1))
            .any(|(&before, &after)| overlap(before, after))
    } else {
        spans()
            .zip(spans().skip(1))
            .any(|(before, after)| overlap(before, after))
    };
    (misshapen, overlapping)
}

/// Records `XREF_ENTRY_DUPLICATED` where two of a classic section's subsections state one object
/// number, which §7.5.4 forbids:
///
/// > A given object number shall not have an entry in more than one subsection within a single
/// > section.
///
/// `spans` is each subsection's lowest and highest number as read, which is after any
/// renumbering [`realigned`] made; a section of one subsection, every update's usual shape, is
/// asked nothing (ADR 9464).
fn note_overlapping_subsections(
    spans: &mut [(u32, u32)],
    repaired: &mut Vec<&'static RepairClass>,
) {
    if spans.len() < 2 {
        return;
    }
    spans.sort_unstable();
    if spans
        .iter()
        .zip(spans.iter().skip(1))
        .any(|(&(_, highest), &(next, _))| next <= highest)
    {
        repaired.push(&repair::XREF_ENTRY_DUPLICATED);
    }
}

/// What reading a cross-reference stream came to, where it came to anything.
enum StreamRead {
    /// The section, as far as the data carried it.
    Read(Box<Section>),
    /// The stream states more in-use entries than the budget left; see [`MAX_XREF_ENTRIES`].
    PastBudget,
}

/// How many of the records `/Index` states and the data carries are Table 18's types 1 and 2.
///
/// Counted from the type field alone, which is one byte in every file anyone writes; a record
/// with no type field is type 1 (Table 17's `/W`: "If the first element is zero, the type field
/// shall not be present, and shall default to Type 1").
// not a repair: a count that sizes the budget check only; the records themselves are read, and
// repaired, elsewhere.
fn in_use_records(data: &[u8], row: usize, layout: &RecordLayout, index: &[i64]) -> usize {
    let stated: usize = index
        .chunks(2)
        .filter_map(|pair| pair.get(1).copied())
        .map(|count| usize::try_from(count).unwrap_or(0))
        .fold(0, usize::saturating_add);
    data.chunks_exact(row)
        .take(stated)
        .filter(|record| {
            let kind = layout.fields[0]
                .and_then(|(at, end)| record.get(at..end))
                .map_or(1, big_endian);
            matches!(kind, 1 | 2)
        })
        .count()
}

/// The object numbers `/Index` states from the record a short stream stopped at onwards.
///
/// The other half of [`XrefTable::entries_lost`]: that count says *how many* numbers the file
/// meant to describe and this reader read nothing about, and this says *which*. §7.5.8.2's
/// `/Index` is what states them — "\[a]n array containing a pair of integers for each subsection
/// in this section" — so a number inside a declared subsection whose record the data does not
/// carry has been mentioned by the file and not described by it, which is
/// [`XrefTable::declared_and_unread`]'s subject.
fn subsections_from(index: &[i64], from_pair: usize, reached: i64) -> Vec<(u32, u32)> {
    let mut unread = Vec::new();
    for (pair_index, pair) in index.chunks(2).enumerate().skip(from_pair) {
        let (Some(&pair_first), Some(&count)) = (pair.first(), pair.get(1)) else {
            break;
        };
        let reached = if pair_index == from_pair { reached } else { 0 };
        // A pair whose first number no object number holds mentions no number (ADR 9463).
        let (Ok(start), Ok(remaining)) = (
            u32::try_from(pair_first.saturating_add(reached)),
            u32::try_from(count.max(0).saturating_sub(reached).max(0)),
        ) else {
            continue;
        };
        unread.push((start, remaining));
    }
    unread
}

/// Where each of Table 18's three fields sits inside one record.
///
/// `/W` is a property of the *stream*: §7.5.8.2's Table 17 says of it
///
/// > The sum of the items shall be the total length of each entry; it can be used with the Index
/// > array to determine the starting position of each subsection.
///
/// so every record in a stream has the same three fields at the same three offsets, and turning
/// `/W` into those offsets is work that belongs once per stream. It was being done once per
/// *entry* — a `take(3)` over `/W`, a running offset and a bounds check apiece — which on ISO
/// 32000-2 is 101 318 times and made [`entry_location`] a quarter of `Document::open` (ADR 0677).
#[derive(Debug, Clone)]
struct RecordLayout {
    /// The half-open byte range each field occupies, in Table 18's order.
    ///
    /// `None` is Table 17's absent field — "\[a] value of zero for an element in the W array
    /// indicates that the corresponding field shall not be present in the stream" — which takes
    /// its default and reads no bytes.
    fields: [Option<(usize, usize)>; 3],
}

impl RecordLayout {
    /// Resolves the first three elements of `/W`.
    ///
    /// The caller has already refused a `/W` of fewer than three elements, so a shorter slice
    /// here would leave later fields absent rather than misplaced.
    fn of(widths: &[usize]) -> Self {
        let mut fields = [None; 3];
        let mut at = 0usize;
        for (field, &width) in fields.iter_mut().zip(widths) {
            if width == 0 {
                continue;
            }
            // Saturating, so that a `/W` no address space can hold yields a range past the end
            // of every record and is refused where the record is read, rather than here: an
            // `/Index` that declares no entries reads no record and is not refused at all.
            let end = at.saturating_add(width);
            *field = Some((at, end));
            at = end;
        }
        Self { fields }
    }

    /// Whether a record could state a type 1 offset or a type 2 stream number or index past what
    /// [`Location`] holds: only where the second or third field is wider than four bytes, which no
    /// usual `/W` is.
    fn can_overflow_a_location(&self) -> bool {
        self.fields[1..]
            .iter()
            .flatten()
            .any(|(at, end)| end.saturating_sub(*at) > size_of::<u32>())
    }
}

/// Whether a record [`read_xref_stream`] reads is a type 1 or 2 record whose fields no
/// [`Location`] can hold, which [`entry_location`] reads as free: the same records in the same
/// order as that loop, each tested.
///
/// Out of line and cold: it runs only for a `/W` no usual producer writes, and inlined it would
/// share the record loop's registers in the section reader (ADR 3561).
#[cold]
#[inline(never)]
fn unrepresentable_records(data: &[u8], row: usize, layout: &RecordLayout, index: &[i64]) -> bool {
    let mut cursor = 0usize;
    for pair in index.chunks(2) {
        let (Some(&first), Some(&count)) = (pair.first(), pair.get(1)) else {
            break;
        };
        for offset in 0..count.max(0) {
            let Some(record) = data.get(cursor..cursor.saturating_add(row)) else {
                return false;
            };
            cursor = cursor.saturating_add(row);
            // A record no object number reaches is read by nothing, and takes its bytes all the
            // same: a pair whose first number is not one, or a number past `u32` (ADR 9463).
            if u32::try_from(first.saturating_add(offset)).is_err() {
                continue;
            }
            let field = |slot: usize, default: u64| {
                layout.fields[slot]
                    .and_then(|(at, end)| record.get(at..end))
                    .map_or(default, big_endian)
            };
            let unrepresentable = match field(0, 1) {
                1 => usize::try_from(field(1, 0)).is_err(),
                2 => u32::try_from(field(1, 0)).is_err() || u32::try_from(field(2, 0)).is_err(),
                _ => false,
            };
            if unrepresentable {
                return true;
            }
        }
    }
    false
}

/// Object 0's second field where a cross-reference stream states object 0 as a type 0 record:
/// Table 18's "object number of the next free object", the head of §7.5.4's list (ADR 4633).
///
/// One record found by its place in `/Index`, outside the loop over every record, so that a
/// stream's reading on the launch path pays nothing for a structure only a writer asks about.
fn object_zero_link(data: &[u8], row: usize, layout: &RecordLayout, index: &[i64]) -> Option<u32> {
    let mut before = 0_usize;
    for pair in index.chunks(2) {
        let (Some(&first), Some(&count)) = (pair.first(), pair.get(1)) else {
            return None;
        };
        if first == 0 && count > 0 {
            let at = before.checked_mul(row)?;
            let record = data.get(at..at.checked_add(row)?)?;
            let field = |slot: usize, default: u64| {
                layout.fields[slot]
                    .and_then(|(start, end)| record.get(start..end))
                    .map_or(default, big_endian)
            };
            // Table 18's type defaults to 1 where `/W` gives it no bytes.
            // not a repair: a link no object number holds names no list member (ADR 4633).
            return (field(0, 1) == 0)
                .then(|| u32::try_from(field(1, 0)).ok())
                .flatten();
        }
        // not a repair: a count past the address space leaves object 0's record unreachable.
        before = before.saturating_add(usize::try_from(count.max(0)).ok()?);
    }
    None
}

/// How many bytes of a Table 18 field fit a `u64`.
const FIELD_BYTES: usize = size_of::<u64>();

/// The unsigned integer a Table 18 field's bytes state, most significant byte first.
///
/// §7.5.8.2 states no maximum for an element of `/W`, so a malformed file may declare a field
/// wider than any integer this reader holds. Such a field **clamps** rather than wrapping, and
/// that is the load-bearing half: `u64::MAX` is an offset past the end of every file and an
/// object number no `u32` holds, so a record stating one names nothing that can be reached —
/// where the low 64 bits of the same number would be a plausible offset into a file the record
/// does not describe.
fn big_endian(bytes: &[u8]) -> u64 {
    if bytes.len() > FIELD_BYTES {
        return bytes.iter().fold(0u64, |value, &byte| {
            value.saturating_mul(256).saturating_add(u64::from(byte))
        });
    }
    // Eight bytes or fewer cannot overflow a `u64`, so no clamp is reachable and the shift is
    // exact. Table 17's own widths are one to four bytes, so this is the whole function for
    // every file anyone writes. `wrapping_shl` rather than `<<` because a shift is defined only
    // below the type's width and this says so, where the operator would rely on a lint exception
    // to say nothing.
    bytes
        .iter()
        .fold(0u64, |value, &byte| value.wrapping_shl(8) | u64::from(byte))
}

/// Reads one Table 18 record.
///
/// `None` is malformation — a record shorter than `/W` says it is, or a `/W` that leaves a
/// located entry without the field that locates it — and is distinct from the record saying
/// the number names nothing, which is `Entry::Deleted`. §7.5.8.2's Table 17 gives the
/// defaults: "\[a] value of zero for an element in the W array indicates that the corresponding
/// field shall not be present in the stream, and the default value shall be used, if there is
/// one", and of the first field specifically, "\[i]f the first element is zero, the type field
/// shall not be present, and shall default to Type 1".
///
/// **"If there is one" is the condition, and the type 1 entry's byte offset has none.** Table 18 as
/// printed gives it "Default value: 0", and Errata Collection 3's Issue #500 strikes that sentence
/// — an offset of zero is the file's header, and a default that puts every uncompressed object
/// there is a wrong answer dressed as one: read as zero, a `/W` of `[1 0 1]` would locate every
/// type 1 object at the start of the file. An entry whose location the layout cannot state is
/// refused, and with it the section: the `/W` is the section's, so no record under it can say where
/// anything is (ADR 1004).
///
/// **A type 2 entry's index is the one field read as zero without a sentence to stand on, and
/// that is a choice with witnesses rather than a reading.** Table 18 states no default for
/// "\[t]he index of this object within the object stream" — it never did, and no erratum touches
/// it — yet `/W [1 2 0]` is what dozens of `doc/pdf.js` documents write above type 2 entries
/// (`grep -aoE '/W *\[[ 0-9]*\]'` over the corpus), and `issue3371.pdf` loses its first page and
/// twenty-one documents their XMP packet under a reading that refuses them. Every object such a
/// file compresses is the first of its stream, and every reader on this machine reads it there.
/// Where the standard states no value and every producer relies on one, a refusal is not a
/// reading of the clause but a document lost to a silence, so the index reads as zero and this
/// sentence is where the choice is written down. The type 2 entry's *stream number* has the
/// same silence and no witness, and is refused like the offset.
///
/// A type 1 or 2 record whose fields no location here can hold is read as free: a repair, which
/// [`unrepresentable_records`] finds for the caller to log.
fn entry_location(record: &[u8], layout: &RecordLayout, base: usize) -> Option<Entry> {
    let mut fields = [1u64, 0, 0];
    for (slot, field) in fields.iter_mut().zip(&layout.fields) {
        let Some(&(at, end)) = field.as_ref() else {
            continue;
        };
        *slot = big_endian(record.get(at..end)?);
    }
    let stated = |field: usize| layout.fields.get(field).is_some_and(Option::is_some);

    Some(match fields[0] {
        // A type 1 entry's byte offset and a type 2 entry's stream number are both the second
        // field, and Table 18 gives neither a default — see above. The index, third, is the
        // field read as zero on witnesses rather than on a sentence.
        1 | 2 if !stated(1) => return None,
        // Type 1: an object at a byte offset.
        1 => usize::try_from(fields[1]).map_or(Entry::Deleted, |position| {
            Entry::At(Location::Offset(position.saturating_add(base)))
        }),
        // Type 2: an object inside an object stream.
        2 => match (u32::try_from(fields[1]), u32::try_from(fields[2])) {
            (Ok(stream), Ok(index)) => Entry::At(Location::InStream { stream, index }),
            _ => Entry::Deleted,
        },
        // Type 0 is Table 18's free object, and of every other value §7.5.8.3 says "[a]ny other
        // value shall be interpreted as a reference to the null object, thus permitting new entry
        // types to be defined in the future". Both are recorded rather than skipped: an entry
        // that resolves to null is a statement this section makes, and skipping it would let an
        // older section answer instead. Not a repair, for the same reason.
        _ => Entry::Deleted,
    })
}

/// What one cross-reference entry says about an object number.
///
/// Written out rather than as an `Option<Location>` because the distinction the reader needs is
/// between "this section has no opinion" — which is a number absent from the section altogether —
/// and "this section says nothing is there", and only the second is an `Entry`.
#[derive(Clone, Copy)]
enum Entry {
    /// The object is at this location.
    At(Location),
    /// The number names nothing: §7.5.4's `f`, Table 18's type 0, or a type this version of PDF
    /// has no meaning for.
    Deleted,
}

impl Entry {
    /// The location this entry names, if it names one.
    fn location(self) -> Option<Location> {
        match self {
            Self::At(location) => Some(location),
            Self::Deleted => None,
        }
    }
}

/// Decodes a stream using only direct values from its own dictionary.
///
/// Used for cross-reference streams, where indirect values cannot be resolved because the
/// table being built is what resolving needs.
fn decode_direct(
    stream: &crate::object::Stream,
    limits: Limits,
    repaired: &mut Vec<&'static RepairClass>,
) -> Option<Arc<[u8]>> {
    // §7.5.8.2: `/Filter` and `/DecodeParms` "shall also be direct objects", so nothing is
    // resolved — an indirect value here is not the name or dictionary Table 5 needs, and the
    // chain is read by the same rule every other stream's is (ADR 3274), a malformed one
    // refused rather than decoded in part.
    // Borrowed, not cloned: `chain_of` copies the one parameter dictionary it hands a stage.
    // not a repair: §7.3.9, an absent entry is a null one, which states no filter and no parameters.
    let filter = stream.dict.get("Filter").unwrap_or(&Object::Null);
    let parms = stream.dict.get("DecodeParms").unwrap_or(&Object::Null);
    // The stage bound every other stream's chain is read under (ADR 5805), asked before a name is
    // copied. No document holds a channel yet to record the cut on: the section is not read, and
    // the reading of the chain falls to the recovery that a section it cannot read sends it to.
    // not a repair: a bound of this reader's, which the recovery's own repair reports.
    if crate::document::stated_stages(filter) > crate::document::MAX_FILTER_STAGES {
        return None;
    }
    let chain = crate::document::chain_of(filter, parms, Object::clone).ok()?;

    let mut data = stream.data.to_arc();
    let mut budget = crate::filter::ChainBudget::new(limits);
    for (filter, parms) in &chain {
        let decoded = budget.decode_stage(filter, &data, parms.as_ref()).ok()?;
        // A prefix is read as the data the stream holds, and `lost` counts the entries it does
        // not carry; the damage that cut it short is a repair of its own.
        if decoded.damage.is_some() {
            repaired.push(&repair::STREAM_DATA_DAMAGED);
        }
        data = decoded.data;
    }
    Some(data)
}

/// Finds the offset given by the last `startxref` in the file, and whether it had to be
/// searched for outside the file's last bytes — a repair (ADR 3477).
///
/// §7.5.5 states where it is and how a reader gets to it:
///
/// > PDF processors should read a PDF file from its end. The last line of the file shall
/// > contain only the end-of-file marker, %%EOF. The two preceding lines shall contain, one per
/// > line and in order, the keyword startxref and the byte offset in the decoded stream from the
/// > beginning of the PDF file to the beginning of the xref keyword in the last cross-reference
/// > section.
///
/// So the last two kilobytes are looked at first and answer for every file that obeys that
/// sentence. **Where they do not, the rest of the file is searched backwards rather than the
/// file's cross-reference information being abandoned**, and the order matters more than the
/// window: the alternative is [`rebuild`], which disregards what the file says about where its
/// objects are and scans for them instead. §C.4 licenses that only for the case this is not —
/// "\[w]hen a PDF processor reads a PDF file with a damaged or missing cross-reference table, it
/// may attempt to rebuild the table by scanning all the objects in the file". A trailer eight
/// megabytes from the end is neither damaged nor missing; it is merely not last.
///
/// The witness is `jhove-errors/PDF-HUL-138/6.2017-0960.pdf`, which is one complete document
/// with a *truncated copy of itself* appended: reading from the end found nothing, the scan
/// took the truncated copy's objects, and a document three other readers display came back with
/// no first page at all (ADR 0379).
///
/// The cost is one backwards byte scan, paid only by a file that has already failed the window
/// — and it is paid *instead of* a scan that reads every object header in the file, not on top
/// of one, whenever it succeeds.
///
/// The writer asks this too: §7.5.6's update chains to the section this names, so a second search
/// of its own could refuse a file this one opened (ADR 10035).
///
/// **Errata Collection 3 has struck and replaced parts of §7.5.5's sentence in three places, so
/// the quotation above is the 2020 text**, because the sponsored copy records EC3 as annotations
/// and `doc/md/` dropped every annotation in all fourteen documents — which `tools/spec-errata`
/// reads back, ADR 0252. Issue #101, `/State` `Completed`: "in the decoded stream" is struck out,
/// "section" replaces "stream" at the end, and the sentence gains "or the beginning of the previous
/// cross-reference stream (see 7.5.8, "Cross-reference streams")". The last of those is the one
/// with teeth — the offset may name a cross-reference *stream* rather than the `xref` keyword —
/// and [`read_section`] reads either at the offset.
pub(crate) fn find_startxref(file: &FileBytes) -> Option<(usize, bool)> {
    let tail_start = file.len().saturating_sub(STARTXREF_SEARCH_WINDOW);
    if let Some(found) = last_startxref_from(&file.read(tail_start..file.len()), 0) {
        return Some((found, false));
    }
    // The whole file, backwards: the second look reads every byte, so a file on disk is read
    // whole and kept, or refused by name where it cannot be held — in which case there is no
    // `startxref` this reader can find and the caller's scan will refuse the same way.
    // not a repair: a read error of the file's source, not a value the file states.
    last_startxref_from(file.whole().ok()?, 0).map(|found| (found, true))
}

/// The offset stated by the last `startxref` at or after `from`, if that keyword is there and
/// an integer follows it.
fn last_startxref_from(input: &[u8], from: usize) -> Option<usize> {
    let region = input.get(from..)?;
    let found = region
        .windows(b"startxref".len())
        .rposition(|candidate| candidate == b"startxref")?;

    let after = from
        .saturating_add(found)
        .saturating_add(b"startxref".len());
    let mut lexer = crate::lexer::Lexer::at(input, after);
    match lexer.next_token() {
        // A startxref this cannot use leaves the table to be rebuilt, recorded as `XREF_REBUILT`.
        Some(crate::Token::Integer(offset)) => usize::try_from(offset).ok(),
        _ => None,
    }
}

/// Finds a `trailer` keyword at or after `offset` and parses its dictionary, beside how many
/// bytes of `input` the search and the parse looked at — the whole input where no keyword was
/// found, which is what has a window of a file on disk grown.
///
/// **The search stops at the next `startxref`.** §7.5.5 puts a section's trailer before the
/// `startxref` that ends its update, so a `trailer` past it is the next update's — and that one's
/// `/Prev` names this same section, which made a missing keyword read as a cycle and end the
/// chain as though it were whole (review 2326 F03, ADR 4017).
///
/// Third, the repairs parsing the dictionary needed, at offsets into `input` (ADR 7413).
fn find_trailer_from(
    input: &[u8],
    offset: usize,
    limits: Limits,
) -> (Option<Dictionary>, usize, Vec<Repair>) {
    let Some(rest) = input.get(offset..) else {
        return (None, input.len(), Vec::new());
    };
    let update_end = rest
        .windows(b"startxref".len())
        .position(|window| window == b"startxref");
    // Where no `startxref` follows, the whole input was looked at, which is what has a window
    // of a file on disk grown to where one might.
    let looked = update_end.map_or(input.len(), |end| {
        offset
            .saturating_add(end)
            .saturating_add(b"startxref".len())
    });
    // not a repair: `update_end` is a position inside `rest`, so the slice is always there, and
    // where no `startxref` follows the search runs to the end of the input as it always has.
    let haystack = rest.get(..update_end.unwrap_or(rest.len())).unwrap_or(rest);
    let Some(found) = haystack
        .windows(b"trailer".len())
        .position(|window| window == b"trailer")
    else {
        return (None, looked, Vec::new());
    };
    let at = offset
        .saturating_add(found)
        .saturating_add(b"trailer".len());
    let mut parser = Parser::at(input, at, limits);
    let trailer = parser
        .parse_object()
        // A trailer that does not parse is recorded as `TRAILER_UNREADABLE` by `finish`.
        .ok()
        .and_then(|object| object.as_dict().cloned());
    (trailer, parser.examined(), parser.repairs().to_vec())
}

/// Finds the last `trailer` dictionary anywhere in the file.
///
/// Used only after a scan, where the layered structure is already lost. The last one is
/// taken because in an incrementally-updated file it is the newest.
///
/// A `trailer` inside the data of a stream the scan stepped over is the stream's bytes, for
/// [`scan`]'s reason: an attached PDF's trailer is not this file's (ADR 4015).
///
/// The `trailer` keyword's offset, the dictionary, and the repairs parsing it needed at file
/// offsets (ADR 7413); the offset is what [`rebuild`] ranks it against a cross-reference
/// stream's by.
fn find_trailer_by_scan(
    input: &[u8],
    limits: Limits,
    stream_data: &[(usize, usize)],
) -> Option<(usize, Dictionary, Vec<Repair>)> {
    let inside_data = |at: usize| {
        let index = stream_data.partition_point(|(from, _)| *from <= at);
        index
            .checked_sub(1)
            .and_then(|index| stream_data.get(index))
            .is_some_and(|(_, end)| at < *end)
    };
    let found = input
        .windows(b"trailer".len())
        .enumerate()
        .rev()
        .find(|(at, window)| *window == b"trailer" && !inside_data(*at))
        .map(|(at, _)| at)?;
    let mut parser = Parser::at(input, found.saturating_add(b"trailer".len()), limits);
    parser
        .parse_object()
        // A trailer that does not parse leaves the table scanned, recorded as `XREF_REBUILT`.
        .ok()
        .and_then(|object| object.as_dict().cloned())
        .map(|dict| (found, dict, parser.repairs().to_vec()))
}

/// Finds the last cross-reference stream's dictionary, which §7.5.8.2 makes a trailer, beside
/// its object's offset and the repairs parsing it needed at file offsets (ADR 7413).
///
/// The companion to [`find_trailer_by_scan`] for the file §7.5.8.1 describes, which carries no
/// `trailer` keyword at all — so without this a rebuild of such a file recovers `/Root` from
/// [`find_catalog_by_scan`] and loses every other entry Table 15 states, `/Encrypt` included.
///
/// **Last means greatest offset**, for [`find_trailer_by_scan`]'s reason: §7.5.6 appends each
/// incremental update, so the one furthest into the file is the newest.
///
/// The name `/XRef` is searched for in the bytes first and each hit is attributed to the object
/// the scanned table puts it inside, so a well-formed file costs one pass over its bytes and one
/// or two object parses rather than a parse of every object it holds. A hit inside a stream's
/// data attributes to that stream's own object, which then fails the `/Type` test below — the
/// byte search proposes and the parse disposes.
fn find_xref_stream_trailer_by_scan(
    input: &[u8],
    limits: Limits,
    table: &XrefTable,
) -> Option<(usize, Dictionary, Vec<Repair>)> {
    let mut headers: Vec<usize> = table
        .object_numbers()
        .filter_map(|number| match table.location(number) {
            Some(Location::Offset(offset)) => Some(offset),
            _ => None,
        })
        .collect();
    headers.sort_unstable();

    let mut candidates: Vec<usize> = input
        .windows(b"/XRef".len())
        .enumerate()
        .filter(|(_, window)| *window == b"/XRef")
        .filter_map(|(at, _)| headers.partition_point(|start| *start <= at).checked_sub(1))
        .filter_map(|index| headers.get(index).copied())
        .collect();
    candidates.sort_unstable();
    candidates.dedup();

    for offset in candidates.into_iter().rev() {
        let mut parser = Parser::at(input, offset, limits);
        let Ok((_, object)) = parser.parse_indirect_object() else {
            continue;
        };
        let Some(dict) = object.as_dict() else {
            continue;
        };
        if dict
            .get("Type")
            .and_then(Object::as_name)
            .is_some_and(|name| name == &"XRef")
        {
            return Some((offset, dict.clone(), parser.repairs().to_vec()));
        }
    }
    None
}

/// Finds an object whose dictionary says `/Type /Catalog`.
///
/// The last resort when a scanned file has no usable trailer: without `/Root` the document
/// cannot be navigated at all, and a catalogue is self-identifying.
fn find_catalog_by_scan(input: &[u8], limits: Limits, table: &XrefTable) -> Option<ObjectId> {
    for number in table.object_numbers() {
        let Some(Location::Offset(offset)) = table.location(number) else {
            continue;
        };
        let mut parser = Parser::at(input, offset, limits);
        let Ok((id, object)) = parser.parse_indirect_object() else {
            continue;
        };
        let is_catalog = !parser.defines_no_object()
            && object
                .as_dict()
                .and_then(|dict| dict.get("Type"))
                .and_then(Object::as_name)
                .is_some_and(|name| name == &"Catalog");
        if is_catalog {
            return Some(id);
        }
    }
    None
}

/// Rebuilds a cross-reference table by scanning for `N G obj` headers.
///
/// Linear in file size, and later definitions of an object number overwrite earlier ones —
/// the opposite of the layered table's rule, and correct here for the same reason: in an
/// incrementally-updated file the later copy is the newer one.
///
/// Public for the second caller described in [`rebuild`] (ADR 0148): [`crate::Document`] asks for
/// it when *one* entry of an otherwise working table is disproved by the object at its offset,
/// which is a repair of one number rather than of a file. It carries no trailer — [`rebuild`] is
/// what adds one — because a caller that already has a trailer must keep it.
///
/// **A header inside a stream's data is not an object of the file** — `scan` has the clause and
/// the rule (review 2326 F01, ADR 4015).
#[must_use]
pub fn scan_for_objects(input: &[u8], limits: Limits) -> XrefTable {
    scan(input, limits, None, &[]).0
}

/// [`scan_for_objects`] where the caller holds the buffer `input` is, so streams are views of it,
/// and knows where the file's cross-reference chain read its sections ([`scan`] says why).
pub(crate) fn scan_for_objects_in(
    input: &[u8],
    limits: Limits,
    buffer: Option<SharedBytes>,
    sections: &[usize],
) -> XrefTable {
    scan(input, limits, buffer, sections).0
}

/// One candidate header the scan parsed, kept until every stream's extent is known.
struct Candidate {
    start: usize,
    number: u32,
    /// Whether its header defines an object ([`Parser::defines_no_object`]). One that does not is
    /// no later copy of the number's object, and only its stream data is passed over; an object
    /// stream is looked for by its number alone and stands all the same (ADR 10533).
    is_defined: bool,
    object_stream: bool,
    /// Where the object's stream data begins and where an `endstream` the parser found or
    /// `/Length` confirmed ends it; `None` for an object that is no stream, or whose data runs to
    /// the end of the input with no `endstream` after it.
    data: Option<(usize, usize)>,
    /// The number an indirect `/Length` names, which only the other candidates can answer.
    length_from: Option<u32>,
    /// The object's value where it is a non-negative integer: what an indirect `/Length` reads.
    integer: Option<usize>,
}

/// [`scan_for_objects`]'s table, beside the extents of the streams whose data it stepped over.
///
/// ISO 32000-2 §7.3.8.1 says what a stream's bytes are:
///
/// > A stream shall consist of a dictionary followed by zero or more bytes bracketed between the
/// > keywords stream (followed by newline) and endstream
///
/// so an `N G obj` inside them — an uncompressed PDF attached as an embedded file, an FDF's body,
/// a portfolio member — is the stream's data and no object of this file, and a candidate that
/// starts inside a stream the scan accepted is passed over. Taking it let an attachment that
/// reuses its host's object numbers replace the host's catalog and pages (review 2326 F01).
///
/// **The extent is the one the file states where the file can be shown to state it.** A direct
/// `/Length` that `endstream` confirms is what the parser already reads. An indirect one is
/// §7.3.8.2's normal case and the parser cannot resolve it; here it is read from the last
/// candidate bearing the number it names, and taken only where `endstream` follows the stated
/// end. Otherwise the parser's search for the first `endstream` stands, which ends no later than
/// the data does. A stream with no `endstream` after it at all steps over nothing, because data
/// that runs to the end of the file is a damaged stream, and taking it at its word would hide
/// every object after it. ADR 4015.
///
/// Two passes rather than one because an indirect `/Length` is usually written after its
/// stream, so its value is not known when the stream's header is met.
///
/// **No stream's data runs across a cross-reference section the file's chain read** (`sections`,
/// offsets into `input`). §7.5.6 has an update "appended to the end of the file, leaving its
/// original contents intact", each revision ending in its own section, trailer and `%%EOF`, so a
/// revision's object ends before that revision's section does. A damaged stream whose data had
/// no `endstream` after it in the file as first written does have one once an update is appended,
/// in the update's own objects, and an extent searched up to it would swallow the older
/// revision's section and every header after the stream, a catalog among them, which the file
/// as first written still gave this scan (ADR 7709). Such an extent is the damaged stream the
/// rule above names, and steps over nothing.
///
/// **Linear in the file's length** (ADR 5605): each candidate's tokens are read over its own
/// stretch ([`Stretches`]), a stream's data is a view of `buffer` rather than a copy, and where an
/// `endstream` is comes from one index of them all ([`crate::parser::EndstreamIndex`]).
fn scan(
    input: &[u8],
    limits: Limits,
    buffer: Option<SharedBytes>,
    sections: &[usize],
) -> (XrefTable, Vec<(usize, usize)>) {
    if let Some(buffer) = buffer {
        scan_over(input, limits, &buffer, sections)
    } else {
        // A caller with only a slice: one copy, so that every stream after it is a view.
        let buffer = SharedBytes::from(input);
        scan_over(&buffer, limits, &buffer, sections)
    }
}

/// [`scan`] over `input`, which is `buffer`'s memory or a range of it.
fn scan_over(
    input: &[u8],
    limits: Limits,
    buffer: &SharedBytes,
    sections: &[usize],
) -> (XrefTable, Vec<(usize, usize)>) {
    let endstreams = crate::parser::EndstreamIndex::of(input);
    let mut sections = sections.to_vec();
    sections.sort_unstable();
    let mut stretches = Stretches::of(input);
    let mut candidates = Vec::new();
    for start in stretches.starts() {
        let parsed = stretches.read(start, |end| {
            // not a repair: a stretch ends at a header in the input or at its end.
            let mut parser = Parser::at(input.get(..end).unwrap_or(input), start, limits)
                .sharing(buffer.clone())
                .delimiting(crate::parser::Delimiting {
                    whole: input,
                    endstreams: &endstreams,
                });
            let parsed = parser.parse_indirect_object().map(|(id, object)| {
                let from = parser.stream_data_at();
                (id, !parser.defines_no_object(), object, from)
            });
            // A stream's tokens ended at its `stream` keyword, before the stretch's end; its data
            // was cut over the whole file, so nothing about it waits on a wider stretch.
            let settled = matches!(&parsed, Ok((_, _, Object::Stream(_), _)));
            (parsed, parser.examined(), settled)
        });
        let Ok((id, is_defined, object, from)) = parsed else {
            continue;
        };
        let data = object.as_stream().and_then(|stream| {
            let from = from?;
            let end = from.saturating_add(stream.data.len());
            endstreams.follows(end).then_some((from, end))
        });
        candidates.push(Candidate {
            start,
            number: id.number,
            is_defined,
            object_stream: is_object_stream(&object),
            data,
            length_from: object
                .as_stream()
                .and_then(|stream| stream.dict.get("Length"))
                .and_then(Object::as_reference)
                .map(|length| length.number),
            // not a repair: only an integer that can be a length is one an indirect `/Length`
            // reads; any other value names no extent, and the stream keeps the parser's.
            integer: object
                .as_integer()
                .filter(|_| is_defined)
                .and_then(|value| usize::try_from(value).ok()),
        });
    }

    end_at_indirect_lengths(&mut candidates, &endstreams, input.len());

    let mut table = XrefTable::default();
    let mut latest: BTreeMap<u32, usize> = BTreeMap::new();
    // Which of those objects is an object stream. A number whose *last* definition is not an
    // object stream is not one, which is why this is a map keyed the same way as `latest` rather
    // than a set that only grows.
    let mut streams: BTreeMap<u32, usize> = BTreeMap::new();
    let mut stepped_over = Vec::new();
    let mut data_until = 0_usize;
    for candidate in candidates {
        if candidate.start < data_until {
            continue;
        }
        if candidate.is_defined || candidate.object_stream {
            latest.insert(candidate.number, candidate.start);
            if candidate.object_stream {
                streams.insert(candidate.number, candidate.start);
            } else {
                streams.remove(&candidate.number);
            }
        }
        if let Some((from, end)) = candidate.data
            && sections
                .get(sections.partition_point(|&section| section < from))
                .is_none_or(|&section| section >= end)
        {
            data_until = end;
            stepped_over.push((from, end));
        }
    }

    table.with_whole_mut(|whole| {
        for (number, offset) in latest {
            whole.entries.insert(number, Location::Offset(offset));
        }
    });
    // Earliest in the file first: `Document`'s recovery reads them in that order so that a
    // later stream's copy of an object number wins, which is the rule this scan already
    // applies to two headers bearing one number.
    let mut ordered: Vec<(usize, u32)> = streams
        .into_iter()
        .map(|(number, offset)| (offset, number))
        .collect();
    ordered.sort_unstable();
    table.object_streams = ordered.into_iter().map(|(_, number)| number).collect();
    (table, stepped_over)
}

/// Ends each candidate's stream data where the integer its indirect `/Length` names puts it, if an
/// `endstream` follows there in the `length` bytes scanned.
fn end_at_indirect_lengths(
    candidates: &mut [Candidate],
    endstreams: &crate::parser::EndstreamIndex,
    length: usize,
) {
    let integers: BTreeMap<u32, usize> = candidates
        .iter()
        .filter_map(|candidate| Some((candidate.number, candidate.integer?)))
        .collect();
    for candidate in candidates {
        let (Some((from, _)), Some(stated)) = (
            candidate.data,
            candidate
                .length_from
                .and_then(|number| integers.get(&number)),
        ) else {
            continue;
        };
        let stated_end = from.saturating_add(*stated);
        if stated_end <= length && endstreams.follows(stated_end) {
            candidate.data = Some((from, stated_end));
        }
    }
}

/// Whether a parsed object is Table 16's object stream.
///
/// §7.5.7's Table 16 makes the entry required and its value one name:
///
/// > The type of PDF object that this dictionary describes; shall be ObjStm for an object stream.
///
/// The entry is read from the dictionary as written, because a scan has no table to resolve an
/// indirect value through — and §7.3.10's `/Type` is a name here in every file that obeys the
/// table above.
fn is_object_stream(object: &Object) -> bool {
    object
        .as_stream()
        .and_then(|stream| stream.dict.get("Type"))
        .and_then(Object::as_name)
        .is_some_and(|name| name == &"ObjStm")
}

/// Walks backwards from an `obj` keyword to the start of `N G obj`.
/// Where every `N G obj` header in the file begins, earliest first.
///
/// The one place this crate decides what a header *is*, so that the scan which builds a table
/// out of the readable objects ([`scan_for_objects`]) and the scan which asks about the
/// unreadable ones (`Document::damaged_dictionaries`) cannot disagree about which offsets they
/// are looking at. Advertised by §C.4, which is the licence for scanning at all:
///
/// > When a PDF processor reads a PDF file with a damaged or missing cross-reference table, it
/// > may attempt to rebuild the table by scanning all the objects in the file.
///
/// An offset here is a candidate rather than a promise: `obj` inside a stream's data preceded by
/// digits looks exactly like a header, and only parsing what follows tells the two apart.
pub(crate) fn object_header_offsets(input: &[u8]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = 0usize;
    while let Some(hit) = input
        .get(at..)
        .and_then(|rest| rest.windows(3).position(|window| window == b"obj"))
    {
        let keyword_at = at.saturating_add(hit);
        at = keyword_at.saturating_add(3);
        // Walk back over `G` and `N` to find where the header starts.
        if let Some(start) = header_start(input, keyword_at) {
            found.push(start);
        }
    }
    found
}

/// The header candidates of one input, each read over its own stretch: from its start to the
/// next candidate's (ADR 5605).
///
/// A candidate parsed over the whole file reads as far as its tokens run, and a hostile file
/// makes that the file's end for every candidate — `1 0 obj (` repeated, each string open to the
/// end; review 2490's N02. Read up to the next header instead, the stretches do not overlap, and
/// all of them together are the file once.
///
/// **An object may run past a header**, because `obj` after two numbers inside a string or a
/// comment looks like one; such a read examines its stretch's end, and is read again over a
/// wider one. The widening is paid from an allowance of the input's length, charged with what
/// each wider read examined past its stretch, so the scan as a whole reads at most about three
/// times the file. Once it is spent, a candidate is answered over its own stretch: what a file
/// of such candidates loses is objects whose values hold what looks like a header, which is a
/// rebuild's guess failing, never a document the cross-reference table describes.
pub(crate) struct Stretches {
    headers: Vec<usize>,
    length: usize,
    allowance: usize,
}

impl Stretches {
    /// Finds every header candidate in `input`.
    pub(crate) fn of(input: &[u8]) -> Self {
        Self {
            headers: object_header_offsets(input),
            length: input.len(),
            allowance: input.len(),
        }
    }

    /// Where each candidate starts, earliest first.
    pub(crate) fn starts(&self) -> Vec<usize> {
        self.headers.clone()
    }

    /// Where the stretch of the candidate at `start` ends: the next candidate's start.
    fn end_of(&self, start: usize) -> usize {
        let next = self.headers.partition_point(|&header| header <= start);
        // not a repair: the last candidate's stretch runs to the input's end, which is where it ends.
        self.headers.get(next).copied().unwrap_or(self.length)
    }

    /// Reads the candidate at `start` with `read`, which parses over the input up to the end it
    /// is given and returns its answer, how far the parse examined, and whether the answer is
    /// settled whatever that end — and reads it once more, over a wider end, where it is not.
    pub(crate) fn read<T>(
        &mut self,
        start: usize,
        mut read: impl FnMut(usize) -> (T, usize, bool),
    ) -> T {
        let end = self.end_of(start);
        let (answer, examined, settled) = read(end);
        // `examined` is one past the furthest byte the parse depended on (`Lexer::examined`), so
        // a parse that stayed short of the stretch's end is the answer any wider stretch gives.
        if settled || examined < end || end >= self.length || self.allowance == 0 {
            return answer;
        }
        let wider = end.saturating_add(self.allowance).min(self.length);
        let (answer, examined, _) = read(wider);
        self.allowance = self
            .allowance
            .saturating_sub(examined.min(wider).saturating_sub(end));
        answer
    }
}

fn header_start(input: &[u8], keyword_at: usize) -> Option<usize> {
    let mut at = keyword_at;

    for _ in 0..2 {
        // Skip whitespace before the number.
        while at > 0 && crate::lexer::is_whitespace(*input.get(at.saturating_sub(1))?) {
            at = at.saturating_sub(1);
        }
        let digits_end = at;
        while at > 0 && input.get(at.saturating_sub(1))?.is_ascii_digit() {
            at = at.saturating_sub(1);
        }
        if at == digits_end {
            // No digits where a number belongs: this `obj` is not a header, it is the tail
            // of a word such as `endobj` or part of a stream's contents.
            return None;
        }
    }

    Some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A fixed entry is read as its three tokens** (ADR 7749): wherever [`fixed_entry`] reads an
    /// entry by §7.5.4's 20-byte layout, the lexer reads the same offset and keyword from the
    /// same bytes and its next token starts where the fixed reading ended; anywhere the layout
    /// is not kept exactly, the fixed reading declines and the entry is tokenised.
    #[test]
    fn a_fixed_entry_reads_as_its_tokens() {
        let kept: [&[u8]; 6] = [
            b"0000000023 00000 n \r1",
            b"0000000023 00000 n \n1",
            b"0000000023 00000 n\r\n1",
            b"0000000000 65535 f \n1",
            b"\r\n 9999999999 00007 n \n1",
            b"0001234567 00000 f\r\n1",
        ];
        for bytes in kept {
            let (end, position, kind) = fixed_entry(bytes, 0).expect("the layout is kept");
            let mut lexer = crate::lexer::Lexer::at(bytes, 0);
            let tokens = (lexer.next_token(), lexer.next_token(), lexer.next_token());
            let (
                Some(crate::Token::Integer(stated)),
                Some(crate::Token::Integer(_)),
                Some(crate::Token::Keyword(word)),
            ) = tokens
            else {
                panic!("{bytes:?} does not tokenise as an entry");
            };
            assert_eq!((stated, word), (position, kind), "{bytes:?}");
            assert_eq!(
                lexer.next_token(),
                crate::lexer::Lexer::at(bytes, end).next_token()
            );
            assert!(lexer.repairs().is_empty(), "{bytes:?}");
        }
        let declined: [&[u8]; 9] = [
            b"0000000023 00000 n\n1",
            b"000000023 00000 n \r\n",
            b"00000000023 00000 n \n",
            b"0000000023 0000 n  \r\n",
            b"0000000023 00000 nx\r\n",
            b"0000000023 00000 x \r\n",
            b"0000000023 00000 n \t1",
            b"+000000023 00000 n \n1",
            b"%000000023 00000 n \n1",
        ];
        for bytes in declined {
            assert_eq!(fixed_entry(bytes, 0), None, "{bytes:?}");
        }
    }

    /// **A cross-reference stream's section keeps no room for the free records it read**
    /// (review 2490, N10; ADR 5806): [`walk_revisions`] holds every section of a chain until it
    /// has walked it, so room reserved for free records was held 1024 times over. The plant is one
    /// section of 100 000 free records, where the finding's was 2^23 a section.
    ///
    /// **Under Miri the section is 1 000 records.** The subject is a capacity, which is a memory
    /// question and so stays under the interpreter (ADR 0450), and a vector that reserved room for
    /// a thousand free records holds it as surely as one that reserved it for a hundred thousand;
    /// the larger plant was most of the job's ten unprinted minutes (ADR 6141).
    #[test]
    fn a_stream_sections_free_records_keep_no_room_after_the_read() {
        let records = if cfg!(miri) { 1_000_usize } else { 100_000 };
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let at = bytes.len();
        bytes.extend_from_slice(
            format!(
                "5 0 obj\n<< /Type /XRef /W [1 0 0] /Index [0 {records}] /Size {records} \
                 /Length {records} >>\nstream\n"
            )
            .as_bytes(),
        );
        bytes.extend(std::iter::repeat_n(0_u8, records));
        bytes.extend_from_slice(b"\nendstream\nendobj\n");
        let file = FileBytes::from(bytes);
        let section = read_section(&file, at, 0, Limits::default(), MAX_XREF_ENTRIES, 0);
        let Ok(Some(section)) = section else {
            panic!("the section does not read");
        };
        let Records::Classic(statements) = section.filed().entries else {
            panic!("a filed section holds statements");
        };
        assert_eq!(statements.in_use.len(), 0);
        assert_eq!(
            statements.in_use.capacity(),
            0,
            "the room reserved for free records is still held"
        );
    }

    /// **The lazy index and the filed table give every number one answer** (ADR 7485): for each
    /// table this tree's documents read, every number up to two past the highest any section
    /// stated is asked of the sections one record at a time and then of the chain filed whole, and
    /// the two agree on where the object is and on whether the file described the number at all.
    /// The documents are the specification's own and pdf.js's corpus, which hold classic tables,
    /// cross-reference streams, hybrid files and incremental updates.
    #[test]
    #[cfg_attr(miri, ignore = "reads every PDF of two directories")]
    fn the_lazy_index_and_the_filed_table_agree() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
        let mut paths = Vec::new();
        for directory in [root.clone(), root.join("pdf.js/test/pdfs")] {
            let listed = std::fs::read_dir(&directory)
                .unwrap_or_else(|error| panic!("{} does not list: {error}", directory.display()));
            paths.extend(
                listed
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().is_some_and(|extension| extension == "pdf")),
            );
        }
        paths.sort();
        let mut lazy_tables = 0_usize;
        for path in &paths {
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let file = FileBytes::from(bytes);
            let Ok(lazy) = read(&file, Limits::default()) else {
                continue;
            };
            if lazy.whole.get().is_some() || lazy.sections.len() > LAZY_SECTIONS {
                continue;
            }
            lazy_tables = lazy_tables.saturating_add(1);
            let Ok(filed) = read(&file, Limits::default()) else {
                panic!("{} read once and not twice", path.display());
            };
            let last = filed.highest_stated_number().unwrap_or(0).saturating_add(2);
            let asked: Vec<_> = (0..=last)
                .map(|number| (lazy.location(number), lazy.describes(number)))
                .collect();
            assert!(
                lazy.whole.get().is_none(),
                "{}: a lookup filed the chain",
                path.display()
            );
            for (number, answer) in (0..=last).zip(asked) {
                assert_eq!(
                    answer,
                    (filed.location(number), filed.describes(number)),
                    "{}: object {number}",
                    path.display()
                );
            }
        }
        // ISO 32000-2's own table is one cross-reference stream, and pdf.js's corpus is mostly
        // tables of one or two sections, so most of the 1024 documents are read lazily.
        assert!(
            lazy_tables > 500,
            "only {lazy_tables} tables were read lazily"
        );
    }

    /// **An open reads no more of a cross-reference stream than page one needs** (ADR 7485; ADR
    /// 7414's third step). ISO 32000-2 states 101 318 objects in one stream; opening it and
    /// resolving the catalogue, the page tree down to page one, and page one's resources and
    /// contents decodes a record for each object asked and never files the chain.
    #[test]
    #[cfg_attr(miri, ignore = "opens a 19 MB document")]
    fn an_open_reads_only_the_records_page_one_needs() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/ISO_32000-2_sponsored_EC3.pdf");
        let bytes = FileBytes::on_disk(&path).expect("the specification is checked out");
        RECORDS_READ.with(|read| read.set(0));
        let document = crate::Document::open(bytes).expect("the specification opens");
        let mut asked = 0_usize;
        let catalog = document.catalog().expect("the catalogue resolves");
        let mut node = document.resolve(catalog.get("Pages").expect("a page tree"));
        while let Some(kid) = node
            .as_dict()
            .and_then(|tree| tree.get("Kids"))
            .map(|kids| document.resolve(kids))
            .and_then(|kids| kids.as_array().and_then(|kids| kids.first().cloned()))
        {
            node = document.resolve(&kid);
            asked = asked.saturating_add(1);
        }
        let page = node.as_dict().expect("page one is a dictionary").clone();
        for key in ["Resources", "Contents"] {
            let value = document.resolve(page.get(key).expect("page one names it"));
            if let Some(resources) = value.as_dict() {
                for (_, entry) in resources.iter() {
                    let _ = document.resolve(entry);
                }
            }
        }
        let read = RECORDS_READ.with(std::cell::Cell::get);
        assert!(asked >= 2, "the page tree was not walked");
        assert!(
            document.xref().whole.get().is_none(),
            "page one filed all 101 318 entries"
        );
        // A few dozen objects, each read from one record, against the stream's 101 318.
        assert!(read <= 100, "page one read {read} records");
    }

    /// A file whose newest section is a stream of 2^23 free records, `/W [1 0 0]` over zero bytes,
    /// behind which `older` classic sections of one in-use entry each follow by `/Prev`; and the
    /// records its open decodes.
    fn records_an_open_reads_behind_a_free_stream(older: usize) -> usize {
        use std::io::Write as _;

        let mut file = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
        let mut previous = String::new();
        for _ in 0..older {
            let at = file.len();
            write!(
                file,
                "xref\n1 1\n0000000009 00000 n \ntrailer\n<< /Size 2 /Root 1 0 R {previous}>>\n"
            )
            .expect("a Vec takes every write");
            previous = format!("/Prev {at} ");
        }
        let at = file.len();
        let size = MAX_XREF_ENTRIES.saturating_add(2);
        write!(
            file,
            "2 0 obj\n<< /Type /XRef /Size {size} /Index [2 {MAX_XREF_ENTRIES}] /W [1 0 0] \
             /Root 1 0 R {previous}\
             /Length {MAX_XREF_ENTRIES} >>\nstream\n"
        )
        .expect("a Vec takes every write");
        file.resize(file.len().saturating_add(MAX_XREF_ENTRIES), 0);
        write!(file, "\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n")
            .expect("a Vec takes every write");
        RECORDS_READ.with(|read| read.set(0));
        let table = read(&FileBytes::from(file), Limits::default()).expect("the chain is read");
        assert_eq!(
            table.sections.len(),
            older.saturating_add(1),
            "every section is within the entry budget, whose free records count for nothing"
        );
        RECORDS_READ.with(std::cell::Cell::get)
    }

    /// A file of `sections` classic tables chained by `/Prev`, each of whose trailers names the one
    /// cross-reference stream of `records` free records.
    fn tables_that_share_a_hybrid_stream(sections: usize, records: usize) -> FileBytes {
        use std::io::Write as _;

        let mut file = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
        let hybrid = file.len();
        write!(
            file,
            "2 0 obj\n<< /Type /XRef /Size {size} /Index [3 {records}] /W [1 0 0] \
             /Length {records} >>\nstream\n",
            size = records.saturating_add(3)
        )
        .expect("a Vec takes every write");
        file.resize(file.len().saturating_add(records), 0);
        file.extend_from_slice(b"\nendstream\nendobj\n");
        let mut previous = String::new();
        let mut at = 0;
        for _ in 0..sections {
            at = file.len();
            write!(
                file,
                "xref\n1 1\n0000000009 00000 n \ntrailer\n\
                 << /Size 2 /Root 1 0 R /XRefStm {hybrid} {previous}>>\n"
            )
            .expect("a Vec takes every write");
            previous = format!("/Prev {at} ");
        }
        write!(file, "startxref\n{at}\n%%EOF\n").expect("a Vec takes every write");
        FileBytes::from(file)
    }

    /// §7.5.8.4 has the reader look in the stream a hybrid table's `/XRefStm` names, and a chain
    /// whose every table names one stream has it read once, by the open and by the walk of its
    /// revisions; the records are free ones, which [`MAX_XREF_ENTRIES`] does not count.
    #[test]
    fn a_stream_every_table_of_a_chain_names_is_read_once() {
        const TABLES: usize = 100;
        const FREE: usize = 1000;
        let file = tables_that_share_a_hybrid_stream(TABLES, FREE);
        let table = read(&file, Limits::default()).expect("the chain is read");
        assert_eq!(table.sections.len(), TABLES.saturating_add(1));

        RECORDS_READ.with(|read| read.set(0));
        let mut revisions = 0_usize;
        walk_revisions(&file, Limits::default(), |_| {
            revisions = revisions.saturating_add(1);
        });
        assert_eq!(revisions, TABLES);
        let read = RECORDS_READ.with(std::cell::Cell::get);
        assert!(
            read <= FREE.saturating_mul(4),
            "the walk read {read} records of a stream of {FREE}"
        );
    }

    /// The decoded bytes of a chain's streams are counted together, and the stream that passes
    /// [`MAX_XREF_BYTES`] refuses the chain by that name.
    #[test]
    fn a_chain_whose_streams_decode_past_the_bound_is_refused() {
        let file = tables_that_share_a_hybrid_stream(1, 10);
        let hybrid = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".len();
        let section = read_section(&file, hybrid, 0, Limits::default(), MAX_XREF_ENTRIES, 0)
            .expect("the stream reads")
            .expect("it is a section");
        assert_eq!(section.entries.decoded(), 10);
        let mut budget = Budget {
            decoded: MAX_XREF_BYTES.saturating_sub(10),
            ..Budget::default()
        };
        budget
            .decode(&section.entries)
            .expect("the bound itself is admitted");
        assert!(matches!(
            budget.decode(&section.entries),
            Err(SyntaxError::LimitExceeded {
                limit: "MAX_XREF_BYTES",
                ..
            })
        ));
    }

    /// Review 3170's C11: once the bound on a stream's records has spent the entry budget, the
    /// exact count of the sections read so far decides, and each section is counted once however
    /// many follow it. §7.5.8.2's Table 18 makes a type 0 record a free object, which
    /// [`MAX_XREF_ENTRIES`] does not count.
    #[test]
    #[cfg_attr(miri, ignore = "decodes 2^23 records")]
    fn a_section_is_counted_once_however_many_follow_it() {
        let eight = records_an_open_reads_behind_a_free_stream(8);
        let sixteen = records_an_open_reads_behind_a_free_stream(16);
        assert!(
            eight >= MAX_XREF_ENTRIES,
            "the bound was spent, so the stream was counted: {eight}"
        );
        assert_eq!(
            sixteen, eight,
            "eight more sections, none of whose entries is a stream's record, decode none"
        );
    }
}
