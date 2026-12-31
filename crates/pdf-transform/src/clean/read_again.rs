//! The finished copy opened and looked through, before a person is told that it is clean.
//!
//! What is asked is asked of the file and not of what the writer meant: how many ends it has
//! (ISO 32000-2 §7.5.6), whether each object in it is one something leads to, and whether what a
//! person ticked away is in any of them, wherever it stands.

use pdf_model::submission::is_markup;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};
use pdf_syntax::serialize::MAX_CLOSURE_DEPTH;

use super::{Left, Without, joined, layers, traces};

/// What a copy was found to hold.
pub(super) struct Found {
    /// What was to go and did not.
    pub(super) left: Vec<Left>,
    /// How many files are inside (§7.11.4), each as it was put there.
    pub(super) files: usize,
}

/// Looks through `copy` for what was to go.
pub(super) fn look(copy: &Document, without: Without) -> Found {
    let mut left = Vec::new();
    let ends = copy.xref().section_offsets().len();
    if ends > 1 {
        left.push(Left::EarlierStates(ends.saturating_sub(1)));
    }
    let starts = ["Root", "Info", "Encrypt"]
        .iter()
        .filter_map(|key| copy.trailer().get(key).cloned())
        .collect();
    let (mut notes, mut files) = (0usize, 0usize);
    let reached = traces::reached(copy, starts, |_, object| {
        each_dictionary(object, 0, &mut |dict| {
            // §12.5.2's two required entries: a note that no page lists is one all the same.
            if is_markup(copy, dict) && copy.get_key(dict, "Rect").as_array().is_some() {
                notes = notes.saturating_add(1);
            }
            if copy.get_key(dict, "EF").as_dict().is_some() {
                files = files.saturating_add(1);
            }
        });
        None
    });
    // The carriers of §7.5.7 and §7.5.8 are the file's own form, and nothing refers to them.
    let loose = copy
        .xref()
        .object_numbers()
        .map(|number| copy.defined_id(number))
        .filter(|id| !reached.contains(id))
        .filter(|id| match copy.get(*id) {
            Object::Null => false,
            Object::Stream(stream) => !copy
                .get_key(&stream.dict, "Type")
                .as_name()
                .is_some_and(|kind| *kind == "ObjStm" || *kind == "XRef"),
            _ => true,
        })
        .count();
    if loose > 0 {
        left.push(Left::Loose(loose));
    }
    if without.notes && notes > 0 {
        left.push(Left::Notes(notes));
    }
    if without.notes_and_fields {
        let still = joined::still(copy);
        if still > 0 {
            left.push(Left::NotesAndFields(still));
        }
    }
    if without.hidden_layers {
        let hidden = layers::still(copy);
        if hidden > 0 {
            left.push(Left::HiddenLayers(hidden));
        }
    }
    if let Some(root) = copy.trailer().get("Root").and_then(Object::as_reference) {
        let still = traces::without(copy, root, without.who_and_when);
        let places = still
            .changed
            .len()
            .saturating_add(usize::from(still.information.is_some()));
        if places > 0 {
            left.push(Left::Traces(places));
        }
    }
    Found { left, files }
}

/// Every dictionary written in `value`, a stream's own among them.
fn each_dictionary(value: &Object, depth: usize, found: &mut impl FnMut(&Dictionary)) {
    if depth >= MAX_CLOSURE_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    let inside = match value {
        Object::Array(items) => {
            for item in items.iter() {
                each_dictionary(item, deeper, found);
            }
            return;
        }
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        _ => return,
    };
    found(inside);
    for (_, item) in inside.iter() {
        each_dictionary(item, deeper, found);
    }
}
