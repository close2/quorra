//! Fuzzes what a person does to an open document: a note's thread deleted, an annotation moved and
//! resized, the result saved, and the form submitted.
//!
//! The other whole-document targets read a file; this one asks the readings an edit starts, over
//! the entries a file wrote for it — Table 172's `/IRT` and `/Popup`, the coordinates of Tables 178
//! to 185, and the names and values §12.7.6.2 sends. Each follows references the file chose, so each
//! can be asked to follow them for ever (review 3170's C12 to C15; ADRs 9536, 9538 and 9539).
//!
//! **What it asserts.** That every call returns, and that a save it is given reopens: §7.5.6's update
//! is written by this tree, so a file it cannot open again is this tree's defect and not the input's.

#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use pdf_model::Pages;
use pdf_model::action::{Action, SubmitForm};
use pdf_model::submission::compose;
use pdf_model::view::ViewState;
use pdf_syntax::{Document, Object, ObjectId};

/// Inputs past this are refused before opening, for `page`'s reason: the worth of this target is in
/// how many object graphs it tries.
const MAX_INPUT: usize = 256 * 1024;

/// The most annotations of page one, beside the last, that are each deleted and moved; a page of
/// more says nothing new for each execution.
const MOST_ANNOTATIONS: usize = 8;

/// Table 239's action over every field, once as an FDF and once under Table 240's bit 6, `XFDF`:
/// the two formats that nest a field's name.
static SUBMISSIONS: LazyLock<Vec<SubmitForm>> = LazyLock::new(|| {
    [0, 32]
        .into_iter()
        .filter_map(|flags| {
            let holder = Document::open(
                format!(
                    "%PDF-2.0\n1 0 obj\n<< /Type /Catalog >>\nendobj\n2 0 obj\n<< /S /SubmitForm \
                     /F << /FS /URL /F (https://example.invalid/) >> /Flags {flags} >>\nendobj\n\
                     trailer\n<< /Root 1 0 R /Size 3 >>\n"
                )
                .into_bytes(),
            )
            .ok()?;
            let read = pdf_model::action::read(&holder, &Object::Reference(ObjectId::new(2, 0)));
            read.into_iter().find_map(|action| match action {
                Action::SubmitForm(submit) => Some(submit),
                _ => None,
            })
        })
        .collect()
});

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT {
        return;
    }
    let Ok(document) = Document::open(data.to_vec()) else {
        return;
    };
    let opened = ViewState::of(&document);
    for submission in SUBMISSIONS.iter() {
        let _ = compose(&document, &opened, submission, None);
    }

    let Some(page) = Pages::new(&document).get(0) else {
        return;
    };
    let annotations = document.get_key(&page.dict, "Annots");
    let annotations: Vec<ObjectId> = annotations
        .as_array()
        .unwrap_or_default()
        .iter()
        .filter_map(Object::as_reference)
        .collect();
    let mut view = opened;
    // The last as well as the first: a thread is deleted from the note its replies name, which
    // `/Annots` may list after every one of them.
    for id in annotations
        .iter()
        .take(MOST_ANNOTATIONS)
        .chain(annotations.last())
        .copied()
    {
        let _ = view.removal(&document, id);
        let _ = view.move_annotation(&document, id, [10.0, -5.0]);
    }
    if let Some(last) = annotations.last() {
        let _ = view.remove_annotation(&document, *last);
    }
    if let Ok(written) = view.save(&document) {
        assert!(
            Document::open(written.bytes).is_ok(),
            "a save this tree wrote does not reopen"
        );
    }
});
