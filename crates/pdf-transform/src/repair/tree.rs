//! The pages of a damaged file, and the page tree its mended copy states them in.
//!
//! ISO 32000-2 §7.7.3.1 makes the page tree what "defines the ordering of pages in the document". A
//! tree a reader can walk crosses as its producer wrote it. Any other is written as one node that
//! lists the pages this reader found: by the tree as far as it can be walked, and otherwise by
//! their own `/Type /Page`, in the order of their object numbers, which is a guess and is said to be
//! one (ADR 11065 point 5). §7.7.3.2 leaves the shape to us: "PDF processors shall not be required
//! to preserve the existing structure of the page tree."
//!
//! # Pages below a lost node
//!
//! Table 30 has every node but the root name its `/Parent`, and Table 31 every page. So where a
//! `/Kids` array lists an object that is not in the file, the pages that name *that object* as
//! their `/Parent` are the ones that were below it, and they take its place. A page that names a
//! node which is there and does not list it is another matter: somebody took that page out, and it
//! stays out.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::page_tree_edit::{INHERITABLE, supplies};
use pdf_model::{Page, Pages};
use pdf_syntax::Document;
use pdf_syntax::linearize::{self, State};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::Edits;

use crate::optimize::{catalog_of, refuse_a_source_a_copy_would_carry_broken};
use crate::page_tree::{
    Descent, MAX_DEPTH, MAX_NODES_VISITED, children_not_held, resolved_entries,
};

/// One page of the copy.
pub(super) struct Sheet {
    /// The page as the damaged file shows it; `None` for one it no longer showed.
    pub(super) shown: Option<Page>,
    /// The page's object, where it is one.
    pub(super) id: Option<ObjectId>,
    /// Its dictionary as the copy states it.
    pub(super) dict: Dictionary,
}

/// What a copy is written from.
pub(super) struct Tree {
    /// The catalog, in the source's numbering; a new number where the file names none.
    pub(super) root: ObjectId,
    /// The objects the copy states otherwise than the file: none where the tree crosses as it is.
    pub(super) edits: Edits,
    /// The pages, in the copy's order.
    pub(super) sheets: Vec<Sheet>,
    /// Whether the tree was written anew.
    pub(super) written_anew: bool,
    /// Whether the order of the pages is this reader's and not the file's.
    pub(super) order_is_a_guess: bool,
    /// Whether the catalog itself was not in the file.
    pub(super) catalog_was_lost: bool,
}

impl Tree {
    /// The pages of `document` and the tree its copy states.
    pub(super) fn of(document: &Document) -> Self {
        let pages = Pages::new(document);
        let guessed = pages.found_by_scanning().is_some();
        let shown: Vec<Page> = pages.every().into_iter().flatten().collect();
        let descent = Descent::of(document, &pages);
        let lost = if guessed {
            Vec::new()
        } else {
            below_lost_nodes(document)
        };
        let not_held = children_not_held(document);
        let root = catalog_of(document).ok();
        let stands = lost.is_empty()
            && not_held.not_held == 0
            && not_held.naming_nothing == 0
            && shown.iter().all(|page| page.damaged_dictionary.is_none())
            && root.is_some_and(|root| {
                refuse_a_source_a_copy_would_carry_broken(document, root).is_ok()
            });
        if let (true, Some(root)) = (stands, root) {
            return Self {
                root,
                edits: Edits::new(),
                sheets: shown
                    .into_iter()
                    .map(|page| Sheet {
                        id: page.id,
                        dict: page.dict.clone(),
                        shown: Some(page),
                    })
                    .collect(),
                written_anew: false,
                order_is_a_guess: false,
                catalog_was_lost: false,
            };
        }
        Writer::new(document, &descent).tree(root, shown, lost, guessed)
    }
}

/// The pages below one node that is not in the file.
struct Below {
    /// The last page before the node's place, `None` where it is the first.
    after: Option<ObjectId>,
    /// The node.
    node: ObjectId,
    /// The pages that name it, by object number.
    pages: Vec<ObjectId>,
}

/// The pages below each node a `/Kids` lists and the file does not hold, in the tree's order.
fn below_lost_nodes(document: &Document) -> Vec<Below> {
    let mut missing: Vec<(Option<ObjectId>, ObjectId)> = Vec::new();
    let mut last = None;
    let mut entered = BTreeSet::new();
    // not a repair: a file with no catalog has no tree to walk, and its pages are found otherwise.
    let catalog = document.catalog().unwrap_or_default();
    let mut pending: Vec<(ObjectId, usize)> = catalog
        .get("Pages")
        .and_then(Object::as_reference)
        .map(|root| (root, 0))
        .into_iter()
        .collect();
    while let Some((id, depth)) = pending.pop() {
        if depth > MAX_DEPTH || entered.len() > MAX_NODES_VISITED || !entered.insert(id) {
            continue;
        }
        let value = document.value_of(id);
        let Some(dict) = value.as_dict() else {
            // An object whose dictionary reads in part is a page the reader draws from that part.
            if value.is_null() && document.damaged_dictionary(id).is_none() {
                missing.push((last, id));
            }
            continue;
        };
        let kids = document.get_key(dict, "Kids");
        let Some(kids) = kids.as_array() else {
            last = Some(id);
            continue;
        };
        // Last first, so that the first child's subtree is the next one entered.
        let children = kids.iter().rev().filter_map(Object::as_reference);
        pending.extend(children.map(|child| (child, depth.saturating_add(1))));
    }
    if missing.is_empty() {
        return Vec::new();
    }
    let mut by_parent = children_by_parent(document, &entered);
    missing
        .into_iter()
        .filter_map(|(after, node)| {
            let mut pages = Vec::new();
            let mut pending = vec![node];
            while let Some(parent) = pending.pop() {
                for child in by_parent.remove(&parent).unwrap_or_default() {
                    match child {
                        Child::Page(id) => pages.push(id),
                        Child::Node(id) => pending.push(id),
                    }
                }
            }
            (!pages.is_empty()).then_some(Below { after, node, pages })
        })
        .collect()
}

/// An object that names a node of the page tree as its `/Parent`.
enum Child {
    /// A page.
    Page(ObjectId),
    /// Another node.
    Node(ObjectId),
}

/// Every page and node the tree does not reach, by the `/Parent` it names, in ascending object
/// number. Taken out of the map as they are placed, so that none is placed twice and a cycle ends.
fn children_by_parent(
    document: &Document,
    reached: &BTreeSet<ObjectId>,
) -> BTreeMap<ObjectId, Vec<Child>> {
    let mut by_parent: BTreeMap<ObjectId, Vec<Child>> = BTreeMap::new();
    for number in document.xref().object_numbers() {
        let id = document.defined_id(number);
        let Object::Dictionary(dict) = document.get(id) else {
            continue;
        };
        let Some(parent) = dict.get("Parent").and_then(Object::as_reference) else {
            continue;
        };
        if reached.contains(&id) {
            continue;
        }
        let child = match document
            .get_key(&dict, "Type")
            .as_name()
            .map(Name::as_bytes)
        {
            Some(b"Page") => Child::Page(id),
            Some(b"Pages") => Child::Node(id),
            _ => continue,
        };
        by_parent.entry(parent).or_default().push(child);
    }
    by_parent
}

/// Writes a page tree of one node.
struct Writer<'a> {
    /// The damaged file.
    document: &'a Document,
    /// The node each page is reached from.
    descent: &'a Descent,
    /// What is written.
    edits: Edits,
    /// The next object number that is nobody's.
    next: u32,
    /// The value an old node hands down, by the node and the entry, once it has an object.
    handed: BTreeMap<(ObjectId, &'static str), Object>,
    /// The `/Resources` a page written in its parent's array was read with, by address: the page
    /// keeps them alive.
    resolved: BTreeMap<usize, Object>,
}

impl<'a> Writer<'a> {
    /// Nothing written yet.
    fn new(document: &'a Document, descent: &'a Descent) -> Self {
        Self {
            document,
            descent,
            edits: Edits::new(),
            next: document.next_object_number_searched(),
            handed: BTreeMap::new(),
            resolved: BTreeMap::new(),
        }
    }

    /// An object number that is nobody's.
    fn number(&mut self) -> ObjectId {
        let id = ObjectId::new(self.next, 0);
        self.next = self.next.saturating_add(1);
        id
    }

    /// The tree: the pages shown, and in their places those below a lost node.
    fn tree(
        mut self,
        root: Option<ObjectId>,
        shown: Vec<Page>,
        lost: Vec<Below>,
        guessed: bool,
    ) -> Tree {
        let node = self.number();
        let mut found: BTreeMap<Option<ObjectId>, Vec<Below>> = BTreeMap::new();
        for below in lost {
            found.entry(below.after).or_default().push(below);
        }
        let order_is_a_guess = guessed || !found.is_empty();
        let mut sheets = Vec::with_capacity(shown.len());
        let first = found.remove(&None).unwrap_or_default();
        self.found_again(first, node, &mut sheets);
        for page in shown {
            let id = page.id;
            let sheet = self.shown(page, node);
            sheets.push(sheet);
            if id.is_some() {
                let after = found.remove(&id).unwrap_or_default();
                self.found_again(after, node, &mut sheets);
            }
        }
        let kids: Vec<Object> = sheets
            .iter()
            .filter_map(|sheet| sheet.id.map(Object::Reference))
            .collect();
        let mut tree = Dictionary::new();
        tree.insert(name("Type"), Object::Name(name("Pages")));
        tree.insert(
            name("Count"),
            Object::Integer(i64::try_from(kids.len()).unwrap_or(i64::MAX)),
        );
        tree.insert(name("Kids"), Object::Array(kids.into()));
        self.edits.insert(node, Object::Dictionary(tree));

        let kept = self.document.catalog().ok();
        let catalog_was_lost = kept.is_none();
        // not a repair: Table 29's two required entries are written below, over nothing where the
        // file holds no catalog, and the loss is said.
        let mut catalog = kept.unwrap_or_default();
        catalog.insert(name("Type"), Object::Name(name("Catalog")));
        catalog.insert(name("Pages"), Object::Reference(node));
        let root = match root {
            Some(root) if !catalog_was_lost => root,
            _ => self.number(),
        };
        self.edits.insert(root, Object::Dictionary(catalog));
        Tree {
            root,
            edits: self.edits,
            sheets,
            written_anew: true,
            order_is_a_guess,
            catalog_was_lost,
        }
    }

    /// Adds the pages below lost nodes.
    fn found_again(&mut self, found: Vec<Below>, node: ObjectId, sheets: &mut Vec<Sheet>) {
        for Below {
            node: gone, pages, ..
        } in found
        {
            let above = self.descent.above(gone);
            for id in pages {
                let Object::Dictionary(dict) = self.document.get(id) else {
                    continue;
                };
                let dict = self.stated(dict, above, node);
                self.edits.insert(id, Object::Dictionary(dict.clone()));
                sheets.push(Sheet {
                    shown: None,
                    id: Some(id),
                    dict,
                });
            }
        }
    }

    /// One page the file shows, as the copy states it.
    fn shown(&mut self, page: Page, node: ObjectId) -> Sheet {
        let whole = page.damaged_dictionary.is_none();
        let (id, dict) = match page.id {
            Some(id) if whole => {
                let above = self
                    .descent
                    .above(id)
                    .or_else(|| page.dict.get("Parent").and_then(Object::as_reference));
                // The object that holds the page, which a chain of references may lead to.
                let id = self.document.place_of(id).0;
                (id, self.stated(page.dict.clone(), above, node))
            }
            named => {
                let id = named.unwrap_or_else(|| self.number());
                let (mut dict, resources) = resolved_entries(self.document, page.clone());
                if let Some(resources) = resources {
                    let at = Arc::as_ptr(&resources).addr();
                    let held = if let Some(held) = self.resolved.get(&at) {
                        held.clone()
                    } else {
                        let held = self.held(Object::Dictionary((*resources).clone()));
                        self.resolved.insert(at, held.clone());
                        held
                    };
                    dict.insert(name("Resources"), held);
                }
                (id, self.stated(dict, None, node))
            }
        };
        self.edits.insert(id, Object::Dictionary(dict.clone()));
        Sheet {
            id: Some(id),
            dict,
            shown: Some(page),
        }
    }

    /// A page's dictionary under the new node, with what its old nodes handed down (§7.7.3.4)
    /// stated on it.
    fn stated(
        &mut self,
        mut dict: Dictionary,
        above: Option<ObjectId>,
        node: ObjectId,
    ) -> Dictionary {
        for key in INHERITABLE {
            if supplies(self.document, &dict, key) {
                continue;
            }
            let Some(above) = above else { continue };
            let value = if let Some(held) = self.handed.get(&(above, key)) {
                held.clone()
            } else {
                let Some(value) = self.descent.inherited(self.document, above, key) else {
                    continue;
                };
                // One object however many pages inherit it: §7.7.3.4 has a value inherited as it is.
                let held = match value {
                    Object::Reference(_) => value,
                    direct => self.held(direct),
                };
                self.handed.insert((above, key), held.clone());
                held
            };
            dict.insert(name(key), value);
        }
        dict.insert(name("Type"), Object::Name(name("Page")));
        dict.insert(name("Parent"), Object::Reference(node));
        dict
    }

    /// `value` as an object of its own.
    fn held(&mut self, value: Object) -> Object {
        let id = self.number();
        self.edits.insert(id, value);
        Object::Reference(id)
    }
}

/// A name.
fn name(text: &str) -> Name {
    Name::new(text.as_bytes())
}

/// How many pages the file says it has: its page tree's root by Table 30's `/Count`, or a
/// linearised file's first dictionary by Table F.1's `/N`, whichever says more, since a cut takes
/// one or the other.
///
/// Each page is an object, and no file has more objects than bytes: a count past that is damage
/// too, and says nothing.
pub(super) fn pages_stated(document: &Document) -> Option<usize> {
    let root = document
        .catalog()
        .ok()
        .map(|catalog| document.get_key(&catalog, "Pages"))
        .and_then(|root| document.integer_key(root.as_dict()?, "Count"))
        .and_then(|count| usize::try_from(count).ok());
    let first = match linearize::state(document) {
        State::Linearized(first) => Some(first),
        // Table F.1 has a mismatch of `/L` mean that the rest is to be ignored, and a file that
        // was added to is what that is for. One that is shorter than it says was cut, and its
        // producer's count is evidence of how much.
        State::NoLongerLinearized { parameters, length } if length < parameters.length => {
            Some(parameters)
        }
        State::NoLongerLinearized { .. } | State::Ordinary => None,
    }
    .and_then(|first| usize::try_from(first.pages).ok());
    let believable = |count: &usize| *count <= document.bytes().len();
    root.filter(believable).max(first.filter(believable))
}

/// How long the file was when it was written, where it says so and is shorter now.
pub(super) fn length_stated(document: &Document) -> Option<u64> {
    match linearize::state(document) {
        State::NoLongerLinearized { parameters, length } if length < parameters.length => {
            Some(parameters.length)
        }
        _ => None,
    }
}
