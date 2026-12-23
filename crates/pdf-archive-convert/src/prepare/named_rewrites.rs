//! The losses and appearance-changing restatements the file's own `xmpMM:History` names from the
//! validator's own places, one entry per rewrite, each a condition of its rewrite (ADR 9278).
//!
//! ISO 19005-2 section 6.6.6 and ISO 19005-4 section 6.7.5 ask a converter to describe what it
//! altered, and `doc/adr/2693` section 2 and `doc/adr/2498` make the entry a condition of the
//! loss: a reader of the archive learns from the file, not from a report nobody kept, what was
//! taken. The rewrites whose entry needs something only their own preparation knows — a
//! halftone's name, a transfer function's samples, a run's drawn number — keep their own entry
//! beside their module. The ones in [`NAMED_HERE`] alter what the requirement's own places hold
//! and nothing a reader needs beyond those places, so one construction names them all: the clause
//! the requirement cites, what the rewrite does in [`Rewrite::describe`]'s words, the loss the
//! decision table names, and the objects the validator found the requirement failing at.
//!
//! Which rewrites are named here is a rule, not the order they were built in: every rewrite the
//! table answers a failed requirement with whose taking alters something a reader of the page,
//! the press or the signature would see, and whose own module writes no entry.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_archive::Outcome;

use super::super::decision::{Answer, REMEDIES};
use super::super::rewrite::Rewrite;

/// How many objects one requirement's part of an entry names before it says there are more, so
/// a document with a thousand annotations does not write a thousand references into its packet.
const MOST_NAMED: usize = 20;

/// The rewrites whose `xmpMM:History` entry this module writes.
///
/// The colour family's — the JPEG 2000 colour boxes the part directs a processor to ignore, a
/// halftone replaced by the press's own or placed at its origin, a `DeviceRGB` mark given
/// `/DefaultRGB`, an image's `/Alternates` and `/OPI`, a form's `/OPI` and its PostScript, a PostScript
/// `XObject`, a blend mode outside the table and a rendering intent outside the four — and the annotation, page, form, language and
/// signature rewrites whose loss the decision table names.
pub(crate) const NAMED_HERE: [Rewrite; 17] = [
    Rewrite::Jpeg2000ColourSpecifications,
    Rewrite::HalftoneWrittenDefault,
    Rewrite::HalftoneOriginRemoved,
    Rewrite::DefaultRgb,
    Rewrite::ImageAlternatesAndOpi,
    Rewrite::FormOpi,
    Rewrite::FormPostScript,
    Rewrite::PostScriptXObject,
    Rewrite::BlendModeNormal,
    Rewrite::RenderingIntent,
    Rewrite::AnnotationFlags,
    Rewrite::PageBoundaryRemoved,
    Rewrite::ExtraAppearanceStatesRemoved,
    Rewrite::NeedAppearancesCleared,
    Rewrite::CatalogLanguageRestated,
    Rewrite::MarkedLanguagesRestated,
    Rewrite::SignatureValueRemoved,
];

/// What a rewrite kept of what the producer stated at the places one requirement failed at, where
/// the table's answer to it is a loss ([`super::super::languages::said_of`]).
pub(crate) struct Kept {
    /// Whether it was kept at every place, so that the loss is not taken and not named.
    pub(crate) everywhere: bool,
    /// What the entry says of it, after the objects.
    pub(crate) said: String,
}

/// The entries: one per rewrite of [`NAMED_HERE`] that `taken` says this conversion takes, each
/// naming every failed requirement the table answers with it.
///
/// `taken` is the preparation's own answer to whether the rewrite is wanted, so an entry is
/// written exactly where the rewrite is asked for, and [`super::Prepared::obstacle`] withdraws
/// the rewrite where the packet will not take its entry. `kept` answers, for a requirement, what
/// this document's rewrite kept of what the producer stated there, where it kept something.
pub(super) fn entries(
    input: &pdf_archive::Report,
    failed: &BTreeSet<&'static str>,
    taken: impl Fn(Rewrite) -> bool,
    kept: impl Fn(&str) -> Option<Kept>,
) -> Vec<(Rewrite, String)> {
    NAMED_HERE
        .into_iter()
        .filter(|&rewrite| taken(rewrite))
        .filter_map(|rewrite| entry(input, failed, rewrite, &kept).map(|entry| (rewrite, entry)))
        .collect()
}

/// One rewrite's entry, or `None` where no failed requirement the table answers with it failed
/// at a place the validator reports.
fn entry(
    input: &pdf_archive::Report,
    failed: &BTreeSet<&'static str>,
    rewrite: Rewrite,
    kept: &impl Fn(&str) -> Option<Kept>,
) -> Option<String> {
    let mut answered = BTreeSet::new();
    let mut parts = Vec::new();
    for remedy in REMEDIES.iter().filter(|remedy| {
        failed.contains(remedy.requirement) && remedy.answer.rewrites().contains(&Some(rewrite))
    }) {
        if !answered.insert(remedy.requirement) {
            continue;
        }
        let Some(judgement) = input
            .failures()
            .find(|judgement| judgement.id == remedy.requirement)
        else {
            continue;
        };
        let Outcome::Failed { places, total } = &judgement.outcome else {
            continue;
        };
        let kept = kept(remedy.requirement);
        let loss = match remedy.answer {
            Answer::Loses(loss, _) if !kept.as_ref().is_some_and(|kept| kept.everywhere) => {
                format!("; loss {}", loss.word())
            }
            _ => String::new(),
        };
        let mut part = format!(
            "{}: {} at {total} place(s){loss}",
            judgement.citation,
            rewrite.word()
        );
        // A place is an entry, and one object may fail at two (an image stating both `/OPI` and
        // `/Alternates`), so each object is named once.
        let mut named = Vec::new();
        for id in places.iter().filter_map(|finding| finding.place.object) {
            if !named.contains(&id) {
                named.push(id);
            }
        }
        for (index, id) in named.iter().take(MOST_NAMED).enumerate() {
            let lead = if index == 0 { ": " } else { ", " };
            let _ = write!(part, "{lead}{} {} R", id.number, id.generation);
        }
        // The validator keeps a bounded list of places and counts the rest, so what lies past
        // the named objects is said as places, the one unit both lists share.
        let unnamed = total.saturating_sub(places.len());
        if named.len() > MOST_NAMED || unnamed > 0 {
            let _ = write!(part, ", and more");
        }
        if let Some(kept) = kept {
            part.push_str(&kept.said);
        }
        parts.push(part);
    }
    (!parts.is_empty()).then(|| format!("{}: {}", rewrite.describe(), parts.join("; ")))
}
