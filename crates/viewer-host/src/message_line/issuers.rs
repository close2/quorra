//! What is said of asking an issuer whether a certificate was withdrawn (ADRs 10912, 11487).

use viewer_core::{Finding, SignedBy};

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

/// What asking came to, where `signed` is how the signatures stand by it now. Nothing where a certificate
/// was withdrawn: the line on the signatures says that, and nothing is to stand before it.
#[must_use]
pub fn reached(signed: &[SignedBy], reached: Reached) -> Option<Saying> {
    let found =
        |is: &dyn Fn(Finding) -> bool| signed.iter().any(|by| by.findings.iter().copied().any(is));
    if found(&|finding| matches!(finding, Finding::Withdrawn { .. })) {
        return None;
    }
    if !found(&settles) {
        return Some(saying(
            Subject::Issuers,
            Kind::Done,
            "The issuer says that the certificate was not withdrawn.",
            "That is its word of now. This window knows it until the document is closed. Kept in the \
             document, it is there for whoever opens it next, and nobody has to be asked again.",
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
