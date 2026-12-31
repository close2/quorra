//! What is said of asking an issuer whether a certificate was withdrawn (ADRs 10912, 11487).

use viewer_core::{Facts, Finding, FindingAbout, SignedBy};

use super::about::saying;
use super::{Act, Kind, Saying, Subject};
use crate::issuers::Reached;

/// The command that asks.
const ASKS: &str = "Fetch the Revocation Status";

/// Whether asking the issuer is what can settle `finding`.
pub(super) const fn settles(finding: Finding) -> bool {
    matches!(
        finding,
        Finding::WithdrawalNotAsked | Finding::WithdrawalUnknown
    )
}

/// The button that asks.
pub(super) fn ask_now() -> Option<Act> {
    Act::command("Ask Now", ASKS)
}

/// The requests are on their way. Nothing is done before the answer, so it has no tick, and the line stays
/// until the answer takes its place.
#[must_use]
pub fn asking() -> Saying {
    saying(
        Subject::Issuers,
        Kind::CanBeDone,
        "The issuer is being asked whether the certificate was withdrawn.",
        "Whoever issued it learns that it is being checked now. The document is not sent.",
        [None, None],
    )
}

/// Nobody was asked: where `nowhere`, because the certificates name no place to ask at, and else because
/// the person's own setting lets nothing be sent.
#[must_use]
pub fn not_asked(nowhere: bool) -> Saying {
    if nowhere {
        return saying(
            Subject::Issuers,
            Kind::MayBeWrong,
            "The certificate does not say where to ask whether it was withdrawn.",
            "So this program cannot find it out. Whoever signed can tell you who issued their \
             certificate, and that issuer can be asked in another way.",
            [Some(Act::notices("Why?")), None],
        );
    }
    saying(
        Subject::Issuers,
        Kind::MayBeWrong,
        "Your settings let nothing be sent to a server, so the issuer was not asked.",
        "The row is Sending and fetching, on the page What a Document May Do of the settings.",
        [Act::command("Settings…", "Settings…"), None],
    )
}

/// Whether a certificate behind `signed` was withdrawn.
#[must_use]
pub(crate) fn withdrawn(signed: &[SignedBy]) -> bool {
    signed
        .iter()
        .flat_map(|by| &by.findings)
        .any(|finding| matches!(finding, Finding::Withdrawn { .. }))
}

/// The day of an instant in seconds since 1970, as a person writes it.
fn day(at: i64) -> Option<String> {
    crate::modification::at_unix_seconds(at).and_then(super::told::on_the_day)
}

/// From when the issuers' answers are that the signatures of `facts` rest on, and what they are worth: a
/// sentence, and longer words. Nothing where none was needed, where who signed is still open, and where a
/// certificate was withdrawn, which the line on the signatures says and which no later day changes.
///
/// It speaks of the answer and not of every certificate: what the file holds of others may be older.
pub(super) fn word_of(facts: &Facts) -> Option<(String, String)> {
    let answered = facts.issuers_answered?;
    let signed = facts.signatures.as_deref()?;
    let is_of_who = |finding: &Finding| finding.about() == FindingAbout::WhoSigned;
    if withdrawn(signed) || signed.iter().flat_map(|by| &by.findings).any(is_of_who) {
        return None;
    }
    let from = day(answered.from)?;
    let until = answered.until.and_then(day).map_or_else(
        || " It does not say how long it holds.".to_owned(),
        |until| format!(" The issuer lets it hold until {until}."),
    );
    Some((
        format!("The issuer's answer is of {from}."),
        format!(
            "The issuer answered that the certificate was not withdrawn. That is how it was on \
             {from}.{until}"
        ),
    ))
}

/// What asking came to, where `facts` are how the document stands by it now. Nothing where a certificate was
/// withdrawn: the line on the signatures says that, and nothing is to stand before it.
#[must_use]
pub fn reached(facts: &Facts, reached: Reached) -> Option<Saying> {
    let signed = facts.signatures.as_deref()?;
    if withdrawn(signed) {
        return None;
    }
    let is_settled = !signed
        .iter()
        .flat_map(|by| &by.findings)
        .any(|finding| settles(*finding));
    let word = word_of(facts);
    if is_settled
        && reached.issued == 0
        && let Some((word, longer)) = &word
    {
        // Who asked again hears first that nothing came, and then what still holds.
        let (nothing, why) = if reached.answered == 0 {
            (
                "The issuer could not be reached now.",
                "This computer may be offline, or the issuer's server may be.",
            )
        } else {
            (
                "What came back is no answer of the issuer.",
                "Something else answered in its place, which happens where a network wants you to sign \
                 in first.",
            )
        };
        return Some(saying(
            Subject::Issuers,
            Kind::CanBeDone,
            format!("{nothing} {word}"),
            format!("{why} {longer}"),
            [Act::command("Try Again", ASKS), None],
        ));
    }
    if is_settled && reached.issued > 0 {
        let how_it_was = word.map_or_else(String::new, |(_, longer)| format!("{longer} "));
        let where_it_is = match reached.kept_until.and_then(day) {
            Some(until) => format!(
                "This computer keeps the answer until {until}, and asks nobody again before you want it. "
            ),
            None => "This window knows it until the document is closed. ".to_owned(),
        };
        return Some(saying(
            Subject::Issuers,
            Kind::Done,
            "The issuer says that the certificate was not withdrawn.",
            format!(
                "{how_it_was}{where_it_is}Kept in the document, it is there for whoever opens it next."
            ),
            [
                Act::command("Keep It in the Document", "Save What Was Fetched"),
                None,
            ],
        ));
    }
    let why = Some(Act::notices("Why?"));
    Some(match (reached.answered, reached.silent) {
        (_, 0) => saying(
            Subject::Issuers,
            Kind::MayBeWrong,
            "The issuer answered, but not whether the certificate was withdrawn.",
            "What came back is too old, is about another certificate, or is not signed by whoever issued \
             this one. That says nothing against the document.",
            [why, None],
        ),
        (0, _) => saying(
            Subject::Issuers,
            Kind::MayBeWrong,
            "The issuer could not be reached.",
            "So whether the certificate was withdrawn is still open. This computer may be offline, or the \
             issuer's server may be. That says nothing against the document.",
            [Act::command("Try Again", ASKS), why],
        ),
        _ => saying(
            Subject::Issuers,
            Kind::MayBeWrong,
            "Not every issuer could be reached.",
            "So whether a certificate was withdrawn is still open. That says nothing against the document.",
            [Act::command("Try Again", ASKS), why],
        ),
    })
}
