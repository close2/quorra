//! Objects a reader's own act adds beside the file: ISO 32000-2 §7.5.6's update, held and not yet
//! written.
//!
//! An FDF import may bring a page of a second file into this one (§12.7.8.3.3), with annotations
//! and fields that everything above this crate finds by object number. §7.5.6 says what a document
//! with such objects is: the file's bytes, and "added, replaced, or deleted" objects read in their
//! place. A [`Supplement`] is that set of objects, and [`Document::supplemented`] is the document
//! read with it — **another document over the same bytes**, as an earlier revision is
//! (`Document::as_of`), and not a change to the one that was opened. So [`Document::get`] stays
//! the one answer to "the object with this number", and no reader of a `&Document` has a second
//! place to ask (ADR 10082).

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use super::{Document, read};
use crate::file::FileBytes;
use crate::object::{Object, ObjectId};
use crate::xref::XrefTable;

/// The objects of an update that has not been written, by the number each will be written under.
///
/// Its objects are plaintext, as [`crate::write::incremental_update`]'s replacements are, and every
/// reference in them is to an object of the document it stands with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Supplement {
    objects: BTreeMap<ObjectId, Object>,
}

impl Supplement {
    /// `objects` over what `earlier` holds: the later statement of a number is the one read.
    ///
    /// New numbers come from [`Document::next_object_number`] of the document as it stands with
    /// `earlier`, so that none is one the file states.
    #[must_use]
    pub fn over(earlier: Option<&Self>, objects: BTreeMap<ObjectId, Object>) -> Self {
        let mut held = earlier.map_or_else(BTreeMap::new, |earlier| earlier.objects.clone());
        held.extend(objects);
        Self { objects: held }
    }

    /// Every object, by the identifier it is written under.
    #[must_use]
    pub const fn objects(&self) -> &BTreeMap<ObjectId, Object> {
        &self.objects
    }
}

/// What a [`Document`] with a [`Supplement`] keeps of it.
#[derive(Debug)]
pub(super) struct Standing {
    /// The objects.
    supplement: Arc<Supplement>,
    /// The file's own table, so that another supplement stands on the file and not on this one.
    file: XrefTable,
}

/// Which document a cache keyed by object number was filled from.
///
/// An [`ObjectId`] names an object only within one document, and two documents may share their
/// bytes: one supplemented has other objects under some numbers. A clone of the bytes and of the
/// supplement is held because an address names an allocation only while something keeps it.
#[derive(Debug, Clone)]
pub struct DocumentIdentity {
    bytes: FileBytes,
    supplement: Option<Arc<Supplement>>,
}

impl DocumentIdentity {
    /// Whether `document` reads the same object under every number.
    #[must_use]
    pub fn is(&self, document: &Document) -> bool {
        self.bytes.same(document.bytes())
            && match (&self.supplement, document.supplement()) {
                (None, None) => true,
                (Some(held), Some(asked)) => Arc::ptr_eq(held, asked),
                _ => false,
            }
    }
}

impl Document {
    /// This file read with `supplement` in place of any it stands with now, or alone for `None`.
    ///
    /// Another document over the same bytes under the same key, with caches of its own: what is
    /// cached is keyed by object number, and some numbers now name other objects. A cost of one
    /// copy of the cross-reference table, paid by the act that brings the objects.
    #[must_use]
    pub fn supplemented(&self, supplement: Option<Arc<Supplement>>) -> Self {
        let file = self.table_of_the_file();
        let table = supplement.as_ref().map_or_else(
            || file.clone(),
            |supplement| file.supplied(supplement.objects.keys().map(|id| id.number)),
        );
        let mut document = self.as_of(table);
        document
            .recovered_compressed
            .clone_from(&self.recovered_compressed);
        // The bytes are the same, and so is what they name.
        document.named.clone_from(&self.named);
        // What reading the file found is still said of the file.
        document.repairs = RwLock::new(read(&self.repairs).clone());
        document.standing = supplement.map(|supplement| {
            Box::new(Standing {
                supplement,
                file: file.clone(),
            })
        });
        document
    }

    /// The objects this document stands with beside its file's, where it has any.
    #[must_use]
    pub fn supplement(&self) -> Option<&Arc<Supplement>> {
        self.standing.as_ref().map(|standing| &standing.supplement)
    }

    /// The file's own table, whatever this document stands with beside it.
    pub(super) fn table_of_the_file(&self) -> &XrefTable {
        self.standing
            .as_ref()
            .map_or(&self.xref, |standing| &standing.file)
    }

    /// What a cache keyed by this document's object numbers holds to know it again.
    #[must_use]
    pub fn identity(&self) -> DocumentIdentity {
        DocumentIdentity {
            bytes: self.bytes().clone(),
            supplement: self.supplement().cloned(),
        }
    }

    /// The supplement's object `number`, with the generation it is defined at.
    pub(super) fn supplied(&self, number: u32) -> Option<(u16, Object)> {
        let objects = &self.standing.as_ref()?.supplement.objects;
        objects
            .range(ObjectId::new(number, 0)..=ObjectId::new(number, u16::MAX))
            .next_back()
            .map(|(id, object)| (id.generation, object.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::{Dictionary, Name};
    use crate::write::incremental_update;

    fn file() -> Document {
        Document::open(bytes()).expect("the fixture opens")
    }

    fn bytes() -> Vec<u8> {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (number, body) in [
            (1, "<< /Type /Catalog /Pages 2 0 R >>"),
            (2, "<< /Type /Pages /Kids [] /Count 0 >>"),
        ] {
            offsets.push(out.len());
            out.extend_from_slice(format!("{number} 0 obj\n{body}\nendobj\n").as_bytes());
        }
        let table = out.len();
        out.extend_from_slice(b"xref\n0 3\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").as_bytes(),
        );
        out
    }

    fn supplement(objects: &[(u32, Object)]) -> Arc<Supplement> {
        Arc::new(Supplement::over(
            None,
            objects
                .iter()
                .map(|(number, object)| (ObjectId::new(*number, 0), object.clone()))
                .collect(),
        ))
    }

    /// §7.5.6: objects "added, replaced, or deleted" are read in place of the file's, and the
    /// document they were added beside reads what it read.
    #[test]
    fn a_supplement_is_read_as_an_update_is() {
        let file = file();
        let new = file.next_object_number();
        let mut catalog = Dictionary::new();
        catalog.insert(
            Name::new(&b"Pages"[..]),
            Object::Reference(ObjectId::new(2, 0)),
        );
        catalog.insert(
            Name::new(&b"New"[..]),
            Object::Reference(ObjectId::new(new, 0)),
        );
        let standing = file.supplemented(Some(supplement(&[
            (new, Object::Integer(7)),
            (1, Object::Dictionary(catalog)),
        ])));
        let read = |document: &Document| {
            let catalog = document.catalog().expect("a catalog");
            document.get_key(&catalog, "New")
        };
        assert_eq!(read(&standing), Object::Integer(7));
        assert_eq!(read(&file), Object::Null);
        assert_eq!(file.get(ObjectId::new(new, 0)), Object::Null);
        // The next object's number is past what was supplied, and another supplement stands on
        // the file and not on this one.
        assert_eq!(standing.next_object_number(), new.saturating_add(1));
        let alone = standing.supplemented(None);
        assert_eq!(alone.next_object_number(), new);
        assert_eq!(read(&alone), Object::Null);
    }

    /// An update of a document that stands with a supplement writes the supplement, and what the
    /// update itself replaces is replaced.
    #[test]
    fn an_update_writes_the_supplement() {
        let file = file();
        let new = file.next_object_number();
        let standing = file.supplemented(Some(supplement(&[
            (new, Object::Integer(7)),
            (new.saturating_add(1), Object::Integer(8)),
        ])));
        let changed = BTreeMap::from([(ObjectId::new(new, 0), Object::Integer(9))]);
        let written = incremental_update(&standing, &changed).expect("it is written");
        assert!(written.starts_with(&bytes()));
        let reread = Document::open(written).expect("it opens");
        assert_eq!(reread.get(ObjectId::new(new, 0)), Object::Integer(9));
        assert_eq!(
            reread.get(ObjectId::new(new.saturating_add(1), 0)),
            Object::Integer(8)
        );
    }

    /// A cache filled from one document is not another's, though they share their bytes.
    #[test]
    fn a_document_and_the_file_it_stands_on_are_two() {
        let file = file();
        let one = supplement(&[(3, Object::Integer(7))]);
        let standing = file.supplemented(Some(Arc::clone(&one)));
        assert!(file.identity().is(&file));
        assert!(!file.identity().is(&standing));
        assert!(!standing.identity().is(&file));
        assert!(standing.identity().is(&file.supplemented(Some(one))));
    }
}
