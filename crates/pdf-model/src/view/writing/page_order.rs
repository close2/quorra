//! The order a person gave the pages, as a save states it: the tree, the labels and the outline
//! (ADR 11675).
//!
//! Each is written only where it changes. What a page taken out held stays in the file's own bytes
//! under an update, and is in no copy.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use super::{Update, ViewState};
use crate::outline::{Item, Outline};
use crate::page::Pages;
use crate::page_label::PageLabels;
use crate::page_order::PageSource;
use crate::page_tree_edit::arrange::{Wanted, Which, arrange};

impl ViewState {
    /// Writes the order of the pages, and answers whether the file has a place for it.
    ///
    /// After every writer that changes a page's own object, since a page that moves is written as it is
    /// by then.
    pub(super) fn write_page_order(
        &self,
        document: &Document,
        update: &mut Update,
        freed: &mut Vec<ObjectId>,
    ) -> bool {
        let Some(order) = &self.pages.order else {
            return true;
        };
        let open = self.pages_of(document);
        let wanted: Option<Vec<Wanted>> = order
            .places()
            .iter()
            .enumerate()
            .map(|(index, place)| {
                let page = match place.source {
                    PageSource::File(page) => Which::OfTheTree(page.index()),
                    PageSource::Added(offset) => Which::New(self.pages.id_of(offset)?),
                };
                let rotate = (place.turned != 0)
                    .then(|| open.get(index).map(|page| page.rotate))
                    .flatten();
                Some(Wanted { page, rotate })
            })
            .collect();
        let Some(arranged) =
            wanted.and_then(|wanted| arrange(document, &wanted, &|id| update.current(id)))
        else {
            return false;
        };
        for (id, object) in arranged.objects {
            update.put(id, object);
        }
        let pages_gone = self.pages_taken_out(document);
        for id in arranged.freed.iter().chain(&pages_gone) {
            update.replacements.remove(id);
            // A page made of a template had a number and is no object of anything yet.
            if !document.get(*id).is_null() {
                freed.push(*id);
            }
        }
        freed.sort_unstable();
        freed.dedup();
        if !pages_gone.is_empty() && is_tagged(document) {
            update.unshown(crate::pdfua::Unshown::DeletedContentStillTagged);
        }
        write_labels(self, document, update);
        write_outline(self, document, update);
        if !pages_gone.is_empty() {
            for mark in self.marks_taken_out(document, &pages_gone) {
                update.replacements.remove(&mark);
            }
            leave_out_the_unreached(document, update, freed);
        }
        true
    }

    /// The objects of the pages a person took out, added ones among them.
    pub(super) fn pages_taken_out(&self, document: &Document) -> BTreeSet<ObjectId> {
        let Some(order) = &self.pages.order else {
            return BTreeSet::new();
        };
        // By the pages and not by what leads to one: a node does as well, and stays.
        let objects = |pages: Pages<'_>| {
            pages
                .every()
                .into_iter()
                .filter_map(|page| page?.id)
                .map(|id| document.place_of(id).0)
                .collect::<BTreeSet<ObjectId>>()
        };
        let open = objects(self.pages_of(document));
        let added = (0..self.pages.appended.len())
            .filter(|offset| !order.holds(PageSource::Added(*offset)))
            .filter_map(|offset| self.pages.id_of(offset));
        objects(Pages::new(document))
            .difference(&open)
            .copied()
            .chain(added)
            .collect()
    }

    /// The marks of the file that are on `gone`, [`Self::pages_taken_out`], and on no page that stays:
    /// what was done to them goes with them. A field's widget is none, since its field stays.
    pub(super) fn marks_taken_out(
        &self,
        document: &Document,
        gone: &BTreeSet<ObjectId>,
    ) -> BTreeSet<ObjectId> {
        if gone.is_empty() {
            return BTreeSet::new();
        }
        let marks = |page: &Dictionary| {
            let listed = crate::annotation::page_annots(document, page);
            // not a repair: a page that lists no annotations has none.
            let listed = listed.as_array().unwrap_or_default();
            listed
                .iter()
                .filter(|entry| {
                    let value = document.resolve(entry);
                    let subtype = value.as_dict().and_then(|mark| mark.get("Subtype"));
                    subtype
                        .and_then(Object::as_name)
                        .is_none_or(|subtype| subtype.as_bytes() != b"Widget")
                })
                .filter_map(Object::as_reference)
                .collect::<Vec<ObjectId>>()
        };
        let mut out: BTreeSet<ObjectId> = gone
            .iter()
            .filter_map(|page| document.value_of(*page).as_dict().map(&marks))
            .flatten()
            .collect();
        if !out.is_empty() {
            for page in self.pages_of(document).every().into_iter().flatten() {
                for mark in marks(&page.dict) {
                    out.remove(&mark);
                }
            }
        }
        out
    }
}

/// Whether the document states a structure tree (§14.7).
fn is_tagged(document: &Document) -> bool {
    document
        .catalog()
        .is_ok_and(|catalog| catalog.get("StructTreeRoot").is_some())
}

/// The catalog as the update has it, and its object.
fn catalog(document: &Document, update: &Update) -> Option<(ObjectId, Dictionary)> {
    let root = document.trailer().get("Root")?.as_reference()?;
    Some((root, update.current(root)?))
}

/// Writes `/PageLabels` where pages keep a label that their new place would not give them (§12.4.2).
fn write_labels(view: &ViewState, document: &Document, update: &mut Update) {
    if !view.has_page_order() {
        return;
    }
    let Some(labels) = view.labels_in_order(&PageLabels::read(document)) else {
        return;
    };
    if let Some((root, mut catalog)) = catalog(document, update) {
        let key = Name::new(&b"PageLabels"[..]);
        catalog.insert(key, Object::Dictionary(labels.number_tree()));
        update.put(root, Object::Dictionary(catalog));
    }
}

/// Writes the outline without the items whose page is gone: the chains they leave, and the counts
/// above them (§12.3.3).
fn write_outline(view: &ViewState, document: &Document, update: &mut Update) {
    let file = Pages::new(document);
    let before = Outline::read(document, &file);
    let Some(after) = view.outline_in_order(document, &before, &file.indices()) else {
        return;
    };
    if after.items == before.items {
        return;
    }
    let Some((root, mut catalog)) = catalog(document, update) else {
        return;
    };
    let (held, stated) = update.held(catalog.get("Outlines"));
    let Some(mut outlines) = stated else {
        return;
    };
    relink(update, held, &before.items, &after.items);
    state_children(&mut outlines, &after.items, true);
    if let Some(id) = held {
        update.put(id, Object::Dictionary(outlines));
    } else {
        catalog.insert(Name::new(&b"Outlines"[..]), Object::Dictionary(outlines));
        update.put(root, Object::Dictionary(catalog));
    }
}

/// Writes each item of `after` whose neighbours, children or destination are not what `before` had.
fn relink(update: &mut Update, parent: Option<ObjectId>, before: &[Item], after: &[Item]) {
    // What a list goes on with past what this reader took of it stays behind the last that stays.
    let beyond = before
        .last()
        .and_then(|last| update.current(last.id))
        .and_then(|dict| dict.get("Next").cloned());
    let were: BTreeMap<ObjectId, &Item> = before.iter().map(|item| (item.id, item)).collect();
    for (at, item) in after.iter().enumerate() {
        let Some(was) = were.get(&item.id) else {
            continue;
        };
        relink(update, Some(item.id), &was.children, &item.children);
        let Some(stated) = update.current(item.id) else {
            continue;
        };
        let mut dict = stated.clone();
        let named = |at: Option<usize>| {
            at.and_then(|at| after.get(at))
                .map(|item| Object::Reference(item.id))
        };
        set(&mut dict, "Prev", named(at.checked_sub(1)));
        let next = named(Some(at.saturating_add(1))).or_else(|| beyond.clone());
        set(&mut dict, "Next", next);
        if let Some(parent) = parent {
            set(&mut dict, "Parent", Some(Object::Reference(parent)));
        }
        if was.children != item.children {
            state_children(&mut dict, &item.children, item.open);
        }
        if was.destination.is_some() && item.destination.is_none() {
            dict.remove("Dest");
            dict.remove("A");
        }
        if dict != stated {
            update.put(item.id, Object::Dictionary(dict));
        }
    }
}

fn set(dict: &mut Dictionary, key: &str, value: Option<Object>) {
    match value {
        Some(value) => {
            dict.insert(Name::new(key.as_bytes()), value);
        }
        None => {
            dict.remove(key);
        }
    }
}

/// States `children` under `dict`, with Table 150's and Table 151's `/Count`: how many items are seen
/// under it, and that number below zero for an item that is closed.
fn state_children(dict: &mut Dictionary, children: &[Item], open: bool) {
    let end = |item: Option<&Item>| item.map(|item| Object::Reference(item.id));
    set(dict, "First", end(children.first()));
    set(dict, "Last", end(children.last()));
    let seen = Outline {
        items: children.to_vec(),
        ..Outline::default()
    }
    .visible_count();
    // not a repair: an outline is read to a bound far below `i64`'s.
    let seen = i64::try_from(seen).unwrap_or(i64::MAX);
    let count = if open { seen } else { seen.saturating_neg() };
    set(
        dict,
        "Count",
        (!children.is_empty()).then_some(Object::Integer(count)),
    );
}

/// Leaves out the objects this save would add to the file and that nothing in it leads to: what a
/// person put on a page they then took out.
fn leave_out_the_unreached(document: &Document, update: &mut Update, freed: &mut Vec<ObjectId>) {
    let supplied = document.supplement().map(|supplement| supplement.objects());
    let of_the_file: BTreeSet<u32> = document
        .xref()
        .object_numbers()
        .filter(|number| {
            !supplied.is_some_and(|objects| {
                objects.contains_key(&ObjectId {
                    number: *number,
                    generation: 0,
                })
            })
        })
        .collect();
    let mut new: BTreeSet<ObjectId> = update
        .replacements
        .keys()
        .copied()
        .chain(supplied.into_iter().flat_map(BTreeMap::keys).copied())
        .filter(|id| !of_the_file.contains(&id.number))
        .collect();
    let mut pending: Vec<Object> = update
        .replacements
        .iter()
        .filter(|(id, _)| !new.contains(id))
        .map(|(_, object)| object.clone())
        .collect();
    while let Some(object) = pending.pop() {
        match object {
            Object::Reference(id) => {
                if new.remove(&id) {
                    pending.push(update.stated(id));
                }
            }
            Object::Array(items) => pending.extend(items.iter().cloned()),
            Object::Dictionary(dict) => pending.extend(dict.iter().map(|(_, value)| value.clone())),
            Object::Stream(stream) => {
                pending.extend(stream.dict.iter().map(|(_, value)| value.clone()));
            }
            _ => {}
        }
    }
    for id in new {
        update.replacements.remove(&id);
        if supplied.is_some_and(|objects| objects.contains_key(&id)) && !freed.contains(&id) {
            freed.push(id);
        }
    }
}
