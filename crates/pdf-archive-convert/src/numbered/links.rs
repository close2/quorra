//! Every reference of the source made to name the object that holds the value (ADR 10388).
//!
//! ISO 32000-2 §7.3.10, NOTE:
//!
//! > Any object outside of an object stream (see 7.5.7, "Object streams") can consist solely of an
//! > object reference. PDF syntax thus permits chains of such objects.
//!
//! Every rewrite of this converter finds an object by its number and hands the serializer another
//! value for that number. A number that names such a *link* finds no dictionary, so a rewrite that
//! looks at it passes over what it was to remove or keep, and an edit filed under it changes an
//! object nobody else reads. The question which object holds the value is
//! [`Document::place_of`]'s, and it is asked here once for every reference of the file, before
//! anything is decided. No rewrite below meets a link, so none has to ask.
//!
//! The two files are one document: the clause makes a direct and an indirect value equivalent. A
//! link nothing names any longer is written as null.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::MAX_NESTING;

/// The objects of a file that are only a reference, and what each leads to.
#[derive(Debug, Default)]
pub(super) struct Links {
    /// Every object of the file: the ones its cross-reference sections list, and the ones a reference
    /// reaches that no section does.
    objects: BTreeSet<ObjectId>,
    /// Each object a reference is not to name, by the one it names instead.
    to: BTreeMap<ObjectId, ObjectId>,
    /// Each object whose value moves to the number the trailer names it by.
    ///
    /// The trailer is the update's to write and names the catalog and the information dictionary as it
    /// did, so where it names a link the link becomes the object and every other name follows it.
    moved: BTreeMap<ObjectId, ObjectId>,
    /// The links that lead to no value: each is written as the null a reference to it is (§7.3.9).
    to_nothing: BTreeSet<ObjectId>,
}

impl Links {
    /// The links of `document`.
    pub(super) fn of(document: &Document) -> Self {
        let mut objects = BTreeSet::new();
        let mut to = BTreeMap::new();
        let mut to_nothing = BTreeSet::new();
        let mut unread: Vec<ObjectId> = document
            .xref()
            .object_numbers()
            .map(|number| document.defined_id(number))
            .collect();
        while let Some(id) = unread.pop() {
            if !objects.insert(id) {
                continue;
            }
            let object = document.get(id);
            if matches!(object, Object::Reference(_)) {
                match document.place_of(id) {
                    (_, Object::Null) => {
                        to_nothing.insert(id);
                    }
                    (place, _) => {
                        to.insert(id, place);
                    }
                }
            }
            each_named(&object, MAX_NESTING, &mut |named| {
                if !objects.contains(&named) && document.get(named) != Object::Null {
                    unread.push(named);
                }
            });
        }
        let mut moved = BTreeMap::new();
        for key in ["Root", "Info"] {
            let Some(named) = document.trailer().get(key).and_then(Object::as_reference) else {
                continue;
            };
            let Some(place) = to.remove(&named) else {
                continue;
            };
            for other in to.values_mut().filter(|other| **other == place) {
                *other = named;
            }
            to.insert(place, named);
            moved.insert(place, named);
        }
        Self {
            objects,
            to,
            moved,
            to_nothing,
        }
    }

    /// Every object of the file that holds a value rather than a link to one.
    pub(super) fn values(&self) -> impl Iterator<Item = ObjectId> {
        self.objects
            .iter()
            .copied()
            .filter(|id| !self.to.contains_key(id) || self.moved.contains_key(id))
            .filter(|id| !self.moved.values().any(|link| link == id))
            .filter(|id| !self.to_nothing.contains(id))
    }

    /// Whether the file holds none.
    pub(super) fn is_empty(&self) -> bool {
        self.to.is_empty() && self.to_nothing.is_empty()
    }

    /// The object a reference to `named` is to name.
    pub(super) fn end(&self, named: ObjectId) -> ObjectId {
        self.to.get(&named).copied().unwrap_or(named)
    }

    /// The number the value of `place` is written under, where that is another than its own.
    pub(super) fn moved(&self, place: ObjectId) -> Option<ObjectId> {
        self.moved.get(&place).copied()
    }

    /// The objects that are only a reference.
    pub(super) fn of_the_file(&self) -> impl Iterator<Item = ObjectId> {
        self.to
            .keys()
            .filter(|id| !self.moved.contains_key(id))
            .chain(&self.to_nothing)
            .copied()
    }

    /// `value` with each reference written in it naming what it is to name.
    pub(super) fn followed_in(&self, value: &Object) -> Object {
        if self.is_empty() {
            return value.clone();
        }
        self.followed(value, MAX_NESTING)
    }

    fn followed(&self, value: &Object, depth: usize) -> Object {
        let Some(deeper) = depth.checked_sub(1) else {
            return value.clone();
        };
        match value {
            Object::Reference(id) => Object::Reference(self.end(*id)),
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.followed(item, deeper))
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Object::Dictionary(dict) => {
                let mut out = Dictionary::new();
                for (key, item) in dict.iter() {
                    out.insert(key.clone(), self.followed(item, deeper));
                }
                Object::Dictionary(out)
            }
            other => other.clone(),
        }
    }

    /// Whether `value` names an object a reference is not to name.
    pub(super) fn named_in(&self, value: &Object) -> bool {
        let mut found = false;
        if !self.is_empty() {
            each_named(value, MAX_NESTING, &mut |named| {
                found |= self.to.contains_key(&named);
            });
        }
        found
    }
}

/// Files each object `value` names in `named`.
pub(super) fn named_by(value: &Object, named: &mut BTreeSet<ObjectId>) {
    each_named(value, MAX_NESTING, &mut |id| {
        named.insert(id);
    });
}

/// Calls `on` with each reference written in `value`, to `depth` levels.
fn each_named(value: &Object, depth: usize, on: &mut dyn FnMut(ObjectId)) {
    let Some(deeper) = depth.checked_sub(1) else {
        return;
    };
    let mut below = |dict: &Dictionary| {
        for (_, item) in dict.iter() {
            each_named(item, deeper, on);
        }
    };
    match value {
        Object::Reference(id) => on(*id),
        Object::Array(items) => {
            for item in items.iter() {
                each_named(item, deeper, on);
            }
        }
        Object::Dictionary(dict) => below(dict),
        Object::Stream(stream) => below(&stream.dict),
        _ => {}
    }
}
