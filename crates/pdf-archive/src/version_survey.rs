//! What in a file is past ISO 32000-1: every key, name and object type the Arlington model says
//! PDF 2.0 introduced, found by one typed walk from the trailer.
//!
//! # The question, and who asks it
//!
//! ISO 19005-2 section 6.1.2 admits a `%PDF-1.n` header and nothing later, and section 5.1 asks
//! a conforming file to meet ISO 32000-1. A source whose header states PDF 2.0 can be written at
//! PDF/A-2 only if what it holds is ISO 32000-1's, or is restated in ISO 32000-1's terms: the
//! header digit alone decides nothing, since section 5.1 also says the version number is not used
//! to judge conformance. So the converter needs one sentence it cannot read off the header —
//! *nothing else in this file is PDF 2.0's* — and this module is where it is computed
//! (`doc/adr/4718`, `doc/adr/4773`).
//!
//! # The walk
//!
//! ISO 32000-2 §7.5.5 makes the trailer the file's entry point, so the walk starts there, as an
//! object of the model's `FileTrailer` type, and follows every value the model gives a `Link`
//! to. A value is read as an object of the type the link names; where a key links to several
//! types (an annotation array links to every annotation subtype), the one whose name-valued
//! entries the object's own entries match is chosen — `/Subtype` `/Link` picks `AnnotLink`, and a
//! colour space array's first name picks its family. Where nothing tells two types apart the
//! object is read as **each** of them, because the direction of error here matters: a survey that
//! missed a PDF 2.0 key would let the converter write `%PDF-1.7` over it, while one that reports a
//! key it read under the wrong type only costs a refusal.
//!
//! Three things are reported, each [`Construct`]:
//!
//! - a key whose `SinceVersion` is past 1.7 in the type the object was read as;
//! - a name value the model lists for its key only from PDF 2.0 (`fn:SinceVersion(2.0,...)` in
//!   `PossibleValues`, which `pdf_spec::Item` reads), since a key PDF 1.2 defined may still have
//!   gained a value later;
//! - an object reached through a link the model gates on PDF 2.0, such as an action of type
//!   `GoToDp` in a `/Next` array, since the object's own keys need not say so.
//!
//! An indirect object is read once per type it is read as, which is what ends a cycle (`/Parent`
//! and `/Kids` name each other in every page tree); a direct value belongs to the object holding
//! it and is read with it. Name and number trees (§7.9.6, §7.9.7) are walked node by node, and
//! each value in a leaf is read as the tree's link names.
//!
//! # Content streams
//!
//! ISO 32000-2 Annex A lists the same seventy-three operators ISO 32000-1's Annex A does, and
//! none of them is marked as PDF 2.0's, so no operator is past ISO 32000-1. One entry inside a
//! content stream is: Table 91 gives an inline image a `/Length` (abbreviated `/L`) "(PDF 2.0)".
//! The content survey already reads every inline image the pages, forms, patterns, glyph
//! procedures and appearance streams draw ([`crate::survey::Survey::inline_images`]), so this
//! module reads its product rather than walking the content a second time.
//!
//! # What is not read, and why that is not a gap in the claim
//!
//! A key the type does not define is not reported: ISO 32000-1 does not forbid a key it does not
//! define (§7.3.7's dictionaries may hold keys a reader ignores), so such a key is no PDF 2.0
//! construct whatever it says. A key or a value only an extension defines (`fn:Extension`) is
//! the extension's and not the standard's. A property list a content stream writes inline is no
//! object and the model types none, so its entries are not read.
//!
//! # What a PDF/A-2 file cannot hold
//!
//! [`VersionSurvey::of_what_part_two_admits`] asks the question for the file a conversion to
//! PDF/A-2 writes rather than for the source, and three requirements of that part decide what no
//! such file holds, whatever else the conversion does: section 6.1.3 forbids the trailer's
//! `/Encrypt`, section 6.11 the catalog's `/Requirements`, and section 6.3.1 admits only the
//! annotation types ISO 32000-1 defines, less `3D`, `Sound`, `Screen` and `Movie`
//! ([`annotation_subtype_permitted`]). So the walk does not enter the encryption dictionary or the
//! requirements array, and of an annotation a page names that section 6.3.1 keeps out it reads
//! only the appearance dictionary, since the normal appearance may stay on a page of its own. A
//! source holding any of them is still refused, or written without it or at a stated loss, by the
//! requirement whose subject it is; this walk only stops the header from answering for it as well
//! (`doc/adr/6853`, `doc/adr/6895`).
//!
//! # The budget
//!
//! A walk past [`VISITS`] reads stops, and the survey says it is incomplete
//! ([`VersionSurvey::is_complete`]): an incomplete survey cannot say that nothing is past
//! ISO 32000-1, so the converter keeps refusing such a file rather than guessing.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use pdf_spec::{
    GatedColumn, GatedItem, KeyPattern, KeySpec, ObjectSpec, PdfType, Requirement, Version,
};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::examination::Examination;
use crate::table::interaction::annotation_subtype_permitted;
use crate::target::Part;

/// How many values the walk reads before it stops and calls itself incomplete.
///
/// A value is one dictionary, array or tree node read as one type. The PDF/UA samples the
/// decision was taken on read under a hundred thousand each; a file past four million is one
/// this survey declines to vouch for rather than one it spends minutes on.
pub const VISITS: usize = 4_000_000;

/// The latest version whose constructs are not reported: ISO 32000-1 is PDF 1.7.
const ISO_32000_1: Version = Version::V1_7;

/// Something in the file that ISO 32000-1 does not define and ISO 32000-2 does.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Construct {
    /// A key, in an object read as the model's type `object`.
    Key {
        /// The Arlington type the object was read as.
        object: &'static str,
        /// The key, without its solidus.
        key: String,
    },
    /// A name value of a key that is older than the value.
    Value {
        /// The Arlington type the object was read as.
        object: &'static str,
        /// The key, without its solidus; an array element's index or `*`.
        key: String,
        /// The name, without its solidus.
        value: String,
    },
    /// An object of a type PDF 2.0 introduced, reached through a link gated on PDF 2.0.
    Object {
        /// The Arlington type the object was read as.
        object: &'static str,
        /// The type of the object whose key reached it.
        from: &'static str,
        /// That key.
        key: String,
    },
    /// An inline image's `/Length`, ISO 32000-2 Table 91's one PDF 2.0 entry.
    InlineImageLength,
}

impl fmt::Display for Construct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key { object, key } => write!(f, "the key /{key} in a {object}"),
            Self::Value { object, key, value } => {
                write!(f, "the value /{value} of a {object}'s /{key}")
            }
            Self::Object { object, from, key } => {
                write!(f, "a {object}, reached through a {from}'s /{key}")
            }
            Self::InlineImageLength => f.write_str("an inline image's /Length (Table 91)"),
        }
    }
}

/// What the walk found, and whether it finished.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionSurvey {
    /// Each construct, with how many places hold it.
    found: BTreeMap<Construct, usize>,
    /// How many values the walk read.
    visits: usize,
    /// Whether [`VISITS`] stopped it.
    stopped: bool,
}

impl VersionSurvey {
    /// Walks one document, from its trailer, and reads its inline images off the content survey.
    #[must_use]
    pub fn of(exam: &Examination<'_>) -> Self {
        Self::walk(exam, false)
    }

    /// The walk both readings share; `part_two` passes over what no PDF/A-2 file holds.
    fn walk(exam: &Examination<'_>, part_two: bool) -> Self {
        let mut walk = Walk {
            exam,
            seen: BTreeSet::new(),
            survey: Self::default(),
            tasks: Vec::new(),
            inside: false,
            gates: HashMap::new(),
            links: HashMap::new(),
            part_two,
        };
        if let Some(trailer) = pdf_spec::object("FileTrailer") {
            walk.tasks.push(Task::Typed {
                value: Object::Dictionary(exam.document.trailer().clone()),
                spec: trailer,
                inside: false,
            });
        }
        walk.drain();
        let mut survey = walk.survey;
        let lengths = exam
            .survey()
            .inline_images()
            .iter()
            .filter(|(_, image)| image.get("Length").is_some())
            .count();
        if lengths > 0 {
            survey.found.insert(Construct::InlineImageLength, lengths);
        }
        survey
    }

    /// Walks what a PDF/A-2 file may hold of one document: [`Self::of`], less what section 6.1.3
    /// and section 6.3.1 of ISO 19005-2 keep out of every such file (the module comment's
    /// *What a PDF/A-2 file cannot hold*).
    #[must_use]
    pub fn of_what_part_two_admits(exam: &Examination<'_>) -> Self {
        Self::walk(exam, true)
    }

    /// Every construct past ISO 32000-1 the walk met, with how many places hold it, in order.
    pub fn constructs(&self) -> impl Iterator<Item = (&Construct, usize)> {
        self.found
            .iter()
            .map(|(construct, places)| (construct, *places))
    }

    /// Whether the walk read everything it reached before [`VISITS`] stopped it.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        !self.stopped
    }

    /// Whether the walk finished and found nothing past ISO 32000-1: the sentence the converter
    /// needs before it states `%PDF-1.7` over a source that stated PDF 2.0.
    #[must_use]
    pub fn nothing_past_iso_32000_1(&self) -> bool {
        self.is_complete() && self.found.is_empty()
    }

    /// How many values the walk read.
    #[must_use]
    pub fn visits(&self) -> usize {
        self.visits
    }
}

/// One value to read.
enum Task {
    /// A value read as an object of one type.
    Typed {
        value: Object,
        spec: &'static ObjectSpec,
        inside: bool,
    },
    /// An annotation ISO 19005-2 section 6.3.1 keeps out of a PDF/A-2 file, of which only the
    /// appearance dictionary is read.
    Appearance {
        value: Object,
        spec: &'static ObjectSpec,
        inside: bool,
    },
    /// A name or number tree node, each leaf value read as the tree's links name.
    Tree {
        node: Object,
        links: &'static [&'static str],
        numbers: bool,
        inside: bool,
    },
}

/// What an indirect object was read as, so that it is read once as each.
///
/// Whether it was read inside a construct already reported is part of the reading, so that an
/// object reached first under a reported key and then from an ordinary place is still read for
/// its own constructs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Object(&'static str, bool),
    Appearance(&'static str, bool),
    Tree(&'static [&'static str], bool),
}

/// The walk's state.
struct Walk<'x, 'd> {
    exam: &'x Examination<'d>,
    seen: BTreeSet<(ObjectId, Reading)>,
    survey: VersionSurvey,
    tasks: Vec<Task>,
    /// Whether the value being read is inside a construct already reported: an object reached
    /// through a PDF 2.0 key or link is that construct, and its own keys are not reported again
    /// (every key of a namespace dictionary is PDF 2.0's, and `/Namespaces` already said so).
    inside: bool,
    /// [`pdf_spec::gated`]'s row for each key of each type, by the two definitions' addresses.
    gates: HashMap<(usize, usize), &'static [GatedItem]>,
    /// The types each key of each type links a value of each shape to, with whether the link is
    /// gated past ISO 32000-1, by the definitions' addresses and [`shape`].
    links: HashMap<(usize, usize, u8), Vec<Candidate>>,
    /// Whether the walk passes over what no PDF/A-2 file holds
    /// ([`VersionSurvey::of_what_part_two_admits`]).
    part_two: bool,
}

impl Walk<'_, '_> {
    /// Reads tasks until none is left or the budget is spent.
    fn drain(&mut self) {
        while let Some(task) = self.tasks.pop() {
            if self.survey.visits >= VISITS {
                self.survey.stopped = true;
                return;
            }
            match task {
                Task::Typed {
                    value,
                    spec,
                    inside,
                } => {
                    self.inside = inside;
                    if let Some(value) = self.arrive(value, Reading::Object(spec.name, inside)) {
                        self.read_typed(&value, spec);
                    }
                }
                Task::Appearance {
                    value,
                    spec,
                    inside,
                } => {
                    self.inside = inside;
                    if let Some(value) = self.arrive(value, Reading::Appearance(spec.name, inside))
                    {
                        self.read_appearance(&value, spec);
                    }
                }
                Task::Tree {
                    node,
                    links,
                    numbers,
                    inside,
                } => {
                    self.inside = inside;
                    if let Some(node) = self.arrive(node, Reading::Tree(links, inside)) {
                        self.read_tree(&node, links, numbers);
                    }
                }
            }
        }
    }

    /// The value to read, resolved, or `None` where this indirect object was already read so.
    fn arrive(&mut self, value: Object, reading: Reading) -> Option<Object> {
        let value = match value {
            Object::Reference(id) => {
                let (id, value) = self.exam.document.place_of(id);
                if !self.seen.insert((id, reading)) {
                    return None;
                }
                value
            }
            direct => direct,
        };
        self.survey.visits = self.survey.visits.saturating_add(1);
        Some(value)
    }

    /// Reads one dictionary, stream or array as an object of `spec`'s type.
    fn read_typed(&mut self, value: &Object, spec: &'static ObjectSpec) {
        if let Object::Array(items) = value {
            for (index, item) in items.iter().enumerate() {
                let Some(key) = u32::try_from(index).ok().and_then(|at| spec.element(at)) else {
                    continue;
                };
                self.read_entry(spec, &pattern_text(key.pattern), key, item, false);
            }
            return;
        }
        let Some(dict) = value.as_dict() else {
            return;
        };
        for (name, item) in dict.iter() {
            let Ok(key_text) = std::str::from_utf8(&name.0) else {
                continue;
            };
            let Some(key) = spec.key(key_text) else {
                continue;
            };
            // ISO 19005-2 section 6.1.3 forbids the trailer's `/Encrypt`, and section 6.11 the
            // catalog's `/Requirements`, so no PDF/A-2 file holds the encryption dictionary, the
            // requirements array, or anything only they reach.
            if self.part_two && kept_out_of_every_part_two_file(spec.name, key_text) {
                continue;
            }
            let later = matches!(key.pattern, KeyPattern::Name(_)) && past(key);
            if later {
                self.found(Construct::Key {
                    object: spec.name,
                    key: key_text.to_owned(),
                });
            }
            self.read_entry(spec, key_text, key, item, later);
        }
    }

    /// Reads the appearance dictionary of an annotation no PDF/A-2 file holds, and nothing else
    /// of it.
    ///
    /// The annotation's own entries leave the file with it, but its normal appearance stream may
    /// stay, held on a page of its own, so what that stream holds is still read.
    fn read_appearance(&mut self, value: &Object, spec: &'static ObjectSpec) {
        let (Some(dict), Some(key)) = (value.as_dict(), spec.key("AP")) else {
            return;
        };
        if let Some(item) = dict.get("AP") {
            self.read_entry(spec, "AP", key, item, false);
        }
    }

    /// Whether a value reached through `owner` and read as `spec` is an annotation on a page that
    /// ISO 19005-2 section 6.3.1 keeps out of every PDF/A-2 file, where the walk passes over
    /// what no such file holds.
    ///
    /// Only an annotation a page's `/Annots` names: one a structure element or a field also names
    /// stays in the file through that, so it is read as any other object is.
    fn kept_out_of_part_two(
        &self,
        owner: &ObjectSpec,
        spec: &ObjectSpec,
        resolved: &Object,
    ) -> bool {
        if !self.part_two || owner.name != "ArrayOfAnnots" || !spec.name.starts_with("Annot") {
            return false;
        }
        let Some(dict) = resolved.as_dict() else {
            return false;
        };
        let subtype = self.exam.document.get_key(dict, "Subtype");
        let subtype = subtype
            .as_name()
            .and_then(|name| std::str::from_utf8(&name.0).ok());
        !annotation_subtype_permitted(subtype, Part::Two)
    }

    /// Reads one entry's value: its name against the key's values, its object through the key's
    /// links.
    fn read_entry(
        &mut self,
        owner: &'static ObjectSpec,
        key_text: &str,
        key: &'static KeySpec,
        item: &Object,
        later: bool,
    ) {
        let resolved = match item {
            Object::Reference(_) => self.exam.document.resolve(item),
            direct => direct.clone(),
        };
        match &resolved {
            Object::Name(name) => {
                let Ok(text) = std::str::from_utf8(&name.0) else {
                    return;
                };
                let later = key
                    .types
                    .iter()
                    .filter(|alternative| alternative.kind == PdfType::Name)
                    .flat_map(pdf_spec::TypeAlternative::value_items)
                    .any(|value| value.value == Some(text) && item_past(value))
                    || self.gated_past(owner, key, GatedColumn::Values, text);
                if later {
                    self.found(Construct::Value {
                        object: owner.name,
                        key: key_text.to_owned(),
                        value: text.to_owned(),
                    });
                }
            }
            Object::Dictionary(_) | Object::Stream(_) | Object::Array(_) => {
                self.follow((owner, key_text, later), key, item, &resolved);
            }
            _ => {}
        }
    }

    /// Queues a dictionary, stream or array under the types its key links to.
    ///
    /// `from` is the owner's type, the key, and whether that key was itself reported.
    fn follow(
        &mut self,
        from: (&'static ObjectSpec, &str, bool),
        key: &'static KeySpec,
        item: &Object,
        resolved: &Object,
    ) {
        let (owner, key_text, later) = from;
        let inside = self.inside || later;
        for alternative in key.types {
            if let (PdfType::NameTree | PdfType::NumberTree, Object::Dictionary(_)) =
                (alternative.kind, resolved)
            {
                self.tasks.push(Task::Tree {
                    node: item.clone(),
                    links: alternative.links,
                    numbers: alternative.kind == PdfType::NumberTree,
                    inside,
                });
            }
        }
        let Some(shape) = shape(resolved) else {
            return;
        };
        let address = (address_of(owner), address_of(key), shape);
        let candidates = if let Some(candidates) = self.links.get(&address) {
            candidates.clone()
        } else {
            let candidates = self.candidates(owner, key, resolved);
            self.links.insert(address, candidates.clone());
            candidates
        };
        for (spec, gated) in choose(self.exam.document, &candidates, resolved) {
            if self.kept_out_of_part_two(owner, spec, resolved) {
                self.tasks.push(Task::Appearance {
                    value: item.clone(),
                    spec,
                    inside,
                });
                continue;
            }
            if gated {
                self.found(Construct::Object {
                    object: spec.name,
                    from: owner.name,
                    key: key_text.to_owned(),
                });
            }
            self.tasks.push(Task::Typed {
                value: item.clone(),
                spec,
                inside: inside || gated,
            });
        }
    }

    /// The types `key` of `owner` links a value of `resolved`'s shape to, each with whether the
    /// link is gated past ISO 32000-1.
    ///
    /// A function of the two definitions and the value's shape alone, which is why [`Self::follow`]
    /// keeps each answer: on `govdocs1-error-pdfs/error_set_1/499039.pdf` the lookups and the
    /// allocation of the key's text were most of the walk's time (ADR 5822).
    fn candidates(
        &mut self,
        owner: &'static ObjectSpec,
        key: &'static KeySpec,
        resolved: &Object,
    ) -> Vec<Candidate> {
        let mut candidates = Vec::new();
        for alternative in key.types {
            if !matches!(
                (alternative.kind, resolved),
                (PdfType::Dictionary, Object::Dictionary(_))
                    | (PdfType::Stream, Object::Stream(_))
                    | (PdfType::Array, Object::Array(_))
            ) {
                continue;
            }
            for link in alternative.link_items() {
                if link.extension {
                    continue;
                }
                if let Some(spec) = link.value.and_then(pdf_spec::object)
                    && fits(spec, resolved)
                {
                    let gated = item_past(link)
                        || self.gated_past(owner, key, GatedColumn::Links, spec.name);
                    candidates.push((spec, gated));
                }
            }
        }
        candidates
    }

    /// Whether the model's `latest` revision gates this value or link of this key on a version
    /// after ISO 32000-1 (`pdf_spec::gated`), the key's row looked up once.
    fn gated_past(
        &mut self,
        owner: &'static ObjectSpec,
        key: &'static KeySpec,
        column: GatedColumn,
        item: &str,
    ) -> bool {
        let gates = *self
            .gates
            .entry((address_of(owner), address_of(key)))
            .or_insert_with(|| pdf_spec::gated(owner.name, &pattern_text(key.pattern)));
        gates
            .iter()
            .any(|gate| gate.column == column && gate.item == item && gate.since > ISO_32000_1)
    }

    /// Reads one tree node: its kids as nodes, its leaves as the tree's links.
    fn read_tree(&mut self, node: &Object, links: &'static [&'static str], numbers: bool) {
        let Some(dict) = node.as_dict() else {
            return;
        };
        let kids = self.exam.document.get_key(dict, "Kids");
        for kid in kids.as_array().unwrap_or(&[]) {
            self.tasks.push(Task::Tree {
                node: kid.clone(),
                links,
                numbers,
                inside: self.inside,
            });
        }
        let leaves = if numbers { "Nums" } else { "Names" };
        let pairs = self.exam.document.get_key(dict, leaves);
        for value in pairs.as_array().unwrap_or(&[]).iter().skip(1).step_by(2) {
            let resolved = self.exam.document.resolve(value);
            let candidates: Vec<(&'static ObjectSpec, bool)> = links
                .iter()
                .flat_map(|link| pdf_spec::items(link))
                .filter(|link| !link.extension)
                .filter_map(|link| {
                    link.value
                        .and_then(pdf_spec::object)
                        .map(|spec| (spec, item_past(link)))
                })
                .filter(|(spec, _)| fits(spec, &resolved))
                .collect();
            for (spec, gated) in choose(self.exam.document, &candidates, &resolved) {
                if gated {
                    self.found(Construct::Object {
                        object: spec.name,
                        from: if numbers { "number tree" } else { "name tree" },
                        key: leaves.to_owned(),
                    });
                }
                self.tasks.push(Task::Typed {
                    value: value.clone(),
                    spec,
                    inside: self.inside || gated,
                });
            }
        }
    }

    /// Counts a construct, unless the value being read is inside one already counted.
    fn found(&mut self, construct: Construct) {
        if self.inside {
            return;
        }
        let places = self.survey.found.entry(construct).or_insert(0);
        *places = places.saturating_add(1);
    }
}

/// Whether an entry is one ISO 19005-2 keeps out of every PDF/A-2 file by its place alone: the
/// trailer's `/Encrypt` (section 6.1.3) and the catalog's `/Requirements` (section 6.11).
fn kept_out_of_every_part_two_file(object: &str, key: &str) -> bool {
    matches!(
        (object, key),
        ("FileTrailer", "Encrypt") | ("Catalog", "Requirements")
    )
}

/// Whether a key appeared in the standard after ISO 32000-1.
fn past(key: &KeySpec) -> bool {
    key.availability
        .standard_since()
        .is_some_and(|since| since > ISO_32000_1)
}

/// Whether a link or value item is gated on a version after ISO 32000-1.
fn item_past(item: pdf_spec::Item<'_>) -> bool {
    !item.extension && item.since.is_some_and(|since| since > ISO_32000_1)
}

/// A model definition's address: the definitions are `static`, so it names one for the walk.
fn address_of<T>(definition: &'static T) -> usize {
    std::ptr::from_ref(definition).addr()
}

/// The shape a key's links are chosen by: a dictionary, a stream or an array; `None` otherwise.
fn shape(value: &Object) -> Option<u8> {
    match value {
        Object::Dictionary(_) => Some(0),
        Object::Stream(_) => Some(1),
        Object::Array(_) => Some(2),
        _ => None,
    }
}

/// Whether a type is an array type, as the model writes one: named `ArrayOf...`, or every key
/// an index.
fn is_array_type(spec: &ObjectSpec) -> bool {
    spec.name.starts_with("ArrayOf")
        || (!spec.keys.is_empty()
            && spec.keys.iter().all(|key| {
                matches!(
                    key.pattern,
                    KeyPattern::Index(_) | KeyPattern::Repeating(_) | KeyPattern::Wildcard
                )
            })
            && !spec.is_map_like())
}

/// Whether a value has the shape a type describes: an array for an array type, a dictionary or
/// stream for the rest.
fn fits(spec: &ObjectSpec, value: &Object) -> bool {
    match value {
        Object::Array(_) => is_array_type(spec),
        Object::Dictionary(_) | Object::Stream(_) => !is_array_type(spec),
        _ => false,
    }
}

/// A candidate type, and whether the link that offered it is gated past ISO 32000-1.
type Candidate = (&'static ObjectSpec, bool);

/// [`score`]'s answer, greatest for the type the value is read as: how few of the names that say
/// what an object is contradict the type, then how few of its other names do, then whether every
/// always-required key is present, and how many names matched.
type Score = (Reverse<usize>, Reverse<usize>, bool, usize);

/// The keys whose names say which type an object is, where the model lists values for them.
const NAMING_KEYS: [&str; 3] = ["Type", "Subtype", "S"];

/// The types among the candidates the value is read as.
///
/// A candidate is passed over where an entry the value states is a name its type does not list
/// for that key (`/Subtype /Link` contradicts `AnnotText`) and another candidate has fewer such
/// contradictions, those of [`NAMING_KEYS`] first: a link annotation whose `/H` is no name its
/// type lists is a link annotation still, and reading it as nothing would miss what it holds
/// (ADR 9632). Of the rest, those whose always-required keys the value holds are preferred, and
/// then those with the most names matched; where that leaves more than one, the value is read as
/// each (the module comment says why).
fn choose(
    document: &Document,
    candidates: &[(&'static ObjectSpec, bool)],
    value: &Object,
) -> Vec<(&'static ObjectSpec, bool)> {
    let mut unique: Vec<(&'static ObjectSpec, bool)> = Vec::new();
    for &(spec, gated) in candidates {
        if let Some(existing) = unique.iter_mut().find(|(seen, _)| seen.name == spec.name) {
            existing.1 &= gated;
        } else {
            unique.push((spec, gated));
        }
    }
    if unique.len() <= 1 {
        return unique;
    }
    let scored: Vec<(Score, Candidate)> = unique
        .into_iter()
        .filter_map(|candidate| score(document, candidate.0, value).map(|score| (score, candidate)))
        .collect();
    let Some(best) = scored.iter().map(|(score, _)| *score).max() else {
        return Vec::new();
    };
    scored
        .into_iter()
        .filter(|(score, _)| *score == best)
        .map(|(_, candidate)| candidate)
        .collect()
}

/// How well a value matches a type, as [`Score`] orders it; `None` for a value that is neither an
/// array nor a dictionary.
///
/// An array is matched by its first [`ARRAY_ELEMENTS_READ`] elements: a name against the values
/// its position lists, and a dictionary against the types its position links to, so that a
/// destination whose first element is a page is not read as one whose first element is a
/// structure element (§12.3.2.2's two forms).
fn score(document: &Document, spec: &ObjectSpec, value: &Object) -> Option<Score> {
    let mut matched = 0usize;
    let mut naming = 0usize;
    let mut contradicted = 0usize;
    if let Object::Array(items) = value {
        for (at, item) in items.iter().take(ARRAY_ELEMENTS_READ).enumerate() {
            let Some(key) = u32::try_from(at).ok().and_then(|at| spec.element(at)) else {
                continue;
            };
            let answer = match document.resolve(item) {
                Object::Name(name) => name_matches(key, &name.0),
                element @ (Object::Dictionary(_) | Object::Stream(_)) => {
                    element_matches(key, &element)
                }
                _ => continue,
            };
            match answer {
                Some(more) => matched = matched.saturating_add(more),
                None => naming = naming.saturating_add(1),
            }
        }
        return Some((Reverse(naming), Reverse(contradicted), true, matched));
    }
    let dict: &Dictionary = value.as_dict()?;
    let mut required_present = true;
    for key in spec.keys {
        let KeyPattern::Name(key_text) = key.pattern else {
            continue;
        };
        match dict.get(key_text) {
            Some(Object::Name(name)) => match name_matches(key, &name.0) {
                Some(more) => matched = matched.saturating_add(more),
                None if NAMING_KEYS.contains(&key_text) => naming = naming.saturating_add(1),
                None => contradicted = contradicted.saturating_add(1),
            },
            Some(_) => {}
            None => {
                if key.required == Requirement::Always {
                    required_present = false;
                }
            }
        }
    }
    Some((
        Reverse(naming),
        Reverse(contradicted),
        required_present,
        matched,
    ))
}

/// How many of an array's elements [`score`] reads.
const ARRAY_ELEMENTS_READ: usize = 2;

/// One if a dictionary is shown by its names to be one of the types an array position links to,
/// zero if no position's link says either way, `None` if its names rule out every linked type.
///
/// One level deep only: the element's own entries are read, not the arrays they hold.
fn element_matches(key: &KeySpec, element: &Object) -> Option<usize> {
    let links: Vec<&'static ObjectSpec> = key
        .types
        .iter()
        .flat_map(pdf_spec::TypeAlternative::link_items)
        .filter_map(|link| link.value.and_then(pdf_spec::object))
        .collect();
    if links.is_empty() {
        return Some(0);
    }
    let dict = element.as_dict()?;
    let mut any = false;
    for link in links {
        if let Some(named) = dictionary_names(link, dict) {
            any = true;
            if named > 0 {
                return Some(1);
            }
        }
    }
    any.then_some(0)
}

/// How many of a dictionary's names a type lists for their keys; `None` where one contradicts it.
fn dictionary_names(spec: &ObjectSpec, dict: &Dictionary) -> Option<usize> {
    let mut matched = 0usize;
    for key in spec.keys {
        let KeyPattern::Name(key_text) = key.pattern else {
            continue;
        };
        if let Some(Object::Name(name)) = dict.get(key_text) {
            matched = matched.saturating_add(name_matches(key, &name.0)?);
        }
    }
    Some(matched)
}

/// One if a name is among the values a key lists, zero if the key lists none, `None` if it lists
/// some and not this one.
fn name_matches(key: &KeySpec, name: &[u8]) -> Option<usize> {
    let mut listed = false;
    for alternative in key.types.iter().filter(|alt| alt.kind == PdfType::Name) {
        for value in alternative.value_items() {
            let Some(text) = value.value else {
                // A predicate the model leaves uninterpreted: nothing can be ruled out on it.
                return Some(0);
            };
            listed = true;
            if text.as_bytes() == name {
                return Some(1);
            }
        }
    }
    if listed { None } else { Some(0) }
}

/// A key pattern as the report names it.
fn pattern_text(pattern: KeyPattern) -> String {
    match pattern {
        KeyPattern::Name(name) => name.to_owned(),
        KeyPattern::Index(at) => at.to_string(),
        KeyPattern::Repeating(at) => format!("{at}*"),
        KeyPattern::Wildcard => "*".to_owned(),
    }
}
