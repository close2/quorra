//! Pages put into §7.7.3.2's tree by an update that leaves every existing object as it was.
//!
//! ISO 32000-2 §7.5.6's incremental update replaces whole objects, so a page added to a document is
//! three kinds of object written: the page, whose `/Parent` names the node it joins; that node, its
//! `/Kids` holding the page; and the node and every node above it, each with Table 30's `/Count`
//! raised by the pages added. Two writers do this — `pdf_transform`'s in-place insertion and
//! [`crate::view::ViewState::save`]'s §12.7.8.3.3 template pages — and they share this module so
//! that one reading of the tree is written, whichever of them wrote it (ADR 6110).
//!
//! What is read here is read as [`crate::page::Pages`] reads it: a node's `/Count` where it states
//! one, and its leaves counted by the reader's own walk where it does not, so the number written is
//! the number a reader that disbelieves it would count.
//!
//! A page that moves also leaves one line of ancestors for another, and §7.7.3.4 has it take from
//! an ancestor whatever it states nothing about. [`inheritance`] says what it took where it stood
//! and [`state_defaults`] keeps the tree it joins from answering for the rest; every writer that
//! puts a page under a new `/Parent` asks the first, and one that joins an existing tree the
//! second (ADR 9693).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

pub(crate) mod arrange;

/// The four entries Table 31 marks "( Required; inheritable )" or "( Optional; inheritable )".
///
/// Written out rather than derived, because the table is the only place the standard says which
/// entries are inheritable and §7.7.3.3 makes that list closed: "\[a]ttributes that are not
/// explicitly identified in the table as inheritable shall not be inherited."
pub const INHERITABLE: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

/// What §7.7.3.4 gives a page where it stands, for a writer about to put it under another node.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inheritance {
    /// The entries the page takes from an ancestor, in [`INHERITABLE`]'s order, each as the
    /// ancestor states it.
    ///
    /// Unresolved because sharing is worth keeping: a hundred pages under one `/Pages` node with
    /// one indirect `/Resources` become a hundred pages naming one object, not a hundred copies.
    pub taken: Vec<(&'static str, Object)>,
    /// The entries neither the page nor an ancestor states, so that Table 31's default is their
    /// value — for as long as no node above the page states one.
    pub unstated: Vec<&'static str>,
}

/// §7.7.3.4's inheritance of one page, read where the page stands.
///
/// > If such an attribute is omitted from a page object, its value shall be inherited from an
/// > ancestor node in the page tree.
///
/// A value the page reader passes over — a null, a `/CropBox` enclosing no area, a `/Rotate` that
/// is no integer — is passed over here too, on the page and on each ancestor, so that a page is
/// written with the geometry it was shown with ([`crate::page::Pages::get`]). A writer inserts
/// what is taken over whatever the page states under that key.
#[must_use]
pub fn inheritance(document: &Document, page: &Dictionary) -> Inheritance {
    let mut out = Inheritance::default();
    let parent = page.get("Parent").and_then(Object::as_reference);
    for key in INHERITABLE {
        if supplies(document, page, key) {
            continue;
        }
        match parent.and_then(|parent| inherited_from(document, parent, key)) {
            Some(value) => out.taken.push((key, value)),
            None => out.unstated.push(key),
        }
    }
    out
}

/// How many nodes above a page the page reader takes an inherited entry from: what a writer asks,
/// so that no page is written without a value it was shown with.
pub const MAX_PAGE_DEPTH: usize = crate::page::MAX_TREE_DEPTH;

/// The value a page under `parent` that states no `key` of its own inherits, as the nearest
/// ancestor with a usable one states it.
#[must_use]
pub fn inherited_from(document: &Document, parent: ObjectId, key: &str) -> Option<Object> {
    let mut at = parent;
    let mut seen = BTreeSet::new();
    for _ in 0..MAX_PAGE_DEPTH {
        if !seen.insert(at) {
            return None;
        }
        let node = document.value_of(at);
        let node = node.as_dict()?;
        if supplies(document, node, key) {
            return node.get(key).cloned();
        }
        at = node.get("Parent").and_then(Object::as_reference)?;
    }
    None
}

/// Whether `node`, a page or a node above it, states a value for `key` that the page reader takes
/// rather than reading on to the next ancestor's.
#[must_use]
pub fn supplies(document: &Document, node: &Dictionary, key: &str) -> bool {
    node.get(key).is_some_and(|value| {
        crate::page::supplies_attribute(document, key, &document.resolve(value))
    })
}

/// Writes onto `page`, about to join `document`'s tree under `parent`, the value each entry in
/// `unstated` had where the page came from, wherever the new ancestors would answer instead.
///
/// §7.7.3.4 ranks an ancestor above the default, "\[i]f the attribute is optional and no
/// inherited value is specified, the default value shall be used", so a page that was upright
/// because nothing stated a `/Rotate` turns when it joins a tree that states one. The values are
/// Table 31's: `/Rotate` 0, `/CropBox` the page's own media box, and `/Resources` the empty
/// dictionary of a page that has none. A `/MediaBox` is required and has no default, so one
/// missing everywhere is written as the sheet this reader showed the page on
/// ([`crate::page::Page::DEFAULT_MEDIA_BOX`]).
///
/// `page` is in `document`'s numbering and holds what [`inheritance`] took. An entry no new
/// ancestor states, or states as the default itself (a root's `/Rotate 0`), is left unstated, which
/// is what it was.
pub fn state_defaults(
    document: &Document,
    parent: ObjectId,
    unstated: &[&'static str],
    page: &mut Dictionary,
) {
    for key in unstated {
        let Some(inherited) = inherited_from(document, parent, key) else {
            continue;
        };
        let value = match *key {
            "Rotate" => Object::Integer(0),
            "CropBox" => page
                .get("MediaBox")
                .filter(|_| !unstated.contains(&"MediaBox"))
                .cloned()
                // not a repair: the sheet the page was shown on, which stated no medium at all.
                .unwrap_or_else(shown_sheet),
            "MediaBox" => shown_sheet(),
            _ => Object::Dictionary(Dictionary::new()),
        };
        if document.resolve(&inherited) != value {
            page.insert(Name::new(key.as_bytes()), value);
        }
    }
}

/// The rectangle a page stating no usable `/MediaBox` is shown on.
fn shown_sheet() -> Object {
    Object::Array(
        crate::page::Page::DEFAULT_MEDIA_BOX
            .iter()
            .map(|edge| Object::Real(f64::from(*edge)))
            .collect(),
    )
}

/// How far up §7.7.3.4's `/Parent` chain [`ancestry`] walks.
///
/// A page tree's height is small, and the bound exists because `/Parent` is a reference a hostile
/// file can make into a cycle.
pub const MAX_ANCESTRY: usize = 64;

/// A node's `/Kids`, resolved, as the references the array states.
#[must_use]
pub fn kids_of(document: &Document, node: ObjectId) -> Vec<Object> {
    document
        .get_key_of(node, "Kids")
        .map(|kids| document.resolve(&kids))
        .and_then(|kids| kids.as_array().map(<[Object]>::to_vec))
        // not a repair: a node stating no `/Kids` array has no kids to splice beside, and
        //   `splice_into_tree` then finds no anchor among them and says so.
        .unwrap_or_default()
}

/// The chain of §7.7.3.2 nodes from a page's own `/Parent` up to the root, nearest first.
///
/// Bounded by [`MAX_ANCESTRY`] and cycle-guarded, because `/Parent` is a reference a file states
/// and a file can state a cycle.
#[must_use]
pub fn ancestry(document: &Document, page: ObjectId) -> Vec<ObjectId> {
    let mut chain = Vec::new();
    let mut seen: BTreeSet<ObjectId> = BTreeSet::from([page]);
    let mut here = page;
    for _ in 0..MAX_ANCESTRY {
        // The *unresolved* entry: `Document::get_key_of` resolves, and what is wanted here is the
        // object number Table 31 requires it to be — "( Required; shall be an indirect reference )
        // The page tree node that is the immediate parent of this page object".
        let Some(parent) = document
            .value_of(here)
            .as_dict()
            .and_then(|dict| dict.get("Parent").cloned())
            .as_ref()
            .and_then(Object::as_reference)
        else {
            break;
        };
        if !seen.insert(parent) {
            break;
        }
        chain.push(parent);
        here = parent;
    }
    chain
}

/// A node's dictionary with `/Kids` and `/Count` as an edit leaves them.
#[must_use]
pub fn node_with(document: &Document, node: ObjectId, kids: Vec<Object>, count: i64) -> Object {
    let mut dict = document
        .value_of(node)
        .as_dict()
        .cloned()
        // not a repair: a node that is no dictionary is written as the two entries this edit sets.
        .unwrap_or_else(Dictionary::new);
    dict.insert(Name::new(&b"Kids"[..]), Object::Array(kids.into()));
    dict.insert(Name::new(&b"Count"[..]), Object::Integer(count));
    Object::Dictionary(dict)
}

/// §7.7.3.2's `/Count` as the document states it for a node, or the leaves under it counted.
///
/// **The second half of that sentence is what the body does** (ADR 0860): a node that states no
/// `/Count` is not counted as **zero**, because an insertion under it would write `/Count 1` over
/// a node that now held two pages. Table 30 makes the entry required —
///
/// > ( Required ) The number of leaf nodes (page objects) that are descendants of this node
/// > within the page tree.
///
/// — so a node without one is malformed, and what a malformed node's descendants are is a
/// question the *tree* answers rather than the missing entry. `poppler-91414-0-53.pdf` and
/// `-54.pdf` are the witnesses: one node, no `/Count`, one kid, and an insertion that left a
/// two-page document reading as one page (trap 28). The count is [`crate::page`]'s own walk, its
/// bounds included, so the number written is the number the reader on the other side of the file
/// counts if it disbelieves the entry (ADR 6110).
///
/// The reader disbelieves one other: a `/Count` below the number of the node's own `/Kids`. It is
/// asked for the larger of the entry and the walk, so what is written is what was read (ADR 9801).
#[must_use]
pub fn count_of(document: &Document, node: ObjectId) -> i64 {
    let stated = document
        .get_key_of(node, "Count")
        .map(|count| document.resolve(&count))
        .and_then(|count| document.integer(&count, pdf_syntax::Site::WholeFile));
    let children = document
        .get_key_of(node, "Kids")
        .map(|kids| document.resolve(&kids))
        .and_then(|kids| kids.as_array().map(<[Object]>::len))
        // not a repair: no array has more elements than an `i64` counts.
        .and_then(|children| i64::try_from(children).ok());
    if let Some(stated) = stated
        && children.is_none_or(|children| stated >= children)
    {
        return stated;
    }
    // not a repair: no tree inside the walk's bounds counts past `i64`.
    let counted = i64::try_from(crate::page::leaves_under(document, node)).unwrap_or(i64::MAX);
    stated.map_or(counted, |stated| stated.max(counted))
}

/// Where a run of new pages joins §7.7.3.2's tree.
#[derive(Debug, Clone, Copy)]
pub struct Splice<'a> {
    /// The existing page they sit beside.
    pub anchor: ObjectId,
    /// Which page of the document that is, from 0: it tells the anchor's listings apart where the
    /// tree holds more than one ([`slot_of`]).
    pub index: usize,
    /// Whether they go before that page or after it.
    pub before: bool,
    /// The new pages, in order, by the numbers they took in the update.
    pub placed: &'a [ObjectId],
}

/// Where one page of a document is stated in the node that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    /// Its place in that node's `/Kids`.
    pub at: usize,
    /// Whether the node lists the page's object at another place too, so that the object is still a
    /// page of the document when this place no longer names it.
    pub elsewhere: bool,
}

/// The place in `parent`'s `/Kids` that is the document's page `index`, from 0, whose object is
/// `page` and names `parent` as its `/Parent`.
///
/// ISO 32000-2 §7.7.3.3 forbids the file that makes this a question: "A page tree shall not contain
/// multiple indirect references to the same page object." The reader shows such a page once for each
/// reference, so an edit of one of them is an edit of that reference and not of the first one
/// (ADR 9917).
///
/// # Errors
///
/// [`SpliceError::NotAKid`] where `parent` does not list the page, and [`SpliceError::Shared`]
/// where another node lists it too, or lists `parent` twice: its one `/Parent` then says of only
/// some of its references which node's `/Kids` and `/Count` an edit of it changes.
pub fn slot_of(
    document: &Document,
    parent: ObjectId,
    page: ObjectId,
    index: usize,
) -> Result<Slot, SpliceError> {
    let is_the_page = |id: ObjectId| document.same_object(id, page);
    let slots: Vec<usize> = kids_of(document, parent)
        .iter()
        .enumerate()
        .filter(|(_, kid)| kid.as_reference().is_some_and(is_the_page))
        .map(|(at, _)| at)
        .collect();
    let first = slots
        .first()
        .copied()
        .ok_or(SpliceError::NotAKid { parent })?;
    let listed: Vec<usize> = crate::page::Pages::new(document)
        .every()
        .iter()
        .enumerate()
        .filter(|(_, shown)| {
            shown
                .as_ref()
                .and_then(|shown| shown.id)
                .is_some_and(is_the_page)
        })
        .map(|(at, _)| at)
        .collect();
    if slots.len() == 1 && listed.len() <= 1 {
        return Ok(Slot {
            at: first,
            elsewhere: false,
        });
    }
    listed
        .iter()
        .position(|shown| *shown == index)
        .filter(|_| listed.len() == slots.len())
        .and_then(|rank| slots.get(rank))
        .map(|&at| Slot {
            at,
            elsewhere: true,
        })
        .ok_or(SpliceError::Shared { parent })
}

/// Why a [`Splice`] could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpliceError {
    /// The anchor names `parent` as its `/Parent`, and that node's `/Kids` does not hold it.
    NotAKid {
        /// The node the anchor's `/Parent` names.
        parent: ObjectId,
    },
    /// The anchor is listed at more places than `parent` lists it at, so its `/Parent` does not say
    /// which node holds the page asked for.
    Shared {
        /// The node the anchor's `/Parent` names.
        parent: ObjectId,
    },
}

/// The new pages put into the node the anchor belongs to, beside it, and Table 30's `/Count`
/// raised on that node and every node in `chain` above it; the nodes rewritten go into
/// `replacements`, each under the object that holds it ([`Document::place_of`], ADR 10362). `chain` is the anchor's [`ancestry`]; an empty one splices nothing.
///
/// # Errors
///
/// [`slot_of`]'s, where the tree does not say where the anchor is.
pub fn splice_into_tree(
    document: &Document,
    chain: &[ObjectId],
    splice: Splice<'_>,
    replacements: &mut BTreeMap<ObjectId, Object>,
) -> Result<(), SpliceError> {
    let Some(parent) = chain.first().copied() else {
        return Ok(());
    };
    let mut kids = kids_of(document, parent);
    let slot = slot_of(document, parent, splice.anchor, splice.index)?.at;
    let at = if splice.before {
        slot
    } else {
        slot.saturating_add(1)
    };
    let added: Vec<Object> = splice
        .placed
        .iter()
        .map(|id| Object::Reference(*id))
        .collect();
    kids.splice(at..at, added);
    // not a repair: no update holds more pages than `i64` counts.
    let leaves = i64::try_from(splice.placed.len()).unwrap_or(i64::MAX);
    replacements.insert(
        document.place_of(parent).0,
        node_with(
            document,
            parent,
            kids,
            count_of(document, parent).saturating_add(leaves),
        ),
    );
    for above in chain.iter().skip(1) {
        let kids = kids_of(document, *above);
        replacements.insert(
            document.place_of(*above).0,
            node_with(
                document,
                *above,
                kids,
                count_of(document, *above).saturating_add(leaves),
            ),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use pdf_syntax::{Document, Limits, ObjectId};

    use super::count_of;

    /// A classic file whose objects are `objects`, numbered from 1, under `/Root 1 0 R`.
    fn document_of(objects: &[String]) -> Document {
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
        Document::open_with_limits(bytes, Limits::DEFAULT).expect("it opens")
    }

    /// **The depth bound is the reader's**: §7.7.3.1 lets a producer use "any form of tree
    /// structure", so a hundred nodes each holding the next, and one page under the last, stating
    /// no `/Count`, are one page.
    #[test]
    fn a_hundred_level_tree_counts_its_page() {
        let mut objects = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_owned()];
        for number in 2..=101_u32 {
            objects.push(format!(
                "<< /Type /Pages /Kids [{} 0 R] >>",
                number.saturating_add(1)
            ));
        }
        objects.push("<< /Type /Page /Parent 101 0 R >>".to_owned());
        assert_eq!(count_of(&document_of(&objects), ObjectId::new(2, 0)), 1);
    }

    /// **A kid that is a node on the path above is stepped over**: §7.7.3.2 makes the page tree a
    /// tree, so node 4 naming node 2, its own parent, stands for no pages, and the two pages are
    /// the one under each node.
    #[test]
    fn a_kid_naming_a_node_above_it_counts_nothing() {
        let document = document_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [4 0 R 3 0 R] >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R >>".to_owned(),
            "<< /Type /Pages /Parent 2 0 R /Kids [2 0 R 4 0 R 3 0 R] >>".to_owned(),
        ]);
        assert_eq!(count_of(&document, ObjectId::new(2, 0)), 2);
    }

    /// **A `/Kids` entry written as a dictionary is read as the reader reads it**: a page where it
    /// states no `/Kids`, and a node whose own kids are counted where it does. Three pages: the
    /// direct page, the page under the direct node, and the page by reference.
    #[test]
    fn a_kid_written_as_a_dictionary_is_counted() {
        let document = document_of(&[
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [<< /Type /Page >> << /Type /Pages /Kids [3 0 R] >> 3 0 R] >>"
                .to_owned(),
            "<< /Type /Page /Parent 2 0 R >>".to_owned(),
        ]);
        assert_eq!(count_of(&document, ObjectId::new(2, 0)), 3);
    }
}
