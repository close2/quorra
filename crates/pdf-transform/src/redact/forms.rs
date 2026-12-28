//! A form drawn more than once that a region meets differently, ISO 32000-2 §8.10.1 and
//! §12.5.6.23 (ADR 1363).
//!
//! A form `XObject` is one stream, and each `Do` draws all of it under its own transform. Where a
//! region meets two placements differently, the edit each asks of the stream is different, and no
//! single stream both removes what the region covers at one placement and keeps what it does not
//! cover at the other: written one way, it either leaves "traces of the specified content" at the
//! first placement or removes content the annotation did not identify at the second.
//!
//! So each placement is given the stream it asks for. A walk of the page records, for every
//! placement of every form that is an object, the edited stream it asked for or that it asked for
//! nothing; a form whose placements disagree is **split** ([`split`]), and the next walk writes
//! each placement's own ([`super::placements`]). A placement the region missed keeps drawing the producer's form under the
//! producer's name. An edited placement draws a **copy** — a form with the producer's dictionary
//! and the placement's own edited stream — named by a fresh resource entry its enclosing stream's
//! resources gain, and its `Do`'s operand is rewritten to that name; two placements asking for the
//! same edit share one copy. Where no placement was missed, the first edit takes the form's own
//! place, replaced or copied exactly as a form drawn once is, so the producer's stream is not left
//! in the file behind the copies.
//!
//! Inlining the edited content at each `Do` would state the same marks, but a form is also its
//! `/BBox` clip, its `/Group`, and its own resources' names, and restating those inline is a
//! rewrite of structure the producer chose; a copy keeps every entry the producer wrote and changes
//! only the stream, which is the whole of what differs. The number of copies is the number of
//! distinct edits the region asks of the form on one page, bounded by [`MAX_COPIES`]: a form a page
//! draws a hundred times is copied only as often as the region cuts it differently, and a page
//! asking for more is refused by name rather than grown without bound (principle 3).

use std::collections::{HashMap, HashSet};

use pdf_syntax::object::{Dictionary, Name, ObjectId};

use super::{AddedForms, AddedImages, AddedMasks, Entered, FormEdit, Overrides, Walk};

/// The most copies of forms one page's redaction writes before the page is refused, and as many of
/// images and of shadings.
///
/// Each copy is a whole content stream, so the bound is on the output's growth: a form placed on
/// a lattice that the region cuts at every placement differently would otherwise write one stream
/// per placement. Sixty-four is far above what a page asks for in practice — two placements met
/// differently is the case the construction exists for — and a page over it is refused by name.
pub(super) const MAX_COPIES: usize = 64;

/// How one placement of a split form is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Slot {
    /// Under the producer's own name: the form unedited where the region missed this placement,
    /// or the form's own place taking this placement's edit.
    Original,
    /// The given copy of the form, named by a resource entry of its own.
    Copy(usize),
}

/// What one placement asked of a form: the edited stream, and what its names stand for. Two of one
/// stream are not one edit where a name in it stands for two things.
#[derive(Clone, PartialEq)]
pub(super) struct Asked {
    content: Vec<u8>,
    states: Vec<(Vec<u8>, Dictionary)>,
    forms: AddedForms,
    images: AddedImages,
    overrides: Overrides,
    masks: AddedMasks,
}

impl Asked {
    /// What `edit` asks.
    pub(super) fn of(edit: &FormEdit) -> Self {
        Self {
            content: edit.content.clone(),
            states: edit.states.clone(),
            forms: edit.forms.clone(),
            images: edit.images.clone(),
            overrides: edit.overrides.clone(),
            masks: edit.masks.clone(),
        }
    }
}

/// How a placement is written that asked for the `index`th of its object's distinct edits, in the
/// order first asked, or for none. The first takes the object's own place where no placement was
/// missed, so that the producer's is not left in the file behind the copies.
pub(super) fn slot(index: Option<usize>, missed: bool) -> Slot {
    match index {
        Some(index) if missed || index > 0 => Slot::Copy(index),
        _ => Slot::Original,
    }
}

/// Holds one page's copies of `what` to [`MAX_COPIES`].
///
/// # Errors
///
/// The refusal by name past it.
pub(super) fn within_bound(copies: usize, what: &str) -> Result<(), String> {
    if copies <= MAX_COPIES {
        return Ok(());
    }
    Err(format!(
        "§8.10.1: the region meets the placements of this page's {what} in more different ways than \
         this build's bound of {MAX_COPIES} copies; the page is refused rather than grown without \
         bound"
    ))
}

/// Which forms a walk found drawn more than once and met differently, and how each of their
/// placements is written — an empty map where every form's placements agree. A form in `unread` is
/// drawn by a stream no walk enters as well, which is a placement the region missed.
///
/// # Errors
///
/// A refusal by name where the copies would pass [`MAX_COPIES`].
pub(super) fn split<T: PartialEq>(
    outcomes: &[(ObjectId, Option<T>)],
    unread: &HashSet<ObjectId>,
) -> Result<HashMap<ObjectId, Vec<Slot>>, String> {
    let mut by_form: HashMap<ObjectId, Vec<Option<&T>>> = HashMap::new();
    for (id, outcome) in outcomes {
        by_form.entry(*id).or_default().push(outcome.as_ref());
    }
    let mut out = HashMap::new();
    let mut copies = 0usize;
    for (id, placements) in by_form {
        let missed = unread.contains(&id) || placements.iter().any(Option::is_none);
        // The edits in the order first asked for.
        let mut edits: Vec<&T> = Vec::new();
        let mut indices: Vec<Option<usize>> = Vec::with_capacity(placements.len());
        for placement in placements {
            let Some(edit) = placement else {
                indices.push(None);
                continue;
            };
            let known = edits.iter().position(|known| *known == edit);
            if known.is_none() {
                edits.push(edit);
                let named = edits.len().saturating_sub(usize::from(!missed));
                within_bound(copies.saturating_add(named), "forms")?;
            }
            indices.push(known.or(edits.len().checked_sub(1)));
        }
        if edits.is_empty() || (edits.len() < 2 && !missed) {
            continue;
        }
        copies = copies.saturating_add(edits.len());
        let slots = indices.into_iter().map(|index| slot(index, missed));
        out.insert(id, slots.collect());
    }
    Ok(out)
}

impl Walk<'_> {
    /// Writes one placement of a split form the way [`split`] decided: nothing where it is the
    /// producer's form unedited, the form's own place where it takes that, and otherwise a copy
    /// under a fresh name with the `Do` rewritten to draw it.
    pub(super) fn place_split(
        &mut self,
        id: ObjectId,
        edit: Option<FormEdit>,
        (entered, reached_from): (Entered, usize),
    ) {
        let reached = self.placements.entry(id).or_insert(0);
        let at = *reached;
        *reached = reached.saturating_add(1);
        let slots = self.plan.forms.get(&id);
        let slot = slots.and_then(|slots| slots.get(at)).copied();
        // Where the plan is not this walk's own, its notes give another and the page is walked
        // again, so a placement that does not fit it is written any way at all.
        let (Some(slot), Some(mut edit)) = (slot, edit) else {
            return;
        };
        let Slot::Copy(copy) = slot else {
            self.record_form_edit(edit, reached_from);
            return;
        };
        edit.private = true;
        edit.placement_copy = true;
        let index = if let Some(index) = self.copies.get(&(id, copy)).copied() {
            index
        } else {
            self.form_edits.push(edit);
            let index = self.form_edits.len().saturating_sub(1);
            self.copies.insert((id, copy), index);
            index
        };
        self.name_copy(entered, index);
        // The sequences this placement's walk reached are in the copy's stream.
        for reached in self.reached.iter_mut().skip(reached_from) {
            if reached.stream == Some(id) && reached.copy.is_none() {
                reached.copy = Some(index);
            }
        }
    }

    /// Names a placement's copy in the enclosing stream: a `Do` is given a fresh `/XObject` entry
    /// naming the copy, and a soft mask's `gs` a fresh `/ExtGState` entry restating the producer's
    /// graphics state with the mask's group the copy (§11.6.5.1's `/G`); the operator's operand is
    /// rewritten to the new name either way.
    fn name_copy(&mut self, entered: Entered, index: usize) {
        let (category, prefix, start, end, operator) = match entered {
            Entered::Drawn { name_start, do_end } => {
                ("XObject", "RedactForm", name_start, do_end, "Do")
            }
            Entered::MaskGroup { name_start, gs_end } => {
                ("ExtGState", "RedactMask", name_start, gs_end, "gs")
            }
        };
        let name = self.fresh_name(category, prefix);
        let mut replacement = b"/".to_vec();
        replacement.extend_from_slice(&name);
        replacement.push(b' ');
        replacement.extend_from_slice(operator.as_bytes());
        self.edits.push((start, end, replacement));
        match entered {
            Entered::Drawn { .. } => self.added_forms.push((name, index)),
            Entered::MaskGroup { .. } => {
                let state = self
                    .current_state
                    .clone()
                    .unwrap_or(pdf_syntax::Object::Null);
                self.added_masks.push((name, state, index));
            }
        }
    }

    /// A resource name the running stream's `category` does not already hold and no earlier copy
    /// in it was given.
    fn fresh_name(&self, category: &str, prefix: &str) -> Vec<u8> {
        let taken = self.document.get_key(&self.resources, category);
        let taken = taken.as_dict();
        let mut ordinal = self
            .added_forms
            .len()
            .saturating_add(self.added_masks.len())
            .saturating_add(1);
        loop {
            let candidate = format!("{prefix}{ordinal}").into_bytes();
            let used = taken
                .is_some_and(|dict| dict.get_by_name(&Name::new(candidate.as_slice())).is_some())
                || self.added_forms.iter().any(|(name, _)| *name == candidate)
                || self
                    .added_masks
                    .iter()
                    .any(|(name, _, _)| *name == candidate);
            if !used {
                return candidate;
            }
            ordinal = ordinal.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(number: u32) -> ObjectId {
        ObjectId {
            number,
            generation: 0,
        }
    }

    /// Placements that all ask for the same thing split nothing.
    #[test]
    fn agreeing_placements_are_not_split() {
        let edit = Some(b"a".to_vec());
        let outcomes = vec![(form(5), edit.clone()), (form(5), edit), (form(6), None)];
        assert!(
            split(&outcomes, &HashSet::new())
                .expect("within the bound")
                .is_empty()
        );
    }

    /// A placement the region missed keeps the form's own place, so every edited placement is a
    /// copy — the producer's stream is still what the missed one draws.
    #[test]
    fn a_missed_placement_keeps_the_form_and_the_edited_ones_are_copies() {
        let outcomes = vec![
            (form(5), Some(b"a".to_vec())),
            (form(5), None),
            (form(5), Some(b"a".to_vec())),
        ];
        let slots = split(&outcomes, &HashSet::new()).expect("within the bound");
        assert_eq!(
            slots.get(&form(5)).map(Vec::as_slice),
            Some([Slot::Copy(0), Slot::Original, Slot::Copy(0)].as_slice())
        );
    }

    /// Where every placement is edited, the first edit takes the form's own place.
    #[test]
    fn with_no_placement_missed_the_first_edit_takes_the_form_s_place() {
        let outcomes = vec![
            (form(5), Some(b"a".to_vec())),
            (form(5), Some(b"b".to_vec())),
        ];
        let slots = split(&outcomes, &HashSet::new()).expect("within the bound");
        assert_eq!(
            slots.get(&form(5)).map(Vec::as_slice),
            Some([Slot::Original, Slot::Copy(1)].as_slice())
        );
    }

    /// More distinct edits than the bound refuse the page by name.
    #[test]
    fn more_copies_than_the_bound_are_refused() {
        let outcomes: Vec<(ObjectId, Option<Vec<u8>>)> = (0..=MAX_COPIES)
            .map(|index| (form(5), Some(index.to_le_bytes().to_vec())))
            .chain(std::iter::once((form(5), None)))
            .collect();
        let refusal = split(&outcomes, &HashSet::new()).expect_err("over the bound");
        assert!(refusal.contains("bound"), "{refusal}");
    }
}
