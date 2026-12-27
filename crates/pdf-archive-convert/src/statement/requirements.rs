//! The statement page's entry for a requirement whose loss is stated by where the source failed it
//! (`doc/adr/3995`).
//!
//! # Why the validator's places
//!
//! The sites whose page lists a record of their own — a removed file, a halftone entry, a
//! photographed page, a written run — have that record before the page is composed. Every other
//! site's removal is carried out after it: the actions, the annotations, the encryption and the
//! signatures go when the output is written, and their records are the report's. What *is* known
//! when the page is composed is the input's verdict, which names every place the source fails the
//! requirement, and the decision table's one loss for it: the removal is carried out at exactly
//! those places, because a place it left would fail the output's own verdict
//! (`super::super::hold_the_output_to_the_target`). So the entry is the requirement, the loss and
//! the places, each a fact the validator computed from the file or a word of this program's fixed
//! vocabulary, as `CLAUDE.md`'s first authoring amendment allows.
//!
//! # Bounds
//!
//! A requirement can fail at more places than a page can list. The validator itself keeps a bound
//! (`pdf_archive::Report`'s `total` beside its `places`), and this entry lists at most
//! [`MOST_PLACES`] and states the count of the rest, which is still a fact computed from the file.

use std::borrow::Cow;
use std::fmt::Write as _;

use pdf_archive::{Finding, Target, table};

use super::super::SourceProtection;
use super::super::config::Statement;
use super::super::decision::Losses;
use super::{MOST_STATED_OBJECTS, MOST_STATEMENT_BYTES, STATEMENT_TOO_LONG, TOO_MANY_STATED};

/// The most places one requirement's entry lists by name.
pub(crate) const MOST_PLACES: usize = 32;

/// One requirement whose loss the page states by the places the source failed it at.
#[derive(Debug, Clone)]
pub(crate) struct RequirementStated<'a> {
    /// The requirement's identifier.
    pub(crate) site: &'static str,
    /// The losses its `discard` takes, read off the decision table.
    pub(crate) losses: Losses,
    /// The places the input's verdict kept, less the ones the row's answer left in the file.
    pub(crate) places: Cow<'a, [Finding]>,
    /// How many places the validator counted, including any past its own bound.
    pub(crate) total: usize,
    /// What the row says was tried before, and what the target passed over.
    pub(crate) asked: &'a Statement,
    /// Where the row is the encryption's `preserve` with `record` naming the page: what the
    /// source's encryption dictionary asserted, written under the loss (`doc/adr/9062`).
    pub(crate) claim: Option<&'a SourceProtection>,
    /// Where `Loss::PressAssumed` is among the losses: the profile its colours are read by, which
    /// the operator's configuration names or this program ships.
    pub(crate) press: Option<String>,
    /// Where `Loss::UnknownCharacter` or `Loss::CountedCharacter` is among the losses: each font with a
    /// code no character was found for, or written with the one this reader counted on to, and how many
    /// (ADRs 10224, 10626).
    pub(crate) unknown: &'a [super::super::UnknownCharacters],
}

/// Appends one entry per requirement to a statement's `text`, numbered from `before`, or the
/// bound it would pass.
pub(crate) fn entries(
    out: &mut String,
    target: Target,
    before: usize,
    stated: &[RequirementStated<'_>],
) -> Result<(), &'static str> {
    if before.saturating_add(stated.len()) > MOST_STATED_OBJECTS {
        return Err(TOO_MANY_STATED);
    }
    for (offset, entry) in stated.iter().enumerate() {
        if out.len() > MOST_STATEMENT_BYTES {
            return Err(STATEMENT_TOO_LONG);
        }
        let requirement = table::requirements().find(|requirement| requirement.id == entry.site);
        let citation = requirement
            .and_then(|requirement| requirement.clauses.citation(target))
            .unwrap_or_default();
        let asks = requirement.map_or("", |requirement| requirement.asks);
        // Writing into a `String` cannot fail, so each `write!` result is discarded deliberately.
        let _ = write!(
            out,
            "\n{}. Requirement: {} ({citation})\n   Asks: {asks}\n",
            before.saturating_add(offset).saturating_add(1),
            entry.site,
        );
        for loss in entry.losses.iter() {
            let _ = writeln!(out, "   Loss: {}, {}", loss.word(), loss.describe());
        }
        if let Some(press) = &entry.press {
            let _ = writeln!(out, "   Press assumed: {}", super::escaped(press));
        }
        for font in entry.unknown.iter().take(MOST_PLACES) {
            let what = if font.unknown > 0 {
                "Without a character"
            } else {
                "Character counted on to"
            };
            let _ = writeln!(out, "   {what}: {}", super::escaped(&font.describe()));
        }
        let fonts_unlisted = entry.unknown.len().saturating_sub(MOST_PLACES);
        if fonts_unlisted > 0 {
            let _ = writeln!(out, "   The same of {fonts_unlisted} more font(s)");
        }
        let listed = entry.places.len().min(MOST_PLACES);
        for finding in entry.places.iter().take(MOST_PLACES) {
            let _ = writeln!(out, "   Failed at: {}", place(finding));
        }
        let unlisted = entry.total.saturating_sub(listed);
        if unlisted > 0 {
            let more = if listed == 0 { "" } else { " more" };
            let _ = writeln!(
                out,
                "   Failed at {unlisted}{more} place(s), counted and not listed"
            );
        }
        if let Some(claim) = entry.claim {
            claimed(out, claim);
        }
        match &entry.asked.before {
            Some(step) => {
                let _ = writeln!(out, "   Tried before: {step}");
            }
            None => out.push_str("   Tried before: no step\n"),
        }
        for (step, why) in &entry.asked.skipped {
            let _ = writeln!(out, "   Not admitted at this target: {step}, because {why}");
        }
    }
    if out.len() > MOST_STATEMENT_BYTES {
        return Err(STATEMENT_TOO_LONG);
    }
    Ok(())
}

/// The claim a removed encryption made, one fact a line: the handler the producer named, with
/// Table 20's `/V` and Table 21's `/R`, then each operation of ISO 32000-2 §7.6.4.2's Table 22
/// and whether the flag word permitted it, in the clause's order.
///
/// Every value is the source's (`SourceProtection::of` reads them and computes none) and every
/// label is a word of this page's fixed vocabulary, which is what `CLAUDE.md`'s first authoring
/// amendment admits on a page this program appends: the statement an encryption made to its
/// reader stands where the amendment's own example, the statement a signature made, stands.
fn claimed(out: &mut String, claim: &SourceProtection) {
    let algorithm = claim
        .algorithm
        .map_or_else(|| "unstated".to_owned(), |value| value.to_string());
    let _ = writeln!(
        out,
        "   Encrypted under: the {} handler, V {algorithm}, R {}",
        super::escaped(&claim.handler),
        claim.revision
    );
    for (operation, granted) in &claim.permissions {
        let word = if *granted { "Permitted" } else { "Withheld" };
        let _ = writeln!(out, "   {word}: {operation}");
    }
    let owner = if claim.as_owner { "yes" } else { "no" };
    let _ = writeln!(out, "   Opened with the owner password: {owner}");
}

/// One place, as the validator recorded it: the object, the page counted from one, and the name of
/// what was wrong there, with every character outside printable ASCII written `<U+XXXX>`.
fn place(finding: &Finding) -> String {
    let at = &finding.place;
    let mut out = match (at.object, at.page) {
        (Some(object), Some(page)) => format!(
            "object {} {} on page {}",
            object.number,
            object.generation,
            page.saturating_add(1)
        ),
        (Some(object), None) => format!("object {} {}", object.number, object.generation),
        (None, Some(page)) => format!("page {}", page.saturating_add(1)),
        (None, None) => "the file as a whole".to_owned(),
    };
    if let Some(name) = &at.name {
        let _ = write!(out, " ({})", super::escaped(name));
    }
    out
}
