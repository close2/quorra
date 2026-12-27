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
//! link nothing names any longer is written as null. What is not written again names the links it
//! named, and each of those, with every link after it, stays as it is ([`Links::kept_for`]).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::xref::Location;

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
    /// The numbers of the object streams an entry of the cross-reference finds an object in
    /// (§7.5.7), whatever the stream says of its own `/Type`.
    object_streams: BTreeSet<u32>,
}

impl Links {
    /// The links of `document`.
    pub(super) fn of(document: &Document) -> Self {
        let mut objects = BTreeSet::new();
        let mut to = BTreeMap::new();
        let mut to_nothing = BTreeSet::new();
        let mut object_streams = BTreeSet::new();
        let mut unread: Vec<ObjectId> = document
            .xref()
            .object_numbers()
            .map(|number| document.defined_id(number))
            .collect();
        while let Some(id) = unread.pop() {
            if !objects.insert(id) {
                continue;
            }
            if let Some(Location::InStream { stream, .. }) = document.xref().location(id.number) {
                object_streams.insert(stream);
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
        let mut moved: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
        for key in ["Root", "Info"] {
            let Some(named) = document.trailer().get(key).and_then(Object::as_reference) else {
                continue;
            };
            // Two entries of the trailer that lead to one object: it moves once, and the second
            // goes on reaching it through the links it names.
            if to
                .get(&named)
                .is_some_and(|place| moved.values().any(|link| link == place))
            {
                continue;
            }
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
            object_streams,
        }
    }

    /// Every object of the file.
    pub(super) fn objects(&self) -> impl Iterator<Item = ObjectId> {
        self.objects.iter().copied()
    }

    /// Whether the file finds objects inside the stream `id`.
    pub(super) fn holds_objects(&self, id: ObjectId) -> bool {
        self.object_streams.contains(&id.number)
    }

    /// `named`, the objects named by what is not written again, with every object the links among
    /// them lead through: none of them may be written as null.
    ///
    /// A link the value has moved to holds that value and leads no further.
    pub(super) fn kept_for(
        &self,
        document: &Document,
        named: BTreeSet<ObjectId>,
    ) -> BTreeSet<ObjectId> {
        let mut unread: Vec<ObjectId> = named.into_iter().collect();
        let mut kept = BTreeSet::new();
        while let Some(id) = unread.pop() {
            if !kept.insert(id) || self.moved.values().any(|link| *link == id) {
                continue;
            }
            if let Object::Reference(next) = document.get(id) {
                unread.push(next);
            }
        }
        kept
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
