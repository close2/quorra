//! A whole file written as ISO 32000-2 Annex F's linearised PDF, and a linearised file recognised.
//!
//! # What this is
//!
//! [`crate::serialize()`] writes a finished [`Assembly`] in the assembly's own order. This module
//! writes the same assembly in the order Annex F prescribes, with the two additions §F.1 names —
//! "\[r]ules for the ordering of objects in the PDF file" and "hint tables, that enable efficient
//! navigation within the document". It is structure and nothing else: every object's value is the
//! one the assembly holds, a stream's data is the assembly's bytes, and the only dictionaries this
//! module changes are page objects, which §F.3.7 and §F.3.10 require to state their inheritable
//! attributes themselves (§7.7.3.4's four entries, copied down from the nearest ancestor that
//! states each).
//!
//! # The file, part by part
//!
//! §F.3.1 divides a linearised file into eleven parts "\[f]or pedagogical reasons", and
//! [`serialize_linearized`] writes them in this order:
//!
//! | part | what | F.x |
//! |---|---|---|
//! | 1 | §7.5.2's header | §F.3.2 |
//! | 2 | the linearization parameter dictionary | §F.3.3 |
//! | 3 | the first-page cross-reference section and trailer | §F.3.4 |
//! | 5 | the primary hint stream | §F.3.6 |
//! | 4 | the catalog and the objects §F.3.5 names | §F.3.5 |
//! | 6 | the first page's objects | §F.3.7 |
//! | 7 | every other page's objects, in page order | §F.3.8 |
//! | 8 | the objects two or more of those pages share | §F.3.9 |
//! | 9 | everything else, grouped by §F.3.10's categories | §F.3.10 |
//! | 11 | the main cross-reference section and trailer | §F.3.11 |
//!
//! Part 5 before part 4 is §F.3.6's own permission — "the order of this part and the document
//! catalog dictionary and document-level objects, shown as part 4, may be reversed" — and it is
//! taken because of §F.4.1's rule for positions: "a position greater than the hint stream offset
//! shall have the hint stream length added to it". Every position a hint table states is in part 6
//! or later, so with part 4 between the hint stream and the first of them, no stated position is
//! ever *equal* to the hint stream's offset, which is the one case that sentence does not decide.
//! Part 10, the overflow hint stream, is not written: §F.3.6 makes it optional ("\[t]he overflow hint
//! stream, part 10, is optional") and every table fits in the primary one.
//!
//! # Object streams, and the cross-reference streams they need
//!
//! Where the caller's [`Options`] generate §7.5.7's object streams, each run of objects a hint
//! table describes in the second group — each later page's, each shared object, each §F.3.10
//! category — has its packable objects gathered into carriers of its own, placed where the first
//! of them stood, so that a hint table's group is still a run of whole objects. The first group,
//! parts 4 and 6, is written whole (ADR 1337). §F.3.1 states the rest, and each sentence is one
//! decision here:
//!
//! - "These additional objects may not be contained in an object stream: the linearization
//!   dictionary, the document catalog dictionary, and page objects."
//! - "Objects stored within object streams shall be given the highest range of object numbers
//!   within the main and first-page cross-reference sections" — so the second group's compressed
//!   objects are numbered after its whole objects, and the first-page section, whose last entry
//!   §F.3.6 and §F.3.4 give to the hint stream, holds no compressed object for the hint stream to
//!   follow.
//! - "For PDF files containing object streams, hint data may specify the location and size of the
//!   object streams only (or uncompressed objects), not the individual compressed objects.
//!   Similarly, shared object references shall be made to the object stream containing a
//!   compressed object, not to the compressed object itself." — every hint table counts items, and
//!   a carrier is one item and one shared object group.
//! - "Cross-reference streams (7.5.8, "Cross-reference streams") may be used in place of
//!   traditional cross-reference tables" — and Table 18 makes them necessary, since only a stream
//!   has a type 2 entry. The first-page stream is the object after the parameter dictionary, with
//!   `/Index` over §F.3.4's single subsection; the main one closes the second group's whole
//!   objects, and Table F.1's `/T` is its offset.
//!
//! Without object streams, [`Options::form`] decides the two sections' form as it does for
//! [`crate::serialize::serialize`]. ADR 1309 is the design.
//!
//! # Every offset is correct by construction
//!
//! The parameter dictionary states the file's length and the hint stream's offset, and it is the
//! second thing in the file; the first-page trailer states the main cross-reference section's
//! offset, and it is the third. So the lengths of parts 2, 3 and 5 decide every offset in the
//! file, and parts 2 and 3 contain offsets. [`serialize_linearized`] therefore renders every
//! object once, with its final number, and then **computes the layout to a fixed point before a
//! byte is written**: it lays the file out with the three variable parts at their current lengths,
//! renders the three from that layout, and repeats until none of them changed length. Each value
//! grows with the lengths and each length grows with the values, so the lengths only increase, and
//! they stop within a few iterations. Nothing is written until they have stopped, so nothing is
//! patched after the write and no field is padded to a guessed width. ADR 1293.
//!
//! The cost is memory: the rendered objects are held until the layout is known. A carried
//! stream's data is the assembly's `Arc<[u8]>` and is not copied; a recompressed one was already
//! in memory under [`crate::serialize::Streams::Recompress`]'s own stated cost.
//!
//! # How a hint table's fields are packed
//!
//! ISO 32000-2 §F.4.1:
//!
//! > In general, this byte stream shall be treated as a bit stream, high-order bit first, which
//! > shall then be subdivided into fields of arbitrary width without regard to byte boundaries.
//! > However, each hint table shall begin at a byte boundary.
//!
//! **Every item's run of fields is padded to a byte boundary**, with zero bits: a table's header is
//! one run, and each item of Tables F.4, F.6, F.8 and F.12, taken across every entry, is another.
//! The first sentence says the fields inside a run need not be aligned; the second's exception is
//! read as the format's author has implemented it since it was published and as every reader of
//! the tables this tree knows of expects — the "table" that begins on a byte is each such run —
//! because the reading that would align only whole tables restates what a stream's byte offsets
//! already guarantee and does no work. That is `doc/questions/A131`'s reading, taken as §F.4.1's
//! operative one rather than as a departure, and it is revisited when an edition or a corrigendum
//! states the packing either way (ADR 1328).
//!
//! # Reading one
//!
//! [`state`] is the reader's half, and it is §F.1's and Table F.1's rule rather than an
//! accelerator: "Incremental update shall still be permitted, but the resulting PDF is no longer
//! linearized and subsequently shall be treated as ordinary PDF", and a `/L` that does not match
//! "indicates that the file is not linearized and shall be treated as ordinary PDF file, ignoring
//! linearization information". This tree reads every file through §7.5's cross-reference chain,
//! which is what "ordinary PDF" means, so the hint tables are never trusted for anything; what
//! [`state`] answers is whether the file still *is* linearised, so that a caller can say so.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write;
use std::sync::Arc;

use crate::Document;
use crate::object::{Dictionary, Name, Object, ObjectId, Stream};
use crate::serialize::{
    Assembly, Entropy, FREE_FOREVER, Form, MAX_TABLE_OFFSET, Numbered, Options, Protected,
    Protection, SerializeError, Written, carrier_level, catalog_of, deflate, header,
    header_version,
};
use crate::version::Version;
use crate::write;
use crate::write::NonFinite;
use crate::xref::Location;
use crate::xref_records::{Record, Records};

/// The lowest version a linearised file may state: §F.3.2 as Errata Collection 3 Issue #331
/// amends it, striking the "1.1" of "may be applied to any PDF file of version 1.1 or greater"
/// and writing 1.2 (ADR 2958). An older document is written at 1.2 rather than refused, because
/// every construct a 1.0 or 1.1 file can hold is one a 1.2 file may hold, so the raise states
/// nothing the content does not meet.
const LINEARIZATION_FLOOR: Version = Version { major: 1, minor: 2 };

/// The deepest a value tree is walked for references, the serializer's own bound.
const MAX_VALUE_DEPTH: usize = 257;

/// The most `/Parent` hops followed when a page's inheritable attributes are pushed down.
///
/// §7.7.3.4's inheritance runs up the page tree, and a tree deeper than this is one no reader in
/// this tree walks either.
const MAX_ANCESTORS: usize = 256;

/// The most times the layout is recomputed before the writer gives up.
///
/// The lengths only grow, and each can grow by a digit at most a handful of times, so this is a
/// ceiling on a loop that stops within three or four iterations on every input; reaching it would
/// be a defect in this module, which [`LinearizeError::Unsettled`] names rather than a hang.
const MAX_LAYOUT_PASSES: usize = 32;

/// The objects §F.3.7's page walks may enter that an earlier page's walk already entered, summed
/// over the pages (review 2490's N13, ADR 6262): 2^22.
///
/// Each page's walk keeps a set of what it entered, so one walk is at most every object once;
/// what nothing bounded is the walks together, since an object two pages reach is entered by
/// both. That is no defect — Table F.4's per-page entry lists a shared object identifier for
/// each shared object the page references, so the walks' re-entries are the hint table's own
/// size — but an assembly of `p` pages sharing a closure of `s` objects asks `p × s` of them, in
/// time and in the closures [`Placement`] keeps. Not tuned to a corpus: at the sixteen bytes a
/// closure keeps an entry, and as much again for the hint table's reference, 2^22 re-entries
/// hold the writer under 128 MiB, and still admit four thousand pages each sharing a thousand
/// objects, far past what a real document's pages share.
const PAGE_WALK_REENTRIES: u64 = 1 << 22;

/// §F.3.3: "The linearization parameter dictionary shall be entirely contained within the first
/// 1024 bytes of the PDF file."
const PARAMETERS_WITHIN: u64 = 1024;

/// How many references in a row [`reached`] follows to one value: the document reader's own bound,
/// so a chain it reads as null is null here.
const MAX_REFERENCES: usize = crate::document::MAX_REFERENCE_DEPTH;

/// §7.7.3.4's inheritable page attributes, which §F.3.10 requires "pushed down and replicated in
/// each of the leaf page objects".
const INHERITABLE: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

/// Table F.3 item 13's denominator.
///
/// Item 5's numerator states where in a page's content stream a shared object is first
/// referenced, and this writer does not read content streams — that is the whole of what "emits
/// structure and never content" means. So the fraction is stated at the one precision a writer
/// that has not read the stream can state truthfully: a denominator of 1, a numerator of 0 for an
/// object the page reaches through its `/Resources` or `/Contents` (it is referenced from the
/// content stream, somewhere in its only portion), and a numerator of `d + 1` for one it reaches
/// only through annotations and other entries — "\[a] value of d + 1 or greater shall indicate that
/// the shared object is needed after those objects". ADR 1293.
const DENOMINATOR: u64 = 1;

/// How one page is to be linearised: which objects are its pages, and which of them opens first.
///
/// The assembly's own numbering, because a page is an object the caller copied or placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Every page object, in §7.7.3.2's page order.
    pub pages: Vec<ObjectId>,
    /// Which of them is §F.3.7's first page, counted from 0.
    ///
    /// Page 0 unless the catalog's `/OpenAction` names another, which §F.3.7 makes the first page
    /// and places in part 6 in page 0's stead. Deciding which page an `/OpenAction` names is a
    /// reading of §12.3.2 and §12.6.4.2, which is the caller's; this module places whatever page
    /// it is given.
    pub first_page: usize,
}

/// Why an assembly could not be written as a linearised file.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LinearizeError {
    /// The plan names no page.
    ///
    /// Table F.1's `/O` is "(Required) The object number of the first page's page object", so a
    /// file with no page has no parameter dictionary to write.
    #[error("Annex F: a linearised file has a first page, and this plan names no page")]
    NoPages,
    /// The first page is not one of the plan's pages.
    #[error("Annex F: the first page is page {first}, and the plan names {count}")]
    FirstPageOutOfRange {
        /// The index asked for.
        first: usize,
        /// How many pages there are.
        count: usize,
    },
    /// A page the plan names is not a dictionary the assembly holds.
    #[error("Annex F: object {} is named as a page and is not a dictionary", .id.number)]
    NotAPage {
        /// The number named.
        id: ObjectId,
    },
    /// A page the plan names twice.
    ///
    /// §F.3.8's page sections are "ordered by page number" and each page object "shall be the
    /// first object in each section"; one object cannot begin two sections.
    #[error("Annex F: object {} is named as two pages, and a page object begins one section", .id.number)]
    PageTwice {
        /// The number named twice.
        id: ObjectId,
    },
    /// More objects, with the parameter dictionary and the hint stream, than `u32` numbers.
    #[error("Annex F: this assembly holds more objects than an object number can count")]
    TooManyObjects,
    /// §F.3.7's page walks entered more objects already entered by an earlier page's walk than
    /// this writer allows (ADR 6262).
    ///
    /// A refusal of the whole output rather than a shorter one: Table F.4's per-page entries
    /// list every shared object a page references, and a hint table that listed only some would
    /// misplace the pages it left out.
    #[error(
        "Annex F: the pages share their objects {reentries} times over, past this writer's \
         {limit}"
    )]
    PageWalksPastAllowance {
        /// The re-entries counted when the walks were refused.
        reentries: u64,
        /// The figure.
        limit: u64,
    },
    /// The layout did not reach a fixed point, which would be a defect in this module.
    #[error("Annex F: the linearised layout did not settle in {MAX_LAYOUT_PASSES} passes")]
    Unsettled,
    /// The parameter dictionary would not fit where §F.3.3 requires it.
    #[error("F.3.3: the linearization parameter dictionary would end at byte {end}, past 1024")]
    ParametersTooLate {
        /// Where it would end.
        end: u64,
    },
    /// A hint table's four-byte item would have to state more than four bytes hold.
    ///
    /// Annex F's tables give a location and a least length 32 bits each and no way to state a wider
    /// one, so a file with one of them past 4 GiB has no
    /// linearised form. A reader jumps to what a hint states, so one cut to its low bytes would
    /// send it into the middle of another object (ADR 10530).
    #[error(
        "Annex F: a hint table states {value} in 32 bits, which do not hold it, so a file this \
         long has no linearised form"
    )]
    PastAHint {
        /// What the item would state.
        value: u64,
    },
    /// The serializer's own refusals: no catalog, an unplaced slot, an offset too large.
    #[error(transparent)]
    Serialize(#[from] SerializeError),
    /// An object of the assembly holds an infinity or a NaN, which §7.3.3 has no syntax for
    /// ([`crate::write::object`], ADR 6925).
    #[error(transparent)]
    NonFinite(#[from] NonFinite),
}

/// What [`serialize_linearized`] wrote, beyond [`Written`]'s tallies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linearized {
    /// The serializer's tallies, over the linearised file.
    pub written: Written,
    /// The keys of Table F.2 the primary hint stream's dictionary states, in the order written.
    pub hint_tables: Vec<&'static str>,
    /// How many objects are in §F.3.9's shared objects section (part 8).
    pub shared_objects: usize,
}

/// Where a linearised file stands, as a reader finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The first object in the file is not a linearization parameter dictionary.
    Ordinary,
    /// It is one, and its `/L` is the file's length.
    Linearized(Parameters),
    /// It is one, and its `/L` is not the file's length.
    ///
    /// Table F.1: "A mismatch indicates that the file is not linearized and shall be treated as
    /// ordinary PDF file, ignoring linearization information." §F.1 names the ordinary way this
    /// happens — "Incremental update shall still be permitted, but the resulting PDF is no longer
    /// linearized and subsequently shall be treated as ordinary PDF".
    NoLongerLinearized {
        /// What the dictionary states.
        parameters: Parameters,
        /// How long the file actually is.
        length: u64,
    },
}

/// Table F.1's entries, as a file states them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parameters {
    /// `/L`: the length the file had when it was linearised.
    pub length: u64,
    /// `/H`'s first pair: the primary hint stream's offset and length.
    pub primary_hints: (u64, u64),
    /// `/H`'s second pair, where there is an overflow hint stream.
    pub overflow_hints: Option<(u64, u64)>,
    /// `/O`: the first page's page object number.
    pub first_page_object: u32,
    /// `/E`: the offset of the end of the first page.
    pub end_of_first_page: u64,
    /// `/N`: the number of pages.
    pub pages: u64,
    /// `/T`: the main cross-reference table's first entry, less one byte.
    pub main_cross_reference: u64,
    /// `/P`: the first page's number, 0 by default.
    pub first_page: u64,
}

/// Whether a document is linearised, per §F.3.3 and Table F.1.
///
/// The parameter dictionary is "the first object in the body of the PDF file", "entirely
/// contained within the first 1024 bytes", so the object the cross-reference chain places lowest
/// in the file is asked, and only where it begins inside those bytes. A dictionary without every
/// required entry of Table F.1 is not one.
#[must_use]
pub fn state(document: &Document) -> State {
    let Some(object) = first_object(document) else {
        return State::Ordinary;
    };
    let Some(parameters) = object.as_dict().and_then(parameters_of) else {
        return State::Ordinary;
    };
    let length = file_length(document);
    if parameters.length == length {
        State::Linearized(parameters)
    } else {
        State::NoLongerLinearized { parameters, length }
    }
}

/// The number of pages Table F.1's `/N` states, where the file is still linearised.
///
/// The dictionary is found as [`state`] finds it, and its `/L` is asked §F.3.3's Table F.1
/// question:
///
/// > It shall be exactly equal to the actual length of the PDF file. A mismatch indicates that
/// > the file is not linearized and shall be treated as ordinary PDF file, ignoring
/// > linearization information.
///
/// So a file updated incrementally after it was linearised — §F.1's "the resulting PDF is no
/// longer linearized", which is how a file whose pages were deleted comes to state a stale `/N`
/// — states no count. Unlike [`state`], the rest of Table F.1 is not required: a count is read
/// only to be compared with the pages a reader reached, and a dictionary that states its
/// length correctly and its pages states them whether or not its hint stream is described (ADR
/// 3745). Every reader of `/N` in this tree reads it here.
#[must_use]
pub fn stated_page_count(document: &Document) -> Option<u64> {
    let object = first_object(document)?;
    let dict = object.as_dict()?;
    dict.get("Linearized")?.as_number()?;
    let integer = |key: &str| {
        dict.get(key)
            .and_then(Object::as_integer)
            .and_then(|value| u64::try_from(value).ok())
    };
    if integer("L")? != file_length(document) {
        return None;
    }
    integer("N")
}

/// The object the cross-reference chain places lowest in the file, where it begins inside
/// §F.3.3's first 1024 bytes: the only object that can be a linearization parameter dictionary.
fn first_object(document: &Document) -> Option<Object> {
    let xref = document.xref();
    let (at, number) = xref
        .object_numbers()
        .filter_map(|number| match xref.location(number) {
            Some(Location::Offset(at)) => Some((at, number)),
            _ => None,
        })
        .min()?;
    if u64::try_from(at).unwrap_or(u64::MAX) >= PARAMETERS_WITHIN {
        return None;
    }
    Some(document.get(document.defined_id(number)))
}

/// The file's length, as Table F.1's `/L` is compared with it.
fn file_length(document: &Document) -> u64 {
    u64::try_from(document.bytes().len()).unwrap_or(u64::MAX)
}

/// Table F.1's entries out of a dictionary, or `None` where it is not a parameter dictionary.
fn parameters_of(dict: &Dictionary) -> Option<Parameters> {
    dict.get("Linearized")?.as_number()?;
    let integer = |key: &str| {
        dict.get(key)
            .and_then(Object::as_integer)
            .and_then(|value| u64::try_from(value).ok())
    };
    let hints: Vec<u64> = dict
        .get("H")?
        .as_array()?
        .iter()
        .map(|item| {
            item.as_integer()
                .and_then(|value| u64::try_from(value).ok())
        })
        .collect::<Option<Vec<u64>>>()?;
    let (primary_hints, overflow_hints) = match hints.as_slice() {
        [offset, length] => ((*offset, *length), None),
        [offset, length, second, second_length] => {
            ((*offset, *length), Some((*second, *second_length)))
        }
        _ => return None,
    };
    Some(Parameters {
        length: integer("L")?,
        primary_hints,
        overflow_hints,
        first_page_object: u32::try_from(integer("O")?).ok()?,
        end_of_first_page: integer("E")?,
        pages: integer("N")?,
        main_cross_reference: integer("T")?,
        first_page: integer("P").unwrap_or(0),
    })
}

/// How a reference reached an object, where that decides §F.3.7's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// An ordinary entry.
    Plain,
    /// A font descriptor's `/FontFile` or `/FontFile2`, where the descriptor's Nonsymbolic flag
    /// is set: §F.3.7 (g)'s substitutable font program, which a reader may draw without.
    FontFile,
    /// An annotation's `/AP`: §F.3.7 (a)'s "\[i]nformation required to draw the annotation may be
    /// deferred until later since annotations are always drawn on top of (hence after) the
    /// contents."
    Appearance,
}

/// One reference from one object to another, both as indices into the assembly.
#[derive(Debug, Clone, Copy)]
struct Edge {
    /// The object referred to.
    to: usize,
    /// How.
    via: Via,
}

/// Where a page's walk had got to when it reached an object: §F.3.7's lettered order, which is
/// also what Table F.4 item 5's numerator is derived from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    /// The page object itself.
    Page,
    /// (a) "The Annots array and all annotation dictionaries".
    Annots,
    /// (b) "The B (beads) array and all bead dictionaries".
    Beads,
    /// (c) and (d): "The Resources dictionary" and then the resource objects.
    Resources,
    /// (e) "The page contents ( Contents )".
    Contents,
    /// Every other entry of the page dictionary.
    Other,
    /// What (a) defers: the annotations' appearances.
    Appearance,
    /// (f): the image `XObject`s, "in the order that they are first referenced".
    Images,
    /// (g): the `/FontFile` streams.
    FontFiles,
}

impl Stage {
    /// Table F.4 item 5's numerator for a shared object first reached at this stage, under
    /// [`DENOMINATOR`].
    fn numerator(self) -> u64 {
        match self {
            Self::Resources | Self::Contents | Self::Images | Self::FontFiles | Self::Page => 0,
            Self::Annots | Self::Beads | Self::Other | Self::Appearance => {
                DENOMINATOR.saturating_add(1)
            }
        }
    }
}

/// The assembly's objects, resolved once, and the references between them.
#[derive(Debug)]
struct Graph {
    /// Every object, with references in the assembly's numbering; index `i` is object `i + 1`.
    objects: Vec<Object>,
    /// Each object's references, in `Dictionary`'s key order, which is sorted.
    edges: Vec<Vec<Edge>>,
    /// Whether an object is an image `XObject`.
    image: Vec<bool>,
    /// Whether an object is an embedded file stream (§7.11.4), §F.3.10's own category.
    embedded: Vec<bool>,
    /// Whether an object is a §14.12 `DPart` node, which §F.3.7 excludes from a page's objects.
    dpart: Vec<bool>,
}

impl Graph {
    /// The object at an index, as a dictionary where it is one or a stream.
    fn dict(&self, index: usize) -> Option<&Dictionary> {
        self.objects.get(index).and_then(Object::as_dict)
    }

    /// The index a reference names, where the assembly holds it.
    fn index_of(&self, value: &Object) -> Option<usize> {
        let id = value.as_reference()?;
        let index = usize::try_from(id.number).ok()?.checked_sub(1)?;
        (index < self.objects.len()).then_some(index)
    }

    /// The references inside one value, as edges.
    fn refs(&self, value: Option<&Object>) -> Vec<Edge> {
        let mut out = Vec::new();
        let mut ignored = Vec::new();
        if let Some(value) = value {
            collect(
                value,
                Via::Plain,
                self.objects.len(),
                0,
                &mut out,
                &mut ignored,
            );
        }
        out
    }

    /// The indices one value refers to, directly.
    fn targets(&self, value: Option<&Object>) -> Vec<usize> {
        self.refs(value).into_iter().map(|edge| edge.to).collect()
    }

    /// One entry of the object at an index.
    fn entry(&self, index: usize, key: &str) -> Option<&Object> {
        self.dict(index).and_then(|dict| dict.get(key))
    }

    /// An entry's value, through one reference where it is indirect.
    fn entry_resolved(&self, index: usize, key: &str) -> Option<&Object> {
        let value = self.entry(index, key)?;
        match self.index_of(value) {
            Some(target) => self.objects.get(target),
            None => Some(value),
        }
    }

    /// Whether an object is an embedded file stream or a `DPart` node, which §F.3.10 places in
    /// categories of their own, so that no other category's walk claims one.
    fn reserved_by_default(&self, index: usize) -> bool {
        self.embedded.get(index).copied().unwrap_or(true)
            || self.dpart.get(index).copied().unwrap_or(true)
    }
}

/// Every reference inside `value`, with how each was reached, and the `/EF` and `/RF` entries of
/// the file specifications inside it, as written.
fn collect(
    value: &Object,
    via: Via,
    count: usize,
    depth: usize,
    out: &mut Vec<Edge>,
    embedded: &mut Vec<FileEntry>,
) {
    if depth >= MAX_VALUE_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Reference(id) => {
            if let Some(index) = usize::try_from(id.number)
                .ok()
                .and_then(|number| number.checked_sub(1))
                .filter(|index| *index < count)
            {
                out.push(Edge { to: index, via });
            }
        }
        Object::Array(items) => {
            for item in items.iter() {
                collect(item, via, count, deeper, out, embedded);
            }
        }
        Object::Dictionary(dict) => collect_dict(dict, via, count, deeper, false, out, embedded),
        Object::Stream(stream) => {
            collect_dict(&stream.dict, via, count, deeper, true, out, embedded);
        }
        _ => {}
    }
}

/// [`collect`] over a dictionary's values.
///
/// A stream's `/Length` is not followed, for the reason [`crate::serialize()`] writes it: the
/// writer re-derives it as a direct integer from the bytes, so the output refers to nothing
/// through it.
fn collect_dict(
    dict: &Dictionary,
    via: Via,
    count: usize,
    depth: usize,
    stream: bool,
    out: &mut Vec<Edge>,
    embedded: &mut Vec<FileEntry>,
) {
    // Table 123's Nonsymbolic flag is bit 6, which §F.3.7 (g) names as what makes a font
    // substitutable.
    let nonsymbolic = dict
        .get("Flags")
        .and_then(Object::as_integer)
        .is_some_and(|flags| flags & 32 != 0);
    for (key, item) in dict.iter() {
        let key = key.as_bytes();
        if stream && key == b"Length" {
            continue;
        }
        match key {
            b"EF" => embedded.push(FileEntry::Embedded(item.clone())),
            b"RF" => embedded.push(FileEntry::Related(item.clone())),
            _ => {}
        }
        let item_via = match (via, key) {
            (Via::Plain, b"FontFile" | b"FontFile2") if nonsymbolic => Via::FontFile,
            (Via::Plain, b"AP") => Via::Appearance,
            _ => via,
        };
        collect(item, item_via, count, depth, out, embedded);
    }
}

/// A walk's visited set, reusable across walks without clearing.
///
/// A stamp per object rather than a set per walk, because a page walk runs once per page and a
/// cleared `Vec<bool>` per page would make linearising an `n`-page document of `m` objects cost
/// `n * m` before a single object was visited.
#[derive(Debug)]
struct Seen {
    /// The walk that last marked each object.
    stamp: Vec<u32>,
    /// The current walk.
    current: u32,
}

impl Seen {
    /// A set over `count` objects.
    fn new(count: usize) -> Self {
        Self {
            stamp: vec![0; count],
            current: 0,
        }
    }

    /// Starts a new walk, forgetting every mark.
    fn next(&mut self) {
        self.current = self.current.wrapping_add(1);
        if self.current == 0 {
            self.stamp.iter_mut().for_each(|stamp| *stamp = 0);
            self.current = 1;
        }
    }

    /// Marks an object, answering whether it was already marked.
    fn mark(&mut self, index: usize) -> bool {
        match self.stamp.get_mut(index) {
            Some(stamp) if *stamp == self.current => true,
            Some(stamp) => {
                *stamp = self.current;
                false
            }
            None => true,
        }
    }

    /// Whether an object is marked.
    fn has(&self, index: usize) -> bool {
        self.stamp
            .get(index)
            .is_none_or(|stamp| *stamp == self.current)
    }
}

/// §F.3.10's categories that have a hint table, in the order they are placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    /// "The outline hierarchy" — Table F.2's `/O`.
    Outline,
    /// "Thread information dictionaries" — `/A`.
    Threads,
    /// "Named destinations" — `/E`.
    Destinations,
    /// "The document information dictionary" — `/I`.
    Information,
    /// "The interactive form field hierarchy" — `/V`.
    Form,
    /// "(PDF 1.3) The logical structure hierarchy" — `/C`.
    Structure,
    /// "(PDF 1.5) The renditions name tree hierarchy" — `/R`.
    Renditions,
    /// §12.4.2's page labels — `/L`.
    Labels,
}

impl Category {
    /// Table F.2's key.
    fn key(self) -> &'static str {
        match self {
            Self::Outline => "O",
            Self::Threads => "A",
            Self::Destinations => "E",
            Self::Information => "I",
            Self::Form => "V",
            Self::Structure => "C",
            Self::Renditions => "R",
            Self::Labels => "L",
        }
    }

    /// Whether §F.4.6 makes this an extended generic table.
    fn extended(self) -> bool {
        matches!(self, Self::Form | Self::Structure | Self::Renditions)
    }
}

/// A run of consecutive items in the file's order: where it starts and how many.
#[derive(Debug, Clone, Copy, Default)]
struct Span {
    /// Its first item's position in [`Layout::rendered`].
    start: usize,
    /// How many items.
    count: usize,
}

impl Span {
    /// The position after its last object.
    fn end(self) -> usize {
        self.start.saturating_add(self.count)
    }
}

/// A category's group, for its generic or extended generic table.
#[derive(Debug, Clone)]
struct Group {
    /// Which table.
    category: Category,
    /// Its objects.
    span: Span,
    /// Its shared object identifiers, for an extended table.
    shared: Vec<u64>,
}

/// One page's entry in the page offset hint table.
#[derive(Debug, Clone, Default)]
struct PageEntry {
    /// Its section.
    span: Span,
    /// Its content streams' positions in the file's order, where they are in its section.
    contents: Option<(usize, usize)>,
    /// Its shared object references: identifier and numerator.
    shared: Vec<(u64, u64)>,
}

/// Everything about the file that does not depend on where the variable parts end.
#[derive(Debug)]
struct Layout {
    /// Each position's rendered item, in file order: parts 4, 6, 7, 8 and 9.
    rendered: Vec<Rendered>,
    /// Each position's final object number.
    numbers: Vec<u32>,
    /// How many items are in parts 4 and 6, the first group.
    first_group: usize,
    /// The last number of the second group — `k` in §F.3.1's numbering: its items, a main
    /// cross-reference stream, and its compressed objects.
    second_group: u32,
    /// How many of the second group's numbers are items, which run from 1.
    second_uncompressed: u32,
    /// §7.5.4's tables or §7.5.8's streams, in both sections.
    form: Form,
    /// The first group's compressed objects in number order: each one's carrier and index.
    first_compressed: Vec<(u32, u16)>,
    /// The second group's, likewise.
    second_compressed: Vec<(u32, u16)>,
    /// The hint stream's number, the file's last.
    hint_number: u32,
    /// The encryption dictionary's number, where the file is encrypted.
    encrypt: Option<u32>,
    /// The hint stream's initialisation vector, drawn once so that every pass encrypts alike.
    hint_iv: Option<[u8; crate::crypt::AES_BLOCK]>,
    /// Part 6.
    first_page: Span,
    /// Part 6's leading run of objects no other page uses, the shared object table's entry 0.
    first_private: Span,
    /// The page offset table's entries, in the file's order of pages.
    pages: Vec<PageEntry>,
    /// Part 6's objects that another page also uses, each its own shared object group.
    first_shared: Span,
    /// Part 8.
    shared: Span,
    /// The categories' groups.
    groups: Vec<Group>,
    /// The thumbnail table, where there are thumbnails.
    thumbnails: Option<Thumbnails>,
    /// The embedded file stream groups.
    embedded: Vec<(usize, Span)>,
    /// The final number of the catalog.
    root: u32,
    /// The final number of the information dictionary.
    info: Option<u32>,
    /// Table F.1's `/O`.
    first_page_object: u32,
    /// Table F.1's `/N`.
    page_count: usize,
    /// Table F.1's `/P`.
    first_page_number: usize,
    /// §14.4's changing identifier: a digest of every object as written.
    identifier: [u8; 16],
    /// §14.4's permanent identifier, where the caller named one
    /// ([`Assembly::set_permanent_identifier`]).
    permanent: Option<Vec<u8>>,
    /// Table F.3 item 11 and Table F.10 item 6: the width of every shared object identifier.
    identifier_bits: u32,
}

/// §F.4.4's table: which pages have a thumbnail, and where each one's objects are.
#[derive(Debug, Clone)]
struct Thumbnails {
    /// For each page with a thumbnail, in page number order: the page and its objects.
    images: Vec<(usize, Span)>,
    /// The thumbnail shared objects section.
    shared: Span,
}

/// One object as it will be written, less nothing: head, carried data, tail.
#[derive(Debug, Clone)]
struct Rendered {
    /// `n 0 obj`, the value, and for a stream everything up to its data.
    head: Vec<u8>,
    /// A stream's data, carried as the assembly holds it.
    data: Option<crate::SharedBytes>,
    /// What follows the data.
    tail: &'static [u8],
}

impl Rendered {
    /// Its length in the file, which is Table F.4 item 2's unit: an object "including object
    /// overhead".
    fn len(&self) -> u64 {
        let data = self.data.as_ref().map_or(0, |data| data.len());
        u64::try_from(
            self.head
                .len()
                .saturating_add(data)
                .saturating_add(self.tail.len()),
        )
        .unwrap_or(u64::MAX)
    }
}

/// Writes a finished assembly as an Annex F linearised file.
///
/// The parts are in the order this module's documentation tables and the first page is
/// `plan.first_page`. `options` is the serializer's: where [`Options::object_streams`] generates
/// them, every object §7.5.7 and §F.3.1 permit is packed into an object stream of the part it
/// belongs to and both sections are §7.5.8 cross-reference streams, which Table 18 requires for
/// a compressed object; otherwise [`Options::form`] decides the sections' form, as it does for
/// [`crate::serialize::serialize`].
///
/// # Errors
///
/// [`LinearizeError`]: a plan with no page, a first page out of range, a page that is not a
/// dictionary or is named twice, and every refusal [`crate::serialize::serialize`] makes.
pub fn serialize_linearized<W: Write>(
    assembly: &Assembly<'_>,
    version: Version,
    options: Options,
    plan: &Plan,
    out: &mut W,
) -> Result<Linearized, LinearizeError> {
    write_linearized(assembly, version, options, plan, None, out)
}

/// [`serialize_linearized`], with §7.6.4's standard security handler over the output.
///
/// The handler is [`crate::serialize::serialize_encrypted`]'s, `/V` 5 and `/R` 6, and §F.3.5
/// places its dictionary: part 4 holds "\[t]he Encrypt entry in the first-page trailer dictionary.
/// All values in the encryption dictionary shall also be located here" — every value of this
/// writer's dictionary is direct, so the one object is all of it.
///
/// **Encryption does not disturb the fixed point.** Every object is encrypted once, under its
/// final number, before the layout is computed, and revision 6's Algorithm 2.A takes nothing
/// from `/ID` — §7.6.4.3.2's step (e) is revision 4's and earlier — so the identifier can be the
/// digest of the ciphertext without a circle. The one stream rendered on every pass, the hint
/// stream, is encrypted with one initialisation vector drawn before the first, and AES's length
/// is a function of the plaintext's, so its length grows with its plaintext and settles with it.
///
/// # Errors
///
/// [`serialize_linearized`]'s, plus the handler's own: [`SerializeError::Protection`],
/// [`SerializeError::Entropy`] and [`SerializeError::Cipher`].
pub fn serialize_linearized_encrypted<W: Write>(
    assembly: &Assembly<'_>,
    version: Version,
    options: Options,
    plan: &Plan,
    protection: &Protection<'_>,
    entropy: &mut dyn Entropy,
    out: &mut W,
) -> Result<Linearized, LinearizeError> {
    let mut protected = Protected::new(protection, entropy)?;
    write_linearized(assembly, version, options, plan, Some(&mut protected), out)
}

/// The body of both entry points, which differ in one argument.
fn write_linearized<W: Write>(
    assembly: &Assembly<'_>,
    version: Version,
    options: Options,
    plan: &Plan,
    mut protected: Option<&mut Protected<'_>>,
    out: &mut W,
) -> Result<Linearized, LinearizeError> {
    let root = catalog_of(assembly)?;
    let mut tally = Written::default();
    let mut objects = Vec::with_capacity(assembly.slots.len());
    for index in 0..assembly.slots.len() {
        let object = assembly.written(index, options.streams, &mut tally)?;
        objects.push(object);
    }
    let pages = pages_of(plan, &objects)?;
    let root = usize::try_from(root.number)
        .ok()
        .and_then(|number| number.checked_sub(1))
        .filter(|index| *index < objects.len())
        .ok_or(SerializeError::RootNotADictionary { id: root })?;
    let info = assembly.info.and_then(|id| {
        usize::try_from(id.number)
            .ok()
            .and_then(|number| number.checked_sub(1))
            .filter(|index| *index < objects.len())
    });
    let trailer_roots: Vec<usize> = std::iter::once(root).chain(info).collect();
    let reachable_before = reachable(&objects, &trailer_roots);
    push_down(&mut objects, &pages);
    thread_beads(&mut objects, root, &pages);
    let reachable_after = reachable(&objects, &trailer_roots);
    // What only a node's attribute reached is no longer reachable once §F.3.10 has pushed it down,
    // and it is not written — the same reachability `optimize` prunes by, so that linearising the
    // output again finds nothing more to remove. An object nothing reached before either is kept:
    // that is a caller who asked for no pruning.
    let dropped: Vec<bool> = reachable_before
        .iter()
        .zip(&reachable_after)
        .map(|(before, after)| *before && !*after)
        .collect();

    // Table 18 decides the form where object streams are generated, as it does for the
    // serializer: a compressed object is named by a type 2 entry, which only a stream has.
    let form = if options.object_streams.ceilings().is_some() {
        Form::Stream
    } else {
        options.form
    };
    let version = header_version(version, form, protected.is_some()).max(LINEARIZATION_FLOOR);
    let graph = graph_of(objects);
    let placement = place(
        &graph,
        root,
        info,
        &pages,
        plan.first_page,
        &dropped,
        PAGE_WALK_REENTRIES,
    )?;
    let layout = lay_out(
        assembly,
        &graph,
        &placement,
        root,
        info,
        options,
        form,
        protected.as_deref_mut(),
        &mut tally,
    )?;
    write_out(&layout, version, protected.as_deref(), &mut tally, out)
}

/// The plan's pages as indices, checked.
fn pages_of(plan: &Plan, objects: &[Object]) -> Result<Vec<usize>, LinearizeError> {
    if plan.pages.is_empty() {
        return Err(LinearizeError::NoPages);
    }
    if plan.first_page >= plan.pages.len() {
        return Err(LinearizeError::FirstPageOutOfRange {
            first: plan.first_page,
            count: plan.pages.len(),
        });
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(plan.pages.len());
    for id in &plan.pages {
        let index = usize::try_from(id.number)
            .ok()
            .and_then(|number| number.checked_sub(1))
            .filter(|index| matches!(objects.get(*index), Some(Object::Dictionary(_))))
            .ok_or(LinearizeError::NotAPage { id: *id })?;
        if !seen.insert(index) {
            return Err(LinearizeError::PageTwice { id: *id });
        }
        out.push(index);
    }
    Ok(out)
}

/// The push-down: every page states §7.7.3.4's inheritable attributes itself, which §F.3.7 asks
/// of the first page and §F.3.10 of every page. §F.3.7:
///
/// > This page object shall explicitly specify all required attributes, such as Resources and
/// > MediaBox ; the attributes may not be inherited from ancestor page tree nodes.
///
/// Each of the four is copied from the nearest ancestor that states it, which is §7.7.3.4's own
/// rule for what the page already meant; the value is copied as the ancestor states it, so a
/// reference stays a reference to the same object. A page whose chain states one of them nowhere
/// is left without it rather than given a value the producer never wrote. What counts as stated is
/// [`supplies_attribute`]'s answer, on the page and on each ancestor: a page's null `/Rotate`
/// would otherwise keep the ancestor's off the page and then lose it from the ancestor.
///
/// **Then every ancestor loses the four**, which is the reading of "pushed down" rather than
/// "copied down": §F.3.10 says the attributes "shall be pushed down and replicated in each of the
/// leaf page objects", and once every leaf states each attribute it inherited, a node's copy
/// decides nothing for any page. Removing it is what makes the tree say so. qpdf's checker reads
/// the sentence the same way, and refuses to check a file whose nodes still state them (ADR 1293).
fn push_down(objects: &mut [Object], pages: &[usize]) {
    // A set, because the climb asks it once for every ancestor of every page: over a list that
    // was the page count squared on a file of many pages (review 2490, N13; ADR 5807).
    let is_page: BTreeSet<usize> = pages.iter().copied().collect();
    let mut ancestors = BTreeSet::new();
    for page in pages {
        let mut parent = objects
            .get(*page)
            .and_then(Object::as_dict)
            .and_then(|dict| dict.get("Parent"))
            .and_then(Object::as_reference);
        for _ in 0..MAX_ANCESTORS {
            let Some(index) = parent
                .and_then(|id| usize::try_from(id.number).ok())
                .and_then(|number| number.checked_sub(1))
                .filter(|index| !is_page.contains(index))
            else {
                break;
            };
            if !ancestors.insert(index) {
                break;
            }
            parent = objects
                .get(index)
                .and_then(Object::as_dict)
                .and_then(|dict| dict.get("Parent"))
                .and_then(Object::as_reference);
        }
    }
    for page in pages {
        let Some(Object::Dictionary(dict)) = objects.get(*page) else {
            continue;
        };
        let mut dict = dict.clone();
        let mut changed = false;
        for key in INHERITABLE {
            if supplies_attribute(objects, &dict, key) {
                continue;
            }
            let mut parent = dict.get("Parent").and_then(Object::as_reference);
            for _ in 0..MAX_ANCESTORS {
                let Some(node) = parent
                    .and_then(|id| usize::try_from(id.number).ok())
                    .and_then(|number| number.checked_sub(1))
                    .and_then(|index| objects.get(index))
                    .and_then(Object::as_dict)
                else {
                    break;
                };
                if supplies_attribute(objects, node, key)
                    && let Some(value) = node.get(key)
                {
                    dict.insert(Name::new(key.as_bytes()), value.clone());
                    changed = true;
                    break;
                }
                parent = node.get("Parent").and_then(Object::as_reference);
            }
        }
        if changed && let Some(slot) = objects.get_mut(*page) {
            *slot = Object::Dictionary(dict);
        }
    }
    for node in ancestors {
        if let Some(Object::Dictionary(dict)) = objects.get_mut(node) {
            for key in INHERITABLE {
                dict.remove(key);
            }
        }
    }
}

/// Whether `node` states a value a reader takes for the inheritable entry `key`, rather than
/// reading on to an ancestor's: a dictionary for `/Resources`, for `/Rotate` a number that
/// spells an integer (ADR 9716), and for the two boxes four finite numbers enclosing an area.
///
/// `pdf_model`'s page reader makes the same test, and an entry that fails it there is read as
/// absent (ADRs 7861 and 9693); the push-down has to agree with the reader or it moves the page.
fn supplies_attribute(objects: &[Object], node: &Dictionary, key: &str) -> bool {
    let Some(value) = node.get(key).and_then(|value| reached(objects, value)) else {
        return false;
    };
    match key {
        "Resources" => value.as_dict().is_some(),
        "Rotate" => value.as_integral().is_some(),
        _ => {
            let edge = |at: usize| {
                value
                    .as_array()
                    .and_then(|items| items.get(at))
                    .and_then(|item| reached(objects, item))
                    .and_then(Object::as_number)
                    .filter(|edge| edge.is_finite())
            };
            let (Some(left), Some(bottom), Some(right), Some(top)) =
                (edge(0), edge(1), edge(2), edge(3))
            else {
                return false;
            };
            // §7.9.5: a rectangle's two corners come in either order.
            (right - left).abs() > 0.0 && (top - bottom).abs() > 0.0
        }
    }
}

/// What `value` is once its references are followed through the slots, or `None` where one names
/// no slot.
fn reached<'a>(objects: &'a [Object], value: &'a Object) -> Option<&'a Object> {
    let mut at = value;
    for _ in 0..MAX_REFERENCES {
        let Object::Reference(id) = at else {
            return Some(at);
        };
        at = usize::try_from(id.number)
            .ok()
            .and_then(|number| number.checked_sub(1))
            .and_then(|index| objects.get(index))?;
    }
    None
}

/// §F.3.7 (b)'s two statements about beads, made true of the file where the producer left them
/// to be derived:
///
/// > If any beads exist for this page, the B array shall be present in the page dictionary.
/// > Additionally, each bead in the thread (not just the first bead) shall contain a T entry
/// > referring to the associated thread dictionary.
///
/// Neither is something a producer owes an ordinary file. Table 163 makes a bead's `/T`
/// "( Required for the first bead of a thread; optional for all others; shall be an indirect
/// reference )", and Table 31 makes a page's `/B` "( Optional; PDF 1.1; recommended if the page
/// contains article beads )" while §12.4.3 says the page "shall contain a B entry" — so a file
/// that carried its producer's dictionaries unchanged could satisfy §12.4.3 and Table 163 and
/// still not (b). Both are **derived from §12.4.3's own chain**, which is the definition of which
/// beads belong to which thread: "\[t]he thread dictionary's F entry shall refer to the first bead
/// in the thread; the beads shall be chained together sequentially in a doubly linked list
/// through their N (next) and V (previous) entries". Table 31's NOTE 2 says the same of `/B`:
/// "The information in this entry can be created or recreated from the information obtained from
/// the Threads key in the catalog dictionary." Structure, not content: no mark changes, and a
/// bead's `/R` on its page is the producer's.
///
/// What the producer stated is kept: a bead's `/T` already present, and a page's `/B` already
/// present, are carried as written. A synthesised `/B` lists the page's beads thread by thread
/// in the order of `/Threads`, and along each thread in its chain's order — §12.4.3 asks for
/// "drawing order" and Table 31 for "natural reading order", and neither is a quantity a writer
/// that reads no content stream can know, so the order is this writer's documented choice
/// (ADR 1309). A thread stated directly in the `/Threads` array has no reference a `/T` could
/// state, since Table 163 requires `/T` to "be an indirect reference", and is left alone.
fn thread_beads(objects: &mut [Object], root: usize, pages: &[usize]) {
    let index_of = |value: Option<&Object>| {
        value
            .and_then(Object::as_reference)
            .and_then(|id| usize::try_from(id.number).ok())
            .and_then(|number| number.checked_sub(1))
    };
    let threads: Vec<usize> = {
        let catalog = objects.get(root).and_then(Object::as_dict);
        let value = catalog.and_then(|catalog| catalog.get("Threads"));
        let array = match index_of(value) {
            Some(index) => objects.get(index),
            None => value,
        };
        array
            .and_then(Object::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|thread| index_of(Some(thread)))
            .filter(|index| matches!(objects.get(*index), Some(Object::Dictionary(_))))
            .collect()
    };
    // A set and a map, each asked once a bead, where a list of pages and a list of each page's
    // beads made the beads times the pages (review 2490, N13; ADR 5807).
    let is_page: BTreeSet<usize> = pages.iter().copied().collect();
    let mut on_page: BTreeMap<usize, Vec<Object>> = BTreeMap::new();
    let mut visited = BTreeSet::new();
    for thread in threads {
        let thread_id = ObjectId::new(
            u32::try_from(thread.saturating_add(1)).unwrap_or(u32::MAX),
            0,
        );
        let first = index_of(
            objects
                .get(thread)
                .and_then(Object::as_dict)
                .and_then(|t| t.get("F")),
        );
        let mut bead = first;
        // A chain is at most every object once; a bead met a second time closes the walk, which
        // is what §12.4.3's "[i]n the last bead, this entry shall refer to the first bead" makes
        // of a well-formed thread and a bound makes of a malformed one.
        while let Some(index) = bead {
            if !visited.insert(index) {
                break;
            }
            let Some(Object::Dictionary(dict)) = objects.get_mut(index) else {
                break;
            };
            if dict.get("T").is_none() {
                dict.insert(Name::new(&b"T"[..]), Object::Reference(thread_id));
            }
            let next = index_of(dict.get("N"));
            let page = index_of(dict.get("P"));
            let reference = Object::Reference(ObjectId::new(
                u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX),
                0,
            ));
            if let Some(page) = page.filter(|page| is_page.contains(page)) {
                on_page.entry(page).or_default().push(reference);
            }
            if next == first {
                break;
            }
            bead = next;
        }
    }
    for (page, beads) in on_page {
        if let Some(Object::Dictionary(dict)) = objects.get_mut(page)
            && dict.get("B").is_none()
        {
            dict.insert(Name::new(&b"B"[..]), Object::Array(beads.into()));
        }
    }
}

/// Which objects a walk from `roots` reaches, as a flag per object.
fn reachable(objects: &[Object], roots: &[usize]) -> Vec<bool> {
    let count = objects.len();
    let mut reached = vec![false; count];
    let mut stack: Vec<usize> = roots.to_vec();
    while let Some(index) = stack.pop() {
        match reached.get_mut(index) {
            Some(flag) if !*flag => *flag = true,
            _ => continue,
        }
        let Some(object) = objects.get(index) else {
            continue;
        };
        let mut edges = Vec::new();
        let mut ignored = Vec::new();
        collect(object, Via::Plain, count, 0, &mut edges, &mut ignored);
        stack.extend(edges.iter().map(|edge| edge.to));
    }
    reached
}

/// A file specification's `/EF` or `/RF` as written, which [`graph_of`] resolves against the
/// assembly.
///
/// Table 44 makes an embedded file stream's `/Type` "(Optional)", and a stream may state it
/// where no file specification names it, so §F.3.10's embedded file streams are the streams
/// Table 43's two entries name — the reader's own test (ADR 3234, ADR 3242).
#[derive(Debug)]
enum FileEntry {
    /// `/EF`: a dictionary whose every value is an embedded file stream.
    Embedded(Object),
    /// `/RF`: a dictionary whose every value is §7.11.4.2's related files array, each pair of
    /// which ends in an embedded file stream.
    Related(Object),
}

impl FileEntry {
    /// The indices of the streams this entry names.
    fn streams(&self, objects: &[Object]) -> Vec<usize> {
        let resolve = |value: &Object| -> Option<Object> {
            match value {
                Object::Reference(id) => usize::try_from(id.number)
                    .ok()
                    .and_then(|number| number.checked_sub(1))
                    .and_then(|index| objects.get(index))
                    .cloned(),
                other => Some(other.clone()),
            }
        };
        let index_of = |value: &Object| match value {
            Object::Reference(id) => usize::try_from(id.number)
                .ok()
                .and_then(|number| number.checked_sub(1)),
            _ => None,
        };
        let (Self::Embedded(entry) | Self::Related(entry)) = self;
        let Some(Object::Dictionary(table)) = resolve(entry) else {
            return Vec::new();
        };
        match self {
            Self::Embedded(_) => table
                .iter()
                .filter_map(|(_, file)| index_of(file))
                .collect(),
            Self::Related(_) => table
                .iter()
                .filter_map(|(_, files)| match resolve(files) {
                    Some(Object::Array(pairs)) => Some(pairs),
                    _ => None,
                })
                .flat_map(|pairs| pairs.iter().filter_map(index_of).collect::<Vec<_>>())
                .collect(),
        }
    }
}

/// The objects and every reference between them.
fn graph_of(objects: Vec<Object>) -> Graph {
    let count = objects.len();
    let mut edges = Vec::with_capacity(count);
    let mut embedded = vec![false; count];
    let mut image = vec![false; count];
    let mut dpart = vec![false; count];
    for (index, object) in objects.iter().enumerate() {
        let mut out = Vec::new();
        let mut files = Vec::new();
        collect(object, Via::Plain, count, 0, &mut out, &mut files);
        for file in files.iter().flat_map(|entry| entry.streams(&objects)) {
            if let Some(flag) = embedded.get_mut(file) {
                *flag = true;
            }
        }
        edges.push(out);
        if let Some(dict) = object.as_dict() {
            let named = |key: &str, value: &[u8]| {
                dict.get(key)
                    .and_then(Object::as_name)
                    .is_some_and(|name| name.as_bytes() == value)
            };
            if matches!(object, Object::Stream(_))
                && let Some(flag) = image.get_mut(index)
            {
                *flag = named("Subtype", b"Image");
            }
            if named("Type", b"DPart")
                && let Some(flag) = dpart.get_mut(index)
            {
                *flag = true;
            }
        }
    }
    // An embedded file stream is a stream: an `/EF` naming anything else names something §7.11.4
    // does not call one, and it keeps its ordinary place.
    for (index, flag) in embedded.iter_mut().enumerate() {
        if !matches!(objects.get(index), Some(Object::Stream(_))) {
            *flag = false;
        }
    }
    Graph {
        objects,
        edges,
        image,
        embedded,
        dpart,
    }
}

/// Part 9's thumbnails: each page with one and its own objects, then the thumbnail shared objects.
type ThumbnailRuns = (Vec<(usize, Vec<usize>)>, Vec<usize>);

/// Where every object goes, before anything is numbered.
#[derive(Debug, Default)]
struct Placement {
    /// Part 4, catalog first.
    part4: Vec<usize>,
    /// Part 6's leading run: the first page's own objects, then the outline where it belongs here.
    first_private: Vec<usize>,
    /// Part 6's trailing run: objects the first page shares with another page.
    first_shared: Vec<usize>,
    /// Part 7: each other page's own objects, in page order, as (plan index, objects).
    sections: Vec<(usize, Vec<usize>)>,
    /// Part 8.
    shared: Vec<usize>,
    /// Part 9, in order, each with the category whose hint table describes it where one does.
    nine: Vec<(Option<Category>, Vec<usize>)>,
    /// Part 9's thumbnails: each page's thumbnail objects, then the thumbnail shared objects.
    thumbnails: Option<ThumbnailRuns>,
    /// Part 9's embedded file stream groups.
    embedded: Vec<Vec<usize>>,
    /// Where part 9's thumbnail and embedded file runs sit among its categories.
    thumbnails_at: usize,
    /// The same, for the embedded file streams.
    embedded_at: usize,
    /// The outline, where §F.3.7 puts it in part 6: its objects, within `first_private`.
    outline_in_first_page: Option<Vec<usize>>,
    /// Each page's walk: every object it reaches and the stage that first reached it.
    closures: Vec<Vec<(usize, Stage)>>,
    /// Each page's content stream objects.
    contents: Vec<Vec<usize>>,
    /// The plan's pages, as indices.
    pages: Vec<usize>,
    /// Which plan index is the first page.
    first: usize,
    /// Extended groups' roots, whose references count as the group's.
    roots: Vec<(Category, Vec<usize>)>,
}

/// What §F.3.7's page walks stop at, and what part 9's page tree holds, fixed before either runs.
#[derive(Debug)]
struct Boundaries {
    /// The catalog.
    root: usize,
    /// Whether an object is one of the plan's pages.
    is_page: Vec<bool>,
    /// §7.7.3.2's page tree nodes, in the order a walk down `/Kids` meets them.
    nodes: Vec<usize>,
    /// Whether an object is one of `nodes`.
    is_node: Vec<bool>,
    /// Whether an object is one of part 4's.
    in_part4: Vec<bool>,
    /// The plan page a §12.4.3 bead names in `/P`, for each object that is a bead naming one.
    bead_page: Vec<Option<usize>>,
}

impl Boundaries {
    /// Whether a walk of `page` stops at `target`: the catalog, another page, a page tree node, a
    /// document part, an embedded file, part 4, or another page's bead.
    ///
    /// The bead is §F.3.10's, which places the beads with the page that holds them rather than with
    /// every page whose walk reaches them along a thread:
    ///
    /// > Note that the thread dictionaries themselves shall be located with the document catalog
    /// > dictionary and the bead dictionaries with the individual pages.
    ///
    /// and §F.3.7's item b) names which page that is: "\[t]he B (beads) array and all bead
    /// dictionaries, if any, for this page".
    ///
    /// A bead's `/N` and `/V` lead to the beads of other pages, so without this a page's walk
    /// reached every bead of its thread and filed the other pages' beads as shared (ADR 8710).
    fn stops(&self, graph: &Graph, page: usize, target: usize) -> bool {
        target != page
            && (target == self.root
                || self.is_page.get(target).copied().unwrap_or(true)
                || self.is_node.get(target).copied().unwrap_or(true)
                || graph.dpart.get(target).copied().unwrap_or(true)
                || graph.embedded.get(target).copied().unwrap_or(true)
                || self.in_part4.get(target).copied().unwrap_or(true)
                || self
                    .bead_page
                    .get(target)
                    .copied()
                    .flatten()
                    .is_some_and(|holder| holder != page))
    }
}

/// The plan page each bead names in `/P`, by object.
///
/// A bead is a dictionary whose `/Type` is `/Bead`, or — the entry being optional in §12.4.3's
/// Table 163 — one stating the four entries the table requires of every bead: `/N`, `/V`, `/P` and
/// `/R`.
fn bead_pages(graph: &Graph, is_page: &[bool]) -> Vec<Option<usize>> {
    (0..graph.objects.len())
        .map(|index| {
            let dict = graph.dict(index)?;
            let typed = dict
                .get("Type")
                .and_then(Object::as_name)
                .map(Name::as_bytes)
                == Some(b"Bead");
            let shaped = ["N", "V", "P", "R"]
                .iter()
                .all(|key| dict.get(key).is_some());
            if !(typed || shaped) {
                return None;
            }
            graph
                .refs(dict.get("P"))
                .first()
                .map(|edge| edge.to)
                .filter(|page| is_page.get(*page).copied().unwrap_or(false))
        })
        .collect()
}

/// What §F.3.7's page walks found, before any of it is claimed for parts 6 to 8.
#[derive(Debug)]
struct Walks {
    /// Each page's walk: every object it reaches and the stage that first reached it.
    closures: Vec<Vec<(usize, Stage)>>,
    /// Each page's content stream objects.
    contents: Vec<Vec<usize>>,
    /// Whether the first page's walk reaches an object.
    first_reach: Vec<bool>,
    /// `None`: reached by no other page; `Some(Some(p))`: by page `p` alone; `Some(None)`: by two
    /// or more.
    #[expect(
        clippy::option_option,
        reason = "no other page, one page and two or more are the three answers parts 6 to 8 \
                  ask of an object, and `flatten` reads them as part 6 asks"
    )]
    others: Vec<Option<Option<usize>>>,
}

/// Claims an object for a list, unless an earlier claim already took it.
fn claim(index: usize, claimed: &mut [bool], list: &mut Vec<usize>) {
    if let Some(flag) = claimed.get_mut(index)
        && !*flag
    {
        *flag = true;
        list.push(index);
    }
}

/// Assigns every object to its part, in §F.3's order.
///
/// F.3.5 to F.3.10 are one ordered sequence of claims, each depending on what the ones before it
/// took, so the order is this function's body and each step is a function of its own: part 4, the
/// page walks, parts 6 to 8, the outline where §F.3.7 puts it, and part 9.
fn place(
    graph: &Graph,
    root: usize,
    info: Option<usize>,
    pages: &[usize],
    first: usize,
    dropped: &[bool],
    reentries: u64,
) -> Result<Placement, LinearizeError> {
    let count = graph.objects.len();
    // An object the push-down orphaned is claimed by nothing and written nowhere.
    let mut claimed: Vec<bool> = (0..count)
        .map(|index| dropped.get(index).copied().unwrap_or(false))
        .collect();
    let mut placement = Placement {
        pages: pages.to_vec(),
        first,
        ..Placement::default()
    };
    let mut is_page = vec![false; count];
    for page in pages {
        if let Some(flag) = is_page.get_mut(*page) {
            *flag = true;
        }
    }
    let (nodes, is_node) = page_tree_nodes(graph, root, &is_page);
    let part4 = part_four(graph, root, &is_page, &is_node, &mut claimed);
    let mut in_part4 = vec![false; count];
    for index in &part4 {
        if let Some(flag) = in_part4.get_mut(*index) {
            *flag = true;
        }
    }
    let bead_page = bead_pages(graph, &is_page);
    let boundaries = Boundaries {
        root,
        is_page,
        nodes,
        is_node,
        in_part4,
        bead_page,
    };

    // §F.3.7's page walks.
    let mut seen = Seen::new(count);
    let walks = walk_pages(graph, &boundaries, pages, first, reentries, &mut seen)?;

    // Part 6: the first page's own objects, in its walk's order, then the ones another page uses.
    let first_closure = walks.closures.get(first).cloned().unwrap_or_default();
    let mut first_private = Vec::new();
    let mut first_shared = Vec::new();
    for (index, _) in &first_closure {
        if walks.others.get(*index).copied().flatten().is_none() {
            claim(*index, &mut claimed, &mut first_private);
        } else {
            claim(*index, &mut claimed, &mut first_shared);
        }
    }

    // §F.3.7: "The entire outline hierarchy, if the value of the PageMode entry in the catalog
    // dictionary is UseOutlines."
    let use_outlines = graph
        .entry_resolved(root, "PageMode")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"UseOutlines");
    let outline_present = graph
        .entry_resolved(root, "Outlines")
        .is_some_and(|value| value.as_dict().is_some());
    let reserved_default = |target: usize| graph.reserved_by_default(target);

    let (sections, shared) = parts_seven_and_eight(
        graph,
        &boundaries,
        pages,
        first,
        &walks,
        &mut claimed,
        &mut seen,
    );
    placement.sections = sections;
    placement.shared = shared;
    // Claimed only now, so that an object some page reaches stays that page's; it is still
    // written in part 6, where §F.3.7 puts it.
    if use_outlines && outline_present {
        let outline = outline_claim(graph, root, &mut claimed, &reserved_default, &mut seen);
        first_private.extend(outline.iter().copied());
        placement.outline_in_first_page = Some(outline);
    }
    placement.closures = walks.closures;
    placement.contents = walks.contents;
    placement.part4 = part4;
    placement.first_private = first_private;
    placement.first_shared = first_shared;

    placement.nine = part_nine(
        graph,
        &boundaries,
        info,
        outline_present && !use_outlines,
        &mut claimed,
        &mut seen,
        &mut placement,
    );
    Ok(placement)
}

/// §7.7.3.2's tree nodes, walked down `/Kids` from the catalog's `/Pages`: §F.3.7 excludes "page
/// tree nodes" from every page's objects, and §F.3.10 places "\[t]he page tree" in part 9.
///
/// Answers the nodes in the order the walk meets them, and a flag per object.
fn page_tree_nodes(graph: &Graph, root: usize, is_page: &[bool]) -> (Vec<usize>, Vec<bool>) {
    let count = graph.objects.len();
    let mut nodes: Vec<usize> = Vec::new();
    let mut is_node = vec![false; count];
    let mut stack: Vec<usize> = graph.targets(graph.entry(root, "Pages"));
    stack.reverse();
    while let Some(node) = stack.pop() {
        if is_page.get(node).copied().unwrap_or(true) || is_node.get(node).copied().unwrap_or(true)
        {
            continue;
        }
        if let Some(flag) = is_node.get_mut(node) {
            *flag = true;
        }
        nodes.push(node);
        let mut kids = graph.targets(graph.entry_resolved(node, "Kids"));
        kids.reverse();
        stack.extend(kids);
    }
    (nodes, is_node)
}

/// §F.3.5's part 4: the catalog, and "the values of the following entries if they are present and
/// are indirect objects".
fn part_four(
    graph: &Graph,
    root: usize,
    is_page: &[bool],
    is_node: &[bool],
    claimed: &mut [bool],
) -> Vec<usize> {
    let mut part4 = Vec::new();
    claim(root, claimed, &mut part4);
    // A value that is a page or a page tree node is placed by F.3.7 and F.3.10 instead: Table 29
    // makes `/OpenAction` "either an array defining a destination … or an action dictionary", so
    // one naming a page object directly is a malformed destination, and its page is still a page.
    let placed_by_the_tree = |index: usize| {
        is_page.get(index).copied().unwrap_or(true) || is_node.get(index).copied().unwrap_or(true)
    };
    for key in [
        "ViewerPreferences",
        "PageMode",
        "Threads",
        "OpenAction",
        "AcroForm",
    ] {
        if let Some(index) = graph
            .entry(root, key)
            .and_then(|value| graph.index_of(value))
            && !placed_by_the_tree(index)
        {
            claim(index, claimed, &mut part4);
        }
    }
    // "The Threads entry …, along with all thread dictionaries it refers to. This does not include
    // the threads' information dictionaries or the individual bead dictionaries".
    let threads = graph.targets(graph.entry_resolved(root, "Threads"));
    for thread in &threads {
        if !placed_by_the_tree(*thread) {
            claim(*thread, claimed, &mut part4);
        }
    }
    part4
}

/// §F.3.7's page walks: what each page reaches, and which pages reach each object.
///
/// Refuses where the walks together enter objects more often than `reentries` allows.
fn walk_pages(
    graph: &Graph,
    boundaries: &Boundaries,
    pages: &[usize],
    first: usize,
    reentries: u64,
    seen: &mut Seen,
) -> Result<Walks, LinearizeError> {
    let count = graph.objects.len();
    let mut queued = Seen::new(count);
    let mut first_reach = vec![false; count];
    let mut others: Vec<Option<Option<usize>>> = vec![None; count];
    let mut closures = Vec::with_capacity(pages.len());
    let mut contents = Vec::with_capacity(pages.len());
    // What an earlier page's walk entered, and how often a later one entered it again, charged a
    // page at a time: one walk enters each object at most once, so a charge after the walk runs
    // past the figure by at most the object count (ADR 6262).
    let mut entered_before = vec![false; count];
    let mut charged: u64 = 0;
    for (at, page) in pages.iter().enumerate() {
        let stop = |target: usize| boundaries.stops(graph, *page, target);
        let closure = page_walk(graph, *page, &stop, seen, &mut queued);
        for (index, _) in &closure {
            match entered_before.get_mut(*index) {
                Some(entered) if *entered => charged = charged.saturating_add(1),
                Some(entered) => *entered = true,
                None => {}
            }
        }
        if charged > reentries {
            return Err(LinearizeError::PageWalksPastAllowance {
                reentries: charged,
                limit: reentries,
            });
        }
        for (index, _) in &closure {
            if at == first {
                if let Some(flag) = first_reach.get_mut(*index) {
                    *flag = true;
                }
            } else if let Some(slot) = others.get_mut(*index) {
                *slot = match *slot {
                    None => Some(Some(at)),
                    Some(Some(only)) if only == at => Some(Some(at)),
                    Some(_) => Some(None),
                };
            }
        }
        contents.push(contents_of(graph, *page));
        closures.push(closure);
    }
    Ok(Walks {
        closures,
        contents,
        first_reach,
        others,
    })
}

/// Part 7: every other page's own objects, and part 8: what two or more of them share.
fn parts_seven_and_eight(
    graph: &Graph,
    boundaries: &Boundaries,
    pages: &[usize],
    first: usize,
    walks: &Walks,
    claimed: &mut [bool],
    seen: &mut Seen,
) -> (Vec<(usize, Vec<usize>)>, Vec<usize>) {
    let Walks {
        closures,
        first_reach,
        others,
        ..
    } = walks;
    let mut sections = Vec::new();
    for (at, closure) in closures.iter().enumerate() {
        if at == first {
            continue;
        }
        let mut section = Vec::new();
        for (index, _) in closure {
            if !first_reach.get(*index).copied().unwrap_or(true)
                && others.get(*index).copied().flatten() == Some(Some(at))
            {
                claim(*index, claimed, &mut section);
            }
        }
        sections.push((at, section));
    }
    // §F.3.9: "wherever a resource consists of a multiple-level structure, all components of the
    // structure shall be grouped together" — so part 8 is ordered by a plain depth-first walk of
    // each page in page order, which keeps a structure's components adjacent where §F.3.7's order
    // deferred some of them.
    let mut shared = Vec::new();
    for (at, page) in pages.iter().enumerate() {
        if at == first {
            continue;
        }
        let stop = |target: usize| boundaries.stops(graph, *page, target);
        let skip = ["Parent", "Thumb"];
        let starts: Vec<usize> = graph.dict(*page).map_or_default(|dict| {
            dict.iter()
                .filter(|(key, _)| !skip.iter().any(|skip| key.as_bytes() == skip.as_bytes()))
                .flat_map(|(_, value)| graph.targets(Some(value)))
                .collect()
        });
        for index in preorder(graph, &starts, &stop, seen) {
            if !first_reach.get(index).copied().unwrap_or(true)
                && others.get(index).copied().flatten() == Some(None)
            {
                claim(index, claimed, &mut shared);
            }
        }
    }
    (sections, shared)
}

/// Part 9, §F.3.10's categories in its own order.
///
/// Records in `placement` where the thumbnail and embedded file runs sit among the categories, the
/// runs themselves, and the roots of the extended groups.
fn part_nine(
    graph: &Graph,
    boundaries: &Boundaries,
    info: Option<usize>,
    outline_here: bool,
    claimed: &mut [bool],
    seen: &mut Seen,
    placement: &mut Placement,
) -> Vec<(Option<Category>, Vec<usize>)> {
    let root = boundaries.root;
    let reserved_default = |target: usize| graph.reserved_by_default(target);
    let mut nine: Vec<(Option<Category>, Vec<usize>)> = Vec::new();

    // "The page tree."
    let mut tree = Vec::new();
    for node in &boundaries.nodes {
        claim(*node, claimed, &mut tree);
    }
    tree.extend(claim_walk(
        graph,
        &[],
        &boundaries.nodes,
        claimed,
        &reserved_default,
        seen,
    ));
    nine.push((None, tree));

    placement.thumbnails_at = nine.len();
    placement.thumbnails = thumbnail_runs(graph, boundaries, info, &placement.pages, claimed, seen);

    // "The outline hierarchy, if not located in part 6."
    if outline_here {
        let outline = outline_claim(graph, root, claimed, &reserved_default, seen);
        nine.push((Some(Category::Outline), outline));
    }
    if let Some(group) = thread_information(graph, root, claimed, seen) {
        nine.push((Some(Category::Threads), group));
    }
    if let Some(group) = named_destinations(graph, root, claimed, seen) {
        nine.push((Some(Category::Destinations), group));
    }

    // "The document information dictionary and the objects contained within it."
    if let Some(info) = info {
        let group = claim_walk(graph, &[info], &[], claimed, &reserved_default, seen);
        nine.push((Some(Category::Information), group));
    }

    for (category, roots, group) in hierarchies(graph, root, claimed, seen) {
        placement.roots.push((category, roots));
        nine.push((Some(category), group));
    }

    placement.embedded_at = nine.len();
    placement.embedded = embedded_file_groups(graph, claimed, seen);

    nine.extend(the_rest(graph, root, claimed, seen));
    nine
}

/// "Thumbnail images. These objects shall simply be ordered by page number." Then "\[t]humbnail
/// shared objects": each page's thumbnail objects, then the ones thumbnails share, or `None` where
/// no page has a thumbnail.
fn thumbnail_runs(
    graph: &Graph,
    boundaries: &Boundaries,
    info: Option<usize>,
    pages: &[usize],
    claimed: &mut [bool],
    seen: &mut Seen,
) -> Option<ThumbnailRuns> {
    let count = graph.objects.len();
    let thumbed: Vec<(usize, Vec<usize>)> = pages
        .iter()
        .enumerate()
        .filter(|(_, page)| graph.entry(**page, "Thumb").is_some())
        .map(|(at, page)| (at, graph.targets(graph.entry(*page, "Thumb"))))
        .collect();
    if thumbed.is_empty() {
        return None;
    }
    // "Thumbnail shared objects. These are objects that shall be shared among some or all
    // thumbnail images and shall not be referenced from any other objects." So an object
    // something other than a thumbnail reaches is not a thumbnail's at all, and waits for the
    // category that reaches it.
    let elsewhere = reached_without_thumbnails(graph, boundaries.root, info, &boundaries.is_page);
    let mut reach: Vec<u32> = vec![0; count];
    let mut walks = Vec::new();
    for (at, starts) in &thumbed {
        let blocked = |target: usize| {
            claimed.get(target).copied().unwrap_or(true)
                || graph.reserved_by_default(target)
                || elsewhere.get(target).copied().unwrap_or(true)
        };
        let walk = preorder(graph, starts, &blocked, seen);
        for index in &walk {
            if let Some(slot) = reach.get_mut(*index) {
                *slot = slot.saturating_add(1);
            }
        }
        walks.push((*at, walk));
    }
    let mut images = Vec::new();
    for (at, walk) in &walks {
        let mut own = Vec::new();
        for index in walk {
            if reach.get(*index).copied() == Some(1) {
                claim(*index, claimed, &mut own);
            }
        }
        images.push((*at, own));
    }
    let mut shared = Vec::new();
    for (_, walk) in &walks {
        for index in walk {
            claim(*index, claimed, &mut shared);
        }
    }
    Some((images, shared))
}

/// "Thread information dictionaries, referenced from the I entries of thread dictionaries", or
/// `None` where the document has no thread.
///
/// Table F.2's `/A` is "( Required only if article threads exist )": a `/Threads` array with a
/// thread in it, whether its elements are references or, against Table 29's own wording, the
/// dictionaries themselves.
fn thread_information(
    graph: &Graph,
    root: usize,
    claimed: &mut [bool],
    seen: &mut Seen,
) -> Option<Vec<usize>> {
    let reserved_default = |target: usize| graph.reserved_by_default(target);
    let thread_array = graph
        .entry_resolved(root, "Threads")
        .and_then(Object::as_array)
        .unwrap_or_default();
    if thread_array.is_empty() {
        return None;
    }
    let starts: Vec<usize> = thread_array
        .iter()
        .flat_map(|thread| match graph.index_of(thread) {
            Some(index) => graph.targets(graph.entry(index, "I")),
            None => graph.targets(thread.as_dict().and_then(|dict| dict.get("I"))),
        })
        .collect();
    Some(claim_walk(
        graph,
        &starts,
        &[],
        claimed,
        &reserved_default,
        seen,
    ))
}

/// "Named destinations. These objects include the value of the Dests or Names entry in the
/// document catalog dictionary and all the destination objects that it refers to", or `None`
/// where the catalog names none.
fn named_destinations(
    graph: &Graph,
    root: usize,
    claimed: &mut [bool],
    seen: &mut Seen,
) -> Option<Vec<usize>> {
    let reserved_default = |target: usize| graph.reserved_by_default(target);
    let names = graph
        .entry(root, "Names")
        .and_then(|value| graph.index_of(value));
    let names_dict = graph
        .entry_resolved(root, "Names")
        .and_then(Object::as_dict);
    let dests_in_names = names_dict.and_then(|dict| dict.get("Dests"));
    let dests_in_catalog = graph.entry(root, "Dests");
    if dests_in_catalog.is_none() && dests_in_names.is_none() {
        return None;
    }
    let mut group = Vec::new();
    if let Some(names) = names
        && dests_in_names.is_some()
    {
        claim(names, claimed, &mut group);
    }
    let mut starts = graph.targets(dests_in_catalog);
    starts.extend(graph.targets(dests_in_names));
    group.extend(claim_walk(
        graph,
        &starts,
        &[],
        claimed,
        &reserved_default,
        seen,
    ));
    Some(group)
}

/// The three hierarchies §F.3.10 lists next, each an extended group whose roots' references count
/// as the group's: each one present, with its category, its roots and its objects.
fn hierarchies(
    graph: &Graph,
    root: usize,
    claimed: &mut [bool],
    seen: &mut Seen,
) -> Vec<(Category, Vec<usize>, Vec<usize>)> {
    let reserved_default = |target: usize| graph.reserved_by_default(target);
    let mut groups = Vec::new();

    // "The interactive form field hierarchy. This group of objects shall not include the top-level
    // interactive form dictionary, which is located with the document catalog dictionary."
    if let Some(form) = graph.entry(root, "AcroForm") {
        let (starts, through) = match graph.index_of(form) {
            Some(index) => (Vec::new(), vec![index]),
            None => (graph.targets(Some(form)), Vec::new()),
        };
        let group = claim_walk(graph, &starts, &through, claimed, &reserved_default, seen);
        let mut roots = starts;
        roots.extend(through);
        groups.push((Category::Form, roots, group));
    }

    // "(PDF 1.3) The logical structure hierarchy."
    if let Some(structure) = graph.entry(root, "StructTreeRoot") {
        let starts = graph.targets(Some(structure));
        let group = claim_walk(graph, &starts, &[], claimed, &reserved_default, seen);
        groups.push((Category::Structure, starts, group));
    }

    // "(PDF 1.5) The renditions name tree hierarchy."
    let names_dict = graph
        .entry_resolved(root, "Names")
        .and_then(Object::as_dict);
    if let Some(renditions) = names_dict.and_then(|dict| dict.get("Renditions")) {
        let starts = graph.targets(Some(renditions));
        let group = claim_walk(graph, &starts, &[], claimed, &reserved_default, seen);
        groups.push((Category::Renditions, starts, group));
    }
    groups
}

/// "(PDF 1.5) Embedded file streams." Each one with what it alone refers to, so that §F.4.7's
/// groups are runs of adjacent objects.
fn embedded_file_groups(graph: &Graph, claimed: &mut [bool], seen: &mut Seen) -> Vec<Vec<usize>> {
    let count = graph.objects.len();
    let mut embedded = Vec::new();
    let others_of_its_kind = |target: usize| graph.embedded.get(target).copied().unwrap_or(true);
    for index in 0..count {
        if graph.embedded.get(index).copied().unwrap_or(false)
            && !claimed.get(index).copied().unwrap_or(true)
        {
            let mut group = Vec::new();
            claim(index, claimed, &mut group);
            group.extend(claim_walk(
                graph,
                &[],
                &[index],
                claimed,
                &|target| {
                    others_of_its_kind(target) || graph.dpart.get(target).copied().unwrap_or(true)
                },
                seen,
            ));
            embedded.push(group);
        }
    }
    embedded
}

/// Part 9's last four groups, in §F.3.10's order: the `DPart` tree, the page labels, the
/// catalog's other entries, and whatever nothing reaches.
fn the_rest(
    graph: &Graph,
    root: usize,
    claimed: &mut [bool],
    seen: &mut Seen,
) -> Vec<(Option<Category>, Vec<usize>)> {
    let count = graph.objects.len();
    let reserved_default = |target: usize| graph.reserved_by_default(target);
    let mut nine = Vec::new();

    // "(PDF 2.0) DPart tree and Document Part Metadata".
    if let Some(parts) = graph.entry(root, "DPartRoot") {
        let starts = graph.targets(Some(parts));
        let group = claim_walk(
            graph,
            &starts,
            &[],
            claimed,
            &|target| graph.embedded.get(target).copied().unwrap_or(true),
            seen,
        );
        nine.push((None, group));
    }

    // §12.4.2's page labels, Table F.2's `/L`: "Other entries in the document catalog dictionary",
    // grouped on their own so that a generic hint table can describe them.
    if let Some(labels) = graph.entry(root, "PageLabels") {
        let starts = graph.targets(Some(labels));
        let group = claim_walk(graph, &starts, &[], claimed, &reserved_default, seen);
        nine.push((Some(Category::Labels), group));
    }

    // "Other entries in the document catalog dictionary that are not referenced from any page."
    let group = claim_walk(graph, &[], &[root], claimed, &reserved_default, seen);
    nine.push((None, group));

    // Whatever nothing reaches — an assembly written without pruning keeps such objects, and
    // §F.3.10 opens with "any other objects that are part of the document but are not required
    // for displaying pages".
    let mut rest = Vec::new();
    for index in 0..count {
        claim(index, claimed, &mut rest);
    }
    nine.push((None, rest));
    nine
}

/// Which objects the trailer's roots reach without passing through a page's `/Thumb`.
fn reached_without_thumbnails(
    graph: &Graph,
    root: usize,
    info: Option<usize>,
    is_page: &[bool],
) -> Vec<bool> {
    let count = graph.objects.len();
    let mut reached = vec![false; count];
    let mut stack: Vec<usize> = std::iter::once(root).chain(info).collect();
    while let Some(index) = stack.pop() {
        match reached.get_mut(index) {
            Some(flag) if !*flag => *flag = true,
            _ => continue,
        }
        if is_page.get(index).copied().unwrap_or(false) {
            if let Some(dict) = graph.dict(index) {
                for (key, value) in dict.iter() {
                    if key.as_bytes() != b"Thumb" {
                        stack.extend(graph.targets(Some(value)));
                    }
                }
            }
        } else if let Some(edges) = graph.edges.get(index) {
            stack.extend(edges.iter().map(|edge| edge.to));
        }
    }
    reached
}

/// §F.3.7's walk of one page: the page object, then its objects in the clause's lettered order.
///
/// > The page object for the first page. This object shall be the first one in this part of the
/// > PDF file.
///
/// Then (a) the annotations, (b) the beads, (c) the `/Resources` dictionary and (d) the
/// resources it names, (e) the contents, every other entry, the annotations' appearances that (a)
/// defers, (f) the images and (g) the substitutable font programs. (d)'s one `shall` — "each
/// resource object shall precede the stream in which it is first referenced" — holds because
/// every resource object other than an image or a font program is placed before the first content
/// stream, and (f) and (g) are the types (d) itself excepts.
fn page_walk(
    graph: &Graph,
    page: usize,
    stop: &dyn Fn(usize) -> bool,
    seen: &mut Seen,
    queued: &mut Seen,
) -> Vec<(usize, Stage)> {
    seen.next();
    queued.next();
    let mut out = vec![(page, Stage::Page)];
    seen.mark(page);
    let mut deferred: [Vec<usize>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let Some(dict) = graph.dict(page) else {
        return out;
    };
    let named = ["Annots", "B", "Resources", "Contents"];
    let mut keyed: Vec<(Stage, Vec<Edge>)> = vec![
        (Stage::Annots, graph.refs(dict.get("Annots"))),
        (Stage::Beads, graph.refs(dict.get("B"))),
        (Stage::Resources, graph.refs(dict.get("Resources"))),
        (Stage::Contents, graph.refs(dict.get("Contents"))),
    ];
    let mut rest = Vec::new();
    for (key, value) in dict.iter() {
        let key = key.as_bytes();
        // `/Parent` is the page tree, and `/Thumb` is §F.3.10's thumbnail category.
        if key == b"Parent" || key == b"Thumb" || named.iter().any(|name| name.as_bytes() == key) {
            continue;
        }
        rest.extend(graph.refs(Some(value)));
    }
    keyed.push((Stage::Other, rest));
    for (stage, edges) in keyed {
        for edge in edges {
            descend(
                graph,
                edge,
                stage,
                stop,
                seen,
                queued,
                &mut deferred,
                &mut out,
            );
        }
    }
    for (slot, stage) in [
        (0, Stage::Appearance),
        (1, Stage::Images),
        (2, Stage::FontFiles),
    ] {
        let mut at = 0;
        while let Some(index) = deferred.get(slot).and_then(|list| list.get(at)).copied() {
            at = at.saturating_add(1);
            let edge = Edge {
                to: index,
                via: Via::Plain,
            };
            descend(
                graph,
                edge,
                stage,
                stop,
                seen,
                queued,
                &mut deferred,
                &mut out,
            );
        }
    }
    out
}

/// One depth-first descent of [`page_walk`], deferring what §F.3.7 defers.
#[expect(
    clippy::too_many_arguments,
    reason = "one descent needs the graph, the edge, the stage, the stop rule, both visited sets, \
              the three deferred lists and the output; a struct for them would be a struct whose \
              only method is this function"
)]
fn descend(
    graph: &Graph,
    start: Edge,
    stage: Stage,
    stop: &dyn Fn(usize) -> bool,
    seen: &mut Seen,
    queued: &mut Seen,
    deferred: &mut [Vec<usize>; 3],
    out: &mut Vec<(usize, Stage)>,
) {
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let visit = |edge: Edge,
                 seen: &mut Seen,
                 queued: &mut Seen,
                 deferred: &mut [Vec<usize>; 3],
                 out: &mut Vec<(usize, Stage)>|
     -> bool {
        let target = edge.to;
        if seen.has(target) || stop(target) {
            return false;
        }
        let defer_to = if graph.image.get(target).copied().unwrap_or(false) && stage < Stage::Images
        {
            Some(1)
        } else if edge.via == Via::FontFile && stage < Stage::FontFiles {
            Some(2)
        } else if edge.via == Via::Appearance && stage < Stage::Appearance {
            Some(0)
        } else {
            None
        };
        if let Some(slot) = defer_to {
            if !queued.mark(target)
                && let Some(list) = deferred.get_mut(slot)
            {
                list.push(target);
            }
            return false;
        }
        seen.mark(target);
        out.push((target, stage));
        true
    };
    if visit(start, seen, queued, deferred, out) {
        stack.push((start.to, 0));
    }
    while let Some((object, position)) = stack.last_mut() {
        let Some(edge) = graph
            .edges
            .get(*object)
            .and_then(|edges| edges.get(*position))
            .copied()
        else {
            stack.pop();
            continue;
        };
        *position = position.saturating_add(1);
        // Inside an appearance, a font program or an image, the reference's own kind is what
        // it was reached through, so a font descriptor under an appearance stream still defers
        // its program.
        if visit(edge, seen, queued, deferred, out) {
            stack.push((edge.to, 0));
        }
    }
}

/// A plain depth-first preorder from `starts`, not entering what `stop` names.
fn preorder(
    graph: &Graph,
    starts: &[usize],
    stop: &dyn Fn(usize) -> bool,
    seen: &mut Seen,
) -> Vec<usize> {
    seen.next();
    let mut out = Vec::new();
    for start in starts {
        if seen.has(*start) || stop(*start) {
            continue;
        }
        seen.mark(*start);
        out.push(*start);
        let mut stack: Vec<(usize, usize)> = vec![(*start, 0)];
        while let Some((object, position)) = stack.last_mut() {
            let Some(edge) = graph
                .edges
                .get(*object)
                .and_then(|edges| edges.get(*position))
                .copied()
            else {
                stack.pop();
                continue;
            };
            *position = position.saturating_add(1);
            if seen.has(edge.to) || stop(edge.to) {
                continue;
            }
            seen.mark(edge.to);
            out.push(edge.to);
            stack.push((edge.to, 0));
        }
    }
    out
}

/// Claims, in preorder, every unclaimed object reachable from `starts`, and from the references of
/// `through` whether those are claimed or not; `reserved` names what belongs to another category.
fn claim_walk(
    graph: &Graph,
    starts: &[usize],
    through: &[usize],
    claimed: &mut [bool],
    reserved: &dyn Fn(usize) -> bool,
    seen: &mut Seen,
) -> Vec<usize> {
    let mut roots: Vec<usize> = starts.to_vec();
    for object in through {
        if let Some(edges) = graph.edges.get(*object) {
            roots.extend(edges.iter().map(|edge| edge.to));
        }
    }
    let walked = {
        let blocked =
            |target: usize| claimed.get(target).copied().unwrap_or(true) || reserved(target);
        preorder(graph, &roots, &blocked, seen)
    };
    for index in &walked {
        if let Some(flag) = claimed.get_mut(*index) {
            *flag = true;
        }
    }
    walked
}

/// §F.3.10's outline order, claimed: the outline dictionary, the items "in the order in which
/// they shall be displayed", then whatever else they refer to.
///
/// > This is a preorder traversal of the outline tree, skipping over any subtree that is closed
/// > (that is, whose parent's Count value is negative). Following that shall be the subtrees that
/// > were skipped over, in the order in which they would have appeared if they were all open.
fn outline_claim(
    graph: &Graph,
    root: usize,
    claimed: &mut [bool],
    reserved: &dyn Fn(usize) -> bool,
    seen: &mut Seen,
) -> Vec<usize> {
    let link = |item: usize, key: &str| graph.entry(item, key).and_then(|v| graph.index_of(v));
    let outlines = graph
        .entry(root, "Outlines")
        .and_then(|v| graph.index_of(v));
    let first_item = match outlines {
        Some(outlines) => link(outlines, "First"),
        None => graph
            .entry_resolved(root, "Outlines")
            .and_then(Object::as_dict)
            .and_then(|dict| dict.get("First"))
            .and_then(|value| graph.index_of(value)),
    };
    let mut order: Vec<usize> = outlines.into_iter().collect();
    let mut visited = BTreeSet::new();
    let mut skipped = Vec::new();
    // One pass that honours `/Count`, then one per skipped subtree that treats every item as open.
    let mut passes: Vec<(Option<usize>, bool)> = vec![(first_item, true)];
    let mut pass = 0;
    while let Some((start, honour)) = passes.get(pass).copied() {
        pass = pass.saturating_add(1);
        let mut stack: Vec<Option<usize>> = vec![start];
        while let Some(top) = stack.last_mut() {
            let Some(item) = *top else {
                stack.pop();
                continue;
            };
            *top = link(item, "Next");
            if !visited.insert(item) {
                stack.pop();
                continue;
            }
            order.push(item);
            if let Some(child) = link(item, "First") {
                let closed = graph
                    .entry(item, "Count")
                    .and_then(Object::as_integer)
                    .is_some_and(|count| count < 0);
                if honour && closed {
                    skipped.push(child);
                } else {
                    stack.push(Some(child));
                }
            }
        }
        if pass == 1 {
            passes.extend(skipped.iter().map(|child| (Some(*child), false)));
        }
    }
    let mut group = Vec::new();
    for index in &order {
        if let Some(flag) = claimed.get_mut(*index)
            && !*flag
            && !reserved(*index)
        {
            *flag = true;
            group.push(*index);
        }
    }
    // A destination's page is not the outline's. One in the page tree is a page walk's already; one
    // outside it (§12.3.2.2: "page is an indirect reference to a page object", which the tree need
    // not hold) would otherwise bring its contents, fonts and images into the run §F.3.10 gives the
    // outline hierarchy. Stopped here, such a page is the closing run's, §F.3.10's "other objects
    // that are part of the document but are not required for displaying pages" (ADR 8711).
    let page = |target: usize| {
        graph
            .entry(target, "Type")
            .and_then(Object::as_name)
            .is_some_and(|name| name.as_bytes() == b"Page")
    };
    let outline_only = |target: usize| reserved(target) || page(target);
    let through = group.clone();
    group.extend(claim_walk(
        graph,
        &[],
        &through,
        claimed,
        &outline_only,
        seen,
    ));
    group
}

/// A page's content streams, as indices: `/Contents` itself where it is a stream, or every
/// stream its array names, and the array where the array is itself an indirect object.
fn contents_of(graph: &Graph, page: usize) -> Vec<usize> {
    let Some(value) = graph.entry(page, "Contents") else {
        return Vec::new();
    };
    match graph.index_of(value) {
        Some(index) => match graph.objects.get(index) {
            Some(Object::Array(_)) => {
                let mut out = vec![index];
                out.extend(graph.targets(graph.objects.get(index)));
                out
            }
            _ => vec![index],
        },
        None => graph.targets(Some(value)),
    }
}

/// One thing written at the outermost level of the file, in the file's order.
#[derive(Debug, Clone)]
enum Item {
    /// An assembly object, as an index.
    Object(usize),
    /// A §7.5.7 object stream this module builds, and the assembly objects it holds, in order.
    Carrier(Vec<usize>),
    /// §F.3.5's "Encrypt entry in the first-page trailer dictionary", which is part 4's last.
    Encrypt,
}

impl Item {
    /// The assembly objects this item writes.
    fn members(&self) -> &[usize] {
        match self {
            Self::Object(index) => std::slice::from_ref(index),
            Self::Carrier(members) => members,
            Self::Encrypt => &[],
        }
    }
}

/// How the parts are cut into the file's items: which objects go into object streams.
struct Packer<'a> {
    /// The objects.
    graph: &'a Graph,
    /// §7.5.7 NOTE 4's two ceilings, or `None` where no object stream is written.
    ceilings: Option<(usize, usize)>,
    /// What §F.3.1 keeps out of every object stream: "the linearization dictionary, the document
    /// catalog dictionary, and page objects". The first is this module's own and never an
    /// assembly object; the other two are flagged here.
    kept_out: Vec<bool>,
    /// The items so far.
    sequence: Vec<Item>,
    /// The carrier this run has open: its position, how many members it holds, and its
    /// payload's bytes so far.
    filling: Option<(usize, usize, usize)>,
}

impl Packer<'_> {
    /// Whether §7.5.7 and §F.3.1 let an object be stored in an object stream.
    ///
    /// §7.5.7's list — "\[s]tream objects", generation numbers other than zero (none here), "\[a]
    /// document's encryption dictionary" (never an assembly object), the value of an object
    /// stream's `/Length` (stated directly) — and its rule on values, "\[a]n object in an object
    /// stream shall not consist solely of an object reference"; then §F.3.1's three, of which the
    /// catalog and the pages are assembly objects.
    fn packable(&self, index: usize) -> bool {
        !self.kept_out.get(index).copied().unwrap_or(true)
            && !matches!(
                self.graph.objects.get(index),
                Some(Object::Stream(_) | Object::Reference(_)) | None
            )
    }

    /// Appends one run of objects, answering its span of items.
    ///
    /// A packable object joins the carrier the run has open, or opens one where it stands; an
    /// object that is not packable is its own item. So every carrier sits where its first member
    /// would have, a member only ever moves earlier, and a run's items stay a run — which is what
    /// keeps each hint table's group contiguous, and §F.3.7 (d)'s "each resource object shall
    /// precede the stream in which it is first referenced" true of a resource that moved.
    ///
    /// A run is measured by writing each candidate, so it refuses an object holding a real
    /// §7.3.3 cannot spell, as writing it would ([`write::object`]).
    fn run(&mut self, objects: &[usize]) -> Result<Span, NonFinite> {
        let start = self.sequence.len();
        self.filling = None;
        for index in objects {
            let Some((max_objects, max_bytes)) = self.ceilings.filter(|_| self.packable(*index))
            else {
                self.sequence.push(Item::Object(*index));
                continue;
            };
            // Measured in the assembly's numbering: the file's differs from it only in the digits
            // of a reference, and §7.5.7 NOTE 4 asks for a limit, not an exact one.
            let mut text = Vec::new();
            if let Some(object) = self.graph.objects.get(*index) {
                write::object(object, &mut text)?;
            }
            let size = text.len().saturating_add(1);
            match self.filling {
                Some((position, members, bytes)) if members < max_objects && bytes < max_bytes => {
                    if let Some(Item::Carrier(held)) = self.sequence.get_mut(position) {
                        held.push(*index);
                    }
                    self.filling = Some((
                        position,
                        members.saturating_add(1),
                        bytes.saturating_add(size),
                    ));
                }
                _ => {
                    self.filling = Some((self.sequence.len(), 1, size));
                    self.sequence.push(Item::Carrier(vec![*index]));
                }
            }
        }
        self.filling = None;
        Ok(Span {
            start,
            count: self.sequence.len().saturating_sub(start),
        })
    }
}

/// The parts cut into the file's items, and where each part's runs fall among them.
#[derive(Debug)]
struct Cut {
    /// Every item, in the file's order.
    sequence: Vec<Item>,
    /// How many items are in parts 4 and 6, the first group.
    first_group: usize,
    /// Part 6.
    first_page: Span,
    /// Part 6's leading run of objects no other page uses.
    first_private: Span,
    /// Part 6's objects that another page also uses.
    first_shared: Span,
    /// Part 7: each other page's section, as (plan index, span).
    sections: Vec<(usize, Span)>,
    /// Part 8.
    shared: Span,
    /// The categories' groups.
    groups: Vec<Group>,
    /// The thumbnail table, where there are thumbnails.
    thumbnails: Option<Thumbnails>,
    /// The embedded file stream groups.
    embedded: Vec<(usize, Span)>,
}

/// §F.3.1's numbering of the items, and of the compressed objects each carrier holds.
#[derive(Debug)]
struct Numbering {
    /// Each position's final object number.
    numbers: Vec<u32>,
    /// Each assembly object's final object number.
    number_of: Vec<u32>,
    /// The last number of the second group — `k` in §F.3.1's numbering.
    second_group: u32,
    /// How many of the second group's numbers are items, which run from 1.
    second_uncompressed: u32,
    /// The first group's compressed objects in number order: each one's carrier and index.
    first_compressed: Vec<(u32, u16)>,
    /// The second group's, likewise.
    second_compressed: Vec<(u32, u16)>,
    /// The hint stream's number, the file's last.
    hint_number: u32,
}

/// §F.4.3's shared object identifiers, found from an assembly object through its item.
#[derive(Debug)]
struct Entries {
    /// Each assembly object's item position, `usize::MAX` where it is written nowhere.
    position_of: Vec<usize>,
    /// Each item's shared object identifier, where it has one.
    entry_at: Vec<Option<u64>>,
}

impl Entries {
    /// The shared object hint table's identifiers, one per item: entry 0 is the first page's
    /// leading run, then one entry per item of part 6's trailing run, then one per item of part 8.
    /// An object in a carrier takes its carrier's: §F.3.1's "shared object references shall be
    /// made to the object stream containing a compressed object, not to the compressed object
    /// itself".
    fn of(cut: &Cut, count: usize) -> Self {
        let mut position_of = vec![usize::MAX; count];
        for (position, item) in cut.sequence.iter().enumerate() {
            for index in item.members() {
                if let Some(slot) = position_of.get_mut(*index) {
                    *slot = position;
                }
            }
        }
        let mut entry_at: Vec<Option<u64>> = vec![None; cut.sequence.len()];
        for position in cut.first_private.start..cut.first_private.end() {
            if let Some(slot) = entry_at.get_mut(position) {
                *slot = Some(0);
            }
        }
        for (at, position) in (cut.first_shared.start..cut.first_shared.end())
            .chain(cut.shared.start..cut.shared.end())
            .enumerate()
        {
            if let Some(slot) = entry_at.get_mut(position) {
                *slot = Some(u64::try_from(at).unwrap_or(u64::MAX).saturating_add(1));
            }
        }
        Self {
            position_of,
            entry_at,
        }
    }

    /// An assembly object's shared object identifier, where its item has one.
    fn entry_of(&self, index: usize) -> Option<u64> {
        self.position_of
            .get(index)
            .and_then(|position| self.entry_at.get(*position))
            .copied()
            .flatten()
    }
}

/// Numbers every object, renders it, and lays out everything whose position does not move.
///
/// The body is the order the layout is fixed in, each step a function of its own: the parts cut
/// into items (§F.3.5 to §F.3.10), §F.3.1's numbering, every item rendered, then the static half
/// of §F.4's tables — the shared object identifiers (§F.4.3), each page's entry (§F.4.2) and the
/// extended generic tables' identifiers (§F.4.6).
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments are the inputs of the one pass that fixes the layout, and bundling \
              them would be a struct whose only method is this function"
)]
fn lay_out(
    assembly: &Assembly<'_>,
    graph: &Graph,
    placement: &Placement,
    root: usize,
    info: Option<usize>,
    options: Options,
    form: Form,
    mut protected: Option<&mut Protected<'_>>,
    tally: &mut Written,
) -> Result<Layout, LinearizeError> {
    let count = graph.objects.len();
    let cut = cut_parts(graph, placement, root, options, protected.is_some())?;
    let numbering = number_items(&cut.sequence, cut.first_group, count, form)?;
    let encrypt_number = cut
        .sequence
        .iter()
        .position(|item| matches!(item, Item::Encrypt))
        .and_then(|position| numbering.numbers.get(position).copied());
    let hint_iv = match protected.as_deref_mut() {
        Some(handler) => Some(handler.vector()?),
        None => None,
    };
    let (rendered, identifier) = render(
        assembly,
        graph,
        &cut.sequence,
        &numbering,
        carrier_level(options.streams),
        protected,
        tally,
    )?;
    let entries = Entries::of(&cut, count);

    // Table F.4, per page, in the file's order: the first page, then the rest by page number.
    let mut pages = Vec::new();
    pages.push(page_entry(
        placement,
        &cut.sequence,
        &entries,
        placement.first,
        cut.first_page,
        true,
    ));
    for (at, span) in &cut.sections {
        pages.push(page_entry(
            placement,
            &cut.sequence,
            &entries,
            *at,
            *span,
            false,
        ));
    }
    let mut groups = cut.groups;
    extended_identifiers(&mut groups, graph, placement, &cut.sequence, &entries);
    // Table F.10 item 7 states its width as Table F.3 item 11's, so that one number has to hold
    // every identifier either table states. ADR 1293.
    let greatest = pages
        .iter()
        .flat_map(|page| page.shared.iter().map(|(id, _)| *id))
        .chain(groups.iter().flat_map(|group| group.shared.iter().copied()))
        .max()
        .unwrap_or(0);

    let carriers = cut
        .sequence
        .iter()
        .filter(|item| matches!(item, Item::Carrier(_)))
        .count();
    tally.object_streams = u32::try_from(carriers).unwrap_or(u32::MAX);
    tally.compressed = u32::try_from(
        numbering
            .first_compressed
            .len()
            .saturating_add(numbering.second_compressed.len()),
    )
    .unwrap_or(u32::MAX);

    let page_count = placement.pages.len();
    let first_page_object = numbering
        .numbers
        .get(cut.first_page.start)
        .copied()
        .unwrap_or(0);
    Ok(Layout {
        rendered,
        numbers: numbering.numbers,
        first_group: cut.first_group,
        second_group: numbering.second_group,
        second_uncompressed: numbering.second_uncompressed,
        form,
        first_compressed: numbering.first_compressed,
        second_compressed: numbering.second_compressed,
        hint_number: numbering.hint_number,
        encrypt: encrypt_number,
        hint_iv,
        first_page: cut.first_page,
        first_private: cut.first_private,
        pages,
        first_shared: cut.first_shared,
        shared: cut.shared,
        groups,
        thumbnails: cut.thumbnails,
        embedded: cut.embedded,
        root: numbering.number_of.get(root).copied().unwrap_or(0),
        info: info.and_then(|info| numbering.number_of.get(info).copied()),
        first_page_object,
        page_count,
        first_page_number: placement.first,
        identifier,
        permanent: assembly.permanent.clone(),
        identifier_bits: bits(greatest),
    })
}

/// Cuts the parts into the file's items in §F.3's order: parts 4 and 6 whole, then parts 7, 8
/// and 9 packed into object streams where the options ask for them.
fn cut_parts(
    graph: &Graph,
    placement: &Placement,
    root: usize,
    options: Options,
    encrypted: bool,
) -> Result<Cut, NonFinite> {
    let count = graph.objects.len();
    let mut kept_out = vec![false; count];
    for index in std::iter::once(root).chain(placement.pages.iter().copied()) {
        if let Some(flag) = kept_out.get_mut(index) {
            *flag = true;
        }
    }
    // A carrier's type 2 entry states its member's index in `/W [1 4 2]`'s two bytes.
    let ceilings = options
        .object_streams
        .ceilings()
        .map(|(objects, bytes)| (objects.min(usize::from(u16::MAX)), bytes));
    // The first group is written whole, and only the second group's runs are packed. §F.3.1
    // lets a linearised file hold object streams, it does not require the first group to, and
    // it is the one choice under which all three of the annex's numbering sentences hold without
    // leaning on another: §F.3.6 numbers the hint stream last, "after the object number for the
    // last object in the first page, including any objects stored within object streams", and
    // §F.3.4 puts its entry "at the end" of the first-page section, so a first group that held
    // compressed objects would end its section with an uncompressed entry after them, which
    // §F.3.1's "highest range" admits only through its own exemption, that the hint stream "may
    // be numbered out of sequence". The cost is the first page's dictionaries left uncompressed;
    // the gain is a file no known checker warns about. ADR 1337.
    let mut packer = Packer {
        graph,
        ceilings: None,
        kept_out,
        sequence: Vec::with_capacity(count),
        filling: None,
    };
    let (first_page, first_private, first_shared, outline_span) =
        parts_four_and_six(&mut packer, placement, encrypted)?;
    let first_group = packer.sequence.len();

    packer.ceilings = ceilings;
    let mut sections = Vec::new();
    for (at, objects) in &placement.sections {
        sections.push((*at, packer.run(objects)?));
    }
    let shared = packer.run(&placement.shared)?;
    let (mut groups, thumbnails, embedded) = part_nine_runs(&mut packer, placement)?;
    if placement.outline_in_first_page.is_some() {
        groups.insert(
            0,
            Group {
                category: Category::Outline,
                span: outline_span,
                shared: Vec::new(),
            },
        );
    }
    Ok(Cut {
        sequence: packer.sequence,
        first_group,
        first_page,
        first_private,
        first_shared,
        sections,
        shared,
        groups,
        thumbnails,
        embedded,
    })
}

/// Parts 4 and 6, the first group, cut whole: §F.3.5's catalog and document-level objects with
/// the encryption dictionary last, then §F.3.7's first-page section.
///
/// Answers part 6, its leading run, its trailing run, and the outline's run, which ends the
/// leading one where §F.3.7 puts the outline there.
fn parts_four_and_six(
    packer: &mut Packer<'_>,
    placement: &Placement,
    encrypted: bool,
) -> Result<(Span, Span, Span, Span), NonFinite> {
    packer.run(&placement.part4)?;
    if encrypted {
        packer.sequence.push(Item::Encrypt);
    }
    let first_page_start = packer.sequence.len();
    // The outline, where §F.3.7 puts it in part 6, ends the first page's leading run, and it is
    // cut as its own run so that its generic table's group is a run of items too.
    let outline_len = placement.outline_in_first_page.as_ref().map_or(0, Vec::len);
    let (own, outline) = placement
        .first_private
        .split_at(placement.first_private.len().saturating_sub(outline_len));
    packer.run(own)?;
    let outline_span = packer.run(outline)?;
    let first_private = Span {
        start: first_page_start,
        count: packer.sequence.len().saturating_sub(first_page_start),
    };
    let first_shared = packer.run(&placement.first_shared)?;
    let first_page = Span {
        start: first_page_start,
        count: packer.sequence.len().saturating_sub(first_page_start),
    };
    Ok((first_page, first_private, first_shared, outline_span))
}

/// Part 9's runs: the categories' groups, the thumbnail table and the embedded file stream groups.
type PartNineRuns = (Vec<Group>, Option<Thumbnails>, Vec<(usize, Span)>);

/// Part 9, §F.3.10, cut in its order, the thumbnails and the embedded file streams where they sit
/// among its categories.
///
/// Answers the categories' groups (§F.4.5, §F.4.6), the thumbnail table's runs (§F.4.4) and the
/// embedded file stream groups (§F.4.7).
fn part_nine_runs(
    packer: &mut Packer<'_>,
    placement: &Placement,
) -> Result<PartNineRuns, NonFinite> {
    let mut groups = Vec::new();
    let mut thumbnails = None;
    let mut embedded = Vec::new();
    for (at, (category, objects)) in placement.nine.iter().enumerate() {
        if at == placement.thumbnails_at
            && let Some((images, common)) = &placement.thumbnails
        {
            let mut spans = Vec::new();
            for (page, objects) in images {
                spans.push((*page, packer.run(objects)?));
            }
            thumbnails = Some(Thumbnails {
                images: spans,
                shared: packer.run(common)?,
            });
        }
        if at == placement.embedded_at {
            for objects in &placement.embedded {
                if let Some(file) = objects.first() {
                    embedded.push((*file, packer.run(objects)?));
                }
            }
        }
        let span = packer.run(objects)?;
        if let Some(category) = category {
            groups.push(Group {
                category: *category,
                span,
                shared: Vec::new(),
            });
        }
    }
    Ok((groups, thumbnails, embedded))
}

/// §F.3.1's numbering. The second group runs from 1 over its items in file order; §F.3.1's
/// "\[o]bjects stored within object streams shall be given the highest range of object numbers
/// within the main and first-page cross-reference sections" puts its compressed objects after
/// them, and a main cross-reference stream is the item that closes the uncompressed range. The
/// first group runs from `k + 1`: the parameter dictionary, a first-page cross-reference stream,
/// the items (none of them compressed, so the compressed range below is empty), and last of all
/// the hint stream, which §F.3.6 assigns "the last object numbers in the PDF file — that is, after
/// the object number for the last object in the first page, including any objects stored within
/// object streams".
fn number_items(
    sequence: &[Item],
    first_group: usize,
    count: usize,
    form: Form,
) -> Result<Numbering, LinearizeError> {
    let too_many = || LinearizeError::TooManyObjects;
    // A count: `try_from` refuses a number past `u32` and nothing else, which the variant names.
    let number = |value: usize| u32::try_from(value).map_err(|_| too_many());
    let streams_form = form == Form::Stream;
    let xref_objects = usize::from(streams_form);
    let compressed_in = |items: &[Item]| -> usize {
        items
            .iter()
            .map(|item| match item {
                Item::Carrier(members) => members.len(),
                _ => 0,
            })
            .sum()
    };
    let (first_items, second_items) = sequence.split_at(first_group);
    let second_uncompressed = number(second_items.len())?;
    let second_compressed = compressed_in(second_items);
    let second_group = number(
        second_items
            .len()
            .saturating_add(xref_objects)
            .saturating_add(second_compressed),
    )?;
    let first_start = second_group
        .checked_add(2)
        .and_then(|n| n.checked_add(number(xref_objects).ok()?))
        .ok_or_else(too_many)?;
    let first_compressed_from = first_start
        .checked_add(number(first_group)?)
        .ok_or_else(too_many)?;
    let hint_number = first_compressed_from
        .checked_add(number(compressed_in(first_items))?)
        .filter(|n| *n < u32::MAX)
        .ok_or_else(too_many)?;

    let mut numbers = vec![0u32; sequence.len()];
    let mut number_of = vec![0u32; count];
    for (position, item) in sequence.iter().enumerate() {
        let assigned = if position < first_group {
            first_start.saturating_add(number(position)?)
        } else {
            number(position.saturating_sub(first_group).saturating_add(1))?
        };
        if let Some(slot) = numbers.get_mut(position) {
            *slot = assigned;
        }
        if let Item::Object(index) = item
            && let Some(slot) = number_of.get_mut(*index)
        {
            *slot = assigned;
        }
    }
    let mut first_compressed = Vec::new();
    let mut second_compressed_entries = Vec::new();
    let mut next_first = first_compressed_from;
    let mut next_second = second_uncompressed
        .saturating_add(number(xref_objects)?)
        .saturating_add(1);
    for (position, item) in sequence.iter().enumerate() {
        let Item::Carrier(members) = item else {
            continue;
        };
        let carrier = numbers.get(position).copied().unwrap_or(0);
        for (at, member) in members.iter().enumerate() {
            let (next, entries) = if position < first_group {
                (&mut next_first, &mut first_compressed)
            } else {
                (&mut next_second, &mut second_compressed_entries)
            };
            if let Some(slot) = number_of.get_mut(*member) {
                *slot = *next;
            }
            *next = next.saturating_add(1);
            entries.push((carrier, u16::try_from(at).unwrap_or(u16::MAX)));
        }
    }
    Ok(Numbering {
        numbers,
        number_of,
        second_group,
        second_uncompressed,
        first_compressed,
        second_compressed: second_compressed_entries,
        hint_number,
    })
}

/// Renders every item under its final number, encrypted where the file is, and answers them with
/// §14.4's changing identifier: a digest of every object as written.
fn render(
    assembly: &Assembly<'_>,
    graph: &Graph,
    sequence: &[Item],
    numbering: &Numbering,
    level: u32,
    mut protected: Option<&mut Protected<'_>>,
    tally: &mut Written,
) -> Result<(Vec<Rendered>, [u8; 16]), LinearizeError> {
    let mut rendered = Vec::with_capacity(sequence.len());
    let mut digest = <md5::Md5 as md5::Digest>::new();
    for (position, item) in sequence.iter().enumerate() {
        let number = numbering.numbers.get(position).copied().unwrap_or(0);
        let id = ObjectId::new(number, 0);
        let object = match item {
            Item::Object(index) => {
                let object = graph.objects.get(*index).cloned().unwrap_or(Object::Null);
                // §7.6.2 over the object's own strings and streams, under its final number, and
                // before the references are renumbered: the handler reads a stream's `/Type` and
                // `/Filter`, and which stream is the document's metadata, through the assembly,
                // whose numbering the object still states and whose object `i + 1` is the graph's
                // `i`.
                let object = match protected.as_deref_mut() {
                    Some(handler) => {
                        let id = Numbered {
                            // not a repair: past `u32` the assembly refused the object.
                            held: ObjectId::new(
                                u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX),
                                0,
                            ),
                            written: id,
                        };
                        handler.value(assembly, id, &object, 0, tally)?
                    }
                    None => object,
                };
                remap(&object, &numbering.number_of, 0, tally)
            }
            Item::Carrier(members) => carrier(
                members,
                id,
                graph,
                &numbering.number_of,
                level,
                protected.as_deref_mut(),
                tally,
            )?,
            Item::Encrypt => protected.as_deref().map_or(Object::Null, |handler| {
                Object::Dictionary(handler.dictionary.clone())
            }),
        };
        let item = rendered_of(&object, number, tally)?;
        <md5::Md5 as md5::Digest>::update(&mut digest, &item.head);
        if let Some(data) = &item.data {
            <md5::Md5 as md5::Digest>::update(&mut digest, data);
        }
        <md5::Md5 as md5::Digest>::update(&mut digest, item.tail);
        rendered.push(item);
    }
    let identifier: [u8; 16] = <md5::Md5 as md5::Digest>::finalize(digest).into();
    Ok((rendered, identifier))
}

/// §F.4.2's entry for one page: its section, where its content streams are in it (Table F.4 item
/// 6), and its shared object references (items 8 to 10).
fn page_entry(
    placement: &Placement,
    sequence: &[Item],
    entries: &Entries,
    at: usize,
    span: Span,
    own_page: bool,
) -> PageEntry {
    // A content stream is a stream, and so never in a carrier; an indirect `/Contents` array
    // may be, and then it is not where item 6 points.
    let contents = placement.contents.get(at).and_then(|objects| {
        let positions: Vec<usize> = objects
            .iter()
            .filter_map(|index| {
                let position = entries.position_of.get(*index).copied()?;
                matches!(sequence.get(position), Some(Item::Object(held)) if held == index)
                    .then_some(position)
            })
            .collect();
        let inside = !positions.is_empty()
            && positions
                .iter()
                .all(|position| *position >= span.start && *position < span.end());
        inside.then(|| {
            let low = positions.iter().copied().min().unwrap_or(span.start);
            let high = positions.iter().copied().max().unwrap_or(span.start);
            (low, high)
        })
    });
    // One reference per shared object group, at the earliest stage any of its objects was
    // reached: several compressed objects are one group where one carrier holds them.
    let mut shared: Vec<(u64, u64)> = Vec::new();
    let mut slot_of: BTreeMap<u64, usize> = BTreeMap::new();
    if !own_page && let Some(closure) = placement.closures.get(at) {
        for (index, stage) in closure {
            let Some(id) = entries.entry_of(*index) else {
                continue;
            };
            if let Some((_, numerator)) = slot_of.get(&id).and_then(|slot| shared.get_mut(*slot)) {
                *numerator = (*numerator).min(stage.numerator());
            } else {
                slot_of.insert(id, shared.len());
                shared.push((id, stage.numerator()));
            }
        }
    }
    PageEntry {
        span,
        contents,
        shared,
    }
}

/// §F.4.6's identifiers for each extended generic table: every shared object a group's objects or
/// its roots refer to directly.
fn extended_identifiers(
    groups: &mut [Group],
    graph: &Graph,
    placement: &Placement,
    sequence: &[Item],
    entries: &Entries,
) {
    for group in groups {
        if !group.category.extended() {
            continue;
        }
        let mut ids = BTreeSet::new();
        let roots = placement
            .roots
            .iter()
            .filter(|(category, _)| *category == group.category)
            .flat_map(|(_, roots)| roots.iter().copied());
        let members = sequence
            .get(group.span.start..group.span.end())
            .unwrap_or_default()
            .iter()
            .flat_map(|item| item.members().iter().copied());
        for object in roots.chain(members) {
            if let Some(id) = entries.entry_of(object) {
                ids.insert(id);
            }
            for edge in graph.edges.get(object).map_or(&[][..], Vec::as_slice) {
                if let Some(id) = entries.entry_of(edge.to) {
                    ids.insert(id);
                }
            }
        }
        group.shared = ids.into_iter().collect();
    }
}

/// One §7.5.7 object stream holding `members`, in the file's numbering, encrypted where the file
/// is.
///
/// Table 16's required entries and nothing else: `/Extends` is optional, and a chain across
/// carriers would be a reference from one part of the file into another that no walk of §F.3.7
/// should have to follow. Its members are *not* encrypted one by one — §7.6.2's third exception
/// is "\[a]ny strings that are inside streams such as content streams and compressed object
/// streams, which themselves are encrypted" — so encrypting the carrier is the whole of it.
fn carrier(
    members: &[usize],
    id: ObjectId,
    graph: &Graph,
    number_of: &[u32],
    level: u32,
    protected: Option<&mut Protected<'_>>,
    tally: &mut Written,
) -> Result<Object, LinearizeError> {
    // §7.5.7: "N pairs of integers separated by white-space, where the first integer in each pair
    // shall represent the object number of a compressed object and the second integer shall
    // represent the byte offset in the decoded stream of that object, relative to the first
    // object stored in the object stream".
    let mut head = String::new();
    let mut payload = Vec::new();
    for member in members {
        let object = graph.objects.get(*member).cloned().unwrap_or(Object::Null);
        let number = number_of.get(*member).copied().unwrap_or(0);
        let _ = write!(head, "{number} {} ", payload.len());
        write::object(&remap(&object, number_of, 0, tally), &mut payload)?;
        payload.push(b'\n');
    }
    head.push('\n');
    let first = head.len();
    let mut data = head.into_bytes();
    data.extend_from_slice(&payload);
    let encoded = deflate(&data, level).ok_or_else(|| {
        SerializeError::Write(std::io::Error::other(
            "an object stream's payload could not be deflated",
        ))
    })?;
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"ObjStm"[..])),
    );
    dict.insert(
        Name::new(&b"N"[..]),
        Object::Integer(i64::try_from(members.len()).unwrap_or(i64::MAX)),
    );
    dict.insert(
        Name::new(&b"First"[..]),
        Object::Integer(i64::try_from(first).unwrap_or(i64::MAX)),
    );
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    Ok(match protected {
        Some(handler) => handler.carrier(id, dict, &encoded)?,
        None => Object::Stream(Arc::new(Stream {
            dict,
            data: encoded.into(),
            decryption_failed: false,
        })),
    })
}

/// One object as it will be written, already in the file's numbering.
fn rendered_of(object: &Object, number: u32, tally: &mut Written) -> Result<Rendered, NonFinite> {
    let mut head = Vec::new();
    let _ = writeln!(Text(&mut head), "{number} 0 obj");
    match object {
        Object::Stream(stream) => {
            let mut dict = stream.dict.clone();
            let actual = i64::try_from(stream.data.len()).unwrap_or(i64::MAX);
            if dict.get("Length").and_then(Object::as_integer) != Some(actual) {
                tally.relengthed = tally.relengthed.saturating_add(1);
            }
            dict.insert(Name::new(&b"Length"[..]), Object::Integer(actual));
            write::object(&Object::Dictionary(dict), &mut head)?;
            head.extend_from_slice(b"\nstream\n");
            Ok(Rendered {
                head,
                data: Some(stream.data.clone()),
                tail: b"\nendstream\nendobj\n",
            })
        }
        other => {
            write::object(other, &mut head)?;
            Ok(Rendered {
                head,
                data: None,
                tail: b"\nendobj\n",
            })
        }
    }
}

/// A value with every reference mapped from the assembly's numbering to the file's.
///
/// A reference to a number the assembly does not hold becomes §7.3.10's null, and a dictionary
/// entry that became null is dropped under §7.3.7 — the serializer's own two rules, applied once
/// more because the assembly's numbering is not the file's.
fn remap(value: &Object, number_of: &[u32], depth: usize, tally: &mut Written) -> Object {
    if depth >= MAX_VALUE_DEPTH {
        return Object::Null;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Reference(id) => {
            if let Some(number) = usize::try_from(id.number)
                .ok()
                .and_then(|number| number.checked_sub(1))
                .and_then(|index| number_of.get(index))
            {
                Object::Reference(ObjectId::new(*number, 0))
            } else {
                tally.dangling = tally.dangling.saturating_add(1);
                Object::Null
            }
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .map(|item| remap(item, number_of, deeper, tally))
                .collect(),
        ),
        Object::Dictionary(dict) => Object::Dictionary(remap_dict(dict, number_of, deeper, tally)),
        Object::Stream(stream) => Object::Stream(Arc::new(Stream {
            dict: remap_dict(&stream.dict, number_of, deeper, tally),
            data: stream.data.clone(),
            decryption_failed: stream.decryption_failed,
        })),
        other => other.clone(),
    }
}

/// [`remap`] over a dictionary's values.
fn remap_dict(
    dict: &Dictionary,
    number_of: &[u32],
    depth: usize,
    tally: &mut Written,
) -> Dictionary {
    let mut out = Dictionary::new();
    for (key, value) in dict.iter() {
        let value = remap(value, number_of, depth, tally);
        if !matches!(value, Object::Null) {
            out.insert(key.clone(), value);
        }
    }
    out
}

/// The parts whose lengths move every offset, rendered for one layout.
#[derive(Debug)]
struct Variable {
    /// Part 2.
    parameters: Vec<u8>,
    /// Part 3.
    first_xref: Vec<u8>,
    /// Part 5.
    hints: Vec<u8>,
    /// Part 11.
    main_xref: Vec<u8>,
    /// Which Table F.2 keys part 5 states.
    tables: Vec<&'static str>,
}

/// Lays the file out to a fixed point, then writes it.
fn write_out<W: Write>(
    layout: &Layout,
    version: Version,
    protected: Option<&Protected<'_>>,
    tally: &mut Written,
    out: &mut W,
) -> Result<Linearized, LinearizeError> {
    let head = header(version);
    let head_len = u64::try_from(head.len()).unwrap_or(u64::MAX);
    let mut lengths = (0u64, 0u64, 0u64);
    let mut settled = None;
    for _ in 0..MAX_LAYOUT_PASSES {
        let parts = variable_parts(layout, head_len, lengths, protected)?;
        let now = (
            u64::try_from(parts.parameters.len()).unwrap_or(u64::MAX),
            u64::try_from(parts.first_xref.len()).unwrap_or(u64::MAX),
            u64::try_from(parts.hints.len()).unwrap_or(u64::MAX),
        );
        if now == lengths {
            settled = Some(parts);
            break;
        }
        lengths = now;
    }
    let parts = settled.ok_or(LinearizeError::Unsettled)?;
    let end = head_len.saturating_add(lengths.0);
    if end > PARAMETERS_WITHIN {
        return Err(LinearizeError::ParametersTooLate { end });
    }

    let mut written: u64 = 0;
    let mut put = |bytes: &[u8], out: &mut W| -> Result<(), SerializeError> {
        out.write_all(bytes)?;
        written = written.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        Ok(())
    };
    put(&head, out)?;
    put(&parts.parameters, out)?;
    put(&parts.first_xref, out)?;
    put(&parts.hints, out)?;
    for item in &layout.rendered {
        put(&item.head, out)?;
        if let Some(data) = &item.data {
            put(data, out)?;
        }
        put(item.tail, out)?;
    }
    put(&parts.main_xref, out)?;

    tally.bytes = written;
    tally.objects = layout.hint_number;
    Ok(Linearized {
        written: *tally,
        hint_tables: parts.tables,
        shared_objects: layout.shared.count,
    })
}

/// Every offset of the file, given the three variable lengths.
#[derive(Debug)]
struct Offsets {
    /// Part 2.
    parameters: u64,
    /// Part 3.
    first_xref: u64,
    /// Part 5.
    hints: u64,
    /// Part 5's length.
    hints_len: u64,
    /// Each item's offset, in the file's order, and one more: where part 11 begins.
    objects: Vec<u64>,
}

impl Offsets {
    /// An item's offset, or where part 11 begins past the last.
    fn at(&self, position: usize) -> u64 {
        self.objects
            .get(position)
            .or_else(|| self.objects.last())
            .copied()
            .unwrap_or(0)
    }

    /// A position as a hint table states it: §F.4.1's "as if the primary hint stream itself were
    /// not present".
    fn hinted(&self, position: usize) -> u64 {
        let at = self.at(position);
        if at > self.hints {
            at.saturating_sub(self.hints_len)
        } else {
            at
        }
    }

    /// The bytes from one position to another.
    fn between(&self, from: usize, to: usize) -> u64 {
        self.at(to).saturating_sub(self.at(from))
    }
}

/// One cross-reference section's entries, in object number order, in whichever form it is
/// written.
#[derive(Debug, Clone, Copy)]
enum Row {
    /// Table 18's type 0 head of the free list, object 0.
    Free,
    /// An object at a byte offset.
    At(u64),
    /// A compressed object: its carrier's number and its index in it.
    In(u32, u16),
}

/// A section's rows as §7.5.8.3's binary records.
fn stream_rows(rows: &[Row]) -> Records {
    Records::of(rows.iter().map(|entry| match *entry {
        Row::Free => Record::Free {
            next: 0,
            generation: FREE_FOREVER,
        },
        Row::At(offset) => Record::At {
            offset,
            generation: 0,
        },
        Row::In(stream, index) => Record::In {
            stream,
            index: u32::from(index),
        },
    }))
}

/// One §7.5.8 cross-reference stream: its dictionary stated by the caller, `/Type`, `/W` and
/// `/Length` added, never encrypted — Table 20's `/StmF` excepts "cross-reference streams".
fn cross_reference_stream(
    number: u32,
    mut dict: Dictionary,
    records: &Records,
) -> Result<Vec<u8>, NonFinite> {
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XRef"[..])),
    );
    dict.insert(Name::new(&b"W"[..]), records.widths());
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(records.data.len()).unwrap_or(i64::MAX)),
    );
    let mut bytes = Vec::new();
    let _ = writeln!(Text(&mut bytes), "{number} 0 obj");
    write::object(&Object::Dictionary(dict), &mut bytes)?;
    bytes.extend_from_slice(b"\nstream\n");
    bytes.extend_from_slice(&records.data);
    bytes.extend_from_slice(b"\nendstream\nendobj\n");
    Ok(bytes)
}

/// Parts 2, 3, 5 and 11, for one guess at the lengths of 2, 3 and 5.
#[expect(
    clippy::too_many_lines,
    reason = "the four parts state each other's offsets, so they are rendered from one layout in \
              one place"
)]
fn variable_parts(
    layout: &Layout,
    head_len: u64,
    (parameters_len, first_xref_len, hints_len): (u64, u64, u64),
    protected: Option<&Protected<'_>>,
) -> Result<Variable, LinearizeError> {
    let parameters = head_len;
    let first_xref = parameters.saturating_add(parameters_len);
    let hints = first_xref.saturating_add(first_xref_len);
    let mut objects = Vec::with_capacity(layout.rendered.len().saturating_add(1));
    let mut at = hints.saturating_add(hints_len);
    for item in &layout.rendered {
        objects.push(at);
        at = at.saturating_add(item.len());
    }
    objects.push(at);
    let offsets = Offsets {
        parameters,
        first_xref,
        hints,
        hints_len,
        objects,
    };
    let main_at = offsets.at(layout.rendered.len());
    let streams_form = layout.form == Form::Stream;

    // Part 11: §F.3.11's main section. "It consists of a single cross-reference subsection,
    // beginning at object number 0. The first entry (for object number 0) shall be a free entry.
    // The remaining entries are for in-use objects, which shall be numbered consecutively,
    // starting at 1." In a cross-reference stream the same rows are Table 18's records, "with the
    // appropriate syntactic changes", and the stream's own entry is among them.
    let size = u64::from(layout.second_group).saturating_add(1);
    let mut main_rows = vec![Row::Free];
    for position in layout.first_group..layout.rendered.len() {
        main_rows.push(Row::At(offsets.at(position)));
    }
    if streams_form {
        main_rows.push(Row::At(main_at));
    }
    main_rows.extend(
        layout
            .second_compressed
            .iter()
            .map(|(carrier, index)| Row::In(*carrier, *index)),
    );
    // "The main trailer has no Prev entry and should not contain any entries other than Size."
    // And §F.3.11: "The startxref line shall give the offset of the first-page cross-reference
    // table in the PDF file."
    let (main_xref, main_cross_reference) = if streams_form {
        let mut dict = Dictionary::new();
        dict.insert(
            Name::new(&b"Size"[..]),
            Object::Integer(i64::try_from(size).unwrap_or(i64::MAX)),
        );
        let mut bytes = cross_reference_stream(
            layout.second_uncompressed.saturating_add(1),
            dict,
            &stream_rows(&main_rows),
        )?;
        let _ = write!(Text(&mut bytes), "startxref\n{first_xref}\n%%EOF\n");
        // Table F.1's `/T`: "Documents that use cross-reference streams exclusively …, this entry
        // shall represent the offset of the main cross-reference stream object in the PDF file."
        (bytes, main_at)
    } else {
        let mut main = String::new();
        let _ = write!(main, "xref\n0 {size}\n");
        // Table F.1's `/T`: "the offset of the white-space character preceding the first entry of
        // the main cross-reference table (the entry for object number 0)" — the end of line above.
        let main_first_entry = main_at
            .saturating_add(u64::try_from(main.len()).unwrap_or(u64::MAX))
            .saturating_sub(1);
        let _ = writeln!(main, "{:010} {FREE_FOREVER:05} f ", 0);
        for entry in main_rows.iter().skip(1) {
            if let Row::At(offset) = entry {
                table_entry(&mut main, *offset)?;
            }
        }
        let _ = write!(
            main,
            "trailer\n<< /Size {size} >>\nstartxref\n{first_xref}\n%%EOF\n"
        );
        (main.into_bytes(), main_first_entry)
    };
    let length = main_at.saturating_add(u64::try_from(main_xref.len()).unwrap_or(u64::MAX));

    // Part 5. Encrypted like any other stream where the file is (§7.6.2 excepts none that fits
    // it), and the positions Table F.2's keys state are "relative to the beginning of the stream
    // data (after decoding filters, if any, are applied)" — of the plaintext.
    let (data, tables) = hint_data(layout, &offsets)?;
    let hint_id = ObjectId::new(layout.hint_number, 0);
    let body = match (protected, layout.hint_iv) {
        (Some(handler), Some(iv)) => handler.stream_with_iv(hint_id, iv, &data.bytes)?,
        _ => data.bytes.clone(),
    };
    let mut stream_dict = Dictionary::new();
    stream_dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(body.len()).unwrap_or(i64::MAX)),
    );
    for (key, offset) in &data.positions {
        stream_dict.insert(
            Name::new(key.as_bytes()),
            Object::Integer(i64::try_from(*offset).unwrap_or(i64::MAX)),
        );
    }
    let mut hint_bytes = Vec::new();
    let _ = writeln!(Text(&mut hint_bytes), "{} 0 obj", layout.hint_number);
    write::object(&Object::Dictionary(stream_dict), &mut hint_bytes)?;
    hint_bytes.extend_from_slice(b"\nstream\n");
    hint_bytes.extend_from_slice(&body);
    hint_bytes.extend_from_slice(b"\nendstream\nendobj\n");

    // Part 2: Table F.1, every value direct.
    let end_of_first_page = offsets.at(layout.first_page.end());
    let parameters_number = layout.second_group.saturating_add(1);
    let mut text = format!(
        "{parameters_number} 0 obj\n<< /Linearized 1 /L {length} /H [ {hints} {hints_len} ] /O {} \
         /E {end_of_first_page} /N {} /T {main_cross_reference}",
        layout.first_page_object, layout.page_count,
    );
    if layout.first_page_number != 0 {
        let _ = write!(text, " /P {}", layout.first_page_number);
    }
    text.push_str(" >>\nendobj\n");
    let parameters_bytes = text.into_bytes();

    // Part 3: §F.3.4's first-page section — "a single cross-reference subsection that has no free
    // entries", the parameter dictionary at its beginning and the hint stream at its end; a
    // first-page cross-reference stream is the object after the parameter dictionary, and states
    // its own entry.
    let first_count = u64::from(layout.hint_number.saturating_sub(layout.second_group));
    let mut first_rows = vec![Row::At(offsets.parameters)];
    if streams_form {
        first_rows.push(Row::At(offsets.first_xref));
    }
    for position in 0..layout.first_group {
        first_rows.push(Row::At(offsets.at(position)));
    }
    first_rows.extend(
        layout
            .first_compressed
            .iter()
            .map(|(carrier, index)| Row::In(*carrier, *index)),
    );
    first_rows.push(Row::At(offsets.hints));
    // "The first-page trailer shall contain valid Size and Root entries, as well as any other
    // entries needed to display the document. The Size value shall be the combined number of
    // entries in both the first-page cross-reference table and the main cross-reference table."
    // And "[t]he trailer's Prev entry shall give the offset of the main cross-reference table".
    let mut trailer = Dictionary::new();
    trailer.insert(
        Name::new(&b"Size"[..]),
        Object::Integer(i64::try_from(size.saturating_add(first_count)).unwrap_or(i64::MAX)),
    );
    trailer.insert(
        Name::new(&b"Prev"[..]),
        Object::Integer(i64::try_from(main_at).unwrap_or(i64::MAX)),
    );
    trailer.insert(
        Name::new(&b"Root"[..]),
        Object::Reference(ObjectId::new(layout.root, 0)),
    );
    if let Some(info) = layout.info {
        trailer.insert(
            Name::new(&b"Info"[..]),
            Object::Reference(ObjectId::new(info, 0)),
        );
    }
    // §F.3.5's part 4 holds the dictionary; the trailer names it, as Table 15 has every
    // encrypted file's trailer do.
    if let Some(encrypt) = layout.encrypt {
        trailer.insert(
            Name::new(&b"Encrypt"[..]),
            Object::Reference(ObjectId::new(encrypt, 0)),
        );
    }
    // §14.4: "When a PDF file is first written, both identifiers shall be set to the same value."
    // A document rewritten keeps its permanent first element instead, which "shall not change
    // when the PDF file is updated" (`serialize`'s `identify`, ADR 3971). Direct and in the
    // clear, which Table 15 requires of an encrypted file: "If there is an Encrypt entry, this
    // array and the two byte-strings shall be direct objects and shall be unencrypted."
    let identifier = Object::String(layout.identifier.to_vec().into());
    let permanent = layout.permanent.as_ref().map_or_else(
        || identifier.clone(),
        |first| Object::String(first.clone().into()),
    );
    trailer.insert(
        Name::new(&b"ID"[..]),
        Object::Array(vec![permanent, identifier].into()),
    );
    let first_bytes = if streams_form {
        trailer.insert(
            Name::new(&b"Index"[..]),
            Object::Array(
                vec![
                    Object::Integer(i64::from(parameters_number)),
                    Object::Integer(i64::try_from(first_count).unwrap_or(i64::MAX)),
                ]
                .into(),
            ),
        );
        cross_reference_stream(
            parameters_number.saturating_add(1),
            trailer,
            &stream_rows(&first_rows),
        )?
    } else {
        let mut table = String::new();
        let _ = write!(table, "xref\n{parameters_number} {first_count}\n");
        for entry in &first_rows {
            if let Row::At(offset) = entry {
                table_entry(&mut table, *offset)?;
            }
        }
        let mut bytes = table.into_bytes();
        bytes.extend_from_slice(b"trailer\n");
        write::object(&Object::Dictionary(trailer), &mut bytes)?;
        bytes.push(b'\n');
        bytes
    };

    Ok(Variable {
        parameters: parameters_bytes,
        first_xref: first_bytes,
        hints: hint_bytes,
        main_xref,
        tables,
    })
}

/// One §7.5.4 entry: "exactly 20 bytes long".
fn table_entry(text: &mut String, offset: u64) -> Result<(), SerializeError> {
    if offset > MAX_TABLE_OFFSET {
        return Err(SerializeError::OffsetTooLarge { offset });
    }
    let _ = writeln!(text, "{offset:010} 00000 n ");
    Ok(())
}

/// The hint stream's data and the dictionary positions of each table.
#[derive(Debug, Default)]
struct HintData {
    /// The decoded stream.
    bytes: Vec<u8>,
    /// Table F.2's keys and where each table begins.
    positions: Vec<(&'static str, u64)>,
}

/// The number of bits needed to represent `value`: zero for zero.
fn bits(value: u64) -> u32 {
    u64::BITS.saturating_sub(value.leading_zeros())
}

/// A bit stream, "high-order bit first" (§F.4.1).
#[derive(Debug, Default)]
struct BitWriter {
    /// Finished bytes.
    bytes: Vec<u8>,
    /// The byte being filled.
    current: u8,
    /// How many of its bits are filled.
    filled: u32,
    /// The first value a 32-bit item could not hold.
    past_a_word: Option<u64>,
}

impl BitWriter {
    /// Appends an item its table gives 32 bits, and keeps a value they do not hold for
    /// [`LinearizeError::PastAHint`].
    fn word(&mut self, value: u64) {
        if value > u64::from(u32::MAX) {
            self.past_a_word.get_or_insert(value);
        }
        self.put(value, u32::BITS);
    }

    /// Appends the low `width` bits of `value`, high-order first.
    fn put(&mut self, value: u64, width: u32) {
        for bit in (0..width.min(64)).rev() {
            let one = u8::from((value >> bit) & 1 == 1);
            self.current = (self.current << 1) | one;
            self.filled = self.filled.saturating_add(1);
            if self.filled == 8 {
                self.bytes.push(self.current);
                self.current = 0;
                self.filled = 0;
            }
        }
    }

    /// Pads to a byte boundary with zero bits: after every item's run of fields, and so at every
    /// table's end — [`hint_data`]'s reading of §F.4.1, ADR 1328.
    fn align(&mut self) {
        if self.filled > 0 {
            let shift = 8u32.saturating_sub(self.filled);
            self.bytes.push(self.current << shift);
            self.current = 0;
            self.filled = 0;
        }
    }

    /// Where the next byte-aligned table begins.
    fn position(&self) -> u64 {
        u64::try_from(self.bytes.len()).unwrap_or(u64::MAX)
    }
}

/// The least of some values and the bits their spread needs.
fn spread(values: impl Iterator<Item = u64> + Clone) -> (u64, u32) {
    let least = values.clone().min().unwrap_or(0);
    let greatest = values.max().unwrap_or(0);
    (least, bits(greatest.saturating_sub(least)))
}

/// Every hint table, in the order Table F.2 lists them, page offset first.
#[expect(
    clippy::too_many_lines,
    reason = "F.4.2 to F.4.7 are nine tables written one after another into one bit stream, each \
              aligned where the last ended; one function per table would pass the same writer \
              and layout through nine signatures"
)]
fn hint_data(
    layout: &Layout,
    offsets: &Offsets,
) -> Result<(HintData, Vec<&'static str>), LinearizeError> {
    let mut w = BitWriter::default();
    let mut data = HintData::default();
    let length = |span: Span| offsets.between(span.start, span.end());
    let width = layout.identifier_bits;

    // §F.4.2, Table F.3 and Table F.4. "Additionally, there is a required page offset hint table,
    // which shall be the first table in the stream and shall start at offset 0".
    let entries = &layout.pages;
    let (least_objects, objects_bits) = spread(
        entries
            .iter()
            .map(|page| u64::try_from(page.span.count).unwrap_or(u64::MAX)),
    );
    let (least_length, length_bits) = spread(entries.iter().map(|page| length(page.span)));
    let content = |page: &PageEntry| -> (u64, u64) {
        page.contents.map_or((0, 0), |(low, high)| {
            (
                offsets.between(page.span.start, low),
                offsets.between(low, high.saturating_add(1)),
            )
        })
    };
    let (least_offset, offset_bits) = spread(entries.iter().map(|page| content(page).0));
    let (least_content, content_bits) = spread(entries.iter().map(|page| content(page).1));
    let most_shared = entries
        .iter()
        .map(|page| u64::try_from(page.shared.len()).unwrap_or(u64::MAX))
        .max()
        .unwrap_or(0);
    let most_numerator = entries
        .iter()
        .flat_map(|page| page.shared.iter().map(|(_, numerator)| *numerator))
        .max()
        .unwrap_or(0);
    let shared_bits = bits(most_shared);
    let numerator_bits = bits(most_numerator);
    w.word(least_objects); // 1
    w.word(offsets.hinted(layout.first_page.start)); // 2
    w.put(u64::from(objects_bits), 16); // 3
    w.word(least_length); // 4
    w.put(u64::from(length_bits), 16); // 5
    w.word(least_offset); // 6
    w.put(u64::from(offset_bits), 16); // 7
    w.word(least_content); // 8
    w.put(u64::from(content_bits), 16); // 9
    w.put(u64::from(shared_bits), 16); // 10
    w.put(u64::from(width), 16); // 11
    w.put(u64::from(numerator_bits), 16); // 12
    w.put(DENOMINATOR, 16); // 13
    // "The order of items making up the per-page entries shall be as follows" — item by item
    // across every page, each item's run of fields padded to a byte before the next begins. The
    // header's widths are all whole bytes, so the header is a run that ends on one already.
    for page in entries {
        let objects = u64::try_from(page.span.count).unwrap_or(u64::MAX);
        w.put(objects.saturating_sub(least_objects), objects_bits);
    }
    w.align();
    for page in entries {
        w.put(length(page.span).saturating_sub(least_length), length_bits);
    }
    w.align();
    for page in entries {
        w.put(
            u64::try_from(page.shared.len()).unwrap_or(u64::MAX),
            shared_bits,
        );
    }
    w.align();
    for page in entries {
        for (id, _) in &page.shared {
            w.put(*id, width);
        }
    }
    w.align();
    for page in entries {
        for (_, numerator) in &page.shared {
            w.put(*numerator, numerator_bits);
        }
    }
    w.align();
    for page in entries {
        w.put(content(page).0.saturating_sub(least_offset), offset_bits);
    }
    w.align();
    for page in entries {
        w.put(content(page).1.saturating_sub(least_content), content_bits);
    }
    w.align();

    // §F.4.3, Table F.5 and Table F.6.
    data.positions.push(("S", w.position()));
    let mut groups: Vec<Span> = vec![layout.first_private];
    for position in layout.first_shared.start..layout.first_shared.end() {
        groups.push(Span {
            start: position,
            count: 1,
        });
    }
    let first_page_entries = groups.len();
    for position in layout.shared.start..layout.shared.end() {
        groups.push(Span {
            start: position,
            count: 1,
        });
    }
    let (least_group, group_bits) = spread(groups.iter().map(|span| length(*span)));
    let most_objects = groups
        .iter()
        .map(|span| u64::try_from(span.count).unwrap_or(u64::MAX))
        .max()
        .unwrap_or(0);
    let count_bits = bits(most_objects);
    w.word(u64::from(layout.numbers_at(layout.shared.start))); // 1
    w.word(offsets.hinted(layout.shared.start)); // 2
    w.word(u64::try_from(first_page_entries).unwrap_or(u64::MAX)); // 3
    w.word(u64::try_from(groups.len()).unwrap_or(u64::MAX)); // 4
    w.put(u64::from(count_bits), 16); // 5
    w.word(least_group); // 6
    w.put(u64::from(group_bits), 16); // 7
    for span in &groups {
        w.put(length(*span).saturating_sub(least_group), group_bits);
    }
    w.align();
    // Item 2, the signature flag: no signature is written, because item 3 is "a 16-byte MD5 hash
    // that uniquely identifies the resource", and deciding which resources are the same resource
    // is a claim about content.
    for _ in &groups {
        w.put(0, 1);
    }
    w.align();
    for span in &groups {
        let objects = u64::try_from(span.count).unwrap_or(u64::MAX);
        w.put(objects.saturating_sub(1), count_bits);
    }
    w.align();

    // §F.4.4, Table F.7 and Table F.8: "( Required only if thumbnail images exist )".
    if let Some(thumbnails) = &layout.thumbnails {
        data.positions.push(("T", w.position()));
        let images = &thumbnails.images;
        let mut gaps = Vec::new();
        let mut previous: Option<usize> = None;
        for (page, _) in images {
            let gap = match previous {
                None => *page,
                Some(before) => page.saturating_sub(before).saturating_sub(1),
            };
            gaps.push(u64::try_from(gap).unwrap_or(u64::MAX));
            previous = Some(*page);
        }
        let gap_bits = bits(gaps.iter().copied().max().unwrap_or(0));
        let (least_len, len_bits) = spread(images.iter().map(|(_, span)| length(*span)));
        let (least_count, count_bits) = spread(
            images
                .iter()
                .map(|(_, span)| u64::try_from(span.count).unwrap_or(u64::MAX)),
        );
        let first = images
            .first()
            .map_or(thumbnails.shared.start, |(_, span)| span.start);
        w.word(u64::from(layout.numbers_at(first))); // 1
        w.word(offsets.hinted(first)); // 2
        w.word(u64::try_from(images.len()).unwrap_or(u64::MAX)); // 3
        w.put(u64::from(gap_bits), 16); // 4
        w.word(least_len); // 5
        w.put(u64::from(len_bits), 16); // 6
        w.word(least_count); // 7
        w.put(u64::from(count_bits), 16); // 8
        w.word(u64::from(layout.numbers_at(thumbnails.shared.start))); // 9
        w.word(offsets.hinted(thumbnails.shared.start)); // 10
        w.word(u64::try_from(thumbnails.shared.count).unwrap_or(u64::MAX)); // 11
        w.word(length(thumbnails.shared)); // 12
        for gap in &gaps {
            w.put(*gap, gap_bits);
        }
        w.align();
        for (_, span) in images {
            let objects = u64::try_from(span.count).unwrap_or(u64::MAX);
            w.put(objects.saturating_sub(least_count), count_bits);
        }
        w.align();
        for (_, span) in images {
            w.put(length(*span).saturating_sub(least_len), len_bits);
        }
        w.align();
    }

    // §F.4.5 and §F.4.6, in Table F.2's order of keys.
    for key in ["O", "A", "E", "V", "I", "C", "L", "R"] {
        let Some(group) = layout
            .groups
            .iter()
            .find(|group| group.category.key() == key)
        else {
            continue;
        };
        // Table F.2 states no condition on `/L` — "( PDF 1.3 ) Page label hint table" — so it is
        // the one table here that is not required, and it is written only where there is a group
        // of objects for it to find: a `/PageLabels` stated directly in the catalog has none.
        if group.category == Category::Labels && group.span.count == 0 {
            continue;
        }
        data.positions.push((group.category.key(), w.position()));
        w.word(u64::from(layout.numbers_at(group.span.start))); // 1
        w.word(offsets.hinted(group.span.start)); // 2
        w.word(u64::try_from(group.span.count).unwrap_or(u64::MAX)); // 3
        w.word(length(group.span)); // 4
        if group.category.extended() {
            w.word(u64::try_from(group.shared.len()).unwrap_or(u64::MAX)); // 5
            w.put(u64::from(width), 16); // 6
            for id in &group.shared {
                w.put(*id, width); // 7 …
            }
        }
        w.align();
    }

    // §F.4.7, Table F.11 and Table F.12: "( Required only if embedded file streams exist )".
    if !layout.embedded.is_empty() {
        data.positions.push(("B", w.position()));
        let groups = &layout.embedded;
        let number_bits = bits(
            groups
                .iter()
                .map(|(_, span)| u64::from(layout.numbers_at(span.start)))
                .max()
                .unwrap_or(0),
        );
        let objects_bits = bits(
            groups
                .iter()
                .map(|(_, span)| u64::try_from(span.count).unwrap_or(u64::MAX))
                .max()
                .unwrap_or(0),
        );
        let length_bits = bits(
            groups
                .iter()
                .map(|(_, span)| length(*span))
                .max()
                .unwrap_or(0),
        );
        let first = groups.first().map_or(0, |(_, span)| span.start);
        w.word(u64::from(layout.numbers_at(first))); // 1
        w.word(offsets.hinted(first)); // 2
        w.word(u64::try_from(groups.len()).unwrap_or(u64::MAX)); // 3
        w.put(u64::from(number_bits), 16); // 4
        w.put(u64::from(objects_bits), 16); // 5
        w.put(u64::from(length_bits), 16); // 6
        w.put(0, 16); // 7: no group states a shared object reference
        for (_, span) in groups {
            w.put(u64::from(layout.numbers_at(span.start)), number_bits);
        }
        w.align();
        for (_, span) in groups {
            w.put(u64::try_from(span.count).unwrap_or(u64::MAX), objects_bits);
        }
        w.align();
        for (_, span) in groups {
            w.put(length(*span), length_bits);
        }
        // Items 4 and 5 are zero bits wide, because header item 7 is 0.
        w.align();
    }

    let tables = data.positions.iter().map(|(key, _)| *key).collect();
    if let Some(value) = w.past_a_word {
        return Err(LinearizeError::PastAHint { value });
    }
    data.bytes = w.bytes;
    Ok((data, tables))
}

impl Layout {
    /// The final number of the object at a position, or of the object after the last where the
    /// position is past the end — an empty group is stated where it would begin.
    fn numbers_at(&self, position: usize) -> u32 {
        self.numbers.get(position).copied().unwrap_or_else(|| {
            // Past the last item: the next number the second group's items would have used.
            self.second_uncompressed.saturating_add(1)
        })
    }
}

/// A `fmt::Write` over a byte vector.
struct Text<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for Text<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        BitWriter, Form, Layout, LinearizeError, Offsets, PageEntry, Row, Span, bits, graph_of,
        hint_data, place, push_down, stream_rows,
    };
    use crate::object::{Dictionary, Name, Object, ObjectId, Stream};

    /// A dictionary of `entries`.
    fn dict(entries: Vec<(&str, Object)>) -> Dictionary {
        let mut out = Dictionary::new();
        for (key, value) in entries {
            out.insert(Name::new(key.as_bytes()), value);
        }
        out
    }

    /// A reference to object `number`.
    fn to(number: u32) -> Object {
        Object::Reference(ObjectId::new(number, 0))
    }

    /// A stream whose dictionary holds `entries`.
    fn stream(entries: Vec<(&str, Object)>) -> Object {
        Object::Stream(Arc::new(Stream {
            dict: dict(entries),
            data: b"bytes".into(),
            decryption_failed: false,
        }))
    }

    /// ISO 32000-2 §C.4 has cross-reference streams "allow PDF files to be even larger" than a table's
    /// ten digits do, so an object past 4 GiB has a row, and a `/W` that holds it.
    #[test]
    fn a_section_states_an_object_past_four_gibibytes() {
        let records = stream_rows(&[Row::Free, Row::At(0x01_0203_0405), Row::In(6, 7)]);
        assert_eq!(
            records.data,
            [
                0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 1, 0, 0, 0, 1, 2, 3, 4, 5, 0, 0, 2, 0, 0, 0,
                0, 0, 0, 0, 6, 0, 7
            ]
        );
    }

    /// Annex F's 32-bit items hold no location past 4 GiB, and one cut to its low bytes would name
    /// another place in the file: the value is kept for the refusal.
    #[test]
    fn a_hint_past_thirty_two_bits_is_not_cut_to_them() {
        let mut writer = BitWriter::default();
        writer.word(0xFFFF_FFFF);
        assert_eq!(writer.past_a_word, None);
        writer.word(0x1_0000_0005);
        writer.word(0x2_0000_0000);
        assert_eq!(writer.past_a_word, Some(0x1_0000_0005));
    }

    /// Table F.3 item 2 gives "\[t]he location of the first page's page object" 32 bits. A file
    /// whose first page begins past them is refused by that location, and one whose first page
    /// begins at the last value they hold is written with it.
    #[test]
    fn a_first_page_past_a_hint_s_reach_is_refused_and_one_within_it_is_stated() {
        let page = Span { start: 0, count: 1 };
        let layout = Layout {
            rendered: Vec::new(),
            numbers: vec![1],
            first_group: 1,
            second_group: 0,
            second_uncompressed: 0,
            form: Form::Table,
            first_compressed: Vec::new(),
            second_compressed: Vec::new(),
            hint_number: 2,
            encrypt: None,
            hint_iv: None,
            first_page: page,
            first_private: page,
            pages: vec![PageEntry {
                span: page,
                ..PageEntry::default()
            }],
            first_shared: Span::default(),
            shared: Span::default(),
            groups: Vec::new(),
            thumbnails: None,
            embedded: Vec::new(),
            root: 1,
            info: None,
            first_page_object: 1,
            page_count: 1,
            first_page_number: 0,
            identifier: [0; 16],
            permanent: None,
            identifier_bits: 0,
        };
        let from = |first: u64| Offsets {
            parameters: 0,
            first_xref: 0,
            hints: u64::MAX,
            hints_len: 0,
            objects: vec![first, first],
        };
        let within = u64::from(u32::MAX);
        let (data, _) = hint_data(&layout, &from(within)).expect("the last value 32 bits hold");
        assert_eq!(data.bytes.get(4..8), Some([0xFF; 4].as_slice()));

        let past = within.saturating_add(6);
        let refused =
            hint_data(&layout, &from(past)).expect_err("a wrapped location names no page");
        assert!(
            matches!(refused, LinearizeError::PastAHint { value } if value == past),
            "{refused:?}"
        );
    }

    /// §7.7.3.4 gives a page its ancestor's value where its own is absent, and §7.3.7 makes a null
    /// absent: the page keeps the 270 degrees and the crop it was shown with once the node has
    /// lost them, whether it stated an undefined object or a box enclosing no area.
    #[test]
    fn a_page_s_null_attribute_takes_the_ancestor_s_before_the_ancestor_loses_it() {
        let boxed = |edges: [i64; 4]| {
            Object::Array(
                edges
                    .into_iter()
                    .map(Object::Integer)
                    .collect::<Vec<_>>()
                    .into(),
            )
        };
        let mut objects = vec![
            // 1: the node.
            Object::Dictionary(dict(vec![
                ("Kids", Object::Array(vec![to(2)].into())),
                ("Rotate", Object::Integer(270)),
                ("CropBox", boxed([10, 10, 90, 90])),
            ])),
            // 2: its page; 3 is a null and 4 is no object.
            Object::Dictionary(dict(vec![
                ("Parent", to(1)),
                ("Rotate", to(3)),
                ("CropBox", boxed([0, 0, 0, 0])),
                ("MediaBox", to(4)),
            ])),
            Object::Null,
        ];
        push_down(&mut objects, &[1]);
        let stated = |at: usize, key: &str| {
            objects
                .get(at)
                .and_then(Object::as_dict)
                .and_then(|dict| dict.get(key).cloned())
        };
        assert_eq!(stated(1, "Rotate"), Some(Object::Integer(270)));
        assert_eq!(stated(1, "CropBox"), Some(boxed([10, 10, 90, 90])));
        assert_eq!(stated(0, "Rotate"), None);
        assert_eq!(stated(0, "CropBox"), None);
    }

    /// A node's `/Rotate 90.0` is the integer it spells (ADR 9716), so the page under it is turned by
    /// it and states it once the node has lost it.
    #[test]
    fn a_rotation_the_node_writes_as_a_real_is_pushed_down_to_its_page() {
        let mut objects = vec![
            // 1: the node.
            Object::Dictionary(dict(vec![
                ("Kids", Object::Array(vec![to(2)].into())),
                ("Rotate", Object::Real(90.0)),
            ])),
            // 2: its page.
            Object::Dictionary(dict(vec![("Parent", to(1))])),
        ];
        push_down(&mut objects, &[1]);
        let turned = |at: usize| {
            objects
                .get(at)
                .and_then(Object::as_dict)
                .and_then(|dict| dict.get("Rotate").and_then(Object::as_integral))
        };
        assert_eq!((turned(0), turned(1)), (None, Some(90)));
    }

    /// §F.3.10's embedded file streams are the streams a file specification's `/EF` or `/RF`
    /// names (Table 43), reached through an indirect `/EF` dictionary and an indirect related
    /// files array alike; Table 44's optional `/Type` neither makes nor unmakes one (ADR 3242).
    #[test]
    fn an_embedded_file_stream_is_one_ef_or_rf_names_whatever_its_type() {
        let objects = vec![
            // 1: a file specification whose `/EF` is indirect and whose `/RF` holds an
            // indirect related files array.
            Object::Dictionary(dict(vec![
                ("Type", Object::Name(Name::new(&b"Filespec"[..]))),
                ("EF", to(2)),
                ("RF", Object::Dictionary(dict(vec![("F", to(4))]))),
            ])),
            // 2: the `/EF` dictionary.
            Object::Dictionary(dict(vec![("F", to(3))])),
            // 3: an untyped embedded file stream.
            stream(vec![]),
            // 4: §7.11.4.2's related files array: a string, then an embedded file stream.
            Object::Array(vec![Object::String(Arc::from(&b"a.txt"[..])), to(5)].into()),
            // 5: an untyped related file's stream.
            stream(vec![]),
            // 6: a stream stating `/Type /EmbeddedFile` that no file specification names.
            stream(vec![(
                "Type",
                Object::Name(Name::new(&b"EmbeddedFile"[..])),
            )]),
            // 7: an untyped stream nothing names.
            stream(vec![]),
        ];
        let graph = graph_of(objects);
        assert_eq!(
            graph.embedded,
            vec![false, false, true, false, true, false, false],
            "objects 3 and 5 are named by /EF and /RF; 6 states the type and is named by nothing"
        );
    }

    /// §F.3.7's walks of three pages sharing one `/Resources` of four objects enter its five
    /// objects once for the first page and again for each other page: ten re-entries, admitted
    /// at a figure of ten and refused by name at nine (review 2490's N13, ADR 6262).
    #[test]
    fn page_walks_that_share_a_closure_are_charged_for_each_page_after_the_first() {
        let shared = 4_u32;
        let pages = 3_u32;
        // 1 the catalog, 2 the tree, 3 the resources, 4.. the shared states, then the pages.
        let mut objects = vec![
            Object::Dictionary(dict(vec![("Type", name("Catalog")), ("Pages", to(2))])),
            Object::Dictionary(dict(vec![
                ("Type", name("Pages")),
                (
                    "Kids",
                    Object::Array((0..pages).map(|page| to(4 + shared + page)).collect()),
                ),
                ("Count", Object::Integer(i64::from(pages))),
            ])),
            Object::Dictionary(dict(vec![(
                "ExtGState",
                Object::Dictionary(dict(
                    (0..shared)
                        .map(|state| (["G0", "G1", "G2", "G3"][state as usize], to(4 + state)))
                        .collect(),
                )),
            )])),
        ];
        objects.extend(
            (0..shared).map(|_| Object::Dictionary(dict(vec![("LW", Object::Integer(1))]))),
        );
        objects.extend((0..pages).map(|_| {
            Object::Dictionary(dict(vec![
                ("Type", name("Page")),
                ("Parent", to(2)),
                ("Resources", to(3)),
            ]))
        }));
        let count = objects.len();
        let page_indices: Vec<usize> = (count - 3..count).collect();
        let graph = graph_of(objects);
        let dropped = vec![false; count];
        let placed = |allowance| place(&graph, 0, None, &page_indices, 0, &dropped, allowance);
        assert!(placed(10).is_ok(), "ten re-entries are within ten");
        assert!(
            matches!(
                placed(9),
                Err(LinearizeError::PageWalksPastAllowance { limit: 9, .. })
            ),
            "ten re-entries are past nine"
        );
    }

    /// §F.3.10 places "the bead dictionaries with the individual pages": a thread of two beads on
    /// two pages, chained through `/N` and `/V`, files the second page's bead in that page's own
    /// section and not among the first page's shared objects, as the first page's walk would if it
    /// followed `/N` (review 2363's W03, ADR 8710).
    #[test]
    fn a_bead_is_placed_with_the_page_that_holds_it() {
        let rect = || Object::Array(vec![Object::Integer(0); 4].into());
        let bead = |next: u32, page: u32| {
            Object::Dictionary(dict(vec![
                ("Type", name("Bead")),
                ("T", to(3)),
                ("N", to(next)),
                ("V", to(next)),
                ("P", to(page)),
                ("R", rect()),
            ]))
        };
        let page = |beads: u32| {
            Object::Dictionary(dict(vec![
                ("Type", name("Page")),
                ("Parent", to(2)),
                ("B", Object::Array(vec![to(beads)].into())),
            ]))
        };
        // 1 the catalog, 2 the tree, 3 the thread, 4 and 5 the pages, 6 and 7 their beads.
        let objects = vec![
            Object::Dictionary(dict(vec![
                ("Type", name("Catalog")),
                ("Pages", to(2)),
                ("Threads", Object::Array(vec![to(3)].into())),
            ])),
            Object::Dictionary(dict(vec![
                ("Type", name("Pages")),
                ("Kids", Object::Array(vec![to(4), to(5)].into())),
                ("Count", Object::Integer(2)),
            ])),
            Object::Dictionary(dict(vec![("F", to(6))])),
            page(6),
            page(7),
            bead(7, 4),
            bead(6, 5),
        ];
        let graph = graph_of(objects);
        let placed =
            place(&graph, 0, None, &[3, 4], 0, &[false; 7], u64::MAX).expect("two pages place");
        let second_bead = 6;
        assert!(
            !placed.first_shared.contains(&second_bead),
            "the second page's bead is not shared with the first: {:?}",
            placed.first_shared
        );
        assert!(
            placed
                .sections
                .iter()
                .any(|(at, section)| *at == 1 && section.contains(&second_bead)),
            "it is in the second page's own section: {:?}",
            placed.sections
        );
    }

    /// An outline item whose `/Dest` names a page outside the page tree brings neither that page nor
    /// its content stream into the outline's run (review 2363's W04, ADR 8711).
    #[test]
    fn an_outline_destination_outside_the_tree_is_not_the_outline_s() {
        // 1 the catalog, 2 the tree, 3 the page, 4 the outlines, 5 the item, 6 the orphan page,
        // 7 its contents.
        let objects = vec![
            Object::Dictionary(dict(vec![
                ("Type", name("Catalog")),
                ("Pages", to(2)),
                ("Outlines", to(4)),
                ("PageMode", name("UseOutlines")),
            ])),
            Object::Dictionary(dict(vec![
                ("Type", name("Pages")),
                ("Kids", Object::Array(vec![to(3)].into())),
                ("Count", Object::Integer(1)),
            ])),
            Object::Dictionary(dict(vec![("Type", name("Page")), ("Parent", to(2))])),
            Object::Dictionary(dict(vec![
                ("First", to(5)),
                ("Last", to(5)),
                ("Count", Object::Integer(1)),
            ])),
            Object::Dictionary(dict(vec![
                ("Title", Object::String(Arc::from(&b"orphan"[..]))),
                ("Parent", to(4)),
                ("Dest", Object::Array(vec![to(6), name("Fit")].into())),
            ])),
            Object::Dictionary(dict(vec![("Type", name("Page")), ("Contents", to(7))])),
            stream(vec![]),
        ];
        let graph = graph_of(objects);
        let placed =
            place(&graph, 0, None, &[2], 0, &[false; 7], u64::MAX).expect("one page places");
        let outline = placed
            .outline_in_first_page
            .expect("/UseOutlines puts the outline in part 6");
        assert_eq!(
            outline,
            vec![3, 4],
            "the outline dictionary and its item, and nothing else"
        );
    }

    /// A name object.
    fn name(text: &str) -> Object {
        Object::Name(Name::new(text.as_bytes()))
    }

    /// §F.4.1: "this byte stream shall be treated as a bit stream, high-order bit first".
    #[test]
    fn a_bit_stream_is_written_high_order_bit_first_and_padded_with_zero_bits() {
        let mut w = BitWriter::default();
        w.put(0b101, 3);
        w.put(0b1, 1);
        w.put(0b0110, 4);
        w.put(0b11, 2);
        w.align();
        assert_eq!(w.bytes, vec![0b1011_0110, 0b1100_0000]);
    }

    /// Table F.3's "number of bits needed to represent" a value.
    #[test]
    fn the_bits_a_value_needs_are_zero_for_zero() {
        assert_eq!(bits(0), 0);
        assert_eq!(bits(1), 1);
        assert_eq!(bits(2), 2);
        assert_eq!(bits(255), 8);
        assert_eq!(bits(256), 9);
    }
}
