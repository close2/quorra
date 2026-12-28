//! The one channel every repair this reader makes is reported on (ADR 3477, ADR 3505).
//!
//! # Why a reader that repairs must say so
//!
//! This crate reads malformed files as far as it can: a cross-reference table rebuilt by
//! scanning, a stream's extent found by its `endstream` where `/Length` is wrong, a 34-digit
//! integer read as the nearest real. A viewer needs that. A validator reading the same file
//! through the same code judges the *repaired* reading rather than the bytes, and certifies a
//! file it never saw — which is how the PDF/A validator's misses were found, one at a time, by
//! another program (ADRs 3393, 3427). So every repair is a [`Repair`]: a [`RepairClass`] that
//! says what the file broke and what was read instead, and a [`Site`] that says where.
//!
//! # Where a repair is recorded
//!
//! On the [`crate::Document`] that read the file, in a log beside its object cache
//! ([`crate::Document::record_repair`], [`crate::Document::repairs`]). The log is about how the
//! bytes were read, not about what they say, which is why it sits beside the cache rather than
//! being a change to the document (`CLAUDE.md`, "`pdf_syntax::Document` stays immutable").
//! Two readers below the document carry their own until one exists to take them: the
//! [`crate::Lexer`] (and the [`crate::Parser`] over it), whose repairs a caller takes with
//! [`crate::Lexer::repairs`], and the [`crate::XrefTable`], which is read before the document
//! is built and whose repairs the document takes when it is.
//!
//! # The classes
//!
//! Every class this crate can record is a `pub static` here and is listed in [`CLASSES`], so a
//! validator can map each one to the rule it touches and a test can prove the map whole. The
//! crates above declare their own slices the same way. A class's [`RepairClass::name`] is stable:
//! it is what a validator's mapping table and a report name, so renaming one is a change to both.
//!
//! What is **not** a class is said beside the code that does it, with a `// not a repair:`
//! comment naming the clause that makes the reader's reading the specification's — an absent
//! entry's default, §7.3.4.2's ignored escape, §7.3.4.3's assumed final digit.

use crate::object::ObjectId;

/// One kind of repair: what the file broke, and what this reader read instead.
///
/// Compared and ordered by its three sentences, so that a report holding the classes a reading
/// made — the interpreter's own, which a viewer words — can keep each once (ADR 6213).
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepairClass {
    /// The stable identifier, `crate/what-was-repaired`, which mappings and reports name.
    pub name: &'static str,
    /// The ISO 32000-2 clause the file departs from.
    pub clause: &'static str,
    /// One sentence: what the file wrote, and what was read in its place.
    pub read_instead: &'static str,
}

/// Where in the file a repair was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Site {
    /// The file as a whole: its cross-reference chain, its trailer, its header.
    WholeFile,
    /// A byte offset into the file.
    Offset(usize),
    /// An indirect object, as a whole.
    Object(ObjectId),
    /// A byte offset inside an indirect object's *data* — a decoded object stream, a content
    /// stream — rather than into the file.
    Within(ObjectId, usize),
    /// Inside a content stream: the one of the page or form `XObject` with this identifier, or one
    /// its reader holds without an object. A content stream's data crosses an archival conversion
    /// byte for byte, so a repair made in it is one a rewrite of the file does not undo, where the
    /// same class at [`Self::Object`] is one it does (ADR 3521).
    Content(Option<ObjectId>),
}

/// One repair: its class, and where it was made.
#[derive(Debug, Clone, Copy)]
pub struct Repair {
    /// What kind of repair it was.
    pub class: &'static RepairClass,
    /// Where it was made.
    pub at: Site,
}

impl Repair {
    /// A repair of `class` at `at`.
    #[must_use]
    pub const fn new(class: &'static RepairClass, at: Site) -> Self {
        Self { class, at }
    }

    /// This repair with an offset into a slice moved to the slice's place: an offset into
    /// bytes that begin at file offset `base` becomes a file offset, and one into an object's
    /// data becomes [`Site::Within`] that object. A site that names no offset is kept.
    #[must_use]
    pub fn placed(self, base: usize, object: Option<ObjectId>) -> Self {
        let at = match (self.at, object) {
            (Site::Offset(offset), Some(object)) => Site::Within(object, offset),
            (Site::Offset(offset), None) => Site::Offset(offset.saturating_add(base)),
            (other, _) => other,
        };
        Self { at, ..self }
    }
}

/// Two repairs are the same where their classes' names and their sites are.
impl PartialEq for Repair {
    fn eq(&self, other: &Self) -> bool {
        self.class.name == other.class.name && self.at == other.at
    }
}

impl Eq for Repair {}

impl PartialOrd for Repair {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// By class name, then by site: the order a report lists them in.
impl Ord for Repair {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.class
            .name
            .cmp(other.class.name)
            .then(self.at.cmp(&other.at))
    }
}

/// How many sites of one class a log keeps; the rest are counted.
///
/// A content stream of a million unmatched `)` is a million repairs of one class, and a log that
/// kept them all would be the decompression bomb this crate's [`crate::Limits`] exist to refuse.
/// What a validator needs of a class is that it happened and where, first; the count says how
/// often.
///
/// **Which** sites are kept is the least of them in [`Site`]'s order — the file's order — and
/// never the first to arrive. Reads happen when a caller asks for an object, so the order sites
/// arrive in is the order of the caller's questions; a log that kept the first made a validator's
/// report depend on which of its rows asked first (ADR 6133).
pub const SITES_KEPT_PER_CLASS: usize = 4096;

/// The sites kept under one name — a repair class's or a bound's — with what each holds, and how
/// many recordings fell past [`SITES_KEPT_PER_CLASS`].
#[derive(Debug, Clone)]
struct Bounded<T> {
    /// The least sites recorded, each with what it holds.
    sites: std::collections::BTreeMap<Site, T>,
    /// How many recordings were at a site not kept, a site recorded twice counted twice.
    beyond: u64,
}

impl<T> Bounded<T> {
    /// Nothing kept.
    const fn new() -> Self {
        Self {
            sites: std::collections::BTreeMap::new(),
            beyond: 0,
        }
    }

    /// Records `held` at `at`, or passes an existing site's holding to `again`; then, past the
    /// bound, lets the greatest site go and counts its recordings, which `times` reads.
    ///
    /// Inserting before evicting is what makes the kept set the least sites whatever the order:
    /// a site greater than every kept one is let go at once, and a lesser one takes the place of
    /// the greatest.
    fn record(&mut self, at: Site, held: T, again: impl FnOnce(&mut T), times: impl Fn(&T) -> u64) {
        if let Some(existing) = self.sites.get_mut(&at) {
            again(existing);
            return;
        }
        self.sites.insert(at, held);
        if self.sites.len() > SITES_KEPT_PER_CLASS
            && let Some((_, evicted)) = self.sites.pop_last()
        {
            self.beyond = self.beyond.saturating_add(times(&evicted));
        }
    }
}

/// The repairs one reader has made, deduplicated, the least [`SITES_KEPT_PER_CLASS`] sites a
/// class, and beside them the [`Cut`]s where its reading ran out of a bound (ADR 4393).
///
/// What it holds is a function of the repairs and cuts recorded and never of the order they
/// were recorded in (ADR 6133).
#[derive(Debug, Default, Clone)]
pub struct RepairLog {
    /// Per class name, the class and its kept sites, each with how often it was recorded.
    kept: std::collections::BTreeMap<&'static str, (&'static RepairClass, Bounded<u64>)>,
    /// Per bound name, its kept sites, each with its cut and how often one was recorded there.
    cuts: std::collections::BTreeMap<&'static str, Bounded<(Cut, u64)>>,
}

impl RepairLog {
    /// Records one repair; a repair already recorded is not recorded twice.
    pub fn record(&mut self, repair: Repair) {
        let (_, sites) = self
            .kept
            .entry(repair.class.name)
            .or_insert_with(|| (repair.class, Bounded::new()));
        sites.record(
            repair.at,
            1,
            |times| *times = times.saturating_add(1),
            |times| *times,
        );
    }

    /// The repairs kept, in order.
    pub fn repairs(&self) -> impl Iterator<Item = Repair> + '_ {
        self.kept
            .values()
            .flat_map(|(class, kept)| kept.sites.keys().map(|at| Repair::new(class, *at)))
    }

    /// How many repairs of the class named `name` were recorded at sites past the ones kept —
    /// counted as recorded, since a site past the log cannot be told from one recorded before it.
    #[must_use]
    pub fn beyond_the_log(&self, name: &str) -> u64 {
        self.kept.get(name).map_or(0, |(_, kept)| kept.beyond)
    }

    /// Each class the log holds a repair of, once, in name order: what a reader is told a file
    /// needed, where the sites are the validator's business.
    pub fn classes(&self) -> impl Iterator<Item = &'static RepairClass> + '_ {
        self.kept.values().map(|(class, _)| *class)
    }

    /// Whether nothing was repaired.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// Records one cut; of the cuts of one bound at one site the one kept is the least by what
    /// was spent and then by the figure, so that the order they arrived in does not choose it,
    /// and the least [`SITES_KEPT_PER_CLASS`] sites of one bound are kept, the rest counted.
    pub fn record_cut(&mut self, cut: Cut) {
        self.cuts
            .entry(cut.bound.name)
            .or_insert_with(Bounded::new)
            .record(
                cut.at,
                (cut, 1),
                |(kept, times)| {
                    *times = times.saturating_add(1);
                    if (cut.spent, cut.limit) < (kept.spent, kept.limit) {
                        *kept = cut;
                    }
                },
                |(_, times)| *times,
            );
    }

    /// The cuts kept, by bound name and then by site.
    pub fn cuts(&self) -> impl Iterator<Item = Cut> + '_ {
        self.cuts
            .values()
            .flat_map(|kept| kept.sites.values().map(|(cut, _)| *cut))
    }

    /// The first cut of each bound that was reached, in name order: what a reader is told was
    /// left unread, where the sites are the validator's business.
    pub fn first_cuts(&self) -> impl Iterator<Item = Cut> + '_ {
        self.cuts
            .values()
            .filter_map(|kept| kept.sites.values().next().map(|(cut, _)| *cut))
    }

    /// How many cuts of the bound named `name` were recorded at sites past the ones kept.
    #[must_use]
    pub fn cuts_beyond_the_log(&self, name: &str) -> u64 {
        self.cuts.get(name).map_or(0, |kept| kept.beyond)
    }
}

/// One bound this reader keeps against a hostile file, which a reading can run out of: what it
/// bounds, and what is not read past it (ADR 4393).
///
/// **A bound is not a repair.** A [`RepairClass`] says what the file broke; a `BoundClass` says
/// where this reader stopped, and the file may be valid — `CLAUDE.md` principle 3 asks for the
/// bound, and principle 1 forbids stopping in silence. So a reading that runs out records a
/// [`Cut`] of its class on the same channel as the repairs (the owner's `doc/questions/A1746`),
/// and a validator maps every class to "not fully read", never to a breach of the base standard.
///
/// Each crate declares its own with [`crate::bound_classes!`], which also lists them in that
/// crate's `BOUNDS` slice, so the set is enumerable and ADR 3477's closing gate can hold the
/// validator's mapping to it.
#[derive(Debug)]
pub struct BoundClass {
    /// The stable identifier, `crate/what-is-bounded`, which mappings and reports name.
    pub name: &'static str,
    /// One phrase: what is counted, in what unit, and over which scope.
    pub counts: &'static str,
    /// One sentence: what this reader does not read once the bound is reached.
    pub not_read: &'static str,
}

/// One reading that ran out of a bound: which bound, where, and how far it got (ADR 4393).
///
/// `spent` and `limit` are in the bound's own unit — objects entered, levels nested, bytes
/// decoded — as [`BoundClass::counts`] states it. `#[must_use]` because a cut a caller drops is
/// the silent stop this type exists to end: it goes to [`crate::Document::record_cut`].
#[derive(Debug, Clone, Copy)]
#[must_use = "a cut is recorded on the document's channel (`Document::record_cut`), never dropped"]
pub struct Cut {
    /// The bound that was reached.
    pub bound: &'static BoundClass,
    /// Where the reading stopped.
    pub at: Site,
    /// How much the reading had asked for when it stopped, the refused charge included.
    pub spent: u64,
    /// The bound's figure.
    pub limit: u64,
}

/// Two cuts are the same where their bounds' names, sites and figures are.
impl PartialEq for Cut {
    fn eq(&self, other: &Self) -> bool {
        self.bound.name == other.bound.name
            && self.at == other.at
            && self.spent == other.spent
            && self.limit == other.limit
    }
}

impl Eq for Cut {}

/// Declares a crate's [`BoundClass`]es as `pub static` items and lists them in a `pub static
/// BOUNDS` slice, in declaration order (ADR 4393).
///
/// The grammar is one line a class, `ITEM = "crate/name", "what is counted", "what is not
/// read";`, which `tools/conformance/tests/repair_classes.rs` reads from the source to hold
/// `pdf-archive`'s mapping to every crate's slice.
#[macro_export]
macro_rules! bound_classes {
    ($($(#[$doc:meta])* $item:ident = $name:literal, $counts:literal, $not_read:literal;)*) => {
        $(
            $(#[$doc])*
            pub static $item: $crate::repair::BoundClass = $crate::repair::BoundClass {
                name: $name,
                counts: $counts,
                not_read: $not_read,
            };
        )*
        /// Every bound this crate keeps, in declaration order (ADR 4393).
        pub static BOUNDS: &[&$crate::repair::BoundClass] = &[$(&$item),*];
    };
}

macro_rules! classes {
    ($($(#[$doc:meta])* $item:ident = $name:literal, $clause:literal, $instead:literal;)*) => {
        $(
            $(#[$doc])*
            pub static $item: RepairClass = RepairClass {
                name: $name,
                clause: $clause,
                read_instead: $instead,
            };
        )*
        /// Every class this crate records, in declaration order (ADR 3477).
        pub static CLASSES: &[&RepairClass] = &[$(&$item),*];
    };
}

classes! {
    // ---- the lexer, §7.2 and §7.3 ----------------------------------------------------------

    /// A `>` that is not half of `>>`, or a `)` that closes no string.
    DELIMITER_UNMATCHED = "syntax/delimiter-unmatched", "ISO 32000-2 §7.2.3",
        "a delimiter that opens or closes nothing was read as a one-byte keyword";
    /// A `#` in a name not followed by two hexadecimal digits.
    NAME_ESCAPE_INCOMPLETE = "syntax/name-escape-incomplete", "ISO 32000-2 §7.3.5",
        "a NUMBER SIGN in a name not followed by two hexadecimal digits was read as itself";
    /// A `#00` escape, which writes the one byte a name may not hold.
    NAME_HOLDS_NULL = "syntax/name-holds-null", "ISO 32000-2 §7.3.5",
        "a name whose NUMBER SIGN escape writes character code 0, which a name may not hold, was \
         read with that byte in it";
    /// A literal string whose parentheses never balance.
    STRING_UNTERMINATED = "syntax/string-unterminated", "ISO 32000-2 §7.3.4.2",
        "a literal string with no closing parenthesis was read to the end of the data";
    /// A hexadecimal string with no closing `>`.
    HEXADECIMAL_STRING_UNTERMINATED = "syntax/hexadecimal-string-unterminated",
        "ISO 32000-2 §7.3.4.3",
        "a hexadecimal string with no closing GREATER-THAN SIGN was read to the end of the data";
    /// A byte in a hexadecimal string that is neither a digit nor white space.
    HEXADECIMAL_STRING_STRAY_BYTE = "syntax/hexadecimal-string-stray-byte",
        "ISO 32000-2 §7.3.4.3",
        "a byte in a hexadecimal string that is neither a digit nor white space was skipped";
    /// An integer too large for 64 bits.
    INTEGER_PAST_I64 = "syntax/integer-past-i64", "ISO 32000-2 §7.3.3",
        "an integer too large for 64 bits was read as the nearest real";
    /// A number written with an exponent, or one too large for a real.
    NUMBER_WITH_AN_EXPONENT = "syntax/number-with-an-exponent", "ISO 32000-2 §7.3.3",
        "a number written in exponential form, which the clause does not admit, was read as \
         its value";
    /// A run like `1.2.3` or `12pt` whose front alone spells a number.
    NUMBER_SALVAGED = "syntax/number-salvaged", "ISO 32000-2 §7.3.3",
        "a run of regular characters spelling no number was read as the number off its front";

    // ---- the object parser, §7.3.7 to §7.3.10 ----------------------------------------------

    /// `N G R` with a number or generation outside its range.
    REFERENCE_OUT_OF_RANGE = "syntax/reference-out-of-range", "ISO 32000-2 §7.3.10",
        "an indirect reference whose object number is past this reader's range or whose \
         generation number is past §7.5.4's 65,535 was read as a reference to the null object";
    /// `N G R` or `N G obj` whose number is written with a sign or a leading zero.
    OBJECT_NUMBER_SPELLING = "syntax/object-number-spelling", "ISO 32000-2 §7.3.10",
        "an object or generation number written with a sign or a leading zero, outside the \
         grammar Errata Collection issue #379 states, was read as its value";
    /// A dictionary key written twice.
    DUPLICATE_KEY = "syntax/duplicate-key", "ISO 32000-2 §7.3.7",
        "a key written twice in one dictionary was read once, at its first entry";
    /// A dictionary entry whose key is not a name.
    KEY_NOT_A_NAME = "syntax/key-not-a-name", "ISO 32000-2 §7.3.7",
        "a value written where a dictionary key belongs, which is not a name, was skipped whole";
    /// The `stream` keyword's end-of-line marker padded, or a CARRIAGE RETURN alone.
    STREAM_KEYWORD_LINE_ENDING = "syntax/stream-keyword-line-ending", "ISO 32000-2 §7.3.8.1",
        "the stream keyword's end-of-line marker, padded or a CARRIAGE RETURN alone, was \
         taken as the start of the data";
    /// A stream whose stated `/Length` does not end it.
    STREAM_EXTENT_FROM_ENDSTREAM = "syntax/stream-extent-from-endstream", "ISO 32000-2 §7.3.8.2",
        "a stream whose /Length is absent, wrong or not an integer was read to its endstream";
    /// A stream written as the value of an array element or a dictionary entry.
    STREAM_NOT_INDIRECT = "syntax/stream-not-indirect", "ISO 32000-2 §7.3.8.1",
        "a stream written directly as an array element or a dictionary entry's value, where it \
         shall be an indirect object, was read as that value";
    /// A stream with no `endstream` keyword.
    ENDSTREAM_MISSING = "syntax/endstream-missing", "ISO 32000-2 §7.3.8.1",
        "a stream with no endstream keyword was read without one";
    /// An indirect object with no `endobj` keyword.
    ENDOBJ_MISSING = "syntax/endobj-missing", "ISO 32000-2 §7.3.10",
        "an indirect object with no endobj keyword was read without one";
    /// A generation number in an object header that no object has: a negative one, or one past
    /// §7.5.4's largest.
    GENERATION_OUT_OF_RANGE = "syntax/generation-out-of-range", "ISO 32000-2 §7.3.10",
        "what stands under an object header whose generation number is negative or past 65 535 was \
         read as no object a reference names";

    // ---- objects, §7.3.10 and §7.5 -----------------------------------------------------------

    /// An object at its entry's offset that does not parse.
    OBJECT_UNPARSABLE = "syntax/object-unparsable", "ISO 32000-2 §7.3.10",
        "an indirect object that does not parse was read as null";
    /// An object whose loading reaches itself through references.
    REFERENCE_CYCLE = "syntax/reference-cycle", "ISO 32000-2 §7.3.10",
        "an object that its own loading refers back to was read as null at the second visit";
    /// A file with no `%PDF-` or `%FDF-` header, read with its offsets counted from byte zero.
    HEADER_MISSING = "syntax/header-missing", "ISO 32000-2 §7.5.2",
        "a file with no header was read with its byte offsets counted from its first byte";
    /// A cross-reference entry whose offset is not its object's header.
    XREF_OFFSET_SEARCHED = "syntax/xref-offset-searched", "ISO 32000-2 §7.5.4",
        "an object whose entry's offset is not its header was found by its own header";
    /// A compressed object its object stream does not hold.
    COMPRESSED_OBJECT_ABSENT = "syntax/compressed-object-absent", "ISO 32000-2 §7.5.7",
        "an object its entry places in an object stream that does not hold it was read as null";

    // ---- the cross-reference information, §7.5.4 to §7.5.8 -------------------------------

    /// The cross-reference table rebuilt by scanning for object headers.
    XREF_REBUILT = "syntax/xref-rebuilt", "ISO 32000-2 §7.5.4",
        "cross-reference information that is absent, unreadable or wrong was replaced by a \
         scan for object headers";
    /// A `/Prev` chain that loops, points nowhere, or is not an offset.
    XREF_CHAIN_CUT = "syntax/xref-chain-cut", "ISO 32000-2 §7.5.6",
        "a /Prev or /XRefStm that loops, is not an offset, or reaches no section ended the \
         chain there";
    /// Entries a section declares that could not be read.
    XREF_ENTRIES_LOST = "syntax/xref-entries-lost", "ISO 32000-2 §7.5.4",
        "a cross-reference section's entries that do not read were declared unread";
    /// A subsection renumbered because its in-use entries agree on a displacement.
    XREF_SUBSECTION_REALIGNED = "syntax/xref-subsection-realigned", "ISO 32000-2 §7.5.4",
        "a subsection whose first object number is wrong was renumbered by its objects' headers";
    /// Two entries for one object number in one section: overlapping subsections.
    XREF_ENTRY_DUPLICATED = "syntax/xref-entry-duplicated", "ISO 32000-2 §7.5.4",
        "an object number given more than one entry in one cross-reference section was read by \
         its first in-use entry, or as free where every entry was free";
    /// A trailer entry an update left out, taken from an older trailer.
    TRAILER_ENTRY_INHERITED = "syntax/trailer-entry-inherited", "ISO 32000-2 §7.5.6",
        "a trailer entry an added trailer left out, which §7.5.6 requires it to restate, was \
         read from the previous trailer";
    /// A cross-reference stream's dictionary naming `/XRefStm`, which Table 19 places only in a
    /// hybrid-reference file's trailer.
    XREF_STREAM_HYBRID_POINTER = "syntax/xref-stream-hybrid-pointer", "ISO 32000-2 §7.5.8.4",
        "an /XRefStm in a cross-reference stream's dictionary, where Table 19 does not place it, \
         was followed as a hybrid-reference file's would be";
    /// A trailer found by scanning rather than where the section ends.
    TRAILER_FOUND_BY_SCAN = "syntax/trailer-found-by-scan", "ISO 32000-2 §7.5.5",
        "a trailer dictionary absent or unreadable where the section ends was found by scanning";
    /// A `trailer` keyword followed by no dictionary, or none found at all.
    TRAILER_UNREADABLE = "syntax/trailer-unreadable", "ISO 32000-2 §7.5.5",
        "a trailer that does not parse as a dictionary, or is not found, was read as empty";
    /// A catalog chosen by its `/Type`, the trailer naming none.
    CATALOG_FOUND_BY_SCAN = "syntax/catalog-found-by-scan", "ISO 32000-2 §7.5.5",
        "a trailer naming no catalog was given the first object whose /Type is /Catalog";
    /// A cross-reference stream's `/W`, `/Size` or `/Index` of the wrong type or shape.
    XREF_STREAM_FIELDS = "syntax/xref-stream-fields", "ISO 32000-2 §7.5.8.2",
        "a cross-reference stream's /W, /Size or /Index of the wrong type or shape was read \
         as far as it goes";
    /// A cross-reference stream record of a type the clause does not define.
    XREF_STREAM_RECORD = "syntax/xref-stream-record", "ISO 32000-2 §7.5.8.3",
        "a cross-reference stream record of an undefined type or with an out-of-range field was \
         read as a free entry";
    /// `startxref` not where the file's end puts it, or not an offset.
    STARTXREF_SEARCHED = "syntax/startxref-searched", "ISO 32000-2 §7.5.5",
        "a startxref outside the file's last bytes, or not an offset, was searched for or \
         replaced by a scan";

    // ---- object streams, §7.5.7 --------------------------------------------------------------

    /// An object stream's header pairs, `/N` or `/First` missing, malformed or out of order.
    OBJECT_STREAM_HEADER = "syntax/object-stream-header", "ISO 32000-2 §7.5.7",
        "an object stream's /N, /First or header pairs, missing, malformed or out of order, \
         were read as far as they go";
    /// An object stream member that does not parse, or lies past the decoded data.
    OBJECT_STREAM_MEMBER_LOST = "syntax/object-stream-member-lost", "ISO 32000-2 §7.5.7",
        "an object stream member that does not parse or lies past the data was read as null";
    /// A compressed object whose object stream cannot be opened.
    OBJECT_STREAM_UNREADABLE = "syntax/object-stream-unreadable", "ISO 32000-2 §7.5.7",
        "an object placed in an object stream that is itself compressed, located nowhere, not a \
         stream, or refused was read as null";
    /// An object stream member that is nothing but an indirect reference.
    OBJECT_STREAM_MEMBER_A_REFERENCE = "syntax/object-stream-member-a-reference",
        "ISO 32000-2 §7.5.7",
        "an object stream member consisting solely of an object reference, which §7.5.7 forbids, \
         was followed to the object it names";
    /// Compressed objects entered into a rebuilt table from their streams' own headers.
    OBJECT_STREAM_MEMBERS_ENUMERATED = "syntax/object-stream-members-enumerated",
        "ISO 32000-2 §7.5.7",
        "compressed objects no cross-reference stream listed were entered from the object \
         streams' own headers";

    // ---- numbers, §7.3.3 -------------------------------------------------------------------

    /// An integer entry written as a real of integral value (ADR 9716).
    INTEGER_WRITTEN_AS_A_REAL = "syntax/integer-written-as-a-real", "ISO 32000-2 §7.3.3",
        "an entry typed as an integer and written as a real of integral value was read as that \
         integer";

    // ---- text strings, §7.9.2.2 -----------------------------------------------------------

    /// A text string whose bytes contradict the encoding they are read in.
    TEXT_STRING_UNDECODABLE = "syntax/text-string-undecodable", "ISO 32000-2 §7.9.2.2",
        "a text string with an odd byte or an unpaired surrogate after the UTF-16BE prefix, a \
         malformed sequence after the UTF-8 one, or a byte Table D.3 leaves undefined, was read \
         with U+FFFD in place of each";

    // ---- stream data, §7.4 ---------------------------------------------------------------

    /// A filter that stopped short of its data's end, or found it corrupt.
    STREAM_DATA_DAMAGED = "syntax/stream-data-damaged", "ISO 32000-2 §7.4",
        "a stream whose filters stopped on damaged data was read as the prefix they decoded";
    /// A stream whose filters refused its data outright.
    STREAM_DATA_UNDECODABLE = "syntax/stream-data-undecodable", "ISO 32000-2 §7.4",
        "a stream whose filters refused its data was read as having none";
    /// `/DecodeParms` that does not match `/Filter` entry for entry.
    DECODE_PARMS_MISMATCHED = "syntax/decode-parms-mismatched", "ISO 32000-2 §7.3.8.2",
        "a /DecodeParms that does not match /Filter entry for entry was matched as far as it goes";

    // ---- encryption, §7.6 ------------------------------------------------------------------

    /// A trailer `/ID` missing or malformed in an encrypted file.
    ENCRYPTION_ID_MISSING = "syntax/encryption-id-missing", "ISO 32000-2 §7.6.4.3",
        "an encrypted file's /ID, missing or not a string, was read as the empty string";
    /// A string or stream that does not decrypt.
    DECRYPTION_FAILED = "syntax/decryption-failed", "ISO 32000-2 §7.6.3",
        "a string or stream that does not decrypt was read as empty";
    /// An encryption dictionary's `/V`, or a standard handler's `/R`, `/O`, `/U` or `/P`, absent
    /// or of the wrong type.
    ENCRYPTION_ENTRY = "syntax/encryption-entry", "ISO 32000-2 §7.6.4.2",
        "an encryption dictionary's /V, or a standard security handler's /R, /O, /U or /P, \
         absent or of the wrong type, was read as zero or empty";
    /// An encryption dictionary's `/V` beside a standard handler's `/R` that Tables 20 and 21 do
    /// not pair, or a `/V` of 0 or 3, which Table 20 says shall not be used (ADR 3985).
    ENCRYPTION_VERSION_REVISION = "syntax/encryption-version-revision", "ISO 32000-2 §7.6.2",
        "an encryption dictionary's /V that Table 21 does not pair with its /R, or a /V of 0 or \
         3, was read by the revision's own algorithms";
}

crate::bound_classes! {
    /// Bytes inflated by §7.4 filter chains that were then refused, per document: the work a
    /// decompression bomb buys, which a decode that succeeds never charges (the owner's
    /// `doc/questions/A1711`, ADR 4463).
    REFUSED_DECODE_BYTES = "syntax/refused-decode-bytes",
        "bytes decoded by filter chains that were then refused, per document",
        "no filter chain not already decoded is run, and each stream asked for after it is \
         refused by name";
    /// Stages one §7.4 `/Filter` chain names, per stream (review 2490, N07; ADR 5805).
    FILTER_CHAIN_STAGES = "syntax/filter-chain-stages",
        "stages named by one stream's /Filter",
        "no stage of the stream's chain is run, and the stream is refused by name";
    /// Cross-reference entries copied into earlier revisions' tables to read their catalogs'
    /// `/Version`, per question (review 2490, N10; ADR 5806).
    REVISION_TABLE_ENTRIES = "syntax/revision-table-entries",
        "cross-reference entries copied to read earlier revisions' catalogs, per reading of the \
         document's version",
        "the catalogs of the revisions past the allowance are not read, and the version is the \
         latest any revision read stated";
    /// References followed from one value to another, or loads nested in one another, before a
    /// chain §7.3.10 allows is given up (ADR 9630).
    REFERENCE_CHAIN_DEPTH = "syntax/reference-chain-depth",
        "references followed one from another, per value resolved",
        "the object past the bound is not read, and the reference is taken as null";
    /// The file held whole for a scan of its object headers (§7.5.4), where the process has no
    /// room for it. What was asked for is the file's length, and the limit is written as zero:
    /// the refusal is the process's, which names no figure (ADR 9630).
    WHOLE_FILE_SCAN_BYTES = "syntax/whole-file-scan-bytes",
        "bytes of the file held at once, per scan of the file for its objects",
        "the file is not scanned, and an object only the scan would find is taken as null";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Lexer};

    /// Every class's name is unique and names its crate, so a mapping keyed by name is a map.
    #[test]
    fn every_class_name_is_unique_and_names_its_crate() {
        let names: std::collections::BTreeSet<_> = CLASSES.iter().map(|class| class.name).collect();
        assert_eq!(names.len(), CLASSES.len());
        assert!(names.iter().all(|name| name.starts_with("syntax/")));
    }

    /// ISO 32000-2 §7.3.4.2: a literal string is balanced parentheses; one that never closes is
    /// read to the end, and the lexer says so where it opened.
    #[test]
    fn an_unterminated_string_is_a_repair_at_its_opening() {
        let mut lexer = Lexer::new(b"1 (abc");
        while lexer.next_token().is_some() {}
        let classes: Vec<_> = lexer
            .repairs()
            .iter()
            .map(|r| (r.class.name, r.at))
            .collect();
        assert_eq!(classes, [(STRING_UNTERMINATED.name, Site::Offset(2))]);
    }

    /// A well-formed run of tokens is no repair at all.
    #[test]
    fn well_formed_tokens_record_nothing() {
        let mut lexer = Lexer::new(b"<< /A (b) /C <0a> /D [1 2.5 -3] >>");
        while lexer.next_token().is_some() {}
        assert_eq!(lexer.repairs(), &[] as &[Repair]);
    }

    /// ISO 32000-2 §7.5.4: a file with no cross-reference table is read by a scan, and the
    /// document's log says the table was rebuilt.
    #[test]
    fn a_rebuilt_table_is_in_the_documents_log() {
        let bytes = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                      2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n%%EOF\n";
        let document = Document::open(bytes.to_vec()).expect("a scan finds the objects");
        let names: Vec<_> = document.repairs().iter().map(|r| r.class.name).collect();
        assert!(names.contains(&XREF_REBUILT.name), "{names:?}");
    }

    /// The log keeps one site once, and at most [`SITES_KEPT_PER_CLASS`] sites a class.
    #[test]
    fn the_log_is_bounded_per_class() {
        let mut log = RepairLog::default();
        for offset in 0..SITES_KEPT_PER_CLASS {
            log.record(Repair::new(&DUPLICATE_KEY, Site::Offset(offset)));
            log.record(Repair::new(&DUPLICATE_KEY, Site::Offset(offset)));
        }
        for offset in SITES_KEPT_PER_CLASS..SITES_KEPT_PER_CLASS + 10 {
            log.record(Repair::new(&DUPLICATE_KEY, Site::Offset(offset)));
        }
        assert_eq!(log.repairs().count(), SITES_KEPT_PER_CLASS);
        assert_eq!(log.beyond_the_log(DUPLICATE_KEY.name), 10);
    }

    /// Which sites a log keeps is a function of the sites recorded, never of their order: the
    /// least [`SITES_KEPT_PER_CLASS`] of a class, the rest counted (ADR 6133).
    #[test]
    fn the_log_keeps_the_same_sites_in_either_order() {
        let sites = 2 * SITES_KEPT_PER_CLASS;
        let mut forwards = RepairLog::default();
        let mut backwards = RepairLog::default();
        for offset in 0..sites {
            forwards.record(Repair::new(&DUPLICATE_KEY, Site::Offset(offset)));
            backwards.record(Repair::new(
                &DUPLICATE_KEY,
                Site::Offset(sites - 1 - offset),
            ));
        }
        let kept = |log: &RepairLog| log.repairs().map(|repair| repair.at).collect::<Vec<_>>();
        let least: Vec<_> = (0..SITES_KEPT_PER_CLASS).map(Site::Offset).collect();
        assert_eq!(kept(&forwards), least);
        assert_eq!(kept(&backwards), least);
        assert_eq!(
            backwards.beyond_the_log(DUPLICATE_KEY.name),
            forwards.beyond_the_log(DUPLICATE_KEY.name)
        );
    }
}
