//! What a script's change leaves of the record a realm holds of the document.
//!
//! A change is made in two records: the realm's own, as the script runs, and the copy the host's
//! side of the worker holds for the triggers still waiting behind it. Both are made here, so that
//! a waiting script reads what the script before it would have read back (ADR 9953).

use std::collections::HashMap;

use pdf_model::form::Choice;
use pdf_model::view::{
    AnnotationChange, AnnotationState, DocumentState, FieldState, Property, ScriptEdit,
};

/// Makes in `field` the change `edit` states of it: a value, a property or a choice. Any other
/// edit is no field's own and changes nothing here.
pub fn change_field(field: &mut FieldState, edit: &ScriptEdit) {
    match edit {
        ScriptEdit::Value { value, .. } => field.value.clone_from(value),
        ScriptEdit::Property {
            property: Property::Options(options),
            ..
        } => {
            field.selected = moved(&field.options, &field.selected, options);
            field.options.clone_from(options);
        }
        ScriptEdit::Property {
            widget, property, ..
        } => field.apply(*widget, property),
        ScriptEdit::Choose { indices, .. } => {
            // §12.7.5.4's `/V` is the selected item's text, and the reference's `value` of a field
            // with several is the first.
            field.value = indices
                .iter()
                .find_map(|index| option_at(&field.options, *index))
                .map_or_else(String::new, |option| option.label.clone());
            field.selected.clone_from(indices);
        }
        _ => {}
    }
}

/// Makes in `annotation` one change of it.
pub fn change_annotation(annotation: &mut AnnotationState, change: &AnnotationChange) {
    match change {
        AnnotationChange::Hidden(hidden) => annotation.hidden = *hidden,
        AnnotationChange::PopupOpen(open) => annotation.popup_open = Some(*open),
        AnnotationChange::Contents(text) => annotation.contents.clone_from(text),
    }
}

/// Makes in `document` every change `edits` state of an annotation or an optional content group,
/// in their order.
pub fn change_document(document: &mut DocumentState, edits: &[ScriptEdit]) {
    // Gathered by object first, so that a run over every annotation costs one pass of the list
    // rather than a search of it per change.
    let mut annotations: HashMap<(u32, u16), Vec<&AnnotationChange>> = HashMap::new();
    let mut layers: HashMap<(u32, u16), bool> = HashMap::new();
    for edit in edits {
        match edit {
            ScriptEdit::Annotation {
                number,
                generation,
                change,
            } => annotations
                .entry((*number, *generation))
                .or_default()
                .push(change),
            ScriptEdit::Layer {
                number,
                generation,
                on,
            } => {
                layers.insert((*number, *generation), *on);
            }
            _ => {}
        }
    }
    if !annotations.is_empty() {
        for held in &mut document.annotations {
            let made = annotations.get(&(held.number, held.generation));
            for change in made.into_iter().flatten() {
                change_annotation(held, change);
            }
        }
    }
    if !layers.is_empty() {
        for held in &mut document.layers {
            if let Some(on) = layers.get(&(held.number, held.generation)) {
                held.on = *on;
            }
        }
    }
}

/// Where the options `selected` names in `before` stand in `after`, each at the first place its
/// text has there: §12.7.5.4's `/V` names what is selected by its text. One no longer there is
/// left out.
fn moved(before: &[Choice], selected: &[u32], after: &[Choice]) -> Vec<u32> {
    // Each label's first place, found once: a search of the list per selected label was the
    // options squared inside one call (ADR 9129).
    let mut first_place: HashMap<&str, u32> = HashMap::with_capacity(after.len());
    for (index, option) in (0_u32..).zip(after) {
        first_place.entry(option.label.as_str()).or_insert(index);
    }
    selected
        .iter()
        .filter_map(|index| option_at(before, *index))
        .filter_map(|option| first_place.get(option.label.as_str()).copied())
        .collect()
}

/// The option an index names, where it names one.
fn option_at(options: &[Choice], index: u32) -> Option<&Choice> {
    options.get(usize::try_from(index).ok()?)
}
