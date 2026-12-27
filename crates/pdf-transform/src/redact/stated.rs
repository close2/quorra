//! What a dictionary of the page states as numbers, read as the page's own interpreter reads it.
//!
//! The walk decides what the region covers from the boxes, matrices, decode maps and dashes the
//! file states, and the page is drawn from the same entries. Where the two read a malformed entry
//! differently, the cut lands on something the page does not show. An array's value means what its
//! place gives it, so nothing here closes the gap an element that is no number leaves (ADR 9988);
//! which of the two answers such an array gets — nothing past the gap, or nothing at all — is the
//! one the interpreter gives the same entry.

use pdf_render::Transform;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object};

use super::{ArrayElement, GraphicsState, Operand, matrix, narrow};

/// The numbers an array begins with, up to its first element that is no number.
pub(super) fn leading(document: &Document, dict: &Dictionary, key: &str) -> Vec<f64> {
    document
        .get_key(dict, key)
        .as_array()
        .map_or_default(|items| {
            items
                .iter()
                .map_while(|item| document.resolve(item).as_number())
                .collect()
        })
}

/// The rectangle those numbers are where they are four — a tiling pattern's `/BBox`, a shading's
/// and a font's.
pub(super) fn leading_box(document: &Document, dict: &Dictionary, key: &str) -> Option<[f32; 4]> {
    let corners = <[f64; 4]>::try_from(leading(document, dict, key)).ok()?;
    Some(corners.map(narrow))
}

/// A form's `/BBox` (Table 93): the first four elements, each in its place, or `None` where one of
/// them is no number. A corner past `f32`'s range is the farthest that type holds.
pub(super) fn form_box(document: &Document, dict: &Dictionary) -> Option<[f32; 4]> {
    let corners = in_place::<4>(document, dict, "BBox")?;
    Some(corners.map(|value| narrow(value).clamp(f32::MIN, f32::MAX)))
}

/// A form's `/Matrix` (Table 93): the first six elements, each in its place, or the identity.
pub(super) fn form_matrix(document: &Document, dict: &Dictionary) -> Transform {
    in_place::<6>(document, dict, "Matrix")
        .filter(|values| values.iter().all(|value| narrow(*value).is_finite()))
        .and_then(|values| matrix(&values))
        .unwrap_or(Transform::IDENTITY)
}

/// The first `N` elements of an array, or `None` where one of them is no number (ADR 9883).
fn in_place<const N: usize>(document: &Document, dict: &Dictionary, key: &str) -> Option<[f64; N]> {
    let entry = document.get_key(dict, key);
    let items = entry.as_array()?.get(..N)?;
    let mut values = [0.0; N];
    for (value, item) in values.iter_mut().zip(items) {
        *value = document.resolve(item).as_number()?;
    }
    Some(values)
}

impl GraphicsState {
    /// §8.4.3.6's dash pattern, from its elements and its phase, which is zero where none follows.
    ///
    /// An element or a phase that is no number states no pattern, and the one in force stays
    /// (ADR 3335). One with a negative entry, or whose entries are all zero, is the solid line.
    pub(super) fn state_dash(
        &mut self,
        elements: impl IntoIterator<Item = Option<f64>>,
        phase: Option<f64>,
    ) {
        let finite = |value: Option<f64>| value.filter(|value| narrow(*value).is_finite());
        let dashes: Option<Vec<f64>> = elements.into_iter().map(finite).collect();
        let (Some(dashes), Some(phase)) = (dashes, finite(phase)) else {
            return;
        };
        if dashes.iter().any(|dash| *dash < 0.0) || dashes.iter().all(|dash| *dash == 0.0) {
            self.dashes = Vec::new();
            self.dash_phase = 0.0;
        } else {
            self.dash_phase = phase;
            self.dashes = dashes;
        }
    }

    /// The `d` operator: the array nearest it and the operand nearest it after that array, which
    /// is where §7.8.2 has an operator's operands stand (ADR 3354).
    pub(super) fn dash_operator(&mut self, operands: &[(Operand, usize)]) {
        let Some((at, items)) = operands
            .iter()
            .enumerate()
            .rev()
            .find_map(|(at, (operand, _))| match operand {
                Operand::Array(items) => Some((at, items)),
                _ => None,
            })
        else {
            return;
        };
        let begin = items
            .iter()
            .rposition(|item| matches!(item, ArrayElement::Null))
            .map_or(0, |at| at.saturating_add(1));
        let elements = items.iter().skip(begin).map(|item| match item {
            ArrayElement::Number(value) => Some(*value),
            _ => None,
        });
        let phase = match operands.get(at.saturating_add(1)..).and_then(<[_]>::last) {
            None => Some(0.0),
            Some((Operand::Number(value), _)) => Some(*value),
            Some(_) => None,
        };
        self.state_dash(elements, phase);
    }

    /// Table 57's `/D`, the same pattern as "an array of the form [ dashArray dashPhase ]".
    pub(super) fn dash_entry(&mut self, document: &Document, dict: &Dictionary) {
        let entry = document.get_key(dict, "D");
        let Some([array, rest @ ..]) = entry.as_array() else {
            return;
        };
        let array = document.resolve(array);
        let Some(items) = array.as_array() else {
            return;
        };
        let number = |item: &Object| document.resolve(item).as_number();
        self.state_dash(
            items.iter().map(number),
            rest.first().map_or(Some(0.0), number),
        );
    }
}
