//! What is said before a document goes to paper that is no longer what somebody signed (ADR 11491).

use viewer_core::{Facts, SignedBy, Since};

use super::about::saying;
use super::signed::{show, who};
use super::{Act, Kind, Reply, Saying, Subject};

/// The question before a print, or nothing where the document is what was signed, was never signed, or
/// was not checked yet.
///
/// It is asked only where what was signed can be shown, so that both answers lead somewhere, and not
/// where all that came after is what the signers let be changed.
#[must_use]
pub fn before_printing(facts: &Facts) -> Option<Saying> {
    if facts.shown_as_signed.is_some() {
        return None;
    }
    let by = signed_and_changed(facts.signatures.as_deref()?)?;
    Some(saying(
        Subject::OnPaper,
        Kind::Decide,
        format!(
            "Nothing is printed yet: this is not what {} signed any more.",
            who(by)
        ),
        "Something was changed after it was signed, and paper does not show that. What was signed opens \
         in a tab of its own, and can be printed from there.",
        [
            show("Show What Was Signed", by),
            Some(Act::reply("Print Anyway", Reply::PrintAsItIs)),
        ],
    ))
}

/// The latest signature behind which something was changed, of those that fit what they are for.
fn signed_and_changed(signed: &[SignedBy]) -> Option<&SignedBy> {
    signed
        .iter()
        .rfind(|by| by.since == Since::Found && by.fits())
}
