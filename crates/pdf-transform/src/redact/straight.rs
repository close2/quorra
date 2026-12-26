//! The document a redaction is planned and written over: the source with every reference naming the
//! object that holds the value.
//!
//! ISO 32000-2 §7.3.10's NOTE lets an object be a reference to another and nothing more, so a page
//! may name its image, its form or its font through any number of such objects. §12.5.6.23 asks the
//! removal to destroy what the region covers wherever the file holds it, and everything here that
//! decides that — which object a stream is written over, how many places draw it, whether a copy
//! may take its original's place — names objects by number. Asked at each of those places, one
//! forgotten comparison is a producer's covered marks left in the file.
//!
//! So it is asked once, before any of them: the source is read with each reference restated to the
//! object at the end of its chain ([`pdf_syntax::place_of`]) and with the objects that were only
//! links gone. The document is the same one to every reader, §7.3.10 making a reference and the
//! value it leads to one thing, and nothing after this meets a chain (ADR 10400). A source with no
//! chain, which is every file any producer is known to write, is left as it is.
//!
//! A reference whose chain ends in nothing is left as the file states it: it is null to every
//! reader, and there is no object to restate it to.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::object::{Object, ObjectId, Stream};
use pdf_syntax::{Document, Supplement};

/// How deep one value is restated: one more than the parser's own nesting bound, so that every
/// value it admits is restated whole.
const MAX_DEPTH: usize = 257;

/// `document` with no chain of references in it, or `None` where it has none already.
pub(super) fn straightened(document: &Document) -> Option<Document> {
    let ids: Vec<ObjectId> = document
        .xref()
        .object_numbers()
        .map(|number| document.defined_id(number))
        .collect();
    let mut ends: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    for id in &ids {
        if matches!(document.get(*id), Object::Reference(_))
            && let (place, value) = document.place_of(*id)
            && value != Object::Null
        {
            ends.insert(*id, place);
        }
    }
    if ends.is_empty() {
        return None;
    }
    // The trailer is not an object, so what it names keeps its number and names the end itself.
    let by_the_trailer: BTreeSet<ObjectId> = document
        .trailer()
        .iter()
        .filter_map(|(_, value)| value.as_reference())
        .collect();
    let mut objects = BTreeMap::new();
    for id in ids {
        let stated = document.get(id);
        if ends.contains_key(&id) && !by_the_trailer.contains(&id) {
            objects.insert(id, Object::Null);
        } else if let Some(restated) = restated(&stated, &ends, 0) {
            objects.insert(id, restated);
        }
    }
    let supplement = Supplement::over(document.supplement().map(Arc::as_ref), objects);
    Some(document.supplemented(Some(Arc::new(supplement))))
}

/// `value` with every reference to a link naming the end of its chain, or `None` where it has none.
fn restated(value: &Object, ends: &BTreeMap<ObjectId, ObjectId>, depth: usize) -> Option<Object> {
    if depth > MAX_DEPTH {
        return None;
    }
    let below = depth.saturating_add(1);
    let of_dict = |dict: &pdf_syntax::Dictionary| {
        let mut out: Option<pdf_syntax::Dictionary> = None;
        for (key, value) in dict.iter() {
            if let Some(value) = restated(value, ends, below) {
                out.get_or_insert_with(|| dict.clone())
                    .insert(key.clone(), value);
            }
        }
        out
    };
    match value {
        Object::Reference(id) => ends.get(id).map(|end| Object::Reference(*end)),
        Object::Array(items) => {
            let mut out: Option<Vec<Object>> = None;
            for (at, item) in items.iter().enumerate() {
                if let Some(item) = restated(item, ends, below)
                    && let Some(slot) = out.get_or_insert_with(|| items.to_vec()).get_mut(at)
                {
                    *slot = item;
                }
            }
            out.map(|items| Object::Array(items.into()))
        }
        Object::Dictionary(dict) => of_dict(dict).map(Object::Dictionary),
        Object::Stream(stream) => of_dict(&stream.dict).map(|dict| {
            Object::Stream(
                Stream {
                    dict,
                    data: stream.data.clone(),
                    decryption_failed: stream.decryption_failed,
                }
                .into(),
            )
        }),
        _ => None,
    }
}
