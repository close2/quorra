//! Whether a certificate was withdrawn, asked of whoever issued it at a person's wish: how far the asking
//! is, and what is said of it above the page (ADRs 10912, 11487).
//!
//! Where to ask, at which level, and what is sent is [`crate::revocation_fetch`]'s. What came back is the
//! core's to read. Here is what lies between: one press sends several requests, and a person wants one
//! answer, once all of them have ended.
//!
//! **An answer is used again while it is in force** (ADR 11523): [`Issuers::keep`] hands what came to
//! [`Files`], which keeps it on this computer where the person has files remembered, and
//! [`Issuers::recall`] hands it to the next document that asks at the same place. It is checked there as if
//! it had just come over the network.

use std::collections::{BTreeMap, BTreeSet};

use viewer_core::{Command, DocumentId};
use viewer_seat::Seat;

use crate::message_line::{Messages, Subject, about};
use crate::remembered::{Files, LONGEST_ANSWER, Remember};
use crate::revocation_fetch::RevocationLocations;
use crate::signed_changes::{self, SignedChanges};
use crate::submit::{Asked, Returned};

/// What the requests of one press came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reached {
    /// How many brought an answer.
    pub answered: usize,
    /// How many brought none: the server was not reached, or had nothing at that place.
    pub silent: usize,
    /// How many of the answers are what an issuer publishes. A network that wants a person to sign
    /// in first answers too, with a page of its own.
    pub issued: usize,
    /// Until when this computer keeps the answers, in seconds since 1970; `None` where it does not
    /// ([`Issuers::keep`]).
    pub kept_until: Option<i64>,
}

/// Whether `octets` are what an issuer publishes: a list, a statement on a certificate, or the certificates
/// that sign such a list.
fn is_issued(octets: &[u8]) -> bool {
    pdf_signature::revocation::in_force(octets).is_some()
        || !pdf_signature::revocation::wanted::published_certificates(octets).is_empty()
}

/// What is asked of issuers in one window, document by document.
#[derive(Debug, Default)]
pub struct Issuers {
    /// How many requests are out, and what those that ended came to.
    asked: BTreeMap<DocumentId, (usize, Reached)>,
    /// What an issuer's answer of the last press was, and the place it came from, until it is kept.
    brought: BTreeMap<DocumentId, Vec<(String, Vec<u8>)>>,
    /// The places whose answers a document was handed, kept ones and new ones: where to ask again.
    answered_at: BTreeMap<DocumentId, BTreeSet<String>>,
    /// The places it was looked for whether an answer from there is kept.
    looked_for: BTreeMap<DocumentId, BTreeSet<String>>,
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
        if let Ok(response) = &returned.answer
            && answered
            && is_issued(&response.body)
        {
            reached.issued = reached.issued.saturating_add(1);
            let places = self.answered_at.entry(returned.document).or_default();
            places.insert(returned.url.clone());
            // What is too long to be kept is not copied for it.
            if response.body.len() <= LONGEST_ANSWER {
                let brought = self.brought.entry(returned.document).or_default();
                brought.push((returned.url.clone(), response.body.clone()));
            }
        }
        *waiting = waiting.saturating_sub(1);
        if *waiting > 0 {
            return None;
        }
        self.asked
            .remove(&returned.document)
            .map(|(_, reached)| reached)
            .filter(|_| !returned.asker_left)
    }

    /// `document` is another file from now on, or none: what was known of it is not of that file.
    pub fn forget(&mut self, document: DocumentId) {
        self.brought.remove(&document);
        self.answered_at.remove(&document);
        self.looked_for.remove(&document);
    }

    /// Keeps on this computer what the last press brought for `document`, once the document was handed it, where
    /// `files` are remembered; `now` is [`crate::remembered::seconds`]. Only what settled something is kept: an answer nobody could use would stand
    /// in the way of nothing and help nobody.
    #[must_use]
    pub fn keep(
        &mut self,
        viewer: &Seat,
        document: DocumentId,
        files: &mut Files,
        remember: Remember,
        now: i64,
        mut reached: Reached,
    ) -> Reached {
        let brought = self.brought.remove(&document).unwrap_or_default();
        let wanted = viewer.revocation_wanted(document);
        let facts = viewer.facts(document);
        let withdrawn = facts
            .as_ref()
            .and_then(|facts| facts.signatures.as_deref())
            .is_some_and(about::one_is_withdrawn);
        let mut all = !brought.is_empty();
        for (url, octets) in brought {
            let open = wanted
                .iter()
                .any(|one| one.urls().any(|asked| asked == url));
            let keeps =
                (withdrawn || !open) && files.keep_answer_from(&url, &octets, remember, now);
            all &= keeps;
        }
        reached.kept_until = facts
            .filter(|_| all)
            .and_then(|facts| facts.issuers_answered?.until);
        reached
    }

    /// What is kept of the issuers' answers to what `document` has open, for the window to hand it before it
    /// says how the signatures stand. Nothing before its signatures were checked, and nothing twice; a place
    /// that comes to be wanted later, because another authority is trusted now, is looked for then. Nobody is
    /// asked anything, and nothing is read before the first page of a file was up.
    #[must_use]
    pub fn recall(
        &mut self,
        viewer: &Seat,
        document: DocumentId,
        files: &Files,
        remember: Remember,
        now: i64,
    ) -> Vec<Command> {
        if !files.writes(remember) || !files.is_begun() {
            return Vec::new();
        }
        let looked_for = self.looked_for.entry(document).or_default();
        let places = RevocationLocations::of(viewer.revocation_wanted(document)).urls;
        places
            .into_iter()
            .filter(|url| looked_for.insert(url.clone()))
            .filter_map(|url| {
                let material = files.answer_from(&url, remember, now)?;
                let known = self.answered_at.entry(document).or_default();
                known.insert(url.clone());
                Some(Command::RevocationMaterial {
                    document,
                    url,
                    material,
                })
            })
            .collect()
    }

    /// Where a press asks for `document`: at the `wanted` places, and where every one of them has answered,
    /// there again, since whoever asks then wants to know how it is now.
    #[must_use]
    pub fn places(&self, document: DocumentId, wanted: RevocationLocations) -> RevocationLocations {
        match self.answered_at.get(&document) {
            Some(answered) if wanted.urls.is_empty() => RevocationLocations {
                urls: answered.iter().cloned().collect(),
                ..wanted
            },
            _ => wanted,
        }
    }
}

/// Says of `document`, called `name`, what asking came to, and how its signatures stand by it now.
pub fn say(
    messages: &mut Messages,
    changes: &SignedChanges,
    viewer: &Seat,
    document: DocumentId,
    name: &str,
    reached: Reached,
) {
    // That they are being asked is over, whatever is said next.
    messages.withdraw(Some(document), Subject::Issuers);
    signatures_anew(messages, changes, viewer, document, name);
    let facts = viewer.facts(document);
    if let Some(saying) = facts.and_then(|facts| about::issuers_reached(&facts, reached)) {
        messages.raise(Some(document), name, saying);
    }
}

/// The line on the signatures of `document` is said again where it has become another: something was
/// asked of others since it was said.
pub fn signatures_anew(
    messages: &mut Messages,
    changes: &SignedChanges,
    viewer: &Seat,
    document: DocumentId,
    name: &str,
) {
    if let Some(line) = signed_changes::line(changes, viewer, document) {
        messages.raise_anew(document, name, line);
    }
}

/// The line on the signatures of `document` says what is known with the answers that were kept
/// ([`Issuers::recall`]). Unlike [`signatures_anew`], this is nothing the person did: a line they hid stays
/// hidden.
pub fn signatures_better(
    messages: &mut Messages,
    changes: &SignedChanges,
    viewer: &Seat,
    document: DocumentId,
    name: &str,
) {
    if let Some(line) = signed_changes::line(changes, viewer, document) {
        messages.say_better(document, name, line);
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
        let one = |answered, silent| {
            Some(Reached {
                answered,
                silent,
                ..Reached::default()
            })
        };
        assert_eq!(issuers.heard(&revocation(2, None)), one(0, 1));
        assert_eq!(issuers.heard(&revocation(1, None)), one(1, 2));
        issuers.begun(DocumentId(1), 1);
        assert_eq!(issuers.heard(&revocation(1, Some(200))), one(1, 0));
    }
}
