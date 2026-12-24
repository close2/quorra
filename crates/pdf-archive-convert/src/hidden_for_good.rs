//! **A hidden annotation nothing can show, removed at no cost** (ADR 6200).
//!
//! ISO 19005-2 and ISO 19005-4 section 6.3.2 forbid the Hidden flag, and ADR 1234 answers that by
//! removing the annotation, a loss to authorise: an annotation somebody hid can be shown again,
//! and showing it is something a reader could be given. ISO 32000-2 §12.5.3's Table 167 says what a
//! set Hidden flag does — "Do not render the annotation or allow it to interact with the user,
//! regardless of its annotation type or whether an annotation handler is available" — so while the
//! flag stays set the annotation gives a reader nothing at all. Two things in a file can clear it:
//! §12.6.4.11's hide action, and a script (§12.6.4.17's JavaScript action, or an XFA form's own).
//! Where the source holds neither, nothing in the output can, because a conversion adds no action;
//! and where the annotation states nothing a reader could be given in another way, its removal
//! takes nothing, and the row is met at no cost (ADR 6150's reading).

use super::Decided;
use super::decision::Decision;
use super::prepare::{HiddenAnnotations, Prepared};
use super::relocated_by_default::ONLY_THE_APPEARANCE;
use super::rewrite::Rewrite;
use pdf_syntax::Document;
use pdf_syntax::object::Object;

/// The requirement this file answers.
pub(super) const SITE: &str = "annotations/printable-and-visible";

/// Table 167's `Hidden` flag, bit 2.
const HIDDEN: i64 = 2;

/// An entry a subtype requires that states only the geometry its appearance draws: ISO 32000-2
/// Table 178's `/L`, a `Line`'s two end points. §12.5.5 makes the appearance stream decide over
/// it, so it gives a reader nothing the appearance does not.
const GEOMETRY: [(&[u8], &str); 1] = [(b"Line", "L")];

/// How deep a direct object's nesting is followed when looking for an action, beyond which the
/// file is read as one that may hold one.
const DEPTH: usize = 64;

/// Whether an annotation gives a reader nothing while its Hidden flag is set: the flag is set, it
/// states no entry but [`ONLY_THE_APPEARANCE`]'s and its subtype's [`GEOMETRY`], and its appearance
/// is Table 170's `/N` alone, one stream.
fn shows_nothing(document: &Document, annotation: &Object) -> bool {
    let Some(dict) = annotation.as_dict() else {
        return false;
    };
    let subtype = document.get_key(dict, "Subtype");
    let subtype: &[u8] = subtype.as_name().map_or(&[], |name| name.as_bytes());
    let geometry = |key: &pdf_syntax::object::Name| {
        GEOMETRY
            .iter()
            .any(|(of, entry)| *of == subtype && key == entry)
    };
    if dict
        .iter()
        .any(|(key, _)| !ONLY_THE_APPEARANCE.iter().any(|kept| key == kept) && !geometry(key))
    {
        return false;
    }
    let appearances = document.get_key(dict, "AP");
    let Some(appearances) = appearances.as_dict() else {
        return false;
    };
    if appearances.iter().any(|(key, _)| key != &"N")
        || document.get_key(appearances, "N").as_stream().is_none()
    {
        return false;
    }
    document.get_key(dict, "F").as_integral().unwrap_or(0) & HIDDEN != 0
}

/// Whether nothing in the source can clear a Hidden flag: no object, at any nesting, is an action
/// of §12.6.4.11's `Hide` or §12.6.4.17's `JavaScript` type or states a `/JS`, and the interactive
/// form states no `/XFA`, whose scripts are Annex K's. A nesting past [`DEPTH`] answers no.
fn nothing_can_clear_it(document: &Document) -> bool {
    let xfa = document
        .catalog()
        .ok()
        .and_then(|catalog| {
            let form = document.get_key(&catalog, "AcroForm");
            form.as_dict()
                .map(|form| !document.get_key(form, "XFA").is_null())
        })
        .unwrap_or(false);
    !xfa && document.xref().object_numbers().all(|number| {
        let object = document.get(document.defined_id(number));
        !may_clear(document, &object, 0)
    })
}

/// Whether a direct object is, or holds, an action that may clear a Hidden flag.
///
/// An action's type is read through the reference that states it (ISO 32000-2 §7.3.10), and one
/// naming an object the file does not hold may be any type.
fn may_clear(document: &Document, object: &Object, depth: usize) -> bool {
    if depth > DEPTH {
        return true;
    }
    let dict = match object {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        Object::Array(items) => {
            return items
                .iter()
                .any(|item| may_clear(document, item, depth.saturating_add(1)));
        }
        _ => return false,
    };
    let may_be_either = match dict.get("S").map(|stated| document.resolve(stated)) {
        Some(Object::Name(name)) => matches!(name.as_bytes(), b"Hide" | b"JavaScript"),
        Some(Object::Null) => true,
        _ => false,
    };
    if may_be_either || dict.get("JS").is_some() {
        return true;
    }
    dict.iter()
        .any(|(_, value)| may_clear(document, value, depth.saturating_add(1)))
}

/// Whether the section 6.3.2 removal takes nothing: every annotation of the population stays, its
/// one failing bit meaning nothing, and none is kept at a cost (ADR 8621).
///
/// The decision and the page that states losses both read it (ADR 9553).
pub(super) fn removes_nothing(hidden: &HiddenAnnotations) -> bool {
    hidden.kept.is_none()
        && hidden.at.is_empty()
        && !hidden.permitted.is_empty()
        && !hidden.keeps_a_shape()
}

/// The section 6.3.2 row met at no cost where the removal takes nothing (ADR 8621).
///
/// Every annotation of the population states an `Invisible` bit ISO 32000-2 Table 167 gives no
/// meaning on its subtype, beside flags section 6.3.2 permits. Each stays on its page, drawn and
/// printed as its producer had it, with that bit clear, so nothing an operator could authorise or
/// refuse is lost, whatever the row was answered with.
pub(super) fn met_by_removing_nothing(decided: &mut [Decided], prepared: &Prepared) {
    if !prepared
        .hidden_annotations
        .as_ref()
        .is_ok_and(removes_nothing)
    {
        return;
    }
    for row in decided.iter_mut().filter(|row| row.requirement == SITE) {
        if let Decision::Authorised {
            rewrite: Rewrite::HiddenAnnotationRemoved,
            ..
        }
        | Decision::Unauthorised {
            rewrite: Rewrite::HiddenAnnotationRemoved,
            ..
        } = row.decision
        {
            row.decision = Decision::Mechanical(Rewrite::HiddenAnnotationRemoved);
        }
    }
}

/// The section 6.3.2 row met at no cost where every annotation the removal takes is hidden for good
/// and shows nothing.
///
/// Only where nobody answered the site: an operator's `preserve` row is the operator's answer, and
/// an authorised loss is already the decision the operator chose. Every annotation the removal
/// takes must pass, its popups included (a popup is a second annotation with text of its own), so
/// one removal of the whole population keeps the loss where any one does not.
pub(super) fn met_by_removing_nothing_shown(
    decided: &mut [Decided],
    plan: &super::ArchivePlan,
    document: &Document,
    prepared: &Prepared,
) {
    if plan
        .preservations
        .iter()
        .any(|preservation| preservation.site == SITE)
    {
        return;
    }
    let Ok(hidden) = &prepared.hidden_annotations else {
        return;
    };
    let shown_nothing = hidden.kept.is_none()
        && !hidden.keeps_a_shape()
        && !hidden.removed.is_empty()
        && hidden.at.len() == hidden.removed.len()
        && hidden
            .removed
            .iter()
            .all(|removed| shows_nothing(document, &document.get(removed.at)));
    if !shown_nothing || !nothing_can_clear_it(document) {
        return;
    }
    for row in decided.iter_mut().filter(|row| row.requirement == SITE) {
        if let Decision::Unauthorised {
            rewrite: Rewrite::HiddenAnnotationRemoved,
            ..
        } = row.decision
        {
            row.decision = Decision::Mechanical(Rewrite::HiddenAnnotationRemoved);
        }
    }
}
