//! A structure destination standing where a destination does, stated as the page destination it
//! behaves as (ADR 11583).
//!
//! ISO 32000-2 §12.3.2.3 lets a PDF 2.0 destination name a structure element where ISO 32000-1
//! section 12.3.2.2 has a page, and says how such a one is read:
//!
//! > The structure element shall be used to identify the page to which the content belongs and,
//! > using that page, the structure destination shall behave identically to a destination.
//!
//! So an array of an element and a view is written, for a file whose header states 1.7, as the array
//! of that page and that view: every reader goes where a PDF 2.0 reader went. An element that
//! identifies no page is the first page's, in the same clause's words.
//!
//! An array is known by its shape, since no other of the standard's has it: a reference to a
//! structure element, then the name of a view. One under a go-to action's `/SD` is not touched, since
//! the element is what that key is for.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::Pages;
use pdf_model::destination::structure_element_page;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use pdf_archive::version_survey::Construct;

/// How deep a value is read: the converter's own bound for a value walked from an object.
const MOST_DEPTH: usize = 64;

/// The names Table 149 gives a destination's view.
const VIEWS: [&[u8]; 8] = [
    b"XYZ", b"Fit", b"FitH", b"FitV", b"FitR", b"FitB", b"FitBH", b"FitBV",
];

/// Whether a construct is a structure destination in a destination's place, as the model spells its
/// four array types.
pub(super) fn is_one(construct: &Construct) -> bool {
    matches!(
        construct,
        Construct::Object { object, .. }
            if object.starts_with("Dest") && object.ends_with("StructArray")
    )
}

/// The page each structure element named by a structure destination identifies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct AsPages {
    /// The element, and its page.
    pages: BTreeMap<ObjectId, ObjectId>,
    /// The arrays that are objects of their own and stand under a `/SD`.
    under_sd: BTreeSet<ObjectId>,
}

impl AsPages {
    /// Reads every object of `document`; `None` where the document has no page to name.
    pub(super) fn of(document: &Document) -> Option<Self> {
        let pages = Pages::new(document);
        let first = pages.get(0)?.id?;
        let mut elements = BTreeSet::new();
        let mut found = Self::default();
        for number in document.xref().object_numbers() {
            let object = document.get(document.defined_id(number));
            read(document, &object, (&mut elements, &mut found.under_sd), 0);
        }
        for element in elements {
            let page = document
                .get(element)
                .as_dict()
                .and_then(|dict| structure_element_page(document, dict, &pages))
                .and_then(|index| pages.get(index)?.id)
                .unwrap_or(first);
            found.pages.insert(element, page);
        }
        Some(found)
    }

    /// The object `id`'s value with each structure destination in it as its page's; `None` where it
    /// holds none.
    pub(super) fn written(&self, id: ObjectId, value: &Object) -> Option<Object> {
        if self.pages.is_empty() || self.under_sd.contains(&id) {
            return None;
        }
        self.value(value, 0)
    }

    /// [`Self::written`] for a value inside another.
    fn value(&self, value: &Object, depth: usize) -> Option<Object> {
        if depth > MOST_DEPTH {
            return None;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Array(items) => {
                let page = destination_of(items).and_then(|element| self.pages.get(&element));
                if let Some(page) = page {
                    let mut items = items.to_vec();
                    *items.first_mut()? = Object::Reference(*page);
                    return Some(Object::Array(items.into()));
                }
                let mut written: Option<Vec<Object>> = None;
                for (at, item) in items.iter().enumerate() {
                    if let Some(changed) = self.value(item, deeper) {
                        let out = written.get_or_insert_with(|| items.to_vec());
                        if let Some(slot) = out.get_mut(at) {
                            *slot = changed;
                        }
                    }
                }
                written.map(|items| Object::Array(items.into()))
            }
            Object::Dictionary(dict) => self.dictionary(dict, deeper).map(Object::Dictionary),
            Object::Stream(stream) => {
                let dict = self.dictionary(&stream.dict, deeper)?;
                let mut stream = pdf_syntax::object::Stream::clone(stream);
                stream.dict = dict;
                Some(Object::Stream(std::sync::Arc::new(stream)))
            }
            _ => None,
        }
    }

    /// [`Self::written`] for a dictionary's values.
    fn dictionary(&self, dict: &Dictionary, depth: usize) -> Option<Dictionary> {
        let mut written: Option<Dictionary> = None;
        for (key, value) in dict.iter().filter(|(key, _)| key.as_bytes() != b"SD") {
            if let Some(changed) = self.value(value, depth) {
                written
                    .get_or_insert_with(|| dict.clone())
                    .insert(key.clone(), changed);
            }
        }
        written
    }
}

/// The object an array of a destination's shape names first: an element, or the page an ordinary
/// destination states.
fn destination_of(items: &[Object]) -> Option<ObjectId> {
    let [Object::Reference(at), Object::Name(view), ..] = items else {
        return None;
    };
    VIEWS.contains(&view.as_bytes()).then_some(*at)
}

/// Collects the structure elements `value`'s destinations name, and the arrays `/SD` keys name.
fn read(
    document: &Document,
    value: &Object,
    (elements, under_sd): (&mut BTreeSet<ObjectId>, &mut BTreeSet<ObjectId>),
    depth: usize,
) {
    if depth > MOST_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    let dict = match value {
        Object::Array(items) => {
            match destination_of(items) {
                Some(at) if !elements.contains(&at) => {
                    // A structure element states what type it is of in `/S` (Table 355), which no
                    // page object does.
                    let named = document.get(at);
                    if named
                        .as_dict()
                        .is_some_and(|dict| dict.get("S").is_some() && !is_page(document, dict))
                    {
                        elements.insert(at);
                    }
                }
                Some(_) => {}
                None => {
                    for item in items.iter() {
                        read(document, item, (elements, under_sd), deeper);
                    }
                }
            }
            return;
        }
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return,
    };
    for (key, value) in dict.iter() {
        if key.as_bytes() == b"SD" {
            under_sd.extend(value.as_reference());
        } else {
            read(document, value, (elements, under_sd), deeper);
        }
    }
}

/// Whether a dictionary says it is a page object.
fn is_page(document: &Document, dict: &Dictionary) -> bool {
    document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Page")
}
