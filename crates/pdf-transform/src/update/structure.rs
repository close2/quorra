//! The holder's structure tree, as an in-place update changes its pages (ADRs 4601 and 4602).
//!
//! ISO 32000-2 §14.7.1 keeps a document's logical structure "separately from its visible
//! content, with pointers from each to the other". An update that inserts, replaces or deletes
//! pages changes one side, so it changes the other in the same appended section:
//!
//! - **What comes in joins the holder's tree.** The incoming document's elements are carried into
//!   the holder's numbering under the holder's root, or under the holder's one `Document` where its
//!   root holds exactly one, so that part 2's single `Document` stays single (ISO 14289-2 section
//!   8.2.5.2; ISO 32000-2 Table L.2 lists `Document` among a `Document`'s children). Each carried
//!   `/StructParents` and `/StructParent` is moved past the holder's keys by one fixed offset, so
//!   every marked-content identifier keeps its index into an array carried at its own length and
//!   order — the structure carry's argument (`crate::structure`), with one shift instead of a
//!   renumbering because the holder's keys stay where the producer put them.
//! - **What goes out leaves the tree.** A content item drawn on a page taken out — an integer
//!   marked-content identifier or a marked-content reference whose page is that page, an object
//!   reference whose page is that page or whose object is one of its annotations — is removed
//!   from the `/K` that holds it, an element left holding no content goes with it — the empty
//!   elements under it included, an empty table cell among them (ADR 4681) — and the parent
//!   tree loses the entries of that page and its annotations. Which page an item is on is
//!   §14.7.5.2's Table 357 (and Table 358 for an object reference): the item's own `/Pg` where it
//!   states one, which overrides its element's, and the element's otherwise.
//!
//!   An element stating an `/ID` stays without its `/K`, because the `/IDTree` names it — the
//!   archive's rule for the annotations it removes (ADR 4371).
//!
//! # Where the two trees cannot become one, nothing is carried
//!
//! The three namespaces two documents can collide in are `crate::structure`'s, and a merge has
//! an answer for each. An update has fewer: it rewrites none of the holder's elements, so it can
//! rename nothing the holder states, and it carries the incoming elements as they are written.
//! So an `/IDTree` key, a `/ClassMap` class or a `/RoleMap` type that both documents state
//! differently is **not reconciled**: the incoming pages arrive untagged, as they did before
//! this module, the decline is a warning naming the key, and the claim goes with
//! `Unshown::PagesCarriedUntagged`. A holder or an incoming document with no tree, or a tree this
//! module cannot write back (a root the catalog states directly), is declined the same way.
//!
//! # Where carried elements go in the logical order
//!
//! ISO 14289-1 section 7.2 asks that content be tagged in logical reading order, and the order of
//! the structure tree is that order (§14.7.2). Pages are what the person placed, so the carried
//! elements go **before the first child of the attachment point whose content starts on a page at
//! or after the place the pages went**, and after every child before it; a child naming no page
//! is passed over. This is a choice, documented as one: the standard says nothing about where a
//! writer that inserts pages puts their elements, and the page order is the only order the person
//! stated.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::Pages;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, tree};

use super::Carry;

/// How many structure elements and parent-tree entries one update reads: the archive's bound
/// (`pdf_archive_convert`'s `removed_structure`), well above the tree of a tagged book.
const MAX_ELEMENTS: usize = 1 << 20;

/// How deep the walk follows `/K`: the parser's `max_depth`.
const MAX_DEPTH: usize = 256;

/// Table 354's entries that are lists and are concatenated: `crate::structure`'s `LIST_VALUED`.
const LIST_VALUED: [&str; 2] = ["PronunciationLexicon", "AF"];

/// The holder's tree, read and pruned, and what the incoming tree brings to it.
pub(super) struct Graft {
    /// The holder's root, and its dictionary.
    root: (ObjectId, Dictionary),
    /// The root's children after the pruning.
    root_kids: Vec<Object>,
    /// Elements whose `/K` the pruning changed, as they are written, each under the object that
    /// holds it ([`Document::place_of`], ADR 10362).
    changed: BTreeMap<ObjectId, Dictionary>,
    /// Elements the pruning took out, each the object that held it.
    removed: BTreeSet<ObjectId>,
    /// The parent tree's entries that stay, as the leaves state them.
    entries: Vec<(i64, Object)>,
    /// The first key past every key the holder uses.
    shift: i64,
    /// What the incoming tree brings; `None` for a deletion.
    incoming: Option<Incoming>,
    /// The holder's page order, by the object that holds each page, for where the carried elements go.
    order: BTreeMap<ObjectId, usize>,
}

/// The incoming tree, read.
struct Incoming {
    /// Its root, which every carried top-level element's `/P` names.
    root: ObjectId,
    /// Its root's children.
    tops: Vec<Object>,
    /// Its parent tree's entries, as the leaves state them.
    entries: Vec<(i64, Object)>,
    /// One past its largest key.
    next_key: i64,
    /// Its `/IDTree`'s entries.
    ids: Vec<(Vec<u8>, Object)>,
    /// The holder's `/IDTree` entries, read whole when the incoming tree was, so the tree the
    /// update writes is never one cut short.
    holder_ids: Vec<(Vec<u8>, Object)>,
    /// `/RoleMap` and `/ClassMap` entries the holder does not state.
    maps: [(&'static str, Vec<(Name, Object)>); 2],
    /// Its namespaces the holder states by the same name, and those it does not.
    namespaces: (Vec<(ObjectId, ObjectId)>, Vec<Object>),
    /// The list-valued entries it states.
    lists: Vec<(&'static str, Vec<Object>)>,
    /// Its catalog's `/Lang`, where that is not the holder's.
    language: Option<Object>,
}

/// Reads the holder's tree and takes `victim`'s content out of it, and reads what `incoming`
/// brings.
///
/// # Errors
///
/// The sentence naming why the trees cannot become one.
pub(super) fn plan(
    document: &Document,
    incoming: Option<&Document>,
    victim: Option<ObjectId>,
) -> Result<Graft, String> {
    let (root_id, root) = indirect_root(document).ok_or_else(|| {
        "this document states no structure tree root as an indirect object".to_owned()
    })?;
    let place = |id: ObjectId| document.place_of(id).0;
    let victim_annotations = victim.map_or_else(BTreeSet::new, |page| annotations(document, page));
    let mut prune = Prune {
        document,
        victim: victim.map(place),
        victim_annotations: &victim_annotations,
        visited: BTreeSet::new(),
        changed: BTreeMap::new(),
        removed: BTreeSet::new(),
    };
    let root_kids = prune.kids(&root, None, 0)?.kids;
    let (changed, removed) = (prune.changed, prune.removed);

    let mut gone: BTreeSet<i64> = BTreeSet::new();
    if let Some(page) = victim {
        gone.extend(crate::structure::page_key(document, page));
        for annotation in &victim_annotations {
            gone.extend(crate::structure::annotation_key(document, *annotation));
        }
    }
    let (holder_entries, holder_next) = parent_tree(document, &root)?;
    let entries = holder_entries
        .into_iter()
        .filter(|(key, _)| !gone.contains(key))
        .filter_map(|(key, value)| without_removed(document, &removed, value).map(|v| (key, v)))
        .collect();

    let incoming = incoming
        .map(|incoming| read_incoming(document, &root, incoming))
        .transpose()?;
    Ok(Graft {
        root: (root_id, root),
        root_kids,
        changed,
        removed,
        entries,
        shift: holder_next,
        incoming,
        order: Pages::new(document)
            .indices()
            .into_iter()
            .map(|(page, index)| (place(page), index))
            .collect(),
    })
}

impl Graft {
    /// Prepares `carry` to carry the incoming tree: its root stands for the attachment point,
    /// its namespaces for the holder's of the same name, and its keys move past the holder's.
    pub(super) fn prepare(&self, document: &Document, carry: &mut Carry<'_>) {
        let Some(incoming) = &self.incoming else {
            return;
        };
        carry.alias(incoming.root, self.attachment_in(document).0);
        for (theirs, ours) in &incoming.namespaces.0 {
            carry.alias(*theirs, *ours);
        }
        carry.shift = Some(self.shift);
    }

    /// Writes the update's part of the tree into `replacements`, carrying the incoming tree
    /// through `carry`; `position` is the holder's page index, from 0, the carried pages went
    /// before.
    ///
    /// # Errors
    ///
    /// The carry's own.
    pub(super) fn write(
        self,
        document: &Document,
        carry: &mut Carry<'_>,
        position: usize,
        replacements: &mut BTreeMap<ObjectId, Object>,
    ) -> Result<(), crate::Refusal> {
        let (attach_id, mut kids) = self.attachment_in(document);
        let mut root = self.root.1.clone();
        let mut entries = self.entries.clone();
        let mut next_key = self.shift;
        if let Some(incoming) = &self.incoming {
            let mut carried = Vec::new();
            for top in &incoming.tops {
                let value = carry.value(top)?;
                if let (Some(language), Object::Reference(id)) = (&incoming.language, &value)
                    && let Some(Object::Dictionary(element)) = carry.out.get_mut(id)
                    && element.get("Lang").is_none()
                {
                    element.insert(Name::new(&b"Lang"[..]), language.clone());
                }
                carried.push(value);
            }
            let at = self.insertion_index(document, &kids, position);
            kids.splice(at..at, carried);
            for (key, value) in &incoming.entries {
                entries.push((key.saturating_add(self.shift), carry.value(value)?));
            }
            next_key = self.shift.saturating_add(incoming.next_key);
            if !incoming.ids.is_empty() {
                let mut ids = incoming.holder_ids.clone();
                for (key, value) in &incoming.ids {
                    ids.push((key.clone(), carry.value(value)?));
                }
                ids.sort_by(|a, b| a.0.cmp(&b.0));
                let id = carry.allocate();
                let names: Vec<Object> = ids
                    .into_iter()
                    .flat_map(|(key, value)| [Object::String(key.into()), value])
                    .collect();
                replacements.insert(id, Object::Dictionary(one_entry("Names", names)));
                root.insert(Name::new(&b"IDTree"[..]), Object::Reference(id));
            }
            for (key, added) in &incoming.maps {
                if added.is_empty() {
                    continue;
                }
                let mut map = document
                    .get_key(&root, key)
                    .as_dict()
                    .cloned()
                    .unwrap_or_default();
                for (name, value) in added {
                    map.insert(name.clone(), carry.value(value)?);
                }
                root.insert(Name::new(key.as_bytes()), Object::Dictionary(map));
            }
            let mut lists = incoming.lists.clone();
            lists.push(("Namespaces", incoming.namespaces.1.clone()));
            for (key, added) in lists {
                if added.is_empty() {
                    continue;
                }
                let mut list = kid_list(Some(&document.get_key(&root, key)));
                for value in &added {
                    list.push(carry.value(value)?);
                }
                root.insert(Name::new(key.as_bytes()), Object::Array(list.into()));
            }
        }
        entries.sort_by_key(|(key, _)| *key);
        let tree = carry.allocate();
        let nums: Vec<Object> = entries
            .into_iter()
            .flat_map(|(key, value)| [Object::Integer(key), value])
            .collect();
        replacements.insert(tree, Object::Dictionary(one_entry("Nums", nums)));
        root.insert(Name::new(&b"ParentTree"[..]), Object::Reference(tree));
        root.insert(
            Name::new(&b"ParentTreeNextKey"[..]),
            Object::Integer(next_key),
        );

        let mut changed = self.changed;
        if attach_id == self.root.0 {
            root.insert(Name::new(&b"K"[..]), Object::Array(kids.into()));
        } else {
            root.insert(
                Name::new(&b"K"[..]),
                Object::Array(self.root_kids.clone().into()),
            );
            let mut element = changed
                .remove(&attach_id)
                .or_else(|| document.value_of(attach_id).as_dict().cloned())
                .unwrap_or_default();
            element.insert(Name::new(&b"K"[..]), Object::Array(kids.into()));
            replacements.insert(attach_id, Object::Dictionary(element));
        }
        for (id, element) in changed {
            replacements.insert(id, Object::Dictionary(element));
        }
        replacements.insert(self.root.0, Object::Dictionary(root));
        Ok(())
    }

    /// The element the carried elements go under — the holder's one top-level element where it
    /// is a `Document`, else the root — and its children as the update writes them.
    fn attachment_in(&self, document: &Document) -> (ObjectId, Vec<Object>) {
        if self.incoming.is_some() {
            return attachment_of(document, &self.root, &self.root_kids, &self.changed);
        }
        (self.root.0, self.root_kids.clone())
    }

    /// Where among `kids` the carried elements go: before the first whose content starts on a
    /// holder page at or after `position`.
    fn insertion_index(&self, document: &Document, kids: &[Object], position: usize) -> usize {
        let mut budget = MAX_ELEMENTS;
        kids.iter()
            .position(|kid| {
                self.first_page(document, kid, 0, &mut budget)
                    .is_some_and(|page| page >= position)
            })
            .unwrap_or(kids.len())
    }

    /// The earliest holder page index `item`'s content is drawn on.
    fn first_page(
        &self,
        document: &Document,
        item: &Object,
        depth: usize,
        budget: &mut usize,
    ) -> Option<usize> {
        if depth >= MAX_DEPTH || *budget == 0 {
            return None;
        }
        *budget = budget.saturating_sub(1);
        let dict = match item {
            Object::Reference(id) => {
                let (id, element) = document.place_of(*id);
                if self.removed.contains(&id) {
                    return None;
                }
                self.changed
                    .get(&id)
                    .cloned()
                    .or_else(|| element.as_dict().cloned())?
            }
            Object::Dictionary(dict) => dict.clone(),
            _ => return None,
        };
        let own = dict
            .get("Pg")
            .and_then(Object::as_reference)
            .and_then(|page| self.order.get(&document.place_of(page).0).copied());
        let below = kids_of(document, &dict)
            .iter()
            .filter_map(|kid| self.first_page(document, kid, depth.saturating_add(1), budget))
            .min();
        match (own, below) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

/// The holder's one top-level element where it is a `Document`, else the root.
fn attachment_of(
    document: &Document,
    root: &(ObjectId, Dictionary),
    root_kids: &[Object],
    changed: &BTreeMap<ObjectId, Dictionary>,
) -> (ObjectId, Vec<Object>) {
    if let [Object::Reference(only)] = root_kids {
        let (only, element) = document.place_of(*only);
        let dict = changed
            .get(&only)
            .cloned()
            .or_else(|| element.as_dict().cloned());
        if let Some(dict) = dict
            && dict.get("S").and_then(Object::as_name).map(Name::as_bytes) == Some(b"Document")
        {
            return (only, kids_of(document, &dict));
        }
    }
    (root.0, root_kids.to_vec())
}

/// The catalog's `/StructTreeRoot`, where it is an indirect object.
fn indirect_root(document: &Document) -> Option<(ObjectId, Dictionary)> {
    // not a repair: an unreadable catalog has no tree to carry into.
    let catalog = document.catalog().ok()?;
    let (id, root) = document.place_of(catalog.get("StructTreeRoot")?.as_reference()?);
    Some((id, root.as_dict()?.clone()))
}

/// The annotations `page` lists, each the object that holds it.
fn annotations(document: &Document, page: ObjectId) -> BTreeSet<ObjectId> {
    let page = document.value_of(page);
    page.as_dict().map_or_else(BTreeSet::new, |page| {
        kid_list(Some(&document.get_key(page, "Annots")))
            .iter()
            .filter_map(Object::as_reference)
            .map(|annotation| document.place_of(annotation).0)
            .collect()
    })
}

/// The items of an element's `/K`, or the structure tree root's, each as it is stated.
///
/// §7.3.10 lets the array Table 355 allows be an object of its own, so a reference is an item only
/// where what it leads to is no array.
fn kids_of(document: &Document, holder: &Dictionary) -> Vec<Object> {
    let Some(stated) = holder.get("K") else {
        return Vec::new();
    };
    match document.resolve(stated) {
        Object::Array(items) => items.to_vec(),
        Object::Null => Vec::new(),
        _ => vec![stated.clone()],
    }
}

/// A resolved value that is an array or one item, as a list.
fn kid_list(value: Option<&Object>) -> Vec<Object> {
    match value {
        None | Some(Object::Null) => Vec::new(),
        Some(Object::Array(items)) => items.to_vec(),
        Some(one) => vec![one.clone()],
    }
}

/// A dictionary of one entry.
fn one_entry(key: &str, values: Vec<Object>) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert(Name::new(key.as_bytes()), Object::Array(values.into()));
    dict
}

/// The parent tree's entries as the leaves state them, and one past its largest key or its
/// `/ParentTreeNextKey`, whichever is greater.
fn parent_tree(
    document: &Document,
    root: &Dictionary,
) -> Result<(Vec<(i64, Object)>, i64), String> {
    let Some(tree) = document.get_key(root, "ParentTree").as_dict().cloned() else {
        return Ok((Vec::new(), next_key_of(document, root, &[])));
    };
    let resolve = |value: &Object| document.resolve(value);
    // One past this update's own bound, so a tree that holds more is a cut rather than a tree
    // read as holding only what the walk reached (ADR 5689, review 2497's D05).
    let collected = tree::number_pairs_within(&tree, &resolve, MAX_ELEMENTS.saturating_add(1));
    if let Some(cut) = collected.cut {
        document.record_cut(cut);
        return Err("the parent tree holds more entries than this update reads".to_owned());
    }
    let keys: Vec<i64> = collected.pairs.into_iter().map(|(key, _)| key).collect();
    let entries: Vec<(i64, Object)> = keys
        .into_iter()
        .filter_map(|key| {
            tree::lookup_unresolved(&tree, &tree::TreeKey::Number(key), &resolve)
                .map(|value| (key, value))
        })
        .collect();
    let next = next_key_of(document, root, &entries);
    Ok((entries, next))
}

/// One past the largest key `entries` holds, or the root's `/ParentTreeNextKey`, whichever is
/// greater: Table 354 makes the latter "\[a]n integer greater than any key in the parent tree".
fn next_key_of(document: &Document, root: &Dictionary, entries: &[(i64, Object)]) -> i64 {
    let stated = document.integer_key(root, "ParentTreeNextKey").unwrap_or(0);
    entries
        .iter()
        .map(|(key, _)| key.saturating_add(1))
        .fold(stated.max(0), i64::max)
}

/// The holder's `/IDTree` entries, as the leaves state them, or a refusal naming a tree past the
/// walk's bound: a rewritten `/IDTree` holding only the entries before the cut would drop the
/// rest's identifiers from the output (ADR 5689, review 2497's D05).
fn id_tree(document: &Document, root: &Dictionary) -> Result<Vec<(Vec<u8>, Object)>, String> {
    let Some(ids) = document.get_key(root, "IDTree").as_dict().cloned() else {
        return Ok(Vec::new());
    };
    let collected =
        tree::name_entries_within(&ids, &|value| document.resolve(value), tree::MAX_TREE_PAIRS);
    if let Some(cut) = collected.cut {
        document.record_cut(cut);
        return Err(
            "the element identifier tree holds more entries than this update reads".to_owned(),
        );
    }
    Ok(collected.pairs)
}

/// A parent-tree entry with every element the pruning took out written as §7.3.10's null; an
/// entry naming one element that went goes whole.
fn without_removed(
    document: &Document,
    removed: &BTreeSet<ObjectId>,
    value: Object,
) -> Option<Object> {
    match &value {
        Object::Reference(id) => match document.place_of(*id) {
            (place, _) if removed.contains(&place) => None,
            (_, Object::Array(items)) => {
                Some(Object::Array(nulled(document, &items, removed).into()))
            }
            _ => Some(value),
        },
        Object::Array(items) => Some(Object::Array(nulled(document, items, removed).into())),
        _ => Some(value),
    }
}

/// `items`, each element the pruning took out written as §7.3.10's null, so that every
/// marked-content identifier keeps its index.
fn nulled(document: &Document, items: &[Object], removed: &BTreeSet<ObjectId>) -> Vec<Object> {
    items
        .iter()
        .map(|item| match item {
            Object::Reference(id) if removed.contains(&document.place_of(*id).0) => Object::Null,
            other => other.clone(),
        })
        .collect()
}

/// Reads what the incoming tree brings, declining what cannot join the holder's.
fn read_incoming(
    document: &Document,
    holder_root: &Dictionary,
    incoming: &Document,
) -> Result<Incoming, String> {
    let (root_id, root) = indirect_root(incoming).ok_or_else(|| {
        "the document carried in states no structure tree root as an indirect object".to_owned()
    })?;
    let (entries, next_key) = parent_tree(incoming, &root)?;

    let holder_ids = id_tree(document, holder_root)?;
    let holder_keys: BTreeSet<&[u8]> = holder_ids.iter().map(|(key, _)| key.as_slice()).collect();
    let ids = id_tree(incoming, &root)?;
    if let Some((key, _)) = ids
        .iter()
        .find(|(key, _)| holder_keys.contains(key.as_slice()))
    {
        return Err(format!(
            "both documents' /IDTree name the element identifier {}, which Table 355 makes \
             unique in one hierarchy",
            String::from_utf8_lossy(key)
        ));
    }

    let mut maps = [("RoleMap", Vec::new()), ("ClassMap", Vec::new())];
    for (key, added) in &mut maps {
        let ours = document.get_key(holder_root, key);
        let theirs = incoming.get_key(&root, key);
        let Some(theirs) = theirs.as_dict() else {
            continue;
        };
        for (name, value) in theirs.iter() {
            let stated = ours.as_dict().and_then(|ours| {
                ours.iter()
                    .find(|(stated, _)| *stated == name)
                    .map(|(_, value)| value.clone())
            });
            match stated {
                None => added.push((name.clone(), value.clone())),
                Some(ours) if document.resolve(&ours) == incoming.resolve(value) => {}
                Some(_) => {
                    return Err(format!(
                        "both documents' /{key} state /{} differently, and an update rewrites \
                         none of the holder's elements to tell them apart",
                        String::from_utf8_lossy(name.as_bytes())
                    ));
                }
            }
        }
    }

    let holder_namespaces: Vec<(ObjectId, Object)> =
        kid_list(Some(&document.get_key(holder_root, "Namespaces")))
            .iter()
            .filter_map(Object::as_reference)
            .map(|id| (id, namespace_name(document, id)))
            .collect();
    let mut aliases = Vec::new();
    let mut fresh = Vec::new();
    for item in kid_list(Some(&incoming.get_key(&root, "Namespaces"))) {
        let same = item.as_reference().and_then(|id| {
            let name = namespace_name(incoming, id);
            holder_namespaces
                .iter()
                .find(|(_, ours)| *ours == name && name != Object::Null)
                .map(|(ours, _)| (id, *ours))
        });
        match same {
            Some(alias) => aliases.push(alias),
            None => fresh.push(item),
        }
    }

    let lists = LIST_VALUED
        .iter()
        .map(|key| (*key, kid_list(Some(&incoming.get_key(&root, key)))))
        .collect();
    let language = |document: &Document| {
        document
            .catalog()
            .ok()
            .map(|catalog| document.get_key(&catalog, "Lang"))
            .filter(|language| matches!(language, Object::String(_)))
    };
    let theirs = language(incoming);
    let language = theirs.filter(|theirs| Some(theirs) != language(document).as_ref());

    Ok(Incoming {
        root: root_id,
        tops: kids_of(incoming, &root),
        entries,
        next_key,
        ids,
        holder_ids,
        maps,
        namespaces: (aliases, fresh),
        lists,
        language,
    })
}

/// A namespace dictionary's `/NS`, where it states no `/RoleMapNS` of its own; otherwise null,
/// which no other namespace is read as equal to.
fn namespace_name(document: &Document, id: ObjectId) -> Object {
    let namespace = document.value_of(id);
    match namespace.as_dict() {
        Some(namespace) if namespace.get("RoleMapNS").is_none() => {
            document.get_key(namespace, "NS")
        }
        _ => Object::Null,
    }
}

/// A `/K` after the walk: the kids kept, whether any went, and whether those kept hold content —
/// a marked-content identifier, a marked-content or object reference, or an element holding one.
struct Kept {
    kids: Vec<Object>,
    any_taken: bool,
    content: bool,
}

/// The walk that takes a page's content out of the holder's tree.
struct Prune<'a> {
    document: &'a Document,
    victim: Option<ObjectId>,
    victim_annotations: &'a BTreeSet<ObjectId>,
    visited: BTreeSet<ObjectId>,
    changed: BTreeMap<ObjectId, Dictionary>,
    removed: BTreeSet<ObjectId>,
}

impl Prune<'_> {
    /// `holder`'s `/K` with every item drawn on the victim taken out, whether any was, and whether what is
    /// kept holds content; `page` is the holding element's `/Pg`.
    fn kids(
        &mut self,
        holder: &Dictionary,
        page: Option<ObjectId>,
        depth: usize,
    ) -> Result<Kept, String> {
        if depth >= MAX_DEPTH || self.visited.len() >= MAX_ELEMENTS {
            return Err(
                "the structure tree holds more elements than this update reads, or nests deeper \
                 than it follows"
                    .to_owned(),
            );
        }
        let mut kept = Kept {
            kids: Vec::new(),
            any_taken: false,
            content: false,
        };
        for kid in kids_of(self.document, holder) {
            match self.keeps(&kid, page, depth)? {
                Some(content) => {
                    kept.kids.push(kid);
                    kept.content |= content;
                }
                None => kept.any_taken = true,
            }
        }
        Ok(kept)
    }

    /// Whether `kid` stays: `None` where it goes, else whether it holds content.
    ///
    /// An element the walk changed that is left holding no content goes, empty elements under it
    /// included (ADR 4681): what it described was drawn on the page that went, and an empty
    /// element's meaning is its place among what went — the empty cell of a table whose every
    /// filled cell was on that page spans rows no longer there. One stating an `/ID` stays without
    /// its `/K`, as below. An element the walk did not change keeps its emptiness, which is its
    /// producer's.
    fn keeps(
        &mut self,
        kid: &Object,
        page: Option<ObjectId>,
        depth: usize,
    ) -> Result<Option<bool>, String> {
        let victim = self.victim;
        let on_victim = |page: Option<ObjectId>| page.is_some() && page == victim;
        // A marked-content identifier, and one written as a real, which the reader reads as the
        // integer it spells (ADR 9716).
        if crate::structure::resolved_kid(self.document, kid)
            .as_integer()
            .is_some()
        {
            return Ok((!on_victim(page)).then_some(true));
        }
        match kid {
            Object::Reference(id) => {
                let (id, resolved) = self.document.place_of(*id);
                let Some(dict) = resolved.as_dict() else {
                    return Ok(Some(true));
                };
                if is_content_item(dict) {
                    return Ok((!self.item_on_victim(dict, page)).then_some(true));
                }
                // an element met twice is shared or in a cycle; it is counted as holding content,
                // so that nothing goes on a reading this walk did not finish.
                if !self.visited.insert(id) {
                    return Ok(Some(true));
                }
                let own = self.page_of(dict);
                let kept = self.kids(dict, own, depth.saturating_add(1))?;
                if !kept.any_taken {
                    return Ok(Some(kept.content));
                }
                let mut element = dict.clone();
                if kept.content {
                    element.insert(Name::new(&b"K"[..]), Object::Array(kept.kids.into()));
                } else {
                    element.remove("K");
                    if dict.get("ID").is_none() {
                        self.removed.insert(id);
                        return Ok(None);
                    }
                }
                if on_victim(own) {
                    element.remove("Pg");
                }
                self.changed.insert(id, element);
                Ok(Some(kept.content))
            }
            Object::Dictionary(dict) if is_content_item(dict) => {
                Ok((!self.item_on_victim(dict, page)).then_some(true))
            }
            _ => Ok(Some(true)),
        }
    }

    /// Whether a marked-content or object reference is drawn on the victim.
    fn item_on_victim(&self, item: &Dictionary, page: Option<ObjectId>) -> bool {
        let Some(victim) = self.victim else {
            return false;
        };
        let page = self.page_of(item).or(page);
        page == Some(victim)
            || item
                .get("Obj")
                .and_then(Object::as_reference)
                .is_some_and(|object| {
                    self.victim_annotations
                        .contains(&self.document.place_of(object).0)
                })
    }

    /// The object that holds the page an element's or a content item's `/Pg` leads to.
    fn page_of(&self, dict: &Dictionary) -> Option<ObjectId> {
        let named = dict.get("Pg").and_then(Object::as_reference)?;
        Some(self.document.place_of(named).0)
    }
}

/// Whether a dictionary in a `/K` is Table 357's marked-content reference or Table 358's object
/// reference.
fn is_content_item(dict: &Dictionary) -> bool {
    matches!(
        dict.get("Type")
            .and_then(Object::as_name)
            .map(Name::as_bytes),
        Some(b"MCR" | b"OBJR")
    )
}

#[cfg(test)]
mod tests {
    use pdf_syntax::{Document, Limits};

    /// A file of `objects`, numbered from 1, the first its catalog.
    fn opened(objects: &[String]) -> Document {
        let mut bytes = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, object) in objects.iter().enumerate() {
            offsets.push(bytes.len());
            bytes.extend_from_slice(
                format!("{} 0 obj\n{object}\nendobj\n", index.saturating_add(1)).as_bytes(),
            );
        }
        let xref = bytes.len();
        let size = objects.len().saturating_add(1);
        bytes.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
        for offset in offsets {
            bytes.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        bytes.extend_from_slice(
            format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n")
                .as_bytes(),
        );
        Document::open_with_limits(bytes, Limits::DEFAULT).expect("the fixture opens")
    }

    /// A one-page tagged document whose structure tree root states `ids` as its `/IDTree`.
    fn tagged(ids: &str) -> Document {
        opened(&[
            "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>".to_owned(),
            format!("<< /Type /StructTreeRoot /K [5 0 R] {ids} >>"),
            "<< /Type /StructElem /S /P /P 4 0 R >>".to_owned(),
            format!("({})", "k".repeat(1 << 16)),
        ])
    }

    /// An incoming `/IDTree` whose keys pass the name-tree walk's bound — 1 025 keys naming one
    /// 64 KiB string — is refused by name rather than written back holding only the identifiers
    /// before the cut, and the cut is on the incoming document's channel (ADR 5689, review
    /// 2497's D05).
    #[test]
    fn an_identifier_tree_past_the_walks_bound_is_not_carried_cut_short() {
        let names: String = (0..=1024).map(|_| "6 0 R 5 0 R ").collect();
        let incoming = tagged(&format!("/IDTree << /Names [{names}] >>"));
        let holder = tagged("");
        let refused = super::plan(&holder, Some(&incoming), None).err();
        assert_eq!(
            refused.as_deref(),
            Some("the element identifier tree holds more entries than this update reads")
        );
        let cuts: Vec<&str> = incoming.cuts().iter().map(|cut| cut.bound.name).collect();
        assert_eq!(cuts, ["syntax/tree-key-bytes"]);
    }
}
