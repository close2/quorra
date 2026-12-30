//! The notes on the pages, taken out: every annotation ISO 32000-2 §12.5.6.2 calls a markup
//! annotation, with the replies and the windows that belong to it.
//!
//! The taking out is [`ViewState::remove_annotation`]'s, the one a person's own *Delete* uses, so
//! the structure tree lets go of a note here as it does there. What that cannot name — a note
//! written directly in a page's list, a window whose note is gone — is then left out of the list.

use pdf_model::Pages;
use pdf_model::submission::is_markup;
use pdf_model::view::ViewState;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::Changed;
use crate::Refusal;

/// `document` without its notes, and how many there were.
///
/// # Errors
///
/// [`Refusal::Assembly`], where the pages cannot be written without them.
pub(super) fn without(document: &Document) -> Result<(Document, usize), Refusal> {
    let mut view = ViewState::of(document);
    let mut many = 0usize;
    for page in Pages::new(document).every().iter().flatten() {
        for entry in listed(document, &page.dict) {
            if !is_note(document, &entry) {
                continue;
            }
            // The window a note opens in is the note's, and nobody counts it beside the note.
            if let Some(annotation) = document.resolve(&entry).as_dict()
                && !is_window(document, annotation)
            {
                many = many.saturating_add(1);
            }
            // A reply goes with what it answers, so it may be gone already; and what cannot be
            // removed by name is left out of the page's list below.
            if let Object::Reference(id) = entry
                && !view.is_removed(id)
            {
                let _ = view.remove_annotation(document, id);
            }
        }
    }
    // Taking notes away names nothing new in the trailer.
    let (changed, _) = view
        .changed_objects(document)
        .map_err(|error| Refusal::Assembly(error.to_string()))?;
    let document = super::with(document, changed);
    let rest = off_the_lists(&document);
    Ok((super::with(&document, rest), many))
}

/// The entries of a page's `/Annots`, as they are written.
pub(super) fn listed(document: &Document, page: &Dictionary) -> Vec<Object> {
    document
        .get_key(page, "Annots")
        .as_array()
        .map_or_default(<[Object]>::to_vec)
}

/// Whether an entry of `/Annots` is a note, or the window of one (§12.5.6.14).
pub(super) fn is_note(document: &Document, entry: &Object) -> bool {
    document.resolve(entry).as_dict().is_some_and(|annotation| {
        is_markup(document, annotation) || is_window(document, annotation)
    })
}

/// Whether an annotation is the window a note opens in.
fn is_window(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| *subtype == "Popup")
}

/// Every page whose list still names a note, with a list that does not.
fn off_the_lists(document: &Document) -> Changed {
    let mut changed = Changed::new();
    let mut put = |id: ObjectId, list: Vec<Object>, page: &Dictionary| {
        let mut page = page.clone();
        page.insert(Name::new(&b"Annots"[..]), Object::Array(list.into()));
        changed.insert(id, Object::Dictionary(page));
    };
    for page in Pages::new(document).every().iter().flatten() {
        let Some(id) = page.id else {
            continue;
        };
        let stated = document.get(id);
        let Some(dict) = stated.as_dict() else {
            continue;
        };
        let list = listed(document, dict);
        let kept: Vec<Object> = list
            .iter()
            .filter(|entry| !is_note(document, entry))
            .cloned()
            .collect();
        if kept.len() < list.len() {
            put(id, kept, dict);
        }
    }
    changed
}
