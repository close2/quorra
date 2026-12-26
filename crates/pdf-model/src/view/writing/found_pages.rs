//! A page tree over pages that were found by searching, for a copy of a file whose own tree leads
//! to none of them (ADR 10326).
//!
//! ISO 32000-2 §7.7.3.1 makes the page tree what "defines the ordering of pages in the document",
//! and a copy holds what its catalog leads to. Where the catalog leads to no page, the pages the
//! window shows were found by their own `/Type /Page` ([`Pages::found_by_scanning`]), and a copy of
//! that catalog would hold neither them nor what a person did on them.
//!
//! So the document is read, for the copy alone, with three kinds of object standing in place of the
//! file's ([`Document::supplemented`]), and every writer of the save then meets a document whose
//! tree works:
//!
//! - one page tree node, §7.7.3.2's Table 30, naming the pages in the order they are shown;
//! - each page, its `/Parent` that node, and on it the entries §7.7.3.4 had it take from the nodes
//!   it still names, since the new node states none of them;
//! - the catalog, its `/Pages` that node.
//!
//! No mark is made: every page, its contents and its resources are the producer's, and the order is
//! this program's, which [`super::super::Written::page_tree`] has a host say.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Supplement};

use super::super::{PageTreeWritten, ViewState};
use super::is_a_catalog;
use crate::page::Pages;

/// A document read with a page tree over the pages found in it.
pub(super) struct Rooted {
    /// The document, whose tree leads to every page it was shown with.
    pub(super) document: Document,
    /// The catalog written for a file whose `/Root` names none, which the copy's trailer is to name.
    pub(super) catalog: Option<ObjectId>,
    /// What was written, for a host to say.
    pub(super) written: PageTreeWritten,
}

/// `document` as [`Rooted`], or `None` where its own page tree is what its pages came from.
pub(super) fn rooted(view: &ViewState, document: &Document) -> Option<Rooted> {
    let pages = Pages::new(document);
    pages.found_by_scanning()?;
    let mut next = view.next_number(document);
    let mut number = || {
        let id = ObjectId::new(next, 0);
        next = next.saturating_add(1);
        id
    };
    let node = number();
    let mut objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut kids = Vec::new();
    let mut in_part = Vec::new();
    for (index, page) in pages.every().into_iter().enumerate() {
        let Some((page, id)) = page.and_then(|page| page.id.map(|id| (page, id))) else {
            continue;
        };
        if page.damaged_dictionary.is_some() {
            in_part.push(index);
        }
        let taken = crate::page_tree_edit::inheritance(document, &page.dict).taken;
        let mut dict = page.dict;
        for (key, value) in taken {
            dict.insert(Name::new(key.as_bytes()), value);
        }
        // Table 31 requires the entry, which a dictionary read in part may state past the damage.
        dict.insert(name("Type"), Object::Name(name("Page")));
        dict.insert(name("Parent"), Object::Reference(node));
        objects.insert(id, Object::Dictionary(dict));
        kids.push(Object::Reference(id));
    }
    let count = kids.len();
    let mut root = Dictionary::new();
    root.insert(name("Type"), Object::Name(name("Pages")));
    root.insert(
        name("Count"),
        // not a repair: the search for pages stops far below what an `i64` counts.
        Object::Integer(i64::try_from(count).unwrap_or(i64::MAX)),
    );
    root.insert(name("Kids"), Object::Array(kids.into()));
    objects.insert(node, Object::Dictionary(root));

    // not a repair: this catalog is written for the copy and stands in no answer about the file;
    // where the file states none that can be read, the copy gets its own (ISO 32000-2 §7.7.2), and
    // the person is told that the copy holds what was found by searching (ADR 10241).
    let stated = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .filter(|id| !objects.contains_key(id))
        // not a repair: a file that states no catalog that reads gets the copy's own, as above.
        .zip(document.catalog().ok().filter(is_a_catalog));
    let made = stated.is_none();
    // not a repair: the copy's own catalog, which `made` has the person told of (ADR 10241).
    let (id, mut catalog) = stated.unwrap_or_else(|| (number(), Dictionary::new()));
    catalog.insert(name("Type"), Object::Name(name("Catalog")));
    catalog.insert(name("Pages"), Object::Reference(node));
    objects.insert(id, Object::Dictionary(catalog));

    let earlier = document.supplement().map(Arc::as_ref);
    Some(Rooted {
        document: document.supplemented(Some(Arc::new(Supplement::over(earlier, objects)))),
        catalog: made.then_some(id),
        written: PageTreeWritten {
            pages: count,
            catalog: made,
            in_part,
        },
    })
}

/// A name of the entries written here.
fn name(of: &'static str) -> Name {
    Name::new(of.as_bytes())
}
