//! Which references keep a stream in the file, and which only point at one that something else
//! keeps (ISO 32000-2 §7.3.10, §14.7.5.2, §12.5.6.23, ADR 10635).
//!
//! The written file is what the catalog reaches, so any reference reaches a stream, whatever its key
//! means. Two questions are asked of the references, and both read [`only_points`]:
//!
//! - whether an object is one page's alone, so that its edit may take its place
//!   ([`reference_counts`]);
//! - which streams go with what the removal takes, because nothing else keeps them
//!   ([`held_only_by`]). What points at one of those is taken out of the structure tree with it
//!   (`super::traces`), and the stream is written nowhere.
//!
//! What the report says is not decided here. It asks the written file for each stream, so that no
//! key can be forgotten (`super::kept`).

use std::collections::{HashMap, HashSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{AppliedPage, MAX_DEPTH, traces};

/// Whether `key` names a stream it does not draw and does not keep: a marked-content reference's
/// `/Stm`, the content stream a structure element's sequence is in (§14.7.5.2, Table 357).
///
/// A tagged form is named by one `/Stm` for each sequence besides the `Do` that draws it. Counted,
/// every tagged form would read as shared, be copied for its page, and leave the producer's stream,
/// the covered marks with it, in the output for the structure tree's references (ADR 3849). It is
/// the one such key of the standard: every other that names a stream states what the stream is for,
/// and is read for it.
fn only_points(key: &Name) -> bool {
    key.as_bytes() == b"Stm"
}

/// How many times each object number is referenced across the whole document, by a key that keeps
/// what it names.
///
/// The single-referrer guard on clearing a shared image ([`super::Walk::owns`]) reads this:
/// an image referenced exactly once, from a resource path the redacted page does not share, is
/// the redacted page's alone, so overwriting its samples cannot destroy another placement's
/// picture. Counted over the trailer and every in-use object; [`Document::get`] keys its cache by
/// object number, so generation zero reaches every object.
pub(super) fn reference_counts(document: &Document) -> HashMap<u32, usize> {
    let mut counts: HashMap<u32, usize> = HashMap::new();
    let mut count = |id: ObjectId, keeps: bool| {
        if keeps {
            let count = counts.entry(id.number).or_insert(0);
            *count = count.saturating_add(1);
        }
    };
    every_reference(document, &mut count);
    counts
}

/// The objects a key that [`only_points`] names, anywhere in the document.
fn pointed_at(document: &Document) -> HashSet<ObjectId> {
    let mut out = HashSet::new();
    every_reference(document, &mut |id, keeps| {
        if !keeps {
            out.insert(id);
        }
    });
    out
}

/// Hands every reference of the document to `found`, with whether its key keeps what it names.
fn every_reference(document: &Document, found: &mut dyn FnMut(ObjectId, bool)) {
    let trailer = Object::Dictionary(document.trailer().clone());
    references(&trailer, (true, 0), found);
    for number in document.xref().object_numbers() {
        let object = document.get(document.defined_id(number));
        references(&object, (true, 0), found);
    }
}

/// Every indirect reference in `object`, following arrays, dictionaries and a stream's dictionary;
/// bounded by [`MAX_DEPTH`] against a pathological nesting.
fn references(
    object: &Object,
    (keeps, depth): (bool, usize),
    found: &mut dyn FnMut(ObjectId, bool),
) {
    if depth >= MAX_DEPTH {
        return;
    }
    let next = depth.saturating_add(1);
    let mut entries = |dict: &Dictionary| {
        for (key, value) in dict.iter() {
            references(value, (!only_points(key), next), found);
        }
    };
    match object {
        Object::Reference(id) => found(*id, keeps),
        Object::Array(items) => {
            for item in items.iter() {
                references(item, (keeps, next), found);
            }
        }
        Object::Dictionary(dict) => entries(dict),
        Object::Stream(stream) => entries(&stream.dict),
        _ => {}
    }
}

/// The objects that `roots`, values the output does not have, are all there is to keep: each whose
/// every counted reference stands in one of them, or in such an object.
///
/// Objects that keep each other in a circle are not among them, which leaves them written and named.
fn held_only_by(
    document: &Document,
    roots: Vec<Object>,
    counts: &HashMap<u32, usize>,
) -> HashSet<ObjectId> {
    let mut met: HashMap<u32, usize> = HashMap::new();
    let mut out = HashSet::new();
    let mut waiting = roots;
    while let Some(value) = waiting.pop() {
        references(&value, (true, 0), &mut |id, keeps| {
            if !keeps {
                return;
            }
            let met = met.entry(id.number).or_insert(0);
            *met = met.saturating_add(1);
            if counts.get(&id.number) == Some(met) && out.insert(id) {
                waiting.push(document.get(id));
            }
        });
    }
    out
}

/// What the removal on `applied` leaves the structure tree to point at, with the streams that are
/// written as the null object: those the tree points at and nothing keeps.
///
/// A page's content is written anew and every annotation taken is not written, so a stream that one of
/// them alone kept would be in the output for the structure tree only. As null, a `/Stm` that named a
/// page's own content is an absent one (§7.3.7), which Table 357 reads as the page's content.
pub(super) fn gone(
    document: &Document,
    applied: &[AppliedPage],
    counts: &HashMap<u32, usize>,
) -> (traces::Gone, Vec<ObjectId>) {
    let annotations: HashSet<ObjectId> = applied
        .iter()
        .flat_map(|page| page.removed.annotations.iter().copied())
        .collect();
    // Two redacted pages may have one annotation, and one page two places in the tree. Counted
    // twice, what one holds would read as held by nothing else.
    let mut known = HashSet::new();
    let taken = applied.iter().flat_map(|page| taken(document, page));
    let mut roots: Vec<Object> = taken
        .filter(|(id, _)| id.is_none_or(|id| known.insert(id)))
        .map(|(_, annotation)| annotation)
        .collect();
    let pages: HashSet<ObjectId> = applied.iter().map(|page| page.page_id).collect();
    roots.extend(pages.iter().filter_map(|page| {
        let page = document.get(*page);
        page.as_dict()?.get("Contents").cloned()
    }));
    let streams = held_only_by(document, roots, counts);
    let mut unwritten: Vec<ObjectId> = pointed_at(document)
        .into_iter()
        .filter(|id| streams.contains(id))
        .collect();
    unwritten.sort_by_key(|id| (id.number, id.generation));
    let contents = applied
        .iter()
        .flat_map(|page| page.parts.iter().map(|part| (page.page_id, part.id)))
        .collect();
    let gone = traces::Gone {
        annotations,
        streams,
        contents,
    };
    (gone, unwritten)
}

/// The annotations `page`'s region took, but for the `/Redact` ones, whose own look is no content
/// that anybody marked and whose `/RO` may be drawn; each with its object, where it is one.
pub(super) fn taken(document: &Document, page: &AppliedPage) -> Vec<(Option<ObjectId>, Object)> {
    let object = document.get(page.page_id);
    let direct = object
        .as_dict()
        .map(|dict| document.get_key(dict, "Annots"));
    let direct = direct
        .iter()
        .filter_map(Object::as_array)
        .flatten()
        .enumerate()
        .filter(|(at, _)| page.removed.direct.contains(at))
        .map(|(_, annotation)| (None, document.resolve(annotation)));
    let by_reference = page
        .removed
        .annotations
        .iter()
        .map(|id| (Some(*id), document.get(*id)));
    by_reference
        .chain(direct)
        .filter(|(_, annotation)| {
            annotation.as_dict().is_some_and(|annotation| {
                let subtype = document.get_key(annotation, "Subtype");
                subtype.as_name().map(Name::as_bytes) != Some(&b"Redact"[..])
            })
        })
        .collect()
}
