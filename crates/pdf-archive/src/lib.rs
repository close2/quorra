//! Deciding whether a document conforms to a stated part and level of ISO 19005 (PDF/A).
//!
//! # What this crate is
//!
//! A **reader**, over the parsers, colour engine, font loader and structure tree this project
//! already has. It adds no reader of its own, and that is the design rather than an economy: a
//! PDF/A requirement is a question asked of `pdf-syntax` and `pdf-model`, and one that needed a
//! new reader would be a gap in *those* crates rather than a feature here.
//!
//! Its product is a [`Report`] — a verdict, and beside it the list of requirements the verdict
//! is a verdict *over*. `doc/rfc/0006` argues that this half of PDF/A is the larger part of the
//! value and nearly all of the reusable work; `doc/pdf-a-conversion-limits.md` is what a
//! converter built on top of it would have to tell a user.
//!
//! # Provenance, and one rule about quotation
//!
//! Every requirement cites its clause in ISO 19005-2:2011 or ISO 19005-4:2020, read first-hand
//! from the copies `doc/questions/A16` records the owner buying. **Those copies are licensed to
//! a single reader, so nothing in this crate quotes them**: a requirement's `asks` field is
//! this crate's own sentence and the clause number is how a reader reaches the standard's.
//! ISO 32000-2 is quoted normally where a rule turns on its words, because `doc/md/` carries it
//! and `tools/conformance` can check the quotation.
//!
//! Parts 1 and 3 are not targets. `CLAUDE.md` principle 5 does not permit implementing a
//! requirement from somebody else's reading of a text this project does not have, and
//! `doc/questions/A17` settles those two: part 1 never, part 3 not bought.
//!
//! # The rule that shapes the output
//!
//! A requirement this crate does not check is **named in the verdict**, with its reason. See
//! [`report`] for why that is the crate's one unbreakable rule.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod clarification;
pub mod coverage;
pub mod editions;
pub mod errata;
pub mod examination;
pub mod finding;
pub mod iso_8601;
pub mod json;
pub mod pages_held;
pub mod reach;
pub mod repairs;
pub mod report;
pub mod requirement;
pub mod survey;
pub mod table;
pub mod target;
pub mod tolerance;
pub mod type1_sections;
pub mod unjudged;
pub mod version_survey;
#[cfg(test)]
mod whole_read;
pub mod withdrawal;

use pdf_syntax::{Document, Object, ObjectId};

pub use crate::type1_sections::{Type1Sections, type1_portions, type1_sections};

pub use crate::clarification::Clarification;
pub use crate::coverage::{
    Binding, Carried, Ground, Reading, Sentence, Subclause, frontier, readings, subclauses,
};
pub use crate::editions::{Earlier, SHIFTS, Shift, shift_of};
pub use crate::errata::{Erratum, Note};
pub use crate::examination::Examination;
pub use crate::finding::{Finding, Findings, MAX_NAMED, MAX_PLACE_NAME_BYTES, Named, Where};
pub use crate::pages_held::NoPageHeld;
pub use crate::reach::{
    Arrival, CutEntry, Entry, Exempt, Limit, Reach, names_stated_in, stands_in_unnamed,
};
pub use crate::report::{Judgement, Outcome, Report, Verdict};
pub use crate::requirement::{Applies, Check, Clauses, Requirement};
pub use crate::table::document_level::optional_content_groups;
pub use crate::table::document_level::{standard_structure_element, standard_structure_type};
pub use crate::table::fonts::{
    Table124Row, cid_fonts_above_their_cmaps, cmap_is_predefined,
    direct_cid_fonts_stating_a_cid_to_gid_map_not_permitted,
    direct_cid_fonts_stating_no_cid_to_gid_map, direct_fonts_stating_no_font_type,
    fonts_naming_an_undefined_cmap, owes_a_cid_to_gid_map, program_read_repaired,
    program_stopping_short, program_stream_stopping_short, program_unparsed, table_124_rows,
    type3_encoding,
};
pub use crate::table::graphics::{
    Beside, CmykProfileUse, IccTagShortfall, blend_mode_defined, cmyk_profile_uses,
    icc_profile_component_count, icc_tag_shortfall, icc_version_tag_shortfall,
    icc_written_in_the_1998_edition, reference_xobjects, same_parameter,
};
pub use crate::table::interaction::{
    ActionHolder, ActionSite, AdditionalActions, ExtraAppearances, ForbiddenFlags,
    ForbiddenSubtype, MissingAppearance, VisibleWidget, action_admitted, action_entry_admitted,
    action_sites, additional_actions_admitted, annotation_subtype_permitted, annotation_trigger,
    annotations_of_a_forbidden_subtype, annotations_outside_the_engineering_flavour,
    annotations_the_flags_forbid, annotations_with_extra_appearance_states,
    annotations_without_an_appearance, file_attachments_outside_their_flavour, flags_permitted,
    flags_permitting, states_an_appearance, visible_widgets,
};
pub use crate::table::metadata::{
    ContainerField, IncompleteAction, MisusedProperty, PacketFault, REQUIRED_PREFIXES,
    UndescribedField, UndescribedProperty, UndescribedSchema, dates_stated,
    extension_container_fields, incomplete_history_entries, incomplete_schema_descriptions,
    metadata_streams, packet_faults, predefined_structure_type,
    properties_outside_their_description, properties_outside_their_schema, undescribed_fields,
    undescribed_schemas, unqualified,
};
pub use crate::target::{Flavour, Level, Part, Target};
pub use crate::tolerance::{Evidence, Tolerance};
pub use crate::unjudged::{Unjudged, unjudged};
pub use crate::withdrawal::{Reaches, Subject, subjects};

/// Holds one document to one target, and reports what it found.
///
/// Every requirement [`table::requirements`] yields that binds the target is judged, in table
/// order, and the ones that do not bind it are absent rather than passed — an inapplicable
/// requirement is not a met one, and a report that conflated them would overstate what it had
/// established.
#[must_use]
pub fn check(document: &Document, target: Target) -> Report {
    // One examination for the whole report, so that the content walk thirteen requirements need
    // happens once rather than thirteen times. `examination` says what that was worth.
    let examination = Examination::new(document, target);
    let judgements = table::binding(target)
        .map(|requirement| judge(&examination, requirement))
        .collect();
    // After the rows, which read what they judge: a cut is recorded when a reading makes it.
    let cuts = repairs::cuts_at_the_value(document);
    Report {
        target,
        judgements,
        cuts,
    }
}

/// The object that holds the value `value` names, where `value` is a reference: what a place, a set
/// of visited objects or a comparison of two names is told by.
///
/// ISO 32000-2 §7.3.10 lets an object consist solely of a reference to another, so two names for one
/// object are equal only once both are followed ([`Document::place_of`], ADR 10388). The checks walk
/// the file's objects by number, and a finding they place at an object has to be the object a row
/// reached from an entry names.
pub(crate) fn named(document: &Document, value: &Object) -> Option<ObjectId> {
    value.as_reference().map(|id| document.place_of(id).0)
}

/// Every page of `document`, `None` where the tree counts one it does not hold, each with the number
/// of the object that holds its dictionary where a `/Kids` entry names a link to it (ADR 10388).
///
/// One walk of the tree rather than one lookup for each page (ADR 1953).
pub(crate) fn every_page(document: &Document) -> impl Iterator<Item = Option<pdf_model::Page>> {
    pdf_model::Pages::new(document)
        .every()
        .into_iter()
        .map(|page| {
            page.map(|mut page| {
                page.id = page.id.map(|named| document.place_of(named).0);
                page
            })
        })
}

/// One requirement, applied.
fn judge(examination: &Examination<'_>, requirement: &Requirement) -> Judgement {
    let target = examination.target;
    let (outcome, named, withdrawn, noted) = match requirement.check {
        Check::Unchecked(why) => (Outcome::Unchecked(why), Named::default(), 0, Vec::new()),
        Check::Processor(why) => (Outcome::Processor(why), Named::default(), 0, Vec::new()),
        Check::OutsideValidation(why) => (
            Outcome::OutsideValidation(why),
            Named::default(),
            0,
            Vec::new(),
        ),
        Check::Implemented(predicate) => {
            let mut findings = Findings::default();
            predicate(examination, &mut findings);
            // ISO 19005-2 section 6.2.2 and ISO 19005-4 section 6.2.2, last sentence: a named
            // resource the associated content stream never references is not used for rendering
            // and is outside this requirement's population, unless the part's own carve-out
            // keeps the clause. `reach::exemption_narrows` reads the two carve-outs; the
            // predicate is run a second time rather than filtered afterwards, because a report
            // holds a prefix of what a predicate found and a filter over a prefix cannot say
            // what the whole of it was. It runs again only where the row has already failed, at
            // a place that names an object, and the document has an exempt object at all — so a
            // document with none, which is most of them, pays one walk and no second predicate.
            // `Findings::named_an_object` carries the measurement that makes the second of those
            // three tests worth making.
            let mut withdrawn = 0;
            if !findings.met()
                && findings.named_an_object()
                && reach::exemption_narrows(requirement.clauses, target)
                && !examination.exempt().is_empty()
            {
                let mut narrowed = Findings::exempting(examination.exempt().shared());
                predicate(examination, &mut narrowed);
                withdrawn = findings.seen().saturating_sub(narrowed.seen());
                findings = narrowed;
            }
            let noted = findings.notes().to_vec();
            if findings.met() {
                (Outcome::Met, Named::default(), withdrawn, noted)
            } else {
                (
                    Outcome::Failed {
                        places: findings.kept().to_vec(),
                        total: findings.seen(),
                    },
                    findings.named().clone(),
                    withdrawn,
                    noted,
                )
            }
        }
    };
    Judgement {
        id: requirement.id,
        amended_by: errata::amending(requirement.id),
        clarified_by: clarification::clarifying(requirement.id, target.part()),
        // A requirement only reaches here if `binds` said the target's part states it, so the
        // citation is always present; the fallback names the bug rather than panicking.
        citation: requirement
            .clauses
            .citation(target)
            .unwrap_or_else(|| "no clause for this part".to_owned()),
        asks: requirement.asks,
        outcome,
        named,
        withdrawn,
        noted,
    }
}
