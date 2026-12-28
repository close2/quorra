//! The names, strings and numbers of the file past ISO 19005-2 section 6.1.13's bounds, and the names ISO
//! 19005-2 section 6.1.8 and ISO 19005-4 section 6.1.7 bind to UTF-8, written so that the target admits
//! them (ADR 10628).
//!
//! # What each value becomes
//!
//! **A name** longer than 127 bytes is written shorter, and one of the bound names that is no UTF-8
//! sequence is written as the UTF-8 of the characters its bytes stand for in ISO Latin 1. ISO 32000-2
//! §7.3.5 makes a name "an atomic symbol uniquely defined by a sequence of any characters", so what a name
//! does is to be the same as another occurrence of it and different from every other name. One map
//! therefore serves the whole file, objects and content streams alike: a name has one new spelling
//! wherever it stands, no two names share one, and none takes a spelling the file already uses. What is
//! lost is the old spelling to whoever looks for it. Recorded whole in the file's history it is
//! [`Loss::NameRenamed`]; where nothing keeps it, it is [`Loss::NameCut`].
//!
//! **A string** longer than 32 767 bytes stands whole where the entry admits a stream: Table 226's `/V` and
//! `/DV` of a text field, Table 228's `/RV` and Table 172's `/RC` are each a text string or a text stream,
//! and §7.9.3's text stream is bounded by nothing. Everywhere else the string is cut at the bound, at a whole
//! character, and the dictionary holds the whole of it in a stream beside the entry, under a third-class
//! name of Annex E that no reader looks for ([`BESIDE`]): [`Loss::StringMoved`]. Without that stream it is
//! [`Loss::StringCut`].
//!
//! **An integer** past the 32-bit bound is written as the real of its value where the standard admits a
//! number (§7.3.3: "Wherever a real number is expected, an integer may be used instead"), which changes its
//! form alone, and as the signed integer of the same 32 bits where the entry is a set of flags. An entry
//! that takes an integer and no real, and a real past its own bounds, is written as the nearest value the
//! part admits: [`Loss::NumberClamped`]. A key of a number tree is neither: §7.9.7 has "its keys shall be
//! integers", and what a key does is to be the same as the number that is looked up and to stand in its order.
//! So each is given a free number wherever the file states it, in the tree and in the `/StructParents` that
//! looks it up, and nothing is lost ([`Limits::keys_of`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::OnceLock;

use pdf_archive::survey::Survey;
use pdf_model::Pages;
use pdf_spec::{KeyPattern, PdfType};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::{Document, Lexer, Token};

use super::ArchivePlan;
use super::content_edits::{Edit, applied};
use super::decision::{Because, Loss, Losses};
use super::hexadecimal;
use super::prepare::Spare;

/// The row about the length of a name.
pub(super) const NAMES: &str = "implementation-limits/name-lengths";
/// The row about the length of a string.
pub(super) const STRINGS: &str = "implementation-limits/string-lengths";
/// The row about the size of an integer.
pub(super) const INTEGERS: &str = "implementation-limits/integer-values";
/// The row about the size of a real number.
pub(super) const REALS: &str = "implementation-limits/real-values";
/// The row about the names ISO 19005 binds to UTF-8.
pub(super) const BOUND_NAMES: &str = "file-structure/bound-names-are-valid-utf8";
/// The row about the same values inside a content stream.
const VALUES: &str = super::integer_reals::ROW;

/// The rows [`super::rewrite::Rewrite::WithinTheLimits`] answers.
pub(super) const ROWS: [&str; 5] = [NAMES, STRINGS, INTEGERS, REALS, BOUND_NAMES];

/// ISO 19005-2 section 6.1.13's longest name, in bytes.
pub(super) const LONGEST_NAME: usize = 127;
/// ISO 19005-2 section 6.1.13's longest string, in bytes.
pub(super) const LONGEST_STRING: usize = 32_767;
/// ISO 19005-2 section 6.1.13's largest integer.
const LARGEST_INTEGER: i64 = 2_147_483_647;
/// ISO 19005-2 section 6.1.13's smallest integer.
const SMALLEST_INTEGER: i64 = -2_147_483_648;
/// ISO 19005-2 section 6.1.13's largest real magnitude.
pub(super) const LARGEST_REAL: f64 = 3.403e38;
/// ISO 19005-2 section 6.1.13's smallest non-zero real magnitude.
pub(super) const SMALLEST_REAL: f64 = 1.175e-38;

/// What the entry holding the whole of a cut string is called, before the name of the entry it was cut
/// at. ISO 32000-2 Annex E gives every name beginning with `XX` to whoever wants a private one.
const BESIDE: &[u8] = b"XXWhole";

/// How deep a value is read and written. The converter's own walk stops at the same depth.
const MOST_DEPTH: usize = 64;

/// How many bytes of old names the history of one file records. A file past it holds them in a stream of its
/// own ([`RENAMED`]), which the history names.
const MOST_RECORDED: usize = 1 << 18;

/// How many changed values of one kind the report and the history name before they count the rest.
pub(super) const MOST_NAMED: usize = 20;

/// Entries whose array holds integers and no real, so that a value past the bound has no real form there:
/// §12.8.1's `/ByteRange`, §7.5.8.2's `/Index`, Table 38's `/Size` and Table 355's `/K`, whose integers
/// are marked-content identifiers.
const INTEGER_ARRAYS: [&[u8]; 4] = [b"ByteRange", b"Index", b"Size", b"K"];

/// Entries holding an integer that a number tree is asked for, and Table 354's `/ParentTreeNextKey`, which is
/// greater than every key of one.
const TREE_KEYS: [&[u8]; 3] = [b"StructParent", b"StructParents", b"ParentTreeNextKey"];

/// What the catalog's entry is called that holds every old name, where they are too many for the history. ISO
/// 32000-2 Annex E gives every name beginning with `XX` to whoever wants a private one.
const RENAMED: &[u8] = b"XXRenamed";

/// Why a glyph's name is not written anew.
const NAMES_A_GLYPH: &str = "a font's encoding selects a glyph of its program by a name this part does not \
     admit, and written shorter the name would select no glyph";

/// Why a signature's own value is not cut.
const SIGNATURE_VALUE: &str = "a string longer than ISO 19005-2 section 6.1.13 admits is the value of a \
     signature, which cut short is no signature";

/// Why the values are not written where nothing would say so.
pub(super) const NO_PLACE_TO_RECORD: &str = "a name, a string or a number past ISO 19005-2 section \
     6.1.13's bounds is written within them on condition that the file's own xmpMM:History says what it \
     was, and this document's XMP packet will not take that entry";

/// Why nothing is added where the file has no object number left.
const NO_NUMBER_LEFT: &str = "no object number is left for the stream that would hold what a string or a \
     name longer than ISO 19005-2 section 6.1.13 admits was";

/// What the values of one file past the bounds are written as.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent answer of the profile or of the file, and none a state of another"
)]
#[derive(Debug, Default)]
pub(super) struct Limits {
    /// The new spelling of each name that does not stand as it was.
    names: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Whether the file keeps the old spelling of every one of `names`.
    names_recorded: bool,
    /// The catalog and the stream it names that holds the old spellings, where the history does not.
    names_kept: Option<(ObjectId, ObjectId)>,
    /// The strings cut, each under its whole.
    strings: BTreeMap<Vec<u8>, Vec<u8>>,
    /// The stream holding the whole of each long string that some dictionary keeps.
    whole: BTreeMap<Vec<u8>, ObjectId>,
    /// The indirect objects that are themselves a long string, or an array holding one.
    bare: BTreeSet<ObjectId>,
    /// Whether the numbers of the file's objects are written within their bounds.
    numbers: bool,
    /// Where the file names each object that is itself a number or an array of them, which says what the
    /// number is.
    under: BTreeMap<ObjectId, BTreeSet<Under>>,
    /// The number each number-tree key past the bound is written as, wherever it stands.
    keys: BTreeMap<i64, i64>,
    /// The strings, objects of their own, that some field names as its default appearance.
    appearances: BTreeSet<ObjectId>,
    /// What was done, by what was done.
    tally: Tally,
    /// The streams the conversion adds.
    pub(super) added: BTreeMap<ObjectId, Object>,
    /// Whether the whole of a cut string stands beside it.
    beside: bool,
    /// Whether a number of a content stream past every form the part admits is written as the nearest.
    content_clamps: bool,
    /// Whether a name of a content stream past the bound is written anew.
    content_names: bool,
    /// What each row is answered at, for the rows this answers with every loss accepted.
    answered: BTreeSet<&'static str>,
}

/// What the census of the file's objects found that has to be written otherwise.
#[derive(Debug, Default)]
struct Tally {
    /// Strings that stand whole as a stream, by the object and entry.
    streamed: Vec<String>,
    /// Strings cut with the whole kept beside.
    moved: Vec<String>,
    /// Strings cut and kept nowhere.
    cut: Vec<String>,
    /// Integers written as the real of their value.
    reals: Vec<String>,
    /// Flags written as the signed integer of the same bits.
    flags: Vec<String>,
    /// Keys of a number tree given a free number.
    keys: Vec<String>,
    /// Integers written as the nearest one the part admits.
    integers: Vec<String>,
    /// Real numbers written as the nearest one the part admits.
    clamped: Vec<String>,
}

/// How a number past its bound is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Written {
    /// The real of the same value.
    Real,
    /// The signed integer of the same 32 bits.
    Flags,
    /// The free number the key is given everywhere.
    Key,
    /// The nearest integer the part admits.
    Integer,
    /// The nearest real the part admits.
    Clamped,
}

/// What the first walk over the objects gathers.
#[derive(Debug, Default)]
struct Census {
    /// Every name the file states, so that no new spelling is one of them.
    taken: BTreeSet<Vec<u8>>,
    /// The names to write anew.
    names: BTreeSet<Vec<u8>>,
    /// The names an `/Encoding` selects a glyph of an embedded program by.
    glyphs: BTreeSet<Vec<u8>>,
    /// The names of Type 3 glyph procedures, which the file states on both sides.
    procedures: BTreeSet<Vec<u8>>,
    /// Every string past the bound.
    strings: BTreeSet<Vec<u8>>,
    /// The bare objects some dictionary's entry names.
    held: BTreeSet<ObjectId>,
    /// Whether a signature's value is past the bound.
    signature: bool,
    /// The objects some entry names as a default appearance (§12.7.4.3).
    appearances: BTreeSet<ObjectId>,
}

/// Where a value stands, as far as how it is written turns on it.
#[derive(Debug, Clone, Copy)]
struct Place<'a> {
    /// The object it is in.
    id: ObjectId,
    /// The nearest entry above it.
    key: &'a [u8],
    /// Its place in the array under that entry, where it is an element of one.
    element: Option<usize>,
    /// Whether that array is itself an element of one.
    nested: bool,
    /// Whether the entry is an annotation dictionary's, whose `/F` is flags where another's is no number.
    of_an_annotation: bool,
}

/// The entry that names an object, as [`Place`] says it of a value written there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Under {
    /// The entry.
    key: Vec<u8>,
    /// The place in the array under it, where it is an element of one.
    element: Option<usize>,
    /// Whether that array is itself an element of one.
    nested: bool,
    /// Whether the entry is an annotation dictionary's.
    of_an_annotation: bool,
}

impl<'a> Place<'a> {
    /// The object `id` itself.
    const fn of(id: ObjectId) -> Self {
        Self {
            id,
            key: b"",
            element: None,
            nested: false,
            of_an_annotation: false,
        }
    }

    /// The entry `key` of a dictionary in the object `id`.
    const fn entry(id: ObjectId, key: &'a [u8], of_an_annotation: bool) -> Self {
        Self {
            id,
            key,
            element: None,
            nested: false,
            of_an_annotation,
        }
    }

    /// The element `at` of the array standing here.
    const fn element(self, at: usize) -> Self {
        Self {
            element: Some(at),
            nested: self.element.is_some(),
            ..self
        }
    }

    /// The place in words for the report.
    fn said(self) -> String {
        if self.key.is_empty() {
            return format!("{} {} R", self.id.number, self.id.generation);
        }
        format!(
            "/{} of {} {} R",
            Name::new(self.key).escaped(),
            self.id.number,
            self.id.generation
        )
    }
}

impl Limits {
    /// Reads every object of the file for the values the failed rows name.
    ///
    /// # Errors
    ///
    /// One of the sentences above, where a value cannot be written as the part asks.
    pub(super) fn of(
        document: &Document,
        failed: &BTreeSet<&'static str>,
        survey: Option<&Survey>,
        plan: &ArchivePlan,
        spare: &mut Spare,
    ) -> Result<Self, Because> {
        let mut out = Self {
            numbers: failed.contains(INTEGERS) || failed.contains(REALS),
            ..Self::default()
        };
        let objects: Vec<ObjectId> = document
            .xref()
            .object_numbers()
            .map(|number| document.defined_id(number))
            .collect();
        let long_names = failed.contains(NAMES) || failed.contains(VALUES);
        let bound = failed.contains(BOUND_NAMES);
        let mut census = Census::default();
        for id in &objects {
            let value = document.get(*id);
            if failed.contains(STRINGS)
                && holds_a_long_string(&value, 0)
                && value.as_dict().is_none()
            {
                out.bare.insert(*id);
            }
            census.read(document, &value, 0, long_names);
            if bound {
                census.bound_names(document, &value, 0);
            }
        }
        if long_names {
            census.content_names(document, survey);
        }
        census
            .glyphs
            .retain(|name| !census.procedures.contains(name));
        out.names(
            document,
            census.names,
            (&census.taken, &census.glyphs),
            plan,
            spare,
        )?;
        if failed.contains(STRINGS) {
            if census.signature {
                return Err(Because::TheFence(SIGNATURE_VALUE));
            }
            out.cut_strings(document, census.strings, spare)?;
        }
        out.appearances = census.appearances;
        if out.numbers {
            out.entries_naming_a_number(document, &objects);
            out.keys_of(document, &objects);
        }
        let mut held = census.held;
        for id in &objects {
            let value = document.get(*id);
            out.tally_value(document, &value, Place::of(*id), 0, &mut held);
        }
        // An operator who takes the plain cut and not the stream beside it is given the plain cut. Where
        // neither is accepted, the loss asked for is the one that keeps more.
        let accepted = plan.authorised_at(STRINGS);
        out.beside = accepted.grants(Loss::StringMoved) || !accepted.grants(Loss::StringCut);
        if !out.beside {
            let moved = std::mem::take(&mut out.tally.moved);
            out.tally.cut.extend(moved);
        }
        // A site that keeps its page as a picture has an answer without these losses.
        let accepted = plan.authorised_at(VALUES);
        let pictures = plan.pictures_at(VALUES);
        out.content_clamps = accepted.grants(Loss::NumberClamped) || !pictures;
        out.content_names = accepted.grants_all(out.losses(NAMES)) || !pictures;
        out.answered = ROWS
            .into_iter()
            .filter(|row| failed.contains(row))
            .filter(|row| plan.authorised_at(row).grants_all(out.losses(row)))
            .collect();
        Ok(out)
    }

    /// Whether nothing of the file is written otherwise.
    pub(super) fn is_empty(&self) -> bool {
        self.names.is_empty()
            && self.strings.is_empty()
            && self.tally.is_empty()
            && self.whole.is_empty()
    }

    /// Whether a name of the file has a new spelling, which its content streams then follow.
    pub(super) fn renames(&self) -> bool {
        !self.names.is_empty()
    }

    /// The entry each object is named by that is itself a number or an array holding one, in every object
    /// of the file.
    fn entries_naming_a_number(&mut self, document: &Document, objects: &[ObjectId]) {
        let bare: BTreeSet<ObjectId> = objects
            .iter()
            .copied()
            .filter(|id| {
                let value = document.get(*id);
                matches!(value, Object::Integer(_) | Object::Array(_))
                    && holds_a_wide_integer(&value, 0)
            })
            .collect();
        if bare.is_empty() {
            return;
        }
        for id in objects {
            let value = document.get(*id);
            visit(document, &value, Place::of(*id), 0, &mut |value, place| {
                if let Object::Reference(named) = value
                    && bare.contains(named)
                    && !place.key.is_empty()
                {
                    self.under.entry(*named).or_default().insert(Under {
                        key: place.key.to_vec(),
                        element: place.element,
                        nested: place.nested,
                        of_an_annotation: place.of_an_annotation,
                    });
                }
            });
        }
    }

    /// Gives every number-tree key past the bound a free number.
    ///
    /// The highest numbers the part admits are given to the keys above its bound and the lowest to those
    /// below, in their own order, so that §7.9.7's sorted trees stay sorted and what was looked up is found.
    /// Where the file uses those numbers already, nothing is given, and a key is the nearest integer.
    fn keys_of(&mut self, document: &Document, objects: &[ObjectId]) {
        let mut stated: BTreeSet<i64> = BTreeSet::new();
        for id in objects {
            let value = document.get(*id);
            visit(document, &value, Place::of(*id), 0, &mut |value, place| {
                if let Object::Integer(number) = value
                    && self.entry(place) == Entry::Key
                {
                    stated.insert(*number);
                }
            });
        }
        let above: Vec<i64> = stated
            .range(LARGEST_INTEGER.saturating_add(1)..)
            .copied()
            .collect();
        let below: Vec<i64> = stated.range(..SMALLEST_INTEGER).copied().collect();
        let first = i64::try_from(above.len()).map_or(SMALLEST_INTEGER, |count| {
            LARGEST_INTEGER.saturating_sub(count).saturating_add(1)
        });
        let past = i64::try_from(below.len()).map_or(LARGEST_INTEGER, |count| {
            SMALLEST_INTEGER.saturating_add(count)
        });
        let free = |from: i64, to: i64| from > to || stated.range(from..=to).next().is_none();
        if past > first
            || !free(first, LARGEST_INTEGER)
            || !free(SMALLEST_INTEGER, past.saturating_sub(1))
        {
            return;
        }
        self.keys = above
            .into_iter()
            .zip(first..)
            .chain(below.into_iter().zip(SMALLEST_INTEGER..))
            .collect();
    }

    /// What the number at `place` is, where the entry above it says so, or for an object of its own the
    /// entries that name it.
    fn entry(&self, place: Place<'_>) -> Entry {
        if !place.key.is_empty() {
            return entry_of(place);
        }
        let mut entries = self
            .under
            .get(&place.id)
            .into_iter()
            .flatten()
            .map(|under| {
                let mut named = Place::entry(place.id, &under.key, under.of_an_annotation);
                named.element = under.element;
                named.nested = under.nested;
                if let Some(at) = place.element {
                    named = named.element(at);
                }
                entry_of(named)
            });
        let first = entries.next().unwrap_or(Entry::Number);
        // One number two entries read differently has no form that is the same to both.
        if entries.all(|entry| entry == first) {
            first
        } else {
            Entry::Integer
        }
    }

    /// What a number past its bound is written as at `place`; `None` for one within it.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a real is what §7.3.3 lets stand for an integer, and past 2^53 it is the nearest one"
    )]
    fn number(&self, value: &Object, place: Place<'_>) -> Option<(Object, Written)> {
        match value {
            Object::Integer(stated) if !(SMALLEST_INTEGER..=LARGEST_INTEGER).contains(stated) => {
                let nearest = (*stated).clamp(SMALLEST_INTEGER, LARGEST_INTEGER);
                Some(match self.entry(place) {
                    Entry::Number => (Object::Real(*stated as f64), Written::Real),
                    // A flag set is its low 32 bits, whatever number spells them.
                    Entry::Flags => {
                        let bits = stated.rem_euclid(1_i64 << 32);
                        let signed = if bits > LARGEST_INTEGER {
                            bits.saturating_sub(1_i64 << 32)
                        } else {
                            bits
                        };
                        (Object::Integer(signed), Written::Flags)
                    }
                    Entry::Key => self
                        .keys
                        .get(stated)
                        .map_or((Object::Integer(nearest), Written::Integer), |given| {
                            (Object::Integer(*given), Written::Key)
                        }),
                    Entry::Integer => (Object::Integer(nearest), Written::Integer),
                })
            }
            Object::Real(stated) => {
                within_the_reals(*stated).map(|new| (Object::Real(new), Written::Clamped))
            }
            _ => None,
        }
    }

    /// The history entry: what was written, and the clause that asks for it. `content` is what was written
    /// inside content streams.
    pub(super) fn history(&self, content: Option<String>) -> Option<String> {
        let mut said = self.said();
        said.extend(content);
        (!said.is_empty()).then(|| {
            format!(
                "values past the bounds of ISO 19005-2 section 6.1.13, and names ISO 19005 binds to UTF-8, \
                 written within them: {}",
                said.join("; ")
            )
        })
    }

    /// Whether `row` is answered with every loss it costs accepted, so that no page is kept as a
    /// picture for it.
    pub(super) fn answers(&self, row: &str) -> bool {
        self.answered.contains(row)
    }

    /// What answering `row` costs.
    pub(super) fn losses(&self, row: &str) -> Losses {
        let names = if self.names.is_empty() {
            Losses::default()
        } else if self.names_recorded {
            Losses::one(Loss::NameRenamed)
        } else {
            Losses::one(Loss::NameCut)
        };
        match row {
            NAMES | BOUND_NAMES => names,
            STRINGS => {
                let mut losses = Losses::default();
                if !self.tally.moved.is_empty() {
                    losses = losses.with(Loss::StringMoved);
                }
                if !self.tally.cut.is_empty() {
                    losses = losses.with(Loss::StringCut);
                }
                losses
            }
            INTEGERS if !self.tally.integers.is_empty() => Losses::one(Loss::NumberClamped),
            REALS if !self.tally.clamped.is_empty() => Losses::one(Loss::NumberClamped),
            _ => Losses::default(),
        }
    }

    /// The new spelling of `name` in a content stream, where it has one. One within the bound follows its
    /// resource whatever the site of the content streams accepts.
    pub(super) fn content_name(&self, name: &[u8]) -> Option<Vec<u8>> {
        self.names
            .get(name)
            .filter(|_| self.content_names || name.len() <= LONGEST_NAME)
            .map(|new| spelled_name(new))
    }

    /// The losses of the names written anew, for a content stream that holds one.
    pub(super) fn name_losses(&self) -> Losses {
        self.losses(NAMES)
    }

    /// Whether a content stream's number no form of which the part admits is written as the nearest.
    pub(super) const fn clamps_content(&self) -> bool {
        self.content_clamps
    }

    /// Chooses the new spelling of every name of `wanted`.
    fn names(
        &mut self,
        document: &Document,
        wanted: BTreeSet<Vec<u8>>,
        (taken, glyphs): (&BTreeSet<Vec<u8>>, &BTreeSet<Vec<u8>>),
        plan: &ArchivePlan,
        spare: &mut Spare,
    ) -> Result<(), Because> {
        if wanted.iter().any(|name| glyphs.contains(name)) {
            return Err(Because::TheFence(NAMES_A_GLYPH));
        }
        let accepted = plan.authorised_at_any(&[NAMES, BOUND_NAMES, VALUES]);
        let recorded = wanted
            .iter()
            .map(Vec::len)
            .fold(0_usize, usize::saturating_add);
        self.names_recorded = accepted.grants(Loss::NameRenamed) || !accepted.grants(Loss::NameCut);
        let mut given = taken.clone();
        let mut next = BTreeMap::new();
        for name in wanted {
            let text = std::str::from_utf8(&name).map_or_else(
                |_| name.iter().copied().map(char::from).collect(),
                str::to_owned,
            );
            let new = free_spelling(&text, &given, &mut next);
            given.insert(new.clone());
            self.names.insert(name, new);
        }
        if self.names_recorded && recorded > MOST_RECORDED {
            let Some(catalog) = document
                .trailer()
                .get("Root")
                .and_then(Object::as_reference)
            else {
                self.names_recorded = false;
                return Ok(());
            };
            let id = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_NUMBER_LEFT))?;
            let mut listed = String::new();
            for (old, new) in &self.names {
                let _ = writeln!(
                    listed,
                    "/{} was /{}",
                    Name::new(new.clone()).escaped(),
                    Name::new(old.clone()).escaped()
                );
            }
            self.added.insert(id, whole_stream(listed.into_bytes()));
            self.names_kept = Some((catalog, id));
        }
        Ok(())
    }

    /// Cuts every string of `long`, and gives each whole one a stream.
    fn cut_strings(
        &mut self,
        document: &Document,
        long: BTreeSet<Vec<u8>>,
        spare: &mut Spare,
    ) -> Result<(), Because> {
        let mut given: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut next: BTreeMap<Vec<u8>, u32> = BTreeMap::new();
        for string in long {
            let mut cut = cut_at(&string, LONGEST_STRING);
            // A string is also what a name tree and a destination are found by, so two that share
            // their first bytes stay two.
            let number = next.entry(cut.clone()).or_insert(1);
            while !given.insert(cut.clone()) {
                *number = number.saturating_add(1);
                let mark = marked(&string, *number);
                cut = cut_at(&string, LONGEST_STRING.saturating_sub(mark.len()));
                cut.extend_from_slice(&mark);
            }
            let id = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_NUMBER_LEFT))?;
            self.added.insert(id, whole_stream(string.clone()));
            self.whole.insert(string.clone(), id);
            self.strings.insert(string, cut);
        }
        Ok(())
    }

    /// Counts what [`Self::written`] does to `value`, by the same functions.
    fn tally_value(
        &mut self,
        document: &Document,
        value: &Object,
        place: Place<'_>,
        depth: usize,
        held: &mut BTreeSet<ObjectId>,
    ) {
        if depth >= MOST_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Integer(_) | Object::Real(_) if self.numbers => {
                let Some((new, how)) = self.number(value, place) else {
                    return;
                };
                let line = format!("{}: {} is {}", place.said(), spelled(value), spelled(&new));
                match how {
                    Written::Real => self.tally.reals.push(line),
                    Written::Flags => self.tally.flags.push(line),
                    Written::Key => self.tally.keys.push(line),
                    Written::Integer => self.tally.integers.push(line),
                    Written::Clamped => self.tally.clamped.push(line),
                }
            }
            Object::String(bytes) if self.strings.contains_key(bytes.as_ref()) && depth == 0 => {
                if !held.contains(&place.id) {
                    self.tally.cut.push(format!(
                        "{} {} R: {} bytes",
                        place.id.number,
                        place.id.generation,
                        bytes.len()
                    ));
                }
            }
            Object::Array(items) => {
                if depth == 0 && self.bare.contains(&place.id) && !held.contains(&place.id) {
                    self.tally.cut.push(format!(
                        "an element of {} {} R",
                        place.id.number, place.id.generation
                    ));
                }
                for (at, item) in items.iter().enumerate() {
                    self.tally_value(document, item, place.element(at), deeper, held);
                }
            }
            Object::Dictionary(dict) => self.tally_entries(document, dict, place.id, deeper, held),
            Object::Stream(stream) => {
                self.tally_entries(document, &stream.dict, place.id, deeper, held);
            }
            _ => {}
        }
    }

    /// [`Self::tally_value`] over the entries of a dictionary.
    fn tally_entries(
        &mut self,
        document: &Document,
        dict: &Dictionary,
        id: ObjectId,
        depth: usize,
        held: &mut BTreeSet<ObjectId>,
    ) {
        let of_an_annotation = is_an_annotation(document, dict);
        for (key, value) in dict.iter() {
            let place = Place::entry(id, key.as_bytes(), of_an_annotation);
            match self.long_string_at(document, dict, key, value) {
                Some(Kept::AsAStream(_)) => self.tally.streamed.push(place.said()),
                Some(Kept::Beside(_)) => self.tally.moved.push(place.said()),
                None => {}
            }
            self.tally_value(document, value, place, depth, held);
        }
    }

    /// What becomes of the long strings `value` holds as the entry `key` of `dict`.
    fn long_string_at(
        &self,
        document: &Document,
        dict: &Dictionary,
        key: &Name,
        value: &Object,
    ) -> Option<Kept> {
        if self.whole.is_empty() {
            return None;
        }
        let stated = match value {
            Object::Reference(id) if self.bare.contains(id) => document.get(*id),
            Object::Reference(_) => return None,
            other => other.clone(),
        };
        if let Object::String(bytes) = &stated
            && let Some(id) = self.whole.get(bytes.as_ref())
            && admits_a_text_stream(document, dict, key.as_bytes())
        {
            return Some(Kept::AsAStream(Object::Reference(*id)));
        }
        self.whole_of(&stated, 0).map(Kept::Beside)
    }

    /// `value` with each long string in it as a reference to its stream; `None` where it holds none.
    fn whole_of(&self, value: &Object, depth: usize) -> Option<Object> {
        if depth >= MOST_DEPTH {
            return None;
        }
        match value {
            Object::String(bytes) => self
                .whole
                .get(bytes.as_ref())
                .map(|id| Object::Reference(*id)),
            Object::Array(items) => {
                let mut any = false;
                let kept: Vec<Object> = items
                    .iter()
                    .map(|item| match self.whole_of(item, depth.saturating_add(1)) {
                        Some(whole) => {
                            any = true;
                            whole
                        }
                        None => item.clone(),
                    })
                    .collect();
                any.then(|| Object::Array(kept.into()))
            }
            _ => None,
        }
    }

    /// `value`, an object of the output still in the source's numbering, with every value past a bound
    /// written as this says; `None` where nothing in it changes.
    pub(super) fn written(
        &self,
        document: &Document,
        id: ObjectId,
        value: &Object,
    ) -> Option<Object> {
        if self.is_empty() || self.added.contains_key(&id) {
            return None;
        }
        let written = self.written_value(document, value, Place::of(id), 0);
        match self.names_kept {
            Some((catalog, kept)) if catalog == id => {
                let now = written.unwrap_or_else(|| value.clone());
                let mut dict = now.as_dict()?.clone();
                let key = free_key(RENAMED, |key| dict.get_bytes(key).is_some());
                dict.insert(Name::new(key), Object::Reference(kept));
                Some(Object::Dictionary(dict))
            }
            _ => written,
        }
    }

    /// [`Self::written`] at `place`.
    fn written_value(
        &self,
        document: &Document,
        value: &Object,
        place: Place<'_>,
        depth: usize,
    ) -> Option<Object> {
        if depth >= MOST_DEPTH {
            return None;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Name(name) => self
                .names
                .get(name.as_bytes())
                .map(|new| Object::Name(Name::new(new.clone()))),
            Object::String(content) if depth == 0 && self.appearances.contains(&place.id) => self
                .renamed_in(content)
                .map(|named| Object::String(named.into())),
            Object::String(bytes) => self
                .strings
                .get(bytes.as_ref())
                .map(|cut| Object::String(cut.clone().into())),
            Object::Integer(_) | Object::Real(_) if self.numbers => {
                self.number(value, place).map(|(new, _)| new)
            }
            Object::Array(items) => {
                let mut any = false;
                let new: Vec<Object> = items
                    .iter()
                    .enumerate()
                    .map(|(at, item)| {
                        match self.written_value(document, item, place.element(at), deeper) {
                            Some(new) => {
                                any = true;
                                new
                            }
                            None => item.clone(),
                        }
                    })
                    .collect();
                any.then(|| Object::Array(new.into()))
            }
            Object::Dictionary(dict) => self
                .written_entries(document, dict, place.id, deeper)
                .map(Object::Dictionary),
            Object::Stream(stream) => self
                .written_entries(document, &stream.dict, place.id, deeper)
                .map(|dict| {
                    Object::Stream(std::sync::Arc::new(Stream {
                        dict,
                        data: stream.data.clone(),
                        decryption_failed: stream.decryption_failed,
                    }))
                }),
            _ => None,
        }
    }

    /// [`Self::written_value`] over the entries of a dictionary.
    fn written_entries(
        &self,
        document: &Document,
        dict: &Dictionary,
        id: ObjectId,
        depth: usize,
    ) -> Option<Dictionary> {
        let of_an_annotation = is_an_annotation(document, dict);
        let mut any = false;
        let mut out = Dictionary::new();
        for (key, value) in dict.iter() {
            let place = Place::entry(id, key.as_bytes(), of_an_annotation);
            let new_key = self
                .names
                .get(key.as_bytes())
                .map(|new| Name::new(new.clone()));
            let mut new_value = self.written_value(document, value, place, depth);
            // §12.7.4.3's default appearance is content in a string, and names a font of `/DR`.
            if key.as_bytes() == b"DA"
                && let Object::String(content) = value
                && let Some(named) = self.renamed_in(content)
            {
                new_value = Some(Object::String(named.into()));
            }
            match self.long_string_at(document, dict, key, value) {
                Some(Kept::AsAStream(stream)) => new_value = Some(stream),
                Some(Kept::Beside(whole)) if self.beside => {
                    let written = new_key.as_ref().unwrap_or(key).as_bytes();
                    let mut beside = BESIDE.to_vec();
                    beside.extend_from_slice(written);
                    let beside = free_key(&beside, |key| {
                        dict.get_bytes(key).is_some() || out.get_bytes(key).is_some()
                    });
                    out.insert(Name::new(beside), whole);
                    any = true;
                }
                Some(Kept::Beside(_)) | None => {}
            }
            any |= new_key.is_some() || new_value.is_some();
            out.insert(
                new_key.unwrap_or_else(|| key.clone()),
                new_value.unwrap_or_else(|| value.clone()),
            );
        }
        any.then_some(out)
    }

    /// `content` with each name of it that has a new spelling written so; `None` where it has none.
    fn renamed_in(&self, content: &[u8]) -> Option<Vec<u8>> {
        if self.names.is_empty() {
            return None;
        }
        let mut lexer = Lexer::new(content);
        let mut edits = Vec::new();
        loop {
            lexer.skip_whitespace();
            let start = lexer.position();
            let Some(token) = lexer.next_token() else {
                break;
            };
            if let Token::Name(name) = token
                && let Some(new) = self.names.get(name.as_slice())
            {
                edits.push(Edit {
                    start,
                    end: lexer.position(),
                    with: spelled_name(new),
                });
            }
        }
        (!edits.is_empty()).then(|| applied(content, &edits))
    }

    /// What was written, a line for each kind of change, for the report and the file's history.
    pub(super) fn said(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.names_kept.is_some() {
            out.push(format!(
                "{} names are written within the bounds wherever the file states them, and the stream the \
                 catalog names /{} states what each was",
                self.names.len(),
                String::from_utf8_lossy(RENAMED)
            ));
        }
        for (old, new) in self.names.iter().filter(|_| self.names_kept.is_none()) {
            let new = Name::new(new.clone()).escaped();
            out.push(if self.names_recorded {
                format!(
                    "the name /{} is written /{new} wherever the file states it",
                    Name::new(old.clone()).escaped()
                )
            } else {
                format!(
                    "a name of {} bytes is written /{new} wherever the file states it, and the rest of it \
                     is kept nowhere",
                    old.len()
                )
            });
        }
        let tally = &self.tally;
        for (what, places) in [
            ("strings written whole as a text stream", &tally.streamed),
            (
                "strings cut to 32767 bytes, the whole of each in a stream the same dictionary names under \
                 XXWhole and the entry's own name",
                &tally.moved,
            ),
            (
                "strings cut to 32767 bytes, the rest kept nowhere",
                &tally.cut,
            ),
            (
                "integers written as the real number of the same value",
                &tally.reals,
            ),
            (
                "flags written as the signed integer of the same bits",
                &tally.flags,
            ),
            (
                "keys of a number tree given a free number, the same wherever the file states the key",
                &tally.keys,
            ),
            (
                "integers written as the nearest one this part admits",
                &tally.integers,
            ),
            (
                "real numbers written as the nearest one this part admits",
                &tally.clamped,
            ),
        ] {
            if places.is_empty() {
                continue;
            }
            let mut line = format!("{} {what}: ", places.len());
            let named: Vec<&str> = places.iter().take(MOST_NAMED).map(String::as_str).collect();
            line.push_str(&named.join("; "));
            if places.len() > MOST_NAMED {
                let _ = write!(
                    line,
                    "; and {} more",
                    places.len().saturating_sub(MOST_NAMED)
                );
            }
            out.push(line);
        }
        out
    }
}

/// How the whole of a long string is kept.
enum Kept {
    /// The entry admits a text stream, and is one.
    AsAStream(Object),
    /// The entry holds the string cut, and an entry beside it the whole.
    Beside(Object),
}

impl Tally {
    /// Whether nothing was found.
    fn is_empty(&self) -> bool {
        [
            &self.streamed,
            &self.moved,
            &self.cut,
            &self.reals,
            &self.flags,
            &self.keys,
            &self.integers,
            &self.clamped,
        ]
        .iter()
        .all(|places| places.is_empty())
    }
}

impl Census {
    /// Every name and every long string of one object.
    fn read(&mut self, document: &Document, value: &Object, depth: usize, long_names: bool) {
        if depth >= MOST_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Name(name) => self.name(name, long_names),
            Object::String(bytes) if bytes.len() > LONGEST_STRING => {
                self.strings.insert(bytes.to_vec());
            }
            Object::Array(items) => {
                for item in items.iter() {
                    self.read(document, item, deeper, long_names);
                }
            }
            Object::Dictionary(dict) => self.entries(document, dict, deeper, long_names),
            Object::Stream(stream) => self.entries(document, &stream.dict, deeper, long_names),
            _ => {}
        }
    }

    /// [`Self::read`] over a dictionary.
    fn entries(&mut self, document: &Document, dict: &Dictionary, depth: usize, long_names: bool) {
        for (key, value) in dict.iter() {
            self.name(key, long_names);
            if key.as_bytes() == b"Contents"
                && dict.get("ByteRange").is_some()
                && holds_a_long_string(value, 0)
            {
                self.signature = true;
                continue;
            }
            if let Object::Reference(id) = value {
                self.held.insert(*id);
                if key.as_bytes() == b"DA" {
                    self.appearances.insert(*id);
                }
            }
            // §9.6.5.1's `/Differences` names glyphs of the font's program, except in a Type 3 font,
            // whose `/CharProcs` this file writes too.
            match key.as_bytes() {
                b"Differences" if long_names => {
                    if let Object::Array(items) = document.resolve(value) {
                        for name in items.iter().filter_map(Object::as_name) {
                            self.glyphs.insert(name.as_bytes().to_vec());
                        }
                    }
                }
                b"CharProcs" if long_names => {
                    if let Object::Dictionary(procedures) = document.resolve(value) {
                        for (name, _) in procedures.iter() {
                            self.procedures.insert(name.as_bytes().to_vec());
                        }
                    }
                }
                _ => {}
            }
            self.read(document, value, depth, long_names);
        }
    }

    /// One name the file states.
    fn name(&mut self, name: &Name, long_names: bool) {
        let bytes = name.as_bytes();
        if !self.taken.contains(bytes) {
            self.taken.insert(bytes.to_vec());
        }
        if long_names && bytes.len() > LONGEST_NAME {
            self.names.insert(bytes.to_vec());
        }
    }

    /// The bound names of one object that are no UTF-8 sequence: a colourant of a `Separation` or a
    /// `DeviceN` space, a structure type, and a font name.
    fn bound_names(&mut self, document: &Document, value: &Object, depth: usize) {
        if depth >= MOST_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Array(items) => {
                let family = items.first().and_then(Object::as_name).map(Name::as_bytes);
                if matches!(family, Some(b"Separation" | b"DeviceN"))
                    && let Some(named) = items.get(1)
                {
                    match document.resolve(named) {
                        Object::Name(name) => self.unreadable(&name),
                        Object::Array(names) => {
                            for name in names.iter() {
                                if let Object::Name(name) = document.resolve(name) {
                                    self.unreadable(&name);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                for item in items.iter() {
                    self.bound_names(document, item, deeper);
                }
            }
            Object::Dictionary(dict) => self.bound_entries(document, dict, deeper),
            Object::Stream(stream) => self.bound_entries(document, &stream.dict, deeper),
            _ => {}
        }
    }

    /// [`Self::bound_names`] over a dictionary.
    fn bound_entries(&mut self, document: &Document, dict: &Dictionary, depth: usize) {
        for key in ["BaseFont", "FontName", "S"] {
            if let Object::Name(name) = document.get_key(dict, key) {
                self.unreadable(&name);
            }
        }
        for key in ["RoleMap", "RoleMapNS", "Colorants"] {
            if let Object::Dictionary(map) = document.get_key(dict, key) {
                for (key, value) in map.iter() {
                    self.unreadable(key);
                    let mapped = match document.resolve(value) {
                        Object::Array(pair) => pair
                            .first()
                            .map_or(Object::Null, |first| document.resolve(first)),
                        other => other,
                    };
                    if let Object::Name(name) = mapped {
                        self.unreadable(&name);
                    }
                }
            }
        }
        for (_, value) in dict.iter() {
            self.bound_names(document, value, depth);
        }
    }

    /// `name`, where it is no UTF-8 sequence.
    fn unreadable(&mut self, name: &Name) {
        if name.as_str().is_none() {
            self.names.insert(name.as_bytes().to_vec());
        }
    }

    /// The names the content streams state, among them a tag no object of the file repeats.
    fn content_names(&mut self, document: &Document, survey: Option<&Survey>) {
        let pages = Pages::new(document);
        let streams = hexadecimal::streams(document, &pages, survey);
        for (id, _) in streams
            .into_iter()
            .chain(hexadecimal::icons(document, &pages))
        {
            let object = document.get(id);
            let Some(data) = object
                .as_stream()
                .and_then(|stream| document.decoded_stream_data(stream))
            else {
                continue;
            };
            let mut lexer = Lexer::new(&data);
            while let Some(token) = lexer.next_token() {
                if let Token::Name(name) = token {
                    self.name(&Name::new(name), true);
                }
            }
        }
    }
}

/// `name` as §7.3.5 has it written, the solidus and the number-sign escapes with it.
fn spelled_name(name: &[u8]) -> Vec<u8> {
    let mut out = b"/".to_vec();
    out.extend_from_slice(Name::new(name).escaped().as_bytes());
    out
}

/// Whether `value` is a string past the bound, or an array holding one.
fn holds_a_long_string(value: &Object, depth: usize) -> bool {
    match value {
        Object::String(bytes) => bytes.len() > LONGEST_STRING,
        Object::Array(items) if depth < MOST_DEPTH => items
            .iter()
            .any(|item| holds_a_long_string(item, depth.saturating_add(1))),
        _ => false,
    }
}

/// Whether `value` is an integer past the bound, or an array holding one.
fn holds_a_wide_integer(value: &Object, depth: usize) -> bool {
    match value {
        Object::Integer(number) => !(SMALLEST_INTEGER..=LARGEST_INTEGER).contains(number),
        Object::Array(items) if depth < MOST_DEPTH => items
            .iter()
            .any(|item| holds_a_wide_integer(item, depth.saturating_add(1))),
        _ => false,
    }
}

/// Hands `each` every value in `value` that is no array and no dictionary, with where it stands.
fn visit(
    document: &Document,
    value: &Object,
    place: Place<'_>,
    depth: usize,
    each: &mut dyn FnMut(&Object, Place<'_>),
) {
    if depth >= MOST_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    let mut entries = |dict: &Dictionary| {
        let of_an_annotation = is_an_annotation(document, dict);
        for (key, value) in dict.iter() {
            let place = Place::entry(place.id, key.as_bytes(), of_an_annotation);
            visit(document, value, place, deeper, each);
        }
    };
    match value {
        Object::Dictionary(dict) => entries(dict),
        Object::Stream(stream) => entries(&stream.dict),
        Object::Array(items) => {
            for (at, item) in items.iter().enumerate() {
                visit(document, item, place.element(at), deeper, each);
            }
        }
        other => each(other, place),
    }
}

/// A stream of `data`, no filter over it.
fn whole_stream(data: Vec<u8>) -> Object {
    Object::Stream(std::sync::Arc::new(Stream {
        dict: Dictionary::new(),
        data: data.into(),
        decryption_failed: false,
    }))
}

/// `wanted` in at most [`LONGEST_NAME`] bytes, told apart by a number at its end where `taken` has it.
fn free_key(wanted: &[u8], taken: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let mut key = cut_at(wanted, LONGEST_NAME);
    let mut number = 1_u32;
    while taken(&key) {
        number = number.saturating_add(1);
        let mark = format!("~{number}");
        key = cut_at(wanted, LONGEST_NAME.saturating_sub(mark.len()));
        key.extend_from_slice(mark.as_bytes());
    }
    key
}

/// `text` in at most [`LONGEST_NAME`] bytes, ending at a whole character, different from every name of `taken`.
///
/// `next` holds the last number given to each beginning, so that a file of many names with one beginning
/// is not read again for each of them.
fn free_spelling(
    text: &str,
    taken: &BTreeSet<Vec<u8>>,
    next: &mut BTreeMap<Vec<u8>, u32>,
) -> Vec<u8> {
    let head = |room: usize| {
        let mut end = room.min(text.len());
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        text.get(..end).unwrap_or_default().as_bytes().to_vec()
    };
    let mut new = head(LONGEST_NAME);
    let number = next.entry(new.clone()).or_insert(1);
    while taken.contains(&new) {
        *number = number.saturating_add(1);
        let mark = format!("~{number}");
        new = head(LONGEST_NAME.saturating_sub(mark.len()));
        new.extend_from_slice(mark.as_bytes());
    }
    new
}

/// The first bytes of `string`, at most `most`, ending at a whole character of the encoding §7.9.2.2 reads
/// its first bytes as.
fn cut_at(string: &[u8], most: usize) -> Vec<u8> {
    let mut end = most.min(string.len());
    if end == string.len() {
        return string.to_vec();
    }
    if string.starts_with(&[0xFE, 0xFF]) {
        end &= !1;
        // The first half of a surrogate pair does not stand without the second.
        if end >= 4
            && string
                .get(end.saturating_sub(2))
                .is_some_and(|unit| (0xD8..0xDC).contains(unit))
        {
            end = end.saturating_sub(2);
        }
    } else if std::str::from_utf8(string).is_ok() {
        while end > 0 && string.get(end).is_some_and(|byte| byte & 0xC0 == 0x80) {
            end = end.saturating_sub(1);
        }
    }
    string.get(..end).unwrap_or_default().to_vec()
}

/// What tells the `number`th string of one beginning from the others, in that string's own encoding.
fn marked(string: &[u8], number: u32) -> Vec<u8> {
    let mark = format!("~{number}");
    if string.starts_with(&[0xFE, 0xFF]) {
        mark.bytes().flat_map(|byte| [0, byte]).collect()
    } else {
        mark.into_bytes()
    }
}

/// `value` in the source, as the report spells it.
pub(super) fn spelled(value: &Object) -> String {
    match value {
        Object::Real(0.0) => "0".to_owned(),
        Object::Integer(number) => number.to_string(),
        Object::Real(number) if number.abs() < 1e-30 || number.abs() > 1e30 => {
            format!("{number:e}")
        }
        Object::Real(number) => number.to_string(),
        _ => String::new(),
    }
}

/// The nearest value ISO 19005-2 section 6.1.13 admits of a real past its bounds; `None` within them.
pub(super) fn within_the_reals(value: f64) -> Option<f64> {
    if value.abs() > LARGEST_REAL {
        Some(LARGEST_REAL.copysign(value))
    } else if value != 0.0 && value.abs() < SMALLEST_REAL {
        Some(0.0)
    } else {
        None
    }
}

/// What an entry takes for a number.
///
/// In this order, one entry name of two types is read as the first: a real loses nothing where either
/// stands, and the same 32 bits lose nothing where the name is of flags in one dictionary only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Entry {
    /// A real wherever an integer.
    Number,
    /// A set of flags.
    Flags,
    /// An integer only.
    Integer,
    /// An integer a number tree is ordered and asked by (§7.9.7).
    Key,
}

/// What the entry at `place` takes, from the types the standard gives an entry of that name in any of
/// its dictionaries. An entry the standard does not know takes a real, as nothing says otherwise.
fn entry_of(place: Place<'_>) -> Entry {
    if let Some(at) = place.element {
        // §7.9.7 has a tree's `/Nums` hold a key and its value in turn, and `/Limits` the first key and
        // the last. A name tree's `/Limits` are strings.
        return match place.key {
            b"Nums" if !place.nested && at % 2 == 0 => Entry::Key,
            b"Limits" => Entry::Key,
            b"Nums" => Entry::Integer,
            key if INTEGER_ARRAYS.contains(&key) => Entry::Integer,
            _ => Entry::Number,
        };
    }
    if TREE_KEYS.contains(&place.key) {
        return Entry::Key;
    }
    let of_annotations = place
        .of_an_annotation
        .then(|| annotation_entries().get(place.key))
        .flatten();
    of_annotations
        .or_else(|| entries().get(place.key))
        .copied()
        .unwrap_or(Entry::Number)
}

/// What every entry of the standard's dictionaries takes that takes a number.
fn entries() -> &'static BTreeMap<&'static [u8], Entry> {
    static ENTRIES: OnceLock<BTreeMap<&'static [u8], Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| entries_of(""))
}

/// The same of §12.5.2's annotation dictionaries alone.
fn annotation_entries() -> &'static BTreeMap<&'static [u8], Entry> {
    static ENTRIES: OnceLock<BTreeMap<&'static [u8], Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| entries_of("Annot"))
}

/// What the entries of the dictionaries whose table's name begins with `prefix` take.
fn entries_of(prefix: &'static str) -> BTreeMap<&'static [u8], Entry> {
    let mut out: BTreeMap<&'static [u8], Entry> = BTreeMap::new();
    for entry in pdf_spec::with_prefix(prefix).flat_map(|object| object.keys) {
        let KeyPattern::Name(key) = entry.pattern else {
            continue;
        };
        for one in entry.types {
            let takes = match one.kind {
                PdfType::Number => Entry::Number,
                PdfType::Integer => Entry::Integer,
                PdfType::Bitmask => Entry::Flags,
                _ => continue,
            };
            let held = out.entry(key.as_bytes()).or_insert(takes);
            *held = (*held).min(takes);
        }
    }
    out
}

/// Whether `dict` is an annotation: Table 166 requires its `/Subtype` and its `/Rect`.
fn is_an_annotation(document: &Document, dict: &Dictionary) -> bool {
    matches!(document.get_key(dict, "Subtype"), Object::Name(_)) && dict.get("Rect").is_some()
}

/// Whether the entry `key` of `dict` is one the standard gives as a text string or a text stream.
fn admits_a_text_stream(document: &Document, dict: &Dictionary, key: &[u8]) -> bool {
    match key {
        b"RC" | b"RV" => true,
        b"V" | b"DV" => is_a_text_field(document, dict),
        _ => false,
    }
}

/// Whether `dict` is a field of §12.7.5.3's type, by its own `/FT` or the nearest one above it.
fn is_a_text_field(document: &Document, dict: &Dictionary) -> bool {
    let mut node = dict.clone();
    for _ in 0..MOST_DEPTH {
        match document.get_key(&node, "FT") {
            Object::Name(kind) => return kind.as_bytes() == b"Tx",
            Object::Null => {}
            _ => return false,
        }
        let Object::Dictionary(parent) = document.get_key(&node, "Parent") else {
            return false;
        };
        node = parent;
    }
    false
}
