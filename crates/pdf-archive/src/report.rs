//! The verdict, and the discipline that makes it worth having.
//!
//! ISO 19005-2 section 6.6.4 and ISO 19005-4 section 6.7.3 both end their identification subclause
//! with the same warning: the `pdfaid` properties do not by themselves determine conformance, and
//! the actual determination is made against clause 5. So a file *claiming* to be PDF/A-4 and a file
//! *being* PDF/A-4 are different facts, and this report answers the second.
//!
//! # A pass is relative to a stated list
//!
//! `doc/questions/Q20` and `CLAUDE.md` principle 5 give this crate its one unbreakable rule:
//! **a requirement that was not checked is named in the verdict.** [`Verdict::Conforms`]
//! therefore does not mean "conforms"; it means "no requirement this crate checks was failed,
//! and here are the ones it did not check". A validator that omitted the second half would be
//! indistinguishable from one that had checked everything, which is the failure the rule exists
//! to prevent.

use core::fmt::Write as _;

use crate::finding::Finding;
use crate::target::Target;
use pdf_syntax::ObjectId;

/// What became of one requirement when the document was held to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Checked, and the document met it.
    Met,
    /// Checked, and the document did not — with the places, and whether the list is a prefix.
    Failed {
        /// Where it was not met, up to the bound `crate::finding::Findings` applies.
        places: Vec<Finding>,
        /// How many places in total, including any past that bound.
        total: usize,
    },
    /// Not checked, with the reason. `doc/questions/Q20`.
    Unchecked(&'static str),
    /// Binds a conforming processor rather than a conforming file, with the reason.
    ///
    /// Kept out of both `Met` and `Unchecked`: see [`crate::Check::Processor`].
    Processor(&'static str),
    /// Stated by the published clause, and placed outside validation by a clarification.
    ///
    /// Kept out of `Met`, `Unchecked` and `Processor` alike: see
    /// [`crate::Check::OutsideValidation`], and [`Judgement::clarified_by`] for where a reader
    /// is told which record put it here.
    OutsideValidation(&'static str),
}

/// One requirement's row in a report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgement {
    /// The requirement's stable identifier.
    pub id: &'static str,
    /// Its clause, as cited for the target that was asked for.
    pub citation: String,
    /// What it asks, in this crate's own words.
    pub asks: &'static str,
    /// The approved erratum that changes this requirement, where one exists.
    ///
    /// Printed beside the citation rather than folded into it, because a reader checking a
    /// verdict against their own copy of the standard has the *published* sentence in front of
    /// them and needs to be told which correction this crate applied.
    pub amended_by: Option<crate::errata::Erratum>,
    /// The published clarification that changes what this requirement asks of a validator.
    ///
    /// Beside the citation for [`Judgement::amended_by`]'s reason, and for one more: a
    /// clarification leaves the standard's text alone, so a reader who checked the clause and
    /// found the sentence intact would otherwise have no way to tell a reading from a defect.
    ///
    /// **Only where the resolution names the part this verdict is about.** Several rows state the
    /// same rule in both parts and carry a resolution that names one of them, and a record printed
    /// under the other part's verdict would read as that verdict's ground; see
    /// [`crate::clarification::clarifying`].
    pub clarified_by: Option<crate::clarification::Clarification>,
    /// What became of it.
    pub outcome: Outcome,
    /// Every distinct object a failed requirement's places named, past the places
    /// [`Outcome::Failed`] keeps as well as inside them; empty for any other outcome.
    pub named: crate::finding::Named,
    /// How many findings ISO 19005 section 6.2.2's exemption withdrew: places at objects reached
    /// only through a named resource entry no associated content stream references. Zero where
    /// the exemption does not narrow the requirement or reached nothing it found (ADR 3410).
    pub withdrawn: usize,
    /// Every note the document owed this row's verdict, met or failed: a reading the verdict
    /// applied that is still unsettled where it is decided, said only where the document reached
    /// it ([`crate::errata::Note`], ADR 3605).
    pub noted: Vec<crate::errata::Note>,
}

impl Judgement {
    /// Whether this is a failure every place of which the rest of the PDF world tolerates.
    ///
    /// **Not read by [`Report::verdict`]**: the requirement still failed, and the verdict stays
    /// the standard's (`doc/questions/A2355`). `false` for any outcome but a failure, for a failure
    /// with an unannotated place, and for one whose places are a prefix of what was found
    /// ([`crate::tolerance::wholly_tolerated`]). ADR 7509.
    #[must_use]
    pub fn tolerated(&self) -> bool {
        match &self.outcome {
            Outcome::Failed { places, total } => crate::tolerance::wholly_tolerated(places, *total),
            _ => false,
        }
    }

    /// This judgement as one of a copy of the document, `number_of` giving the number each object has
    /// there.
    ///
    /// **The places a person reads and the lists a repair reads are translated together**, by this
    /// function and no other: a number left as the document's names another object of the copy
    /// (ISO 32000-2 §7.3.10), and the repair is made to that one (ADR 10691).
    ///
    /// A place of an object the copy does not hold is in neither, and is not counted: there is nothing
    /// of it to repair, and without a number it would read as a place in a page or in the trailer.
    /// [`crate::Named::left_out`] names it. Where no other place is left the count stands, with none
    /// listed ([`Self::is_left_out`]).
    #[must_use]
    pub fn renumbered(&self, number_of: impl Fn(ObjectId) -> Option<ObjectId>) -> Self {
        let named = self.named.renumbered(&number_of);
        let outcome = match &self.outcome {
            Outcome::Failed { places, total } => {
                let held: Vec<Finding> = places
                    .iter()
                    .filter_map(|finding| finding.renumbered(&number_of))
                    .collect();
                let left_out = if named.is_left_out() {
                    0
                } else {
                    places.len().saturating_sub(held.len())
                };
                Outcome::Failed {
                    places: held,
                    total: total.saturating_sub(left_out),
                }
            }
            other => other.clone(),
        };
        Self {
            outcome,
            named,
            ..self.clone()
        }
    }

    /// Whether every place this requirement failed at was in an object that the copy judged does not
    /// hold, so that writing the copy is what met it.
    #[must_use]
    pub fn is_left_out(&self) -> bool {
        self.named.is_left_out()
    }
}

/// The answer to "does this document conform".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Every requirement this crate checked was met.
    ///
    /// **Read it with [`Report::unchecked`].** The name is deliberately not `Conformant`: this
    /// crate reports what it checked, and the difference between that and the standard's whole
    /// clause 6 is the report's second column rather than a rounding error.
    Conforms,
    /// At least one checked requirement was not met.
    Fails,
}

/// What holding one document to one target produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The target the document was held to.
    pub target: Target,
    /// Every requirement that binds the target, in table order, with its outcome.
    pub judgements: Vec<Judgement>,
    /// Where the reading stopped at one of the reader's own bounds (ADR 4393, ADR 4397).
    ///
    /// Not read by [`Report::verdict`]: a cut is not the file's departure, and the file may be
    /// valid. It says the verdict is over a reading that was not whole —
    /// [`crate::repairs::NOT_FULLY_READ`].
    pub cuts: Vec<pdf_syntax::Cut>,
}

impl Report {
    /// The verdict, which is `Fails` if any checked requirement was not met.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        if self
            .judgements
            .iter()
            .any(|judgement| matches!(judgement.outcome, Outcome::Failed { .. }))
        {
            Verdict::Fails
        } else {
            Verdict::Conforms
        }
    }

    /// The requirements that were not met.
    pub fn failures(&self) -> impl Iterator<Item = &Judgement> {
        self.judgements
            .iter()
            .filter(|judgement| matches!(judgement.outcome, Outcome::Failed { .. }))
    }

    /// How many findings every failed requirement made, together: what a caller converting in
    /// rounds holds to be falling.
    #[must_use]
    pub fn findings(&self) -> usize {
        self.judgements
            .iter()
            .filter_map(|judgement| match &judgement.outcome {
                Outcome::Failed { total, .. } => Some(*total),
                _ => None,
            })
            .fold(0, usize::saturating_add)
    }

    /// Whether a failed requirement named more objects or places than its [`crate::Named`] lists.
    #[must_use]
    pub fn names_more_than_it_lists(&self) -> bool {
        self.failures()
            .any(|judgement| judgement.named.is_a_prefix())
    }

    /// This report with each requirement's lists taken for the whole of what it named, for a
    /// caller that answers the places listed, checks what it wrote and answers the rest from that
    /// check. The outcomes and their totals are as they were.
    #[must_use]
    pub fn as_far_as_named(mut self) -> Self {
        for judgement in &mut self.judgements {
            judgement.named.take_as_whole();
        }
        self
    }

    /// The requirements this crate did not check, which every verdict has to be read against.
    pub fn unchecked(&self) -> impl Iterator<Item = &Judgement> {
        self.judgements
            .iter()
            .filter(|judgement| matches!(judgement.outcome, Outcome::Unchecked(_)))
    }

    /// The requirements that bind a processor rather than the document.
    ///
    /// Reported separately because they are neither met nor owed: no document can fail them.
    pub fn processor_obligations(&self) -> impl Iterator<Item = &Judgement> {
        self.judgements
            .iter()
            .filter(|judgement| matches!(judgement.outcome, Outcome::Processor(_)))
    }

    /// The requirements a clarification places outside validation.
    ///
    /// Reported, and never quietly dropped: the sentence is in the reader's copy of the
    /// standard, so a report that simply omitted the row would read as a validator that had
    /// forgotten a clause.
    pub fn outside_validation(&self) -> impl Iterator<Item = &Judgement> {
        self.judgements
            .iter()
            .filter(|judgement| matches!(judgement.outcome, Outcome::OutsideValidation(_)))
    }

    /// The requirements whose verdict carries a note, met or failed (ADR 3605).
    pub fn noted(&self) -> impl Iterator<Item = &Judgement> {
        self.judgements
            .iter()
            .filter(|judgement| !judgement.noted.is_empty())
    }

    /// How many of the binding requirements were actually checked.
    #[must_use]
    pub fn checked(&self) -> usize {
        self.judgements
            .iter()
            .filter(|judgement| {
                !matches!(
                    judgement.outcome,
                    Outcome::Unchecked(_) | Outcome::Processor(_) | Outcome::OutsideValidation(_)
                )
            })
            .count()
    }

    /// How many of the binding requirements are about the file: every one but those binding a
    /// processor and those a clarification placed outside validation.
    ///
    /// The denominator excludes what no document could fail, because a coverage figure that
    /// counted a processor's obligations — or a rule the committee has placed outside validation —
    /// against a file would understate itself.
    #[must_use]
    pub fn about_the_file(&self) -> usize {
        self.judgements
            .len()
            .saturating_sub(self.processor_obligations().count())
            .saturating_sub(self.outside_validation().count())
    }

    /// The report as text, for a person.
    ///
    /// The shape is fixed by the rule above: the verdict, then **how much of the target it is a
    /// verdict over**, then the failures with their places, then anything a clarification put
    /// outside validation, then the requirements that were not checked. The last section is
    /// never omitted, even when it is empty, because a reader who has learned to look for it
    /// must be able to see that it is empty rather than absent.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        let verdict = match self.verdict() {
            Verdict::Conforms => "conforms",
            Verdict::Fails => "does not conform",
        };
        let _ = writeln!(out, "{}: {verdict}", self.target);
        let about_the_file = self.about_the_file();
        let _ = writeln!(
            out,
            "  {} of {about_the_file} requirements about this file checked",
            self.checked()
        );
        let failures: Vec<&Judgement> = self.failures().collect();
        if !failures.is_empty() {
            let _ = writeln!(out, "\nfailed:");
            for judgement in failures {
                let Outcome::Failed { places, total } = &judgement.outcome else {
                    continue;
                };
                let _ = writeln!(
                    out,
                    "  {} ({}) — {}",
                    judgement.id, judgement.citation, judgement.asks
                );
                if let Some(erratum) = judgement.amended_by {
                    let _ = writeln!(
                        out,
                        "      as corrected by {} erratum #{}: {}",
                        erratum.standard, erratum.issue, erratum.change
                    );
                }
                if let Some(clarification) = judgement.clarified_by {
                    let _ = writeln!(
                        out,
                        "      as clarified by {} {} for {}: {}",
                        clarification.note,
                        clarification.item,
                        clarification.parts,
                        clarification.change
                    );
                }
                for note in &judgement.noted {
                    let _ = writeln!(out, "      {}: {}", note.label(), note.says);
                }
                for place in places {
                    let _ = writeln!(out, "      {}: {}", render_place(place), place.what);
                    if let Some(tolerance) = place.tolerated {
                        render_tolerance(&mut out, &tolerance);
                    }
                }
                if *total > places.len() {
                    let _ = writeln!(
                        out,
                        "      … and {} more",
                        total.saturating_sub(places.len())
                    );
                }
            }
        }
        self.render_met_with_notes(&mut out);
        self.render_cuts(&mut out);
        let obligations = self.processor_obligations().count();
        if obligations > 0 {
            let _ = writeln!(
                out,
                "  {obligations} further requirements bind a conforming processor rather than \
                 this file"
            );
        }
        for judgement in self.outside_validation() {
            let Outcome::OutsideValidation(why) = judgement.outcome else {
                continue;
            };
            let _ = writeln!(
                out,
                "\nstated by {} and not checked, because it is outside validation:\n  {} — {why}",
                judgement.citation, judgement.id
            );
            if let Some(clarification) = judgement.clarified_by {
                let _ = writeln!(
                    out,
                    "      {} {}, for {}: {}",
                    clarification.note,
                    clarification.item,
                    clarification.parts,
                    clarification.change
                );
            }
        }
        let unchecked: Vec<&Judgement> = self.unchecked().collect();
        let _ = writeln!(out, "\nnot checked ({}):", unchecked.len());
        for judgement in unchecked {
            let Outcome::Unchecked(why) = judgement.outcome else {
                continue;
            };
            let _ = writeln!(out, "  {} ({}) — {why}", judgement.id, judgement.citation);
        }
        out
    }
}

impl Report {
    /// The cuts, in a section of their own: where the reading the verdict judged was not whole.
    fn render_cuts(&self, out: &mut String) {
        if self.cuts.is_empty() {
            return;
        }
        let _ = writeln!(out, "\n{}:", crate::repairs::NOT_FULLY_READ);
        for cut in &self.cuts {
            let _ = writeln!(out, "  {}", cut_says(cut));
        }
    }

    /// The met rows whose verdict carries a note, in a section of their own.
    ///
    /// A met row carries its notes too, because the pass is the applied reading's as much as a
    /// failure would be (ADR 3605); listed apart, since a met row is otherwise not printed.
    fn render_met_with_notes(&self, out: &mut String) {
        let met_with_notes: Vec<&Judgement> = self
            .noted()
            .filter(|judgement| matches!(judgement.outcome, Outcome::Met))
            .collect();
        if met_with_notes.is_empty() {
            return;
        }
        let _ = writeln!(out, "\nmet, under a reading that is noted:");
        for judgement in met_with_notes {
            let _ = writeln!(out, "  {} ({})", judgement.id, judgement.citation);
            for note in &judgement.noted {
                let _ = writeln!(out, "      {}: {}", note.label(), note.says);
            }
        }
    }
}

/// One cut as a person reads it: the bound, where the reading stopped, and what was not read.
///
/// Public because a conversion's report says the same of the file it read and the one it wrote.
#[must_use]
pub fn cut_says(cut: &pdf_syntax::Cut) -> String {
    format!(
        "{} at {}, {} of {}: {}",
        cut.bound.name,
        cut_site(cut),
        cut.spent,
        cut.limit,
        cut.bound.not_read
    )
}

/// Where a cut stopped the reading, as a person reads it; the JSON report writes the same words.
#[must_use]
pub fn cut_site(cut: &pdf_syntax::Cut) -> String {
    match cut.at {
        pdf_syntax::Site::Object(id)
        | pdf_syntax::Site::Within(id, _)
        | pdf_syntax::Site::Content(Some(id)) => format!("object {} {}", id.number, id.generation),
        pdf_syntax::Site::Offset(offset) => format!("byte {offset}"),
        pdf_syntax::Site::WholeFile | pdf_syntax::Site::Content(None) => "the file".to_owned(),
    }
}

/// A finding's tolerance, under the finding, said to be the ecosystem's and not the standard's.
fn render_tolerance(out: &mut String, tolerance: &crate::tolerance::Tolerance) {
    let _ = writeln!(
        out,
        "        tolerated elsewhere ({}, {}): {}",
        crate::json::TOLERANCE_IS,
        tolerance.argued_in,
        tolerance.tolerated
    );
    for evidence in tolerance.evidence {
        let _ = writeln!(out, "          {}", evidence.says());
    }
}

/// One finding's place, as a person reads it.
fn render_place(finding: &Finding) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(page) = finding.place.page {
        // One-based, because a report is read beside a viewer and every viewer counts from one.
        parts.push(format!("page {}", page.saturating_add(1)));
    }
    if let Some(object) = finding.place.object {
        parts.push(format!("object {} {}", object.number, object.generation));
    }
    if let Some(name) = &finding.place.name {
        parts.push(name.clone());
    }
    if parts.is_empty() {
        "the file".to_owned()
    } else {
        parts.join(", ")
    }
}
