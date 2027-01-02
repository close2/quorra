//! Which pages an object is on, for a person who is shown where something was lost.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::page::Pages;
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

/// How many names of objects are followed before the walk ends. What was not reached by then is said of no
/// page, and a person is shown the loss without one.
const MOST_NAMES: usize = 1 << 21;

/// The entries that lead from a thing on a page back to what holds it, or to another page's.
const BACK: [&str; 7] = ["Parent", "P", "Prev", "Next", "First", "Last", "IRT"];

/// Every object the pages of a document reach, with what named it.
#[derive(Debug, Default)]
pub(super) struct Placed {
    /// The pages that are or name the object themselves, counted from 1.
    on: BTreeMap<ObjectId, BTreeSet<usize>>,
    /// The objects that name it.
    named_by: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
}

impl Placed {
    /// Walks `document` once from every page, each object followed once whichever page it was reached from.
    pub(super) fn of(document: &Document) -> Self {
        let mut out = Self::default();
        let every = Pages::new(document).every();
        let pages: BTreeSet<ObjectId> = every.iter().flatten().filter_map(|page| page.id).collect();
        let mut queue: Vec<ObjectId> = Vec::new();
        for (number, page) in (1_usize..).zip(&every) {
            let Some(page) = page else {
                continue;
            };
            let mut named: BTreeSet<ObjectId> = page.id.into_iter().collect();
            names_in(&page.dict, &mut named);
            names_in(&page.resources, &mut named);
            for id in named {
                // A page that names another, as a destination does, does not hold what is on it.
                if Some(id) == page.id || !pages.contains(&id) {
                    out.on.entry(id).or_default().insert(number);
                    queue.push(id);
                }
            }
        }
        let mut followed: BTreeSet<ObjectId> = pages.clone();
        let mut names = 0_usize;
        while let Some(id) = queue.pop() {
            if !followed.insert(id) {
                continue;
            }
            let mut below = BTreeSet::new();
            match document.get(id) {
                Object::Dictionary(dict) => names_in(&dict, &mut below),
                Object::Stream(stream) => names_in(&stream.dict, &mut below),
                other => names_of(&other, &mut below),
            }
            names = names.saturating_add(below.len());
            if names > MOST_NAMES {
                break;
            }
            for one in below.into_iter().filter(|one| !pages.contains(one)) {
                out.named_by.entry(one).or_default().insert(id);
                queue.push(one);
            }
        }
        out
    }

    /// The pages that are or reach one of `objects`, counted from 1.
    pub(super) fn pages(&self, objects: impl Iterator<Item = ObjectId>) -> BTreeSet<usize> {
        let mut pages = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut queue: Vec<ObjectId> = objects.collect();
        while let Some(id) = queue.pop() {
            if seen.insert(id) {
                pages.extend(self.on.get(&id).into_iter().flatten());
                queue.extend(self.named_by.get(&id).into_iter().flatten());
            }
        }
        pages
    }
}

/// The objects `dict` names, but for what leads back.
fn names_in(dict: &Dictionary, names: &mut BTreeSet<ObjectId>) {
    for (key, value) in dict.iter() {
        if !BACK.iter().any(|back| key.as_bytes() == back.as_bytes()) {
            names_of(value, names);
        }
    }
}

fn names_of(object: &Object, names: &mut BTreeSet<ObjectId>) {
    match object {
        Object::Reference(id) => {
            names.insert(*id);
        }
        Object::Array(items) => items.iter().for_each(|item| names_of(item, names)),
        Object::Dictionary(dict) => names_in(dict, names),
        Object::Stream(stream) => names_in(&stream.dict, names),
        _ => {}
    }
}
