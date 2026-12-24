//! **An annotation whose only effect is its appearance, relocated by default** (ADR 6149).
//!
//! ISO 19005-2 section 6.3.1 and ISO 19005-4 section 6.3.1 forbid an annotation's subtype and offer
//! nothing to put in its place. ADR 1123's relocation keeps the producer's normal appearance on the
//! page it was on, under ISO 32000-2 §12.5.5's own matrix — the construction the owner ratified as
//! *clause-driven relocation of producer-written appearance streams* (ADR 1120). Where everything an
//! annotation gives a reader is that appearance, the relocation keeps everything the removal would
//! take, so it is the default where the operator answered nothing, and the row is met at no cost.
//!
//! The default is exactly the ratified construction and nothing more. **ADR 1123's appended-page
//! fallback is not taken by default**: it moves the marks off the page the producer put them on,
//! which is a loss of its own, so a population any of whose marks would take it keeps the loss.

use super::ArchivePlan;
use super::Decided;
use super::decision::{Decision, Loss};
use super::prepare::{ForbiddenAnnotations, Prepared, SUBTYPE_REQUIREMENTS};
use super::preserve::PLACEMENT_ON_PAGE;
use super::rewrite::Rewrite;
use pdf_syntax::Document;
use pdf_syntax::object::Object;

/// ISO 32000-2 Table 171's annotation types: the subtypes a reader has a handler for.
pub(super) const TABLE_171: [&str; 28] = [
    "Text",
    "Link",
    "FreeText",
    "Line",
    "Square",
    "Circle",
    "Polygon",
    "PolyLine",
    "Highlight",
    "Underline",
    "Squiggly",
    "StrikeOut",
    "Caret",
    "Stamp",
    "Ink",
    "Popup",
    "FileAttachment",
    "Sound",
    "Movie",
    "Screen",
    "Widget",
    "PrinterMark",
    "TrapNet",
    "Watermark",
    "3D",
    "Redact",
    "Projection",
    "RichMedia",
];

/// Table 166's entries that give a reader nothing beyond the normal appearance.
///
/// `/Type`, `/Subtype`, `/Rect` and `/AP` are the appearance and where §12.5.5 draws it; `/P`, `/NM`
/// and `/M` identify the annotation; `/F` is read by [`gives_only_its_appearance`]; `/Border` is
/// one of "the simple border and colour characteristics" §12.5.5 makes an appearance stream "an
/// alternative to". Every other key — `/Contents`'s text, an
/// `/OC` a reader switches, `/StructParent`'s structure, `/AF`'s files, `/CA` and `/BM`'s drawing,
/// Table 172's markup entries, Table 190's `/T`, `/A`, `/AA` and `/MK` — is something a reader
/// could be given, so its presence keeps the loss.
pub(super) const ONLY_THE_APPEARANCE: [&str; 9] = [
    "Type", "Subtype", "Rect", "AP", "P", "NM", "M", "F", "Border",
];

/// §12.5.3's Table 167 bits that change how or whether the appearance is drawn: `Invisible` (1),
/// `Hidden` (2), `NoZoom` (4), `NoRotate` (5), `NoView` (6) and `ToggleNoView` (9).
const DRAWING_FLAGS: i64 = 1 | 2 | 8 | 16 | 32 | 256;

/// Table 167's `Print` flag, bit 3.
const PRINT: i64 = 4;

/// Whether an annotation's only effect on a reader is its normal appearance (ADR 6149).
///
/// Four conditions, each from a clause:
/// - **its subtype has no behaviour of its own**: Table 167's Invisible flag says a subtype outside
///   Table 171 is rendered "using an appearance stream specified by its appearance dictionary, if
///   any", and a Screen (§12.5.6.18) plays media only through the `/A` and `/AA` entries Table 190
///   gives it. Every other subtype Table 171 names carries its own content (a sound, a movie, 3D
///   artwork, a file) or its own handler;
/// - **it states no entry but [`ONLY_THE_APPEARANCE`]'s**;
/// - **its appearance is one stream**: Table 170's `/N` alone, a stream rather than a dictionary of
///   states, so no `/AS` or `/R` and `/D` a reader's pointer selects;
/// - **its flags draw that stream on screen and on paper, at the page's own scale**: Print set and
///   none of [`DRAWING_FLAGS`], so the content stream it moves into draws it the same way.
pub(super) fn gives_only_its_appearance(document: &Document, annotation: &Object) -> bool {
    let Some(dict) = annotation.as_dict() else {
        return false;
    };
    let Some(subtype) = document
        .get_key(dict, "Subtype")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
    else {
        return false;
    };
    if subtype != b"Screen" && TABLE_171.iter().any(|known| known.as_bytes() == subtype) {
        return false;
    }
    if dict
        .iter()
        .any(|(key, _)| !ONLY_THE_APPEARANCE.iter().any(|kept| key == kept))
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
    let flags = document.get_key(dict, "F").as_integral().unwrap_or(0);
    flags & PRINT != 0 && flags & DRAWING_FLAGS == 0
}

/// Whether the section 6.3.1 removal's marks are relocated though no operator asked for it.
///
/// Where nobody answered the site: no `preserve` row at any of [`SUBTYPE_REQUIREMENTS`], and the
/// loss admitted at none of them — an authorisation is the operator's answer, and the removal it authorised
/// is what it gets. And where every annotation the removal takes gives only its appearance: one
/// that gives more keeps the loss, and since one removal takes the whole population
/// (`doc/adr/2051` section 4), so does the row.
pub(super) fn applies(
    plan: &ArchivePlan,
    document: &Document,
    removals: Option<&ForbiddenAnnotations>,
) -> bool {
    let answered = plan
        .authorised_at_any(&SUBTYPE_REQUIREMENTS)
        .grants(Loss::ForbiddenAnnotation)
        || plan
            .preservations
            .iter()
            .any(|preservation| SUBTYPE_REQUIREMENTS.contains(&preservation.site.as_str()));
    let Some(removals) = removals else {
        return false;
    };
    !answered
        && !removals.removed.is_empty()
        && removals.at.len() == removals.removed.len()
        && removals
            .removed
            .iter()
            .all(|removed| gives_only_its_appearance(document, &document.get(removed.at)))
}

/// The section 6.3.1 rows met at no cost where the default relocated every mark the removal took.
///
/// The removal is the same rewrite either way, and the report's preserved rows still name each
/// relocated appearance; what changes is that nothing a reader had is gone, so the row is
/// [`Decision::Mechanical`] rather than a loss to authorise. A row the operator answered is never
/// rewritten here: [`applies`] declined it before anything was composed.
pub(super) fn met_by_the_relocation(
    decided: &mut [Decided],
    plan: &ArchivePlan,
    prepared: &Prepared,
) {
    if plan
        .preservations
        .iter()
        .any(|preservation| SUBTYPE_REQUIREMENTS.contains(&preservation.site.as_str()))
    {
        return;
    }
    let Ok(composed) = &prepared.preserved else {
        return;
    };
    let relocated = composed
        .carried
        .iter()
        .any(|row| SUBTYPE_REQUIREMENTS.contains(&row.site) && row.placement == PLACEMENT_ON_PAGE);
    if !relocated {
        return;
    }
    for row in decided
        .iter_mut()
        .filter(|row| SUBTYPE_REQUIREMENTS.contains(&row.requirement))
    {
        if let Decision::Unauthorised {
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
            ..
        } = row.decision
        {
            row.decision = Decision::Mechanical(Rewrite::ForbiddenAnnotationRemoved);
        }
    }
}
