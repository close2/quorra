//! The approved corrections to ISO 19005, as an input to the table rather than a footnote.
//!
//! # Why a validator must read these
//!
//! An erratum is not commentary on the standard; it is a correction *to* it, approved by the
//! committee that wrote it. So the corrected text is what a requirement means, and a validator
//! implementing the published sentence where a correction exists is implementing a sentence its
//! own authors have withdrawn. `CLAUDE.md` principle 5 makes the specification the only source
//! of truth, and an approved erratum is part of that specification.
//!
//! This is also why the errata are read *before* another implementation is consulted: several of
//! the disagreements a corpus produces are not readings at all, but one side having the
//! correction and the other not.
//!
//! # Where they come from, and what is not here
//!
//! The PDF Association records corrections at <https://pdf-issues.pdfa.org/> and tracks them as
//! issues in `pdf-association/pdf-issues`. **Only the entries labelled `ISO approved` are
//! errata**; the rest are questions, some of them open, and this table carries none of those —
//! an open question is not a correction, and treating it as one would be adopting a proposal.
//!
//! **Errata are published for ISO 19005-4:2020 alone.** The site states no errata pages for
//! parts 1, 2 and 3 and directs a reader to the Technical Notes instead, so a part 2 row is
//! amended by nothing here.
//!
//! **That pointer is followed rather than noted.** PDF Association `TechNote 0010`, which
//! clarifies parts 1 to 3, is held, and `doc/third-party-data.md` says where it came from and on
//! what terms. It is **not** an erratum and
//! does not belong here: it changes no text, which is what every entry below does. It has its own
//! module, [`crate::clarification`], and ADR 0931 argues why the two are different inputs rather
//! than one.
//!
//! # What an erratum does to a row
//!
//! Two things, and the second is why this is a table rather than a comment. It **changes what a
//! row means**, which the row's own predicate has to reflect; and it **is cited in the report**,
//! so that a person checking a verdict against their own copy of the standard is told why the
//! two differ. A verdict that silently applied a correction the reader cannot see would be as
//! opaque as one that ignored it.

use crate::requirement::Requirement;

/// One approved correction, as this crate cites it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Erratum {
    /// The issue number in `pdf-association/pdf-issues`, which is how it is looked up.
    pub issue: u32,
    /// Which standard it corrects.
    pub standard: &'static str,
    /// What the correction does, in one sentence of this crate's own words.
    pub change: &'static str,
}

/// Every approved erratum that bears on a row of the table, by requirement identifier.
///
/// Reviewable against the tracker in one reading, which is the point of keeping it in one place
/// rather than scattering the notes through six tranche files.
static ERRATA: &[(&str, Erratum)] = &[
    (
        "graphics/halftone-transfer-function-only-where-required",
        Erratum {
            issue: 314,
            standard: "ISO 19005-4:2020",
            change: "the provision is removed from PDF/A-4 altogether — the PDF/A and PDF/X \
                     working groups agreed to drop it from part 4 and leave PDF/X-6 as it was — \
                     so no PDF/A-4 target is held to it",
        },
    ),
    // Issue 123 corrects section 6.7.3 twice, and reaches every part 4 row that reads the
    // schema: the namespace for all four, and the conformance property's prefix for the three
    // that judge it. Part 2's rows print `http` and `pdfaid` already, so none of them is here.
    (
        "metadata/identification-part-number-four",
        Erratum {
            issue: 123,
            standard: "ISO 19005-4:2020",
            change: "Table 2 states the conformance property with a `pdfa` prefix where the \
                     subclause requires `pdfaid`, and states the namespace with an `https` \
                     scheme where it should be `http`; both are errors the working group agreed \
                     require fixing, with a note that an implementation may accept `https` as \
                     well",
        },
    ),
    (
        "metadata/identification-states-no-flavour",
        Erratum {
            issue: 123,
            standard: "ISO 19005-4:2020",
            change: "Table 2 states the conformance property with a `pdfa` prefix where the \
                     subclause requires `pdfaid`, and states the namespace with an `https` \
                     scheme where it should be `http`; both are errors the working group agreed \
                     require fixing, with a note that an implementation may accept `https` as \
                     well",
        },
    ),
    (
        "metadata/identification-declares-flavour-e",
        Erratum {
            issue: 123,
            standard: "ISO 19005-4:2020",
            change: "Table 2 states the conformance property with a `pdfa` prefix where the \
                     subclause requires `pdfaid`, and states the namespace with an `https` \
                     scheme where it should be `http`; both are errors the working group agreed \
                     require fixing, with a note that an implementation may accept `https` as \
                     well",
        },
    ),
    (
        "metadata/identification-declares-flavour-f",
        Erratum {
            issue: 123,
            standard: "ISO 19005-4:2020",
            change: "Table 2 states the conformance property with a `pdfa` prefix where the \
                     subclause requires `pdfaid`, and states the namespace with an `https` \
                     scheme where it should be `http`; both are errors the working group agreed \
                     require fixing, with a note that an implementation may accept `https` as \
                     well",
        },
    ),
    (
        "metadata/identification-revision-year",
        Erratum {
            issue: 253,
            standard: "ISO 19005-4:2020",
            change: "the requirement is reworded to make the value the four-digit publication \
                     year of that specific revision of the document, and the working group \
                     reconfirmed that the property is required and is 2020 for the current one",
        },
    ),
];

/// A sentence a verdict carries because of how it was reached: the erratum it applied is still
/// unsettled where it is decided, or the row took something on the file's own word. Printed beside
/// the row a document *exercised* it on.
///
/// Not an [`Erratum`], and not carried in the erratum table [`amending`] reads: that table names
/// a row once and the report prints it under every failure of the row, whereas a note is owed by
/// a *document* — only where the file reached the part of the rule the unsettled erratum decides,
/// and then whether the row was met or failed, since a pass under the applied reading is as much
/// the erratum's verdict as a failure is. A predicate states it through [`crate::Findings::note`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// The issue number in `pdf-association/pdf-issues` the note is about, where it is about one.
    pub issue: Option<u32>,
    /// The note, in one sentence a person reads beside the verdict.
    pub says: &'static str,
}

impl Note {
    /// What a report prints before [`Self::says`].
    #[must_use]
    pub fn label(&self) -> String {
        self.issue.map_or_else(
            || "note".to_owned(),
            |issue| format!("note on erratum #{issue}"),
        )
    }
}

/// An embedded file's declaration of part 1, said wherever one is met: both lists of admitted
/// parts include it, and this crate holds no file to it (`doc/questions/A17`), so the row neither
/// fails such a file nor has judged it (ADR 9657).
pub const EMBEDDED_PART_ONE: Note = Note {
    issue: None,
    says: "an embedded file declares part 1 of ISO 19005, which this row admits and this \
           validator does not check, so its conformance is taken on its declaration",
};

/// Erratum #77's direction, said wherever a font's `CIDFont` and `CMap` supplements differ.
///
/// The owner's answer to `doc/questions/Q1043` (`A1043`): the errata page publishes the correction
/// and this crate applies it (ADR 3582), and the PDF/A TWG has since declined to carry it into the
/// dated revision and parked it for a white paper, so a verdict that turned on the direction says
/// which direction it applied and that the question is open there (ADR 3605).
pub const SUPPLEMENT_DIRECTION: Note = Note {
    issue: Some(77),
    says: "this font's CIDFont and CMap state different supplements, so the comparison's \
           direction decides this row: it applies CIDFontSupplement <= CMapSupplement as the \
           ISO 19005-4 errata page publishes erratum #77 for 6.2.10.3.1 (pdf-association/\
           pdf-issues #77, read into ISO 19005-2 6.2.11.3.1; ADR 3582), while the PDF/A TWG \
           decided on 2023-12-11 not to carry the change into the dated revision and on \
           2024-02-16 parked it pending a white paper, so a validator reading the printed \
           clause (>=) may judge this font the other way",
};

/// The approved correction bearing on one requirement, if there is one.
#[must_use]
pub fn amending(id: &str) -> Option<Erratum> {
    ERRATA
        .iter()
        .find(|(row, _)| *row == id)
        .map(|(_, erratum)| *erratum)
}

/// Every erratum in the table, for a caller that wants to list them.
pub fn all() -> impl Iterator<Item = (&'static str, Erratum)> {
    ERRATA.iter().copied()
}

/// Whether an erratum removes this requirement from a part altogether.
///
/// The one shape that cannot be left to a predicate: a rule the committee has *withdrawn* from a
/// part must not bind that part's targets at all, because a predicate that ran and passed would
/// still be counted among the requirements checked — overstating what the verdict covers.
#[must_use]
pub fn withdrawn_from_part_four(requirement: &Requirement) -> bool {
    amending(requirement.id).is_some_and(|erratum| erratum.issue == 314)
}

#[cfg(test)]
mod tests {
    use super::{ERRATA, all, amending};
    use crate::table;

    /// Every erratum here corrects ISO 19005-4:2020, so a row it names that binds no part 4
    /// target is one it cannot amend — the module's own sentence that part 2 has no errata.
    #[test]
    fn every_erratum_names_a_row_that_binds_part_four() {
        use crate::{Flavour, Target};
        for (id, erratum) in all() {
            let row = table::requirements()
                .find(|requirement| requirement.id == id)
                .expect("the row above holds every name");
            assert!(
                [Flavour::Plain, Flavour::E, Flavour::F]
                    .iter()
                    .any(|flavour| row.binds(Target::Four(*flavour))),
                "erratum #{} corrects {} and names {id}, which binds no part 4 target",
                erratum.issue,
                erratum.standard
            );
        }
    }

    /// An erratum naming a row that does not exist is a table that has drifted.
    #[test]
    fn every_erratum_names_a_requirement_that_exists() {
        for (id, erratum) in all() {
            assert!(
                table::requirements().any(|requirement| requirement.id == id),
                "erratum #{} names {id}, which is not a requirement",
                erratum.issue
            );
        }
    }

    #[test]
    fn an_erratum_is_found_by_the_identifier_it_names() {
        for (id, erratum) in ERRATA {
            assert_eq!(amending(id).map(|found| found.issue), Some(erratum.issue));
        }
        assert_eq!(amending("nothing/at/all"), None);
    }
}
