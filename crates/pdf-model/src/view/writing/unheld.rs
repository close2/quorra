//! What a save would leave out of what a person did: the one question every save answers before it
//! hands a byte over (ADR 10338).
//!
//! The writers under [`ViewState::write_edits`] each put their part of the log into one set of
//! objects, and one that finds no place for its part has more than once gone on without it. A
//! save's unsaved mark then came off over work the file did not hold. So the objects are read
//! back, as ISO 32000-2 §7.5.6 has a reader of the saved file read them — the most recent copy of
//! each, over the file's — and asked for each mark by the way a reader reaches it: from its page's
//! `/Annots` (§12.5.2), or from the catalog's `/EmbeddedFiles` (§7.7.4).
//!
//! **The objects and not the bytes.** They are what every form of save is made of, before a copy
//! numbers them afresh or a cipher runs over them, so one question serves all of them, needs no
//! password and parses nothing. That each object is in the bytes is the writer's own to say: an
//! update writes the set it is given, and a copy refuses to lack one (ADR 10327).
//!
//! **A field's value is not asked for here.** The reader's side of that question is the writer's
//! own expression over again, and a wrong answer would keep a person from saving anything at all.
//! `crates/viewer-core/tests/every_edit_is_saved.rs` reads values back from the bytes instead.

use std::collections::BTreeSet;

use pdf_syntax::{Document, Object, ObjectId};

use super::{FilingHome, Update, ViewState};
use crate::attachment::filing::Tree;

impl ViewState {
    /// Every edit of this state's that `update` over `document` does not hold where a reader would
    /// look for it, as a person knows it.
    ///
    /// Asks only what the log holds: a page's `/Annots` for each mark put on it or taken off it,
    /// whether a mark of the file's own that was moved, resized, retyped or answered anew is
    /// written at all, and the name tree of embedded files once where one was attached or taken
    /// out. What such a mark is written with is not asked, for the reason the module gives of a
    /// field's value: only the writer's own expression answers it (ADR 10365).
    pub(super) fn unheld(&self, document: &Document, update: &Update) -> Vec<String> {
        let listed = |page: ObjectId, annotation: ObjectId| {
            let Some(page) = update.current(page) else {
                return false;
            };
            let entries = match page.get("Annots") {
                Some(Object::Reference(id)) => update.current_object(*id),
                Some(direct) => direct.clone(),
                None => return false,
            };
            entries.as_array().is_some_and(|entries| {
                entries.iter().any(|entry| {
                    entry
                        .as_reference()
                        .is_some_and(|entry| document.same_object(entry, annotation))
                })
            })
        };
        // What is on a page a person took out went with it.
        let gone = self.pages_taken_out(document);
        let mut lost: Vec<ObjectId> = self
            .added
            .iter()
            .filter(|added| !gone.contains(&added.page))
            .filter(|added| {
                !listed(added.page, added.id)
                    || update
                        .current(added.id)
                        .is_none_or(|dict| dict.get("Subtype") != added.dict.get("Subtype"))
            })
            .map(|added| added.id)
            .collect();
        lost.extend(self.files_out_of_the_tree(document, update));
        let mut said = self.shown_as(document, &lost);
        said.extend(
            self.removed
                .iter()
                .filter(|(annotation, page)| !gone.contains(page) && listed(**page, **annotation))
                .map(|(annotation, _)| {
                    format!(
                        "the deletion of annotation {} {}",
                        annotation.number, annotation.generation
                    )
                }),
        );
        let gone_with_a_page = self.marks_taken_out(document, &gone);
        let changed: BTreeSet<ObjectId> = self
            .moved
            .keys()
            .chain(self.regrouped.keys())
            .chain(self.recoloured.keys())
            .chain(self.retyped.keys())
            .copied()
            .filter(|annotation| {
                !self.removed.contains_key(annotation) && !gone_with_a_page.contains(annotation)
            })
            .filter(|annotation| !update.writes(*annotation))
            .collect();
        said.extend(changed.into_iter().map(|annotation| {
            format!(
                "the change to annotation {} {}",
                annotation.number, annotation.generation
            )
        }));
        said.extend(self.files_still_in_the_tree(document, update));
        said
    }

    /// The name of every file taken out of the document that the name tree still names: more often
    /// than the file's own entries less those taken out, and those attached since, account for.
    fn files_still_in_the_tree(&self, document: &Document, update: &Update) -> Vec<String> {
        if self.unfiled.is_empty() {
            return Vec::new();
        }
        // Counted, since a damaged file may state one key twice and a person take out one of the two.
        let count = |tree: Option<&Tree>, key: &Vec<u8>| {
            tree.map_or(0, |tree| {
                tree.entries.iter().filter(|(one, _)| one == key).count()
            })
        };
        // not a repair: a document with no catalog has no tree, and no file was taken out of it.
        let read = document
            .catalog()
            .ok()
            .map(|catalog| Tree::read(document, &catalog, &|id| document.get(id)));
        let saved = saved_tree(document, update);
        let keys: BTreeSet<&Vec<u8>> = self.unfiled.iter().collect();
        keys.into_iter()
            .filter(|key| {
                let taken = self.unfiled.iter().filter(|one| one == key).count();
                let added = self
                    .filed
                    .iter()
                    .filter(|filed| matches!(filed.filing.home, FilingHome::Document))
                    .filter(|filed| filed.key == **key)
                    .count();
                count(saved.as_ref(), key)
                    > count(read.as_ref(), key)
                        .saturating_sub(taken)
                        .saturating_add(added)
            })
            .map(|key| {
                format!(
                    "the removal of the attached file {:?}",
                    pdf_syntax::text_string(key)
                )
            })
            .collect()
    }

    /// The specification of every file attached to the document itself that the name tree does not
    /// name; one on a page is its annotation's to hold.
    fn files_out_of_the_tree(&self, document: &Document, update: &Update) -> Vec<ObjectId> {
        let attached: Vec<_> = self
            .filed
            .iter()
            .filter(|filed| matches!(filed.filing.home, FilingHome::Document))
            .collect();
        if attached.is_empty() {
            return Vec::new();
        }
        let tree = saved_tree(document, update);
        attached
            .into_iter()
            .filter(|filed| !tree.as_ref().is_some_and(|tree| tree.holds(&filed.key)))
            .map(|filed| filed.specification)
            .collect()
    }
}

/// The document's name tree of embedded files as a reader of the saved file reads it.
fn saved_tree(document: &Document, update: &Update) -> Option<Tree> {
    let catalog = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference)
        .and_then(|root| update.current(root))
        // not a repair: the update's catalog where it writes one, else the file's; with neither there
        // is no tree to ask.
        .or_else(|| document.catalog().ok())?;
    Some(Tree::read(document, &catalog, &|id| update.stated(id)))
}

#[cfg(test)]
mod tests {
    use pdf_syntax::{Dictionary, Name, Object, ObjectId};

    use super::{Document, Update, ViewState};
    use crate::view::{Filing, FilingHome};

    /// One page with one text note.
    fn document() -> Document {
        Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
              2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
              3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Annots [4 0 R] >>\n\
              endobj\n4 0 obj\n<< /Type /Annot /Subtype /Text /Rect [1 1 9 9] >>\nendobj\n\
              trailer\n<< /Size 5 /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        )
        .expect("it opens")
    }

    /// A set of objects with nothing of the log in it lacks each edit, and each is named: a writer
    /// that found no place for its part is caught whichever it was.
    #[test]
    fn a_save_that_wrote_nothing_lacks_every_mark() {
        let document = document();
        let page = ObjectId::new(3, 0);
        let mut view = ViewState::of(&document);
        view.add_note(&document, page, [50.0, 50.0], "typed");
        view.remove_annotation(&document, ObjectId::new(4, 0))
            .expect("the note is on the page");
        view.attach(
            &document,
            Filing {
                bytes: b"kept".to_vec().into(),
                name: "ledger.txt".to_owned(),
                description: None,
                media_type: None,
                home: FilingHome::Document,
            },
        )
        .expect("it is attached");
        let mut update = Update::beside(&document, view.next_number(&document), None);
        let lost = view.unheld(&document, &update);
        for named in [
            "the Text annotation added to page 1",
            "the attached file \"ledger.txt\"",
            "the deletion of annotation 4 0",
        ] {
            assert!(lost.iter().any(|one| one == named), "{named}: {lost:?}");
        }

        // An annotation written over by something else is as lost as one that is not there.
        let mut over = Dictionary::new();
        over.insert(
            Name::new(&b"Annots"[..]),
            Object::Array(
                view.added
                    .iter()
                    .map(|added| Object::Reference(added.id))
                    .collect(),
            ),
        );
        update.put(page, Object::Dictionary(over));
        for added in &view.added {
            update.put(added.id, Object::Null);
        }
        let lost = view.unheld(&document, &update);
        assert!(
            lost.iter().any(|one| one.starts_with("the Text")),
            "{lost:?}"
        );
    }

    /// A mark of the file's own that was moved, and a file of its own that was taken out: a set
    /// that writes neither lacks both, and names them as the person knows them.
    #[test]
    fn a_save_that_wrote_nothing_lacks_a_move_and_a_removed_file() {
        let document = Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R \
              /Names << /EmbeddedFiles << /Names [(old.txt) 5 0 R] >> >> >>\nendobj\n\
              2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
              3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Annots [4 0 R] >>\n\
              endobj\n4 0 obj\n<< /Type /Annot /Subtype /Text /Rect [1 1 9 9] >>\nendobj\n\
              5 0 obj\n<< /Type /Filespec /F (old.txt) /UF (old.txt) /EF << /F 6 0 R >> >>\nendobj\n\
              6 0 obj\n<< /Length 3 >>\nstream\nold\nendstream\nendobj\n\
              trailer\n<< /Size 7 /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        )
        .expect("it opens");
        let mut view = ViewState::of(&document);
        view.move_annotation(&document, ObjectId::new(4, 0), [20.0, 20.0])
            .expect("the note is moved");
        view.detach(&document, "old.txt");
        let update = Update::beside(&document, view.next_number(&document), None);
        assert_eq!(
            view.unheld(&document, &update),
            [
                "the change to annotation 4 0",
                "the removal of the attached file \"old.txt\"",
            ]
        );
    }
}
