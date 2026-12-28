//! What else in the file carries what the region held, and what the removal does with each
//! (ISO 32000-2 §12.5.6.23, ADR 3725).
//!
//! The clause binds two things beyond the content stream. "\[T]he content in the area specified
//! by the redact annotations" is removed — and an annotation whose rectangle meets the region
//! draws in that area, a widget's appearance shows its field's value there, and a structure
//! element's `/ActualText`, `/Alt` and `/E` stand in for the content it marks. And the processor
//! "shall remove all traces of the specified content" and "shall also be diligent in their
//! consideration of all content that can exist in a PDF document". So:
//!
//! - **An annotation whose `/Rect` meets the region** is removed with the `/Redact` annotations
//!   (§12.5.2's `/Rect` is where it draws), and so is a popup whose `/Parent` is one of them.
//!   Every removed annotation is written as the null object, so that no other reference to it — a
//!   popup's `/Parent`, a reply's `/IRT`, a field's `/Kids`, an `OBJR` — copies it back in. The
//!   `OBJR` itself is taken out of its element's `/K` ([`gone_items`], ADR 4429). **The
//!   parent-tree entry under the removed annotation's `/StructParent` is left as the producer
//!   wrote it**, and that is a choice: §14.7.5.4 asks the tree for "an entry for each object that
//!   is a content item", which a key no remaining object states does not contradict, and a reader
//!   reaches an entry only from an object's key. Taking it out would rewrite a producer's
//!   number-tree leaf and its `/Limits`, which this removal otherwise never does (ADRs 3846, 7866).
//! - **A field whose widget was removed** loses `/V`, `/RV` and `/DV`: the value is what the
//!   widget drew in the region, and the default is the value a reset would draw there again.
//! - **A structure element** marking a sequence the removal reached loses `/ActualText`, `/Alt`,
//!   `/E`, `/Phoneme` and `/T`, and every element above it loses the first four, which cover their
//!   whole subtree (§14.9.4: the actual text "shall be used as a replacement, not a description, for
//!   the content"). Whether all of the element's content was removed or part of it is reported,
//!   never decided silently: the choice the clause leaves — keep a part's description or drop it
//!   — is taken on the side that leaks nothing. An element written directly inside its parent's
//!   `/K` is restated inside the object that holds it (ADR 3809), or inside the structure tree
//!   root where the catalog states the root directly (ADR 3845), and an element whose form
//!   sequence is in a placement copy of the form gains a reference naming the copy by its own
//!   number wherever the copy still holds the sequence (ADRs 3811 and 3846). Where only pages'
//!   copies of a form another page still draws whole hold what the removal reached, the element
//!   is split instead, the producer's keeping its descriptions ([`split`], ADR 3925).
//!
//! **What the clause does not bind**: an outline item's title, a named destination, an embedded
//! file, an optional content group's name, the document's own XMP packet and information
//! dictionary, an annotation outside the region. None of them is content in the area, and
//! rewriting what a producer wrote elsewhere because it repeats the region's words would be this
//! program deciding what else the reader meant to remove. Diligence is taken as the duty to
//! *look*: every written object outside the region is read for the words the removal took ([`super::words`]), and
//! each place that still holds it is named in a [`crate::Warning`] — by its path from the
//! catalog, never by quoting the text, which would be one more copy of it — so that redacting it
//! there is the reader's decision rather than an accident.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use pdf_model::content::Interpretation;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::marked::Reached;
use super::words::{Held, Sought, is_hyphen, is_in_a_word};
use super::{AppliedPage, MAX_DEPTH, numbers, overlaps, spelled, unread};
use crate::Refusal;

mod split;

pub(super) use split::Moved;

/// The entries of a structure element that describe its content, and its subtree's (§14.7.2
/// Table 355): §14.9.3's alternate description, §14.9.4's replacement text, §14.9.5's
/// expansion, and §14.9.6's `/Phoneme`, which Table 355 makes "an exact replacement for content
/// enclosed by the structure element and its children" as `/ActualText` is (ADR 3926).
const ELEMENT_DESCRIBING: [&[u8]; 4] = [b"ActualText", b"Alt", b"E", b"Phoneme"];

/// The standard attributes that describe an element's content in words, each with the owners
/// (`/O`) whose attribute objects may not define it: §14.8.5.7's Table 384 `/Summary`, "\[a]
/// summary of the table's purpose and structure", which that clause allows in attribute objects
/// whose owner is `Table` or any other owner but `Layout`, `List`, `PrintField` and `Artifact`,
/// the same table's `/Short`, "a short form of the content" of a header cell,
/// and §14.8.5.6's Table 383 `/Desc`,
/// the field's alternate name, allowed under `PrintField` or any owner but `Layout`, `List`,
/// `Table` and `Artifact`. An element that loses its [`ELEMENT_DESCRIBING`] entries loses these
/// with them (2324-D13).
const ATTRIBUTE_DESCRIBING: [(&str, [&[u8]; 4]); 3] = [
    ("Summary", [b"Layout", b"List", b"PrintField", b"Artifact"]),
    ("Short", [b"Layout", b"List", b"PrintField", b"Artifact"]),
    ("Desc", [b"Layout", b"List", b"Table", b"Artifact"]),
];

/// The entries of a field that hold or restore its value (Table 226, Table 228), and a choice
/// field's `/I`, Table 230's "array of integers … representing the zero-based indices in the Opt
/// array of the currently selected option items", which with the `/Opt` kept states the value
/// exactly (2324-D03).
const VALUE_ENTRIES: [&[u8]; 4] = [b"V", b"RV", b"DV", b"I"];

/// The `/Redact` annotations of `page`, which §12.5.6.23 removes: "the redact annotations are
/// removed from the PDF document".
pub(super) fn redactions(document: &Document, page: &Dictionary) -> Vec<ObjectId> {
    let annots = document.get_key(page, "Annots");
    let Some(items) = annots.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let id = item.as_reference()?;
            let resolved = document.resolve(item);
            let subtype = document.get_key(resolved.as_dict()?, "Subtype");
            subtype
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Redact")
                .then_some(id)
        })
        .collect()
}

/// Whether an annotation's `/Rect` (§12.5.2, default user space) meets one of `boxes`.
pub(super) fn meets(document: &Document, annotation: &Dictionary, boxes: &[[f32; 4]]) -> bool {
    let Some(rect) = numbers(document, annotation, "Rect").filter(|rect| rect.len() >= 4) else {
        return false;
    };
    let rect = [
        rect[0].min(rect[2]),
        rect[1].min(rect[3]),
        rect[0].max(rect[2]),
        rect[1].max(rect[3]),
    ];
    boxes.iter().any(|region| overlaps(*region, rect))
}

/// The report's phrase for the annotations removed with the region beside the `/Redact` ones.
pub(super) fn removed_phrase(document: &Document, removed: &[ObjectId]) -> String {
    let numbers: Vec<String> = removed.iter().map(|id| id.number.to_string()).collect();
    let widgets: Vec<String> = removed
        .iter()
        .filter(|id| {
            document.get(**id).as_dict().is_some_and(|dict| {
                document
                    .get_key(dict, "Subtype")
                    .as_name()
                    .is_some_and(|name| name.as_bytes() == b"Widget")
            })
        })
        .map(|id| id.number.to_string())
        .collect();
    let fields = if widgets.is_empty() {
        String::new()
    } else {
        format!(
            "; {} of them widget(s), each field's value written nowhere with it",
            widgets.join(", ")
        )
    };
    format!(
        "annotation(s) {} stood or drew in the region, or were the popup of one that did or of a /Redact \
         annotation, and were removed with it{fields}",
        numbers.join(", ")
    )
}

/// `removed` with the popups of its annotations added: each one's `/Popup`, and each annotation
/// of `page` whose `/Parent` is one of them. Each is named by the object that holds it as well as
/// by the reference that led there, so that no other way to it brings it back
/// ([`Document::place_of`], ADR 10362).
pub(super) fn with_popups(document: &Document, page: &Dictionary, removed: &mut Vec<ObjectId>) {
    let mut popups = Vec::new();
    for id in removed.iter() {
        if let Some(dict) = document.value_of(*id).as_dict()
            && let Some(popup) = dict.get("Popup").and_then(Object::as_reference)
        {
            popups.push(popup);
        }
    }
    let annots = document.get_key(page, "Annots");
    for item in annots.as_array().map_or_else(Vec::new, <[Object]>::to_vec) {
        let Some(id) = item.as_reference() else {
            continue;
        };
        let parent = document
            .value_of(id)
            .as_dict()
            .and_then(|dict| dict.get("Parent").and_then(Object::as_reference));
        if parent.is_some_and(|parent| removed.contains(&parent)) {
            popups.push(id);
        }
    }
    for popup in popups {
        if !removed.contains(&popup) {
            removed.push(popup);
        }
    }
    let places: Vec<ObjectId> = removed.iter().map(|id| document.place_of(*id).0).collect();
    for place in places {
        if !removed.contains(&place) {
            removed.push(place);
        }
    }
}

/// One object written with entries left out: its new dictionary, and what to say of it. Where
/// `id` is the catalog, `dict` is the structure tree root the catalog states directly ([`Place`]).
pub(super) struct Restated {
    pub(super) id: ObjectId,
    pub(super) dict: Dictionary,
    pub(super) detail: String,
    /// Content items to add to elements of `dict`, each at the place of its element below the
    /// object (see [`Place`]), naming a copy only the writer has a number for (ADR 3811).
    pub(super) added: Vec<(Vec<usize>, Copied)>,
    /// Objects of the output, by their numbers there, to add at the end of `dict`'s `/Kids`: a
    /// parent tree's new leaf (ADR 3846).
    pub(super) kids_added: Vec<ObjectId>,
    /// Objects of the output, by their numbers there, to add at the end of the `/Kids` of the
    /// parent tree `dict` states directly as its `/ParentTree`: the new leaf of a tree the
    /// structure tree root holds in itself (ADR 3850).
    pub(super) parent_tree_kids: Vec<ObjectId>,
    /// Positions of `dict`'s `/K`, a split's new element's, that take a reference to a copy's
    /// sequence once the copy has a number (ADR 3925): the walk writes `null` there.
    pub(super) filled: Vec<(usize, Copied)>,
}

/// Adds to the element at `path` below `dict` one content item per `items` entry: a §14.7.5.2
/// marked-content reference with `/Stm` the given copy's number in the output, `/Pg` its page's.
pub(super) fn add_references(
    dict: &mut Dictionary,
    path: &[usize],
    references: &[(ObjectId, ObjectId, i64)],
) {
    at_path(dict, path, &mut |element| {
        let mut list = match element.remove("K") {
            Some(Object::Array(items)) => items.to_vec(),
            Some(Object::Null) | None => Vec::new(),
            Some(single) => vec![single],
        };
        list.extend(references.iter().copied().map(marked_content_reference));
        element.insert(Name::new(&b"K"[..]), Object::Array(list.into()));
        Some(())
    });
}

/// A §14.7.5.2 marked-content reference to the sequence `/MCID` `mcid` of the stream `stream`
/// drawn on `page`, all three in the output's numbering.
pub(super) fn marked_content_reference((page, stream, mcid): (ObjectId, ObjectId, i64)) -> Object {
    let mut reference = Dictionary::new();
    reference.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"MCR"[..])),
    );
    reference.insert(Name::new(&b"Pg"[..]), Object::Reference(page));
    reference.insert(Name::new(&b"Stm"[..]), Object::Reference(stream));
    reference.insert(Name::new(&b"MCID"[..]), Object::Integer(mcid));
    Object::Dictionary(reference)
}

/// `dict` without `keys`, and the keys it held among them, or `None` where it held none.
fn without(dict: &Dictionary, keys: &[&[u8]]) -> Option<(Dictionary, Vec<String>)> {
    let mut out = Dictionary::new();
    let mut dropped = Vec::new();
    for (key, value) in dict.iter() {
        if keys.contains(&key.as_bytes()) {
            if *value != Object::Null {
                dropped.push(format!("/{}", String::from_utf8_lossy(key.as_bytes())));
            }
        } else {
            out.insert(key.clone(), value.clone());
        }
    }
    (!dropped.is_empty()).then_some((out, dropped))
}

/// Writes `element` without `keys` and, where those are [`ELEMENT_DESCRIBING`]'s, without its
/// attribute objects' describing entries; answers what was dropped and whether the element's type
/// requires the description it lost, or `None` where nothing was dropped.
fn undescribe(
    document: &Document,
    tree: &Dictionary,
    element: &mut Dictionary,
    keys: &[&[u8]],
) -> Option<(Vec<String>, bool)> {
    let (mut written, mut dropped) =
        without(element, keys).unwrap_or_else(|| (element.clone(), Vec::new()));
    if keys.contains(&&b"Alt"[..]) {
        dropped.extend(without_describing_attributes(document, &mut written));
    }
    if dropped.is_empty() {
        return None;
    }
    let described = dropped
        .iter()
        .any(|key| matches!(key.trim_start_matches('/'), "Alt" | "ActualText"));
    let required = described && requires_description(document, tree, element);
    *element = written;
    Some((dropped, required))
}

/// Takes [`ATTRIBUTE_DESCRIBING`]'s entries out of the attribute objects `element`'s `/A` holds,
/// answering each one taken as `/A /Summary`, `/A /Short` or `/A /Desc`.
///
/// Table 355's `/A` is one attribute object or an array of them, each optionally followed by a
/// revision number, and the array and each object may be indirect. An object holding a describing
/// entry is written back into `/A` directly, without it: the indirect object may be shared with
/// an element the removal did not reach, which keeps its own reference to it. An attribute object
/// that is a stream is written back as the dictionary it states, since a stream is never direct
/// (§7.3.8.1), and its data, which no clause gives a meaning, goes with the description
/// (ADR 9623). Attribute objects reached through `/C`'s class map are shared by every element of
/// the class: they are named ([`class_descriptions`]) and not changed here.
fn without_describing_attributes(document: &Document, element: &mut Dictionary) -> Vec<String> {
    let mut dropped = Vec::new();
    let mut stripped = |entry: &Object| -> Option<Object> {
        let resolved = document.resolve(entry);
        let attributes = resolved.as_dict()?;
        let describing = describing_entries(document, attributes);
        if describing.is_empty() {
            return None;
        }
        let mut written = attributes.clone();
        for key in describing {
            written.remove(key);
            dropped.push(format!("/A /{key}"));
        }
        if resolved.as_stream().is_some() {
            for key in STREAM_ENTRIES {
                written.remove(key);
            }
            dropped.push("/A stream data".to_owned());
        }
        Some(Object::Dictionary(written))
    };
    let replaced = match element.get("A").map(|stated| document.resolve(stated)) {
        Some(Object::Array(entries)) => {
            let mut changed = false;
            let entries: Vec<Object> = entries
                .iter()
                .map(|entry| {
                    stripped(entry).map_or_else(
                        || entry.clone(),
                        |written| {
                            changed = true;
                            written
                        },
                    )
                })
                .collect();
            changed.then(|| Object::Array(entries.into()))
        }
        Some(single) => stripped(&single),
        None => None,
    };
    if let Some(replaced) = replaced {
        element.insert(Name::new(&b"A"[..]), replaced);
    }
    dropped
}

/// The entries of Table 5 that are a stream's own rather than the dictionary's it extends.
const STREAM_ENTRIES: [&str; 7] = [
    "Length",
    "Filter",
    "DecodeParms",
    "F",
    "FFilter",
    "FDecodeParms",
    "DL",
];

/// The [`ATTRIBUTE_DESCRIBING`] entries the attribute object `attributes` states for its owner.
fn describing_entries(document: &Document, attributes: &Dictionary) -> Vec<&'static str> {
    let owner = document.get_key(attributes, "O");
    let Some(owner) = owner.as_name() else {
        return Vec::new();
    };
    ATTRIBUTE_DESCRIBING
        .iter()
        .filter(|(key, excluded)| {
            !excluded.contains(&owner.as_bytes()) && attributes.get(key).is_some()
        })
        .map(|(key, _)| *key)
        .collect()
}

/// The most descriptions of the class map the report names one by one; the rest are counted.
///
/// The elements that name one class can be as many as the file has, and each is a sentence of the
/// report, so the figure bounds what a report holds and what a reader is asked to read.
const MAX_NAMED_DESCRIPTIONS: usize = 256;

/// Describing entries classes give, each as the class and the key.
type Described = Vec<(Vec<u8>, &'static str)>;

/// What the class map of a structure tree gives the elements naming its classes (§14.7.6.2: `/C`
/// names one class or an array of them, and `/ClassMap` gives each an attribute object or an array
/// of them), of the entries that describe content.
///
/// A class is a set of attributes and an element belongs to it once however often `/C` repeats
/// it, so each class is counted once an element and each key once a class. The arrays may be
/// objects that any number of elements and classes name, so each is read once for the document:
/// the reading is linear in the file, not in the paths through it (ADR 9668).
struct ClassMap<'a> {
    document: &'a Document,
    map: Option<Dictionary>,
    /// The describing keys of each `/ClassMap` value that is an object.
    attributes: HashMap<ObjectId, Rc<BTreeSet<&'static str>>>,
    /// The describing keys of each class read.
    classes: HashMap<Vec<u8>, Rc<BTreeSet<&'static str>>>,
    /// The entries each `/C` that is an object gives, as the class and the key.
    named: HashMap<ObjectId, Rc<Described>>,
}

impl<'a> ClassMap<'a> {
    fn new(document: &'a Document, tree: &Dictionary) -> Self {
        Self {
            document,
            map: document.get_key(tree, "ClassMap").as_dict().cloned(),
            attributes: HashMap::new(),
            classes: HashMap::new(),
            named: HashMap::new(),
        }
    }

    /// The describing entries the classes `element` names give it, each once.
    fn describing(&mut self, element: &Dictionary) -> Rc<Described> {
        let Some(stated) = element.get("C").filter(|_| self.map.is_some()) else {
            return Rc::default();
        };
        let shared = stated.as_reference();
        if let Some(known) = shared.and_then(|id| self.named.get(&id)) {
            return Rc::clone(known);
        }
        let mut seen: HashSet<Vec<u8>> = HashSet::new();
        let mut out = Vec::new();
        for class in as_list(self.document.resolve(stated)) {
            let class = self.document.resolve(&class);
            let Some(class) = class.as_name() else {
                continue;
            };
            if seen.insert(class.as_bytes().to_vec()) {
                let keys = self.of_class(class);
                out.extend(keys.iter().map(|key| (class.as_bytes().to_vec(), *key)));
            }
        }
        let out = Rc::new(out);
        if let Some(id) = shared {
            self.named.insert(id, Rc::clone(&out));
        }
        out
    }

    /// The describing entries of one class's attribute objects.
    fn of_class(&mut self, class: &Name) -> Rc<BTreeSet<&'static str>> {
        if let Some(known) = self.classes.get(class.as_bytes()) {
            return Rc::clone(known);
        }
        let stated = self.map.as_ref().and_then(|map| map.get_by_name(class));
        let shared = stated.and_then(Object::as_reference);
        let read = shared.and_then(|id| self.attributes.get(&id)).cloned();
        let keys = read.unwrap_or_else(|| {
            let mut keys = BTreeSet::new();
            let stated = stated.map_or(Object::Null, |stated| self.document.resolve(stated));
            for attributes in as_list(stated) {
                if let Some(attributes) = self.document.resolve(&attributes).as_dict() {
                    keys.extend(describing_entries(self.document, attributes));
                }
            }
            Rc::new(keys)
        });
        if let Some(id) = shared {
            self.attributes.insert(id, Rc::clone(&keys));
        }
        self.classes
            .insert(class.as_bytes().to_vec(), Rc::clone(&keys));
        keys
    }
}

/// An entry that is one value or an array of them, as the values.
fn as_list(object: Object) -> Vec<Object> {
    match object {
        Object::Array(items) => items.to_vec(),
        other => vec![other],
    }
}

/// The sentences naming what the class map still says of the elements at `places`, held to
/// [`MAX_NAMED_DESCRIPTIONS`] with the count of the rest.
fn class_descriptions<'f>(
    document: &Document,
    tree: &Dictionary,
    elements: impl Iterator<Item = &'f Found>,
) -> Vec<String> {
    let mut classes = ClassMap::new(document, tree);
    let mut out = Vec::new();
    let mut past = 0usize;
    for element in elements {
        let given = classes.describing(&element.dict);
        let room = MAX_NAMED_DESCRIPTIONS.saturating_sub(out.len());
        past = past.saturating_add(given.len().saturating_sub(room));
        out.extend(given.iter().take(room).map(|(class, key)| {
            format!(
                "the /{key} of the class /{}, which {} names in its /C",
                String::from_utf8_lossy(class),
                element.place.named()
            )
        }));
    }
    if past > 0 {
        out.push(format!(
            "{past} more description(s) the class map gives elements the removal reached"
        ));
    }
    out
}

/// The entries under which an annotation holds a payload of its own, beside its appearance:
/// §12.5.6.15's `/FS`, the file it attaches; §12.5.6.16's `/Sound`; §12.5.6.17's `/Movie`; §13.6.2's
/// `/3DD`, its artwork; and §13.7.2's `/RichMediaContent`, its assets.
///
/// Each is read whatever the annotation's `/Subtype` says, since what is written is what is held.
const PAYLOADS: [&str; 5] = ["FS", "Sound", "Movie", "3DD", "RichMediaContent"];

/// The most objects one payload's walk reads: a file specification, its `/EF` and `/RF`, a
/// rendition's media clip and their streams are a handful, so the bound only stops a file
/// built to make the walk long.
const MAX_PAYLOAD_OBJECTS: usize = 64;

/// An annotation the removal took.
pub(super) struct Taken {
    /// Its object, or `None` of one written in a page's `/Annots` itself.
    id: Option<ObjectId>,
    /// The page, counted from 1, whose `/Annots` it stands in.
    page: usize,
    dict: Dictionary,
}

impl Taken {
    /// Every annotation taken from `applied`'s pages, each once: those that are objects by their number,
    /// then those written in an `/Annots`.
    pub(super) fn of(document: &Document, applied: &[AppliedPage]) -> Vec<Self> {
        let mut out: Vec<Self> = Vec::new();
        let mut known: HashSet<ObjectId> = HashSet::new();
        for page in applied {
            let taken = |id: Option<ObjectId>, annotation: &Object| {
                Some(Self {
                    id,
                    page: page.number,
                    dict: annotation.as_dict()?.clone(),
                })
            };
            for id in &page.removed.annotations {
                if known.insert(*id) {
                    out.extend(taken(Some(*id), &document.get(*id)));
                }
            }
            let object = document.get(page.page_id);
            let annotations = object
                .as_dict()
                .map(|page| document.get_key(page, "Annots"));
            let annotations = annotations.as_ref().and_then(Object::as_array);
            for (at, annotation) in annotations.into_iter().flatten().enumerate() {
                if page.removed.direct.contains(&at) {
                    out.extend(taken(None, annotation));
                }
            }
        }
        out.sort_by_key(|taken| {
            let id = taken.id.map(|id| (id.number, id.generation));
            (id.is_none(), id, taken.page)
        });
        out
    }

    /// The annotation in a sentence: its object, or the page it is written in.
    fn place(&self) -> String {
        self.id.map_or_else(
            || format!("written in the /Annots of page {}", self.page),
            |id| format!("{} {} R", id.number, id.generation),
        )
    }

    /// Whether it is a widget (§12.5.6.19).
    fn is_widget(&self, document: &Document) -> bool {
        let subtype = document.get_key(&self.dict, "Subtype");
        subtype.as_name().map(Name::as_bytes) == Some(&b"Widget"[..])
    }

    /// Its payloads, each with the entry that leads to it: [`PAYLOADS`], and what its action and its
    /// additional actions (§12.6.3) play.
    fn payloads(&self, document: &Document) -> Vec<(&'static str, Vec<Object>)> {
        let mut out: Vec<(&'static str, Vec<Object>)> = PAYLOADS
            .iter()
            .filter_map(|key| Some((*key, vec![self.dict.get(key)?.clone()])))
            .collect();
        if let Some(action) = self.dict.get("A") {
            out.push(("A", played(document, action)));
        }
        let more = document.get_key(&self.dict, "AA");
        let more = more.as_dict().into_iter().flat_map(Dictionary::iter);
        let played = more.flat_map(|(_, action)| played(document, action));
        out.push(("AA", played.collect()));
        out
    }
}

/// Each removed annotation whose payload ([`Taken::payloads`]) the output still writes, named with
/// the objects it still writes (2324-D12).
///
/// The annotation is not written, so its payload is written only where something else
/// reaches it — an `/EmbeddedFiles` name tree, an `/AF` array, another annotation — and that
/// copy is ADR 3725's *elsewhere*: carried as the producer wrote it, and named so that removing
/// it is the reader's decision rather than an accident. `written` answers whether the output
/// carries an object unchanged.
pub(super) fn carried_payloads(
    document: &Document,
    taken: &[Taken],
    written: &dyn Fn(ObjectId) -> bool,
) -> Vec<String> {
    let mut out = Vec::new();
    for annotation in taken {
        let subtype = document.get_key(&annotation.dict, "Subtype");
        let named = subtype.as_name().map_or_else(String::new, |name| {
            format!("/{} ", String::from_utf8_lossy(name.as_bytes()))
        });
        for (key, payload) in annotation.payloads(document) {
            let carried: Vec<String> = reached(document, payload)
                .into_iter()
                .filter(|id| written(*id))
                .map(|id| format!("{} {} R", id.number, id.generation))
                .collect();
            if !carried.is_empty() {
                out.push(format!(
                    "the {named}annotation {}, which the removal took, has its /{key} still \
                     written in {}",
                    annotation.place(),
                    carried.join(", ")
                ));
            }
        }
    }
    out
}

/// The most files one `/AF` is named by in the report; the rest are counted.
const MAX_NAMED_FILES: usize = 8;

/// The files an `/AF` entry names (§14.13.1: an array of file specification dictionaries, or one),
/// for the report: each by its `/UF`, else its `/F` (§7.11.3), else its object.
pub(super) fn file_names(document: &Document, stated: &Object) -> String {
    let resolved = document.resolve(stated);
    let files = match &resolved {
        Object::Array(items) => &items[..],
        _ => std::slice::from_ref(stated),
    };
    let named: Vec<String> = files
        .iter()
        .take(MAX_NAMED_FILES)
        .map(
            |file| match (file_named(document, file), file.as_reference()) {
                (Some(name), _) => format!("the associated file \"{name}\""),
                (None, Some(id)) => format!("the associated file of object {}", id.number),
                (None, None) => "an associated file with no name".to_owned(),
            },
        )
        .collect();
    let named = named.join(", ");
    match files.len().saturating_sub(MAX_NAMED_FILES) {
        0 => named,
        more => format!("{named} and {more} more"),
    }
}

/// The name a file specification gives its file (§7.11.3): its `/UF`, else its `/F`, else the string
/// that it is itself.
pub(super) fn file_named(document: &Document, file: &Object) -> Option<String> {
    let text = |value: &Object| match value {
        Object::String(bytes) => Some(shown(pdf_syntax::text_string(bytes))),
        _ => None,
    };
    let specification = document.resolve(file);
    match specification.as_dict() {
        Some(dict) => ["UF", "F"]
            .iter()
            .find_map(|key| text(&document.get_key(dict, key))),
        None => text(&specification),
    }
}

/// Something the output no longer has naming its associated files (§14.13).
pub(super) struct LostFiles {
    /// What named them, for the report, and why it no longer does.
    owner: String,
    /// Its `/AF`, as written.
    files: Object,
    /// Whether the report says elsewhere that the owner lost them.
    said: bool,
}

/// The files of `owners`, each an image or form written without its `/AF`, and of the annotations
/// `taken`, which are not written.
pub(super) fn lost_files(
    document: &Document,
    owners: &[ObjectId],
    taken: &[Taken],
) -> Vec<LostFiles> {
    let stated = |id: ObjectId| {
        let object = document.get(id);
        let dict = object
            .as_stream()
            .map_or_else(|| object.as_dict(), |stream| Some(&stream.dict))?;
        stated_files(document, dict)
    };
    let streams = owners.iter().filter_map(|id| {
        Some(LostFiles {
            owner: format!(
                "object {} was written without because the removal reached it",
                id.number
            ),
            files: stated(*id)?,
            said: true,
        })
    });
    let annotations = taken.iter().filter_map(|annotation| {
        let place = annotation
            .id
            .map_or_else(|| annotation.place(), |id| id.number.to_string());
        Some(LostFiles {
            owner: format!("the removed annotation {place} named"),
            files: stated_files(document, &annotation.dict)?,
            said: false,
        })
    });
    streams.chain(annotations).collect()
}

/// A dictionary's `/AF`, where it names anything.
fn stated_files(document: &Document, dict: &Dictionary) -> Option<Object> {
    let files = dict.get("AF")?;
    let named = match document.resolve(files) {
        Object::Null => false,
        Object::Array(items) => !items.is_empty(),
        _ => true,
    };
    named.then(|| files.clone())
}

/// Each of `lost` whose associated files the output still writes, because something else names
/// them — the `/EmbeddedFiles` name tree most often (ADR 9665) — and then each whose files went
/// with what named them and are said nowhere else.
pub(super) fn carried_files(
    document: &Document,
    lost: &[LostFiles],
    written: &dyn Fn(ObjectId) -> bool,
) -> (Vec<String>, Vec<String>) {
    let mut still = Vec::new();
    let mut went = Vec::new();
    for LostFiles { owner, files, said } in lost {
        let carried: Vec<String> = reached(document, vec![files.clone()])
            .into_iter()
            .filter(|id| written(*id))
            .map(|id| format!("{} {} R", id.number, id.generation))
            .collect();
        let names = file_names(document, files);
        if !carried.is_empty() {
            still.push(format!(
                "{names}, which {owner}, is still written in {}",
                carried.join(", ")
            ));
        } else if !said {
            went.push(format!("{names}, which {owner}, went with it"));
        }
    }
    (still, went)
}

/// The associated files of what holds a redacted page and is kept: the document (§14.13.2) and
/// each document part above one of `pages` (§14.12.4.1, Table 409's `/AF`; §14.13.8).
///
/// Each is the producer's word on the whole, the removed part included, as a page's own `/AF` is.
pub(super) fn files_of_the_whole(
    document: &Document,
    catalog: &Dictionary,
    pages: &[ObjectId],
) -> Vec<String> {
    if pages.is_empty() {
        return Vec::new();
    }
    let say = |owner: &str, files: &Object| {
        format!(
            "{owner}, part of whose content the removal took, names {} in its /AF",
            file_names(document, files)
        )
    };
    let mut out: Vec<String> = stated_files(document, catalog)
        .map(|files| say("the document", &files))
        .into_iter()
        .collect();
    let mut seen: HashSet<ObjectId> = HashSet::new();
    for page in pages {
        let mut part = document
            .get(*page)
            .as_dict()
            .and_then(|dict| dict.get("DPart").and_then(Object::as_reference));
        // A part already seen leads to parts already seen, so each is read once and a chain
        // that closes on itself ends.
        while let Some(id) = part.filter(|id| seen.insert(*id)) {
            let object = document.get(id);
            let Some(dict) = object.as_dict() else {
                break;
            };
            if let Some(files) = stated_files(document, dict) {
                out.push(say(&format!("the document part {}", id.number), &files));
            }
            part = dict.get("Parent").and_then(Object::as_reference);
        }
    }
    out
}

/// What the action `from` plays: §12.6.4.14's `/R` of a rendition action and §12.6.4.9's `/Sound` of a
/// sound action, its own and of every action its `/Next` leads to (§12.6.2), at most
/// [`MAX_PAYLOAD_OBJECTS`] actions.
///
/// The action is not the payload. Its `/AN` names the annotation, whose `/P` names the page, and
/// a go-to action's destination names a page too, so a walk from the action reaches the whole
/// document and calls every page and font the clip (ADR 9623).
fn played(document: &Document, from: &Object) -> Vec<Object> {
    let mut found = Vec::new();
    let mut waiting = VecDeque::from([from.clone()]);
    let mut seen: HashSet<ObjectId> = HashSet::new();
    let mut read = 0usize;
    while let Some(value) = waiting.pop_front() {
        if value.as_reference().is_some_and(|id| !seen.insert(id)) {
            continue;
        }
        match document.resolve(&value) {
            Object::Array(actions) => {
                waiting.extend(actions.iter().take(MAX_PAYLOAD_OBJECTS).cloned());
            }
            Object::Dictionary(action) => {
                read = read.saturating_add(1);
                if read > MAX_PAYLOAD_OBJECTS {
                    break;
                }
                let kind = document.get_key(&action, "S");
                let plays = match kind.as_name().map(Name::as_bytes) {
                    Some(b"Rendition") => action.get("R"),
                    Some(b"Sound") => action.get("Sound"),
                    _ => None,
                };
                found.extend(plays.cloned());
                waiting.extend(action.get("Next").cloned());
            }
            _ => {}
        }
    }
    found
}

/// The indirect objects `from` reaches, those it names included, breadth first and at most
/// [`MAX_PAYLOAD_OBJECTS`] of them.
pub(super) fn reached(document: &Document, from: Vec<Object>) -> Vec<ObjectId> {
    let mut found: Vec<ObjectId> = Vec::new();
    let mut queue: VecDeque<Object> = from.into();
    while let Some(object) = queue.pop_front() {
        match object {
            Object::Reference(id) => {
                if found.len() >= MAX_PAYLOAD_OBJECTS || found.contains(&id) {
                    continue;
                }
                found.push(id);
                queue.push_back(document.get(id));
            }
            Object::Array(items) => queue.extend(items.iter().cloned()),
            Object::Dictionary(dict) => queue.extend(dict.iter().map(|(_, value)| value.clone())),
            Object::Stream(stream) => {
                queue.extend(stream.dict.iter().map(|(_, value)| value.clone()));
            }
            _ => {}
        }
    }
    found
}

/// The fields whose value a removed widget showed: each field, from the widget up its `/Parent`
/// chain, that states a value, written without it (Table 226's inheritable `/V` and `/DV`); and
/// what the field's widgets outside the region still state of the value.
///
/// A check box's or radio button's other widgets select their appearance by `/AS`, which
/// §12.7.5.2.3 and §12.7.5.2.4 tie to the field's value, so a kept widget showing an on state shows
/// the removed one: it is written with `/AS /Off`, the off state those clauses name (2324-D03). A
/// text or choice field's other widget draws the value in its own appearance stream, which
/// Table 166 requires the widget to keep; ADR 3725 leaves a copy outside the region the reader's
/// to redact, so each such widget is named in a warning instead (2324-D04, ADR 3947).
pub(super) fn field_values(
    document: &Document,
    removed: &HashSet<ObjectId>,
    taken: &[Taken],
) -> (Vec<Restated>, Vec<String>) {
    let mut out: Vec<Restated> = Vec::new();
    let mut kept: Vec<String> = Vec::new();
    for widget in taken.iter().filter(|taken| taken.is_widget(document)) {
        let place = widget
            .id
            .map_or_else(|| widget.place(), |id| id.number.to_string());
        let mut at = widget.dict.get("Parent").and_then(Object::as_reference);
        let mut depth = 0;
        while let Some(field) = at
            && depth < MAX_DEPTH
        {
            depth = depth.saturating_add(1);
            let (field, held) = document.place_of(field);
            let Some(dict) = held.as_dict().cloned() else {
                break;
            };
            if !removed.contains(&field)
                && !out.iter().any(|done| done.id == field)
                && let Some((dict, dropped)) = without(&dict, &VALUE_ENTRIES)
            {
                out.push(Restated {
                    id: field,
                    dict,
                    added: Vec::new(),
                    kids_added: Vec::new(),
                    parent_tree_kids: Vec::new(),
                    filled: Vec::new(),
                    detail: format!(
                        "field {}'s {} not written; its widget {} met the region and was removed",
                        field.number,
                        dropped.join(" and "),
                        place
                    ),
                });
                if dropped.iter().any(|entry| entry == "/V") {
                    other_widgets(document, field, removed, &mut out, &mut kept);
                }
            }
            at = dict.get("Parent").and_then(Object::as_reference);
        }
    }
    (out, kept)
}

/// The widgets below `field` the region did not take, answered for the value the field lost: a
/// button's on state restated off, any other field's appearance named.
fn other_widgets(
    document: &Document,
    field: ObjectId,
    removed: &HashSet<ObjectId>,
    out: &mut Vec<Restated>,
    kept: &mut Vec<String>,
) {
    let button = field_type(document, field).is_some_and(|kind| kind == b"Btn");
    let mut pending = vec![(field, 0usize)];
    let mut seen: HashSet<ObjectId> = HashSet::new();
    while let Some((id, depth)) = pending.pop() {
        let (id, held) = document.place_of(id);
        if depth > MAX_DEPTH || !seen.insert(id) {
            continue;
        }
        let Some(dict) = held.as_dict().cloned() else {
            continue;
        };
        let kids = document.get_key(&dict, "Kids");
        if let Some(kids) = kids.as_array() {
            pending.extend(
                kids.iter()
                    .filter_map(Object::as_reference)
                    .map(|kid| (kid, depth.saturating_add(1))),
            );
            continue;
        }
        if removed.contains(&id) || id == field || out.iter().any(|done| done.id == id) {
            continue;
        }
        if button {
            let on = document
                .get_key(&dict, "AS")
                .as_name()
                .is_some_and(|state| state.as_bytes() != b"Off");
            if on {
                let mut restated = dict.clone();
                restated.insert(Name::new(&b"AS"[..]), Object::Name(Name::new(&b"Off"[..])));
                out.push(Restated {
                    id,
                    dict: restated,
                    added: Vec::new(),
                    kids_added: Vec::new(),
                    parent_tree_kids: Vec::new(),
                    filled: Vec::new(),
                    detail: format!(
                        "widget {}'s /AS written /Off; it showed field {}'s removed value",
                        id.number, field.number
                    ),
                });
            }
        } else if dict.get("AP").is_some() {
            kept.push(format!(
                "widget {} of field {} lies outside the region and its /AP still draws the \
                 field's removed value",
                id.number, field.number
            ));
        }
    }
}

/// The text values the removal takes from the fields whose widgets it removed: each text string
/// a removed widget or a field above it states as `/V` or `/DV` (Table 226), a trimmed line each,
/// for the search of what restates them ([`survivors`], [`restating_scripts`]; 2324-D10).
///
/// A name — a button's on state — is not taken: every kept widget's `/AP` names it as well, so a
/// script naming it restates nothing the file does not already keep.
pub(super) fn removed_values(document: &Document, taken: &[Taken]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for widget in taken.iter().filter(|taken| taken.is_widget(document)) {
        let mut at = Some(widget.dict.clone());
        let mut depth = 0;
        while let Some(dict) = at
            && depth < MAX_DEPTH
        {
            depth = depth.saturating_add(1);
            for key in ["V", "DV", "RV"] {
                let stated = document.get_key(&dict, key);
                let texts: Vec<String> = match &stated {
                    Object::Array(items) => items
                        .iter()
                        .filter_map(|item| value_text(document, &document.resolve(item)))
                        .collect(),
                    value => value_text(document, value).into_iter().collect(),
                };
                for text in texts {
                    let text = if key == "RV" { unmarked(&text) } else { text };
                    out.extend(
                        text.lines()
                            .map(str::trim)
                            .filter(|line| line.chars().any(char::is_alphanumeric))
                            .map(str::to_owned),
                    );
                }
            }
            let parent = dict.get("Parent").and_then(Object::as_reference);
            at = parent.and_then(|id| document.value_of(id).as_dict().cloned());
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A field value as text: Table 226's text string, or the text stream §12.7.5.3 lets a text field's
/// value be. `None` for a value that is neither, and for a stream that does not decode.
pub(super) fn value_text(document: &Document, value: &Object) -> Option<String> {
    match value {
        Object::String(bytes) => Some(pdf_syntax::text_string(bytes)),
        Object::Stream(stream) => Some(pdf_syntax::text_string(
            &document.decoded_stream_data(stream)?,
        )),
        _ => None,
    }
}

/// The words of a rich text value (§12.7.4.3's `/RV`, an XHTML body): the markup taken out, a line
/// ended at each paragraph and break, and XML's character references read.
pub(super) fn unmarked(rich: &str) -> String {
    let mut out = String::new();
    let mut rest = rich;
    while let Some((text, tagged)) = rest.split_once('<') {
        out.push_str(text);
        let (tag, after) = tagged.split_once('>').unwrap_or((tagged, ""));
        let name = tag.trim_start_matches('/').trim_end_matches('/');
        if matches!(name.split_whitespace().next(), Some("p" | "br" | "body")) {
            out.push('\n');
        }
        rest = after;
    }
    out.push_str(rest);
    referred(&out)
}

/// `text` with XML's character references read (XML 1.0 section 4.1): the five named ones and a
/// character's number, decimal or hexadecimal. Anything else after an AMPERSAND stays as written.
pub(super) fn referred(text: &str) -> String {
    /// `#x10FFFF`, the longest reference there is but for the zeros its number may begin with.
    const LONGEST: usize = 8;
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        // `CharRef` is `'&#' [0-9]+ ';'` or `'&#x' [0-9a-fA-F]+ ';'`, so any number of zeros leads.
        // No AMPERSAND stands among them, so no run of zeros is read twice.
        let zeros = after
            .strip_prefix("#x")
            .or_else(|| after.strip_prefix('#'))
            .map_or(0, |digits| {
                digits.bytes().take_while(|digit| *digit == b'0').count()
            });
        let named = after
            .bytes()
            .take(LONGEST.saturating_add(1).saturating_add(zeros))
            .position(|byte| byte == b';')
            .and_then(|end| after.split_at_checked(end));
        let character = named.and_then(|(name, _)| match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "amp" => Some('&'),
            _ => {
                let number = name.strip_prefix('#')?;
                let (digits, radix) = match number.strip_prefix('x') {
                    Some(digits) => (digits, 16),
                    None => (number, 10),
                };
                // Digits alone: the parser would take a sign before them.
                if !digits.chars().all(|digit| digit.is_digit(radix)) {
                    return None;
                }
                // not a repair: what is no reference is text, and is kept as it is written.
                char::from_u32(u32::from_str_radix(digits, radix).ok()?)
            }
        });
        rest = if let (Some(character), Some((_, tail))) = (character, named) {
            out.push(character);
            tail.strip_prefix(';').unwrap_or(tail)
        } else {
            out.push('&');
            after
        };
    }
    out.push_str(rest);
    out
}

/// Each script the output would carry that spells one of `values`, the values of the fields the
/// removal emptied: one phrase each, naming the action by its path from the catalog.
///
/// A script is the `/JS` of §12.6.4.17's JavaScript action and of §12.6.4.14's rendition action,
/// a text string or a stream, wherever the catalog reaches it — a field's `/AA` calculation or
/// format, a document-level script in the `/JavaScript` name tree, an `/OpenAction`. A reader
/// that runs it writes the value back into the field whose `/V` the removal took, so the trace is
/// not a copy outside the region left for the reader to judge but the field's value restored, and
/// the redaction refuses rather than writing it (2324-D10). An annotation the removal takes is
/// not read: it is written as the null object, its actions with it.
pub(super) fn restating_scripts(
    document: &Document,
    root: ObjectId,
    removed: &HashSet<ObjectId>,
    values: &[String],
) -> Vec<String> {
    if values.is_empty() {
        return Vec::new();
    }
    let start = Path {
        text: String::new(),
        draws: false,
        is_written: true,
    };
    let mut queue: VecDeque<(Object, Path, usize)> = VecDeque::new();
    queue.push_back((Object::Reference(root), start, 0));
    let mut seen: HashSet<ObjectId> = HashSet::new();
    let mut out = Vec::new();
    while let Some((object, path, depth)) = queue.pop_front() {
        if depth >= MAX_DEPTH {
            continue;
        }
        let next = depth.saturating_add(1);
        let dict = match object {
            Object::Reference(id) => {
                if removed.contains(&id) || !seen.insert(id) {
                    continue;
                }
                queue.push_back((document.get(id), path, 0));
                continue;
            }
            Object::Array(items) => {
                for item in items.iter() {
                    queue.push_back((item.clone(), path.element(), next));
                }
                continue;
            }
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => stream.dict.clone(),
            _ => continue,
        };
        if script_holds(document, &dict, values) {
            let place = if path.text.is_empty() {
                "the catalog"
            } else {
                &path.text
            };
            out.push(format!("the script at {place}"));
        }
        for (key, value) in dict.iter() {
            let key = String::from_utf8_lossy(key.as_bytes());
            queue.push_back((value.clone(), path.key(&key), next));
        }
    }
    out
}

/// Whether `dict`'s `/JS`, as a text string or a stream's decoded data, spells one of `values`.
fn script_holds(document: &Document, dict: &Dictionary, values: &[String]) -> bool {
    let spells = |bytes: &[u8]| {
        readings(bytes)
            .iter()
            .any(|text| values.iter().any(|value| holds(text, value)))
    };
    match document.get_key(dict, "JS") {
        Object::String(bytes) => spells(&bytes),
        Object::Stream(stream) => document
            .decoded_stream_data(&stream)
            .is_some_and(|data| spells(&data)),
        _ => false,
    }
}

/// A field's `/FT`, inherited from its ancestors where it states none (Table 226).
fn field_type(document: &Document, field: ObjectId) -> Option<Vec<u8>> {
    let mut at = Some(field);
    let mut depth = 0;
    while let Some(id) = at
        && depth < MAX_DEPTH
    {
        depth = depth.saturating_add(1);
        let dict = document.value_of(id).as_dict().cloned()?;
        if let Some(kind) = document.get_key(&dict, "FT").as_name() {
            return Some(kind.as_bytes().to_vec());
        }
        at = dict.get("Parent").and_then(Object::as_reference);
    }
    None
}

/// What a content item of the structure tree may name that the output does not hold.
pub(super) struct Gone {
    /// The annotations the removal took.
    pub(super) annotations: HashSet<ObjectId>,
    /// The streams nothing kept but those annotations and the content of the redacted pages.
    pub(super) streams: HashSet<ObjectId>,
    /// Each redacted page with each stream its `/Contents` named, which are one new stream now.
    pub(super) contents: HashSet<(ObjectId, ObjectId)>,
}

impl Gone {
    /// The stream a marked-content reference `item` states its sequence is in, `None` for the
    /// content of `page`, which Table 357 has it leave out.
    fn stream(&self, page: Option<ObjectId>, item: &Dictionary) -> Option<ObjectId> {
        let stream = item.get("Stm").and_then(Object::as_reference)?;
        let is_content = page.is_some_and(|page| self.contents.contains(&(page, stream)));
        (!is_content).then_some(stream)
    }

    /// Whether the content item `item`, of `page`, is an annotation that is gone, by an object
    /// reference, or a sequence of such an annotation's appearance: by the stream, which nothing else
    /// kept, or by its owner (Table 357's `/StmOwn`).
    fn has_taken(&self, document: &Document, page: Option<ObjectId>, item: &Dictionary) -> bool {
        let is_gone = |id: Option<ObjectId>| id.is_some_and(|id| self.annotations.contains(&id));
        if item.get("MCID").is_none() {
            return is_gone(named_place(document, item, "Obj"));
        }
        self.stream(page, item).is_some_and(|stream| {
            let owner = item.get("StmOwn").and_then(Object::as_reference);
            self.streams.contains(&stream) || is_gone(owner)
        })
    }
}

/// One content item the removal reached: the page and stream that hold it, and its identifier.
#[derive(Clone, Copy)]
pub(super) struct Item {
    pub(super) page: ObjectId,
    pub(super) reached: Reached,
}

/// What one structure element's content items amount to.
#[derive(Default)]
struct Marks {
    items: usize,
    whole: usize,
    reached: usize,
    /// How many of the reached items are in a stream the removal edited where it is written —
    /// the page's own content, a form the page owns, an annotation it took — rather than in a
    /// page's copy of a form (ADR 1196, ADR 1363).
    reached_in_place: usize,
    /// Each copy the removal reached one of its sequences in, as the copy's page and the page's
    /// form edit, with whether it took the sequence whole.
    reached_copies: Vec<(ObjectId, usize, bool)>,
    /// The placement copies still holding one of its sequences, whole or in part (ADRs 3811
    /// and 3846).
    copies: Vec<Copied>,
    /// The positions in its `/K` of the content items that name nothing the output still holds:
    /// a sequence the removal wrote again as an artifact (`super::marked`), and an object
    /// reference to an annotation the removal took (ADR 4429).
    gone_at: Vec<usize>,
}

/// A marked-content sequence of a form written in a placement copy of its own (ADR 1363) that
/// the copy still holds, whole or in part: the structure element that marks the form's sequence
/// is given a reference to the copy's (§14.7.5.2's `/Stm`), since no reference names the copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Copied {
    /// The page the copy is drawn on.
    pub(super) page: ObjectId,
    /// The page's form edit the copy is.
    pub(super) copy: usize,
    /// The sequence's `/MCID` in the copy's stream, which is the form's.
    pub(super) mcid: i64,
}

/// An element's `/K`, as a list (Table 355: one content item or kid, or an array of them), each
/// as written: a single kid named by reference stays a reference, so that its place is its own
/// object and not a dictionary written in the holder.
fn kids(document: &Document, dict: &Dictionary) -> Vec<Object> {
    match dict.get("K") {
        Some(Object::Array(items)) => items.clone().to_vec(),
        Some(Object::Reference(id)) => match document.value_of(*id) {
            Object::Array(items) => items.to_vec(),
            Object::Null => Vec::new(),
            _ => vec![Object::Reference(*id)],
        },
        Some(Object::Null) | None => Vec::new(),
        Some(other) => vec![other.clone()],
    }
}

/// Where one structure element is written: the indirect object that holds it, and the positions
/// in `/K` that lead from that object's dictionary down to it through elements written directly
/// (§14.7.2 Table 355 lets `/K` hold a kid as a dictionary as well as a reference).
///
/// An element written directly has no object of its own to be restated in, so it is restated
/// inside its holder: the holder is written again with the element's entries removed at its
/// place.
///
/// A structure tree root written directly in the catalog (Table 29 does not require the root to
/// be indirect) holds its direct kids the same way: their holder is the catalog, `in_catalog` says
/// that the path starts at the catalog's `/StructTreeRoot` rather than at the holder's own
/// dictionary, and the restated root is written into the catalog (ADR 3845).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Place {
    holder: ObjectId,
    path: Vec<usize>,
    in_catalog: bool,
}

impl Place {
    /// The place of the kid at `position` of this element's `/K`, `kid` as written there.
    fn kid(&self, document: &Document, kid: &Object, position: usize) -> Option<Self> {
        match kid {
            Object::Reference(id) => Some(Self {
                // The object that holds the element, whatever it is named through (ADR 10362).
                holder: document.place_of(*id).0,
                path: Vec::new(),
                in_catalog: false,
            }),
            Object::Dictionary(_) => {
                let mut path = self.path.clone();
                path.push(position);
                Some(Self {
                    holder: self.holder,
                    path,
                    in_catalog: self.in_catalog,
                })
            }
            _ => None,
        }
    }

    /// The report's name for the element.
    fn named(&self) -> String {
        let at = self
            .path
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        if self.in_catalog {
            format!(
                "the structure element written directly in the /K of the structure tree root \
                 the catalog (object {}) states directly (at {at})",
                self.holder.number
            )
        } else if self.path.is_empty() {
            format!("structure element {}", self.holder.number)
        } else {
            format!(
                "the structure element written directly in object {}'s /K (at {at})",
                self.holder.number
            )
        }
    }
}

/// The object that holds what `dict` names under `key`: a page or an annotation, which is one object
/// whatever chain of references names it (§7.3.10, ADR 10362).
fn named_place(document: &Document, dict: &Dictionary, key: &str) -> Option<ObjectId> {
    let named = dict.get(key).and_then(Object::as_reference)?;
    Some(document.place_of(named).0)
}

/// Runs `edit` on the element at `path` below `dict`, followed through `/K` (see [`Place`]), and
/// answers what it answered, or `None` where `path` leads to no element.
fn at_path<T>(
    dict: &mut Dictionary,
    path: &[usize],
    edit: &mut dyn FnMut(&mut Dictionary) -> Option<T>,
) -> Option<T> {
    let Some((first, rest)) = path.split_first() else {
        return edit(dict);
    };
    let mut k = dict.remove("K")?;
    let kid = match &mut k {
        Object::Array(items) => std::sync::Arc::make_mut(items).get_mut(*first),
        single @ Object::Dictionary(_) if *first == 0 => Some(single),
        _ => None,
    };
    let answer = match kid {
        Some(Object::Dictionary(kid)) => at_path(kid, rest, edit),
        _ => None,
    };
    dict.insert(Name::new(&b"K"[..]), k);
    answer
}

/// What element `dict`'s content items amount to against what the removal reached (§14.7.5),
/// its child elements, with their places below `place`, added to `children`. `page` is the page
/// it states or inherits.
fn marks_of(
    document: &Document,
    dict: &Dictionary,
    (place, page): (&Place, Option<ObjectId>),
    (items, placements): (&[Item], &[(ObjectId, usize, ObjectId)]),
    gone: &Gone,
    children: &mut Vec<(Place, Dictionary, usize)>,
) -> Marks {
    // The form's own stream as written: a sequence reached in a placement copy is not in it.
    let reached = |page: Option<ObjectId>, stream: Option<ObjectId>, mcid: i64| {
        items.iter().find(|item| {
            Some(item.page) == page
                && item.reached.stream == stream
                && item.reached.mcid == mcid
                && item.reached.copy.is_none()
        })
    };
    let mut copies: Vec<Copied> = Vec::new();
    // Each copy's sequence already counted as one of this element's content items, as the copy's
    // page, its edit and the `/MCID`: an element may name the form's sequence once per page that
    // draws it, and the copy holds it once.
    let mut seen: Vec<(ObjectId, usize, i64)> = Vec::new();
    let mut marks = Marks::default();
    let mut reached_in_place = 0usize;
    let mut reached_copies: Vec<(ObjectId, usize, bool)> = Vec::new();
    let mut count = |hit: Option<bool>| {
        marks.items = marks.items.saturating_add(1);
        if let Some(whole) = hit {
            marks.reached = marks.reached.saturating_add(1);
            marks.whole = marks.whole.saturating_add(usize::from(whole));
        }
    };
    let mut in_place = |hit: Option<bool>| {
        reached_in_place = reached_in_place.saturating_add(usize::from(hit.is_some()));
        hit
    };
    for (position, kid) in kids(document, dict).iter().enumerate() {
        match crate::structure::resolved_kid(document, kid) {
            Object::Integer(mcid) => {
                count(in_place(
                    reached(page, None, mcid).map(|item| item.reached.whole),
                ));
            }
            Object::Dictionary(item) if item.get("MCID").is_some() => {
                let at = named_place(document, &item, "Pg").or(page);
                if gone.has_taken(document, at, &item) {
                    count(in_place(Some(true)));
                    continue;
                }
                let stream = gone.stream(at, &item);
                let mcid = document.integer_key(&item, "MCID");
                count(in_place(
                    mcid.and_then(|mcid| reached(at, stream, mcid))
                        .map(|item| item.reached.whole),
                ));
                // A form written as copies — one per placement the region met differently (ADR
                // 1363), or one for a page that does not own the form (ADR 1196): the sequence is
                // in each copy too, one content item more for each, and a copy that still shows
                // part of it is named to the element by the copy's own number (ADRs 3811, 3849).
                // The copy is matched by its stream whatever page the reference states, since
                // the copy's own parent-tree entry names this element either way.
                for copied in items
                    .iter()
                    .filter(|item| item.reached.stream == stream && Some(item.reached.mcid) == mcid)
                {
                    let Some(copy) = copied.reached.copy else {
                        continue;
                    };
                    let key = (copied.page, copy, copied.reached.mcid);
                    if seen.contains(&key) {
                        continue;
                    }
                    seen.push(key);
                    count(Some(copied.reached.whole));
                    reached_copies.push((copied.page, copy, copied.reached.whole));
                    if !copied.reached.whole {
                        copies.push(Copied {
                            page: copied.page,
                            copy,
                            mcid: copied.reached.mcid,
                        });
                    }
                }
                // A copy the removal reached no sequence of this element in holds the sequence
                // as the form does: one content item more, not reached, named the same way.
                for (copy_page, copy, form) in placements {
                    let Some(mcid) = mcid else {
                        break;
                    };
                    if Some(*form) != stream || seen.contains(&(*copy_page, *copy, mcid)) {
                        continue;
                    }
                    seen.push((*copy_page, *copy, mcid));
                    count(None);
                    copies.push(Copied {
                        page: *copy_page,
                        copy: *copy,
                        mcid,
                    });
                }
            }
            Object::Dictionary(item) if item.get("Obj").is_some() => {
                let taken = gone.has_taken(document, page, &item);
                count(in_place(taken.then_some(true)));
            }
            Object::Dictionary(child) => {
                children.extend(
                    place
                        .kid(document, kid, position)
                        .map(|place| (place, child, position)),
                );
            }
            _ => {}
        }
    }
    marks.copies = copies;
    marks.gone_at = gone_items(document, dict, page, items, gone);
    marks.reached_in_place = reached_in_place;
    marks.reached_copies = reached_copies;
    marks
}

/// The positions in `dict`'s `/K` of the content items that name nothing the output holds: a
/// sequence of the page's content the removal wrote again as an artifact (`super::marked`), an
/// object reference to an annotation it took (ADR 4429), and a sequence of such an annotation's
/// appearance (ADR 10635). `page` is the page `dict` states or
/// inherits.
fn gone_items(
    document: &Document,
    dict: &Dictionary,
    page: Option<ObjectId>,
    items: &[Item],
    gone: &Gone,
) -> Vec<usize> {
    let is_emptied = |page: Option<ObjectId>, stream: Option<ObjectId>, mcid: i64| {
        items.iter().any(|item| {
            Some(item.page) == page
                && item.reached.stream == stream
                && item.reached.mcid == mcid
                && item.reached.copy.is_none()
                && item.reached.gone
        })
    };
    kids(document, dict)
        .iter()
        .enumerate()
        .filter(
            |(_, kid)| match crate::structure::resolved_kid(document, kid) {
                Object::Integer(mcid) => is_emptied(page, None, mcid),
                Object::Dictionary(item) if item.get("MCID").is_some() => {
                    let at = named_place(document, &item, "Pg").or(page);
                    let stream = gone.stream(at, &item);
                    gone.has_taken(document, at, &item)
                        || document
                            .integer_key(&item, "MCID")
                            .is_some_and(|mcid| is_emptied(at, stream, mcid))
                }
                Object::Dictionary(item) => gone.has_taken(document, page, &item),
                _ => false,
            },
        )
        .map(|(position, _)| position)
        .collect()
}

/// One element to be written without entries: which, and whether all of its content went.
struct Restatement {
    place: Place,
    keys: Vec<&'static [u8]>,
    whole: bool,
    copies: Vec<Copied>,
    /// New elements to write into this element's `/K`, each after the kid at the position
    /// given, by the stand-in number [`split`] gave it.
    after: Vec<(usize, ObjectId)>,
    /// Positions of this element's `/K`, as the producer wrote it, whose kid goes: a content item
    /// naming nothing the output holds, or an element the removal emptied (ADR 4429).
    remove: Vec<usize>,
}

/// The `wanted` entry for `place`, added where there is none, with `keys` to leave out and, where
/// `marks` is given, whether every content item it marks was removed and the placement copies to
/// name; answers its index.
fn want(
    wanted: &mut Vec<Restatement>,
    place: &Place,
    keys: &[&'static [u8]],
    marks: Option<(bool, &[Copied])>,
) -> usize {
    let at = if let Some(at) = wanted.iter().position(|item| item.place == *place) {
        at
    } else {
        wanted.push(Restatement {
            place: place.clone(),
            keys: Vec::new(),
            whole: false,
            copies: Vec::new(),
            after: Vec::new(),
            remove: Vec::new(),
        });
        wanted.len().saturating_sub(1)
    };
    if let Some(item) = wanted.get_mut(at) {
        for key in keys {
            if !item.keys.contains(key) {
                item.keys.push(key);
            }
        }
        if let Some((whole, copies)) = marks {
            item.whole |= whole;
            item.copies.extend(copies.iter().copied());
        }
    }
    at
}

/// Marks the kids at `positions` of the `/K` of the element at `place` to be taken out of it.
fn want_removed(wanted: &mut Vec<Restatement>, place: &Place, positions: &[usize]) {
    if positions.is_empty() {
        return;
    }
    let at = want(wanted, place, &[], None);
    if let Some(item) = wanted.get_mut(at) {
        for position in positions {
            if !item.remove.contains(position) {
                item.remove.push(*position);
            }
        }
    }
}

/// Which of the walk's elements the removal emptied, by their index in it: every content item
/// each marked names nothing the output holds, every element below it is emptied too, and it
/// states no `/ID`, which the `/IDTree` names it by (§14.7.2 Table 355), so that it is written
/// with an empty `/K` instead, as `pdf_archive_convert`'s `removed_structure` writes one (ADR 4371). The walk's
/// order puts each element after its parent, so reading it backwards settles the kids first.
fn emptied(found: &[Found]) -> Vec<bool> {
    let mut pruned = vec![false; found.len()];
    for at in (0..found.len()).rev() {
        let Some(element) = found.get(at) else {
            continue;
        };
        let kids_emptied = element
            .kids
            .iter()
            .all(|kid| pruned.get(*kid).copied().unwrap_or(false));
        let emptied = (element.marks.items > 0 || !element.kids.is_empty())
            && element.marks.gone_at.len() == element.marks.items
            && kids_emptied
            && element.marks.copies.is_empty()
            && element.dict.get("ID").is_none();
        if let Some(slot) = pruned.get_mut(at) {
            *slot = emptied;
        }
    }
    pruned
}

/// Marks a producer's element inside a split's subtree to name each copy that still shows its
/// content whole, the copies it was split for left to the new elements (ADR 3925).
fn want_kept(
    wanted: &mut Vec<Restatement>,
    place: &Place,
    marks: &Marks,
    split_from: &HashSet<(ObjectId, usize)>,
) {
    let kept: Vec<Copied> = marks
        .copies
        .iter()
        .filter(|copied| !split_from.contains(&(copied.page, copied.copy)))
        .copied()
        .collect();
    if !kept.is_empty() {
        want(wanted, place, &[], Some((false, &kept)));
    }
}

/// Marks every ancestor of `place` to be written without the entries that describe its subtree.
fn want_ancestors(wanted: &mut Vec<Restatement>, parents: &HashMap<Place, Place>, place: &Place) {
    let mut at = parents.get(place);
    let mut depth = 0;
    while let Some(ancestor) = at
        && depth < MAX_DEPTH
    {
        depth = depth.saturating_add(1);
        want(wanted, ancestor, &ELEMENT_DESCRIBING, None);
        at = parents.get(ancestor);
    }
}

/// What [`elements`] restates of the structure tree.
#[derive(Default)]
pub(super) struct Elements {
    /// The objects written again, the new elements of a split among them (their ids the stand-in
    /// numbers of [`split`]).
    pub(super) restated: Vec<Restated>,
    /// Each sequence of a page's copy whose parent-tree entry names a split's new element.
    pub(super) moved: Vec<Moved>,
    /// The elements the removal emptied that are objects of their own, taken out of their
    /// parents' `/K`: each is written as `null`, so that every parent-tree entry naming it names
    /// nothing (§7.3.10, ADR 4429).
    pub(super) pruned: Vec<ObjectId>,
    /// Each element ISO 14289 requires a description of that the output keeps without the one
    /// the producer wrote, because that description covered what the removal took (A1767).
    pub(super) undescribed: Vec<String>,
    /// What the output keeps of the elements the removal reached.
    pub(super) kept: Kept,
}

/// What the output keeps that an element the removal reached states of its content, for the report.
#[derive(Default)]
pub(super) struct Kept {
    /// Each description the class map still gives an element, or a field's other widget still shows.
    pub(super) descriptions: Vec<String>,
    /// Each kept element's associated files (§14.13.6).
    pub(super) files: Vec<String>,
    /// Those of the elements the removal emptied, which are not written.
    pub(super) lost: Vec<LostFiles>,
}

/// One element the walk found, with what it needs once every element has been read.
struct Found {
    place: Place,
    marks: Marks,
    /// The element as written, for a split's new element to be made from.
    dict: Dictionary,
    /// Its kids that are elements, by their index in the walk.
    kids: Vec<usize>,
}

/// The structure elements whose content the removal reached, and their ancestors, each written
/// without what describes that content (§14.7.2 Table 355, §14.9.3–§14.9.5) — an element written
/// directly in its parent's `/K` restated inside the object that holds it.
///
/// Where the catalog (object `catalog_id`) states the structure tree root directly, the elements
/// written directly in the root's `/K` are restated inside it, and the answer for them carries
/// `catalog_id` with the restated *root* as its dictionary: the caller writes it into the catalog.
///
/// `placements` are the placement copies of forms (ADR 1363), each as its page, the page's form
/// edit and the form: an element marking a sequence of the form is given a reference to each
/// copy that still holds the sequence, reached or not, so that the structure tree names every
/// content item the copy's own parent-tree entry names (§14.7.5.4, ADR 3846).
///
/// An element the removal reached only in copies that `keyed` gives a parent-tree entry of their
/// own, while the producer's form stays for what else draws it, is split instead ([`split`]):
/// the new elements are numbered from `stand_in`, a number the source does not use.
///
/// # Errors
///
/// [`Refusal::Assembly`] where the tree is past what [`walk`] follows.
pub(super) fn elements(
    document: &Document,
    (catalog_id, catalog): (ObjectId, &Dictionary),
    (items, placements): (&[Item], &[(ObjectId, usize, ObjectId)]),
    gone: &Gone,
    (keyed, stand_in): (&HashSet<(ObjectId, usize)>, u32),
) -> Result<Elements, Refusal> {
    let Some(root) = catalog.get("StructTreeRoot") else {
        return Ok(Elements::default());
    };
    let tree = document.resolve(root);
    let Some(tree) = tree.as_dict() else {
        return Ok(Elements::default());
    };
    let Walked {
        parents,
        within,
        found,
    } = walk(
        document,
        (
            tree,
            root.as_reference()
                .map(|root| document.place_of(root).0)
                .ok_or(catalog_id),
        ),
        (items, placements),
        gone,
    )?;

    let pruned = emptied(&found);
    let mut wanted: Vec<Restatement> = Vec::new();
    let mut new_elements: Vec<Restated> = Vec::new();
    let mut moved: Vec<Moved> = Vec::new();
    let mut next = stand_in;
    // The copies each element inside a split's subtree was split for: its content in them is
    // the new elements' (the walk's order puts a subtree's top before the rest of it).
    let mut owned: HashMap<usize, HashSet<(ObjectId, usize)>> = HashMap::new();
    let subject = split::Subject {
        document,
        items,
        placements,
        keyed,
    };
    for at in 0..found.len() {
        let Some(Found {
            place, marks, dict, ..
        }) = found.get(at)
        else {
            continue;
        };
        if let Some(split_from) = owned.get(&at) {
            want_kept(&mut wanted, place, marks, split_from);
            continue;
        }
        if want_pruned(&mut wanted, (&parents, &within), (place, &pruned, at)) {
            continue;
        }
        if marks.reached == 0 {
            if !marks.copies.is_empty() {
                want(&mut wanted, place, &[], Some((false, &marks.copies)));
            }
            continue;
        }
        let subtree = split::subtree(&found, at);
        // A split's new elements need numbers the source does not use.
        let split = subject
            .copies_split(&found, &subtree, dict)
            .filter(|_| next < u32::MAX);
        let Some(split_from) = split else {
            want_described(&mut wanted, &parents, place, marks);
            continue;
        };
        for member in &subtree {
            owned.insert(*member, split_from.clone());
        }
        want_kept(&mut wanted, place, marks, &split_from);
        // An ancestor's `/Alt`, `/ActualText` and `/E` describe the subtree's words together, the
        // removed ones among them, whether a copy is split off below or every reached copy took
        // the subtree whole (ADR 3925, 2391-Y04).
        want_ancestors(&mut wanted, &parents, place);
        let Some((container, position)) = within.get(place) else {
            continue;
        };
        let parent = dict.get("P").cloned().unwrap_or(Object::Null);
        // Where every copy the removal reached took what it held of the subtree whole, no copy
        // holds any of its content, and the producer's elements still describe what the form
        // shows: there is nothing to split off.
        let Some(mirror) = subject.mirror(dict, parent, &split_from, &mut next) else {
            continue;
        };
        let at = want(&mut wanted, container, &[], None);
        if let Some(item) = wanted.get_mut(at) {
            item.after.push((*position, mirror.top));
        }
        moved.extend(mirror.moved);
        for mut element in mirror.restated {
            element.detail = format!(
                "{} written for the content {} page copies of a form the removal reached still \
                 hold of {}, which keeps its own for the form other pages draw",
                element.detail,
                split_from.len(),
                place.named()
            );
            new_elements.push(element);
        }
    }
    Ok(written(
        document,
        tree,
        (wanted, &found, &pruned),
        (new_elements, moved),
    ))
}

/// An element that lost content and is not split: what describes it, and its ancestors, in words
/// is to be written out of it, and what was taken out of its `/K` with it.
fn want_described(
    wanted: &mut Vec<Restatement>,
    parents: &HashMap<Place, Place>,
    place: &Place,
    marks: &Marks,
) {
    let mut keys: Vec<&'static [u8]> = ELEMENT_DESCRIBING.to_vec();
    keys.push(b"T");
    want(
        wanted,
        place,
        &keys,
        Some((marks.whole == marks.items, &marks.copies)),
    );
    want_removed(wanted, place, &marks.gone_at);
    want_ancestors(wanted, parents, place);
}

/// Where `pruned` says the walk's element `at` was emptied, marks it at `place` to be taken out
/// of the `/K` that holds it, and its ancestors to be written without their `/Alt`, `/ActualText`
/// and `/E`, which described its content with the rest of their subtree's; answers whether it was.
fn want_pruned(
    wanted: &mut Vec<Restatement>,
    (parents, within): (&HashMap<Place, Place>, &Within),
    (place, pruned, at): (&Place, &[bool], usize),
) -> bool {
    if !pruned.get(at).copied().unwrap_or(false) {
        return false;
    }
    want_ancestors(wanted, parents, place);
    if let Some((container, position)) = within.get(place) {
        want_removed(wanted, container, &[*position]);
    }
    true
}

/// Each element's container and its position in the container's `/K`, by the element's place.
type Within = HashMap<Place, (Place, usize)>;

/// What [`elements`] answers: the `wanted` restatements written, none inside an emptied element,
/// which is written nowhere, with a split's `new_elements` after them.
fn written(
    document: &Document,
    tree: &Dictionary,
    (mut wanted, found, pruned): (Vec<Restatement>, &[Found], &[bool]),
    (new_elements, moved): (Vec<Restated>, Vec<Moved>),
) -> Elements {
    let emptied_places: HashSet<&Place> = found
        .iter()
        .zip(pruned)
        .filter(|(_, pruned)| **pruned)
        .map(|(element, _)| &element.place)
        .collect();
    wanted.retain(|item| !emptied_places.contains(&item.place));
    let undescribing: HashSet<&Place> = wanted
        .iter()
        .filter(|item| item.keys.contains(&&b"Alt"[..]))
        .map(|item| &item.place)
        .collect();
    let lost = found
        .iter()
        .filter(|element| emptied_places.contains(&element.place))
        .filter_map(|element| {
            Some(LostFiles {
                owner: format!(
                    "{}, whose whole content the removal took, named",
                    element.place.named()
                ),
                files: stated_files(document, &element.dict)?,
                said: false,
            })
        })
        .collect();
    let files = found
        .iter()
        .filter(|element| undescribing.contains(&element.place))
        .filter_map(|element| {
            let files = stated_files(document, &element.dict)?;
            Some(format!(
                "{}, part of whose content the removal took, names {} in its /AF",
                element.place.named(),
                file_names(document, &files)
            ))
        })
        .collect();
    let descriptions = class_descriptions(
        document,
        tree,
        found
            .iter()
            .filter(|element| undescribing.contains(&element.place)),
    );
    let mut undescribed = Vec::new();
    let mut restated = restate(document, &wanted, tree, &mut undescribed);
    for element in &new_elements {
        if requires_description(document, tree, &element.dict) {
            undescribed.push(format!(
                "structure element {} written for a placement copy of a form",
                element.id.number
            ));
        }
    }
    restated.extend(new_elements);
    // In the walk's order and not the set's, whose order changes with every run: each takes the
    // next object number of the output (ADR 10213).
    let pruned = found
        .iter()
        .zip(pruned)
        .filter(|(element, pruned)| {
            **pruned && element.place.path.is_empty() && !element.place.in_catalog
        })
        .map(|(element, _)| element.place.holder)
        .collect();
    Elements {
        restated,
        moved,
        pruned,
        undescribed,
        kept: Kept {
            descriptions,
            files,
            lost,
        },
    }
}

/// Whether ISO 14289 requires `element`, through the root `tree`'s `/RoleMap` (§14.8.6.2, Table
/// 354), to be described: part 1 section 7.3, "Figure tags shall include an alternative
/// representation or replacement text", and section 7.7's `Formula`; part 2 section 8.2.5.28.2, "A
/// Figure structure element shall have at least one of the following properties".
fn requires_description(document: &Document, tree: &Dictionary, element: &Dictionary) -> bool {
    let role_map = document.get_key(tree, "RoleMap");
    let mut kind = document.get_key(element, "S").as_name().cloned();
    for _ in 0..MAX_DEPTH {
        let Some(name) = kind.as_ref() else {
            return false;
        };
        if matches!(name.as_bytes(), b"Figure" | b"Formula") {
            return true;
        }
        kind = role_map
            .as_dict()
            .and_then(|map| map.get_by_name(name))
            .and_then(Object::as_name)
            .cloned();
    }
    false
}

/// What [`walk`] found of the structure tree.
struct Walked {
    /// Each element's parent, the root's kids having none.
    parents: HashMap<Place, Place>,
    /// The element whose `/K` holds each element, the root for the root's kids, and its position
    /// there.
    within: HashMap<Place, (Place, usize)>,
    /// Every element, in the walk's order, a subtree's top before the rest of it.
    found: Vec<Found>,
}

/// The most elements written directly in a `/K` one tree is read for.
///
/// An element that is an object of its own is read once. One written directly is known by its
/// place, and an array two elements name as their `/K` gives each of its direct elements a place
/// under both, so a few such arrays naming one another hold more places than a file has bytes. A
/// producer writes the elements that mark content as objects, because the parent tree names each
/// by reference (§14.7.5.4).
const MOST_DIRECT_ELEMENTS: usize = 1 << 18;

/// Every element of the structure tree `tree` (the root `Ok` names, or written in the catalog `Err`
/// names), breadth first, with what its content items amount to against `items` ([`marks_of`]).
///
/// # Errors
///
/// [`Refusal::Assembly`] past [`MOST_DIRECT_ELEMENTS`], or [`MAX_DEPTH`] elements written directly
/// in one another: a description left unread would be written over what the removal took
/// (ADR 9622).
fn walk(
    document: &Document,
    (tree, root): (&Dictionary, Result<ObjectId, ObjectId>),
    (items, placements): (&[Item], &[(ObjectId, usize, ObjectId)]),
    gone: &Gone,
) -> Result<Walked, Refusal> {
    // Breadth first from the root, each element with its place, the page it inherits, its
    // parent's place, and the element whose `/K` holds it (the root's for the root's kids) with
    // its position there.
    let (root_place, mut queue) = root_kids(document, tree, root);
    let mut direct = 0usize;
    let mut seen: HashSet<Place> = HashSet::new();
    let mut parents: HashMap<Place, Place> = HashMap::new();
    let mut within: HashMap<Place, (Place, usize)> = HashMap::new();
    // Every element, in the walk's order, and each one's kids by their index in it.
    let mut found: Vec<Found> = Vec::new();
    let mut index: HashMap<Place, usize> = HashMap::new();
    while let Some(Queued {
        place,
        dict,
        inherited,
        parent,
        position,
    }) = queue.pop_front()
    {
        if !seen.insert(place.clone()) {
            continue;
        }
        within.insert(
            place.clone(),
            (
                parent.clone().unwrap_or_else(|| root_place.clone()),
                position,
            ),
        );
        if let Some(parent) = parent {
            parents.insert(place.clone(), parent);
        }
        let page = named_place(document, &dict, "Pg").or(inherited);
        let mut children = Vec::new();
        let marks = marks_of(
            document,
            &dict,
            (&place, page),
            (items, placements),
            gone,
            &mut children,
        );
        direct = direct.saturating_add(
            children
                .iter()
                .filter(|(child, ..)| !child.path.is_empty())
                .count(),
        );
        if direct > MOST_DIRECT_ELEMENTS || place.path.len() > MAX_DEPTH {
            return Err(Refusal::Assembly(format!(
                "§14.7.2: the structure tree writes more than {MOST_DIRECT_ELEMENTS} elements \
                 directly in their parents' /K, or more than {MAX_DEPTH} in one another, counting \
                 one again for each element whose /K leads to it; the redaction does not write a \
                 tree whose descriptions it has not read"
            )));
        }
        queue.extend(children.into_iter().map(|(child, dict, position)| Queued {
            place: child,
            dict,
            inherited: page,
            parent: Some(place.clone()),
            position,
        }));
        index.insert(place.clone(), found.len());
        found.push(Found {
            place,
            marks,
            dict,
            kids: Vec::new(),
        });
    }
    for at in 0..found.len() {
        let parent = found
            .get(at)
            .and_then(|element| parents.get(&element.place))
            .and_then(|parent| index.get(parent))
            .copied();
        if let Some(element) = parent.and_then(|parent| found.get_mut(parent)) {
            element.kids.push(at);
        }
    }
    Ok(Walked {
        parents,
        within,
        found,
    })
}

/// One element waiting in [`walk`].
struct Queued {
    place: Place,
    dict: Dictionary,
    /// The page its parent states or inherits.
    inherited: Option<ObjectId>,
    /// Its parent's place, `None` for a kid of the root.
    parent: Option<Place>,
    /// Its position in the `/K` that holds it.
    position: usize,
}

/// The structure tree root `tree`'s place, and its kids, each with its place: the root is the
/// object `Ok` names, or is written directly in the catalog `Err` names (see [`Place`]).
fn root_kids(
    document: &Document,
    tree: &Dictionary,
    root: Result<ObjectId, ObjectId>,
) -> (Place, VecDeque<Queued>) {
    let root_place = Place {
        holder: root.unwrap_or_else(|catalog| catalog),
        path: Vec::new(),
        in_catalog: root.is_err(),
    };
    let mut queue = VecDeque::new();
    for (position, kid) in kids(document, tree).iter().enumerate() {
        if let (Some(place), Some(dict)) = (
            root_place.kid(document, kid, position),
            document.resolve(kid).as_dict(),
        ) {
            queue.push_back(Queued {
                place,
                dict: dict.clone(),
                inherited: None,
                parent: None,
                position,
            });
        }
    }
    (root_place, queue)
}

/// Each holder of the `wanted` elements written again without their keys, with what to say. A
/// holder whose elements stand in a root the catalog states directly is that root, `tree`.
///
/// A split's new element is written into its container's `/K` after the producer's element once
/// every entry is left out, the deepest first and from the end of each `/K`, so that no place
/// still to be written to moves; the placement copies to name, which are added after the output
/// is numbered, have their places moved past each new element.
fn restate(
    document: &Document,
    wanted: &[Restatement],
    tree: &Dictionary,
    undescribed: &mut Vec<String>,
) -> Vec<Restated> {
    let mut holders: Vec<ObjectId> = wanted.iter().map(|item| item.place.holder).collect();
    holders.sort_by_key(|id| (id.number, id.generation));
    holders.dedup();
    let mut out = Vec::new();
    for holder in holders {
        let in_catalog = wanted
            .iter()
            .any(|item| item.place.holder == holder && item.place.in_catalog);
        let dict = if in_catalog {
            Some(tree.clone())
        } else {
            document.get(holder).as_dict().cloned()
        };
        let Some(mut dict) = dict else {
            continue;
        };
        let mut details = Vec::new();
        let mut added = Vec::new();
        let mut insertions: Vec<(Vec<usize>, ObjectId)> = Vec::new();
        for item in wanted.iter().filter(|item| item.place.holder == holder) {
            added.extend(
                item.copies
                    .iter()
                    .map(|copied| (item.place.path.clone(), *copied)),
            );
            if !item.copies.is_empty() {
                details.push(format!(
                    "{} given a reference to each of {} placement copies of a form that still \
                     hold its content, whole or in part",
                    item.place.named(),
                    item.copies.len()
                ));
            }
            for (position, id) in &item.after {
                let mut at = item.place.path.clone();
                at.push(*position);
                insertions.push((at, *id));
                details.push(format!(
                    "{} given a new structure element in its /K, after the kid at {position}",
                    item.place.named()
                ));
            }
            let dropped = at_path(&mut dict, &item.place.path, &mut |element| {
                undescribe(document, tree, element, &item.keys)
            });
            let Some((dropped, required)) = dropped else {
                continue;
            };
            if required {
                undescribed.push(item.place.named());
            }
            let how = if item.whole {
                "every content item it marks was removed"
            } else {
                "part of the content it covers was removed, and the description covers that part \
                 too"
            };
            details.push(format!(
                "{}'s {} not written; {how}",
                item.place.named(),
                dropped.join(" and ")
            ));
        }
        let removals = removals(wanted, holder, &mut details);
        insertions.sort_by(|a, b| b.0.cmp(&a.0));
        for (at, id) in &insertions {
            let Some((position, container)) = at.split_last() else {
                continue;
            };
            let inserted = at_path(&mut dict, container, &mut |element| {
                split::insert_after(document, element, *position, *id)
            });
            if inserted.is_some() {
                split::shift(&mut added, container, *position);
            }
        }
        take_removed(document, &mut dict, removals, &mut added);
        if !details.is_empty() {
            out.push(Restated {
                id: holder,
                dict,
                detail: details.join("; "),
                added,
                kids_added: Vec::new(),
                parent_tree_kids: Vec::new(),
                filled: Vec::new(),
            });
        }
    }
    out
}

/// The kids to take out of each `/K` of the elements `holder` writes, as the path to the element
/// and the positions once a split's new elements are in, each said in `details`.
fn removals(
    wanted: &[Restatement],
    holder: ObjectId,
    details: &mut Vec<String>,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    let mut out = Vec::new();
    for item in wanted.iter().filter(|item| item.place.holder == holder) {
        if item.remove.is_empty() {
            continue;
        }
        // A split's element is written after the kid at its position, so each producer kid past
        // it is one further on once the insertions are made.
        let positions = item
            .remove
            .iter()
            .map(|removed| {
                let before = item.after.iter().filter(|(at, _)| at < removed).count();
                removed.saturating_add(before)
            })
            .collect();
        out.push((item.place.path.clone(), positions));
        details.push(format!(
            "{} written without {} kid(s) of its /K that named only what the removal took",
            item.place.named(),
            item.remove.len()
        ));
    }
    out
}

/// Takes each of `removals`' kids out of the `/K` below `dict` it names, the deepest `/K` first so
/// that no path still to be followed passes a kid taken out, and moves each place in `added`
/// past one back over it.
fn take_removed(
    document: &Document,
    dict: &mut Dictionary,
    mut removals: Vec<(Vec<usize>, Vec<usize>)>,
    added: &mut [(Vec<usize>, Copied)],
) {
    removals.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    for (container, mut positions) in removals {
        positions.sort_unstable_by(|a, b| b.cmp(a));
        positions.dedup();
        let taken = at_path(dict, &container, &mut |element| {
            take_kids(document, element, &positions);
            Some(())
        });
        if taken.is_some() {
            for position in &positions {
                unshift(added, &container, *position);
            }
        }
    }
}

/// `element`'s `/K` without the kids at `positions`, which run from the last: `/K` goes where
/// nothing is left in it.
fn take_kids(document: &Document, element: &mut Dictionary, positions: &[usize]) {
    let mut list = kids(document, element);
    for position in positions {
        if *position < list.len() {
            list.remove(*position);
        }
    }
    if list.is_empty() {
        element.remove("K");
    } else {
        element.insert(Name::new(&b"K"[..]), Object::Array(list.into()));
    }
}

/// Moves every place in `added` that lies past `position` of the `/K` at `container` one back,
/// over the kid taken out there.
fn unshift(added: &mut [(Vec<usize>, Copied)], container: &[usize], position: usize) {
    for (path, _) in added.iter_mut() {
        if path.starts_with(container)
            && let Some(step) = path.get_mut(container.len())
            && *step > position
        {
            *step = step.saturating_sub(1);
        }
    }
}

/// The text the removal took: for each stretch of consecutive codes it removed, the readback
/// from the first code's start to the last code's end, one run per line of it, each trimmed.
///
/// The range rather than the codes' own spans joined, because a sequence with §14.9.4's
/// `/ActualText` reads back its replacement once for all of its codes, and the separators the
/// interpreter inferred between words belong to the run. Under a replacement the run is the whole
/// replacement even where the region took part of its codes: §14.9.4 makes the value a character
/// substitution for the whole content the sequence encloses, and nothing maps a part of the value
/// to a part of the codes (ADR 3810).
///
/// Where the region took a part of a word, the word is given whole as well, since it is whole wherever
/// else it stands, and so is a word that a hyphen parts at the end of a line (ADR 10698).
pub(super) fn removed_runs(interpretation: &Interpretation, removed: &[usize]) -> Vec<String> {
    let mut indices: Vec<usize> = removed.to_vec();
    indices.sort_unstable();
    indices.dedup();
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    let mut last: Option<usize> = None;
    for index in indices {
        let Some(span) = interpretation
            .text_layer
            .get(index)
            .map(|placed| placed.span.clone())
        else {
            continue;
        };
        match ranges.last_mut() {
            Some(range) if last.is_some_and(|last| last.saturating_add(1) == index) => {
                range.start = range.start.min(span.start);
                range.end = range.end.max(span.end);
            }
            _ => ranges.push(span),
        }
        last = Some(index);
    }
    let text = interpretation.text.as_str();
    let mut out: Vec<String> = Vec::new();
    for range in ranges {
        let whole = with_whole_words(text, range.clone());
        for range in [range, whole] {
            let taken = text.get(range).unwrap_or_default();
            out.extend(taken.lines().map(|line| line.trim().to_owned()));
            out.extend(parted_words(taken));
        }
    }
    out.retain(|run| run.chars().any(char::is_alphanumeric));
    out.sort();
    out.dedup();
    out
}

/// The most characters a word goes on for past a region's edge.
const PAST_THE_EDGE: usize = 64;

/// `range` of `text` with what goes on past its ends of the words it begins and ends in, also behind a
/// hyphen at the end of a line. Where words are written without spaces it is `range` itself.
fn with_whole_words(text: &str, range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let taken = text.get(range.clone()).unwrap_or_default();
    let mut out = range.clone();
    let is_line_end = |c: char| matches!(c, '\n' | '\r');
    let is_word = |c: char| is_in_a_word(c) || is_hyphen(c) || is_line_end(c);
    if taken.starts_with(is_word) {
        let head = text.get(..range.start).unwrap_or_default();
        let before = head.chars().rev().take(PAST_THE_EDGE);
        // A hyphen alone is a mark of this line, and with the line's end it parts a word.
        let mut waits = 0usize;
        let mut is_parted = false;
        for c in before {
            if is_in_a_word(c) {
                if waits > 0 && !is_parted {
                    break;
                }
                out.start = out.start.saturating_sub(waits.saturating_add(c.len_utf8()));
                (waits, is_parted) = (0, false);
            } else if is_line_end(c) || (is_hyphen(c) && waits > 0) {
                is_parted |= is_hyphen(c);
                waits = waits.saturating_add(c.len_utf8());
            } else {
                break;
            }
        }
    }
    if taken.ends_with(is_word) {
        let tail = text.get(range.end..).unwrap_or_default();
        let mut waits = 0usize;
        let mut is_parted = taken.trim_end_matches(is_line_end).ends_with(is_hyphen);
        let mut is_ended = taken.ends_with(is_line_end);
        for c in tail.chars().take(PAST_THE_EDGE) {
            if is_in_a_word(c) {
                if (waits > 0 || is_ended) && !(is_parted && is_ended) {
                    break;
                }
                out.end = out.end.saturating_add(waits).saturating_add(c.len_utf8());
                (waits, is_parted, is_ended) = (0, false, false);
                continue;
            }
            if is_hyphen(c) && waits == 0 {
                is_parted = true;
            } else if is_line_end(c) {
                is_ended = true;
            } else {
                break;
            }
            waits = waits.saturating_add(c.len_utf8());
        }
    }
    out
}

/// Each word of `taken` that a hyphen parts at the end of a line, in one piece.
fn parted_words(taken: &str) -> impl Iterator<Item = String> {
    let next = taken.lines().skip(1).map(str::trim);
    let lines = taken.lines().map(str::trim).zip(next);
    lines.filter_map(|(line, next)| {
        let head = line.strip_suffix(is_hyphen)?;
        let from = head.rfind(|c: char| !is_in_a_word(c));
        // not a repair: a line of one word has it from its start.
        let from = from.map_or(0, |at| {
            at.saturating_add(head.get(at..).map_or(0, first_length))
        });
        let to = next.find(|c: char| !is_in_a_word(c)).unwrap_or(next.len());
        let (head, tail) = (head.get(from..)?, next.get(..to)?);
        (!head.is_empty() && !tail.is_empty()).then(|| format!("{head}{tail}"))
    })
}

/// The length of the first character of `text`.
fn first_length(text: &str) -> usize {
    text.chars().next().map_or(0, char::len_utf8)
}

/// Whether `text` holds `run` as words of its own: neither end continues a word of `text`.
///
/// Letter case is not compared: a script that spells `Secret` restates a removed `SECRET` as surely as
/// one that spells `SECRET` does (2324-D08). It is asked of scripts alone, whose finds refuse the file;
/// what the report names is found by [`super::words`].
fn holds(text: &str, run: &str) -> bool {
    let text = text.to_lowercase();
    let run = run.to_lowercase();
    text.match_indices(run.as_str()).any(|(at, _)| {
        let before = text.get(..at).and_then(|head| head.chars().next_back());
        let after = text
            .get(at.saturating_add(run.len())..)
            .and_then(|tail| tail.chars().next());
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// `bytes` read every way a PDF writes text: as §7.9.2.2 text, as Latin-1, as UTF-8, and as
/// UTF-16 of either byte order.
fn readings(bytes: &[u8]) -> Vec<String> {
    let units = |big: bool| -> String {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| {
                if big {
                    u16::from_be_bytes(*pair)
                } else {
                    u16::from_le_bytes(*pair)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    vec![
        pdf_syntax::text_string(bytes),
        bytes.iter().copied().map(char::from).collect(),
        String::from_utf8_lossy(bytes).into_owned(),
        units(true),
        units(false),
    ]
}

/// Whether `bytes` are the code of a natural language (§14.9.2.2) and no words: parts of at most eight
/// letters or digits, the first of two or three letters.
fn is_language(bytes: &[u8]) -> bool {
    let is_part = |part: &[u8]| part.len() <= 8 && part.iter().all(u8::is_ascii_alphanumeric);
    let mut parts = bytes.split(|byte| *byte == b'-');
    let is_first =
        |first: &[u8]| (2..=3).contains(&first.len()) && first.iter().all(u8::is_ascii_alphabetic);
    parts.next().is_some_and(is_first) && parts.all(is_part)
}

/// Adds to `held` the words of the entry `key` of a dictionary: those of the strings it holds, at any
/// depth, and those of the name of a destination, which somebody chose (§12.3.2.4).
fn read_entry((key, value): (&Name, &Object), sought: &Sought, depth: usize, held: &mut Held) {
    match value {
        Object::String(bytes) if key.as_bytes() == b"Lang" && is_language(bytes) => {}
        Object::Name(name) if matches!(key.as_bytes(), b"Dest" | b"D") => {
            sought.read_bytes(name.as_bytes(), false, held);
        }
        value => read_strings(value, sought, depth, held),
    }
}

/// Adds to `held` the words of every string `object` holds, at any depth, and of the names of
/// destinations.
fn read_strings(object: &Object, sought: &Sought, depth: usize, held: &mut Held) {
    if depth >= MAX_DEPTH {
        return;
    }
    let next = depth.saturating_add(1);
    match object {
        Object::String(bytes) => sought.read_bytes(bytes, false, held),
        Object::Array(items) => {
            for item in items.iter() {
                read_strings(item, sought, next, held);
            }
        }
        Object::Dictionary(dict) => {
            for entry in dict.iter() {
                read_entry(entry, sought, next, held);
            }
        }
        Object::Stream(stream) => {
            for entry in stream.dict.iter() {
                read_entry(entry, sought, next, held);
            }
        }
        _ => {}
    }
}

/// Whether a stream is read for the removed text: every stream but those that draw the pages and
/// those that hold no words (2324-D07).
///
/// A page's content stream, and a form, pattern, shading or Type 3 glyph its resources reach,
/// draw the page, and the page outside the region is the reader's to see. An image and a font
/// program hold no words. Everything else is read whatever its `/Type` says, because Table 44
/// makes an embedded file stream's `/Type` optional, and a script (§12.6.4.17's `/JS` as a
/// stream), an XFA packet, a kept annotation's appearance and a `/PieceInfo` data stream state none
/// at all. `path` is the object's first path from the catalog, which names the key it was reached
/// by, and `draws` whether that path passed through a key that draws a page.
fn is_text_data(document: &Document, dict: &Dictionary, path: &str, draws: bool) -> bool {
    let named = |key: &str| document.get_key(dict, key);
    if named("Type")
        .as_name()
        .is_some_and(|name| matches!(name.as_bytes(), b"Metadata" | b"EmbeddedFile"))
    {
        return true;
    }
    if named("Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Image")
    {
        return false;
    }
    let last = path
        .rsplit(' ')
        .next()
        .unwrap_or_default()
        .trim_end_matches("[]");
    !(draws
        || matches!(
            last,
            "/Contents" | "/FontFile" | "/FontFile2" | "/FontFile3" | "/Thumb"
        ))
}

/// The resource keys whose values draw a page rather than state text about it ([`is_text_data`]).
const DRAWING_KEYS: [&str; 5] = ["XObject", "Pattern", "Shading", "CharProcs", "ColorSpace"];

/// The longest path a place is named by; past it the path keeps its end, which names the keys the
/// object was last reached by, and says that its start was left out.
const PATH_SHOWN: usize = 512;

/// One step of the search's path from the catalog: what it names, and whether any key on it draws
/// a page.
#[derive(Clone)]
struct Path {
    text: String,
    draws: bool,
    /// Whether the object last resolved is in the output.
    is_written: bool,
}

impl Path {
    /// The path one key further on.
    fn key(&self, key: &str) -> Self {
        Self {
            text: shown(if self.text.is_empty() {
                format!("/{key}")
            } else {
                format!("{} /{key}", self.text)
            }),
            draws: self.draws || DRAWING_KEYS.contains(&key),
            is_written: self.is_written,
        }
    }

    /// The path one array element further on.
    fn element(&self) -> Self {
        Self {
            text: shown(format!("{}[]", self.text)),
            draws: self.draws,
            is_written: self.is_written,
        }
    }

    /// The path in words, each key that holds a word of `sought` left out: the report is one more place
    /// that a word could stand in.
    fn said(&self, sought: &Sought) -> String {
        if self.text.is_empty() {
            return "the catalog".to_owned();
        }
        let said = |key: &str| {
            let mut held = Held::new();
            sought.read_name(key.trim_end_matches("[]").as_bytes(), &mut held);
            if held.is_empty() {
                key.to_owned()
            } else {
                "/\u{2026}".to_owned()
            }
        };
        self.text.split(' ').map(said).collect::<Vec<_>>().join(" ")
    }

    /// Whether the dictionary at this path names resources of one kind (§7.8.3, Table 34).
    fn is_a_table_of_resources(&self) -> bool {
        const KINDS: [&str; 7] = [
            "/ColorSpace",
            "/ExtGState",
            "/Font",
            "/Pattern",
            "/Properties",
            "/Shading",
            "/XObject",
        ];
        let mut keys = self.text.rsplit(' ');
        keys.next().is_some_and(|key| KINDS.contains(&key)) && keys.next() == Some("/Resources")
    }
}

/// `text`, or its last [`PATH_SHOWN`] bytes after an ellipsis where it is longer.
fn shown(text: String) -> String {
    if text.len() <= PATH_SHOWN {
        return text;
    }
    let mut start = text.len().saturating_sub(PATH_SHOWN);
    while !text.is_char_boundary(start) {
        start = start.saturating_add(1);
    }
    format!("\u{2026}{}", text.get(start..).unwrap_or_default())
}

/// How an object of the source stands in the output.
pub(super) enum Crossed {
    /// As the producer wrote it.
    Unchanged,
    /// As the removal wrote it: this object, in the output's numbering.
    Restated(Object),
    /// Not at all.
    Not,
}

/// The entries of `object`'s dictionary that hold a word of `sought`, each by its key, with the words.
fn entries_that_hold(object: &Object, sought: &Sought) -> Vec<(String, Held)> {
    let dict = match object {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return Vec::new(),
    };
    let held = |entry: (&Name, &Object)| {
        let mut held = Held::new();
        read_entry(entry, sought, 0, &mut held);
        let key = String::from_utf8_lossy(entry.0.as_bytes());
        (!held.is_empty()).then(|| (format!("/{key}"), held))
    };
    dict.iter().filter_map(held).collect()
}

/// A place that still holds words the removal took: a phrase that names it, and the words.
pub(super) struct Survivor {
    pub(super) named: String,
    pub(super) held: Held,
}

/// What [`survivors`] found.
#[derive(Default)]
pub(super) struct Survivors {
    /// Each place that still holds what the removal took.
    pub(super) places: Vec<Survivor>,
    /// Each attached file, and other data, that could not be read for it.
    pub(super) unsearched: Vec<String>,
}

/// The most places named for one word. A word that stands in more is a common one, or one that the
/// person will search for now that they know of it.
const MAX_OF_A_WORD: usize = 16;

/// The most places the lines of a report name, and one line.
const MAX_PLACES: usize = 48;
const PLACES_A_LINE: usize = 8;

/// `places` as the lines of the report name them, and how many are left out.
///
/// The places that hold the rarest word come first: a name stands in a few places and a common word in
/// hundreds, so what a person most needs to know of is not behind what tells them little.
pub(super) fn named_places(mut places: Vec<Survivor>) -> (Vec<String>, usize) {
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for word in places.iter().flat_map(|place| &place.held) {
        let count = counts.entry(*word).or_default();
        *count = count.saturating_add(1);
    }
    let rarest = |place: &Survivor| {
        let counts = place.held.iter().filter_map(|word| counts.get(word));
        counts.copied().min()
    };
    // Of one rarity, in the order they were met.
    places.sort_by_cached_key(rarest);
    let mut named: HashMap<usize, usize> = HashMap::new();
    let mut shown: Vec<String> = Vec::new();
    let mut left_out = 0usize;
    for place in places {
        let is_new = place
            .held
            .iter()
            .any(|word| named.get(word).copied().unwrap_or(0) < MAX_OF_A_WORD);
        if shown.len() >= MAX_PLACES || !(is_new || place.held.is_empty()) {
            left_out = left_out.saturating_add(1);
            continue;
        }
        for word in &place.held {
            let count = named.entry(*word).or_default();
            *count = count.saturating_add(1);
        }
        shown.push(place.named);
    }
    let lines = shown.chunks(PLACES_A_LINE).map(|line| line.join("; "));
    (lines.collect(), left_out)
}

/// What a stream says of the removed words.
enum Searched {
    /// It holds none of them, or is none that holds words.
    Clear,
    /// It holds these.
    Holds(Held),
    /// It cannot be read for them.
    Unread,
}

/// Reads `stream`, met at `path`, for the words of `sought`.
fn searched(document: &Document, stream: &Stream, path: &Path, sought: &Sought) -> Searched {
    let is_file = is_file_data(document, &stream.dict, path);
    let is_text = is_text_data(document, &stream.dict, &path.text, path.draws);
    let draws = !is_file && !is_text && draws_marks(document, &stream.dict, path);
    if !is_file && (sought.is_empty() || !(is_text || draws)) {
        return Searched::Clear;
    }
    let Some(data) = document.decoded_stream_data(stream) else {
        return Searched::Unread;
    };
    if draws {
        let resources = document.get_key(&stream.dict, "Resources");
        let resources = resources.as_dict().cloned().unwrap_or_default();
        let held = unread::still_says(document, (&data, &resources), sought);
        return if held.is_empty() {
            Searched::Clear
        } else {
            Searched::Holds(held)
        };
    }
    let is_data = !reads_as_text(&data);
    let mut held = Held::new();
    let mut is_otherwise = false;
    for text in sought.readings(&data) {
        sought.read(&text, is_data, &mut held);
        if !is_data {
            for plain in spelled::plain(&text) {
                sought.read(&plain, false, &mut held);
            }
            is_otherwise |= is_file && spelled::is_spelled_otherwise(&text);
        }
    }
    if !held.is_empty() {
        Searched::Holds(held)
    } else if is_file && (is_data || is_otherwise) {
        Searched::Unread
    } else {
        Searched::Clear
    }
}

/// Whether a stream is the data of a file (§7.11.4): it says so, or a file specification's `/EF` or
/// `/RF` led to it.
fn is_file_data(document: &Document, dict: &Dictionary, path: &Path) -> bool {
    let kind = document.get_key(dict, "Type");
    let mut keys = path.text.rsplit(' ');
    let holder = keys.nth(1).map(|key| key.trim_end_matches("[]"));
    kind.as_name().map(Name::as_bytes) == Some(&b"EmbeddedFile"[..])
        || matches!(holder, Some("/EF" | "/RF"))
}

/// Whether a stream is content that draws: a page's, a form's, a tiling pattern's cell or a glyph's
/// description (§7.8.2).
fn draws_marks(document: &Document, dict: &Dictionary, path: &Path) -> bool {
    let subtype = document.get_key(dict, "Subtype");
    let mut keys = path.text.rsplit(' ');
    let last = keys.next().map(|key| key.trim_end_matches("[]"));
    last == Some("/Contents")
        || keys.next() == Some("/CharProcs")
        || subtype.as_name().map(Name::as_bytes) == Some(&b"Form"[..])
        || document.integer_key(dict, "PatternType") == Some(1)
}

/// Whether `data` is text that [`Sought::readings`] reads: it has no control character but those that set lines
/// and columns, once UTF-16's own zeros are set aside. A PDF is none, whose words are in its streams.
fn reads_as_text(data: &[u8]) -> bool {
    let is_wide = data.starts_with(&[0xFE, 0xFF]) || data.starts_with(&[0xFF, 0xFE]);
    let zeros_at = |parity: usize| data.iter().skip(parity).step_by(2).all(|byte| *byte != 0);
    let is_control = |byte: &u8| *byte < 0x20 && !matches!(*byte, 0 | 0x09..=0x0D);
    !data.starts_with(b"%PDF-")
        && (is_wide || (!data.iter().any(is_control) && (zeros_at(0) || zeros_at(1))))
}

/// Notes the name `dict` gives the streams of its `/EF`, where it is a file specification (§7.11.3).
fn note_file_names(document: &Document, dict: &Dictionary, names: &mut HashMap<ObjectId, String>) {
    let files = document.get_key(dict, "EF");
    let Some(files) = files.as_dict() else {
        return;
    };
    if let Some(name) = file_named(document, &Object::Dictionary(dict.clone())) {
        let streams = files.iter().filter_map(|(_, file)| file.as_reference());
        for id in streams {
            names.entry(id).or_insert_with(|| name.clone());
        }
    }
}

/// The names that the dictionary at `path` gives, where they are words somebody chose: those of
/// destinations in the catalog's `/Dests` (§12.3.2.4), and of resources (§7.8.3). None is quoted.
fn names_that_hold(dict: &Dictionary, path: &Path, sought: &Sought) -> Option<Survivor> {
    let is_dests = path.text == "/Dests";
    if !path.is_written || !(is_dests || path.is_a_table_of_resources()) {
        return None;
    }
    let mut held = Held::new();
    for (key, _) in dict.iter() {
        if is_dests {
            sought.read_bytes(key.as_bytes(), false, &mut held);
        } else {
            sought.read_name(key.as_bytes(), &mut held);
        }
    }
    let named = if is_dests {
        "the names of destinations in the catalog's /Dests".to_owned()
    } else {
        format!("the names of resources at {}", path.said(sought))
    };
    (!held.is_empty()).then_some(Survivor { named, held })
}

/// Each place, outside the region, that still holds a word of `sought`, of the objects the output
/// carries unchanged and of those the removal wrote again with an entry less: one phrase each,
/// naming the object and its path from the catalog, and the entry where the object was restated.
///
/// A restated object is read as it is written. A field that lost its value keeps its `/Opt` and
/// its `/TU`, a section its `/T`, and each may state the words the value or the content was.
///
/// Every object the catalog or `/Info` reaches is read once, however long the chain to it: an
/// outline is a `/Next` chain as long as the document has items (§12.3.3), so a bound on the
/// number of references followed would leave its later titles unread (2387-Y15, ADR 4037). The
/// seen set ends the walk, since each object enters the queue once. [`MAX_DEPTH`] bounds only the
/// nesting of direct objects inside one object, which the parser already bounds, and a value
/// below it is named as not read rather than passed over.
///
/// A stream that draws is read for the words it holds and does not show ([`unread`]): what it shows is
/// the reader's to see. An attached file, and any other data, in which no words can be read is among
/// [`Survivors::unsearched`], also where there are no words, since it may be the picture that was marked.
pub(super) fn survivors(
    document: &Document,
    root: ObjectId,
    written: &dyn Fn(ObjectId) -> Crossed,
    sought: &Sought,
) -> Survivors {
    // Each object's first path from the catalog (or the trailer's `/Info`), breadth first.
    let start = Path {
        text: String::new(),
        draws: false,
        is_written: true,
    };
    // `depth` counts direct nesting inside the object last resolved, and starts again at each.
    let mut queue: VecDeque<(Object, Path, usize, bool)> = VecDeque::new();
    queue.push_back((Object::Reference(root), start.clone(), 0, false));
    if let Some(info) = document.trailer().get("Info") {
        let info_path = Path {
            text: "trailer /Info".to_owned(),
            ..start
        };
        queue.push_back((info.clone(), info_path, 0, true));
    }
    let mut out = Survivors::default();
    // What each file specification met so far calls the streams of its `/EF`.
    let mut titles: HashMap<ObjectId, String> = HashMap::new();
    let mut seen: HashSet<ObjectId> = HashSet::new();
    while let Some((object, mut path, depth, information)) = queue.pop_front() {
        if depth >= MAX_DEPTH {
            let named = format!(
                "whatever lies past {MAX_DEPTH} nested direct objects at {}, which the search \
                 did not read",
                path.said(sought)
            );
            let held = Held::new();
            out.places.push(Survivor { named, held });
            continue;
        }
        let next = depth.saturating_add(1);
        match object {
            Object::Reference(id) => {
                if !seen.insert(id) {
                    continue;
                }
                let resolved = document.get(id);
                let crossed = written(id);
                path.is_written = !matches!(crossed, Crossed::Not);
                out.read_object(document, (id, &resolved, &crossed), &path, sought, &titles);
                queue.push_back((resolved, path, 0, false));
            }
            Object::Array(items) => {
                for item in items.iter() {
                    queue.push_back((item.clone(), path.element(), next, false));
                }
            }
            Object::Dictionary(dict) => {
                if information {
                    let mut held = Held::new();
                    for entry in dict.iter() {
                        read_entry(entry, sought, 0, &mut held);
                    }
                    if !held.is_empty() {
                        let named = "the information dictionary at trailer /Info".to_owned();
                        out.places.push(Survivor { named, held });
                    }
                }
                out.places.extend(names_that_hold(&dict, &path, sought));
                note_file_names(document, &dict, &mut titles);
                for (key, value) in dict.iter() {
                    let key = String::from_utf8_lossy(key.as_bytes());
                    queue.push_back((value.clone(), path.key(&key), next, false));
                }
            }
            Object::Stream(stream) => {
                for (key, value) in stream.dict.iter() {
                    let key = String::from_utf8_lossy(key.as_bytes());
                    queue.push_back((value.clone(), path.key(&key), next, false));
                }
            }
            _ => {}
        }
    }
    out
}

impl Survivors {
    /// Reads the object `id`, met at `path`, as the output holds it.
    fn read_object(
        &mut self,
        document: &Document,
        (id, resolved, crossed): (ObjectId, &Object, &Crossed),
        path: &Path,
        sought: &Sought,
        titles: &HashMap<ObjectId, String>,
    ) {
        let object = match crossed {
            Crossed::Not => return,
            Crossed::Restated(object) => {
                for (entry, held) in entries_that_hold(object, sought) {
                    let named = format!(
                        "the {entry} of object {} at {}",
                        id.number,
                        path.said(sought)
                    );
                    self.places.push(Survivor { named, held });
                }
                return;
            }
            Crossed::Unchanged => resolved,
        };
        let mut held = Held::new();
        read_strings(object, sought, 0, &mut held);
        let mut what = "object";
        if let Some(stream) = object.as_stream() {
            match searched(document, stream, path, sought) {
                Searched::Holds(of_the_data) => {
                    if held.is_empty() {
                        what = "the stream object";
                    }
                    held.extend(of_the_data);
                }
                Searched::Clear => {}
                Searched::Unread => {
                    let name = titles
                        .get(&id)
                        .map_or_else(String::new, |name| format!("the file \"{name}\", "));
                    let place = path.said(sought);
                    self.unsearched
                        .push(format!("{name}object {} at {place}", id.number));
                }
            }
        }
        if !held.is_empty() {
            let named = format!("{what} {} at {}", id.number, path.said(sought));
            self.places.push(Survivor { named, held });
        }
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::expect_used,
        reason = "a text these tests state that does not hold what they ask for must fail loudly"
    )]

    use super::{Held, Survivor, named_places, parted_words, referred, with_whole_words};

    /// A word the region took a part of is looked for whole, as is one that a hyphen parts.
    #[test]
    fn a_word_goes_on_past_the_regions_edge() {
        for (text, taken, whole) in [
            ("the SECRET plan", "ECRE", "SECRET"),
            ("the SECRET plan", "SECRET", "SECRET"),
            ("the SECRET plan", " ", " "),
            ("a SEC-\nRET plan", "SEC", "SEC-\nRET"),
            ("a SEC-\nRET plan", "SEC-", "SEC-\nRET"),
            ("a SEC-\nRET plan", "RET", "SEC-\nRET"),
            ("a SEC\nRET plan", "RET", "RET"),
            ("a SEC\nRET plan", "SEC", "SEC"),
            ("a well-known plan", "known", "known"),
            ("a well-known plan", "well", "well"),
            ("\u{79D8}\u{5BC6}\u{8A08}\u{753B}", "\u{5BC6}", "\u{5BC6}"),
        ] {
            let at = text.find(taken).expect("it is there");
            let range = with_whole_words(text, at..at.saturating_add(taken.len()));
            assert_eq!(text.get(range), Some(whole), "{taken:?} of {text:?}");
        }
        let words: Vec<String> = parted_words("a SEC-\nRET plan-\n\nb").collect();
        assert_eq!(words, ["SECRET"]);
    }

    /// The places of a rare word come before those of a common one, which is named a few times and then
    /// counted.
    #[test]
    fn a_common_word_leaves_room_for_a_rare_one() {
        let place = |at: usize, held: &[usize]| Survivor {
            named: format!("object {at}"),
            held: held.iter().copied().collect::<Held>(),
        };
        let mut places: Vec<Survivor> = (0..200).map(|at| place(at, &[7])).collect();
        places.push(place(200, &[8]));
        let (lines, left_out) = named_places(places);
        assert_eq!(lines.len(), 3);
        let first = lines.first().expect("a line");
        assert!(first.starts_with("object 200; object 0; "), "{lines:?}");
        assert_eq!(left_out, 200 - 16);
        let each: Vec<Survivor> = (0..100).map(|at| place(at, &[at])).collect();
        assert_eq!(named_places(each).1, 100 - 48);
    }

    /// XML 1.0 section 4.1's `CharRef` takes any number of digits, so a number may be written with
    /// zeros before it; what ends in no SEMICOLON is no reference, and stays as it is written.
    #[test]
    fn a_character_s_number_may_begin_with_zeros() {
        let zeros = "0".repeat(5000);
        for (written, read) in [
            ("&#65;", "A"),
            ("&#x10FFFF;", "\u{10FFFF}"),
            ("&#0000000065;B", "AB"),
            ("&#x000000041;&amp;", "A&"),
            (&format!("&#{zeros}65;"), "A"),
            ("a &#0000000065 b", "a &#0000000065 b"),
            ("&#x0000000110000;", "&#x0000000110000;"),
            ("&#00000000x41;", "&#00000000x41;"),
        ] {
            assert_eq!(referred(written), read);
        }
    }
}
