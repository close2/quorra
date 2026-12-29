//! ISO 32000-2 §7.7.3.2's page tree nodes, as the three verbs that write a whole file read them:
//! a node no reader can walk refused by name before anything is written (ADR 2444), and a
//! `/Count` that is no integer, or an integer other than the leaves beneath its node, restated
//! from the leaves this reader walks (ADR 2456, ADR 2819).
//!
//! # The reading
//!
//! Table 30 states two entries of every page tree node as required, and states their types:
//!
//! > ( Required ) An array of indirect references to the immediate children of this node.
//!
//! for `/Kids`, and for `/Count`:
//!
//! > ( Required ) The number of leaf nodes (page objects) that are descendants of this node within
//! > the page tree.
//!
//! This reader draws a document whose nodes break either: `pdf_model::Pages` counts the leaves
//! under `/Kids` where a `/Count` is missing or no number, and a node that declares `/Type /Pages`
//! with no `/Kids` array reaches no page.
//!
//! # Two entries, two answers
//!
//! **A node with no `/Kids` array is refused on every route**: the tree states no child, so the
//! pages this reader draws from it — none, or the ones a scan of the file finds — are not the
//! producer's tree, and nothing written from it would be.
//!
//! **A `/Count` that is no integer, or an integer other than the leaves beneath its node, has a
//! value the standard states**: the same cell defines it as the number of descendant leaves, and
//! its NOTE puts the consistency on the writer — "\[a\] PDF writer shall ensure that the value of
//! the Count key is consistent with the number of entries in the Kids array and its descendants
//! which definitively determines the number of descendant pages". The conversion is a writer, so
//! it restates both: ISO 19005's section 5.1 is failed there and says so in two rows,
//! `file-structure/page-tree-node-count-is-an-integer` and
//! `file-structure/page-tree-node-count-counts-its-leaves`, and ADR 0947's second rule, nothing
//! changed that no failed requirement asked for, is kept by them. The count written is
//! [`restated`]'s, the leaves beneath the node, which the NOTE makes definitive: where an integer
//! `/Count` under-counts them, `pdf_model::Pages` trusts the integer and draws fewer pages than the
//! tree holds, and the archive holds every leaf the tree names (ADR 2819). An over-count is the
//! loss `page-not-held`, decided from the source's count before anything is written (ADR 2596).
//! `optimize` and `redact` carry the producer's nodes as they stand and refuse all three shapes
//! ([`refuse_a_page_tree_no_reader_can_walk`]): the restatement is an object rewrite, and theirs is
//! a closure copy with no object rewritten.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::page_tree_edit::{MAX_PAGE_DEPTH, supplies};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use crate::Refusal;

/// How deep a walk goes before it stops, `pdf_model`'s `MAX_TREE_DEPTH` and `crate::update`'s
/// bound for the same tree.
pub const MAX_DEPTH: usize = 64;

/// How many nodes a walk visits before it stops, `pdf_model`'s own bound over the same tree.
pub const MAX_NODES_VISITED: usize = 1 << 20;

/// Why a page tree's `/Count` or `/Kids` is not restated, in the two kinds of *no* the
/// conversion reports them as: `pdf_archive_convert::Because` takes each by the variant of the
/// same name, and the verbs that carry every node as they stand read either as a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotRestated {
    /// No restatement is built for this shape: a failing node written inside its parent, past
    /// the walk's bounds, or with a child of neither kind beside it.
    NotBuiltYet(&'static str),
    /// A node reached by more than one route with a different number of leaves beneath each:
    /// no one integer is the producer's, and choosing one is not a writer's to do.
    TheFence(&'static str),
}

/// Which of Table 30's two entries a refusal is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// Both: a verb that carries every node as it stands.
    KidsAndCount,
    /// `/Kids` alone: the conversion, which restates a `/Count` its validator finds failing.
    KidsOnly,
}

/// Refuses a document whose page tree has a node §7.7.3.2's Table 30 makes unwalkable or
/// uncountable — `optimize`'s and `redact`'s check, which carry every node as it stands.
///
/// Every node the catalog's `/Pages` reaches through `/Kids` is read, bounded by depth and by a
/// node budget because `/Kids` holds references a file can make into a cycle. A dictionary is a
/// node where it states `/Kids` or declares `/Type /Pages`, `pdf_model`'s own reading; any other
/// kid is a leaf and is not this check's.
///
/// # Errors
///
/// [`Refusal::Reconstructed`] naming the node and the entry Table 30 makes required.
pub fn refuse_a_page_tree_no_reader_can_walk(
    document: &Document,
    root: ObjectId,
) -> Result<(), Refusal> {
    refuse(document, root, Held::KidsAndCount)
}

/// The same check held to `/Kids` alone — the conversion's, whose `/Count` is restated where
/// ISO 19005's section 5.1 row finds it failing.
///
/// # Errors
///
/// [`Refusal::Reconstructed`] naming the node whose `/Kids` is missing or not an array.
pub fn refuse_a_page_tree_node_with_no_children(
    document: &Document,
    root: ObjectId,
) -> Result<(), Refusal> {
    refuse(document, root, Held::KidsOnly)
}

/// Declines a source whose page tree reaches none of the pages this reader draws, which it found
/// instead by their own declarations — the conversion's third check (ADR 2803), and `optimize`'s
/// and `redact`'s, whose closure copy starts at the same catalog (ADR 10327).
///
/// §7.7.3.1 makes the page tree the structure that "defines the ordering of pages in the
/// document", built of page tree nodes and page objects; a tree whose `/Kids` lead back to their
/// own node, or to nothing, reaches no page object, so `pdf_model::Pages` draws what a scan of the
/// file finds. The closure copied from the catalog reaches no page object either,
/// and the output would hold none of them. Declined here, the source is either refused by name or,
/// where the caller grants `recovered-structure`, written with a new root whose children are the
/// pages drawn (ADR 2502), which `pdf_archive_convert`'s `recovered` already checks the rebuilt file against.
///
/// # Errors
///
/// [`Refusal::Reconstructed`] naming how many pages the scan found.
pub fn refuse_a_page_tree_reaching_none_of_the_pages_drawn(
    document: &Document,
) -> Result<(), Refusal> {
    match Pages::new(document).found_by_scanning() {
        Some(found) => Err(Refusal::Reconstructed(format!(
            "§7.7.3.1 makes the page tree what \"defines the ordering of pages in the document\", \
             and this one reaches none of the {found} page object(s) this reader found by their \
             own /Type; carried as it stands, the file written would hold none of them"
        ))),
        None => Ok(()),
    }
}

/// Both refusals' walk, from the catalog's `/Pages`.
fn refuse(document: &Document, root: ObjectId, held: Held) -> Result<(), Refusal> {
    let Some(pages) = document
        .value_of(root)
        .as_dict()
        .and_then(|catalog| catalog.get("Pages").and_then(Object::as_reference))
    else {
        // `optimize::refuse_a_document_only_recovery_reads` has already refused a catalog whose
        // `/Pages` is no node, and a direct one carries no object for this walk to name.
        return Ok(());
    };
    walk(document, pages, 0, &mut Walked::default(), held)?;
    if held == Held::KidsAndCount {
        refuse_a_count_other_than_its_leaves(document)?;
    }
    Ok(())
}

/// The verbs that carry every node as it stands refuse an integer `/Count` that disagrees with the
/// leaves beneath its node: Table 30's NOTE makes that consistency the writer's to ensure, and a
/// closure copy rewrites no object to ensure it with (ADR 2819).
fn refuse_a_count_other_than_its_leaves(document: &Document) -> Result<(), Refusal> {
    let why = match restated(document) {
        Ok(counts) => {
            let Some((id, leaves)) = counts.at.first_key_value() else {
                return Ok(());
            };
            format!(
                "§7.7.3.2's Table 30 makes a page tree node's /Count \"( Required ) The number of \
                 leaf nodes (page objects) that are descendants of this node within the page \
                 tree.\", and object {}'s states {} where the /Kids beneath it reach {leaves}; \
                 this verb carries the producer's page tree as it stands, and the table's NOTE \
                 makes that consistency the writer's to ensure",
                id.number,
                document
                    .get(*id)
                    .as_dict()
                    .and_then(|node| document.integer_key(node, "Count"))
                    .map_or_else(|| "no integer".to_owned(), |stated| stated.to_string()),
            )
        }
        // Every node agrees, or the walk's bounds stopped it: the same answer the walk above
        // gives a tree past them.
        Err(NotRestated::NotBuiltYet(why)) if why == NOT_REACHED => return Ok(()),
        Err(NotRestated::NotBuiltYet(why) | NotRestated::TheFence(why)) => {
            format!("§7.7.3.2's Table 30 /Count: {why}")
        }
    };
    Err(Refusal::Reconstructed(why))
}

/// What [`walk`] has seen: the nodes it has entered, and how many `/Kids` entries it has
/// examined against [`MAX_NODES_VISITED`].
///
/// **Each node once, and every entry counted.** Both refusals are a property of one node, so a
/// node `/Kids` names twice has nothing new to say the second time; walked again, a root of `k`
/// references to one node of `m` entries costs `k × m`, which a file of `k + m` references
/// chooses. Counting every entry rather than every dictionary is what bounds a `/Kids` of
/// references to no object, which enters no node (`doc/adr/5646`).
#[derive(Debug, Default)]
struct Walked {
    /// The nodes entered.
    nodes: BTreeSet<ObjectId>,
    /// The `/Kids` entries examined, the root counting as one.
    examined: usize,
}

/// One node and the nodes below it.
fn walk(
    document: &Document,
    node: ObjectId,
    depth: usize,
    walked: &mut Walked,
    held: Held,
) -> Result<(), Refusal> {
    walked.examined = walked.examined.saturating_add(1);
    if depth > MAX_DEPTH || walked.examined > MAX_NODES_VISITED || !walked.nodes.insert(node) {
        return Ok(());
    }
    let (node, value) = document.place_of(node);
    let Some(dict) = value.as_dict() else {
        return Ok(());
    };
    let declares_a_node = document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Pages");
    let kids = dict.get("Kids").map(|kids| document.resolve(kids));
    if kids.is_none() && !declares_a_node {
        return Ok(());
    }
    let Some(kids) = kids.as_ref().and_then(Object::as_array) else {
        return Err(Refusal::Reconstructed(format!(
            "§7.7.3.2's Table 30 makes a page tree node's /Kids \"( Required ) An array of \
             indirect references to the immediate children of this node.\", and object {}'s is \
             {}; this reader reaches no page of the producer's through it, and rewriting it would \
             state a page tree no reader can walk",
            node.number,
            if kids.is_some() {
                "not an array"
            } else {
                "missing"
            }
        )));
    };
    if held == Held::KidsAndCount && document.integer_key(dict, "Count").is_none() {
        return Err(Refusal::Reconstructed(format!(
            "§7.7.3.2's Table 30 makes a page tree node's /Count \"( Required ) The number of leaf \
             nodes (page objects) that are descendants of this node within the page tree.\", and \
             object {}'s is {}; this reader counts the leaves under its /Kids instead, and this \
             verb carries the producer's page tree as it stands, so the output would state a \
             node no reader can count",
            node.number,
            if dict.get("Count").is_some() {
                "not an integer"
            } else {
                "missing"
            }
        )));
    }
    if held == Held::KidsOnly {
        refuse_what_no_conforming_reader_opens(document, node, kids)?;
    }
    for kid in kids.iter().filter_map(Object::as_reference) {
        if walked.examined > MAX_NODES_VISITED {
            break;
        }
        walk(document, kid, depth.saturating_add(1), walked, held)?;
    }
    Ok(())
}

/// The conversion's further refusal over one node, Table 30's: a child the file places and does
/// not hold.
///
/// Table 30 makes `/Kids` an array of indirect references to the node's children. An entry naming
/// an object the cross-reference information places, which this reader reads as no dictionary, is
/// a page the producer wrote and the file does not hold; carried into an archive it would state a
/// tree a conforming reader cannot open (ADR 2558), so the source is declined here, and the
/// structure this reader recovered is written where the caller grants that loss, `page-not-held`
/// beside it (ADR 2596).
///
/// A root that states `/Parent` and an entry naming no object at all are not declined: both are
/// restated in the producer's own tree ([`restated_nodes`], ADR 3905). The one exception is an
/// entry naming no object beside a sibling that is neither a page nor a node: the restated array
/// would still list a child Table 30 does not allow, so the source is declined as before.
fn refuse_what_no_conforming_reader_opens(
    document: &Document,
    node: ObjectId,
    kids: &[Object],
) -> Result<(), Refusal> {
    // Each object read once however often the array names it: a read is a copy of the kid, its
    // own `/Kids` with it, and an array of `k` references to one node of `m` entries would
    // otherwise copy `k × m` (`doc/adr/5646`).
    let mut named = BTreeSet::new();
    let distinct: Vec<(usize, &Object)> = kids
        .iter()
        .enumerate()
        .filter(|(_, kid)| kid.as_reference().is_none_or(|id| named.insert(id)))
        .collect();
    let restatable = restatable(document, distinct.iter().map(|(_, kid)| *kid));
    if let Some(at) = distinct.iter().find_map(|(at, kid)| {
        let refused = match child(document, kid) {
            Child::NotHeld => true,
            Child::NamingNothing => !restatable,
            Child::Dictionary => false,
        };
        refused.then_some(*at)
    }) {
        return Err(Refusal::Reconstructed(format!(
            "§7.7.3.2's Table 30 makes /Kids an array of the node's children, and entry {at} of \
             object {}'s names no dictionary; carried as it stands, the page tree would list a \
             child no conforming reader can open",
            node.number
        )));
    }
    Ok(())
}

/// What one `/Kids` entry names, as far as Table 30's `/Kids` row and §7.3.10 tell the kinds
/// apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Child {
    /// A dictionary, written by reference or directly: a child a reader can open.
    Dictionary,
    /// A reference to an object the cross-reference information places, read as no dictionary.
    NotHeld,
    /// No object: a direct value that is no dictionary, or a reference to an object number the
    /// cross-reference information gives no place for, which §7.3.10 makes the null object.
    NamingNothing,
}

/// Whether every dictionary among `kids` is one of the two children Table 30's `/Kids` row
/// allows, "page objects or other page tree nodes": a page declares `/Type /Page`, and a node
/// states `/Kids` or declares `/Type /Pages`, `pdf_model`'s reading.
///
/// Only where they all are does removing the entries naming no object leave an array of children
/// the row allows; otherwise the restatement would carry a child of neither kind into the archive,
/// and the source is declined for the structure this reader recovered (ADR 3905).
fn restatable<'a>(document: &Document, mut kids: impl Iterator<Item = &'a Object>) -> bool {
    kids.all(|kid| {
        let value = document.resolve(kid);
        let Some(dict) = value.as_dict() else {
            return true;
        };
        let declared = document.get_key(dict, "Type");
        let declared = declared.as_name().map(Name::as_bytes);
        matches!(declared, Some(b"Page" | b"Pages")) || dict.get("Kids").is_some()
    })
}

/// The kind of child one `/Kids` entry is.
fn child(document: &Document, kid: &Object) -> Child {
    match kid {
        Object::Reference(id) if document.value_of(*id).as_dict().is_some() => Child::Dictionary,
        Object::Reference(id) if document.xref().location(id.number).is_some() => Child::NotHeld,
        _ if kid.as_dict().is_some() => Child::Dictionary,
        _ => Child::NamingNothing,
    }
}

/// How many `/Kids` entries of the page tree name no object, and how many name an object the
/// file places and does not hold: the two kinds of child that is no dictionary, told apart because
/// they answer a stated page count differently (`doc/adr/2596`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChildrenNotHeld {
    /// Entries that are no reference (a direct `null`, a number), or a reference to an object
    /// number the cross-reference information gives no place for, which ISO 32000-2 §7.3.10 makes
    /// a reference to the null object.
    ///
    /// > An indirect reference to an undefined object shall not be considered an error by a PDF
    /// > processor; it shall be treated as a reference to the null object.
    ///
    /// Such an entry is no leaf, so it is no page: Table 30's `/Count` is the number of leaf
    /// nodes, and the `/Kids` arrays are what "definitively determines the number of descendant
    /// pages". A `/Count` that counted one counted a page nobody wrote.
    pub naming_nothing: usize,
    /// Entries naming an object the cross-reference information places, which this reader reads
    /// as no dictionary there: a child the producer wrote and the file does not hold.
    pub not_held: usize,
}

/// Counts the page tree's children that are no dictionary, by kind, walking every node the
/// catalog's `/Pages` reaches once, under [`MAX_DEPTH`] and with at most [`MAX_NODES_VISITED`]
/// `/Kids` entries examined — the bounds the refusals above walk the same tree under, since
/// `/Kids` can make a cycle. A node reached a second time is not walked again, so a cycle neither
/// repeats the work nor counts a child twice.
///
/// A walk that reaches a bound stops there and counts what it reached; a child it did not reach
/// is counted in neither field, so the caller's shortfall stays a page not held, which is the
/// louder answer.
pub fn children_not_held(document: &Document) -> ChildrenNotHeld {
    let mut counted = ChildrenNotHeld::default();
    let Some(root) = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("Pages").and_then(Object::as_reference))
    else {
        return counted;
    };
    let mut examined = 0_usize;
    let mut walked = BTreeSet::new();
    let mut pending = vec![(root, 0_usize)];
    while let Some((node, depth)) = pending.pop() {
        if depth > MAX_DEPTH || !walked.insert(node) {
            continue;
        }
        let value = document.value_of(node);
        let Some(kids) = value
            .as_dict()
            .and_then(|dict| dict.get("Kids"))
            .map(|kids| document.resolve(kids))
        else {
            continue;
        };
        for kid in kids.as_array().into_iter().flatten() {
            examined = examined.saturating_add(1);
            if examined > MAX_NODES_VISITED {
                return counted;
            }
            match child(document, kid) {
                Child::Dictionary => {
                    if let Some(id) = kid.as_reference() {
                        pending.push((id, depth.saturating_add(1)));
                    }
                }
                Child::NotHeld => counted.not_held = counted.not_held.saturating_add(1),
                Child::NamingNothing => {
                    counted.naming_nothing = counted.naming_nothing.saturating_add(1);
                }
            }
        }
    }
    counted
}

/// Why a node written inside its parent's `/Kids` keeps its failing `/Count`.
const WRITTEN_INSIDE_ITS_PARENT: &str = "a page tree node whose Count is no integer or disagrees with its leaves is written \
     directly inside its parent's Kids array rather than as an object of its own, and this \
     conversion restates an entry at the object that holds it, which here is the parent - so the \
     restatement has no object to be written at (ADR 2456)";

/// Why a node reached by more than one route keeps its failing `/Count`.
const MORE_THAN_ONE_NUMBER: &str = "a page tree node whose Count is no integer or disagrees with its leaves is reached by \
     more than one route through the tree and has a different number of leaves beneath it on \
     each, which ISO 32000-2 section 7.7.3.2's \"A page tree shall not contain multiple indirect \
     references to the same page tree node.\" is about; no one integer is the number of its \
     descendants, and choosing one would decide which of the producer's routes the page count \
     follows (ADR 2456)";

/// Why a failing `/Count` the walk did not reach is not answered.
const NOT_REACHED: &str = "the requirement failed, and this conversion's walk of the page tree \
     restated no Count - the failing node is past the walk's depth or node bound - so a rewrite \
     of what it found would leave the failure in place (ADR 2456)";

/// The page tree nodes whose `/Count` is restated, and the count each states.
#[derive(Debug, Default)]
pub struct RestatedCounts {
    /// The number of descendant leaves, by node, in the source's numbering.
    pub at: BTreeMap<ObjectId, i64>,
}

/// Every node whose `/Count` is no integer or an integer other than its leaves, with the number of leaves this reader walks beneath
/// it, or why one cannot be restated.
///
/// The walk is `pdf_model::Pages`'s leaf count, read the same way entry by entry: a `/Kids` entry
/// that is a reference or a dictionary is a child, any other is stepped over; a child naming the
/// node or a node above it closes a cycle and is stepped over; a dictionary with no `/Kids` array
/// is a leaf unless it declares `/Type /Pages`; and both bounds are the reader's. So the root's
/// restated count is `Pages::len` wherever the tree, rather than a scan, yields the pages.
///
/// # Errors
///
/// [`NotRestated::NotBuiltYet`] where a failing node is written inside its parent or lies past the
/// walk's bounds, and [`NotRestated::TheFence`] where one is reached by two routes with different
/// counts beneath it.
pub fn restated(document: &Document) -> Result<RestatedCounts, NotRestated> {
    let root = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("Pages").cloned());
    let mut tally = Tally {
        document,
        visited: 0,
        path: Vec::new(),
        counted: BTreeMap::new(),
        refused: None,
    };
    if let Some(root) = root {
        tally.leaves(&root, 0);
    }
    if let Some(because) = tally.refused {
        return Err(because);
    }
    let out = RestatedCounts {
        at: tally
            .counted
            .into_iter()
            .filter(|(_, (stated, count))| *stated != Some(*count))
            .map(|(id, (_, count))| (id, count))
            .collect(),
    };
    if out.at.is_empty() {
        return Err(NotRestated::NotBuiltYet(NOT_REACHED));
    }
    Ok(out)
}

/// Why a node written inside the catalog or inside its parent's `/Kids` keeps a failing `/Parent`
/// or a child naming no object.
const NODE_WRITTEN_INSIDE_ITS_HOLDER: &str = "a page tree node whose /Kids lists an entry naming \
     no object, or a root that states /Parent, is written directly inside the catalog or inside \
     its parent's Kids array rather than as an object of its own, and this conversion restates a \
     node at the object that holds it, which here is another object - so the restatement has no \
     object to be written at (ADR 3905)";

/// Why a node listing a child of neither kind keeps an entry naming no object.
const A_CHILD_OF_NEITHER_KIND: &str = "a page tree node whose /Kids lists an entry naming no \
     object also lists a dictionary that is neither a page nor a page tree node, so removing the \
     entry would still leave a child ISO 32000-2 section 7.7.3.2's Table 30 does not allow; the \
     conversion declines such a tree and rebuilds it from the pages this reader draws where \
     recovered-structure is granted (ADR 3905)";

/// Why a failing node the walk did not reach is not restated.
const NO_NODE_RESTATED: &str = "the requirement failed, and this conversion's walk of the page \
     tree found no node to restate - the failing node is past the walk's depth or node bound - so \
     a rewrite of what it found would leave the failure in place (ADR 3905)";

/// The page tree nodes restated where Table 30 rules out what the producer wrote and the
/// standard itself says what the entry is without it.
#[derive(Debug, Default)]
pub struct RestatedNodes {
    /// Each node whose `/Kids` lists an entry naming no object, with its `/Kids` written without
    /// those entries, in the source's numbering.
    pub kids: BTreeMap<ObjectId, Vec<Object>>,
    /// The root, where it states `/Parent`.
    pub root_parent: Option<ObjectId>,
}

impl RestatedNodes {
    /// The `/Kids` written at `id`, where it is restated.
    pub fn kids_at(&self, id: ObjectId) -> Option<&[Object]> {
        self.kids.get(&id).map(Vec::as_slice)
    }
}

/// Every node the producer's page tree restates under ISO 32000-2 §7.7.3.2's Table 30 without a
/// page lost: the root's `/Parent` removed, and each `/Kids` entry that names no object removed
/// from its array (ADR 3905).
///
/// Table 30's `/Parent` row is "( Required except in root node; not permitted in the root node;
/// shall be an indirect reference ) The page tree node that is the immediate parent of this one."
/// The root has no parent for the entry to name, so a root without it states what the row
/// defines, and no reader is pointed anywhere by it: §7.7.3.1 makes the catalog's `/Pages` the
/// root, and a reader walks down from there.
///
/// An entry naming no object is a direct value that is no dictionary, or a reference to an object
/// number the file gives no place for, which §7.3.10 makes the null object:
///
/// > An indirect reference to an undefined object shall not be considered an error by a PDF
/// > processor; it shall be treated as a reference to the null object.
///
/// It is no leaf and no node, so it is none of the children the `/Kids` row allows ("The children
/// shall only be page objects or other page tree nodes."), and the `/Kids` arrays are what
/// "definitively determines the number of descendant pages" (the row's NOTE): the pages beneath
/// every node are the same with the entry and without it, and `/Count`, where it counted the
/// entry, is restated from the leaves by [`restated`]. An entry naming an object the file places
/// and does not hold is a page the producer wrote; it declines the source instead
/// ([`refuse_a_page_tree_node_with_no_children`]), and the loss `page-not-held` answers it.
///
/// The walk visits every node the catalog's `/Pages` reaches, each once, under [`MAX_DEPTH`] and
/// [`MAX_NODES_VISITED`], since `/Kids` can make a cycle.
///
/// # Errors
///
/// [`NotRestated::NotBuiltYet`] where a node needing either restatement is written inside the catalog
/// or inside its parent's `/Kids`, or where the walk reached no node to restate.
pub fn restated_nodes(document: &Document) -> Result<RestatedNodes, NotRestated> {
    let mut out = RestatedNodes::default();
    let Some(root) = document
        .catalog()
        .ok()
        .and_then(|catalog| catalog.get("Pages").cloned())
    else {
        return Err(NotRestated::NotBuiltYet(NO_NODE_RESTATED));
    };
    let mut visited = 0_usize;
    let mut walked = BTreeSet::new();
    let mut pending = vec![(root, 0_usize)];
    while let Some((entry, depth)) = pending.pop() {
        if depth > MAX_DEPTH || visited > MAX_NODES_VISITED {
            continue;
        }
        let id = entry.as_reference().map(|id| document.place_of(id).0);
        if id.is_some_and(|id| !walked.insert(id)) {
            continue;
        }
        let value = document.resolve(&entry);
        let Some(dict) = value.as_dict() else {
            continue;
        };
        visited = visited.saturating_add(1);
        let kids = document.get_key(dict, "Kids");
        // The root is held to the `/Parent` row where it is a node, by the reading the walk above
        // takes: `/Kids` stated, or `/Type /Pages` declared (ADR 2583).
        let declares_a_node = document
            .get_key(dict, "Type")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Pages");
        if depth == 0
            && (declares_a_node || dict.get("Kids").is_some())
            && dict.get("Parent").is_some()
        {
            out.root_parent =
                Some(id.ok_or(NotRestated::NotBuiltYet(NODE_WRITTEN_INSIDE_ITS_HOLDER))?);
        }
        let Some(kids) = kids.as_array() else {
            continue;
        };
        let kept: Vec<Object> = kids
            .iter()
            .filter(|kid| child(document, kid) != Child::NamingNothing)
            .cloned()
            .collect();
        if kept.len() != kids.len() {
            let id = id.ok_or(NotRestated::NotBuiltYet(NODE_WRITTEN_INSIDE_ITS_HOLDER))?;
            if !restatable(document, kids.iter()) {
                return Err(NotRestated::NotBuiltYet(A_CHILD_OF_NEITHER_KIND));
            }
            out.kids.insert(id, kept.clone());
        }
        pending.extend(
            kept.into_iter()
                .filter(|kid| child(document, kid) == Child::Dictionary)
                .map(|kid| (kid, depth.saturating_add(1))),
        );
    }
    if out.kids.is_empty() && out.root_parent.is_none() {
        return Err(NotRestated::NotBuiltYet(NO_NODE_RESTATED));
    }
    Ok(out)
}

/// A node a `/Kids` names, by the object that holds it, which is the one a restated `/Count` is
/// written in ([`Document::place_of`], ADR 10362).
fn place_of_entry(document: &Document, named: ObjectId) -> (Option<ObjectId>, Object) {
    let (place, value) = document.place_of(named);
    (Some(place), value)
}

/// One count of the tree.
struct Tally<'a> {
    /// The document whose tree is counted.
    document: &'a Document,
    /// Nodes visited, against [`MAX_NODES_VISITED`].
    visited: usize,
    /// The identities of the node being counted and the nodes above it, root first.
    path: Vec<ObjectId>,
    /// Every indirect node reached, with the `/Count` it states where that is an integer and the
    /// leaves beneath it.
    counted: BTreeMap<ObjectId, (Option<i64>, i64)>,
    /// The first node it could not answer for, which leaves the requirement refused.
    refused: Option<NotRestated>,
}

impl Tally<'_> {
    /// The leaves beneath one `/Kids` entry, recording each failing node's number on the way out.
    fn leaves(&mut self, entry: &Object, depth: usize) -> usize {
        if depth > MAX_DEPTH || self.visited > MAX_NODES_VISITED {
            return 0;
        }
        let (id, value) = match entry {
            Object::Reference(id) => place_of_entry(self.document, *id),
            Object::Dictionary(_) | Object::Stream(_) => (None, entry.clone()),
            _ => return 0,
        };
        let Some(dict) = value.as_dict() else {
            return 0;
        };
        self.visited = self.visited.saturating_add(1);
        let kids = self.document.get_key(dict, "Kids");
        let Some(kids) = kids.as_array() else {
            let declares_a_node = self
                .document
                .get_key(dict, "Type")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"Pages");
            return usize::from(!declares_a_node);
        };
        self.path.extend(id);
        let mut count = 0_usize;
        for kid in kids {
            if let Object::Reference(kid) = kid
                && self.path.contains(&self.document.place_of(*kid).0)
            {
                continue;
            }
            count = count.saturating_add(self.leaves(kid, depth.saturating_add(1)));
        }
        if id.is_some() {
            self.path.pop();
        }
        let stated = self.document.integer_key(dict, "Count");
        self.record(id, stated, count);
        count
    }

    /// One node's count on this route, or the reason it cannot be written.
    ///
    /// Every indirect node's count is kept, the sound ones too, so that a node reached by two
    /// routes is held to one number whichever of them its stated `/Count` agrees with; which of
    /// them is restated is decided once the walk is over.
    fn record(&mut self, id: Option<ObjectId>, stated: Option<i64>, count: usize) {
        let Ok(count) = i64::try_from(count) else {
            self.refused
                .get_or_insert(NotRestated::NotBuiltYet(NOT_REACHED));
            return;
        };
        let Some(id) = id else {
            if stated != Some(count) {
                self.refused
                    .get_or_insert(NotRestated::NotBuiltYet(WRITTEN_INSIDE_ITS_PARENT));
            }
            return;
        };
        if let Some(earlier) = self.counted.insert(id, (stated, count))
            && earlier.1 != count
        {
            self.refused
                .get_or_insert(NotRestated::TheFence(MORE_THAN_ONE_NUMBER));
        }
    }
}

/// The node each object of the source's page tree is held by, as the reader comes down through
/// `/Kids`.
///
/// ISO 32000-2 Table 30 has every node but the root name its parent, and the reader does not need
/// it to: it takes the entries §7.7.3.4 makes inheritable from the nodes it came down through. A
/// page naming no `/Parent`, or another node, is drawn with those, so a rebuild of the tree reads them there
/// and falls back to `/Parent` only above a node no `/Kids` holds.
#[derive(Debug, Default)]
pub struct Descent {
    /// Each child object's node, the first the reader comes down through where two hold it.
    held_by: BTreeMap<ObjectId, ObjectId>,
}

/// How many `/Kids` items the walk for a [`Descent`] reads: past the pages of any tree this
/// program has been given, and a bound on arrays that many nodes name.
const MAX_KIDS_READ: usize = 1 << 22;

impl Descent {
    /// The page tree of `document`, each node entered once; empty for a file whose pages `tree`
    /// found by scanning, which the reader reached through no `/Kids` and so by their `/Parent`.
    #[must_use]
    pub fn of(document: &Document, tree: &Pages<'_>) -> Self {
        let mut out = Self::default();
        if tree.found_by_scanning().is_some() {
            return out;
        }
        let catalog = document.catalog().unwrap_or_default();
        // Each object with the node it is reached from. It is recorded when it is taken off the
        // stack and not when it is put there: a node's children are put there together, and one
        // of them may be reached first below another.
        let mut pending: Vec<(ObjectId, Option<ObjectId>)> = catalog
            .get("Pages")
            .and_then(Object::as_reference)
            .map(|root| (root, None))
            .into_iter()
            .collect();
        let mut entered = BTreeSet::new();
        let mut read = 0_usize;
        while let Some((node, holder)) = pending.pop() {
            if !entered.insert(node) {
                continue;
            }
            if let Some(holder) = holder {
                out.held_by.insert(node, holder);
            }
            let Object::Dictionary(dict) = document.get(node) else {
                continue;
            };
            let kids = document.get_key(&dict, "Kids");
            let Some(kids) = kids.as_array() else {
                continue;
            };
            read = read.saturating_add(kids.len());
            if read > MAX_KIDS_READ {
                break;
            }
            // Last first, so that the first child's subtree is the next one entered.
            let children = kids.iter().rev().filter_map(Object::as_reference);
            pending.extend(children.map(|child| (child, Some(node))));
        }
        out
    }

    /// The node `id` is held by, where a `/Kids` holds it.
    #[must_use]
    pub fn above(&self, id: ObjectId) -> Option<ObjectId> {
        self.held_by.get(&id).copied()
    }

    /// What `node` hands down for `key`: its own value, or the nearest above it that states one
    /// the reader takes ([`supplies`]), as it is written there.
    #[must_use]
    pub fn inherited(&self, document: &Document, node: ObjectId, key: &str) -> Option<Object> {
        let mut at = node;
        for _ in 0..MAX_PAGE_DEPTH {
            let object = document.get(at);
            let dict = object.as_dict()?;
            if supplies(document, dict, key) {
                return dict.get(key).cloned();
            }
            at = self
                .above(at)
                .or_else(|| dict.get("Parent").and_then(Object::as_reference))?;
        }
        None
    }
}

/// A direct page that names no `/Parent`, with the inheritable entries the reader resolved for it
/// stated on the page.
///
/// ISO 32000-2 §7.7.3.4 makes `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate` inheritable. The
/// walk that found the page applied them from the `/Kids` arrays it descended through, so the
/// [`pdf_model::Page`] carries the values in effect; an entry the file states nowhere is not
/// invented (a media box the reader guessed, a crop box it defaulted, a rotation of 0), except
/// `/Resources`, whose empty dictionary Table 31 itself names for a page needing none.
///
/// Whether the page states an entry is the reader's own question ([`supplies`]): a reference to an
/// undefined object, or a crop box enclosing no area, is passed over for the node's value, and that
/// value is written over it. The `/Resources` come beside the dictionary, shared: every page under
/// one node resolves to one dictionary, which a writer states once however many pages it serves.
#[must_use]
pub fn resolved_entries(
    document: &Document,
    page: pdf_model::Page,
) -> (Dictionary, Option<Arc<Dictionary>>) {
    let mut dict = page.dict;
    let omits = |key| !supplies(document, &dict, key);
    let (no_resources, no_media_box) = (omits("Resources"), omits("MediaBox"));
    let (no_crop_box, no_rotation) = (omits("CropBox"), omits("Rotate"));
    let rectangle = |sides: [f32; 4]| {
        Object::Array(
            sides
                .iter()
                .map(|side| Object::Real(f64::from(*side)))
                .collect(),
        )
    };
    let resources = (no_resources && !page.resources.is_empty()).then_some(page.resources);
    if no_media_box && page.substituted_media_box.is_none() {
        dict.insert(Name::new(&b"MediaBox"[..]), rectangle(page.media_box));
    }
    if no_crop_box && page.crop_box_defined {
        dict.insert(Name::new(&b"CropBox"[..]), rectangle(page.crop_box));
    }
    if no_rotation && page.rotate != 0 {
        dict.insert(
            Name::new(&b"Rotate"[..]),
            Object::Integer(i64::from(page.rotate)),
        );
    }
    (dict, resources)
}

#[cfg(test)]
mod tests {
    //! The expected refusals come from §7.7.3.2's Table 30: `/Kids` is a required array and
    //! `/Count` a required integer at every node; a dictionary with neither `/Kids` nor
    //! `/Type /Pages` is a leaf.
    use pdf_syntax::{Document, Limits, ObjectId};

    use super::{
        Held, NotRestated, Walked, refuse_a_page_tree_no_reader_can_walk,
        refuse_a_page_tree_node_with_no_children, restated, restated_nodes, walk,
    };
    use crate::Refusal;

    /// A file of `objects`, numbered from 1 with object 1 the catalog, under a cross-reference
    /// table whose offsets are the ones written.
    fn file(objects: &[&str]) -> Document {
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

    /// The sentence a refusal of the fixture states, or `None` where it is walked whole.
    fn refused(objects: &[&str]) -> Option<String> {
        match refuse_a_page_tree_no_reader_can_walk(&file(objects), ObjectId::new(1, 0)) {
            Ok(()) => None,
            Err(Refusal::Reconstructed(sentence)) => Some(sentence),
            Err(other) => panic!("refused under another variant: {other}"),
        }
    }

    const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R >>";
    const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>";

    #[test]
    fn a_tree_of_two_levels_with_both_entries_at_each_node_is_walked() {
        let nested = "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] /Count 1 >>";
        assert_eq!(
            refused(&[
                CATALOG,
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                nested,
                PAGE
            ]),
            None
        );
        // An indirect integer is an integer: Table 30 states the type, not the form.
        assert_eq!(
            refused(&[
                CATALOG,
                "<< /Type /Pages /Kids [4 0 R] /Count 3 0 R >>",
                "1",
                PAGE
            ]),
            None
        );
    }

    /// `poppler-91414-0-53.pdf`'s shape: the root's `/Count` names a stream.
    #[test]
    fn a_count_that_is_a_stream_is_refused_by_its_clause() {
        let sentence = refused(&[
            CATALOG,
            "<< /Type /Pages /Kids [4 0 R] /Count 3 0 R >>",
            "<< /Length 1 >>\nstream\n2\nendstream",
            PAGE,
        ])
        .expect("refused");
        assert!(sentence.contains("/Count") && sentence.contains("object 2's is not an integer"));
    }

    /// `poppler-937-0-fuzzed.pdf`'s shape: a declared node whose `/Kids` the parser could not read.
    #[test]
    fn a_declared_node_with_no_kids_array_is_refused_by_its_clause() {
        let missing = refused(&[CATALOG, "<< /Type /Pages /Count 1 >>"]).expect("refused");
        assert!(missing.contains("/Kids") && missing.contains("object 2's is missing"));
        let reference =
            refused(&[CATALOG, "<< /Type /Pages /Kids 3 0 R /Count 1 >>", PAGE]).expect("refused");
        assert!(reference.contains("object 2's is not an array"));
    }

    #[test]
    fn a_node_below_the_root_is_held_to_the_same_two_entries() {
        let sentence = refused(&[
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R] >>",
            PAGE,
        ])
        .expect("refused");
        assert!(sentence.contains("object 3's is missing"));
    }

    /// The conversion's check is held to `/Kids` alone: its `/Count` is restated instead.
    #[test]
    fn the_conversions_check_refuses_a_missing_kids_and_passes_a_broken_count() {
        let streamed = file(&[
            CATALOG,
            "<< /Type /Pages /Kids [4 0 R] /Count 3 0 R >>",
            "<< /Length 1 >>\nstream\n2\nendstream",
            PAGE,
        ]);
        assert!(refuse_a_page_tree_node_with_no_children(&streamed, ObjectId::new(1, 0)).is_ok());
        let childless = file(&[CATALOG, "<< /Type /Pages /Count 1 >>"]);
        assert!(matches!(
            refuse_a_page_tree_node_with_no_children(&childless, ObjectId::new(1, 0)),
            Err(Refusal::Reconstructed(_))
        ));
    }

    /// The restated counts of `objects`, by object number.
    fn counts(objects: &[&str]) -> Result<Vec<(u32, i64)>, NotRestated> {
        restated(&file(objects)).map(|found| {
            found
                .at
                .into_iter()
                .map(|(id, count)| (id.number, count))
                .collect()
        })
    }

    /// `poppler-91414-0-53.pdf`'s and `T02-02_008`'s shapes, one level down as well: the count a
    /// failing node is given is the leaves beneath it, and the root's is the page count the
    /// reader opens the source with.
    #[test]
    fn a_count_that_is_no_integer_is_restated_from_the_leaves_beneath_it() {
        let streamed = [
            CATALOG,
            "<< /Type /Pages /Kids [4 0 R 5 0 R] /Count 3 0 R >>",
            "<< /Length 1 >>\nstream\n7\nendstream",
            PAGE,
            PAGE,
        ];
        assert_eq!(counts(&streamed), Ok(vec![(2, 2)]));
        assert_eq!(pdf_model::Pages::new(&file(&streamed)).len(), 2);

        let nested = [
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 3 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 6 0 R] >>",
            PAGE,
            PAGE,
            "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 100 100] >>",
        ];
        assert_eq!(
            counts(&nested),
            Ok(vec![(3, 2)]),
            "a sound node is not restated"
        );
    }

    /// Table 30's NOTE: the `/Kids` arrays "definitively" determine the number of descendant
    /// pages, so an integer `/Count` that under-counts them is restated as the leaves, at the
    /// node that states it and nowhere else (ADR 2819).
    #[test]
    fn an_integer_count_other_than_the_leaves_is_restated_from_them() {
        let under = [
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [4 0 R 6 0 R] /Count 2 >>",
            PAGE,
            PAGE,
            "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 100 100] >>",
        ];
        assert_eq!(counts(&under), Ok(vec![(2, 3)]));
        let sentence = refused(&under).expect("a verb that carries the tree refuses it");
        assert!(
            sentence.contains("object 2's states 2 where the /Kids beneath it reach 3"),
            "{sentence}"
        );
    }

    /// A kid naming a node above it is the cycle `pdf_model` steps over, and so is this count.
    #[test]
    fn a_cycle_is_stepped_over_as_the_reader_steps_over_it() {
        let looped = [CATALOG, "<< /Type /Pages /Kids [3 0 R 2 0 R] >>", PAGE];
        assert_eq!(counts(&looped), Ok(vec![(2, 1)]));
        assert_eq!(pdf_model::Pages::new(&file(&looped)).len(), 1);
    }

    /// Two nodes naming each other beneath one root: the failing node has two leaves beneath it on
    /// one route and one on the other, and no one integer is its count.
    #[test]
    fn a_node_with_a_different_count_on_each_route_keeps_its_refusal() {
        let tangled = [
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 4 0 R] >>",
            "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R 6 0 R] /Count 1 >>",
            PAGE,
            PAGE,
        ];
        assert!(matches!(counts(&tangled), Err(NotRestated::TheFence(_))));
    }

    /// A failing node written inside its parent's array has no object of its own to restate.
    #[test]
    fn a_failing_node_written_inside_its_parent_keeps_its_refusal() {
        let direct = [
            CATALOG,
            "<< /Type /Pages /Kids [<< /Type /Pages /Kids [3 0 R] >>] /Count 1 >>",
            PAGE,
        ];
        assert!(matches!(counts(&direct), Err(NotRestated::NotBuiltYet(_))));
    }

    /// A kid that states neither entry is a leaf, `pdf_model`'s reading, and not this check's.
    #[test]
    fn a_leaf_is_not_held_to_a_nodes_entries() {
        let untyped = "<< /Parent 2 0 R /MediaBox [0 0 100 100] >>";
        assert_eq!(
            refused(&[
                CATALOG,
                "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                untyped
            ]),
            None
        );
    }

    /// The `/Kids` restated at each node of `objects`, as object numbers, and whether the root's
    /// `/Parent` goes.
    /// Each restated node's number and the numbers its `/Kids` keeps.
    type Restated = Vec<(u32, Vec<u32>)>;

    fn nodes(objects: &[&str]) -> Result<(Restated, bool), NotRestated> {
        let restated = restated_nodes(&file(objects))?;
        let kids = restated
            .kids
            .iter()
            .map(|(id, kids)| {
                let numbers = kids
                    .iter()
                    .filter_map(pdf_syntax::object::Object::as_reference)
                    .map(|kid| kid.number)
                    .collect();
                (id.number, numbers)
            })
            .collect();
        Ok((kids, restated.root_parent == Some(ObjectId::new(2, 0))))
    }

    /// Table 30 does not permit `/Parent` in the root node, and §7.3.10 makes a reference to an
    /// undefined object the null object, which is no child the `/Kids` row allows (ADR 3905).
    #[test]
    fn a_roots_parent_and_a_kid_naming_no_object_are_restated() {
        let parent = [
            CATALOG,
            "<< /Type /Pages /Parent 2 0 R /Kids [3 0 R] /Count 1 >>",
            PAGE,
        ];
        assert_eq!(nodes(&parent), Ok((Vec::new(), true)));
        let nested = "<< /Type /Pages /Parent 2 0 R /Kids [9 0 R 4 0 R null] /Count 1 >>";
        let named = [
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            nested,
            PAGE,
        ];
        assert_eq!(nodes(&named), Ok((vec![(3, vec![4])], false)));
    }

    /// A child the file places and does not hold is a page the producer wrote: it stays in the
    /// array, and the conversion's walk declines the source for it (ADR 2596).
    #[test]
    fn a_kid_the_file_places_and_does_not_hold_is_not_restated_and_declines_the_source() {
        let objects = [
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 1 >>",
            PAGE,
            "(no page)",
        ];
        assert!(matches!(nodes(&objects), Err(NotRestated::NotBuiltYet(_))));
        assert!(matches!(
            refuse_a_page_tree_node_with_no_children(&file(&objects), ObjectId::new(1, 0)),
            Err(Refusal::Reconstructed(_))
        ));
        let restatable = [
            CATALOG,
            "<< /Type /Pages /Parent 2 0 R /Kids [9 0 R 3 0 R] /Count 1 >>",
            PAGE,
        ];
        assert!(
            refuse_a_page_tree_node_with_no_children(&file(&restatable), ObjectId::new(1, 0))
                .is_ok()
        );
    }

    /// A sibling that is neither a page nor a node keeps the source declined, since the restated
    /// array would still list a child Table 30 does not allow (`T02-02_003`'s shape, ADR 3905).
    #[test]
    fn a_kid_naming_no_object_beside_a_child_of_neither_kind_declines_the_source() {
        let objects = [
            CATALOG,
            "<< /Type /Pages /Kids [3 0 R 4 0 R 9 0 R] /Count 3 >>",
            PAGE,
            "<< /Font << >> >>",
        ];
        assert!(matches!(nodes(&objects), Err(NotRestated::NotBuiltYet(_))));
        assert!(matches!(
            refuse_a_page_tree_node_with_no_children(&file(&objects), ObjectId::new(1, 0)),
            Err(Refusal::Reconstructed(_))
        ));
    }

    /// A node written inside its parent's `/Kids` has no object of its own to restate at.
    #[test]
    fn a_node_needing_a_restatement_written_inside_its_parent_keeps_its_refusal() {
        let direct = [
            CATALOG,
            "<< /Type /Pages /Kids [<< /Type /Pages /Kids [9 0 R 3 0 R] >>] /Count 1 >>",
            PAGE,
        ];
        assert!(matches!(nodes(&direct), Err(NotRestated::NotBuiltYet(_))));
    }

    /// A root of `k` references to one node of `m` references to no object is `k + m + 1`
    /// entries of file, and the walk examines each once rather than `k × m` times
    /// (`doc/adr/5646`). The node is entered once; every entry is examined.
    #[test]
    fn a_node_named_many_times_is_walked_once() {
        let entries = |times: usize, reference: &str| vec![reference; times].join(" ");
        let root = format!(
            "<< /Type /Pages /Kids [{}] /Count 0 >>",
            entries(200, "3 0 R")
        );
        let node = format!(
            "<< /Type /Pages /Parent 2 0 R /Kids [{}] /Count 0 >>",
            entries(200, "99 0 R")
        );
        let document = file(&[CATALOG, &root, &node]);
        for held in [Held::KidsOnly, Held::KidsAndCount] {
            let mut walked = Walked::default();
            assert!(walk(&document, ObjectId::new(2, 0), 0, &mut walked, held).is_ok());
            assert_eq!(
                walked.nodes.len(),
                3,
                "the root, the node and the object it names"
            );
            assert_eq!(walked.examined, 1 + 200 + 200);
        }
    }
}
