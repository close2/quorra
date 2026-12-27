//! A signer's revocation status **fetched by this host** from the locations the certificates name,
//! at the reader's network level, and handed to the document's validation (ADR 4197, ADR 4202).
//!
//! RFC 5280 section 4.2.1.13's `cRLDistributionPoints` names where a CRL covering a certificate is
//! published, and section 4.2.2.1's `authorityInfoAccess` its issuer's RFC 6960 responder;
//! `viewer_core::Query::RevocationLocations` answers both for every certificate on a validated
//! path whose status the material does not answer as good, each responder's URL carrying Appendix
//! A.1's GET request. **A transmission this host makes, never the confined worker's**
//! (`CLAUDE.md` principle 3): the worker names the URLs and is handed what came back as
//! `viewer_core::Command::RevocationMaterial`, and its system calls do not change.
//!
//! **The level is [`Submissions`]'**, as the signature policy's copy and the trusted lists are
//! (ADRs 1728, 2882): a GET to a certification authority tells it this signature is being
//! validated here, which is the act class that level already governs, and the default is `ask`.
//! **Started by a host, never by a document**: nothing a document says starts a fetch, and a
//! window asks for one when the reader acts.
//!
//! The fetch is [`crate::submit::fetch`]'s — its scheme check, the URL's host checked before
//! anything reaches the TLS stack (`doc/questions/A130`), its time and size bounds, and its rule
//! that a redirect is not followed — on a [`crate::submit::Submitter`] thread of its own, collected
//! on the window's timer as every other fetch is.

use crate::answering::{Answering, NotYet};
use crate::policy::{Sending, Submissions};
use pdf_signature::revocation::wanted::Wanted;

/// The most locations one request fetches: sixteen (ADR 8367).
///
/// **Principle 3's budget on the count**, beside [`crate::submit::fetch`]'s on each fetch's size
/// and time: every location is a thread of its own allowed 64 MiB, and the locations come from
/// certificates — and from indirect lists whose signer nothing has validated (ADR 4247) — that a
/// document carries, so without a bound a document chooses how many servers one key press asks
/// and how much memory it may hold. Sixteen is four certificates of a path asking at four
/// locations each, which is past the end-entity certificate, an intermediate or two and their
/// signers' lists that a signature's path holds; at 64 MiB each it is 1 GiB at the very most.
/// The locations past it are said, not dropped unsaid, and a status the first sixteen answered
/// is no longer asked, so the next request reaches the ones after them.
pub const MOST_REVOCATION_FETCHES: usize = 16;

/// The locations one request fetches, how many more were named past [`MOST_REVOCATION_FETCHES`],
/// and how many of them only an unverified list names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RevocationLocations {
    /// Each location once, in the order the certificates name them: CRLs before responders
    /// certificate by certificate, signature by signature.
    pub urls: Vec<String>,
    /// The distinct locations past the bound, which this request does not fetch.
    pub beyond: usize,
    /// How many of [`Self::urls`] no certificate names: each is the `id-ad-caIssuers` location of
    /// an indirect list the document carries whose signer nothing has validated (RFC 5280 section
    /// 5.2.7, ADR 4247), so the question says who named it rather than crediting the certificates.
    pub from_unverified_lists: usize,
}

impl RevocationLocations {
    /// The locations `wanted` names, **each once** — several signatures under one authority name
    /// its list alike, and one fetch answers them all — and at most
    /// [`MOST_REVOCATION_FETCHES`] of them (ADR 8367).
    #[must_use]
    pub fn of(wanted: &[Wanted]) -> Self {
        let mut distinct: Vec<String> = Vec::new();
        for url in wanted.iter().flat_map(Wanted::urls) {
            if !distinct.iter().any(|seen| seen == url) {
                distinct.push(url.to_owned());
            }
        }
        let beyond = distinct.len().saturating_sub(MOST_REVOCATION_FETCHES);
        distinct.truncate(MOST_REVOCATION_FETCHES);
        let named_by_a_certificate = |url: &String| {
            wanted
                .iter()
                .any(|one| one.crls.contains(url) || one.ocsp.contains(url))
        };
        let from_unverified_lists = distinct
            .iter()
            .filter(|url| !named_by_a_certificate(url))
            .count();
        Self {
            urls: distinct,
            beyond,
            from_unverified_lists,
        }
    }

    /// The sentence saying what the bound left out, where it left anything.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        (self.beyond > 0).then(|| {
            format!(
                "revocation: the certificates name {} more location(s) past the {} one request \
                 fetches (ADR 8367); they are not fetched now, and a status these answer is no \
                 longer asked, so asking again then reaches the ones after them",
                self.beyond, MOST_REVOCATION_FETCHES
            )
        })
    }
}

/// The locations the focused document's certificates name, each once and at most
/// [`MOST_REVOCATION_FETCHES`] of them ([`RevocationLocations::of`]); none where nothing is open.
///
/// # Errors
///
/// [`NotYet`] where the viewer has not said, which is not that the certificates name no location.
pub fn revocation_locations(viewer: &dyn Answering) -> Result<RevocationLocations, NotYet> {
    Ok(match viewer.ask(viewer_core::Query::RevocationLocations)? {
        viewer_core::Answer::RevocationLocations(wanted) => RevocationLocations::of(&wanted),
        _ => RevocationLocations::default(),
    })
}

/// Whether the revocation material at `locations` may be fetched, at the reader's `level`.
///
/// Nothing to fetch is refused before the level is read, since a question naming no server asks
/// nothing; each location is checked again by [`crate::submit::fetch`] before it is sent, which
/// refuses one naming no server it may reach by name.
#[must_use]
pub fn may_fetch_revocation(locations: &RevocationLocations, level: Submissions) -> Sending {
    if locations.urls.is_empty() {
        return Sending::Refuse(
            "no certificate on a signer's path names a location this reader can fetch its \
             revocation status from (RFC 5280 sections 4.2.1.13 and 4.2.2.1), or every status is \
             already answered"
                .to_owned(),
        );
    }
    match level {
        Submissions::Refuse => Sending::Refuse(format!(
            "this reader is set to send nothing to a server ({}: {}); {} puts the request to you \
             first",
            crate::restriction::SUBMITTING,
            Submissions::Refuse.as_str(),
            Submissions::Ask.as_str()
        )),
        Submissions::Ask => Sending::Ask(asked_to_fetch_revocation(locations)),
        Submissions::Warn => Sending::Warn(crate::Warning::new(format!(
            "the revocation status was fetched without asking you first, because this reader is \
             set to {} ({})",
            Submissions::Warn.as_str(),
            crate::restriction::SUBMITTING
        ))),
        Submissions::Send => Sending::Send,
    }
}

/// What a window puts in front of a person when [`may_fetch_revocation`] answers
/// [`Submissions::Ask`]: each URL whole, since a person is owed a server's name before it is asked
/// (ADR 1728's question), who named it — a certificate, or a list nothing has verified — and what
/// fetching does.
#[must_use]
pub fn asked_to_fetch_revocation(locations: &RevocationLocations) -> crate::restriction::Question {
    let beyond = if locations.beyond > 0 {
        format!(
            " {} more past the {} one request fetches are not asked about now (ADR 8367).",
            locations.beyond, MOST_REVOCATION_FETCHES
        )
    } else {
        String::new()
    };
    let (named_by, unverified) = match locations.from_unverified_lists {
        0 => (
            "The certificates of this document's signers name",
            String::new(),
        ),
        some => (
            "The certificates of this document's signers, and revocation lists it carries, name",
            format!(
                " {some} of them no certificate names: each is named by a revocation list whose \
                 signer nothing has verified (RFC 5280 section 5.2.7)."
            ),
        ),
    };
    crate::restriction::Question {
        reasons: crate::policy::under_their_hosts(
            &locations.urls,
            &format!(
                "{named_by} {} location(s) where the signers' revocation status is published, which \
             the document itself does not carry (RFC 5280 sections 4.2.1.13 and 4.2.2.1): \
             {}.{unverified}{beyond} Fetching them tells those servers this \
             signature is being validated here; what comes back counts only where the authority \
             that issued the certificate signed it, and it is kept beside the document, not \
             written into it.",
                locations.urls.len(),
                crate::submit::each_shown(&locations.urls)
            ),
        ),
        choice: format!(
            "You have set this reader to ask before anything is sent to a server ({submitting}: \
             {}). \"{}\" fetches them this once and leaves the level where it is; \"{}\" fetches \
             nothing. Setting {submitting} to {} in the restrictions menu stops the question being \
             asked, and {} stops anything being fetched at all.",
            Submissions::Ask.as_str(),
            crate::restriction::GO_AHEAD,
            crate::restriction::DO_NOT,
            Submissions::Send.as_str(),
            Submissions::Refuse.as_str(),
            submitting = crate::restriction::SUBMITTING,
        ),
    }
}

/// What a fetch from one revocation location comes to, said: the server's answer, or why there was
/// none. A 2xx body is handed on by [`crate::submit::Returned::follow_up`] as
/// `viewer_core::Command::RevocationMaterial`, whose answer says what it came to; anything else is
/// said here and handed on to nobody.
#[must_use]
pub fn revocation_fetched(
    url: &str,
    answer: &Result<crate::submit::Response, crate::submit::TransmitError>,
    warned: Option<&crate::Warning>,
) -> crate::Said {
    match answer {
        Err(error) => crate::Said::with(
            format!("revocation: {url} was not fetched — {error}"),
            warned,
        ),
        Ok(response) => {
            use std::fmt::Write as _;

            let media = response.media_type.as_deref().unwrap_or("no media type");
            let mut note = crate::Said::with(
                format!(
                    "revocation: {url} answered {} ({media}, {} byte(s))",
                    response.status,
                    response.body.len()
                ),
                warned,
            );
            if (200..300).contains(&response.status) {
                note.push_str("; it is handed to the document's validation");
            } else {
                if let Some(location) = &response.location {
                    // `fmt::Write for Said` never answers `Err`: the discard is that infallibility.
                    let _ = write!(
                        note,
                        "; it points to {location}, which this reader does not follow"
                    );
                }
                note.push_str("; nothing was read from it");
            }
            note
        }
    }
}

#[cfg(test)]
mod tests;
