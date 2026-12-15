//! Where the rest of the PDF world tolerates what a failed requirement reports: the annotation
//! both of this tree's conformance readers carry, PDF/A's in `pdf-archive` and PDF/UA's in
//! [`crate::pdfua`] (ADRs 7509, 7598).
//!
//! **This is evidence about the ecosystem, and it is never a reading of the standard.** A finding
//! that carries a [`Tolerance`] is still a finding, and a verdict reads it exactly as it reads one
//! that carries none. What the annotation adds is the other fact a caller needs to triage a
//! failure: that a later edition of the base standard admits what the part forbids, that
//! assistive technology presents it, or that another validator passes it. `doc/questions/A2355`'s
//! amendment rules out the other shape, a warning that weakens the verdict.
//!
//! The types are here, below both readers, because PDF/UA's reading is in this crate and
//! `pdf-archive` is above it; they name nothing of either standard. Each reader keeps its own
//! constants beside the check that sets them.

/// One fact about the PDF world that tolerates what a finding reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    /// A standard of the PDF family, other than the one the verdict is about, admits it — the
    /// clause, as cited.
    Standard(&'static str),
    /// Assistive technology presents the content regardless — what was observed, and where it is
    /// recorded.
    AssistiveTechnology(&'static str),
    /// Another validator passes it.
    Validator {
        /// The validator, as it names itself.
        name: &'static str,
        /// Why it passes, and where that is recorded.
        because: &'static str,
    },
}

impl Evidence {
    /// A stable word for the kind of evidence, for a report's machine-readable form.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Standard(_) => "standard",
            Self::AssistiveTechnology(_) => "assistive-technology",
            Self::Validator { .. } => "validator",
        }
    }

    /// The evidence in one phrase a person reads.
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            Self::Standard(clause) => (*clause).to_owned(),
            Self::AssistiveTechnology(observed) => format!("assistive technology: {observed}"),
            Self::Validator { name, because } => format!("{name} passes it: {because}"),
        }
    }
}

/// The ecosystem's tolerance of one finding's departure, with its evidence and its argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tolerance {
    /// What is tolerated, in one sentence of this tree's own words.
    pub tolerated: &'static str,
    /// The facts that tolerate it, each one evidence about the ecosystem.
    pub evidence: &'static [Evidence],
    /// The record that argued the annotation onto this arm of the check.
    pub argued_in: &'static str,
}
