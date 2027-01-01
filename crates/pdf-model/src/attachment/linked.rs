//! The files a page's parts and the structure tree's elements carry — ISO 32000-2 §14.13.4 to
//! §14.13.7 and §14.13.9 — for a reader of the whole document.
//!
//! [`super::attachments`] answers what the catalog and the document parts name. §14.13 lets five
//! more kinds of object carry an `/AF`, and nothing in the catalog leads to them: each is found by
//! going to the object. [`PageFiles`] does that for a page, and [`of_the_structure`] for §14.7's
//! tree.
//!
//! **This is the whole document's reading and never the launch's.** It enters every page and every
//! structure element, which the launch path may not (`CLAUDE.md` principle 2), so its caller is
//! one that was asked to go through the document: `quorra-transform attachments` (ADR 11625), and
//! a window whose list of attached files a person opened (ADR 11687). Both ask
//! [`super::everywhere`].
//!
//! # A file is read where its object is stated, whether or not anything draws it
//!
//! An `XObject` no `Do` names still carries its files: §14.13.7 makes the entry the files of the
//! whole object and says nothing of its being drawn. §14.13.5 is
//! stricter for a run of content, which is connected with its files "only if the tag is AF", and
//! the tag is in the content stream. That stream is not run here. What is read is the named
//! property list of a `Properties` resource, and the two forms read are used for nothing else: a
//! dictionary whose `MCAF` holds such a sequence's files (Table 409a), and the array of file
//! specifications that the printed text asked for and an erratum retired (ADR 1461). So the one thing said too much is a list no sequence selects, and its
//! files are in the document all the same. Leaving a file out is the mistake with a cost.

use std::collections::BTreeSet;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::{Attachment, associated, associated_in_array, associated_in_property_list};
use crate::page::Page;
use crate::resource_walk::{Annotations, ResourceWalk};
use crate::structure::{Child, Tree};

/// The object of a page that carries a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    /// The page itself: §14.13.4.
    Page,
    /// One of its annotations: §14.13.9.
    Annotation,
    /// A form or image `XObject` its resources name, at any depth, or an annotation's normal
    /// appearance, which is a form `XObject` too: §14.13.7.
    XObject,
    /// A marked-content sequence, by the property list its resources name: §14.13.5.
    MarkedContent,
}

/// The files of a document's pages, one page after another.
///
/// It remembers what it entered, so a form many pages share is read for the first of them alone
/// and a long document costs its objects once rather than once a page.
#[derive(Debug)]
pub struct PageFiles<'a> {
    document: &'a Document,
    /// What the walk of the resources entered: forms, patterns, fonts, shared dictionaries.
    entered: BTreeSet<ObjectId>,
    /// The `XObject`s, appearances and property lists already asked.
    asked: BTreeSet<ObjectId>,
    truncated: bool,
}

impl<'a> PageFiles<'a> {
    /// The reading of `document`, before its first page.
    #[must_use]
    pub fn of(document: &'a Document) -> Self {
        Self {
            document,
            entered: BTreeSet::new(),
            asked: BTreeSet::new(),
            truncated: false,
        }
    }

    /// The files `page` and its parts carry, the page's own first, then its annotations', then
    /// those of what its resources name.
    ///
    /// A file two objects name is given twice: which of them counts is the caller's to say, and
    /// the stream's identity tells it.
    pub fn on(&mut self, page: &Page) -> Vec<(Attachment, Carrier)> {
        let mut out = Vec::new();
        let mut add = |files: Vec<Attachment>, carrier| {
            out.extend(files.into_iter().map(|file| (file, carrier)));
        };
        add(associated(self.document, &page.dict), Carrier::Page);
        for annotation in crate::retrieval::annotations(self.document, page) {
            add(associated(self.document, &annotation), Carrier::Annotation);
            if let Some(states) = self.document.get_key(&annotation, "AP").as_dict()
                && let Some(normal) = states.get("N")
            {
                add(self.appearance(normal), Carrier::XObject);
            }
        }
        let mut walk = ResourceWalk::of_page(self.document, page, Annotations::Appearances)
            .passing_over(std::mem::take(&mut self.entered));
        for resources in walk.by_ref() {
            for object in self.unasked(&resources, "XObject") {
                if let Some(stream) = object.as_stream() {
                    add(associated(self.document, &stream.dict), Carrier::XObject);
                }
            }
            for list in self.unasked(&resources, "Properties") {
                let files = match &list {
                    Object::Dictionary(list) => associated_in_property_list(self.document, list),
                    Object::Array(items) => associated_in_array(self.document, items),
                    _ => Vec::new(),
                };
                add(files, Carrier::MarkedContent);
            }
        }
        self.truncated |= walk.truncated();
        self.entered = walk.into_entered();
        out
    }

    /// Whether content nested past the depth the interpreter draws was left unread.
    #[must_use]
    pub fn truncated(&self) -> bool {
        self.truncated
    }

    /// The files of an annotation's normal appearance: §12.5.5's one stream, or one for each
    /// appearance state.
    fn appearance(&mut self, normal: &Object) -> Vec<Attachment> {
        let document = self.document;
        match self.ask(normal) {
            Some(Object::Stream(stream)) => associated(document, &stream.dict),
            Some(Object::Dictionary(states)) => states
                .iter()
                .filter_map(|(_, state)| self.ask(state))
                .filter_map(|state| {
                    let stream = state.as_stream()?;
                    Some(associated(document, &stream.dict))
                })
                .flatten()
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Every object `resources` names under `category` that has not been asked yet.
    fn unasked(&mut self, resources: &Dictionary, category: &str) -> Vec<Object> {
        let entries = self.document.get_key(resources, category);
        entries.as_dict().map_or_default(|entries| {
            entries
                .iter()
                .filter_map(|(_, value)| self.ask(value))
                .collect()
        })
    }

    /// What `object` is, the first time it is asked; an object with no number is asked each time.
    fn ask(&mut self, object: &Object) -> Option<Object> {
        if let Some(id) = object.as_reference()
            && !self.asked.insert(id)
        {
            return None;
        }
        Some(self.document.resolve(object))
    }
}

/// The files §14.13.6 associates with structure elements, and whether all of the tree was read.
#[derive(Debug, Default)]
pub struct StructureFiles {
    /// Each file, with the page its element states in Table 355's `/Pg`, if it states one.
    pub files: Vec<(Attachment, Option<ObjectId>)>,
    /// Whether a bound of the tree's walk left elements unread.
    pub truncated: bool,
}

/// The files the structure tree's elements carry, in the tree's order: ISO 32000-2 §14.13.6.
///
/// > To associate files with structure elements, the structure element dictionary shall contain an
/// > AF entry which represents the associated files for that structure element.
///
/// Empty where the document has no tree.
#[must_use]
pub fn of_the_structure(document: &Document) -> StructureFiles {
    let Some(tree) = Tree::of(document) else {
        return StructureFiles::default();
    };
    let walk = tree.walk(document);
    let mut out = StructureFiles {
        files: Vec::new(),
        truncated: walk.truncated,
    };
    for (_, child) in &walk.items {
        if let Child::Element(element) = child {
            let page = element.get("Pg").and_then(Object::as_reference);
            out.files.extend(
                associated(document, element)
                    .into_iter()
                    .map(|file| (file, page)),
            );
        }
    }
    out
}
