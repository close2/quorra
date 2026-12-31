//! Whether a certificate was withdrawn, asked of whoever issued it at a person's wish: how far the asking
//! is, and what is said of it above the page (ADRs 10912, 11487).
//!
//! Where to ask, at which level, and what is sent is [`crate::revocation_fetch`]'s. What came back is the
//! core's to read. Here is what lies between: one press sends several requests, and a person wants one
//! answer, once all of them have ended.

use std::collections::BTreeMap;

use viewer_core::{DocumentId, Viewer};

use crate::message_line::{Messages, Subject, about};
use crate::signed_changes::{self, SignedChanges};
use crate::submit::{Asked, Returned};

/// What the requests of one press came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reached {
    /// How many brought an answer.
    pub answered: usize,
    /// How many brought none: the server was not reached, or had nothing at that place.
    pub silent: usize,
}

/// What is asked of issuers in one window, document by document.
#[derive(Debug, Default)]
pub struct Issuers {
    /// How many requests are out, and what those that ended came to.
    asked: BTreeMap<DocumentId, (usize, Reached)>,
}

impl Issuers {
    /// `requests` were sent for `document`.
    pub fn begun(&mut self, document: DocumentId, requests: usize) {
        let (waiting, _) = self.asked.entry(document).or_default();
        *waiting = waiting.saturating_add(requests);
    }

    /// A server's answer came, or its silence. What all of them came to, with the last one of its
    /// document; nothing for an answer to something else.
    pub fn heard(&mut self, returned: &Returned) -> Option<Reached> {
        if !matches!(returned.asked, Asked::Revocation) {
            return None;
        }
        let (waiting, reached) = self.asked.get_mut(&returned.document)?;
        let answered = returned
            .answer
            .as_ref()
            .is_ok_and(|response| (200..300).contains(&response.status));
        let ended = if answered {
            &mut reached.answered
        } else {
            &mut reached.silent
        };
        *ended = ended.saturating_add(1);
        *waiting = waiting.saturating_sub(1);
        if *waiting > 0 {
            return None;
        }
        self.asked
            .remove(&returned.document)
            .map(|(_, reached)| reached)
            .filter(|_| !returned.asker_left)
    }
}

/// Says of `document`, called `name`, what asking came to, and how its signatures stand by it now.
pub fn say(
    messages: &mut Messages,
    changes: &SignedChanges,
    viewer: &Viewer,
    document: DocumentId,
    name: &str,
    reached: Reached,
) {
    // That they are being asked is over, whatever is said next.
    messages.withdraw(Some(document), Subject::Issuers);
    signatures_anew(messages, changes, viewer, document, name);
    let facts = viewer.facts(document);
    let signed = facts.and_then(|facts| facts.signatures);
    if let Some(saying) = signed.and_then(|signed| about::issuers_reached(&signed, reached)) {
        messages.raise(Some(document), name, saying);
    }
}

/// The line on the signatures of `document` is said again where it has become another: something was
/// asked of others since it was said.
pub fn signatures_anew(
    messages: &mut Messages,
    changes: &SignedChanges,
    viewer: &Viewer,
    document: DocumentId,
    name: &str,
) {
    if let Some(line) = signed_changes::line(changes, viewer, document) {
        messages.raise_anew(document, name, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::submit::{Response, TransmitError};

    fn returned(document: u64, asked: Asked, status: Option<u16>) -> Returned {
        let answer = status.map(|status| Response {
            status,
            media_type: None,
            location: None,
            body: Vec::new(),
        });
        Returned {
            document: DocumentId(document),
            asked,
            url: String::new(),
            warned: None,
            answer: answer.ok_or_else(|| TransmitError::Scheme(String::new())),
            asker_left: false,
        }
    }

    /// One press is one answer: it comes with the last request, counts what had nothing at its place as
    /// silent, and is each document's own.
    #[test]
    fn what_was_asked_ends_with_the_last_answer_of_its_document() {
        let mut issuers = Issuers::default();
        let revocation = |document, status| returned(document, Asked::Revocation, status);
        assert_eq!(issuers.heard(&revocation(1, Some(200))), None);
        issuers.begun(DocumentId(1), 3);
        issuers.begun(DocumentId(2), 1);
        assert_eq!(issuers.heard(&revocation(1, Some(200))), None);
        assert_eq!(issuers.heard(&revocation(1, Some(404))), None);
        let one = |answered, silent| Some(Reached { answered, silent });
        assert_eq!(issuers.heard(&revocation(2, None)), one(0, 1));
        assert_eq!(issuers.heard(&revocation(1, None)), one(1, 2));
        issuers.begun(DocumentId(1), 1);
        assert_eq!(issuers.heard(&revocation(1, Some(200))), one(1, 0));
    }
}
