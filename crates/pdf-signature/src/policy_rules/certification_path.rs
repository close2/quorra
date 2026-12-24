//! A signature policy's constraints on the signer's certification path, evaluated over a path
//! built to the policy's own trust points.
//!
//! ETSI TR 102 272 clause 6.7 states the signing-certificate trust condition as a set of trust
//! trees (clause 6.6.1): self-signed certificates where certificate path processing starts, each
//! with the initial conditions of RFC 5280 section 6's path validation. TS 119 172-2 clauses 4.22.2,
//! 4.22.5 and 4.24.4, which TS 119 172-3 adopts for its ASN.1 syntax, state the same trust points
//! with an optional instant until which each is reliable, or as a reference to a trusted list.
//! These are the *policy's* trust points, and they are not the anchors a host supplies for
//! §12.8.1's third question (ADR 1076): the host decides whom the reader believes, the policy decides
//! which hierarchies the agreement admits, and §12.8.3.4.4 makes the second a constraint a
//! validator enforces. So the path is built twice when both are present, once to each, and a
//! policy's verdict can withhold the word *valid* and never grant it (ADR 2714).
//!
//! # What is evaluated, and what is said instead
//!
//! The path is built by [`crate::trust::validate_path`] from the signer's certificate over the
//! certificates the `SignedData` carries, one trust point at a time, at the instant
//! [`SignerFacts`] names — RFC 5280 section 6.1.1's input (b), which this crate never reads off a
//! clock. Each trust point's `pathLenConstraint` is the most CA certificates the path may hold below
//! it (TR 102 272 clause 6.6.1, TS 119 172-2 clause 4.22.5.1 item 1). ETSI EN 319 102-1 clause
//! 5.2.6.4 decides the three outcomes that are not a path validating: no chain at all is
//! indeterminate (step 2 a), a trust point past the instant it was reliable until is indeterminate
//! (steps 1 a and 3), and a chain that RFC 5280 section 6.1 refuses is a failure of the path. A
//! condition is met only where a path validated to a trust point within its length, and it is
//! *not evaluated* — never met — where an anchor this program could not examine might have met it.
//!
//! # Trust anchors in a trusted list
//!
//! TS 119 172-2 clause 4.22.2.1 b) lets a trust point give its anchors as a reference to a TS
//! 119 612 list. They are the certificates [`crate::trusted_list::anchors`] determines from the
//! lists a host supplied ([`SignerFacts::lists`]), each a trust point with the referencing one's
//! other members and the reference's own reliable-until instant; this program fetches no list, so
//! a reference to a list the host did not supply, or to one it refused, is an anchor not examined
//! (ADR 2874). A list holds every service a territory supervises, so only the anchors whose subject
//! is the issuer of a certificate the path could be built from are tried: RFC 5280 section 6.1
//! closes a path on an anchor whose name is the topmost issuer, and [`crate::trust`] compares those
//! names as octets, so an anchor no certificate names as its issuer cannot end any path the search
//! could build.
//!
//! # A certification path the policy mandates
//!
//! TS 119 172-2 clause 4.22.5.1 item 5, which TS 119 172-3 clause 4.22.5.1 adopts, lets a trust
//! point name the certification path to be used, either by listing it or by pointing at the path
//! the signature itself provides (`UseCertPath`'s `AsInSignature`, `userCertPath`'s
//! `asInSignature`). The second is what the search always builds. The first is a list of
//! certificates, and the path is built from the signer's certificate over *those* in place of the
//! ones the signature carries, so that the signature's own certificates cannot stand in for the
//! policy's (ADR 2781). The clause states no order for the list, so the order is the one issuer and
//! subject names give a path; a path is the mandated one where every certificate the list holds is
//! on it, the signer's and the trust point's own counted as on it, and a validated path that leaves
//! one off is not evaluated rather than broken, since the search answers with the first path that
//! validates and does not ask whether a longer one through the certificate left off would have.
//! Where the listed path contradicts the trust point's other components, the clause gives the path
//! precedence over them: a mandated path longer than `pathLenConstraint` is not refused for it, and
//! one that RFC 5280 section 6.1 refuses under the trust point's policy and name inputs and validates
//! under section 6.1.1's defaults is met, each component that yielded named in the sentence.
//!
//! # Bounds
//!
//! The policy document is hostile until it is bound, and so are its trust points: at most
//! [`MAX_TRUST_POINTS`] are searched for one condition, and each search is
//! [`crate::trust::MAX_STEPS`] certificates at most. A trust point past the bound is counted as
//! unexamined, which keeps a condition it might have met from being called broken. At most
//! [`MAX_AUTHORITY_SEARCHES`] time-stamp conditions are searched for one signature.

use std::borrow::Cow;

use super::{ATTRIBUTE_TRUST, SignerFacts, Stated, TIMESTAMP_TRUST, TimeSource, Verdict, key_bits};
use crate::cms::SignedData;
use crate::ess::{self, CertificateHash, Version};
use crate::revocation::Material;
use crate::timestamp::Unestablished;
use crate::trust::{self, PathInputs, PathRefusal, Purpose, Trust, TrustAnchors, names};
use crate::trusted_list::anchors::{ListReference, Supplied};
use crate::x509::{self, Certificate, Instant};

/// The most trust points searched for one condition.
///
/// A policy names the roots of the hierarchies it admits, which in practice is one or a handful;
/// sixteen is room for a national policy naming every qualified issuer's root, and the product
/// with [`crate::trust::MAX_STEPS`] is what keeps a document stuffed with trust points finite.
pub const MAX_TRUST_POINTS: usize = 16;

/// The most time-stamp trust conditions searched for one signature, and the most sets of trust points
/// its signing-certificate rules may state between them ([`Signers`]).
///
/// TS 119 172-2 clause 4.25 lets a policy state one condition per set of time evidences, and every
/// one asks about the same token; four is room for a policy distinguishing its evidences, and the
/// bound keeps a document stating thousands of conditions from asking for thousands of searches.
pub const MAX_AUTHORITY_SEARCHES: usize = 4;

/// The searches made for one signature's time-stamp trust conditions, bounded at
/// [`MAX_AUTHORITY_SEARCHES`].
#[derive(Debug, Default)]
pub struct Authorities {
    searched: std::cell::Cell<usize>,
}

impl Authorities {
    /// [`search_authority`], or [`Found::PastSearchBound`] once the bound is reached.
    #[must_use]
    pub fn search(
        &self,
        trees: &TrustTrees<'_>,
        cms: &SignedData<'_>,
        facts: &SignerFacts<'_>,
    ) -> Search {
        let searched = self.searched.get();
        if searched >= MAX_AUTHORITY_SEARCHES {
            return Search {
                found: Found::PastSearchBound,
                unexamined: trees.points.len().saturating_add(trees.listed.len()),
                path: None,
            };
        }
        self.searched.set(searched.saturating_add(1));
        search_authority(trees, cms, facts)
    }
}

/// The searches for the signer's path, one for each distinct set of trust points the policy's
/// signing-certificate rules state, bounded at [`MAX_AUTHORITY_SEARCHES`]: two rules that name
/// different trust points are two conditions, and a path to one's says nothing of the other's.
#[derive(Debug, Default)]
pub struct Signers<'t> {
    searched: Vec<(&'t TrustTrees<'t>, Search)>,
}

impl<'t> Signers<'t> {
    /// The searches for each of `rules`' trust points, in the order stated.
    #[must_use]
    pub fn search(
        rules: impl Iterator<Item = &'t TrustTrees<'t>>,
        cms: &SignedData<'_>,
        facts: &SignerFacts<'_>,
    ) -> Self {
        let mut searched: Vec<(&TrustTrees<'_>, Search)> = Vec::new();
        for trees in rules {
            if searched.len() >= MAX_AUTHORITY_SEARCHES {
                break;
            }
            if !searched.iter().any(|(held, _)| *held == trees) {
                searched.push((trees, search(trees, cms, facts)));
            }
        }
        Self { searched }
    }

    /// The search of the first rule, whose path the constraints along the path are judged on: an
    /// algorithm list and a signer attribute's authority name no trust points of their own.
    #[must_use]
    pub fn first(&self) -> Option<&Search> {
        self.searched.first().map(|(_, search)| search)
    }

    /// The search for `trees`, or [`Found::PastSearchBound`] where the bound left it out.
    #[must_use]
    pub fn of(&self, trees: &TrustTrees<'_>) -> Search {
        self.searched
            .iter()
            .find(|(held, _)| *held == trees)
            .map_or_else(
                || Search {
                    found: Found::PastSearchBound,
                    unexamined: trees.points.len().saturating_add(trees.listed.len()),
                    path: None,
                },
                |(_, search)| search.clone(),
            )
    }
}

/// One of TR 102 272 clause 6.6.1's `CertificateTrustPoint`s, or TS 119 172-2 clause 4.22.5's,
/// with one certificate trust anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustPoint<'a> {
    /// The trust point's certificate, DER.
    pub certificate: Cow<'a, [u8]>,
    /// `pathLenConstraint`: the most CA certificates the path may hold below the trust point.
    pub path_length: Option<i64>,
    /// TS 119 172-2 clause 4.22.2.1 a)'s instant until which the trust anchor is reliable.
    pub reliable_until: Option<Stated>,
    /// `acceptablePolicySet`, `nameConstraints` and `policyConstraints`, as RFC 5280 section
    /// 6.1.1's inputs for a path to this trust point.
    pub inputs: PathInputs,
    /// The members the trust point states that this program does not process, by name.
    pub unprocessed: Vec<&'static str>,
    /// TS 119 172-2 clause 4.22.5.1 item 5's certification path the trust point mandates — the
    /// `X509Certificate`s of `UseCertPath`, the `path` of TS 119 172-3's `userCertPath` — each DER;
    /// `None` where the member is absent or names the path the signature carries.
    pub mandated_path: Option<Vec<Cow<'a, [u8]>>>,
}

/// One of TS 119 172-2 clause 4.22.5's `CertificateTrustPoint`s with one trust anchor given by
/// reference to a trusted list (clause 4.22.2.1 b)): the reference, and the trust point's other
/// members, which every anchor the list determines is a trust point with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTrustPoint<'a> {
    /// The reference, with the service types and statuses that filter what it holds.
    pub reference: ListReference,
    /// Clause 4.22.2.1 b)'s instant until which the anchors in the list are reliable; TS 119
    /// 172-3's ASN.1 states none.
    pub reliable_until: Option<Stated>,
    /// `pathLenConstraint`, as [`TrustPoint::path_length`].
    pub path_length: Option<i64>,
    /// As [`TrustPoint::inputs`].
    pub inputs: PathInputs,
    /// As [`TrustPoint::unprocessed`].
    pub unprocessed: Vec<&'static str>,
    /// As [`TrustPoint::mandated_path`].
    pub mandated_path: Option<Vec<Cow<'a, [u8]>>>,
}

impl ListedTrustPoint<'_> {
    /// The trust point one of the list's anchors is, owned.
    fn point(&self, certificate: Vec<u8>) -> TrustPoint<'static> {
        TrustPoint {
            certificate: Cow::Owned(certificate),
            path_length: self.path_length,
            reliable_until: self.reliable_until.clone(),
            inputs: self.inputs.clone(),
            unprocessed: self.unprocessed.clone(),
            mandated_path: self.mandated_path.as_ref().map(|path| {
                path.iter()
                    .map(|certificate| Cow::Owned(certificate.to_vec()))
                    .collect()
            }),
        }
    }
}

/// A `CertificateTrustTrees`: the trust points one condition admits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustTrees<'a> {
    /// The trust points whose anchor is a certificate.
    pub points: Vec<TrustPoint<'a>>,
    /// The trust points whose anchors are given as a reference to a trusted list (TS 119 172-2
    /// clause 4.22.2.1 b)), determined from the lists a host supplied.
    pub listed: Vec<ListedTrustPoint<'a>>,
}

/// What the search for a path to a policy's trust points found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// No instant was given to validate the path at: no host clock and no signature timestamp.
    NoInstant,
    /// The `SignedData` does not carry the certificate its signer names.
    NoSignerCertificate,
    /// No trust point's certificate could be read, so there was nothing to build a path to.
    NoTrustPoint,
    /// A path validated to a trust point within its length.
    Reached {
        /// Certificates on the path, the signer's included and the trust point excluded.
        length: usize,
        /// Members of that trust point this program does not process.
        unprocessed: Vec<&'static str>,
        /// The members of that trust point section 6.1 evaluated as its inputs, by name.
        evaluated: Vec<&'static str>,
        /// The policies the path is valid for under the trust point's acceptable policy set, in its
        /// domain — RFC 5280 section 6.1.6's output; `None` where the trust point states no set.
        policies: Option<Vec<Vec<u8>>>,
        /// `Some` where the path is the one the trust point mandates, holding the members of that
        /// trust point its content contradicted and which yielded to it (TS 119 172-2 clause
        /// 4.22.5.1 item 5); `None` where the path is built over the signature's certificates.
        mandated: Option<Vec<&'static str>>,
        /// The reference of the trusted list that determined the anchor the path ended at (TS 119
        /// 172-2 clause 4.22.2.1 b)); `None` where the anchor is a certificate the policy states.
        through_list: Option<String>,
    },
    /// A path validated over the certificates the trust point mandates, but this many of them are
    /// not on it, so it is not the path the policy says shall be used.
    MandatedPathNotFollowed {
        /// The mandated certificates the path left off.
        left_off: usize,
    },
    /// A path validated, but it holds more CA certificates below the trust point than its
    /// `pathLenConstraint` admits.
    Longer {
        /// The CA certificates below the trust point.
        intermediates: usize,
        /// The constraint.
        limit: i64,
    },
    /// Every chain built to a trust point was refused by RFC 5280 section 6.1, first refusal, with
    /// the members of that trust point section 6.1 evaluated as its inputs.
    Refused(PathRefusal, Vec<&'static str>),
    /// The only trust points a chain reached are past the instant they were reliable until.
    PastReliable {
        /// The instant as the policy spells it.
        until: String,
    },
    /// No chain from the signer's certificate reaches any trust point.
    NoChain,
    /// The search for a chain reached one of its bounds before any chain was found, so whether
    /// one exists is not known (review 2499's G10, ADR 6054).
    Cut(trust::SearchBound),
    /// The signature states no `signature-time-stamp` attribute, so there is no time-stamping
    /// authority whose path a time-stamp trust condition could judge.
    NoTimestamp,
    /// The signature's time-stamp token did not get past steps 1 to 3 of
    /// [`crate::timestamp::signature_timestamp_established`]: it would not read, its `TSTInfo` is
    /// not bound, or its signature does not verify — so no authority is authenticated by it.
    TimestampNotVerified(Unestablished),
    /// The token's imprint is not the digest of this signature (ETSI EN 319 122-1 clause 5.3),
    /// so its authority is not this signature's.
    TimestampAboutAnotherSignature,
    /// The condition was not searched: [`MAX_AUTHORITY_SEARCHES`] conditions already were.
    PastSearchBound,
}

/// One certificate of a validated path, as far as a policy's constraints read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathCertificate {
    /// The certificate's whole DER encoding, which RFC 5035 section 5.4.1.1's hash covers.
    pub encoding: Vec<u8>,
    /// The algorithm its issuer signed it under.
    pub signature_algorithm: Vec<u8>,
    /// Its subject key's length in bits, where this reader measures the family.
    pub key_bits: Option<usize>,
}

/// One certificate on a path and the key that signed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issued {
    /// The algorithm the issuer signed it under.
    pub algorithm: Vec<u8>,
    /// The issuer's key length in bits, where measured.
    pub issuer_key_bits: Option<usize>,
}

/// A path that validated to one of a policy's trust points, signer first and trust point last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    certificates: Vec<PathCertificate>,
}

impl Path {
    /// The certificates, signer first and trust point last.
    #[must_use]
    pub fn certificates(&self) -> &[PathCertificate] {
        &self.certificates
    }

    /// The signer's certificate and the key that signed it — what TR 102 272 clause 6.10's
    /// `eeCertAlgorithmConstraints` and TS 119 172-2 clause 4.29's signing-certificate usage
    /// constrain.
    #[must_use]
    pub fn end_entity(&self) -> Option<Issued> {
        self.issued(0)
    }

    /// Each CA certificate below the trust point and the key that signed it — what clause 6.10's
    /// `caCertAlgorithmConstraints` and clause 4.29's path-certificate usage constrain. The trust
    /// point itself is the policy's, not a certificate the path validation checked a signature on.
    #[must_use]
    pub fn authorities(&self) -> Vec<Issued> {
        (1..self.certificates.len().saturating_sub(1))
            .filter_map(|index| self.issued(index))
            .collect()
    }

    fn issued(&self, index: usize) -> Option<Issued> {
        let certificate = self.certificates.get(index)?;
        let issuer = self.certificates.get(index.checked_add(1)?)?;
        Some(Issued {
            algorithm: certificate.signature_algorithm.clone(),
            issuer_key_bits: issuer.key_bits,
        })
    }

    /// Whether the signature carries every certificate of the path below the trust point. A trust
    /// point that mandates a path (TS 119 172-2 clause 4.22.5.1 item 5) has the search build it over
    /// the policy's certificates, so a path found is not of itself one the signature holds.
    #[must_use]
    pub fn carried_by(&self, cms: &SignedData<'_>) -> bool {
        self.below_the_trust_point().iter().all(|certificate| {
            cms.certificates
                .iter()
                .any(|carried| carried.encoding() == certificate.encoding)
        })
    }

    /// The certificates of the path, without the trust point's.
    fn below_the_trust_point(&self) -> &[PathCertificate] {
        self.certificates
            .get(..self.certificates.len().saturating_sub(1))
            .unwrap_or(&[])
    }

    /// TR 102 272 clause 6.5.1's `fullPath` certificate reference: whether one signing-certificate
    /// attribute carries a hash of every certificate of the path below the trust point. RFC 5035
    /// section 5.4 evaluates the two attributes independently, so either one may meet it. `None`
    /// where neither attribute that is present can be read.
    #[must_use]
    pub fn referenced_by(&self, cms: &SignedData<'_>) -> Option<bool> {
        let below = self.below_the_trust_point();
        let covers = |hashes: &[CertificateHash<'_>]| {
            below.iter().all(|certificate| {
                hashes.iter().any(|reference| {
                    reference.digest.compute(&[&certificate.encoding]) == reference.hash
                })
            })
        };
        let read = [
            (cms.signing_certificate, Version::One),
            (cms.signing_certificate_v2, Version::Two),
        ]
        .into_iter()
        .filter_map(|(value, version)| value.map(|value| ess::certificate_hashes(value, version)))
        .collect::<Vec<_>>();
        if read.is_empty() {
            return Some(false);
        }
        if read.iter().flatten().any(|hashes| covers(hashes)) {
            return Some(true);
        }
        read.iter().all(Result::is_ok).then_some(false)
    }
}

/// The outcome of one condition's search: what was found, how many anchors could not be examined,
/// how many trust points were stated, and the path where one validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// What was found.
    pub found: Found,
    /// Trust anchors not searched: trusted-list references, unreadable certificates and trust
    /// points past [`MAX_TRUST_POINTS`]. Any of them might have met the condition, so a condition
    /// with one is never called broken.
    pub unexamined: usize,
    /// The path, where one validated to a trust point.
    pub path: Option<Path>,
}

impl Search {
    /// The condition's verdict.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        verdict(&self.found, self.unexamined)
    }
}

/// [`Search::verdict`], from its parts, as a finding is judged.
pub(super) fn verdict(found: &Found, unexamined: usize) -> Verdict {
    match found {
        Found::Reached { unprocessed, .. } if unprocessed.is_empty() => Verdict::Met,
        Found::Longer { .. } if unexamined == 0 => Verdict::Broken,
        Found::Refused(refusal, _) if unexamined == 0 && !is_limit(refusal) => Verdict::Broken,
        _ => Verdict::NotEvaluated,
    }
}

/// Whether a refusal is this program's limit rather than a defect of the path: an algorithm it
/// does not verify, an extension it does not process, one of its bounds, a name it cannot compare,
/// or its own search and walk disagreeing.
const fn is_limit(refusal: &PathRefusal) -> bool {
    matches!(
        refusal,
        PathRefusal::UnrecognisedCriticalExtension(_)
            | PathRefusal::ExtensionsUnread
            | PathRefusal::AlgorithmNotVerifiable(_)
            | PathRefusal::IssuerNameDoesNotChain
            | PathRefusal::PolicyTreeTooLarge
            | PathRefusal::ExtensionPastBound(_)
            | PathRefusal::SubtreeDistanceStated
            | PathRefusal::NameFormNotProcessed(_)
            | PathRefusal::NameComparisonUndecided(_)
    )
}

/// The name a sentence gives a stated acceptable policy set, with the reading [`implied`] makes of it.
pub(super) const ACCEPTABLE_POLICY_SET: &str = "acceptable policy set, which this program reads as requiring the path to be valid for one of its policies";

/// The inputs a trust point's path is validated under: the ones it states, and where it states an
/// acceptable policy set, section 6.1.1 (f)'s `initial-explicit-policy` set as well.
///
/// RFC 3125 section 6.6.1 and ETSI TS 119 172-2 clause 4.22.5.1 make the set the initial set of
/// certificate policies that are each acceptable under the signature policy, and RFC 5280 section
/// 6.1.5 lets a path whose certificates assert no policy succeed under it unless an explicit policy
/// is required. The owner's answer A796 reads a stated set as meaning no other path is acceptable,
/// so the set requires the path to be valid for one of its policies: `requireExplicitPolicy` 0,
/// the strictest count, for that trust point (ADR 2798).
fn implied(inputs: &PathInputs) -> Cow<'_, PathInputs> {
    if inputs.policy_set.is_none() || inputs.require_explicit_policy == Some(0) {
        return Cow::Borrowed(inputs);
    }
    Cow::Owned(PathInputs {
        require_explicit_policy: Some(0),
        ..inputs.clone()
    })
}

/// The members of a trust point that are section 6.1.1's inputs, by name, where stated.
fn evaluated(inputs: &PathInputs) -> Vec<&'static str> {
    let mut named = Vec::new();
    if inputs.policy_set.is_some() {
        named.push(ACCEPTABLE_POLICY_SET);
    }
    if inputs.name_constraints.is_some() {
        named.push("name constraints");
    }
    if inputs.require_explicit_policy.is_some() || inputs.inhibit_policy_mapping.is_some() {
        named.push("policy constraints");
    }
    named
}

/// The instant a policy's path is validated at: the one a host gave, else the instant an established
/// signature timestamp states, which is the instant the signing period is judged at too.
pub(super) fn instant(facts: &SignerFacts<'_>) -> Option<Instant> {
    facts.path_at.or_else(|| {
        facts
            .signing_time
            .as_ref()
            .filter(|time| time.source == TimeSource::SignatureTimestamp)
            .map(|time| time.instant)
    })
}

/// Searches for a path from the signer's certificate to one of `trees`' trust points.
#[must_use]
pub fn search(trees: &TrustTrees<'_>, cms: &SignedData<'_>, facts: &SignerFacts<'_>) -> Search {
    search_from(trees, cms, instant(facts), Purpose::Unstated, facts.lists)
}

/// Searches for a path from the certificate of the authority that issued the signature's
/// time-stamp token to one of `trees`' trust points — TR 102 272 clause 6.8's
/// `ttsCertificateTrustTrees`, TS 119 172-2 clause 4.25.1 item 3 b)'s (ADR 2720).
///
/// The token is the `signature-time-stamp` attribute's, which clause 6.8 says the condition applies
/// to, and only where its imprint is this signature's digest; it must get past steps 1 to 3 of
/// [`crate::timestamp::signature_timestamp_established`] before its signer is anybody's authority,
/// and the path is asked with RFC 3161 section 2.3's purpose, `id-kp-timeStamping`, at the instant
/// the signer's own path is.
#[must_use]
pub fn search_authority(
    trees: &TrustTrees<'_>,
    cms: &SignedData<'_>,
    facts: &SignerFacts<'_>,
) -> Search {
    let unexamined = unsearched(trees);
    let outcome = |found| Search {
        found,
        unexamined,
        path: None,
    };
    let (token, info) = match crate::timestamp::signature_timestamp_token(cms) {
        None => return outcome(Found::NoTimestamp),
        Some(Err(refused)) => return outcome(Found::TimestampNotVerified(refused)),
        Some(Ok(read)) => read,
    };
    if info.imprint_digest.compute(&[cms.signature]) != info.imprint {
        return outcome(Found::TimestampAboutAnotherSignature);
    }
    search_from(
        trees,
        &token,
        instant(facts),
        Purpose::TimeStamping,
        facts.lists,
    )
}

/// Trust anchors a search that stops before the trust points will not reach: each trusted-list
/// reference, and the certificate trust points past the bound.
fn unsearched(trees: &TrustTrees<'_>) -> usize {
    trees
        .listed
        .len()
        .saturating_add(trees.points.len().saturating_sub(MAX_TRUST_POINTS))
}

/// The search, from the certificate `cms`'s signer names over the certificates `cms` carries.
fn search_from(
    trees: &TrustTrees<'_>,
    cms: &SignedData<'_>,
    at: Option<Instant>,
    purpose: Purpose,
    lists: Option<Supplied<'_>>,
) -> Search {
    search_target(
        trees,
        cms,
        crate::signature::signer_certificate(cms),
        Asked { at, purpose, lists },
    )
}

/// What one search is asked under besides the trust points: the instant, the key purpose, and
/// the lists trusted-list references are resolved against.
#[derive(Clone, Copy)]
struct Asked<'l> {
    at: Option<Instant>,
    purpose: Purpose,
    lists: Option<Supplied<'l>>,
}

/// Searches for a path from `certificate`, one of those `cms` carries, to one of `trees`' trust
/// points at `at`, trusted-list references resolved against `lists`: RFC 5755 section 5 item 2's
/// path of an attribute authority's certificate, which no extended key usage restricts.
#[must_use]
pub fn search_certificate(
    trees: &TrustTrees<'_>,
    cms: &SignedData<'_>,
    certificate: crate::der::Value<'_>,
    at: Option<Instant>,
    lists: Option<Supplied<'_>>,
) -> Search {
    search_target(
        trees,
        cms,
        Some(certificate),
        Asked {
            at,
            purpose: Purpose::Unstated,
            lists,
        },
    )
}

/// The search from `signer` over the certificates `cms` carries.
#[expect(
    clippy::too_many_lines,
    reason = "one walk over the trust points that keeps the first outcome of each kind, and the \
              order those outcomes are ranked in after it; split apart, the five accumulators \
              would travel between functions and the ranking would be read away from the walk"
)]
fn search_target(
    trees: &TrustTrees<'_>,
    cms: &SignedData<'_>,
    signer: Option<crate::der::Value<'_>>,
    asked: Asked<'_>,
) -> Search {
    let Asked { at, purpose, lists } = asked;
    let unexamined = unsearched(trees);
    let outcome = |found, unexamined| Search {
        found,
        unexamined,
        path: None,
    };
    let Some(at) = at else {
        return outcome(Found::NoInstant, unexamined);
    };
    let Some(signer) = signer else {
        return outcome(Found::NoSignerCertificate, unexamined);
    };
    let Ok(target) = x509::read(signer) else {
        return outcome(Found::NoSignerCertificate, unexamined);
    };
    // The certificates the signature carries, and nothing else: a path the policy's full-path
    // requirement reads is the one the signature itself holds, unless a trust point mandates its
    // own, which [`pool`] puts in their place. All of them, as [`crate::cms`] kept them: the
    // search chooses its candidates by name before its own bound ([`trust::validate_constrained`]),
    // and a cut here in file order would let unrelated certificates listed first push the issuer
    // out before that choice (review 2499's G10b, ADR 6117).
    let carried: Vec<(&[u8], Certificate<'_>)> = cms
        .certificates
        .iter()
        .filter_map(|value| x509::read(*value).ok().map(|read| (value.encoding(), read)))
        .collect();
    let listed = listed_points(trees, lists, &target, &carried);
    let (points, mut unexamined) = listed.beside(trees);
    let mut readable = 0_usize;
    let mut longer = None;
    let mut not_followed = None;
    let mut refused = None;
    let mut past = None;
    let mut cut = None;
    for (point, through_list) in points.into_iter().take(MAX_TRUST_POINTS) {
        let Ok(anchor) = x509::parse(&point.certificate) else {
            unexamined = unexamined.saturating_add(1);
            continue;
        };
        let Some(pool) = pool(point, &carried) else {
            unexamined = unexamined.saturating_add(1);
            continue;
        };
        readable = readable.saturating_add(1);
        let Attempt {
            trust,
            path,
            left_off,
            policies,
            evaluated,
            mut yielded,
        } = attempt(point, &anchor, &pool, &target, signer, at, purpose);
        match trust {
            Trust::Anchored { length, .. } => {
                // EN 319 102-1 clause 5.2.6.4 steps 1 a) and 3): a trust anchor past its sunset
                // date makes the chain indeterminate rather than validated.
                if let Some(until) = &point.reliable_until
                    && at >= until.instant
                {
                    past.get_or_insert_with(|| until.spelled.clone());
                    continue;
                }
                if left_off > 0 {
                    not_followed.get_or_insert((Found::MandatedPathNotFollowed { left_off }, path));
                    continue;
                }
                let intermediates = length.saturating_sub(1);
                if let Some(limit) = point.path_length
                    && i64::try_from(intermediates).is_ok_and(|held| held > limit)
                {
                    if point.mandated_path.is_some() {
                        yielded.push("pathLenConstraint");
                    } else {
                        longer.get_or_insert((
                            Found::Longer {
                                intermediates,
                                limit,
                            },
                            path,
                        ));
                        continue;
                    }
                }
                return Search {
                    found: reached(point, length, policies, evaluated, yielded, through_list),
                    unexamined,
                    path: Some(path),
                };
            }
            Trust::Refused { refusal, .. } => {
                refused.get_or_insert((refusal, evaluated));
            }
            Trust::Cut { bound, refusal, .. } => {
                cut.get_or_insert(bound);
                if let Some(refusal) = refusal {
                    refused.get_or_insert((refusal, evaluated));
                }
            }
            Trust::NoPathToAnyAnchor { .. } | Trust::NoAnchorSupplied => {}
        }
    }
    if let Some((found, path)) = longer.or(not_followed) {
        return Search {
            found,
            unexamined,
            path: Some(path),
        };
    }
    let found = match (refused, past) {
        (Some((refusal, named)), _) if !is_limit(&refusal) => Found::Refused(refusal, named),
        (_, Some(until)) => Found::PastReliable { until },
        (Some((refusal, named)), None) => Found::Refused(refusal, named),
        (None, None) if readable == 0 && !listed.determined => Found::NoTrustPoint,
        (None, None) => Found::NoChain,
    };
    // A search a bound cut is reported as cut rather than as refused or chainless, as
    // `trust::validate_constrained` reports it: the paths it left unexamined may hold one that
    // validates (ADR 6054).
    let found = match (cut, found) {
        (Some(bound), Found::Refused(..) | Found::NoChain) => Found::Cut(bound),
        (_, found) => found,
    };
    outcome(found, unexamined)
}

/// [`Found::Reached`] for a path validated to `point`, with the members section 6.1 evaluated, the
/// policies the path is valid for where the trust point states an acceptable set, and the members
/// that yielded where the path is the one it mandates, and the reference of the trusted list that
/// determined the trust point where one did.
fn reached(
    point: &TrustPoint<'_>,
    length: usize,
    policies: trust::Policies,
    evaluated: Vec<&'static str>,
    yielded: Vec<&'static str>,
    through_list: Option<&str>,
) -> Found {
    Found::Reached {
        length,
        unprocessed: point.unprocessed.clone(),
        evaluated,
        policies: point
            .inputs
            .policy_set
            .is_some()
            .then_some(policies.user_constrained),
        mandated: point.mandated_path.is_some().then_some(yielded),
        through_list: through_list.map(str::to_owned),
    }
}

/// The trust points [`TrustTrees::listed`]'s references determine, each with its reference, and
/// the anchors not examined.
struct Listed<'r> {
    points: Vec<(TrustPoint<'static>, &'r str)>,
    /// References not resolved, and specific lists a referenced list of trusted lists points at
    /// that were not supplied, one each; references past [`MAX_TRUST_POINTS`].
    unexamined: usize,
    /// Whether any reference was resolved, so that the policy's anchors were determined even where
    /// none of them could end a path.
    determined: bool,
}

impl Listed<'_> {
    /// `trees`' certificate trust points and these, each with the reference that determined it,
    /// and the anchors not examined: these' own, and every trust point past [`MAX_TRUST_POINTS`].
    fn beside<'t>(
        &'t self,
        trees: &'t TrustTrees<'_>,
    ) -> (Vec<(&'t TrustPoint<'t>, Option<&'t str>)>, usize) {
        let points: Vec<(&TrustPoint<'_>, Option<&str>)> = trees
            .points
            .iter()
            .map(|point| (point, None))
            .chain(
                self.points
                    .iter()
                    .map(|(point, reference)| (point, Some(*reference))),
            )
            .collect();
        let unexamined = self
            .unexamined
            .saturating_add(points.len().saturating_sub(MAX_TRUST_POINTS));
        (points, unexamined)
    }
}

/// Clause 4.22.2.1 b)'s anchors for each of `trees`' references, through
/// [`crate::trusted_list::anchors`], kept where one could end a path from `target` over
/// `carried` or over the trust point's mandated certificates: its subject is the issuer one of
/// them names (module documentation).
fn listed_points<'r>(
    trees: &'r TrustTrees<'_>,
    lists: Option<Supplied<'_>>,
    target: &Certificate<'_>,
    carried: &[(&[u8], Certificate<'_>)],
) -> Listed<'r> {
    let mut listed = Listed {
        points: Vec::new(),
        unexamined: trees.listed.len().saturating_sub(MAX_TRUST_POINTS),
        determined: false,
    };
    for point in trees.listed.iter().take(MAX_TRUST_POINTS) {
        let Some(Ok(determined)) = lists.map(|lists| lists.anchors(&point.reference)) else {
            listed.unexamined = listed.unexamined.saturating_add(1);
            continue;
        };
        listed.determined = true;
        listed.unexamined = listed.unexamined.saturating_add(determined.missing.len());
        let mandated: Vec<Certificate<'_>> = point
            .mandated_path
            .iter()
            .flatten()
            .filter_map(|encoding| x509::parse(encoding).ok())
            .collect();
        let issuers: std::collections::HashSet<&[u8]> = std::iter::once(target.issuer)
            .chain(carried.iter().map(|(_, read)| read.issuer))
            .chain(mandated.iter().map(|read| read.issuer))
            .collect();
        for certificate in determined.certificates {
            if x509::parse(&certificate).is_ok_and(|read| issuers.contains(&read.subject)) {
                listed
                    .points
                    .push((point.point(certificate), point.reference.reference.as_str()));
            }
        }
    }
    listed
}

/// One trust point's validation, as [`search_target`] judges it.
struct Attempt {
    trust: Trust,
    /// The path that validated, owned; read only where `trust` is anchored.
    path: Path,
    /// The mandated certificates the path left off; zero where nothing is mandated.
    left_off: usize,
    policies: trust::Policies,
    /// The members section 6.1 evaluated as its inputs, by name.
    evaluated: Vec<&'static str>,
    /// The members that yielded to a mandated path, by name.
    yielded: Vec<&'static str>,
}

/// Validates the path to `point` over `pool`. Where the trust point mandates a path and its policy
/// and name inputs refuse it, clause 4.22.5.1 item 5 gives the path precedence, so it is validated
/// again under section 6.1.1's defaults and, where that validates, those inputs are the ones that
/// yielded.
fn attempt(
    point: &TrustPoint<'_>,
    anchor: &Certificate<'_>,
    pool: &[(&[u8], Certificate<'_>)],
    target: &Certificate<'_>,
    signer: crate::der::Value<'_>,
    at: Instant,
    purpose: Purpose,
) -> Attempt {
    // The policy's revocation requirement is its own finding; the path is asked without material.
    let material = Material::none();
    let others: Vec<Certificate<'_>> = pool.iter().map(|(_, read)| *read).collect();
    let held = [*anchor];
    let anchors = TrustAnchors::of(&held);
    let validate = |inputs: &PathInputs| {
        trust::validate_constrained(target, &others, &anchors, &material, at, purpose, inputs)
    };
    let mut validation = validate(&implied(&point.inputs));
    let mut evaluated = evaluated(&point.inputs);
    let mut yielded = Vec::new();
    if point.mandated_path.is_some()
        && !matches!(validation.trust, Trust::Anchored { .. })
        && !evaluated.is_empty()
    {
        let unconstrained = validate(&PathInputs::default());
        if matches!(unconstrained.trust, Trust::Anchored { .. }) {
            validation = unconstrained;
            yielded = std::mem::take(&mut evaluated);
        }
    }
    Attempt {
        path: owned_path(
            &validation.path,
            pool,
            target,
            signer,
            (&point.certificate, anchor),
        ),
        left_off: if point.mandated_path.is_some() {
            left_off(pool, &validation.path, target, &point.certificate)
        } else {
            0
        },
        trust: validation.trust,
        policies: validation.policies,
        evaluated,
        yielded,
    }
}

/// The certificates a path to `point` is built over: the ones the trust point mandates where it
/// mandates a path (clause 4.22.5.1 item 5), else the ones the signature carries. `None` where a
/// mandated certificate does not read, or the list holds more than the [`trust::MAX_PATH_LENGTH`]
/// certificates the walk builds a path of plus the trust point's own, so the mandated path cannot
/// be followed by this program and the trust point is counted unexamined.
fn pool<'p>(
    point: &'p TrustPoint<'_>,
    carried: &[(&'p [u8], Certificate<'p>)],
) -> Option<Vec<(&'p [u8], Certificate<'p>)>> {
    let Some(mandated) = &point.mandated_path else {
        return Some(carried.to_vec());
    };
    if mandated.len() > trust::MAX_PATH_LENGTH.saturating_add(1) {
        return None;
    }
    mandated
        .iter()
        .map(|encoding| x509::parse(encoding).ok().map(|read| (&**encoding, read)))
        .collect()
}

/// How many of the mandated certificates are not on the validated path. The signer's certificate
/// and the trust point's own are on every path to it, so a list that holds either is not short of
/// them.
fn left_off(
    pool: &[(&[u8], Certificate<'_>)],
    validated: &[&Certificate<'_>],
    target: &Certificate<'_>,
    trust_point: &[u8],
) -> usize {
    pool.iter()
        .filter(|(encoding, read)| {
            read.tbs != target.tbs
                && *encoding != trust_point
                && !validated.iter().any(|held| held.tbs == read.tbs)
        })
        .count()
}

/// The validated path, owned, with the trust point's certificate appended.
///
/// The trust point arrives as its encoding beside the certificate [`search`] read it as and
/// validated the path under, so it is appended from that reading: a trust point whose encoding
/// does not read never reaches here, because `search` counts it unexamined before asking any path
/// of it (ADR 6479).
fn owned_path(
    validated: &[&Certificate<'_>],
    pool: &[(&[u8], Certificate<'_>)],
    target: &Certificate<'_>,
    signer: crate::der::Value<'_>,
    (trust_point, anchor): (&[u8], &Certificate<'_>),
) -> Path {
    let mut certificates: Vec<PathCertificate> = validated
        .iter()
        .map(|certificate| {
            let encoding = if certificate.tbs == target.tbs {
                signer.encoding()
            } else {
                pool.iter()
                    .find(|(_, read)| read.tbs == certificate.tbs)
                    .map_or(&[][..], |(encoding, _)| *encoding)
            };
            PathCertificate {
                encoding: encoding.to_vec(),
                signature_algorithm: certificate.signature_algorithm.to_vec(),
                key_bits: key_bits(&certificate.public_key),
            }
        })
        .collect();
    certificates.push(PathCertificate {
        encoding: trust_point.to_vec(),
        signature_algorithm: anchor.signature_algorithm.to_vec(),
        key_bits: key_bits(&anchor.public_key),
    });
    Path { certificates }
}

/// A time-stamp trust condition's name constraints, judged on the authority's certificate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthorityName {
    /// Every name of the authority's certificate lies within the constraints.
    Within,
    /// A name lies outside them — RFC 5280 section 6.1.3 (b) or (c)'s test, applied to the one
    /// certificate the condition constrains.
    Outside(PathRefusal),
    /// The test could not be decided by this program.
    Undecided(PathRefusal),
    /// No path to the condition's trust points was found, so no authority's certificate is the one
    /// the condition constrains.
    NoAuthorityPath,
}

impl AuthorityName {
    /// The finding's verdict.
    #[must_use]
    pub const fn verdict(&self) -> Verdict {
        match self {
            Self::Within => Verdict::Met,
            Self::Outside(_) => Verdict::Broken,
            Self::Undecided(_) | Self::NoAuthorityPath => Verdict::NotEvaluated,
        }
    }
}

/// RFC 3125 section 6.8's `ttsNameConstraints` — "naming constraints on the trusted time-stamping
/// authority" — over the certificate of the authority whose path `search` found: its subject and
/// subject alternative names against the constraints, as RFC 5280 section 6.1.3 (b) and (c) test a
/// certificate against the subtrees above it (ADR 2724).
#[must_use]
pub fn authority_name(
    search: Option<&Search>,
    constraints: &names::NameConstraints,
) -> AuthorityName {
    use names::{NameRefusal, NameState};
    let Some(certificate) = search
        .and_then(|search| search.path.as_ref())
        .and_then(|path| path.certificates().first())
    else {
        return AuthorityName::NoAuthorityPath;
    };
    let Ok(read) = x509::parse(&certificate.encoding) else {
        return AuthorityName::NoAuthorityPath;
    };
    let mut state = NameState::default();
    if state.admit(constraints.clone()).is_err() {
        return AuthorityName::Undecided(PathRefusal::ExtensionPastBound("ttsNameConstraints"));
    }
    let Ok(held) = names::names_of(read.subject_encoding, read.extensions.subject_alt_name) else {
        return AuthorityName::Outside(PathRefusal::ExtensionUnreadable("subjectAltName"));
    };
    match state.check(&held) {
        Ok(()) => AuthorityName::Within,
        Err(NameRefusal::NotPermitted(form)) => {
            AuthorityName::Outside(PathRefusal::NameNotPermitted(names::form_word(form)))
        }
        Err(NameRefusal::Excluded(form)) => {
            AuthorityName::Outside(PathRefusal::NameExcluded(names::form_word(form)))
        }
        Err(NameRefusal::UriWithoutDomainHost) => {
            AuthorityName::Outside(PathRefusal::UriWithoutDomainHost)
        }
        Err(NameRefusal::FormNotProcessed(form)) => {
            AuthorityName::Undecided(PathRefusal::NameFormNotProcessed(names::form_word(form)))
        }
        Err(NameRefusal::Undecided(form)) => {
            AuthorityName::Undecided(PathRefusal::NameComparisonUndecided(names::form_word(form)))
        }
    }
}

/// The sentence for a time-stamp trust condition's name constraints.
pub(super) fn authority_name_sentence(
    f: &mut std::fmt::Formatter<'_>,
    condition: &str,
    outcome: &AuthorityName,
    verdict: &str,
) -> std::fmt::Result {
    write!(
        f,
        "the name constraints the policy's {condition} states on the time-stamping authority are {verdict}: "
    )?;
    match outcome {
        AuthorityName::Within => f.write_str(
            "every name of the authority's certificate lies within them, tested as RFC 5280 section 6.1.3 (b) and (c) test a certificate",
        ),
        AuthorityName::Outside(refusal) | AuthorityName::Undecided(refusal) => {
            write!(f, "{refusal}")
        }
        AuthorityName::NoAuthorityPath => f.write_str(
            "no path from the authority's certificate to the condition's trust points was found, so no certificate is the authority's",
        ),
    }
}

/// The sentence for one condition's search, with the verdict in its place.
pub(super) fn sentence(
    f: &mut std::fmt::Formatter<'_>,
    condition: &str,
    found: &Found,
    unexamined: usize,
    verdict: &str,
) -> std::fmt::Result {
    write!(f, "the policy's {condition} is {verdict}: ")?;
    path_words(f, condition, found, unexamined)
}

/// What a search found, as the part of a sentence after its verdict; `condition` decides whose
/// certificate the path is from.
pub(super) fn path_words(
    f: &mut std::fmt::Formatter<'_>,
    condition: &str,
    found: &Found,
    unexamined: usize,
) -> std::fmt::Result {
    let (whose, holder) = if condition == TIMESTAMP_TRUST {
        (
            "the time-stamping authority's",
            "the signature's time-stamp token",
        )
    } else if condition == ATTRIBUTE_TRUST {
        ("the attribute authority's", "the signature")
    } else {
        ("the signer's", "the signature")
    };
    match found {
        Found::NoInstant => f.write_str(
            "no instant was given to validate the path at, neither by a host's clock nor by a signature timestamp",
        )?,
        Found::NoSignerCertificate => {
            write!(f, "{holder} does not carry the certificate its signer names")?;
        }
        Found::NoTimestamp => f.write_str(
            "the signature states no signature-time-stamp attribute, which is the time-stamp TR 102 272 clause 6.8 applies the condition to, so no authority's path was asked",
        )?,
        Found::TimestampNotVerified(why) => write!(
            f,
            "the signature's time-stamp token authenticates no authority, because {}",
            unestablished_words(why)
        )?,
        Found::PastSearchBound => write!(
            f,
            "the policy states more trust conditions of this kind than the {MAX_AUTHORITY_SEARCHES} this program searches for one signature, and this one is past them"
        )?,
        Found::TimestampAboutAnotherSignature => f.write_str(
            "the imprint of the signature's time-stamp token is not the digest of this signature (ETSI EN 319 122-1 clause 5.3), so its authority is not this signature's",
        )?,
        Found::NoTrustPoint => f.write_str(
            "none of the trust points the policy states is a certificate this program reads",
        )?,
        Found::Reached {
            length,
            unprocessed,
            evaluated,
            policies,
            mandated,
            through_list,
        } => {
            reached_words(
                f,
                *length,
                whose,
                unprocessed,
                evaluated,
                policies.as_deref(),
                mandated.as_deref(),
            )?;
            listed_words(f, through_list.as_deref())?;
        }
        Found::MandatedPathNotFollowed { left_off } => write!(
            f,
            "a path from {whose} certificate validates to one of the policy's own trust points over the certificates that trust point mandates, but {left_off} of them are not on it, so it is not the certification path TS 119 172-2 clause 4.22.5.1 item 5 says shall be used"
        )?,
        Found::Longer {
            intermediates,
            limit,
        } => write!(
            f,
            "the path to the policy's trust point holds {intermediates} CA certificate(s) below it, and its pathLenConstraint admits {limit}"
        )?,
        Found::Refused(refusal, named) => {
            write!(
                f,
                "a chain to one of the policy's own trust points was refused by RFC 5280 section 6.1: {refusal}"
            )?;
            if !named.is_empty() {
                write!(
                    f,
                    " (that trust point states its {}, which section 6.1 evaluates as its inputs)",
                    named.join(", ")
                )?;
            }
        }
        Found::PastReliable { until } => write!(
            f,
            "the only trust point a path reached was reliable until {until}, which is before the instant validated at, so the path is indeterminate (ETSI EN 319 102-1 clause 5.2.6.4)"
        )?,
        Found::Cut(bound) => write!(
            f,
            "no chain from {whose} certificate reached any of the policy's own trust points before the search stopped at its bound — {bound} — so whether one exists is not known, which ETSI EN 319 102-1 clause 5.2.6.4 calls indeterminate"
        )?,
        Found::NoChain => write!(
            f,
            "no chain from {whose} certificate over the certificates {holder} carries reaches any of the policy's own trust points, which ETSI EN 319 102-1 clause 5.2.6.4 calls indeterminate"
        )?,
    }
    if unexamined > 0
        && !matches!(found, Found::Reached { unprocessed, .. } if unprocessed.is_empty())
    {
        write!(
            f,
            "; {unexamined} of its trust anchors were not searched — a trusted list it references that you did not supply or that was not authenticated, a certificate it does not read, or one past the {MAX_TRUST_POINTS} it searches"
        )?;
    }
    Ok(())
}

/// Where a path ended at an anchor a trusted list determined, which list (clause 4.22.2.1 b)).
fn listed_words(f: &mut std::fmt::Formatter<'_>, through_list: Option<&str>) -> std::fmt::Result {
    match through_list {
        Some(reference) => write!(
            f,
            "; that trust point's anchor is the certificate of a service the trusted list {reference} the policy references holds, determined from the lists you supplied (TS 119 172-2 clause 4.22.2.1 b))"
        ),
        None => Ok(()),
    }
}

/// The sentence's middle for [`Found::Reached`].
fn reached_words(
    f: &mut std::fmt::Formatter<'_>,
    length: usize,
    whose: &str,
    unprocessed: &[&'static str],
    evaluated: &[&'static str],
    policies: Option<&[Vec<u8>]>,
    mandated: Option<&[&'static str]>,
) -> std::fmt::Result {
    write!(
        f,
        "a path of {length} certificate(s) from {whose} validates to one of the policy's own trust points under RFC 5280 section 6.1"
    )?;
    match mandated {
        Some([]) => f.write_str(
            ", over the certification path that trust point mandates (TS 119 172-2 clause 4.22.5.1 item 5)",
        )?,
        Some(yielded) => write!(
            f,
            ", over the certification path that trust point mandates, whose content contradicts its {}, and TS 119 172-2 clause 4.22.5.1 item 5 gives the mandated path preference",
            yielded.join(", ")
        )?,
        None => {}
    }
    if !evaluated.is_empty() {
        write!(
            f,
            ", with that trust point's {} evaluated as section 6.1.1's inputs",
            evaluated.join(", ")
        )?;
    }
    match policies {
        Some([]) => f.write_str(", for none of the policies of its acceptable set")?,
        Some(policies) => {
            let dotted: Vec<String> = policies
                .iter()
                .map(|oid| {
                    x509::dotted(oid).unwrap_or_else(|| "an unreadable identifier".to_owned())
                })
                .collect();
            write!(
                f,
                ", for the policies {} of its acceptable set",
                dotted.join(", ")
            )?;
        }
        None => {}
    }
    if !unprocessed.is_empty() {
        write!(
            f,
            ", but that trust point also states its {}, which this program's path validation does not process",
            unprocessed.join(", ")
        )?;
    }
    Ok(())
}

/// Why a time-stamp token authenticates nobody, in a sentence's words.
fn unestablished_words(why: &Unestablished) -> String {
    match why {
        Unestablished::TokenUnreadable(refusal) => format!("it would not read: {refusal}"),
        Unestablished::ContentNotBoundToTheSignature => {
            "its signed attributes do not commit to its TSTInfo (RFC 5652 section 5.6)".to_owned()
        }
        Unestablished::NoMessageDigestAttribute => {
            "it states signed attributes and no message-digest among them (RFC 5652 section 11.2)"
                .to_owned()
        }
        Unestablished::SignatureNotVerified(_) => "its own signature does not verify".to_owned(),
        // Neither is reached by steps 1 to 3 over a signature-time-stamp attribute; each is
        // worded for completeness rather than left to a catch-all.
        Unestablished::NotADocumentTimestamp => "it is not a time-stamp token".to_owned(),
        Unestablished::AuthorityNotEstablished(_) => {
            "its authority's path was not established".to_owned()
        }
    }
}

/// The sentence for one issued certificate's algorithm against a list, used by both syntaxes.
pub(super) fn issued_words(algorithm: &str, issuer_key_bits: Option<usize>) -> String {
    match issuer_key_bits {
        Some(bits) => format!("{algorithm} by a {bits}-bit issuer key"),
        None => format!("{algorithm} by an issuer key whose length is not measured"),
    }
}

#[cfg(test)]
pub(super) mod tests;
