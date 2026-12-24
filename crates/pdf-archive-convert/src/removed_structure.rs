//! The structure an annotation the conversion removes takes with it (review 2505's P10, ADR 4371).
//!
//! ISO 19005-2 and ISO 19005-4 section 6.3 have the archive take a forbidden annotation, or one
//! whose flags they forbid, off its page's `/Annots` (`super::rewrite`'s annotation removals). In a
//! tagged document the annotation is also a content item of the structure tree: ISO 32000-2
//! §14.7.5.3 names it from an element by an object reference, whose Table 358 `/Obj` is "\[t]he
//! referenced object", and §14.7.5.4's parent tree leads the annotation's `/StructParent` back to
//! that element. Left alone, both go on naming an annotation no page shows, and the walk that
//! copies what the output reaches would carry the annotation in through them. So the removal takes:
//!
//! - **every object reference naming a removed annotation**, out of the `/K` that holds it;
//! - **every element that held nothing else**, out of its parent's `/K`, and so on upward while a
//!   parent is left holding nothing — the tree's root excepted, which is not an element. An element
//!   stating an `/ID` stays, with no `/K`, because the `/IDTree` names it and would carry it into
//!   the output without a parent that lists it;
//! - **the parent tree's entry under each removed annotation's `/StructParent`**, with every
//!   `/Limits` on the way to it stated again from the keys that remain (§7.9.7, Table 36).
//!
//! The walk reads the tree's elements once each, with a set of those visited, so a cycle in a
//! malformed file ends the walk rather than looping; and the parent tree's nodes once each, a node
//! met again being a shape §7.9.7 does not describe and a refusal by name. Everything it reads —
//! an element, an item of a `/K`, a node and an entry of the parent tree — counts against
//! [`MAX_READ`], because one array or one node may be named by many; it stops at [`MAX_DEPTH`]
//! levels, refusing the conversion by name past either.
//!
//! **What it finds is an edit rather than a dictionary**: [`RemovedStructure::edit`] takes the
//! entries out of the node as the edits before it left it, so that an entry the parent tree gained
//! for an appended page stays (`doc/adr/9593`).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

/// How many elements, `/K` items and parent-tree nodes and entries one conversion reads: well above
/// the tree of a tagged book, whose every sequence is one item.
const MAX_READ: usize = 1 << 22;

/// How deep the walk follows elements and the parent tree's nodes.
const MAX_DEPTH: usize = 256;

/// Why the structure of a removed annotation could not be taken out with it.
pub(super) const TOO_LARGE: &str = "the structure tree holds more elements and content items \
     than this conversion reads, or nests deeper than it follows, so the elements naming an \
     annotation it removes could not be found";

/// Why a parent tree reaching one node twice is not edited.
const NODE_TWICE: &str = "the structure tree's ParentTree names one of its own nodes twice \
     through /Kids, so it is not the tree ISO 32000-2 \u{a7}7.9.7 describes, and the entry of an \
     annotation this conversion removes could not be taken out of it";

/// What the structure tree loses with the annotations removed.
#[derive(Debug, Default)]
pub(super) struct RemovedStructure {
    /// The annotations removed, whose object references go.
    annotations: BTreeSet<ObjectId>,
    /// The indirect items that go from the `/K` naming them: object references to a removed
    /// annotation, and elements that held nothing else.
    elements: BTreeSet<ObjectId>,
    /// The indirect dictionaries whose `/K` loses an item: elements, and the tree's root.
    holders: BTreeSet<ObjectId>,
    /// The removed annotations' `/StructParent` keys, whose entries go.
    keys: BTreeSet<i64>,
    /// The parent tree's indirect nodes that lose an entry, or a node under them does.
    nodes: BTreeMap<ObjectId, Limits>,
    /// The same of the parent tree's root where the structure tree's root states it directly.
    direct_parent_tree: Option<Limits>,
    /// The root's object, or `None` where the catalog states the root directly.
    root: Option<ObjectId>,
    /// Whether a root the catalog states directly loses anything.
    direct_root_changes: bool,
}

/// The least and greatest key under one node of the parent tree, as the source states its
/// `/Limits` and as they are once the removed entries are gone (§7.9.7, Table 37).
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// The greatest key the source's `/Limits` states.
    stated_greatest: Option<i64>,
    /// The least and the greatest key that stay, or `None` where none does.
    kept: Option<(i64, i64)>,
}

/// What one element's walk found.
enum Outcome {
    /// Nothing under it names a removed annotation.
    Untouched,
    /// Something under it goes, and it keeps something.
    Changed,
    /// Everything under it goes, so it goes too.
    Emptied,
}

impl RemovedStructure {
    /// What `document`'s structure tree loses with `annotations`.
    ///
    /// # Errors
    ///
    /// [`TOO_LARGE`], where the tree is past [`MAX_READ`] or [`MAX_DEPTH`], and [`NODE_TWICE`].
    pub(super) fn of(
        document: &Document,
        annotations: BTreeSet<ObjectId>,
    ) -> Result<Self, &'static str> {
        let mut removed = Self {
            annotations,
            ..Self::default()
        };
        if removed.annotations.is_empty() {
            return Ok(removed);
        }
        // not a repair: a document with no catalog or no tree has no structure to take out.
        let catalog = document.catalog().unwrap_or_default();
        let (root, at) = match catalog.get("StructTreeRoot") {
            Some(Object::Reference(at)) => match document.get(*at) {
                Object::Dictionary(root) => (root, Some(*at)),
                _ => return Ok(removed),
            },
            Some(Object::Dictionary(root)) => (root.clone(), None),
            _ => return Ok(removed),
        };
        removed.root = at;
        let mut walk = Walk {
            document,
            removed: &mut removed,
            seen: BTreeSet::new(),
            read: 0,
        };
        let kids_change = match root.get("K") {
            Some(kids) => walk.kids(kids, 0)?.0,
            None => false,
        };
        walk.removed.keys = walk
            .removed
            .annotations
            .iter()
            .filter_map(|annotation| match document.get(*annotation) {
                Object::Dictionary(dict) => document.get_key(&dict, "StructParent").as_integral(),
                _ => None,
            })
            .collect();
        let tree_changes = match root.get("ParentTree") {
            Some(Object::Reference(node_at)) => {
                if let Object::Dictionary(node) = document.get(*node_at) {
                    walk.seen.insert(*node_at);
                    if let Some(limits) = walk.prune(&node, 0)? {
                        walk.removed.nodes.insert(*node_at, limits);
                    }
                }
                false
            }
            Some(Object::Dictionary(node)) => {
                walk.removed.direct_parent_tree = walk.prune(node, 0)?;
                walk.removed.direct_parent_tree.is_some()
            }
            _ => false,
        };
        match at {
            Some(at) if kids_change || tree_changes => {
                removed.holders.insert(at);
            }
            None => removed.direct_root_changes = kids_change || tree_changes,
            Some(_) => {}
        }
        Ok(removed)
    }

    /// Writes into `out`, the dictionary at `id`, what it loses; `true` where it lost anything.
    pub(super) fn edit(
        &self,
        document: &Document,
        id: ObjectId,
        out: &mut Dictionary,
        catalog: bool,
    ) -> bool {
        if self.annotations.is_empty() {
            return false;
        }
        let mut changed = false;
        if let Some(limits) = self.nodes.get(&id) {
            self.edit_node(document, *limits, out);
            changed = true;
        }
        if self.holders.contains(&id) {
            changed |= self.edit_holder(document, out);
        }
        if catalog
            && self.root.is_none()
            && self.direct_root_changes
            && let Some(Object::Dictionary(root)) = out.get("StructTreeRoot")
        {
            let mut root = root.clone();
            self.edit_holder(document, &mut root);
            out.insert(Name::new(&b"StructTreeRoot"[..]), Object::Dictionary(root));
            changed = true;
        }
        changed
    }

    /// An element's or the root's `/K` without what goes, and a root's direct parent tree as it is
    /// written.
    fn edit_holder(&self, document: &Document, out: &mut Dictionary) -> bool {
        let mut changed = false;
        if let Some(kids) = out.get("K").cloned()
            && let Some(kept) = self.kept(document, &kids)
        {
            if kept.is_empty() {
                out.remove("K");
            } else {
                out.insert(Name::new(&b"K"[..]), Object::Array(kept.into()));
            }
            changed = true;
        }
        if let Some(limits) = self.direct_parent_tree
            && let Some(Object::Dictionary(tree)) = out.get("ParentTree")
        {
            let mut tree = tree.clone();
            self.edit_node(document, limits, &mut tree);
            out.insert(Name::new(&b"ParentTree"[..]), Object::Dictionary(tree));
            changed = true;
        }
        changed
    }

    /// Takes the removed annotations' entries out of a node of the parent tree, whatever entries
    /// it has gained, and restates its `/Limits` where it states any.
    fn edit_node(&self, document: &Document, limits: Limits, out: &mut Dictionary) {
        if let Object::Array(numbers) = document.get_key(out, "Nums") {
            let kept: Vec<Object> = numbers
                .chunks(2)
                .filter(|pair| !goes(document, &self.keys, pair))
                .flatten()
                .cloned()
                .collect();
            if kept.len() != numbers.len() {
                out.insert(Name::new(&b"Nums"[..]), Object::Array(kept.into()));
            }
        }
        // A node left with no key has no least and no greatest, and keeps the entry it had. One
        // that gained entries states a greatest key of its own by now, past every key it held.
        let greatest = greatest_stated(document, out);
        if let (Some(stated), Some((least, kept))) = (greatest, limits.kept) {
            let greatest = if greatest == limits.stated_greatest {
                kept
            } else {
                stated
            };
            out.insert(
                Name::new(&b"Limits"[..]),
                Object::Array(vec![Object::Integer(least), Object::Integer(greatest)].into()),
            );
        }
    }

    /// The items of a `/K` that stay, or `None` where every one stays as it is.
    ///
    /// A `/K` written as an array object of its own is read through, and what stays is written
    /// into the holder in its place.
    fn kept(&self, document: &Document, kids: &Object) -> Option<Vec<Object>> {
        let resolved = match kids {
            Object::Reference(at) => match document.get(*at) {
                Object::Array(items) => Object::Array(items),
                _ => kids.clone(),
            },
            _ => kids.clone(),
        };
        let items = match &resolved {
            Object::Array(items) => &items[..],
            single => std::slice::from_ref(single),
        };
        let mut kept = Vec::with_capacity(items.len());
        let mut changed = false;
        for item in items {
            match item {
                Object::Reference(at) if self.elements.contains(at) => changed = true,
                Object::Dictionary(dict) if self.names_a_removed_annotation(dict) => {
                    changed = true;
                }
                Object::Dictionary(dict) if is_element(dict) => {
                    match dict.get("K").and_then(|inner| self.kept(document, inner)) {
                        Some(inner) if inner.is_empty() && dict.get("ID").is_none() => {
                            changed = true;
                        }
                        Some(inner) => {
                            let mut element = dict.clone();
                            if inner.is_empty() {
                                element.remove("K");
                            } else {
                                element.insert(Name::new(&b"K"[..]), Object::Array(inner.into()));
                            }
                            kept.push(Object::Dictionary(element));
                            changed = true;
                        }
                        None => kept.push(item.clone()),
                    }
                }
                _ => kept.push(item.clone()),
            }
        }
        changed.then_some(kept)
    }

    /// Whether `dict` is an object reference (Table 358) to a removed annotation.
    fn names_a_removed_annotation(&self, dict: &Dictionary) -> bool {
        is_object_reference(dict)
            && matches!(dict.get("Obj"), Some(Object::Reference(at)) if self.annotations.contains(at))
    }
}

/// The walk of one tree.
struct Walk<'a> {
    document: &'a Document,
    removed: &'a mut RemovedStructure,
    seen: BTreeSet<ObjectId>,
    read: usize,
}

impl Walk<'_> {
    /// Counts `more` things read against [`MAX_READ`].
    fn charge(&mut self, more: usize) -> Result<(), &'static str> {
        self.read = self.read.saturating_add(more);
        if self.read > MAX_READ {
            return Err(TOO_LARGE);
        }
        Ok(())
    }

    /// One `/K`: whether anything in it goes, and whether everything in it goes.
    fn kids(&mut self, kids: &Object, depth: usize) -> Result<(bool, bool), &'static str> {
        let resolved = match kids {
            Object::Reference(at) => match self.document.get(*at) {
                // A `/K` written as its own array object, which the holder's edit writes in place.
                Object::Array(items) => Object::Array(items),
                _ => kids.clone(),
            },
            _ => kids.clone(),
        };
        let items = match &resolved {
            Object::Array(items) => &items[..],
            single => std::slice::from_ref(single),
        };
        // Before the items are read, and each time an array many elements name is met.
        self.charge(items.len())?;
        let mut changed = false;
        let mut every_item_goes = !items.is_empty();
        for item in items {
            let goes = match item {
                Object::Reference(at) => match self.document.get(*at) {
                    Object::Dictionary(dict) if self.removed.names_a_removed_annotation(&dict) => {
                        self.removed.elements.insert(*at);
                        true
                    }
                    Object::Dictionary(dict) if is_element(&dict) => {
                        // An element met again is answered as it was the first time.
                        if self.seen.insert(*at) {
                            match self.element(&dict, depth)? {
                                Outcome::Untouched => false,
                                Outcome::Changed => {
                                    self.removed.holders.insert(*at);
                                    false
                                }
                                Outcome::Emptied => {
                                    self.removed.elements.insert(*at);
                                    true
                                }
                            }
                        } else {
                            self.removed.elements.contains(at)
                        }
                    }
                    _ => false,
                },
                Object::Dictionary(dict) if self.removed.names_a_removed_annotation(dict) => true,
                Object::Dictionary(dict) if is_element(dict) => match self.element(dict, depth)? {
                    Outcome::Untouched => false,
                    Outcome::Changed => {
                        changed = true;
                        false
                    }
                    Outcome::Emptied => true,
                },
                _ => false,
            };
            changed |= goes;
            every_item_goes &= goes;
        }
        Ok((changed, changed && every_item_goes))
    }

    /// One element.
    fn element(&mut self, element: &Dictionary, depth: usize) -> Result<Outcome, &'static str> {
        self.charge(1)?;
        if depth >= MAX_DEPTH {
            return Err(TOO_LARGE);
        }
        let Some(kids) = element.get("K") else {
            return Ok(Outcome::Untouched);
        };
        let (changed, emptied) = self.kids(kids, depth.saturating_add(1))?;
        Ok(match (changed, emptied) {
            (false, _) => Outcome::Untouched,
            (true, true) if element.get("ID").is_none() => Outcome::Emptied,
            (true, _) => Outcome::Changed,
        })
    }

    /// One node of the parent tree: the keys it is left with, or `None` where it loses none. Its
    /// indirect kids that lose one are written into the removal's nodes.
    fn prune(&mut self, node: &Dictionary, depth: usize) -> Result<Option<Limits>, &'static str> {
        self.charge(1)?;
        if depth >= MAX_DEPTH {
            return Err(TOO_LARGE);
        }
        let mut changed = false;
        let mut kept: Option<(i64, i64)> = None;
        let mut keep = |least: i64, greatest: i64| {
            kept = Some(kept.map_or((least, greatest), |(from, to)| {
                (from.min(least), to.max(greatest))
            }));
        };
        if let Object::Array(numbers) = self.document.get_key(node, "Nums") {
            self.charge(numbers.len())?;
            for pair in numbers.chunks(2) {
                if goes(self.document, &self.removed.keys, pair) {
                    changed = true;
                } else if let Some(key) = key_of(self.document, pair) {
                    keep(key, key);
                }
            }
        }
        if let Object::Array(kids) = self.document.get_key(node, "Kids") {
            self.charge(kids.len())?;
            for kid in kids.iter() {
                let Object::Reference(at) = kid else {
                    continue;
                };
                let Object::Dictionary(child) = self.document.get(*at) else {
                    continue;
                };
                if !self.seen.insert(*at) {
                    return Err(NODE_TWICE);
                }
                let pruned = self.prune(&child, depth.saturating_add(1))?;
                if let Some(limits) = pruned {
                    changed = true;
                    self.removed.nodes.insert(*at, limits);
                }
                // A kid left with no key keeps the `/Limits` it states, and so does one that
                // loses none.
                if let Some((least, greatest)) = pruned
                    .and_then(|limits| limits.kept)
                    .or_else(|| stated_limits(self.document, &child))
                {
                    keep(least, greatest);
                }
            }
        }
        Ok(changed.then(|| Limits {
            stated_greatest: greatest_stated(self.document, node),
            kept,
        }))
    }
}

/// The key of one pair of a `/Nums` array.
fn key_of(document: &Document, pair: &[Object]) -> Option<i64> {
    document.resolve(pair.first()?).as_integral()
}

/// Whether one pair of a `/Nums` array is a removed annotation's entry.
///
/// §14.7.5.4 makes an object's value "an indirect reference to the parent structure element" and a
/// page's an array of them, so an array under the annotation's key is a page's entry the annotation
/// states the key of by mistake, and stays.
fn goes(document: &Document, keys: &BTreeSet<i64>, pair: &[Object]) -> bool {
    key_of(document, pair).is_some_and(|key| keys.contains(&key))
        && !pair
            .get(1)
            .is_some_and(|value| matches!(document.resolve(value), Object::Array(_)))
}

/// A node's `/Limits` as the file states them.
fn stated_limits(document: &Document, node: &Dictionary) -> Option<(i64, i64)> {
    let limits = document.get_key(node, "Limits");
    let mut keys = limits
        .as_array()?
        .iter()
        .filter_map(|limit| document.resolve(limit).as_integral());
    let least = keys.next()?;
    Some((least, keys.next().unwrap_or(least)))
}

/// The greatest key a node's `/Limits` states.
fn greatest_stated(document: &Document, node: &Dictionary) -> Option<i64> {
    stated_limits(document, node).map(|(_, greatest)| greatest)
}

/// Whether a dictionary in a `/K` is a structure element: ISO 32000-2 §14.7.2, Table 355's `/K`,
/// "If the value of K is a dictionary containing no Type entry, it shall be assumed to be a
/// structure element dictionary".
fn is_element(dict: &Dictionary) -> bool {
    !matches!(
        dict.get("Type")
            .and_then(Object::as_name)
            .map(Name::as_bytes),
        Some(b"MCR" | b"OBJR")
    )
}

/// Whether a dictionary is an object reference, Table 358's `/Type /OBJR`.
fn is_object_reference(dict: &Dictionary) -> bool {
    matches!(
        dict.get("Type")
            .and_then(Object::as_name)
            .map(Name::as_bytes),
        Some(b"OBJR")
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fmt::Write as _;

    use pdf_syntax::object::ObjectId;
    use pdf_syntax::{Document, Limits};

    use super::{NODE_TWICE, RemovedStructure, TOO_LARGE};

    /// A file of `objects`, numbered from 1, the first its catalog.
    fn file(objects: &[String]) -> Document {
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open_with_limits(out.into_bytes(), Limits::DEFAULT).expect("the fixture opens")
    }

    /// What the removal of object 3, an annotation, answers over `document`.
    fn removing_the_annotation(document: &Document) -> Result<(), &'static str> {
        RemovedStructure::of(document, BTreeSet::from([ObjectId::new(3, 0)])).map(|_| ())
    }

    /// Thirty nodes each naming the next one twice, which a walk with no memory of the nodes it
    /// read would read 2^30 times: the second meeting is refused, §7.9.7's tree naming each once.
    #[test]
    fn a_parent_tree_naming_each_node_twice_is_refused_after_one_reading() {
        let mut objects = vec![
            "<< /Type /Catalog /StructTreeRoot 2 0 R >>".to_owned(),
            "<< /Type /StructTreeRoot /ParentTree 4 0 R >>".to_owned(),
            "<< /Type /Annot /Subtype /Sound /StructParent 1 >>".to_owned(),
        ];
        for node in 4..34 {
            let next = node + 1;
            objects.push(format!("<< /Kids [{next} 0 R {next} 0 R] >>"));
        }
        objects.push("<< /Limits [1 1] /Nums [1 3 0 R] >>".to_owned());
        assert_eq!(removing_the_annotation(&file(&objects)), Err(NODE_TWICE));
    }

    /// Two thousand elements naming one array of four thousand items: eight million items read,
    /// each counted where it is read, so the walk stops at its bound rather than at the end.
    #[test]
    fn an_array_of_kids_many_elements_name_is_counted_each_time_it_is_read() {
        let mut objects = vec![
            "<< /Type /Catalog /StructTreeRoot 2 0 R >>".to_owned(),
            String::new(),
            "<< /Type /Annot /Subtype /Sound /StructParent 1 >>".to_owned(),
            format!("[{}]", "0 ".repeat(4_000)),
        ];
        let mut kids = String::new();
        for element in 5..2_005 {
            objects.push("<< /S /P /P 2 0 R /K 4 0 R >>".to_owned());
            let _ = write!(kids, "{element} 0 R ");
        }
        objects[1] = format!("<< /Type /StructTreeRoot /K [{kids}] >>");
        assert_eq!(removing_the_annotation(&file(&objects)), Err(TOO_LARGE));
    }

    /// §14.7.5.4 gives a page an array under its key and an object an element, so an annotation
    /// stating a page's key takes nothing of the page's with it.
    #[test]
    fn an_annotation_stating_a_pages_key_leaves_the_pages_entry() {
        let document = file(&[
            "<< /Type /Catalog /StructTreeRoot 2 0 R >>".to_owned(),
            "<< /Type /StructTreeRoot /ParentTree 4 0 R >>".to_owned(),
            "<< /Type /Annot /Subtype /Sound /StructParent 0 >>".to_owned(),
            "<< /Nums [0 [5 0 R] 1 5 0 R] >>".to_owned(),
            "<< /S /P /P 2 0 R >>".to_owned(),
        ]);
        let removed = RemovedStructure::of(&document, BTreeSet::from([ObjectId::new(3, 0)]))
            .expect("the tree is read");
        assert!(removed.nodes.is_empty(), "{:?}", removed.nodes);
    }
}
