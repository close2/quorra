//! RFC 5280 section 5's certificate revocation lists and RFC 6960's OCSP responses, read from
//! §12.8.4's document security store and applied to a certification path.
//!
//! # Why this can exist without a network
//!
//! RFC 5280 section 6.1.3 (a)(3) is the one step of path validation [`crate::trust`] does not
//! take — "the certificate is not revoked" — and every ledger row that named it also named a
//! network, because a CRL is normally fetched from a distribution point and an OCSP response from
//! a responder. §12.8.4.2 is the clause that removes the network from the question: the material
//! is carried *inside the file*, so that a signature stays checkable after the servers that would
//! have answered are gone.
//!
//! > A PDF signature may not be successfully verified unless its collateral validation components
//! > are preserved, e.g., certificates, CRLs, timestamp tokens, revocation lists, and OCSP
//! > responses.
//!
//! Table 261's `/CRLs` and `/OCSPs` are those components, each "an array of indirect references to
//! streams" holding a DER encoding, and [`crate::signature::security_store`] is what reads them
//! out. **Nothing in this module opens a socket**, and nothing in it will: material that is neither
//! in the document nor handed in by a host is material this program does not have, which is what
//! [`Revocation::Unknown`] says. [`wanted`] names where more can be had — RFC 5280's distribution
//! points and OCSP responders — for a host that may fetch it at the reader's level, and what the
//! host hands back is read by [`Material::read`] and verified exactly as stored material is (ADR
//! 4197).
//!
//! # What the answer may be, and which way it is wrong
//!
//! **Absence of evidence is [`Revocation::Unknown`] and never [`Revocation::Good`]**, at every
//! level: a certificate no CRL covers, a CRL whose signature does not verify under the key that
//! issued the certificate, a response whose responder is not authorised under RFC 6960 section
//! 4.2.2.2, a list this reader could not walk to its end. RFC 5280 section 6.3.3 ends the same
//! way — "if the revocation status has still not been determined, then return the `cert_status`
//! UNDETERMINED" — and a `Good` computed from material nobody checked would be worse than no
//! answer at all, because it reads as the one thing this program has never said.
//!
//! **A `Revoked` stands even where the material is stale**, which is the deliberate asymmetry: a
//! revocation is a statement its issuer made and an expiry window does not withdraw it, while a
//! "not on this list" older than the list's own `nextUpdate` says nothing about today. So the
//! freshness test turns a `Good` into an [`Undetermined::Stale`] and leaves a `Revoked` alone.
//! ADR 1067 section 3.
//!
//! # Section 6.3.3 whole, and the one input it leaves out
//!
//! RFC 5280 section 6.3.3 walks the certificate's distribution points and, for each, the lists
//! that serve it, "until either the certificate status is determined to be revoked or sufficient
//! CRLs have been checked to cover all reason codes"; then it repeats with "any available CRLs not
//! specified in a distribution point but issued by the certificate issuer", under "a DP with both
//! the reasons and the cRLIssuer fields omitted and a distribution point name of the certificate
//! issuer". A DSS says of no list which point it came from, so every point — the certificate's
//! own, then that assumed one — is tried against every list (ADR 4223):
//!
//! - (b)(1) and (b)(2) compare the list's issuer and its issuing distribution point (section 5.2.5)
//!   with the point — the `cRLIssuer` of an indirect point, the point's names, and the three
//!   booleans that confine a list to end-entity, authority or attribute certificates;
//! - (d) and (l) intersect and accumulate the reasons, so a list partitioned by reason answers
//!   `Good` only together with lists covering the rest ([`Undetermined::NotAllReasons`]);
//! - (f) takes the certificate issuer's key where it signed the list, whose path [`crate::trust`]
//!   has already validated, and an indirect list's issuer only where the caller validated its path
//!   to the same anchor ([`Scope::crl_signers`]); then `cRLSign`;
//! - (g) is the arithmetic, (j) the search by issuer and serial under section 5.3.3's
//!   `certificateIssuer`, and (k) turns `removeFromCRL` back into unrevoked.
//!
//! "The certificate issuer" is every name the certificate gives its issuer — the `issuer` field and
//! section 4.2.1.7's `issuerAltName` — both in the assumed point's `fullName` and in (j)'s
//! attribution (ADR 4248).
//!
//! **Delta CRLs are not applied, and that is a choice** (ADR 4249): `use-deltas` is an input the
//! relying party sets (section 6.3.1 (b)), nothing this program reads sets it, and this module sets
//! it false, so (a)(2), (c), (h) and (i) are not taken, and a delta CRL's critical
//! `deltaCRLIndicator` is an unrecognised critical extension like any other. It is said as the
//! delta it marks: [`Undetermined::DeltaNotApplied`] where nothing else answers, and the report on
//! the signer's certificate names every delta set aside where something else did
//! ([`crate::verdict::applicability::TimeKind::DeltaListSetAside`]).
//!
//! **Every other unrecognised critical CRL extension is refused rather than processed, on section
//! 5.2.5's own instruction**: "implementations that do not support this extension MUST either
//! treat the status of any certificate not listed on this CRL as unknown or locate another CRL that
//! does not contain any unrecognized critical extensions." This reader takes the first branch, for
//! every unrecognised critical CRL extension — the same argument [`crate::trust`] makes for a
//! certificate's.
//!
//! # The bounds, because every byte here is a stranger's
//!
//! [`crate::der`] caps a value at [`crate::der::MAX_VALUE`], so a list is bounded before this
//! module sees it; on top of that [`MAX_REVOKED_ENTRIES`] bounds the search through one CRL's
//! entries, [`MAX_SINGLE_RESPONSES`] how many statuses one response may state, and
//! [`MAX_RESPONDER_CERTIFICATES`] how many certificates a response may offer as its signer's.
//! A search that hits a bound reports [`Undetermined`] rather than what it managed, for the reason
//! the module's first section gives.

use crate::certificate_signature::is_of_another_family;
use crate::cms::{ADBE_REVOCATION_INFO_ARCHIVAL, Digest, SignedData};
use crate::der::{self, DerError, INTEGER, NotCanonical, OCTET_STRING, Reader, SEQUENCE, Value};
use crate::x509::{self, Certificate, Instant, KeyUsage, PublicKey, ReasonFlags};

pub mod wanted;

/// X.690's `BIT STRING`, primitive and universal.
const BIT_STRING: u8 = 0x03;

/// X.690's `ENUMERATED`, primitive and universal — RFC 5280 section 5.3.1's `CRLReason`.
const ENUMERATED: u8 = 0x0A;

/// X.690's `BOOLEAN`, primitive and universal.
const BOOLEAN: u8 = 0x01;

/// RFC 5280 section 5.3.1's `id-ce-cRLReasons`, `{ id-ce 21 }` — 2.5.29.21.
const CRL_REASONS: &[u8] = &[0x55, 0x1D, 0x15];

/// RFC 6960 section 4.2.1's `id-pkix-ocsp-basic`, 1.3.6.1.5.5.7.48.1.1.
const OCSP_BASIC: &[u8] = &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01, 0x01];

/// RFC 5280 section 4.2.1.12's `id-kp-OCSPSigning`, `{ id-kp 9 }` — 1.3.6.1.5.5.7.3.9.
const OCSP_SIGNING: &[u8] = &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x09];

/// How many entries of one CRL's `revokedCertificates` are walked before the search gives up.
///
/// RFC 5280 states no ceiling, so this is a bound on work over a stranger's bytes rather than a
/// reading of the standard — and [`crate::der::MAX_VALUE`] already caps the whole encoding at two
/// mebibytes, which is about sixty thousand entries of the shape section 5.1.2.6 describes. This
/// is therefore a belt to that brace and is set above what the brace admits, so that a list which
/// fits in a document is never cut short by *this* number.
pub const MAX_REVOKED_ENTRIES: usize = 100_000;

/// How many `SingleResponse` values one `BasicOCSPResponse` may state.
///
/// A response answers a request, and RFC 6960 section 4.1.1's `requestList` is one entry per
/// certificate asked about; a DSS's responses in practice hold one. The bound is generous by three
/// orders of magnitude and exists because nothing in the RFC forbids a thousand.
pub const MAX_SINGLE_RESPONSES: usize = 256;

/// How many certificates one `BasicOCSPResponse`'s `certs` member may offer.
///
/// RFC 6960 section 4.2.1: "The responder MAY include certificates in the certs field of
/// BasicOCSPResponse that help the OCSP client verify the responder's signature." What is being
/// searched is a delegation, which is one certificate and its issuers.
#[expect(
    clippy::doc_markdown,
    reason = "the sentence quotes RFC 6960 section 4.2.1 verbatim, and a quotation is not marked up"
)]
pub const MAX_RESPONDER_CERTIFICATES: usize = 16;

/// How many extensions one CRL, or one `SingleResponse`, is walked for.
///
/// The same reasoning as [`crate::x509::MAX_EXTENSIONS`]: a walk that stopped early could not
/// claim there was no critical extension it did not recognise, so the bound is reported rather
/// than silently applied.
pub const MAX_EXTENSIONS: usize = 32;

/// Why a piece of revocation material would not read.
///
/// Every variant is a refusal by name rather than a value quietly dropped, which is what
/// `CLAUDE.md` principle 1 asks of a parser over untrusted input and what lets
/// [`crate::signature::SecurityStore`] say which of a document's entries it could not use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum MaterialRefusal {
    /// The encoding departs from one of ITU-T X.690's distinguished encoding rules.
    ///
    /// Table 261 says each stream holds "a DER-encoded Certificate Revocation List (CRL)" or "a
    /// DER-encoded Online Certificate Status Protocol (OCSP) response", and RFC 6960 section 4.2.1
    /// says "\[t]he value for response SHALL be the DER encoding of BasicOCSPResponse". What the
    /// signature covers is an extent, and an extent found by scanning for an end-of-contents
    /// marker is not one its issuer pinned — the argument [`crate::trust`] already makes for a
    /// certificate.
    #[error("the material departs from DER: {0}")]
    #[expect(
        clippy::doc_markdown,
        reason = "the sentence quotes RFC 6960 section 4.2.1 verbatim, and a quotation is not marked up"
    )]
    NotDerEncoded(NotCanonical),
    /// The ASN.1 would not read at all.
    #[error("the material is not readable ASN.1: {0}")]
    Unreadable(#[from] DerError),
    /// The outer shape is not RFC 5280 section 5.1's `CertificateList`.
    #[error("the material is not an RFC 5280 CertificateList")]
    NotACertificateList,
    /// The outer shape is not RFC 6960 section 4.2.1's `OCSPResponse`.
    #[error("the material is not an RFC 6960 OCSPResponse")]
    NotAnOcspResponse,
    /// `responseStatus` was not `successful (0)`, so RFC 6960 section 4.2.1 says there is nothing
    /// inside: "If the value of responseStatus is one of the error conditions, the responseBytes
    /// field is not set."
    #[error("the OCSP response states responseStatus {0}, which carries no status information")]
    ResponseNotSuccessful(u8),
    /// `responseType` is not `id-pkix-ocsp-basic`, which is the only one RFC 6960 section 4.2.1
    /// requires a client to process.
    #[error("the OCSP response states a response type this reader does not process")]
    ResponseTypeNotBasic,
    /// A date in the material is not one this reader can place on a line.
    #[error("a date in the material is not readable")]
    DateUnreadable,
    /// A CRL's `issuingDistributionPoint` (RFC 5280 section 5.2.5) or an entry's
    /// `certificateIssuer` (section 5.3.3) is not the structure the clause gives it, so the list's
    /// scope, or which authority an entry speaks for, cannot be read.
    #[error("a revocation list states a scope or an entry's issuer that will not read: {0}")]
    ScopeUnreadable(x509::X509Error),
}

/// RFC 5280 section 5.3.1's `CRLReason`, by the name the ENUMERATED spells.
///
/// The numbers are the clause's own: "unspecified (0), keyCompromise (1), cACompromise (2),
/// affiliationChanged (3), superseded (4), cessationOfOperation (5), certificateHold (6), — value
/// 7 is not used — removeFromCRL (8), privilegeWithdrawn (9), aACompromise (10)". §12.8.3.4.8 reads
/// two of them by name, which is why this is an enumeration here rather than a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RevocationReason {
    /// `unspecified (0)`.
    Unspecified,
    /// `keyCompromise (1)`. §12.8.3.4.8 names it.
    KeyCompromise,
    /// `cACompromise (2)`. §12.8.3.4.8 names it.
    CaCompromise,
    /// `affiliationChanged (3)`.
    AffiliationChanged,
    /// `superseded (4)`.
    Superseded,
    /// `cessationOfOperation (5)`.
    CessationOfOperation,
    /// `certificateHold (6)`.
    CertificateHold,
    /// `removeFromCRL (8)`, which section 6.3.3 (k) turns back into unrevoked.
    RemoveFromCrl,
    /// `privilegeWithdrawn (9)`.
    PrivilegeWithdrawn,
    /// `aACompromise (10)`.
    AaCompromise,
    /// A number the clause does not assign, kept as the file states it.
    ///
    /// Not an error: a reason this reader does not name still means *revoked*, and dropping the
    /// entry because its reason was unfamiliar would turn a revocation into silence.
    Unassigned(u8),
}

impl RevocationReason {
    /// The reason an `ENUMERATED`'s octet names.
    #[must_use]
    pub const fn from_code(code: u8) -> Self {
        match code {
            0 => Self::Unspecified,
            1 => Self::KeyCompromise,
            2 => Self::CaCompromise,
            3 => Self::AffiliationChanged,
            4 => Self::Superseded,
            5 => Self::CessationOfOperation,
            6 => Self::CertificateHold,
            8 => Self::RemoveFromCrl,
            9 => Self::PrivilegeWithdrawn,
            10 => Self::AaCompromise,
            other => Self::Unassigned(other),
        }
    }

    /// The clause's own word for this reason.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unspecified => "unspecified",
            Self::KeyCompromise => "keyCompromise",
            Self::CaCompromise => "cACompromise",
            Self::AffiliationChanged => "affiliationChanged",
            Self::Superseded => "superseded",
            Self::CessationOfOperation => "cessationOfOperation",
            Self::CertificateHold => "certificateHold",
            Self::RemoveFromCrl => "removeFromCRL",
            Self::PrivilegeWithdrawn => "privilegeWithdrawn",
            Self::AaCompromise => "aACompromise",
            Self::Unassigned(_) => "a reason RFC 5280 section 5.3.1 does not assign",
        }
    }
}

/// Which kind of material an answer came off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Evidence {
    /// A CRL from §12.8.4.3's `/CRLs`.
    CertificateRevocationList,
    /// An OCSP response from §12.8.4.3's `/OCSPs`.
    OcspResponse,
}

impl Evidence {
    /// The words a report uses for this kind of material.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CertificateRevocationList => "a certificate revocation list",
            Self::OcspResponse => "an OCSP response",
        }
    }
}

/// Why no revocation status could be determined — RFC 5280 section 6.3.3's `UNDETERMINED`, with
/// the reason kept rather than collapsed.
///
/// **Every variant here is a sentence about this program or about the document, and none of them
/// is a sentence about the certificate.** That distinction is the whole discipline: a reader who
/// is told "unknown" has been told something true, and a reader told "good" because a list was
/// missing has been told something false.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Undetermined {
    /// The document carries no CRL and no OCSP response at all.
    #[error("this document carries no revocation material")]
    NoMaterial,
    /// No CRL from this certificate's issuer, and no OCSP response naming this certificate.
    #[error("no revocation material in this document covers that certificate")]
    NotCovered,
    /// A CRL or a response that would have covered it did not verify under the issuer's key.
    #[error(
        "the revocation material covering that certificate does not verify under the key that issued it"
    )]
    NotUnderIssuersKey,
    /// The signature on the material is one this program does not compute, named by its identifier.
    #[error("the revocation material covering that certificate is signed with {0}")]
    AlgorithmNotVerifiable(crate::certificate_signature::Unverified),
    /// An OCSP response's signer is not an authorised responder under RFC 6960 section 4.2.2.2.
    #[error(
        "the OCSP response covering that certificate was not signed by an authorised responder"
    )]
    ResponderNotAuthorised,
    /// The delegate that signed an OCSP response had a certificate whose validity period does not
    /// include the response's `producedAt` (RFC 5280 section 6.1.3 (a)(2)).
    #[error(
        "the OCSP response covering that certificate was signed by a responder whose own \
         certificate was not valid when it answered"
    )]
    ResponderNotValidWhenItAnswered,
    /// The CRL issuer's certificate states a `keyUsage` without `cRLSign` — section 6.3.3 (f).
    #[error("the issuer's certificate states a key usage that forbids signing revocation lists")]
    KeyUsageForbidsCrlSigning,
    /// The material's own validity window does not contain the instant asked about.
    #[error(
        "the revocation material covering that certificate was not current at the instant asked about"
    )]
    Stale,
    /// The material was issued before the instant a signature policy requires it to postdate.
    #[error(
        "the revocation material covering that certificate was issued before the time the signature policy requires of it"
    )]
    IssuedBeforeRequired,
    /// A CRL carries a critical extension this reader does not recognise — section 5.2.5's own
    /// instruction, and the issuing distribution point is the case it is written about — or one
    /// of its entries a critical entry extension, which section 5.3 answers the same way.
    #[error(
        "a revocation list states the critical extension {0}, so a certificate it does not list has an unknown status"
    )]
    UnrecognisedCriticalExtension(String),
    /// A search hit one of this module's bounds, so "not listed" could not be established.
    #[error("the revocation material covering that certificate is larger than this reader walks")]
    TooLarge,
    /// The material would not read.
    #[error("the revocation material covering that certificate would not read: {0}")]
    Unreadable(MaterialRefusal),
    /// The material that would answer "good" was issued after the certificate expired and its
    /// issuer does not state that it keeps expired certificates' notices, so its silence about the
    /// certificate is no evidence (RFC 5280 section 3.3, RFC 6960 section 4.4.4, ETSI EN 319 102-1
    /// clause 5.6.2.2.4 NOTE 3; ADR 4364).
    #[error(
        "the revocation material covering that certificate was issued after the certificate expired, and its issuer does not say it keeps the notices of expired certificates"
    )]
    IssuedAfterExpiry,
    /// An authorised OCSP response names the certificate and states no archive cutoff, so it says
    /// nothing about how long its responder retains a notice (RFC 6960 section 4.4.4).
    #[error("the OCSP response covering that certificate states no archive cutoff")]
    NoArchiveCutoff,
    /// The latest material about the certificate puts it on hold: RFC 5280 section 5.3.1's
    /// `certificateHold`, the one reason that may be lifted.
    ///
    /// ETSI EN 319 102-1 clause 5.2.6.4 step 4) c) makes a certificate "determined to be on hold"
    /// INDETERMINATE with the sub-indication `TRY_LATER`, and returns the suspension time — not a
    /// revocation, and not an absence of material either (review 2319 G07, ADR 3939).
    #[error(
        "the latest revocation material about that certificate puts it on hold, a suspension that may yet be lifted or made a revocation, from {} seconds after the epoch",
        .since.unix_seconds()
    )]
    OnHold {
        /// When the hold took effect, as the material states it.
        since: Instant,
    },
    /// A CRL from the certificate's issuer states an issuing distribution point whose scope
    /// leaves the certificate out — section 6.3.3 (b)(2) — so the list says nothing about it.
    #[error(
        "a revocation list from that certificate's issuer states a scope that leaves the certificate out"
    )]
    ScopedByDistributionPoint,
    /// An indirect CRL would cover the certificate, and no certificate of the CRL's issuer was
    /// validated to the trust anchor the certificate's own path ends at — section 6.3.3 (f): "The
    /// trust anchor for the certification path MUST be the same as the trust anchor used to
    /// validate the target certificate."
    #[error(
        "an indirect revocation list covers that certificate, and its issuer has no certificate validated to the same trust anchor"
    )]
    CrlIssuerNotValidated,
    /// The lists that cover the certificate each cover only some reasons, and together they do not
    /// cover all of them: section 6.3.3's `reasons_mask` never reached all-reasons.
    #[error(
        "the revocation lists covering that certificate are partitioned by reason, and the ones this document holds do not cover every reason"
    )]
    NotAllReasons,
    /// The list that covers the certificate is a delta CRL — section 5.2.4's `deltaCRLIndicator`
    /// — and this program sets section 6.3.1 (b)'s `use-deltas` false (ADR 4249), so the delta is
    /// set aside: its entries still revoke, and its silence says nothing.
    #[error(
        "a delta revocation list covers that certificate, and this program does not apply delta lists, so a certificate it does not list has an unknown status"
    )]
    DeltaNotApplied,
}

/// What this program can say about RFC 5280 section 6.1.3 (a)(3) — "the certificate is not
/// revoked" — for a whole certification path.
///
/// **No variant says *valid***, which is the discipline [`crate::trust::Trust`] and
/// [`crate::signature::Authenticity`] already keep. Revocation is one input to a verdict, and the
/// verdict is [`crate::verdict`]'s, reached only on a path to an anchor a host supplied (ADRs
/// 1039, 1076); so a `Good` here means "the material in this file says this certificate was not
/// revoked", and nothing about whether the signer is anybody.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Revocation {
    /// Nothing was asked, because the caller supplied no material or the path holds no
    /// certificate to ask about — a target accepted as the anchor it represents
    /// ([`crate::trust::EndEntityAnchors::Unconstrained`], or
    /// [`crate::trust::EndEntityAnchors::Current`] where no certificate the document carries
    /// issued it, ADR 4160).
    ///
    /// Distinct from [`Self::Unknown`] with [`Undetermined::NoMaterial`], and the difference is
    /// which of two programs is being described: this variant says *this call did not ask*, and
    /// that one says *the document does not answer*.
    NotChecked,
    /// Every certificate on the path is covered by material that verified, and none is revoked.
    Good {
        /// What the answer came off, for the certificate that was hardest to answer.
        from: Evidence,
        /// How many certificates on the path were covered, the target included.
        covered: usize,
    },
    /// A certificate on the path is revoked, and this is what said so.
    Revoked {
        /// When the issuer says the revocation took effect — a CRL entry's `revocationDate` or an
        /// OCSP `RevokedInfo`'s `revocationTime`.
        at: Instant,
        /// RFC 5280 section 5.3.2's `invalidityDate`, where a CRL entry states one.
        ///
        /// Kept apart from [`Self::Revoked::at`] because the clause keeps them apart: the
        /// revocation date "is the date at which the CA processed the revocation" and this is when
        /// the certificate is known or suspected to have become invalid, which "may be earlier".
        /// A caller asking whether the certificate was good at some past instant wants the earlier
        /// of the two; one asking when the CA acted wants `at`. No OCSP response carries this —
        /// RFC 6960's `RevokedInfo` has no such field — so it is `None` for every `OcspResponse`.
        invalid_from: Option<Instant>,
        /// The reason, where the material states one. RFC 5280 section 5.3.1 says it may not: the
        /// reason code extension "SHOULD be absent instead of using the unspecified (0)
        /// reasonCode value".
        reason: Option<RevocationReason>,
        /// What said so.
        from: Evidence,
        /// How far down the path the revoked certificate is, the target being 0.
        position: usize,
    },
    /// No status could be determined for at least one certificate on the path.
    Unknown {
        /// Why — RFC 5280 section 6.3.3's `UNDETERMINED` with its reason kept.
        why: Undetermined,
        /// How far down the path the certificate is, the target being 0.
        position: usize,
    },
}

/// RFC 5280 section 5.1's `CertificateList`, read for what a status decision needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CertificateList<'a> {
    /// `tbsCertList.issuer`'s contents — the encoded `Name`, compared and never decoded, exactly
    /// as [`x509::Certificate::issuer`] is.
    pub issuer: &'a [u8],
    /// `tbsCertList.thisUpdate` — "the issue date of this CRL" (section 5.1.2.4).
    pub this_update: Instant,
    /// `tbsCertList.nextUpdate`, which section 5.1.2.5 makes optional in the ASN.1 and required of
    /// a conforming issuer: "Conforming CRL issuers MUST include the nextUpdate field in all
    /// CRLs. Note that the ASN.1 syntax of TBSCertList describes this field as OPTIONAL".
    #[expect(
        clippy::doc_markdown,
        reason = "the sentence quotes RFC 5280 section 5.1.2.5 verbatim, and a quotation is not marked up"
    )]
    pub next_update: Option<Instant>,
    /// `tbsCertList.revokedCertificates`, unwalked — the search is [`Self::entry_for`].
    revoked: Option<Value<'a>>,
    /// `tbsCertList`'s own encoding, which is what the signature covers.
    pub tbs: &'a [u8],
    /// The outer `signatureAlgorithm`'s object identifier.
    pub signature_algorithm: &'a [u8],
    /// The outer `signatureAlgorithm`'s `parameters`, where it states any.
    pub signature_parameters: Option<Value<'a>>,
    /// `signatureValue`'s octets.
    pub signature: &'a [u8],
    /// The first critical `crlExtensions` entry this reader does not recognise.
    ///
    /// Section 5.2.5's instruction is what this is for, and it is quoted in the module comment:
    /// an unsupported critical CRL extension makes "the status of any certificate not listed on
    /// this CRL" unknown.
    pub unrecognised_critical: Option<&'a [u8]>,
    /// The `issuingDistributionPoint` extension's value (section 5.2.5), however it is marked:
    /// decoded by [`Self::scope`] where a status is asked.
    pub issuing_distribution_point: Option<&'a [u8]>,
    /// The `authorityInfoAccess` extension's value (section 5.2.7), undecoded: its
    /// `id-ad-caIssuers` locations are where "certificates for the CRL issuer" are published, which
    /// is what an indirect list's signer is fetched from ([`wanted`]). It decides nothing about the
    /// list's own reading, and section 5.2.7 says "Conforming CRL issuers MUST mark this extension
    /// as non-critical", so a critical one is still [`Self::unrecognised_critical`].
    pub authority_info_access: Option<&'a [u8]>,
    /// The `expiredCertsOnCRL` extension (ITU-T X.509, `{ id-ce 60 }`), where the list states
    /// one: the instant from which its issuer keeps a revoked certificate's entry past the
    /// certificate's expiry — what lets the list's silence speak for a certificate that had
    /// expired when it was issued ([`Undetermined::IssuedAfterExpiry`]).
    pub expired_certs_on_crl: Option<Instant>,
}

/// One entry of `revokedCertificates` — section 5.1.2.6's inner `SEQUENCE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RevokedCertificate<'a> {
    /// `userCertificate`, the serial number, as the file encodes the integer.
    pub serial_number: &'a [u8],
    /// `revocationDate`.
    pub revoked_at: Instant,
    /// The `invalidityDate` CRL entry extension (section 5.3.2), where the entry states one.
    ///
    /// A different fact from [`Self::revoked_at`] and the clause says so: this is "the date on
    /// which it is known or suspected that the private key was compromised or that the certificate
    /// otherwise became invalid", while the revocation date "is the date at which the CA processed
    /// the revocation" — and "\[t]his date may be earlier than the revocation date in the CRL
    /// entry". Which matters wherever something is asked about an instant in the past.
    pub invalid_from: Option<Instant>,
    /// The `reasonCode` CRL entry extension, where the entry states one.
    pub reason: Option<RevocationReason>,
}

/// Which of `TBSCertList`'s trailing optional members may come next, in RFC 5280 section 5.1's
/// order: `nextUpdate`, `revokedCertificates`, `crlExtensions`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Optional {
    /// Any of the three.
    NextUpdate,
    /// The entries or the extensions.
    Revoked,
    /// The extensions alone.
    Extensions,
    /// Nothing more.
    Nothing,
}

/// RFC 5280 section 5.1's `CertificateList`, read out of `bytes`.
///
/// # Errors
///
/// [`MaterialRefusal`], naming what the bytes are instead.
pub fn certificate_list(bytes: &[u8]) -> Result<CertificateList<'_>, MaterialRefusal> {
    if let Some(rule) = der::is_canonical(bytes)? {
        return Err(MaterialRefusal::NotDerEncoded(rule));
    }
    let mut reader = Reader::new(bytes)?;
    let Some(outer) = reader.next_value()? else {
        return Err(MaterialRefusal::NotACertificateList);
    };
    if outer.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotACertificateList);
    }
    let mut parts = outer.children()?;
    // `CertificateList ::= SEQUENCE { tbsCertList, signatureAlgorithm, signatureValue }`.
    let Some(tbs) = parts.next_value()? else {
        return Err(MaterialRefusal::NotACertificateList);
    };
    if tbs.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotACertificateList);
    }
    let (signature_algorithm, signature_parameters) = match parts.next_value()? {
        Some(algorithm) if algorithm.identifier == SEQUENCE => {
            let mut members = algorithm.children()?;
            let oid = members
                .next_value()?
                .and_then(|oid| oid.object_identifier());
            (oid.unwrap_or(&[]), members.next_value()?)
        }
        _ => (&[][..], None),
    };
    let signature = match parts.next_value()? {
        Some(value) if value.identifier == BIT_STRING => bit_string_octets(&value).unwrap_or(&[]),
        _ => &[],
    };
    // `TBSCertList ::= SEQUENCE { version OPTIONAL, signature, issuer, thisUpdate, nextUpdate
    // OPTIONAL, revokedCertificates OPTIONAL, crlExtensions [0] EXPLICIT OPTIONAL }` — four of the
    // seven are optional, so every member after the first two is found by tag rather than by
    // counting, which is the one way to read a sequence this shape without guessing.
    let mut members = tbs.children()?;
    let Some(first) = members.next_value()? else {
        return Err(MaterialRefusal::NotACertificateList);
    };
    // `version Version OPTIONAL, -- if present, MUST be v2`, an INTEGER with no context tag, and
    // `signature AlgorithmIdentifier` is a SEQUENCE — so which of the two the first member is is
    // decided by its tag.
    let inner_algorithm = if first.identifier == INTEGER {
        members.next_value()?
    } else {
        Some(first)
    };
    if inner_algorithm.is_none_or(|value| value.identifier != SEQUENCE) {
        return Err(MaterialRefusal::NotACertificateList);
    }
    let Some(issuer) = members.next_value()? else {
        return Err(MaterialRefusal::NotACertificateList);
    };
    if issuer.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotACertificateList);
    }
    let Some(this_update) = members.next_value()? else {
        return Err(MaterialRefusal::NotACertificateList);
    };
    let this_update = x509::read_time(&this_update).ok_or(MaterialRefusal::DateUnreadable)?;
    let mut list = CertificateList {
        issuer: issuer.contents,
        this_update,
        next_update: None,
        revoked: None,
        tbs: tbs.encoding(),
        signature_algorithm,
        signature_parameters,
        signature,
        unrecognised_critical: None,
        issuing_distribution_point: None,
        authority_info_access: None,
        expired_certs_on_crl: None,
    };
    // The three optional members come in the grammar's order and each at most once: `nextUpdate`,
    // then `revokedCertificates`, then `crlExtensions`. A member out of that order, or a second of
    // one, is not a `TBSCertList` — and reading it anyway meant a later `SEQUENCE` silently
    // replaced the list's entries, so a serial the list carries was searched for in bytes that
    // are not its entries and reported as not listed (ADR 1435 section 4).
    let mut stage = Optional::NextUpdate;
    for member in std::iter::from_fn(|| members.next_value().transpose()) {
        let member = member?;
        if member.is_context(0) && stage <= Optional::Extensions {
            let read = crl_extensions(&member)?;
            list.unrecognised_critical = read.unrecognised_critical;
            list.issuing_distribution_point = read.issuing_distribution_point;
            list.authority_info_access = read.authority_info_access;
            list.expired_certs_on_crl = read.expired_certs_on_crl;
            stage = Optional::Nothing;
        } else if member.identifier == SEQUENCE && stage <= Optional::Revoked {
            list.revoked = Some(member);
            stage = Optional::Extensions;
        } else if stage == Optional::NextUpdate {
            list.next_update =
                Some(x509::read_time(&member).ok_or(MaterialRefusal::DateUnreadable)?);
            stage = Optional::Revoked;
        } else {
            return Err(MaterialRefusal::NotACertificateList);
        }
    }
    Ok(list)
}

impl<'a> CertificateList<'a> {
    /// Whether this is a delta CRL: section 5.2.4's `deltaCRLIndicator`, which "is a critical CRL
    /// extension that identifies a CRL as being a delta CRL", is the critical extension this
    /// reader stopped at ([`Self::unrecognised_critical`]).
    ///
    /// This program sets section 6.3.1 (b)'s `use-deltas` false (ADR 4249), so a delta list is
    /// read as any list with an unrecognised critical extension; this says which one it is, so a
    /// report can name the delta it set aside.
    #[must_use]
    pub fn is_delta(&self) -> bool {
        /// `id-ce-deltaCRLIndicator`, `{ id-ce 27 }` — 2.5.29.27.
        const DELTA_CRL_INDICATOR: &[u8] = &[0x55, 0x1D, 0x1B];
        self.unrecognised_critical == Some(DELTA_CRL_INDICATOR)
    }

    /// Section 5.2.5's `issuingDistributionPoint`, where the list states one.
    ///
    /// # Errors
    ///
    /// [`MaterialRefusal::ScopeUnreadable`] where the extension's value is not the clause's
    /// structure: a scope that will not read is not read as no scope.
    pub fn scope(&self) -> Result<Option<x509::IssuingDistributionPoint<'a>>, MaterialRefusal> {
        self.issuing_distribution_point
            .map(x509::issuing_distribution_point)
            .transpose()
            .map_err(MaterialRefusal::ScopeUnreadable)
    }

    /// The entry naming the certificate `issuer` issued with `serial`, where this list holds one.
    ///
    /// Section 6.3.3 (j): "search for the certificate on the complete CRL. If an entry is found
    /// that matches the certificate issuer and serial number as described in Section 5.3.3".
    /// `issuer` is the contents of the certificate's `issuer` `Name`. In a list that is not
    /// indirect every entry is the list issuer's, and the caller has already matched that issuer
    /// with the certificate's (step (b)(1)). In an indirect one, section 5.3.3 attributes each
    /// entry: "If this extension is not present on the first entry in an indirect CRL, the
    /// certificate issuer defaults to the CRL issuer. On subsequent entries in an indirect CRL, if
    /// this extension is not present, the certificate issuer for the entry is the same as that for
    /// the preceding entry." The `directoryName` is compared, which the clause makes the one name a
    /// conforming issuer always writes: "Conforming CRL issuers MUST include in this extension the
    /// distinguished name (DN) from the issuer field of the certificate that corresponds to this
    /// CRL entry." [`Self::entry_named`] compares the issuer's alternative names too.
    ///
    /// # Errors
    ///
    /// As [`Self::entry_named`].
    pub fn entry_for(
        &self,
        issuer: &[u8],
        serial: &[u8],
    ) -> Result<Option<RevokedCertificate<'a>>, MaterialRefusal> {
        self.entry_named(issuer, &[], serial)
    }

    /// [`Self::entry_for`], where the certificate's issuer has `alternative` names besides its
    /// distinguished name `issuer` — section 4.2.1.7's `issuerAltName`, as
    /// [`Scope::alternative_names`] reads it.
    ///
    /// Section 5.3.3 says what a `certificateIssuer` holds: "one or more names from the issuer
    /// field and/or issuer alternative name extension of the certificate that corresponds to the
    /// CRL entry". So an entry is the certificate issuer's where any name it states is one of
    /// those, each compared by encoding as section 5.3.3 asks of the distinguished name ("The
    /// encoding of the DN MUST be identical to the encoding used in the certificate"). An entry
    /// that names its issuer by an alternative name alone was written without the distinguished
    /// name a conforming issuer must include, and it still says whose certificate it revokes:
    /// reading it as nobody's would make a revoked certificate good.
    ///
    /// # Errors
    ///
    /// [`MaterialRefusal`] where the entries will not read, and [`MaterialRefusal::Unreadable`]
    /// wrapping [`DerError::TooLarge`] where there are more than [`MAX_REVOKED_ENTRIES`] of them:
    /// a search that stopped early may not report "not listed".
    pub fn entry_named(
        &self,
        issuer: &[u8],
        alternative: &[x509::GeneralName<'_>],
        serial: &[u8],
    ) -> Result<Option<RevokedCertificate<'a>>, MaterialRefusal> {
        Ok(match self.search(issuer, alternative, serial)? {
            Search::Named(entry) => Some(entry),
            Search::NotListed { .. } => None,
        })
    }

    /// [`Self::entry_named`], and where the certificate is not listed, the first critical entry
    /// extension this reader does not process among the entries walked — section 5.3's "If a
    /// CRL contains a critical CRL entry extension that the application cannot process, then the
    /// application MUST NOT use that CRL to determine the status of any certificates" (ADR 4365).
    fn search(
        &self,
        issuer: &[u8],
        alternative: &[x509::GeneralName<'_>],
        serial: &[u8],
    ) -> Result<Search<'a>, MaterialRefusal> {
        let not_listed = Search::NotListed {
            unrecognised_critical: None,
        };
        let Some(revoked) = self.revoked else {
            // Section 5.1.2.6: "The revoked certificate list is optional to support the case where
            // a CA has not revoked any unexpired certificates that it has issued." An absent list
            // is an empty one and not a defect.
            return Ok(not_listed);
        };
        let indirect = self.scope()?.is_some_and(|scope| scope.indirect);
        if !indirect && self.issuer != issuer {
            return Ok(not_listed);
        }
        let mut unrecognised_critical = None;
        // The authority the current entry speaks for, where an entry named one: `None` is the
        // list's own issuer, section 5.3.3's default.
        let mut attributed: Option<Vec<x509::GeneralName<'a>>> = None;
        let mut entries = revoked.children()?;
        let mut seen = 0usize;
        while let Some(entry) = entries.next_value()? {
            seen = seen.saturating_add(1);
            if seen > MAX_REVOKED_ENTRIES {
                return Err(MaterialRefusal::Unreadable(DerError::TooLarge));
            }
            if entry.identifier != SEQUENCE {
                continue;
            }
            let mut fields = entry.children()?;
            let Some(number) = fields.next_value()? else {
                continue;
            };
            let date = fields.next_value()?;
            let extensions = fields.next_value()?;
            let stated = match &extensions {
                Some(extensions) => entry_extensions(extensions)?,
                None => EntryExtensions::default(),
            };
            // Every entry's, whoever's certificate it is about: the clause makes the list unusable
            // "to determine the status of any certificates".
            unrecognised_critical = unrecognised_critical.or(stated.unrecognised_critical);
            if indirect {
                if let Some(names) = stated.certificate_issuer {
                    attributed =
                        Some(x509::general_names(names).map_err(MaterialRefusal::ScopeUnreadable)?);
                }
                let theirs = attributed.as_ref().map_or(self.issuer == issuer, |names| {
                    names.iter().any(|name| {
                        *name == x509::GeneralName::Directory(issuer) || alternative.contains(name)
                    })
                });
                if !theirs {
                    continue;
                }
            }
            if number.identifier != INTEGER || number.contents != serial {
                continue;
            }
            let Some(date) = date else {
                return Err(MaterialRefusal::DateUnreadable);
            };
            let revoked_at = x509::read_time(&date).ok_or(MaterialRefusal::DateUnreadable)?;
            return Ok(Search::Named(RevokedCertificate {
                serial_number: number.contents,
                revoked_at,
                invalid_from: stated.invalid_from,
                reason: stated.reason,
            }));
        }
        Ok(Search::NotListed {
            unrecognised_critical,
        })
    }
}

/// What [`CertificateList::search`] found for one certificate.
enum Search<'a> {
    /// The entry that names it.
    Named(RevokedCertificate<'a>),
    /// No entry names it, and the first critical entry extension this reader does not process
    /// among the entries walked, where one was — or `Some` of no identifier where an entry
    /// states more extensions than are read.
    NotListed {
        unrecognised_critical: Option<&'a [u8]>,
    },
}

/// RFC 6960 section 4.2.1's `BasicOCSPResponse`, read for what a status decision needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicResponse<'a> {
    /// `tbsResponseData`'s own encoding, which is what the signature covers: "\[t]he value for
    /// signature SHALL be computed on the hash of the DER encoding of ResponseData."
    #[expect(
        clippy::doc_markdown,
        reason = "the sentence quotes RFC 6960 section 4.2.1 verbatim, and a quotation is not marked up"
    )]
    pub tbs: &'a [u8],
    /// `ResponseData.responderID` as `byName`, where the responder named itself that way.
    pub responder_name: Option<&'a [u8]>,
    /// `ResponseData.responderID` as `byKey` — "SHA-1 hash of responder's public key (excluding
    /// the tag and length fields)".
    pub responder_key_hash: Option<&'a [u8]>,
    /// `ResponseData.producedAt`.
    pub produced_at: Instant,
    /// The statuses this response makes, bounded by [`MAX_SINGLE_RESPONSES`].
    pub responses: Vec<SingleResponse<'a>>,
    /// `BasicOCSPResponse.certs`, as encoded values, bounded by [`MAX_RESPONDER_CERTIFICATES`].
    pub certificates: Vec<Value<'a>>,
    /// `signatureAlgorithm`'s object identifier.
    pub signature_algorithm: &'a [u8],
    /// `signatureAlgorithm`'s `parameters`, where it states any.
    pub signature_parameters: Option<Value<'a>>,
    /// `signature`'s octets.
    pub signature: &'a [u8],
    /// Whether more than [`MAX_SINGLE_RESPONSES`] statuses were stated, so one may be unread.
    pub truncated: bool,
}

/// RFC 6960 section 4.2.1's `SingleResponse` — one certificate's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SingleResponse<'a> {
    /// `certID.hashAlgorithm`'s object identifier.
    pub hash_algorithm: &'a [u8],
    /// `certID.issuerNameHash` — "Hash of issuer's DN".
    pub issuer_name_hash: &'a [u8],
    /// `certID.issuerKeyHash` — "Hash of issuer's public key".
    pub issuer_key_hash: &'a [u8],
    /// `certID.serialNumber`, as the file encodes the integer.
    pub serial_number: &'a [u8],
    /// `certStatus`.
    pub status: CertStatus,
    /// `thisUpdate`.
    pub this_update: Instant,
    /// `nextUpdate`, where the response states one.
    pub next_update: Option<Instant>,
    /// RFC 6960 section 4.4.4's archive cutoff, where `singleExtensions` states one: the instant
    /// the responder's retention interval reaches back to from `producedAt`.
    pub archive_cutoff: Option<Instant>,
}

/// RFC 6960 section 4.2.1's `CertStatus ::= CHOICE { good [0], revoked [1], unknown [2] }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CertStatus {
    /// `good [0] IMPLICIT NULL`.
    Good,
    /// `revoked [1] IMPLICIT RevokedInfo`.
    Revoked {
        /// `RevokedInfo.revocationTime`.
        at: Instant,
        /// `RevokedInfo.revocationReason`, where the responder states one.
        reason: Option<RevocationReason>,
    },
    /// `unknown [2] IMPLICIT UnknownInfo` — "the responder doesn't know about the certificate
    /// being requested" (section 2.2), which is not a statement that it is good.
    Unknown,
}

/// From when an issuer's answer is, and how long it is in force, by its own statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InForce {
    /// `thisUpdate`: of a list, when it was issued (RFC 5280 section 5.1.2.4); of a response, the last
    /// time its statement was known to be right (RFC 6960 section 4.2.2.1), of several the earliest.
    pub from: Instant,
    /// `nextUpdate`, when there will be a newer one, of several statements the earliest. `None` where a
    /// statement has none: then newer information is to be had all the time (RFC 6960 section 4.2.2.1),
    /// and what a list without one is worth later is not specified (RFC 5280 section 5.1.2.5).
    pub until: Option<Instant>,
}

impl InForce {
    /// Whether the answer is in force at `at`, both ends included.
    #[must_use]
    pub fn at(self, at: Instant) -> bool {
        let at = at.unix_seconds();
        self.from.unix_seconds() <= at && self.until.is_some_and(|until| at <= until.unix_seconds())
    }
}

/// What the CRL or the OCSP response in `octets` says of its own time; `None` for octets that are
/// neither, for a response that states nothing of a certificate, and for one longer than is read.
///
/// **It verifies nothing.** That an answer is its issuer's is found out where a status is asked for
/// ([`status`]), each time anew.
#[must_use]
pub fn in_force(octets: &[u8]) -> Option<InForce> {
    if let Ok(list) = certificate_list(octets) {
        return Some(InForce {
            from: list.this_update,
            until: list.next_update,
        });
    }
    let response = ocsp_response(octets).ok().filter(|read| !read.truncated)?;
    let seconds = |at: &Instant| at.unix_seconds();
    let of = |single: &SingleResponse<'_>| InForce {
        from: single.this_update,
        until: single.next_update,
    };
    response
        .responses
        .iter()
        .map(of)
        .reduce(|one, other| InForce {
            from: std::cmp::min_by_key(one.from, other.from, seconds),
            until: one
                .until
                .zip(other.until)
                .map(|(one, other)| std::cmp::min_by_key(one, other, seconds)),
        })
}

/// RFC 6960 section 4.2.1's `OCSPResponse`, read out of `bytes`.
///
/// # Errors
///
/// [`MaterialRefusal`], naming what the bytes are instead — including the two cases where the
/// response is well-formed and holds no status: a `responseStatus` that is not `successful`, and
/// a `responseType` this reader does not process.
pub fn ocsp_response(bytes: &[u8]) -> Result<BasicResponse<'_>, MaterialRefusal> {
    if let Some(rule) = der::is_canonical(bytes)? {
        return Err(MaterialRefusal::NotDerEncoded(rule));
    }
    let mut reader = Reader::new(bytes)?;
    let Some(outer) = reader.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    if outer.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    let mut parts = outer.children()?;
    let Some(status) = parts.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    if status.identifier != ENUMERATED {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    let code = status.contents.last().copied().unwrap_or(0xFF);
    if code != 0 {
        return Err(MaterialRefusal::ResponseNotSuccessful(code));
    }
    let Some(container) = parts.next_value()?.filter(|value| value.is_context(0)) else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    // `ResponseBytes ::= SEQUENCE { responseType OBJECT IDENTIFIER, response OCTET STRING }`,
    // inside the `[0] EXPLICIT`.
    let Some(response_bytes) = container.children()?.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let mut members = response_bytes.children()?;
    let Some(response_type) = members
        .next_value()?
        .and_then(|oid| oid.object_identifier())
    else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    if response_type != OCSP_BASIC {
        return Err(MaterialRefusal::ResponseTypeNotBasic);
    }
    let Some(encapsulated) = members
        .next_value()?
        .filter(|value| value.identifier == OCTET_STRING)
    else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    basic_response(encapsulated.contents)
}

/// RFC 6960 section 4.2.1's `BasicOCSPResponse`, which the outer response's `response` member
/// encapsulates as an octet string.
fn basic_response(bytes: &[u8]) -> Result<BasicResponse<'_>, MaterialRefusal> {
    let mut reader = Reader::new(bytes)?;
    let Some(basic) = reader.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    if basic.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    let mut parts = basic.children()?;
    let Some(tbs) = parts.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    if tbs.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    let (signature_algorithm, signature_parameters) = match parts.next_value()? {
        Some(algorithm) if algorithm.identifier == SEQUENCE => {
            let mut members = algorithm.children()?;
            let oid = members
                .next_value()?
                .and_then(|oid| oid.object_identifier());
            (oid.unwrap_or(&[]), members.next_value()?)
        }
        _ => (&[][..], None),
    };
    let signature = match parts.next_value()? {
        Some(value) if value.identifier == BIT_STRING => bit_string_octets(&value).unwrap_or(&[]),
        _ => &[],
    };
    let mut certificates = Vec::new();
    if let Some(certs) = parts.next_value()?.filter(|value| value.is_context(0))
        && let Some(list) = certs.children()?.next_value()?
    {
        let mut entries = list.children()?;
        while let Some(entry) = entries.next_value()? {
            if certificates.len() >= MAX_RESPONDER_CERTIFICATES {
                break;
            }
            certificates.push(entry);
        }
    }
    let data = response_data(&tbs)?;
    Ok(BasicResponse {
        tbs: tbs.encoding(),
        responder_name: data.responder_name,
        responder_key_hash: data.responder_key_hash,
        produced_at: data.produced_at,
        responses: data.responses,
        certificates,
        signature_algorithm,
        signature_parameters,
        signature,
        truncated: data.truncated,
    })
}

/// RFC 6960 section 4.2.1's `ResponseData`, which is the half of a `BasicOCSPResponse` the
/// signature covers.
struct ResponseData<'a> {
    /// `responderID` as `byName`.
    responder_name: Option<&'a [u8]>,
    /// `responderID` as `byKey`.
    responder_key_hash: Option<&'a [u8]>,
    /// `producedAt`.
    produced_at: Instant,
    /// `responses`, bounded by [`MAX_SINGLE_RESPONSES`].
    responses: Vec<SingleResponse<'a>>,
    /// Whether that bound was reached with statuses left unread.
    truncated: bool,
}

/// `ResponseData ::= SEQUENCE { version [0] EXPLICIT Version DEFAULT v1, responderID, producedAt,
/// responses, responseExtensions [1] EXPLICIT Extensions OPTIONAL }`.
fn response_data<'a>(tbs: &Value<'a>) -> Result<ResponseData<'a>, MaterialRefusal> {
    // `ResponseData ::= SEQUENCE { version [0] EXPLICIT DEFAULT v1, responderID, producedAt,
    // responses, responseExtensions [1] EXPLICIT OPTIONAL }`.
    let mut members = tbs.children()?;
    let Some(first) = members.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let responder = if first.is_context(0) {
        members.next_value()?
    } else {
        Some(first)
    };
    let Some(responder) = responder else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    // `ResponderID ::= CHOICE { byName [1] Name, byKey [2] KeyHash }`, both EXPLICIT.
    let (responder_name, responder_key_hash) = if responder.is_context(1) {
        (
            responder
                .children()?
                .next_value()?
                .map(|name| name.contents),
            None,
        )
    } else if responder.is_context(2) {
        (
            None,
            responder
                .children()?
                .next_value()?
                .map(|hash| hash.contents),
        )
    } else {
        (None, None)
    };
    let Some(produced_at) = members.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let produced_at = x509::read_time(&produced_at).ok_or(MaterialRefusal::DateUnreadable)?;
    let Some(list) = members
        .next_value()?
        .filter(|value| value.identifier == SEQUENCE)
    else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let mut responses = Vec::new();
    let mut truncated = false;
    let mut entries = list.children()?;
    while let Some(entry) = entries.next_value()? {
        if responses.len() >= MAX_SINGLE_RESPONSES {
            truncated = true;
            break;
        }
        responses.push(single_response(&entry)?);
    }
    Ok(ResponseData {
        responder_name,
        responder_key_hash,
        produced_at,
        responses,
        truncated,
    })
}

/// One `SingleResponse`.
fn single_response<'a>(entry: &Value<'a>) -> Result<SingleResponse<'a>, MaterialRefusal> {
    if entry.identifier != SEQUENCE {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    let mut fields = entry.children()?;
    let Some(cert_id) = fields.next_value()?.filter(|v| v.identifier == SEQUENCE) else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let mut parts = cert_id.children()?;
    let Some(hash_algorithm) = parts
        .next_value()?
        .filter(|v| v.identifier == SEQUENCE)
        .map(|v| v.children())
        .transpose()?
        .and_then(|mut members| members.next_value().ok().flatten())
        .and_then(|oid| oid.object_identifier())
    else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let (Some(name_hash), Some(key_hash), Some(serial)) = (
        parts.next_value()?,
        parts.next_value()?,
        parts.next_value()?,
    ) else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    if name_hash.identifier != OCTET_STRING
        || key_hash.identifier != OCTET_STRING
        || serial.identifier != INTEGER
    {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    let Some(status) = fields.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let status = cert_status(&status)?;
    let Some(this_update) = fields.next_value()? else {
        return Err(MaterialRefusal::NotAnOcspResponse);
    };
    let this_update = x509::read_time(&this_update).ok_or(MaterialRefusal::DateUnreadable)?;
    let mut next_update = None;
    let mut archive_cutoff = None;
    for member in std::iter::from_fn(|| fields.next_value().transpose()) {
        let member = member?;
        if member.is_context(0)
            && let Some(inner) = member.children()?.next_value()?
        {
            next_update = Some(x509::read_time(&inner).ok_or(MaterialRefusal::DateUnreadable)?);
        } else if member.is_context(1)
            && let Some(extensions) = member.children()?.next_value()?
        {
            archive_cutoff = single_extensions(&extensions)?;
        }
    }
    Ok(SingleResponse {
        hash_algorithm,
        issuer_name_hash: name_hash.contents,
        issuer_key_hash: key_hash.contents,
        serial_number: serial.contents,
        status,
        this_update,
        next_update,
        archive_cutoff,
    })
}

/// A `SingleResponse`'s `singleExtensions [1] EXPLICIT Extensions`, read for RFC 6960 section
/// 4.4.4's archive cutoff, which that section places in `singleExtensions` under
/// `id-pkix-ocsp-archive-cutoff` with the syntax `GeneralizedTime`.
///
/// Only that syntax is placed: section 4.2.2.1 gives a response's times section 4.1.2.5.2 of RFC
/// 5280's `GeneralizedTime`, so a `UTCTime` or a fraction of a second is not a cutoff this reader
/// will place, and it is left absent — the response still answers the status it states, and what
/// is lost is a statement about the responder's retention, which is then not evaluated rather than
/// guessed at. At most [`MAX_EXTENSIONS`] entries are read, as for a list's entry.
fn single_extensions(extensions: &Value<'_>) -> Result<Option<Instant>, MaterialRefusal> {
    /// `id-pkix-ocsp-archive-cutoff`, `{ id-pkix-ocsp 6 }` — 1.3.6.1.5.5.7.48.1.6.
    const ARCHIVE_CUTOFF: &[u8] = &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x01, 0x06];
    /// `GeneralizedTime`'s universal tag.
    const GENERALIZED_TIME: u8 = 0x18;

    if extensions.identifier != SEQUENCE {
        return Ok(None);
    }
    let mut entries = extensions.children()?;
    let mut seen = 0usize;
    while let Some(entry) = entries.next_value()? {
        seen = seen.saturating_add(1);
        if seen > MAX_EXTENSIONS {
            break;
        }
        let Some(extension) = extension_parts(&entry)? else {
            continue;
        };
        if extension.id != ARCHIVE_CUTOFF {
            continue;
        }
        let Some(inner) = Reader::new(extension.value)?.next_value()? else {
            continue;
        };
        if inner.identifier == GENERALIZED_TIME {
            return Ok(x509::read_time(&inner));
        }
    }
    Ok(None)
}

/// `CertStatus ::= CHOICE { good [0] IMPLICIT NULL, revoked [1] IMPLICIT RevokedInfo, unknown [2]
/// IMPLICIT UnknownInfo }` — implicit, so the tag is the whole of what distinguishes the three.
fn cert_status(value: &Value<'_>) -> Result<CertStatus, MaterialRefusal> {
    if value.is_context(0) {
        return Ok(CertStatus::Good);
    }
    if value.is_context(2) {
        return Ok(CertStatus::Unknown);
    }
    if !value.is_context(1) {
        return Err(MaterialRefusal::NotAnOcspResponse);
    }
    // `RevokedInfo ::= SEQUENCE { revocationTime GeneralizedTime, revocationReason [0] EXPLICIT
    // CRLReason OPTIONAL }`, whose SEQUENCE tag the IMPLICIT [1] replaced.
    let mut members = value.children()?;
    let Some(time) = members.next_value()? else {
        return Err(MaterialRefusal::DateUnreadable);
    };
    let at = x509::read_time(&time).ok_or(MaterialRefusal::DateUnreadable)?;
    let mut reason = None;
    for member in std::iter::from_fn(|| members.next_value().transpose()) {
        let member = member?;
        if member.is_context(0)
            && let Some(inner) = member.children()?.next_value()?
            && inner.identifier == ENUMERATED
        {
            reason = inner
                .contents
                .last()
                .copied()
                .map(RevocationReason::from_code);
        }
    }
    Ok(CertStatus::Revoked { at, reason })
}

/// What a CRL entry's `crlEntryExtensions` state that a status decision reads.
#[derive(Debug, Clone, Copy, Default)]
struct EntryExtensions<'a> {
    /// `reasonCode` (section 5.3.1).
    reason: Option<RevocationReason>,
    /// `invalidityDate` (section 5.3.2).
    invalid_from: Option<Instant>,
    /// `certificateIssuer`'s value (section 5.3.3), undecoded: only an indirect list's search
    /// reads it.
    certificate_issuer: Option<&'a [u8]>,
    /// The first critical entry extension other than those three (section 5.3), or `Some` of no
    /// identifier where the walk stopped at its bound and cannot say there was none.
    unrecognised_critical: Option<&'a [u8]>,
}

/// A CRL entry's `reasonCode`, `invalidityDate` and `certificateIssuer` extensions, where its
/// `crlEntryExtensions` state them, and the first critical one besides them.
///
/// All three in one walk rather than three, because the bound on how many extensions are read is
/// a bound on the walk and a second pass would double it for one more field.
fn entry_extensions<'a>(extensions: &Value<'a>) -> Result<EntryExtensions<'a>, MaterialRefusal> {
    /// `id-ce-invalidityDate`, `{ id-ce 24 }` — 2.5.29.24.
    const INVALIDITY_DATE: &[u8] = &[0x55, 0x1D, 0x18];
    /// `id-ce-certificateIssuer`, `{ id-ce 29 }` — 2.5.29.29.
    const CERTIFICATE_ISSUER: &[u8] = &[0x55, 0x1D, 0x1D];

    let mut stated = EntryExtensions::default();
    let mut entries = extensions.children()?;
    let mut seen = 0usize;
    while let Some(entry) = entries.next_value()? {
        seen = seen.saturating_add(1);
        if seen > MAX_EXTENSIONS {
            stated.unrecognised_critical = stated.unrecognised_critical.or(Some(&[]));
            break;
        }
        let Some(extension) = extension_parts(&entry)? else {
            continue;
        };
        if extension.critical
            && ![CERTIFICATE_ISSUER, CRL_REASONS, INVALIDITY_DATE].contains(&extension.id)
        {
            stated.unrecognised_critical = stated.unrecognised_critical.or(Some(extension.id));
        }
        if extension.id == CERTIFICATE_ISSUER {
            stated.certificate_issuer = Some(extension.value);
            continue;
        }
        let Some(inner) = Reader::new(extension.value)?.next_value()? else {
            continue;
        };
        if extension.id == CRL_REASONS && inner.identifier == ENUMERATED {
            stated.reason = inner
                .contents
                .last()
                .copied()
                .map(RevocationReason::from_code);
        } else if extension.id == INVALIDITY_DATE {
            // Section 5.3.2 fixes the encoding — the value "MUST be expressed in Greenwich Mean
            // Time (Zulu)" and read as section 4.1.2.5.2 defines — which is what `read_time` does.
            // An unreadable one is left absent rather than refused: the entry still revokes the
            // certificate, and the only thing lost is the earlier of two instants.
            stated.invalid_from = x509::read_time(&inner);
        }
    }
    Ok(stated)
}

/// `id-ce-issuingDistributionPoint`, `{ id-ce 28 }` — 2.5.29.28 (RFC 5280 section 5.2.5).
const ISSUING_DISTRIBUTION_POINT: &[u8] = &[0x55, 0x1D, 0x1C];

/// What [`crl_extensions`] reads of a CRL's extensions, each as [`CertificateList`]'s field of
/// the same name says.
#[derive(Default)]
struct CrlExtensions<'a> {
    unrecognised_critical: Option<&'a [u8]>,
    issuing_distribution_point: Option<&'a [u8]>,
    authority_info_access: Option<&'a [u8]>,
    expired_certs_on_crl: Option<Instant>,
}

/// The first critical `crlExtensions` entry this reader does not recognise, the issuing
/// distribution point's value whether or not it is marked critical, and section 5.2.7's
/// `authorityInfoAccess` read beside them.
///
/// Three are recognised. `cRLNumber` (section 5.2.3) and `authorityKeyIdentifier` (section 5.2.1)
/// change no scope; `issuingDistributionPoint` (section 5.2.5) is the scope, read whatever its
/// criticality says — an issuer that marked it otherwise has still scoped its list, and reading the
/// list as complete would make a certificate outside the scope good (review 2319 G08). Everything
/// else critical is reported, and the module comment quotes section 5.2.5 for what a reader then
/// owes.
fn crl_extensions<'a>(container: &Value<'a>) -> Result<CrlExtensions<'a>, MaterialRefusal> {
    /// `id-ce-cRLNumber`, `{ id-ce 20 }` — 2.5.29.20.
    const CRL_NUMBER: &[u8] = &[0x55, 0x1D, 0x14];
    /// `id-ce-authorityKeyIdentifier`, `{ id-ce 35 }` — 2.5.29.35.
    const AUTHORITY_KEY_IDENTIFIER: &[u8] = &[0x55, 0x1D, 0x23];
    /// `id-pe-authorityInfoAccess`, `{ id-pe 1 }` — 1.3.6.1.5.5.7.1.1.
    const AUTHORITY_INFO_ACCESS: &[u8] = &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x01];
    /// `id-ce-expiredCertsOnCRL`, `{ id-ce 60 }` — 2.5.29.60 (ITU-T X.509).
    const EXPIRED_CERTS_ON_CRL: &[u8] = &[0x55, 0x1D, 0x3C];
    /// `GeneralizedTime`'s universal tag, the extension's syntax.
    const GENERALIZED_TIME: u8 = 0x18;
    let mut read = CrlExtensions::default();
    let Some(list) = container.children()?.next_value()? else {
        return Ok(read);
    };
    let mut entries = list.children()?;
    let mut seen = 0usize;
    while let Some(entry) = entries.next_value()? {
        seen = seen.saturating_add(1);
        if seen > MAX_EXTENSIONS {
            // A walk that stopped early cannot claim there was no critical extension it did not
            // recognise, so it reports one — with the identifier of the extension list itself,
            // which is the only name there is for "one of these, unread".
            read.unrecognised_critical = Some(&[]);
            return Ok(read);
        }
        let Some(extension) = extension_parts(&entry)? else {
            continue;
        };
        if extension.id == ISSUING_DISTRIBUTION_POINT {
            read.issuing_distribution_point = Some(extension.value);
        } else if extension.critical
            && extension.id != CRL_NUMBER
            && extension.id != AUTHORITY_KEY_IDENTIFIER
        {
            read.unrecognised_critical = Some(extension.id);
            return Ok(read);
        } else if extension.id == AUTHORITY_INFO_ACCESS {
            read.authority_info_access = Some(extension.value);
        } else if extension.id == EXPIRED_CERTS_ON_CRL {
            // A value that will not read states no instant, which leaves the list speaking for
            // unexpired certificates alone: the reading that claims less.
            read.expired_certs_on_crl = Reader::new(extension.value)?
                .next_value()?
                .filter(|inner| inner.identifier == GENERALIZED_TIME)
                .and_then(|inner| x509::read_time(&inner));
        }
    }
    Ok(read)
}

/// `Extension ::= SEQUENCE { extnID OBJECT IDENTIFIER, critical BOOLEAN DEFAULT FALSE, extnValue
/// OCTET STRING }`, read.
struct Extension<'a> {
    /// `extnID`.
    id: &'a [u8],
    /// `critical`, defaulted to false where the encoding omits it.
    critical: bool,
    /// `extnValue`'s octets, which for every extension here hold a further DER encoding.
    value: &'a [u8],
}

/// One `Extension`, or `None` where the entry is not one.
fn extension_parts<'a>(entry: &Value<'a>) -> Result<Option<Extension<'a>>, MaterialRefusal> {
    if entry.identifier != SEQUENCE {
        return Ok(None);
    }
    let mut parts = entry.children()?;
    let Some(oid) = parts.next_value()?.and_then(|id| id.object_identifier()) else {
        return Ok(None);
    };
    let mut critical = false;
    let mut value: &[u8] = &[];
    for part in std::iter::from_fn(|| parts.next_value().transpose()) {
        let part = part?;
        match part.identifier {
            // X.690 clause 11.1 makes `FF` the only DER `TRUE`; any other non-zero octet is read
            // as true too, which is the conservative direction — true is what binds.
            BOOLEAN => critical = part.contents.iter().any(|&octet| octet != 0),
            OCTET_STRING => value = part.contents,
            _ => {}
        }
    }
    Ok(Some(Extension {
        id: oid,
        critical,
        value,
    }))
}

/// A `BIT STRING`'s value octets, where it states no unused trailing bits.
fn bit_string_octets<'a>(bits: &Value<'a>) -> Option<&'a [u8]> {
    let (&unused, rest) = bits.contents.split_first()?;
    (unused == 0).then_some(rest)
}

/// Whether an `ExtKeyUsageSyntax` asserts `id-kp-OCSPSigning`.
///
/// RFC 6960 section 4.2.2.2: "OCSP signing delegation SHALL be designated by the inclusion of
/// id-kp-OCSPSigning in an extended key usage certificate extension included in the OCSP response
/// signer's certificate." `anyExtendedKeyUsage` is accepted with it, on RFC 5280 section 4.2.1.12's
/// own terms — the identifier exists so that "a CA … \[may] indicate that the certificate may be
/// used for all key purposes".
pub(crate) fn asserts_ocsp_signing(encoded: &[u8]) -> bool {
    x509::indicates_purpose(encoded, OCSP_SIGNING)
}

/// The revocation material one document carries, read once and applied many times.
///
/// Built from §12.8.4.3's `/CRLs` and `/OCSPs` by [`crate::signature::SecurityStore`]; the bytes
/// stay the caller's, which is what keeps this a view over the file rather than a copy of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Material<'a> {
    /// The CRLs that read.
    pub lists: Vec<CertificateList<'a>>,
    /// The OCSP responses that read.
    pub responses: Vec<BasicResponse<'a>>,
    /// What would not read, by name — one entry per refused stream, in the order the arrays gave
    /// them.
    pub refused: Vec<MaterialRefusal>,
}

impl<'a> Material<'a> {
    /// Nothing: a caller that asks nothing about revocation, which [`Revocation::NotChecked`]
    /// answers.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            lists: Vec::new(),
            responses: Vec::new(),
            refused: Vec::new(),
        }
    }

    /// The material `crls` and `ocsps` hold, with whatever would not read named rather than
    /// dropped.
    #[must_use]
    pub fn read(crls: &[&'a [u8]], ocsps: &[&'a [u8]]) -> Self {
        let mut material = Self::none();
        // **One copy of each item is read, whatever the arrays repeat** (review 2313 S03). Every
        // list is verified and searched for every certificate of every path asked about, so a
        // store naming one list a thousand times would cost a thousand verifications per question
        // and add nothing: the same bytes state the same status. Equal bytes are the test, which
        // catches one object named twice and two objects holding one encoding alike.
        let mut seen: std::collections::HashSet<&[u8]> = std::collections::HashSet::new();
        for &bytes in crls {
            if !seen.insert(bytes) {
                continue;
            }
            match certificate_list(bytes) {
                Ok(list) => material.lists.push(list),
                Err(refusal) => material.refused.push(refusal),
            }
        }
        // A second set, because the same bytes asked as a response are a second question.
        let mut seen: std::collections::HashSet<&[u8]> = std::collections::HashSet::new();
        for &bytes in ocsps {
            if !seen.insert(bytes) {
                continue;
            }
            match ocsp_response(bytes) {
                Ok(response) => material.responses.push(response),
                Err(refusal) => material.refused.push(refusal),
            }
        }
        material
    }

    /// Whether there is nothing to check against.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lists.is_empty() && self.responses.is_empty()
    }

    /// Everything `other` holds, added to this.
    ///
    /// What lets §12.8.4's store and §12.8.3.3.2's attribute be one supply: the clauses put the
    /// material in two places and a verifier needs whichever of them the producer used.
    ///
    /// An item already held is not added again, for [`Self::read`]'s reason: a producer that put
    /// one list in both places has supplied it once.
    ///
    /// **Found by an index, never by a scan.** A signature's archived material is absorbed into
    /// the document's on every validation, so comparing each item with every item held cost the
    /// archive's length × the store's per validation, each comparison as long as the encodings it
    /// read (review 2499's G05). Each item is filed under its signed bytes and its signature value
    /// — RFC 5280 section 5.1's `tbsCertList` and `signatureValue`, RFC 6960 section 4.2.1's
    /// `tbsResponseData` and `signature` — which, with the algorithm beside them, are the whole
    /// encoding; the equality that decides is the one it was, asked only of the items an index
    /// entry shares (ADR 8782).
    pub fn absorb(&mut self, other: Self) {
        absorb_distinct(&mut self.lists, other.lists, |list| {
            (list.tbs, list.signature)
        });
        absorb_distinct(&mut self.responses, other.responses, |response| {
            (response.tbs, response.signature)
        });
        self.refused.extend(other.refused);
    }
}

/// Adds to `held` each of `incoming` that no item held equals, where `key` files an item under
/// bytes equal items share: a lookup per item, and the equality asked only within one key.
fn absorb_distinct<'a, T: PartialEq>(
    held: &mut Vec<T>,
    incoming: Vec<T>,
    key: impl Fn(&T) -> (&'a [u8], &'a [u8]),
) {
    let mut filed: std::collections::HashMap<(&'a [u8], &'a [u8]), Vec<usize>> =
        std::collections::HashMap::with_capacity(held.len().saturating_add(incoming.len()));
    for (at, item) in held.iter().enumerate() {
        filed.entry(key(item)).or_default().push(at);
    }
    for item in incoming {
        let under = filed.entry(key(&item)).or_default();
        let known = under.iter().any(|&at| {
            #[cfg(test)]
            tests::COMPARED.with(|count| count.set(count.get().saturating_add(1)));
            held.get(at) == Some(&item)
        });
        if !known {
            under.push(held.len());
            held.push(item);
        }
    }
}

/// §12.8.3.3.2's `RevocationInfoArchival`, read out of a signer's signed attributes.
///
/// **The second supply, and the standard prints its whole grammar.** §12.8.3.3.2 states the
/// identifier:
///
/// > adbe-revocationInfoArchival OBJECT IDENTIFIER::= {adbe(1.2.840.113583) acrobat(1)
/// > security(1) 8}
///
/// And then the type:
///
/// > RevocationInfoArchival::= SEQUENCE { crl \[0] EXPLICIT SEQUENCE of CRLs, OPTIONAL ocsp \[1]
/// > EXPLICIT SEQUENCE of OCSPResponse, OPTIONAL otherRevInfo \[2] EXPLICIT SEQUENCE of
/// > OtherRevInfo, OPTIONAL }
///
/// So this is not a structure whose shape had to be guessed at, which is why it is read here and
/// why the ledger row that said "reading them would be inventing a validator" no longer holds.
/// `otherRevInfo` is skipped and the clause says why nothing is lost by it: "\[t]he format is not
/// prescribed by this specification, other than that it be encoded as an OCTET STRING."
///
/// The clause also bounds where it applies: "\[f]or signatures with a SubFilter value other than
/// ETSI.CAdES.detached, the following rules apply." That is a rule about which signatures a
/// producer writes it on, and this reads what the file states either way — a signature stating
/// that subfilter and carrying the attribute anyway is a file to report rather than material to
/// discard.
#[must_use]
#[expect(
    clippy::doc_markdown,
    reason = "the sentences above quote §12.8.3.3.2 verbatim, and a quotation is not marked up"
)]
pub fn archived<'a>(signed: &SignedData<'a>) -> Material<'a> {
    let mut material = Material::none();
    let Some(attributes) = signed.signed_attributes else {
        return material;
    };
    let Ok(mut reader) = Reader::new(attributes) else {
        return material;
    };
    let mut seen = 0usize;
    while let Ok(Some(attribute)) = reader.next_value() {
        seen = seen.saturating_add(1);
        if seen > crate::cms::MAX_ATTRIBUTES {
            break;
        }
        // `Attribute ::= SEQUENCE { attrType OBJECT IDENTIFIER, attrValues SET OF AttributeValue }`.
        let Ok(mut parts) = attribute.children() else {
            continue;
        };
        let Ok(Some(kind)) = parts.next_value() else {
            continue;
        };
        if kind.object_identifier() != Some(ADBE_REVOCATION_INFO_ARCHIVAL) {
            continue;
        }
        let Ok(Some(values)) = parts.next_value() else {
            continue;
        };
        let Ok(mut set) = values.children() else {
            continue;
        };
        while let Ok(Some(archival)) = set.next_value() {
            read_archival(&archival, &mut material);
        }
    }
    material
}

/// One `RevocationInfoArchival` value's two readable members.
fn read_archival<'a>(archival: &Value<'a>, material: &mut Material<'a>) {
    let Ok(mut members) = archival.children() else {
        return;
    };
    while let Ok(Some(member)) = members.next_value() {
        let (crls, ocsps) = (member.is_context(0), member.is_context(1));
        if !crls && !ocsps {
            continue;
        }
        let Ok(mut list) = member.children() else {
            continue;
        };
        while let Ok(Some(entry)) = list.next_value() {
            if material
                .lists
                .len()
                .saturating_add(material.responses.len())
                >= MAX_ARCHIVED
            {
                return;
            }
            // The whole encoding rather than the contents: what the issuer signed is the structure
            // as the file wrote it, and [`certificate_list`] and [`ocsp_response`] each begin by
            // asking whether that encoding is DER.
            let bytes = entry.encoding();
            let read = if crls {
                certificate_list(bytes).map(|list| material.lists.push(list))
            } else {
                ocsp_response(bytes).map(|response| material.responses.push(response))
            };
            if let Err(refusal) = read {
                material.refused.push(refusal);
            }
        }
    }
}

/// How many structures one `RevocationInfoArchival` attribute may contribute.
///
/// §12.8.3.3.2 states no ceiling and warns in the other direction — "CRLs can be large and
/// therefore require more pre-allocated space in the value of the Contents key" — so this is a
/// bound on work over a stranger's bytes. A certification path is at most
/// [`crate::trust::MAX_PATH_LENGTH`] certificates and each needs one structure, so this is two
/// orders of magnitude past what a validation can consume.
pub const MAX_ARCHIVED: usize = 256;

/// One certificate on a path, with everything about its issuer that a status decision needs.
///
/// Assembled by [`crate::trust`] as it walks a path it has already validated, which is what makes
/// RFC 5280 section 6.3.3 (f) cheap here: "\[o]btain and validate the certification path for the
/// issuer of the complete CRL. The trust anchor for the certification path MUST be the same as the
/// trust anchor used to validate the target certificate." Where the CRL issuer *is* the
/// certificate issuer, its path is the tail of the one being validated — so it has been validated
/// to the same anchor already, and what is left of the step is the `cRLSign` check. An indirect
/// CRL's issuer is validated by the caller and handed in through [`Scope::crl_signers`].
#[derive(Debug, Clone, Copy)]
pub struct Subject<'c> {
    /// The contents of the issuer's `Name` the certificate whose status is asked about states — a
    /// public-key certificate's `issuer`, or an attribute certificate's `v2Form` name (RFC 5755
    /// section 4.2.3) — which a CRL's issuer is compared with.
    pub issuer: &'c [u8],
    /// That certificate's serial number, as the file encodes the integer: what a CRL entry and an
    /// OCSP `CertID` name it by. RFC 5280 section 5.2.5's `userCertificate` and RFC 6960 section
    /// 4.1.1's `serialNumber` name an attribute certificate by the same pair of issuer and serial
    /// (RFC 5755 section 6 leaves the source of its revocation status to the verifier).
    pub serial_number: &'c [u8],
    /// The issuer's `Name` as encoded, header included — what RFC 6960's `issuerNameHash` hashes.
    pub issuer_name: &'c [u8],
    /// The issuer's `subjectPublicKey` octets, "excluding the tag and length fields" — what
    /// `issuerKeyHash` hashes.
    pub issuer_key_bits: &'c [u8],
    /// The issuer's public key, which signs any CRL it issues.
    pub issuer_key: PublicKey<'c>,
    /// The issuer's `keyUsage`, where the issuer is a certificate on the path rather than an
    /// anchor a host named without one.
    pub issuer_key_usage: Option<KeyUsage>,
    /// How far down the path this certificate is, the target being 0.
    pub position: usize,
    /// What section 6.3.3 (b) compares a CRL's scope with.
    pub scope: Scope<'c>,
}

/// What of the certificate whose status is asked section 6.3.3 (b) reads, and the indirect CRL
/// issuers step (f) has validated.
///
/// [`Scope::default`] is a public-key certificate that names no distribution point and is no
/// certification authority, with no indirect CRL issuer validated — a CRL then takes it only under
/// the assumed distribution point the module comment quotes, from the certificate's own issuer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scope<'c> {
    /// The certificate's `cRLDistributionPoints` value (section 4.2.1.13), undecoded.
    pub distribution_points: Option<&'c [u8]>,
    /// Whether the certificate's `basicConstraints` asserts `cA`: steps (b)(2)(ii) and (iii).
    pub authority: bool,
    /// Whether the certificate is an attribute certificate (RFC 5755), which step (b)(2)(iv)'s
    /// `onlyContainsAttributeCerts` is about, and section 5.2.5's other two booleans exclude.
    pub attribute: bool,
    /// The issuers of indirect CRLs whose certification paths were validated to the anchor the
    /// certificate's own path ends at — step (f) for a list the certificate issuer did not sign.
    pub crl_signers: &'c [CrlSigner<'c>],
    /// The certificate's `issuerAltName` value (section 4.2.1.7), undecoded: the issuer's names
    /// besides its distinguished name, which the assumed distribution point and section 5.3.3's
    /// `certificateIssuer` are compared with ([`Self::alternative_names`], ADR 4248).
    pub issuer_alternative_names: Option<&'c [u8]>,
    /// The last instant of the certificate's validity (section 4.1.2.5's `notAfter`), where it is
    /// known: the end of what a list's or a response's silence speaks for, unless its issuer
    /// states that it keeps expired certificates' entries ([`Undetermined::IssuedAfterExpiry`]).
    pub not_after: Option<Instant>,
}

impl<'c> Scope<'c> {
    /// The scope of a public-key certificate, with no indirect CRL issuer validated.
    #[must_use]
    pub fn of(certificate: &Certificate<'c>) -> Self {
        Self {
            distribution_points: certificate.extensions.crl_distribution_points,
            authority: certificate
                .extensions
                .basic_constraints
                .is_some_and(|constraints| constraints.ca),
            attribute: false,
            crl_signers: &[],
            issuer_alternative_names: certificate.extensions.issuer_alt_name,
            not_after: certificate.validity.map(|validity| validity.not_after),
        }
    }

    /// The names of the certificate's issuer other than `issuer`, its distinguished name: what
    /// [`Self::issuer_alternative_names`] states, or none where it states nothing or will not read.
    ///
    /// An `issuerAltName` that will not read names nobody, which leaves the distinguished name
    /// alone — the one name section 5.3.3 makes every conforming `certificateIssuer` carry
    /// ("Conforming CRL issuers MUST include in this extension the distinguished name (DN) from the
    /// issuer field of the certificate"), and the one the assumed distribution point is generated
    /// from first.
    #[must_use]
    pub fn alternative_names(&self) -> Vec<x509::GeneralName<'c>> {
        self.issuer_alternative_names
            .and_then(|encoded| x509::general_names(encoded).ok())
            .unwrap_or_default()
    }

    /// The scope of an attribute certificate, which names no distribution point this reader reads.
    #[must_use]
    pub fn attribute() -> Self {
        Self {
            attribute: true,
            ..Self::default()
        }
    }
}

/// An indirect CRL's issuer, whose certification path the caller validated to the same anchor as
/// the certificate asked about (section 6.3.3 (f)).
#[derive(Debug, Clone, Copy)]
pub struct CrlSigner<'c> {
    /// The contents of its `subject` `Name`, compared with a CRL's `issuer`.
    pub name: &'c [u8],
    /// Its public key, which signs the CRL.
    pub key: PublicKey<'c>,
    /// Its `keyUsage`, where it states one: "If a key usage extension is present in the CRL
    /// issuer's certificate, verify that the cRLSign bit is set."
    pub key_usage: Option<KeyUsage>,
}

/// The revocation status of one certificate, from the material this document carries.
///
/// Never [`Revocation::NotChecked`]: that variant is about a *caller* that asked nothing, and this
/// function was asked. The answer for a path is the worst of these, which [`worst`] composes.
#[must_use]
pub fn status(subject: &Subject<'_>, material: &Material<'_>, at: Instant) -> Revocation {
    answer(subject, material, at, None, Issuance::default()).0
}

/// [`status`], with a good answer taken only from material whose issuance meets `issuance`.
///
/// Either kind of material answers, as in [`status`]: ETSI TS 119 172-4 REQ-4.2-03 c) i) sets the
/// revocation checking constraint to `eitherCheck`, and its point ii) is the issuance bound — the
/// maximum freshness the host's applicability rules set, zero by default, measured back from the
/// best signature time ([`crate::verdict::level`], [`crate::trusted_list::Rules`]).
#[must_use]
pub fn status_within(
    subject: &Subject<'_>,
    material: &Material<'_>,
    at: Instant,
    issuance: Issuance,
) -> Revocation {
    answer(subject, material, at, None, issuance).0
}

/// [`status_within`], with the instant the instance that decided was issued at — a CRL's
/// `thisUpdate`, an OCSP `SingleResponse`'s `thisUpdate` — or `None` where no instance answered.
///
/// ETSI EN 319 102-1 clause 5.2.6.4 step 4) is which instance that is, the latest issued; ETSI TS
/// 119 172-4 V1.2.1 REQ-4.5-01 i) asks the report to state its freshness against the best
/// signature time ([`crate::verdict::applicability::Report::freshness`], ADR 4013).
#[must_use]
pub fn status_within_issued(
    subject: &Subject<'_>,
    material: &Material<'_>,
    at: Instant,
    issuance: Issuance,
) -> (Revocation, Option<Instant>) {
    answer(subject, material, at, None, issuance)
}

/// [`status`] from one kind of material alone.
///
/// A signature policy can mandate the *kind* of check made on a certificate — ETSI TR 102 272
/// clause 6.6.2 and TS 119 172-2 clause 4.23.2 name a CRL check, an OCSP check, both, or either —
/// and [`status`] stops at the first answer of whichever kind, so it cannot say whether the other
/// kind would have answered too. This asks one kind and ignores the other.
#[must_use]
pub fn status_by(
    subject: &Subject<'_>,
    material: &Material<'_>,
    at: Instant,
    evidence: Evidence,
) -> Revocation {
    status_issued(subject, material, at, evidence, Issuance::default())
}

/// When a signature policy requires the material that answers a check to have been issued.
///
/// The issuance of revocation status information is a CRL's `thisUpdate` and an OCSP
/// `SingleResponse`'s `thisUpdate` — ETSI EN 319 102-1 clause 5.2.5.4's NOTE 3 sets the second
/// apart from the response's `producedAt` — and either bound applies to an answer that the
/// certificate is good. A revocation is a statement its issuer made, whenever it was made, so
/// neither withdraws one, as the window on a list does not (ADR 1067 section 3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Issuance {
    /// EN 319 102-1 clause 5.2.5.4's maximum accepted freshness, given as the instant it reaches
    /// back to from the validation time: material is fresh where its issuance is *after* it. Where
    /// this is stated, step 1 of that clause takes it in place of the interval between
    /// `thisUpdate` and `nextUpdate`, so the material's own window is not consulted.
    pub fresh_after: Option<Instant>,
    /// An instant the material must be issued at or after, beside its own freshness: TS 119 172-2
    /// clause 4.23.3's revocation data "issued a certain time after the best-signature time", and
    /// TR 102 272 clause 6.8's caution period, before whose end revocation status information is
    /// not to be used.
    pub issued_from: Option<Instant>,
    /// Which of §12.8.3.4.7's and §12.8.3.4.8's checks the material answers, where the caller
    /// knows: the two clauses state different windows for the same lists and responses (ADR 2968).
    pub basis: Basis,
}

/// The instant a `PAdES` signature's path is checked at, as ISO 32000-2 sorts it.
///
/// §12.8.3.4.7 and §12.8.3.4.8 each state when a CRL or an OCSP response "is appropriate", and the
/// two statements differ in the end of the window they fix. Where neither clause is the caller's,
/// [`Self::Unstated`] keeps ETSI EN 319 102-1 clause 5.2.5's one comparison against the material's
/// own next update (ADR 1067).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Basis {
    /// Neither clause's: a path checked for some other reason, or at an instant a document
    /// timestamp established, which §12.8.5 addresses.
    #[default]
    Unstated,
    /// §12.8.3.4.7, the signature verified "at the current UTC time":
    ///
    /// > When CRLs are being used, a CRL is appropriate only if the current UTC time is included
    /// > within the time period delimited by the thisUpdate and the nextUpdate fields of the CRL
    /// > being used.
    ///
    /// So a list whose `thisUpdate` is later than the instant asked about is not yet current.
    CurrentTime,
    /// §12.8.3.4.8, the signature verified "at the UTC time in the past indicated in" its
    /// signature timestamp attribute. Of an OCSP response, the second of two conditions:
    ///
    /// > the time indicated in the producedAt field from the OCSP response is located after the
    /// > UTC time in the past.
    PastTime,
}

impl Issuance {
    /// Whether material issued at `issued` meets this, and if not, why not.
    fn admits(self, issued: Instant) -> Result<(), Undetermined> {
        if self
            .fresh_after
            .is_some_and(|after| issued.unix_seconds() <= after.unix_seconds())
        {
            return Err(Undetermined::Stale);
        }
        if self
            .issued_from
            .is_some_and(|from| issued.unix_seconds() < from.unix_seconds())
        {
            return Err(Undetermined::IssuedBeforeRequired);
        }
        Ok(())
    }
}

/// [`status_by`], with a good answer taken only from material whose issuance meets `issuance`.
#[must_use]
pub fn status_issued(
    subject: &Subject<'_>,
    material: &Material<'_>,
    at: Instant,
    evidence: Evidence,
    issuance: Issuance,
) -> Revocation {
    answer(subject, material, at, Some(evidence), issuance).0
}

/// [`status`], or [`status_issued`] where `only` names the kind of material asked, with the
/// issue instant of the instance that decided where one did.
fn answer(
    subject: &Subject<'_>,
    material: &Material<'_>,
    at: Instant,
    only: Option<Evidence>,
    issuance: Issuance,
) -> (Revocation, Option<Instant>) {
    let asks = |kind: Evidence| only.is_none_or(|only| only == kind);
    if material.is_empty() {
        return (
            Revocation::Unknown {
                why: Undetermined::NoMaterial,
                position: subject.position,
            },
            None,
        );
    }
    let mut best: Option<Undetermined> = None;
    let mut note = |why: Undetermined| {
        // The first reason rather than the newest, for the reason `trust::Search` gives about its
        // own: the answer must not depend on the order the document happened to list its material.
        if best.is_none() {
            best = Some(why);
        }
    };
    let responses = if asks(Evidence::OcspResponse) {
        material.responses.as_slice()
    } else {
        &[]
    };
    let lists = if asks(Evidence::CertificateRevocationList) {
        material.lists.as_slice()
    } else {
        &[]
    };
    // **Every applicable instance is asked, and the latest issued one decides** — ETSI EN
    // 319 102-1 clause 5.2.6.4 step 4): "Whenever the SVA is in possession of multiple applicable
    // instances of revocation data for a certificate, the SVA shall use the latest issued instance
    // that is known to contain revocation status information about the certificate." Its NOTE 4
    // gives the case: a list that is still fresh but predates the revocation must not decide where
    // a later one says so. The first answer in the file's order is not that (review 2319 G04,
    // ADR 3939).
    let mut answers: Vec<(Instant, Revocation)> = Vec::new();
    for response in responses {
        let mut about = response
            .responses
            .iter()
            .filter(|single| names(single, subject))
            .peekable();
        if about.peek().is_none() {
            continue;
        }
        // RFC 6960 section 4.2.2.2, criteria 2 and 3: the response must have been signed by the CA
        // that issued the certificate in question, or by a certificate that CA issued which asserts
        // `id-kp-OCSPSigning`. Criterion 1 — "a local configuration of OCSP signing authority" — is
        // a host's input this program has no route for, the same shape as a trust anchor (ADR 1039).
        // The signature is the response's, so it is verified once however many statuses it states.
        if let Err(why) = authorised(subject, response, material) {
            note(why);
            continue;
        }
        // One response may state two statuses of one certificate, each with its own `thisUpdate`:
        // each is an instance of its own.
        for single in about {
            match from_status(subject, response, single, at, issuance) {
                Ok(answer) => answers.push(answer),
                Err(why) => note(why),
            }
        }
    }
    let mut coverage = Coverage::default();
    for list in lists {
        match from_list(subject, list, at, issuance) {
            Ok(Some(Listed::Revoked(answer))) => answers.push(answer),
            Ok(Some(Listed::Not { issued, reasons })) => coverage.add(issued, reasons),
            Ok(None) => {}
            Err(why) => note(why),
        }
    }
    if let Some(issued) = coverage.complete() {
        answers.push((
            issued,
            Revocation::Good {
                from: Evidence::CertificateRevocationList,
                covered: 1,
            },
        ));
    }
    let otherwise = best.unwrap_or(if coverage.is_partial() {
        Undetermined::NotAllReasons
    } else {
        Undetermined::NotCovered
    });
    decide(&answers, subject.position, otherwise)
}

/// What one CRL that takes the certificate says about it.
enum Listed {
    /// An entry names it, with the list's `thisUpdate`.
    Revoked((Instant, Revocation)),
    /// No entry names it, for the reasons the list covers — section 6.3.3's
    /// `interim_reasons_mask` — issued at `issued`.
    Not {
        /// The list's `thisUpdate`.
        issued: Instant,
        /// The reasons the list covers for this certificate.
        reasons: ReasonFlags,
    },
}

/// Section 6.3.3's `reasons_mask`, kept as the latest list that covers each reason.
///
/// The algorithm walks lists "until either the certificate status is determined to be revoked or
/// sufficient CRLs have been checked to cover all reason codes", and step (l) unions each list's
/// reasons into the mask. Step (e) skips a list that adds no reason, which is an order of
/// processing: the union here is the same whichever order the document listed its lists in, and
/// which list answers for a reason is decided as [`latest`] decides between instances — the latest
/// issued. The answer the union gives is issued at the oldest of those, the instant from which
/// every reason is known.
#[derive(Debug, Default)]
struct Coverage {
    /// For reason `n`, the latest `thisUpdate` of a list that covers it; index 0 is unused.
    latest: [Option<Instant>; 9],
}

impl Coverage {
    /// One list that does not name the certificate, for `reasons`, issued at `issued`.
    fn add(&mut self, issued: Instant, reasons: ReasonFlags) {
        for (number, held) in (0_u8..).zip(self.latest.iter_mut()).skip(1) {
            if reasons.contains(number)
                && held.is_none_or(|held| held.unix_seconds() < issued.unix_seconds())
            {
                *held = Some(issued);
            }
        }
    }

    /// The instant every reason is covered from, where every reason is.
    fn complete(&self) -> Option<Instant> {
        let mut oldest: Option<Instant> = None;
        for held in self.latest.iter().skip(1) {
            let held = (*held)?;
            if oldest.is_none_or(|oldest| held.unix_seconds() < oldest.unix_seconds()) {
                oldest = Some(held);
            }
        }
        oldest
    }

    /// Whether some reasons are covered and not all.
    fn is_partial(&self) -> bool {
        self.complete().is_none() && self.latest.iter().any(Option::is_some)
    }
}

/// The answer about one certificate from every instance that answered, or `otherwise` where none
/// did: [`latest`]'s choice, with a hold said as the suspension it is, and the chosen instance's
/// issue instant.
fn decide(
    answers: &[(Instant, Revocation)],
    position: usize,
    otherwise: Undetermined,
) -> (Revocation, Option<Instant>) {
    match latest(answers) {
        Some((
            issued,
            Revocation::Revoked {
                at: since,
                reason: Some(RevocationReason::CertificateHold),
                ..
            },
        )) => (
            Revocation::Unknown {
                why: Undetermined::OnHold { since },
                position,
            },
            Some(issued),
        ),
        Some((issued, answer)) => (answer, Some(issued)),
        None => (
            Revocation::Unknown {
                why: otherwise,
                position,
            },
            None,
        ),
    }
}

/// Which of the instances that answered about one certificate decides, each with the instant it
/// was issued at (a CRL's `thisUpdate`, an OCSP `SingleResponse`'s `thisUpdate`).
///
/// **The latest issued**, by EN 319 102-1 clause 5.2.6.4 step 4), with one rule ahead of it: a
/// revocation for any reason but `certificateHold` stands whatever was issued after it. RFC 5280
/// section 5.3.1 makes the hold the one reversible reason — a held certificate "may be released"
/// by `removeFromCRL` — so a later instance that does not list a revoked certificate contradicts
/// its issuer rather than lifting anything, and the contradiction is not resolved in the
/// certificate's favour. Equal instants rank a revocation above a hold and a hold above a good
/// answer, so the answer never depends on the order the document listed its material.
fn latest(answers: &[(Instant, Revocation)]) -> Option<(Instant, Revocation)> {
    let held = |answer: &Revocation| {
        matches!(
            answer,
            Revocation::Revoked {
                reason: Some(RevocationReason::CertificateHold),
                ..
            }
        )
    };
    let severity = |answer: &Revocation| match answer {
        Revocation::Revoked { .. } if held(answer) => 1_u8,
        Revocation::Revoked { .. } => 2,
        _ => 0,
    };
    let key = |(issued, answer): &(Instant, Revocation)| (issued.unix_seconds(), severity(answer));
    let permanent = answers
        .iter()
        .filter(|(_, answer)| severity(answer) == 2)
        .max_by_key(|answer| key(answer))
        .cloned();
    permanent.or_else(|| answers.iter().max_by_key(|answer| key(answer)).cloned())
}

/// The worse of two answers, which is how a path's status is composed from its certificates'.
///
/// The order is `Revoked` worst, then `Unknown`, then `Good`, then `NotChecked` — and `NotChecked`
/// is last because it is a statement about the caller rather than about the path, so any real
/// answer displaces it.
#[must_use]
pub fn worst(left: Revocation, right: Revocation) -> Revocation {
    let rank = |answer: &Revocation| match *answer {
        Revocation::Revoked { .. } => 3u8,
        Revocation::Unknown { .. } => 2,
        Revocation::Good { .. } => 1,
        Revocation::NotChecked => 0,
    };
    if rank(&right) > rank(&left) {
        right
    } else {
        left
    }
}

/// What one CRL says about one certificate, or `Ok(None)` where it says nothing about it.
fn from_list(
    subject: &Subject<'_>,
    list: &CertificateList<'_>,
    at: Instant,
    issuance: Issuance,
) -> Result<Option<Listed>, Undetermined> {
    let scope = list.scope().map_err(Undetermined::Unreadable)?;
    // Section 6.3.3 (b) and (d), for every distribution point the certificate names and then the
    // assumed one: the reasons this list covers for the certificate, where any point takes it.
    let Some(reasons) = interim_reasons(subject.issuer, &subject.scope, list, scope.as_ref())
    else {
        // A list from the certificate's own issuer that states a scope and still takes the
        // certificate under no point has left it out, and that is worth saying; any other list
        // is simply somebody else's.
        return if scope.is_some() && list.issuer == subject.issuer {
            Err(Undetermined::ScopedByDistributionPoint)
        } else {
            Ok(None)
        };
    };
    // Section 6.3.3 (f): the certificate issuer's key where it issued the list, which its path
    // already validated; an indirect list's issuer where the caller validated one to the same
    // anchor.
    let (key, key_usage) = if list.issuer == subject.issuer {
        (subject.issuer_key, subject.issuer_key_usage)
    } else {
        let signer = subject
            .scope
            .crl_signers
            .iter()
            .find(|signer| signer.name == list.issuer)
            .ok_or(Undetermined::CrlIssuerNotValidated)?;
        (signer.key, signer.key_usage)
    };
    // Section 6.3.3 (f)'s second sentence: "If a key usage extension is present in the CRL
    // issuer's certificate, verify that the cRLSign bit is set."
    if key_usage.is_some_and(|usage| !usage.crl_sign()) {
        return Err(Undetermined::KeyUsageForbidsCrlSigning);
    }
    // Section 6.3.3 (g): "Validate the signature on the complete CRL using the public key
    // validated in step (f)."
    if !crate::certificate_signature::verify(
        list.tbs,
        list.signature_algorithm,
        list.signature_parameters,
        list.signature,
        key,
    )
    .map_err(Undetermined::AlgorithmNotVerifiable)?
    {
        return Err(Undetermined::NotUnderIssuersKey);
    }
    // Section 6.3.3 (j), before the freshness test: a revocation is a statement its issuer made,
    // and the window on the *list* does not withdraw it. ADR 1067 section 3.
    let search = list
        .search(
            subject.issuer,
            &subject.scope.alternative_names(),
            subject.serial_number,
        )
        .map_err(|refusal| match refusal {
            MaterialRefusal::Unreadable(DerError::TooLarge) => Undetermined::TooLarge,
            other => Undetermined::Unreadable(other),
        })?;
    let (entry, unprocessed_entry_extension) = match search {
        Search::Named(entry) => (Some(entry), None),
        Search::NotListed {
            unrecognised_critical,
        } => (None, unrecognised_critical),
    };
    if let Some(entry) = entry {
        // Section 6.3.3 (k): "If (cert_status is removeFromCRL), then set cert_status to
        // UNREVOKED." Which leaves this list saying nothing about the certificate — the entry
        // exists to withdraw an earlier one — so the search goes on.
        if entry.reason == Some(RevocationReason::RemoveFromCrl) {
            return Ok(None);
        }
        return Ok(Some(Listed::Revoked((
            list.this_update,
            Revocation::Revoked {
                at: entry.revoked_at,
                invalid_from: entry.invalid_from,
                reason: entry.reason,
                from: Evidence::CertificateRevocationList,
                position: subject.position,
            },
        ))));
    }
    // Section 5.2.5, quoted in the module comment: an unsupported critical extension makes "the
    // status of any certificate not listed on this CRL" unknown. Checked *here* rather than at the
    // top, because a certificate the list does name is named whatever else it states.
    // Section 5.3's twin of it for an entry's extensions, under the same reading.
    // A delta list's critical `deltaCRLIndicator` is one such extension, said as the delta it
    // marks rather than as a bare identifier (ADR 4249).
    if list.is_delta() {
        return Err(Undetermined::DeltaNotApplied);
    }
    if let Some(oid) = list.unrecognised_critical.or(unprocessed_entry_extension) {
        return Err(Undetermined::UnrecognisedCriticalExtension(
            x509::dotted(oid).unwrap_or_else(|| "an unreadable object identifier".to_owned()),
        ));
    }
    // Section 6.3.3 (a)(1): "If the current time is after the value of the CRL next update field"
    // the list is to be replaced, which needs the network this program does not have. Section
    // 5.1.2.5 requires a conforming issuer to state one, and says the behaviour without it "is not
    // specified by this profile" — so an absent `nextUpdate` is undetermined rather than eternal.
    issuance.admits(list.this_update)?;
    // §12.8.3.4.7's window has two ends at the current time, and `thisUpdate` is the first.
    if issuance.basis == Basis::CurrentTime && at.unix_seconds() < list.this_update.unix_seconds() {
        return Err(Undetermined::Stale);
    }
    // A list's silence speaks for the certificates its issuer still lists, and section 3.3 lets
    // an issuer drop an entry once one regularly scheduled list issued past the certificate's
    // validity has carried it — so a list issued after the certificate expired may be silent about
    // a revocation. `expiredCertsOnCRL` at or before the expiry is its issuer saying it was not.
    if issued_after_expiry(subject, list.this_update, list.expired_certs_on_crl) {
        return Err(Undetermined::IssuedAfterExpiry);
    }
    let not_listed = Listed::Not {
        issued: list.this_update,
        reasons,
    };
    if issuance.fresh_after.is_some() {
        return Ok(Some(not_listed));
    }
    let Some(next_update) = list.next_update else {
        return Err(Undetermined::Stale);
    };
    // **Only one end of the window is a freshness test, and the other end was a defect.** ETSI
    // EN 319 102-1 clause 5.2.5 states the rule as one comparison: with no configured maximum, the
    // accepted freshness is the interval between `thisUpdate` and `nextUpdate`, and the list is
    // fresh where its issuance is no earlier than the validation time minus that interval — which
    // reduces to `nextUpdate` being after the instant asked about. A list issued *after* the
    // instant is not stale by that rule but fresher than one issued before it, and the note under it
    // says why: where the signing time is known, a checker set to demand zero staleness accepts
    // revocation data only if it was issued after that moment. Refusing such a list is what
    // would make §12.8.4's whole construction useless — a document security store is assembled
    // after signing, so every list in one postdates the signature it is evidence about.
    if at.unix_seconds() > next_update.unix_seconds() {
        return Err(Undetermined::Stale);
    }
    Ok(Some(not_listed))
}

/// Section 6.3.3 (b) and (d) over every distribution point that may take `list` for the
/// certificate: the union of each taking point's `interim_reasons_mask`, or `None` where no point
/// takes it or the points that do cover no reason.
///
/// The points are the certificate's own `cRLDistributionPoints`, then the one the algorithm's last
/// paragraph assumes for "any available CRLs not specified in a distribution point but issued by
/// the certificate issuer": "assume a DP with both the reasons and the cRLIssuer fields omitted and
/// a distribution point name of the certificate issuer". A document security store says of no list
/// which point it came from, so every point is tried against every list. The assumed point's name
/// is every name of the issuer: "the sequence of names in fullName is generated from the
/// certificate issuer field as well as the certificate issuerAltName extension".
/// A `cRLDistributionPoints` that will not read leaves the assumed point.
///
/// `issuer` is the contents of the certificate's `issuer` `Name` and `certificate` what else of it
/// step (b) reads; a [`Subject`]'s two fields, or [`Scope::of`] a certificate no path was asked
/// about.
pub(crate) fn interim_reasons(
    issuer: &[u8],
    certificate: &Scope<'_>,
    list: &CertificateList<'_>,
    scope: Option<&x509::IssuingDistributionPoint<'_>>,
) -> Option<ReasonFlags> {
    let named = certificate
        .distribution_points
        .and_then(|encoded| x509::distribution_points(encoded).ok())
        .unwrap_or_default();
    let mut issuer_names = vec![x509::GeneralName::Directory(issuer)];
    issuer_names.extend(certificate.alternative_names());
    let assumed = x509::DistributionPoint {
        name: Some(x509::PointName::Full(issuer_names)),
        ..x509::DistributionPoint::default()
    };
    let reasons = named
        .iter()
        .chain(std::iter::once(&assumed))
        .filter(|point| takes(point, issuer, certificate, list, scope))
        .fold(ReasonFlags::NONE, |reasons, point| {
            // Step (d): the intersection of the point's reasons and the list's
            // `onlySomeReasons`, either standing for all-reasons where it is omitted.
            let stated = point.reasons.unwrap_or(ReasonFlags::ALL);
            let covered = scope
                .and_then(|scope| scope.only_some_reasons)
                .unwrap_or(ReasonFlags::ALL);
            reasons.union(stated.intersection(covered))
        });
    // Step (e): a list that covers no reason is no list for this certificate.
    (reasons != ReasonFlags::NONE).then_some(reasons)
}

/// Section 6.3.3 (b): whether distribution point `point` takes `list` for the certificate.
fn takes(
    point: &x509::DistributionPoint<'_>,
    certificate_issuer: &[u8],
    certificate: &Scope<'_>,
    list: &CertificateList<'_>,
    scope: Option<&x509::IssuingDistributionPoint<'_>>,
) -> bool {
    // (b)(1): "If the DP includes cRLIssuer, then verify that the issuer field in the complete CRL
    // matches cRLIssuer in the DP and that the complete CRL contains an issuing distribution point
    // extension with the indirectCRL boolean asserted. Otherwise, verify that the CRL issuer
    // matches the certificate issuer."
    let issued = match &point.crl_issuer {
        Some(names) => {
            names.contains(&x509::GeneralName::Directory(list.issuer))
                && scope.is_some_and(|scope| scope.indirect)
        }
        None => list.issuer == certificate_issuer,
    };
    if !issued {
        return false;
    }
    let Some(scope) = scope else {
        return true;
    };
    // (b)(2)(i). A relative name is appended to the CRL issuer's name, which (b)(1) has just
    // matched with the point's `cRLIssuer` or with the certificate issuer — the two names section
    // 4.2.1.13 appends a point's fragment to.
    if let Some(listed) = &scope.name {
        let listed = resolved(listed, list.issuer);
        let named = match (&point.name, &point.crl_issuer) {
            (Some(name), _) => resolved(name, list.issuer),
            (None, Some(names)) => names.iter().map(|name| comparable(*name)).collect(),
            (None, None) => Vec::new(),
        };
        if !listed.iter().any(|name| named.contains(name)) {
            return false;
        }
    }
    // (b)(2)(ii) to (iv), with an attribute certificate (RFC 5755) the one
    // `onlyContainsAttributeCerts` is about and the other two exclude.
    match scope.only {
        None => true,
        Some(x509::OnlyContains::AttributeCertificates) => certificate.attribute,
        Some(x509::OnlyContains::UserCertificates) => {
            !certificate.attribute && !certificate.authority
        }
        Some(x509::OnlyContains::AuthorityCertificates) => {
            !certificate.attribute && certificate.authority
        }
    }
}

/// A name as compared in step (b)(2)(i): whether it is a distinguished name, and its octets — a
/// `Name`'s contents, or another form's whole encoding.
type Comparable = (bool, Vec<u8>);

/// A `GeneralName` as [`Comparable`].
fn comparable(name: x509::GeneralName<'_>) -> Comparable {
    match name {
        x509::GeneralName::Directory(contents) => (true, contents.to_vec()),
        x509::GeneralName::Other(encoding) => (false, encoding.to_vec()),
    }
}

/// Every name a `DistributionPointName` stands for, a relative one appended to `issuer`'s
/// contents as its last relative distinguished name.
fn resolved(name: &x509::PointName<'_>, issuer: &[u8]) -> Vec<Comparable> {
    match name {
        x509::PointName::Full(names) => names.iter().map(|name| comparable(*name)).collect(),
        x509::PointName::RelativeToIssuer(attributes) => {
            // `RelativeDistinguishedName ::= SET SIZE (1..MAX) OF AttributeTypeAndValue`; the
            // point carries the SET's contents under its own implicit tag.
            let fragment = wanted::tlv(der::SET, attributes);
            vec![(true, [issuer, fragment.as_slice()].concat())]
        }
    }
}

/// Whether material issued at `issued` is silent about the certificate for want of scope: issued
/// after the certificate's `notAfter`, with no statement from its issuer — `kept_from`, a CRL's
/// `expiredCertsOnCRL` or a response's archive cutoff — that notices are kept from that expiry
/// on (ADR 4364).
///
/// ETSI EN 319 102-1 section 5.6.2.2.4, NOTE 3, puts in a revocation check's scope "the fact the
/// certificate is not expired at the issuance date of the revocation data, unless the issuing CA
/// states that it provides revocation status information for expired certificates".
///
/// A certificate whose validity this reader was not given is not judged by it.
fn issued_after_expiry(subject: &Subject<'_>, issued: Instant, kept_from: Option<Instant>) -> bool {
    let Some(not_after) = subject.scope.not_after else {
        return false;
    };
    if issued.unix_seconds() <= not_after.unix_seconds() {
        return false;
    }
    kept_from.is_none_or(|kept| kept.unix_seconds() > not_after.unix_seconds())
}

/// What `single`, one status of an authorised OCSP response that names the certificate, says of it,
/// and when that was so.
fn from_status(
    subject: &Subject<'_>,
    response: &BasicResponse<'_>,
    single: &SingleResponse<'_>,
    at: Instant,
    issuance: Issuance,
) -> Result<(Instant, Revocation), Undetermined> {
    match single.status {
        CertStatus::Revoked { at: when, reason } => Ok((
            single.this_update,
            Revocation::Revoked {
                at: when,
                invalid_from: None,
                reason,
                from: Evidence::OcspResponse,
                position: subject.position,
            },
        )),
        // Section 2.2: "unknown" indicates "that the responder doesn't know about the certificate
        // being requested", which is not a statement that it is good.
        CertStatus::Unknown => Err(Undetermined::NotCovered),
        CertStatus::Good => {
            // RFC 6960 section 4.4.4's archive cutoff is the response's `expiredCertsOnCRL`: a
            // responder that retains no notice past expiry says nothing by "good" about a
            // certificate that had expired when it answered (ADR 4364).
            if issued_after_expiry(subject, single.this_update, single.archive_cutoff) {
                return Err(Undetermined::IssuedAfterExpiry);
            }
            // **The window is one-ended where the responder states one, and the other end is where
            // the two cases differ.** Section 2.4: "If nextUpdate is not set, the responder is
            // indicating that newer revocation information is available all the time." So:
            //
            // - with a `nextUpdate`, freshness is ETSI EN 319 102-1 clause 5.2.5's single
            //   comparison against it — `from_list` carries that argument — and a response produced
            //   *after* the instant asked about is evidence about it rather than stale;
            // - without one the responder has said its answer speaks for the moment it was made, so
            //   the instant it was made is the only end this reader can state, and a question put
            //   before it is not one this response answers.
            issuance.admits(single.this_update)?;
            // §12.8.3.4.8: at a time in the past, a response is appropriate only where its
            // `producedAt` "is located after the UTC time in the past".
            if issuance.basis == Basis::PastTime
                && response.produced_at.unix_seconds() <= at.unix_seconds()
            {
                return Err(Undetermined::Stale);
            }
            match single.next_update {
                // EN 319 102-1 clause 5.2.5.4 step 1: a stated maximum freshness is the test.
                _ if issuance.fresh_after.is_some() => {}
                Some(until) => {
                    if at.unix_seconds() > until.unix_seconds() {
                        return Err(Undetermined::Stale);
                    }
                }
                None => {
                    if at.unix_seconds() < single.this_update.unix_seconds() {
                        return Err(Undetermined::Stale);
                    }
                }
            }
            Ok((
                single.this_update,
                Revocation::Good {
                    from: Evidence::OcspResponse,
                    covered: 1,
                },
            ))
        }
    }
}

/// RFC 6960 section 4.4.4's archive cutoff for one certificate, as one authorised response states
/// it: "\[t]he date obtained by subtracting this retention interval value from the producedAt time
/// in a response is defined as the certificate's \"archive cutoff\" date", so the responder's
/// retention interval is the distance from the cutoff to `producedAt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatedRetention {
    /// The response's `producedAt`.
    pub produced_at: Instant,
    /// The `SingleResponse`'s archive cutoff.
    pub archive_cutoff: Instant,
}

/// Every archive cutoff an OCSP response in `material` states for `subject`'s certificate, from a
/// response whose responder is authorised for it under RFC 6960 section 4.2.2.2 — or, where none
/// does, why not: no response names the certificate, the ones that do are not authorised, or they
/// state no cutoff.
///
/// No instant bounds which responses count: a cutoff is a statement of the responder's retention
/// practice, not of the certificate's status at a time, so the freshness a policy places on status
/// information does not apply to it. At most every response the material holds is asked once,
/// bounded where the material was read.
///
/// # Errors
///
/// [`Undetermined`], naming why no authorised response stated a cutoff.
pub fn stated_retention(
    subject: &Subject<'_>,
    material: &Material<'_>,
) -> Result<Vec<StatedRetention>, Undetermined> {
    let mut stated = Vec::new();
    let mut why = Undetermined::NotCovered;
    for response in &material.responses {
        // The latest of its statuses of the certificate, as the status itself is decided.
        let Some(single) = response
            .responses
            .iter()
            .filter(|single| names(single, subject))
            .max_by_key(|single| single.this_update.unix_seconds())
        else {
            continue;
        };
        if let Err(refusal) = authorised(subject, response, material) {
            // An authorised response without a cutoff is the more telling of the two reasons.
            if why != Undetermined::NoArchiveCutoff {
                why = refusal;
            }
            continue;
        }
        match single.archive_cutoff {
            Some(archive_cutoff) => stated.push(StatedRetention {
                produced_at: response.produced_at,
                archive_cutoff,
            }),
            None => why = Undetermined::NoArchiveCutoff,
        }
    }
    if stated.is_empty() {
        return Err(why);
    }
    Ok(stated)
}

/// What became of asking whether an issuer signed what a revocation list or a response states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vouched {
    /// It did.
    ByTheIssuer,
    /// None of those asked did: the arithmetic said no, or there is no signature of theirs to put to
    /// it, the value being none or the algorithm another family's.
    ByNobodyKnown,
    /// The arithmetic was not done: the algorithm is none this program computes under that key, or
    /// the scheme stopped before it.
    NotChecked,
}

/// Whether the key of one of `subjects`' issuers signed `list`, asked as [`from_list`] asks it of
/// the list a certificate's own issuer made: section 6.3.3 (f)'s `cRLSign` and (g)'s signature.
pub(crate) fn listed_by_an_issuer(subjects: &[Subject<'_>], list: &CertificateList<'_>) -> Vouched {
    let mut found = Vouched::ByNobodyKnown;
    let may_sign = |subject: &&Subject<'_>| subject.issuer_key_usage.is_none_or(KeyUsage::crl_sign);
    for subject in subjects.iter().filter(may_sign) {
        match crate::certificate_signature::verify(
            list.tbs,
            list.signature_algorithm,
            list.signature_parameters,
            list.signature,
            subject.issuer_key,
        ) {
            Ok(true) => return Vouched::ByTheIssuer,
            Ok(false) => {}
            Err(why)
                if why.is_no_signature_value()
                    || is_of_another_family(list.signature_algorithm, subject.issuer_key) => {}
            Err(_) => found = Vouched::NotChecked,
        }
    }
    found
}

/// Those of `subjects` for which one of section 4.2.2.2's responders signed `response`, or may have
/// where the signature was not checked; asked only of a subject one of its statuses [`names`].
///
/// The signature is over the whole response and not over one status, so it is verified once for
/// each subject however many of the [`MAX_SINGLE_RESPONSES`] statuses name it.
pub(crate) fn answered_about<'s, 'a>(
    subjects: &'s [Subject<'a>],
    response: &BasicResponse<'_>,
    material: &Material<'_>,
) -> Vec<(&'s Subject<'a>, Vouched)> {
    subjects
        .iter()
        .filter(|subject| {
            response
                .responses
                .iter()
                .any(|single| names(single, subject))
        })
        .filter_map(|subject| match authorised(subject, response, material) {
            Ok(_) => Some((subject, Vouched::ByTheIssuer)),
            Err(Undetermined::AlgorithmNotVerifiable(why)) if !why.is_no_signature_value() => {
                Some((subject, Vouched::NotChecked))
            }
            Err(_) => None,
        })
        .collect()
}

/// Whether a `SingleResponse`'s `CertID` names an issuer whose encoded `Name` is `issuer_name`.
pub(crate) fn names_issuer(single: &SingleResponse<'_>, issuer_name: &[u8]) -> bool {
    Digest::from_oid(single.hash_algorithm)
        .is_some_and(|digest| digest.compute(&[issuer_name]) == single.issuer_name_hash)
}

/// Whether a `SingleResponse`'s `CertID` names this certificate — RFC 6960 section 4.1.1's three
/// fields, all three of them.
pub(crate) fn names(single: &SingleResponse<'_>, subject: &Subject<'_>) -> bool {
    if single.serial_number != subject.serial_number {
        return false;
    }
    let Some(digest) = Digest::from_oid(single.hash_algorithm) else {
        return false;
    };
    digest.compute(&[subject.issuer_name]) == single.issuer_name_hash
        && digest.compute(&[subject.issuer_key_bits]) == single.issuer_key_hash
}

/// The delegated responders RFC 6960 section 4.2.2.2's criterion 3 authorised to answer about
/// `subject`: for each response in `material` whose `CertID` names the certificate, the
/// delegation certificate the response carried, issued under the certificate's issuer's key and
/// asserting `id-kp-OCSPSigning`, under whose key the response verifies — by the same check
/// [`status`] takes the response's answer by — each beside the `signatureAlgorithm` of the
/// response it signed. A response its CA signed itself (criterion 2) names no delegate, and an
/// unauthorised response none either.
///
/// ETSI TS 119 312 clause 9.5 asks each such key — "OCSP responder keys" — to resist over its
/// certificate's validity (ADR 3057).
#[must_use]
pub fn delegated_responders<'m>(
    subject: &Subject<'_>,
    material: &Material<'m>,
) -> Vec<(Certificate<'m>, &'m [u8])> {
    let mut delegates: Vec<(Certificate<'m>, &'m [u8])> = Vec::new();
    for response in &material.responses {
        if !response
            .responses
            .iter()
            .any(|single| names(single, subject))
        {
            continue;
        }
        if let Ok(Some(delegate)) = authorised(subject, response, material)
            && !delegates.iter().any(|(held, _)| *held == delegate)
        {
            delegates.push((delegate, response.signature_algorithm));
        }
    }
    delegates
}

#[cfg(test)]
thread_local! {
    /// How often this thread has asked who signed a response, each a signature over all of it.
    pub(crate) static AUTHORISED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// RFC 6960 section 4.2.2.2's authorisation check, and the signature that goes with it: `None`
/// where the CA signed the response itself, and the delegation certificate where a delegate did.
fn authorised<'m>(
    subject: &Subject<'_>,
    response: &BasicResponse<'m>,
    material: &Material<'_>,
) -> Result<Option<Certificate<'m>>, Undetermined> {
    #[cfg(test)]
    AUTHORISED.with(|count| count.set(count.get().saturating_add(1)));
    // Criterion 2: the CA that issued the certificate in question signed the response itself.
    //
    // **A failure here is not the end of the search**, and the distinction cost this module a
    // wrong answer on two real documents before it was written down: a response signed by a
    // delegate has a signature the CA's key cannot even be shaped against, so the arithmetic
    // refuses it by *name* rather than by returning false — and a `?` there would report "this
    // program does not verify 1.2.840.113549.1.1.11", which is untrue twice over. Criterion 3 is
    // below and has to be reached, and where no delegate is found either, an algorithm of a family
    // the CA's key is not of leaves the answer that nobody authorised signed.
    let mut refusal = Undetermined::ResponderNotAuthorised;
    match crate::certificate_signature::verify(
        response.tbs,
        response.signature_algorithm,
        response.signature_parameters,
        response.signature,
        subject.issuer_key,
    ) {
        Ok(true) => return Ok(None),
        Ok(false) => {}
        Err(_) if is_of_another_family(response.signature_algorithm, subject.issuer_key) => {}
        Err(unverified) => refusal = Undetermined::AlgorithmNotVerifiable(unverified),
    }
    // Criterion 3: a delegation. The responder's certificate is one the response carried, or one
    // the document's own store carried; either way it must be issued by the same CA — "[s]ystems
    // relying on OCSP responses MUST recognize a delegation certificate as being issued by the CA
    // that issued the certificate in question only if the delegation certificate and the
    // certificate being checked for revocation were signed by the same key" — and must assert
    // `id-kp-OCSPSigning`.
    for candidate in &response.certificates {
        let Ok(responder) = x509::read(*candidate) else {
            continue;
        };
        if responder.indefinite_lengths || responder.issuer != subject.issuer {
            continue;
        }
        let Some(usage) = responder.extensions.extended_key_usage else {
            continue;
        };
        if !asserts_ocsp_signing(usage) {
            continue;
        }
        // The delegation certificate is itself signed by the CA, which is what makes it a
        // delegation rather than a claim; and the response is signed by the delegate.
        match crate::certificate_signature::verify(
            responder.tbs,
            responder.signature_algorithm,
            responder.signature_parameters,
            responder.signature,
            subject.issuer_key,
        ) {
            Ok(true) => {}
            // Not this CA's delegate, or a delegation this program cannot check: either way the
            // next candidate gets its turn, for the reason criterion 2 above carries.
            Ok(false) => continue,
            Err(_) if is_of_another_family(responder.signature_algorithm, subject.issuer_key) => {
                continue;
            }
            Err(unverified) => {
                refusal = Undetermined::AlgorithmNotVerifiable(unverified);
                continue;
            }
        }
        match crate::certificate_signature::verify(
            response.tbs,
            response.signature_algorithm,
            response.signature_parameters,
            response.signature,
            responder.public_key,
        ) {
            // RFC 6960 section 4.2.2.2 delegates by a certificate, and RFC 5280 section 6.1.3
            // (a)(2) relies on one only inside its validity period: asked at the instant the
            // delegate says it signed, since an archived response outlives its responder.
            Ok(true)
                if !responder
                    .validity
                    .is_some_and(|period| period.includes(response.produced_at)) =>
            {
                refusal = Undetermined::ResponderNotValidWhenItAnswered;
            }
            Ok(true) => return Ok(Some(responder)),
            Ok(false) => refusal = Undetermined::NotUnderIssuersKey,
            Err(_) if is_of_another_family(response.signature_algorithm, responder.public_key) => {
                refusal = Undetermined::NotUnderIssuersKey;
            }
            Err(unverified) => refusal = Undetermined::AlgorithmNotVerifiable(unverified),
        }
    }
    // Nothing in `material` is consulted for a responder certificate: §12.8.4.3's `/Certs` is "an
    // array of all certificates used for the signatures", and a certificate that is not inside the
    // response is not one the responder offered. Naming the field keeps the reduction visible
    // rather than making it look like an oversight.
    let _ = material;
    Err(refusal)
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod scoped_tests;

#[cfg(test)]
mod alternative_tests;

#[cfg(test)]
mod silence_tests;

#[cfg(test)]
mod delta_tests;
