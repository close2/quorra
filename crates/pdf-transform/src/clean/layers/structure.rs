//! The structure of a document without what its hidden marks were the content of (ISO 32000-2 §14.7.5,
//! ADR 11521).
//!
//! An element whose every content item went goes with its words for them; one that keeps some, and
//! every element above, loses `/ActualText`, `/Alt` and `/E`, which stood for all of it (§14.9.3 to
//! §14.9.5).

use std::collections::BTreeSet;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::Sequences;
use crate::clean::Changed;

/// How deep the tree is followed; past it an element stays as it is.
const MAX_DEPTH: usize = 256;

/// What an element says in place of its content.
const DESCRIBING: [&str; 3] = ["ActualText", "Alt", "E"];

/// The objects of the tree written again without the sequences and the objects that went.
pub(super) fn without(
    document: &Document,
    sequences: &Sequences,
    blank: &BTreeSet<ObjectId>,
) -> Changed {
    let mut tree = Tree {
        document,
        sequences,
        blank,
        changed: Changed::new(),
        seen: BTreeSet::new(),
    };
    let stated = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("StructTreeRoot")?.as_reference());
    if let Some(root) = stated {
        let place = document.place_of(root).0;
        if let Object::Dictionary(dict) = document.get(place)
            && let Fate::Less(dict) = tree.element(&dict, None, 0)
        {
            tree.changed.insert(place, Object::Dictionary(dict));
        }
    }
    tree.changed
}

struct Tree<'a> {
    document: &'a Document,
    sequences: &'a Sequences,
    blank: &'a BTreeSet<ObjectId>,
    changed: Changed,
    seen: BTreeSet<ObjectId>,
}

/// What becomes of one element or content item.
enum Fate<T> {
    Stays,
    /// It lost something, and is this now.
    Less(T),
    Goes,
}

impl Tree<'_> {
    fn place(&self, named: Option<&Object>) -> Option<ObjectId> {
        let id = named?.as_reference()?;
        Some(self.document.place_of(id).0)
    }

    /// An element, or the root, whose page is `page` where it states none.
    fn element(
        &mut self,
        element: &Dictionary,
        page: Option<ObjectId>,
        depth: usize,
    ) -> Fate<Dictionary> {
        let Some(kids) = element.get("K").filter(|_| depth < MAX_DEPTH) else {
            return Fate::Stays;
        };
        let page = self.place(element.get("Pg")).or(page);
        let resolved = self.document.resolve(kids);
        let items = match &resolved {
            Object::Array(items) => items.to_vec(),
            _ => vec![kids.clone()],
        };
        let mut less = false;
        let mut kept = Vec::with_capacity(items.len());
        for item in items {
            match self.item(&item, page, depth) {
                Fate::Stays => kept.push(item),
                Fate::Less(now) => {
                    less = true;
                    kept.push(now);
                }
                Fate::Goes => less = true,
            }
        }
        if !less {
            return Fate::Stays;
        }
        if kept.is_empty() && depth > 0 {
            return Fate::Goes;
        }
        let mut element = element.clone();
        for key in DESCRIBING {
            element.remove(key);
        }
        element.insert(Name::new(&b"K"[..]), Object::Array(kept.into()));
        Fate::Less(element)
    }

    /// One of an element's kids: a sequence's number, a reference to a sequence or an object, or an
    /// element (§14.7.5.1).
    fn item(&mut self, item: &Object, page: Option<ObjectId>, depth: usize) -> Fate<Object> {
        let resolved = self.document.resolve(item);
        if let Some(mcid) = resolved.as_integer() {
            return self.sequence(item, page, mcid);
        }
        let Some(dict) = resolved.as_dict() else {
            return Fate::Stays;
        };
        let kind = self.document.get_key(dict, "Type");
        if kind.as_name().is_some_and(|kind| *kind == "MCR") {
            let holder = self
                .place(dict.get("Stm"))
                .or_else(|| self.place(dict.get("Pg")))
                .or(page);
            return match self.document.get_key(dict, "MCID").as_integer() {
                Some(mcid) => self.sequence(item, holder, mcid),
                None => Fate::Stays,
            };
        }
        if kind.as_name().is_some_and(|kind| *kind == "OBJR") {
            let object = self.place(dict.get("Obj"));
            return if object.is_some_and(|object| self.blank.contains(&object)) {
                Fate::Goes
            } else {
                Fate::Stays
            };
        }
        let place = self.place(Some(item));
        if place.is_some_and(|place| !self.seen.insert(place)) {
            return Fate::Stays;
        }
        match (self.element(dict, page, depth.saturating_add(1)), place) {
            (Fate::Stays, _) => Fate::Stays,
            (Fate::Less(now), Some(place)) => {
                self.changed.insert(place, Object::Dictionary(now));
                Fate::Less(item.clone())
            }
            (Fate::Less(now), None) => Fate::Less(Object::Dictionary(now)),
            (Fate::Goes, place) => {
                // The parent tree and the names of the elements may name it still (§7.3.10).
                if let Some(place) = place {
                    self.changed.insert(place, Object::Null);
                }
                Fate::Goes
            }
        }
    }

    fn sequence(&self, item: &Object, holder: Option<ObjectId>, mcid: i64) -> Fate<Object> {
        let Some(lost) = holder.and_then(|holder| self.sequences.get(&holder)) else {
            return Fate::Stays;
        };
        if lost.whole.contains(&mcid) {
            Fate::Goes
        } else if lost.partly.contains(&mcid) {
            Fate::Less(item.clone())
        } else {
            Fate::Stays
        }
    }
}
