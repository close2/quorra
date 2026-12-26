//! ETSI TS 119 172-4 clause 4.5's applicability rules checking report: what REQ-4.5-01 says the
//! report on a signature checked against EU trusted lists holds beside clause 4.4.2's level
//! ([`super::level`]), and REQ-4.2-03 e) and f)'s cryptographic information.
//!
//! # What each item is, and where it comes from
//!
//! - **a)**, the scope of the check, is a text the clause prints and requires; [`Scope`] names it
//!   and carries the clause's heading and sentence as printed ([`Scope::heading`],
//!   [`Scope::text`]). They are the only ETSI words this tree carries as written: the owner read
//!   the requirement to print them as the permission to (`doc/questions/A855`, ADR 2897).
//! - **b)**, the signer as the signing certificate represents it: every attribute of its
//!   `subject` field and, where present, every name of its `subjectAltName` extension
//!   ([`Signer`]).
//! - **c)**, a pseudonym: the clause asks that its use be indicated where one was used at the best
//!   signature time. The certificate used at that time is the signing certificate, and X.520's
//!   `pseudonym` attribute (`2.5.4.65`) in its subject is the use ([`Signer::pseudonym`]).
//! - **d) ii)**, the timing information, each where it applies: the claimed signing time (the
//!   `signingTime` signed attribute, and §12.8.1's `/M`), the document timestamps over this
//!   signature, its own signature timestamp, the revocation of the signer's certificate, the issue
//!   and next-update times of the revocation information about it, and the best signature time
//!   ([`Timing`]).
//! - **d) iii)**, each time's evidential relevance and assurance: a claim is a claim, a token's time
//!   is established or not, and a token carries its policy identifier and accuracy. Whether a
//!   token is an EU qualified time stamp (item 3)) is TS 119 615 clause 4.7's determination — the
//!   clause's NOTE 3 names clause 4.6, the issuer's determination clause 4.7 runs twice — over the
//!   host's lists at the instant the token's authority was asked about and at its `genTime`
//!   ([`EuQualified`]). Clause 4.7.1 determines a status only for a token that is valid, so a
//!   token whose time was not established is said as not determined for that reason.
//! - **d) i)**, the absence of the token's authority from a Member State's list as a service of
//!   type `TSA/QTST` or `TSA`: TS 119 615 clause 4.3, which the clause's NOTE 2 points at, run for
//!   both types at the token's `genTime` ([`Assurance::Token`]'s `listed`, empty for the absence).
//! - **f)**, every attribute of the signer, signed or unsigned, named where this tree knows its
//!   identifier, and a `commitment-type-indication`'s commitment named, which the clause's NOTE 5
//!   points at ([`SignatureAttribute`]). A signed `signer-attributes-v2`'s SAML assertions are
//!   shown with it, read and their signatures checked ([`CarriedAssertion`]): ETSI EN 319 102-1
//!   clause 5.2.8.4.2.7 makes a signed assertion no rule constrains available for the driving
//!   application to decide on, and SAML 2.0 core section 2.3.3 forbids relying on the contents of
//!   one whose signature is invalid (ADR 2922).
//! - **h)** and **REQ-4.2-03 e)**, the cryptographic suite the signature was made with: the digest,
//!   the signature algorithm and the key's size ([`Cryptography::Suite`]). The clause also asks for
//!   potential security issues against either national rules or ETSI TS 119 312, with which was
//!   used said: [`Report::security`] is the assessment against TS 119 312 V2.1.1's tables, each
//!   issue naming the table or clause it failed ([`ts_119_312`], ADR 2896). No national rules are
//!   held, so the report never claims them.
//! - **REQ-4.2-03 f)**: a suite this tree cannot verify does not invalidate the signature; the
//!   result is indeterminate and a warning names the suite and says it is not supported
//!   ([`Cryptography::NotSupported`]).
//! - **i)**, the freshness of the revocation status information used about the signing
//!   certificate, with respect to the best signature time ([`Report::freshness`], ADR 4013).
//!
//! Items e), g) and j) are the report's other sentences already: the signed data is what
//! `/ByteRange` covers and §12.8.1's first question reports, g)'s overall status is the verdict
//! and [`super::Level`], and j) is optional.
//!
//! # Revocation times are the material's statements
//!
//! d) ii) 4) and 5) ask for times, and the verdict's revocation answer ([`super::Valid::revocation`])
//! is what weighed them. The times here are what the document's material states about the signer's
//! certificate — a list by the certificate's issuer, a response by its serial number (RFC 5280
//! section 5.1.2.3 and RFC 6960 section 4.1.1's identifiers) — and they are reported as statements,
//! never as established instants ([`Assurance::StatedBy`]).

use super::{BestSignatureTime, Proof};
use crate::cms::{self, Digest, SignedData};
use crate::der::DerError;
use crate::policy_rules::signer_attributes;
use crate::revocation::{
    self, CertStatus, Evidence, Material, MaterialRefusal, RevocationReason, Vouched,
};
use crate::saml::{self, Saml, SignatureCheck};
use crate::signature::{Authenticity, Family, Signature, StoredCertificates};
use crate::timestamp::{self, Accuracy, AskedAt, Chain, Time};
use crate::trust::names::{self, Name, NamedAttribute, Unreadable};
use crate::trust::{CertifiedKey, Responder, TrustAnchors};
use crate::trusted_list::TrustedList;
use crate::trusted_list::time_stamp::{self, ListedAuthority};
use crate::x509::{self, Instant, KeyUsage};
use ts_119_312::KeyRole;

/// X.520's `id-at-pseudonym`, `2.5.4.65` — the attribute ETSI EN 319 412-2 clause 4.2.4 has a
/// natural person's certificate state a pseudonym in.
const PSEUDONYM: &str = "2.5.4.65";

/// RFC 8551 section 2.5.2's `smimeCapabilities`, `1.2.840.113549.1.9.15`.
const SMIME_CAPABILITIES: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x0F];

/// How many names of a `subjectAltName` the report reads before it stops and says so.
pub const MAX_ALTERNATIVE_NAMES: usize = 32;

/// REQ-4.5-01 a)'s scope: the check run is the applicability rules checking for European qualified
/// electronic signatures and seals using trusted lists.
///
/// One variant, because this tree runs one such check; a type, so that the clause's text is in
/// one place and a host that words the rest of the report in another language still prints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Scope {
    /// ETSI TS 119 172-4's rules for EU qualified electronic signatures and seals, checked against
    /// EU Member States' trusted lists in the sense of the European legislation applicable at the
    /// time of signing — Directive 1999/93/EC or Regulation (EU) No 910/2014.
    EuQualifiedUsingTrustedLists,
}

impl Scope {
    /// REQ-4.5-01 a)'s heading, as ETSI TS 119 172-4 V1.2.1 prints it (`doc/questions/A855`,
    /// `doc/questions/A1171`).
    #[must_use]
    pub const fn heading(self) -> &'static str {
        match self {
            Self::EuQualifiedUsingTrustedLists => {
                "Signature applicability rules checking (validation rules) for European \
                 qualified electronic signatures/seals using trusted lists"
            }
        }
    }

    /// REQ-4.5-01 a)'s sentence under the heading, as V1.2.1 prints it — its first word in lower
    /// case and its two bibliography markers kept, because the item asks for the text and the
    /// markers are in it (ADR 4006); the semicolon that closes the item in the clause's list is the
    /// list's and is not carried.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::EuQualifiedUsingTrustedLists => {
                "validation of digital signature to identify whether it can be considered \
                 technically suitable to implement a European qualified electronic \
                 signature/seal using EUMS trusted lists in the sense of the applicable European \
                 legislation at the time of signing, i.e. either Directive 1999/93/EC [i.2] or \
                 Regulation (EU) No 910/2014 [i.1]"
            }
        }
    }
}

/// REQ-4.5-01 b) and c): the signer as its certificate represents it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signer {
    /// Every attribute of the `subject` field, in the certificate's order.
    pub subject: Vec<NamedAttribute>,
    /// Every name of the `subjectAltName` extension, in its order; empty where there is none.
    pub alternative_names: Vec<Name>,
    /// The `pseudonym` attribute's value, where the subject states one (c)).
    pub pseudonym: Option<String>,
}

/// Where a claimed signing time was stated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimedIn {
    /// RFC 5652 section 11.3's `signingTime` signed attribute.
    SigningTimeAttribute,
    /// The signature dictionary's `/M`, §12.8.1 Table 255.
    Dictionary,
}

/// Which of REQ-4.5-01 d) ii)'s times a [`Timing`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeKind {
    /// 1): the claimed signing time.
    ClaimedSigningTime(ClaimedIn),
    /// 2): a document timestamp over this signature (§12.8.5).
    DocumentTimestamp,
    /// 3): this signature's own signature timestamp (§12.8.3.3.1).
    SignatureTimestamp,
    /// 4): the revocation, or with `suspended` the suspension (`certificateHold`), of the signer's
    /// certificate.
    Revocation {
        /// Whether the reason stated is RFC 5280 section 5.3.1's `certificateHold`.
        suspended: bool,
    },
    /// 4), unanswered: a certificate revocation list by the certificate's issuer, issued at the
    /// timing's instant, whose entries were not searched for the certificate. RFC 5280 section
    /// 6.3.3 (j) searches the complete list, so whether it states a revocation or a suspension of
    /// the certificate is not known.
    RevocationNotSearched {
        /// Why the list's entries were not searched.
        why: Unsearched,
    },
    /// 5): a certificate revocation list's issue time (`thisUpdate`) about the signer's
    /// certificate, with its `nextUpdate`.
    ListIssued {
        /// The list's `nextUpdate`, where it states one.
        next_update: Option<Instant>,
    },
    /// 5), set aside: a delta CRL (RFC 5280 section 5.2.4) about the signer's certificate, issued
    /// at the timing's instant, with its `nextUpdate`. This program sets section 6.3.1 (b)'s
    /// `use-deltas` false (ADR 4249), so the list decided nothing unless an entry in it names the
    /// certificate, which [`Self::Revocation`] then says; the report names it so that a reader
    /// whose document holds a newer delta than the complete list that answered is told it was not
    /// applied.
    DeltaListSetAside {
        /// The list's `nextUpdate`, where it states one.
        next_update: Option<Instant>,
    },
    /// 5): an OCSP response's `producedAt` about the signer's certificate, with its `nextUpdate`.
    ResponseProduced {
        /// The single response's `nextUpdate`, where it states one.
        next_update: Option<Instant>,
    },
    /// 6): the best signature time (ETSI EN 319 102-1 clause 5.5.4).
    BestSignatureTime,
}

/// Why a certificate revocation list's entries were not searched for the signer's certificate:
/// the refusals [`crate::revocation::CertificateList::entry_for`] answers with, which the
/// validation path reports as [`crate::revocation::Undetermined::TooLarge`] and
/// [`crate::revocation::Undetermined::Unreadable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsearched {
    /// More entries than [`crate::revocation::MAX_REVOKED_ENTRIES`], where the search stops.
    TooManyEntries,
    /// Entries that do not read as RFC 5280 section 5.1's `revokedCertificates`.
    EntriesUnreadable,
}

impl Unsearched {
    /// The words a report uses for why.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::TooManyEntries => "it holds more entries than this program searches",
            Self::EntriesUnreadable => "its entries do not read",
        }
    }
}

/// REQ-4.5-01 d) iii): a time's evidential relevance and level of assurance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Assurance {
    /// The signer's own statement, which proves nothing about when the signature existed.
    Claimed,
    /// A time-stamp token's `genTime`.
    Token {
        /// Whether the token's validation established it (ADR 1071's four steps) and, for this
        /// signature's own timestamp, whether §12.8.3.4.8 lets its time be used: a time-stamping
        /// unit's path revoked for `keyCompromise` or `cACompromise`, or for no stated reason, or
        /// revoked for another reason at or before its `genTime`, is not (ADR 3106).
        established: bool,
        /// Item 1): the time-stamping policy identifier, dotted.
        policy: String,
        /// Item 2): the token's `accuracy`, where it states one.
        accuracy: Option<Accuracy>,
        /// Item 3): whether it is an EU qualified time stamp.
        eu_qualified: EuQualified,
        /// d) i): the time-stamping services the host's lists publish for the token's authority at
        /// its `genTime`; empty where lists were supplied and none does, which is the absence the
        /// item asks to be expressed.
        listed: Vec<ListedAuthority>,
    },
    /// A statement by the issuer of revocation information.
    StatedBy(Evidence),
    /// A statement of revocation information under the issuer's name signed by the key of a
    /// certificate of that name which did not sign the signer's: the authority's other key or that of
    /// somebody who took the name, which nothing here decides (ADR 10381).
    StatedUnderTheName(Evidence),
    /// A statement of revocation information under the issuer's name whose signature was not checked:
    /// the issuer's key is not at hand, or this program does not compute the algorithm or stopped
    /// before its arithmetic. Whether the issuer made it is not known (ADRs 10359, 10381).
    StatedUnchecked(Evidence),
    /// The best signature time and what fixed it.
    Best(Proof),
}

/// REQ-4.5-01 d) iii) 3) for one token: ETSI TS 119 615 clause 4.7's answer, or why it was not
/// asked.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EuQualified {
    /// The host supplied no trusted list, so there is no list to ask.
    NoListSupplied,
    /// The token's time was not established, and clause 4.7 determines a token's status only
    /// provided that the token is valid (its clause 4.7.1).
    TokenNotEstablished,
    /// The token names no certificate this reader can read, so clause 4.6 has no `CERT`.
    NoCertificate,
    /// Clause 4.7's outputs, or the territory whose list was not supplied.
    Determined(time_stamp::Answer),
}

/// One of REQ-4.5-01 d) ii)'s times, with its assurance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    /// Which time it is.
    pub kind: TimeKind,
    /// The instant.
    pub at: Instant,
    /// Its relevance and assurance.
    pub assurance: Assurance,
}

/// REQ-4.5-01 f): one attribute of the signer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureAttribute {
    /// The attribute type, dotted.
    pub identifier: String,
    /// Its name in the document that defines it, where this tree knows the identifier.
    pub name: Option<&'static str>,
    /// Whether it is among the signed attributes.
    pub signed: bool,
    /// For a `commitment-type-indication`, the commitment's identifier, dotted, and its name
    /// where it is one of ETSI EN 319 122-1 clause 5.2.3's.
    pub commitment: Option<(String, Option<&'static str>)>,
    /// For a signed `signer-attributes-v2`, the SAML assertions it carries, in its order (ADR
    /// 2922).
    pub assertions: Vec<CarriedAssertion>,
}

/// Which of ETSI EN 319 122-1's members carries an assertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssertionKind {
    /// Clause 5.2.6.2's `claimed-SAML-assertion`, among the claimed attributes.
    Claimed,
    /// Clause 5.2.6.3's `signed-SAML-assertion`, among the signed assertions.
    Signed,
    /// A signed assertion of another identifier, dotted: a form no text defines.
    OtherForm(String),
}

/// One assertion a `signer-attributes-v2` carries, as ETSI EN 319 102-1 clause 5.2.8.4.2.7 makes
/// it available where no rule constrains it: read, its signature checked, and the certificate that
/// verified the signature named. That certificate is not chained to any anchor here, so who it
/// belongs to is what it says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedAssertion {
    /// Its member.
    pub kind: AssertionKind,
    /// The assertion and its signature; `None` for [`AssertionKind::OtherForm`], or where the
    /// member carries no assertion.
    pub saml: Option<Saml>,
    /// The subject of the certificate whose key verified the signature, where it did and the
    /// certificate's names read.
    pub signer: Option<Signer>,
}

/// REQ-4.5-01 h) and REQ-4.2-03 e) and f): the cryptographic suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cryptography {
    /// The signature was computed on, under this suite.
    Suite {
        /// The digest algorithm.
        digest: Digest,
        /// The signature algorithm, with the curve where it has one.
        family: Family,
        /// The key's size in bits.
        key_bits: usize,
    },
    /// REQ-4.2-03 f): a suite this tree does not support — the result is indeterminate, never
    /// invalid, and this names the suite.
    NotSupported {
        /// The algorithm, curve, parameters or digest not supported, as the file named it.
        suite: String,
    },
    /// The check never reached a suite: no certificate, an unreadable value, a range not read.
    NotReached,
}

impl Cryptography {
    /// The suite of §12.8.1's second question's answer.
    #[must_use]
    pub fn of(authenticity: &Authenticity) -> Self {
        match authenticity {
            Authenticity::Verified {
                digest,
                family,
                key_bits,
                ..
            }
            | Authenticity::NotUnderThatKey {
                digest,
                family,
                key_bits,
                ..
            } => Self::Suite {
                digest: *digest,
                family: *family,
                key_bits: *key_bits,
            },
            Authenticity::KeyNotVerifiable { algorithm }
            | Authenticity::AlgorithmNotVerifiable { algorithm }
            | Authenticity::UnknownDigest { algorithm } => Self::NotSupported {
                suite: algorithm.clone(),
            },
            Authenticity::CurveNotVerifiable { curve } => Self::NotSupported {
                suite: curve.clone(),
            },
            Authenticity::PssParametersNotVerifiable { statement } => Self::NotSupported {
                suite: format!("RSASSA-PSS ({statement})"),
            },
            _ => Self::NotReached,
        }
    }
}

/// REQ-4.5-01's report on one signature, beside its [`super::Level`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// a).
    pub scope: Scope,
    /// b) and c); the reason where the certificate's names do not read.
    pub signer: Result<Signer, Unreadable>,
    /// d) ii) and iii), in the clause's order.
    pub times: Vec<Timing>,
    /// f), in the file's order.
    pub attributes: Vec<SignatureAttribute>,
    /// h) and REQ-4.2-03 e) and f).
    pub cryptography: Cryptography,
    /// h)'s potential security issues of [`Self::cryptography`]'s suite, against ETSI TS 119 312
    /// at the best signature time and at [`Asked::now`]; `None` where no suite was reached.
    pub security: Option<ts_119_312::Assessment>,
    /// i): the freshness of the revocation status information used about the signing
    /// certificate, against the best signature time; `None` where no such information decided
    /// its status — no material, or none that answered about it.
    pub freshness: Option<Freshness>,
}

/// REQ-4.5-01 i): the freshness value of the revocation status information used to determine the
/// signing certificate's status, with respect to the best signature time (ADR 4013).
///
/// The information used is ETSI EN 319 102-1 clause 5.2.6.4 step 4)'s latest issued instance, and
/// its issue instant is a CRL's `thisUpdate` or an OCSP `SingleResponse`'s `thisUpdate` — the
/// instant clause 5.2.5.4 step 2) compares with the best signature time less a maximum, which is
/// how TS 119 172-4 REQ-4.2-03 c) ii)'s two rule sets measure it. The value is the signed distance
/// between the two, so a reader can hold it against either set's maximum, or against NOTE 4's
/// suggestion of information published at least a day after the best signature time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Freshness {
    /// When the information used was issued.
    pub issued: Instant,
    /// The best signature time it is measured against.
    pub best_signature_time: Instant,
}

impl Freshness {
    /// Seconds from the best signature time to the issue: positive where the information was
    /// issued after the best signature time, negative where before.
    #[must_use]
    pub const fn seconds_after_best_signature_time(&self) -> i64 {
        self.issued
            .unix_seconds()
            .saturating_sub(self.best_signature_time.unix_seconds())
    }
}

/// What [`Report::of`] reads.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a, 'm> {
    /// The signature.
    pub signature: &'a Signature,
    /// §12.8.1's second question's answer about it.
    pub authenticity: &'a Authenticity,
    /// Its best signature time.
    pub when: BestSignatureTime,
    /// §12.8.5's chain over the document.
    pub chain: &'a Chain,
    /// The signature's position among [`crate::signature::signatures`]'s answers, which is how
    /// the chain names it.
    pub index: usize,
    /// §12.8.4's material.
    pub material: &'a Material<'m>,
    /// The certificates the document's security store holds and what a host fetched beside them,
    /// where the key of the signer's issuer is looked for after the signature's own.
    pub stored: &'a StoredCertificates<'a>,
    /// The anchors a token's authority is established against.
    pub anchors: &'a TrustAnchors<'a>,
    /// The instant the host supplied, at which a token's authority is asked about — the instant
    /// the best signature time starts from.
    pub now: Instant,
    /// The document's signatures in [`crate::signature::signatures`]'s order, the order
    /// [`Chain`]'s links name them in: where a document timestamp's token is read from.
    pub signatures: &'a [Signature],
    /// The trusted lists the host supplied that read; empty where none was given.
    pub lists: &'a [TrustedList],
    /// The key and validity of each certificate on the path that validated, the signer's first
    /// and the anchor excluded ([`super::Valid::keys`]): the authorities' keys TS 119 312 clause
    /// 9.5 asks about. Empty where no path is handed in.
    pub path: &'a [CertifiedKey],
    /// The delegated OCSP responders the material named about `path`'s certificates
    /// ([`super::Valid::responders`]): clause 9.5's responder keys. Empty where no path is
    /// handed in.
    pub responders: &'a [Responder],
    /// The issue instant of the revocation information that decided the signing certificate's
    /// status on that path ([`super::Valid::revocation_issued`]): i)'s subject. `None` where none
    /// did, or no path is handed in.
    pub revocation_issued: Option<Instant>,
    /// Where the signer's certificate is itself the anchor, the certificate the document carries
    /// that its revocation was asked through ([`super::Valid::revocation_issuer`], ADR 4160): the
    /// key that issued the signer, which clause 9.5 asks about as the first authority above it
    /// (ADR 4195). `None` on a path of one or more certificates, whose authorities `path` holds.
    pub revocation_issuer: Option<CertifiedKey>,
}

/// A time-stamp token's own keys, for TS 119 312 clause 9.5: its unit's and, where the token's
/// time was established, the authorities' above it on the path that validated and the responders
/// the material named about that path (ADR 3056).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TokenKeys {
    /// The unit first, then its issuer and the rest of the path, the anchor excluded; the unit
    /// alone where no path validated.
    path: Vec<CertifiedKey>,
    /// The delegated responders about that path's certificates.
    responders: Vec<Responder>,
}

impl Report {
    /// The report on `asked.signature`.
    #[must_use]
    pub fn of(asked: &Asked<'_, '_>) -> Self {
        let certificate = asked.signature.signer_certificate();
        let parsed = certificate.as_deref().map(x509::parse);
        let signer = match &parsed {
            Some(Ok(certificate)) => signer(certificate),
            _ => Err(Unreadable::Malformed),
        };
        let cms = asked.signature.signed_data().ok();
        let mut times = Vec::new();
        // The imprint digest of each time-stamp token taken as a time (TS 119 312 clause 9.2).
        let mut imprints = Vec::new();
        // The keys of each token taken as a time (clause 9.5).
        let mut tokens = Vec::new();
        claimed(asked.signature, cms.as_ref(), &mut times);
        document_timestamps(asked, &mut times, &mut imprints, &mut tokens);
        if let Some(cms) = &cms {
            signature_timestamp(cms, asked, &mut times, &mut imprints, &mut tokens);
        }
        if let Some(Ok(certificate)) = &parsed {
            let carried: Vec<x509::Certificate<'_>> = cms
                .iter()
                .flat_map(|cms| &cms.certificates)
                .filter_map(|held| x509::read(*held).ok())
                .collect();
            let stored = asked.stored.certificates();
            let issuers = issuers_of(certificate, asked.anchors, &carried, stored);
            revocation_times(certificate, &issuers, asked.material, &mut times);
        }
        times.push(Timing {
            kind: TimeKind::BestSignatureTime,
            at: asked.when.at(),
            assurance: Assurance::Best(asked.when.proof()),
        });
        let cryptography = Cryptography::of(asked.authenticity);
        let security = match cryptography {
            Cryptography::Suite {
                digest,
                family,
                key_bits,
            } => Some(ts_119_312::Assessment::of(&ts_119_312::Asked {
                digest,
                family,
                key_bits,
                subgroup_bits: match &parsed {
                    Some(Ok(certificate)) => match certificate.public_key {
                        x509::PublicKey::Dsa(key) => Some(key.subgroup_bits()),
                        _ => None,
                    },
                    _ => None,
                },
                signed: asked.when.at(),
                now: asked.now,
            })),
            _ => None,
        }
        .map(|mut assessment| {
            assessment.imprints(&imprints);
            assessment.signer_key(match &parsed {
                Some(Ok(certificate)) => certificate.validity.map(|validity| validity.not_after),
                _ => None,
            });
            let signing = parsed.as_ref().and_then(|read| read.as_ref().ok());
            let through_issuer = anchor_and_issuer(asked, signing);
            let path = through_issuer
                .as_ref()
                .map_or(asked.path, |pair| pair.as_slice());
            let (others, pairs) = other_keys(path, asked.responders, &tokens);
            assessment.other_keys(&others);
            assessment.certifications(&pairs);
            assessment
        });
        Self {
            scope: Scope::EuQualifiedUsingTrustedLists,
            signer,
            times,
            attributes: cms.as_ref().map_or_default(attributes),
            cryptography,
            security,
            freshness: asked.revocation_issued.map(|issued| Freshness {
                issued,
                best_signature_time: asked.when.at(),
            }),
        }
    }
}

/// The path clause 9.5 is asked over where the signer's certificate is itself the anchor and its
/// revocation was asked through an issuer the document carries: the signer's key, then that
/// issuer's (ADR 4195). `None` wherever `asked.path` is the path to ask over.
///
/// ETSI TS 119 312 clause 9.5 asks every key a validation relies on to resist for as long as what
/// it certifies is relied on, and the issuer's key is relied on: its signature over the anchor is
/// what bound it to the anchor, and the revocation information that decided the signer's status
/// is verified under it (ADR 4160). It stands where a path's first authority stands, and a
/// responder the material named about the signer is certified by it, as by any path's issuer.
fn anchor_and_issuer(
    asked: &Asked<'_, '_>,
    signing: Option<&x509::Certificate<'_>>,
) -> Option<[CertifiedKey; 2]> {
    let issuer = asked.revocation_issuer?;
    let signing = signing?;
    asked
        .path
        .is_empty()
        .then(|| [CertifiedKey::of(signing, None), issuer])
}

/// b) and c) of one certificate.
///
/// # Errors
///
/// [`Unreadable`] where the subject or the `subjectAltName` does not read, or past
/// [`MAX_ALTERNATIVE_NAMES`].
pub fn signer(certificate: &x509::Certificate<'_>) -> Result<Signer, Unreadable> {
    let subject = names::attributes_of(certificate.subject)?;
    let pseudonym = subject
        .iter()
        .find(|attribute| attribute.kind == PSEUDONYM)
        .map(|attribute| attribute.text.clone().unwrap_or_default());
    let mut alternative_names = Vec::new();
    if let Some(encoded) = certificate.extensions.subject_alt_name {
        let mut reader = crate::der::Reader::new(encoded).map_err(Unreadable::Der)?;
        let list = reader
            .next_value()
            .ok()
            .flatten()
            .ok_or(Unreadable::Malformed)?;
        let mut entries = list.children().map_err(Unreadable::Der)?;
        while let Some(entry) = entries.next_value().map_err(Unreadable::Der)? {
            if alternative_names.len() == MAX_ALTERNATIVE_NAMES {
                return Err(Unreadable::PastBound);
            }
            alternative_names.push(names::general_name(&entry)?);
        }
    }
    Ok(Signer {
        subject,
        alternative_names,
        pseudonym,
    })
}

/// d) ii) 1): the `signingTime` attribute's instant and `/M`'s, each a claim.
fn claimed(signature: &Signature, cms: Option<&SignedData<'_>>, times: &mut Vec<Timing>) {
    let attribute = cms
        .and_then(|cms| cms.attribute(cms::ID_SIGNING_TIME))
        .filter(|attribute| attribute.signed)
        .and_then(|attribute| attribute.first.as_ref())
        .and_then(x509::read_time);
    if let Some(at) = attribute {
        times.push(Timing {
            kind: TimeKind::ClaimedSigningTime(ClaimedIn::SigningTimeAttribute),
            at,
            assurance: Assurance::Claimed,
        });
    }
    if let Some(date) = signature.signed_at_date() {
        times.push(Timing {
            kind: TimeKind::ClaimedSigningTime(ClaimedIn::Dictionary),
            // `Date::instant` counts minutes since the epoch; an `Instant` counts seconds.
            at: Instant::from_unix_seconds(date.instant().saturating_mul(60)),
            assurance: Assurance::Claimed,
        });
    }
}

/// d) ii) 2): every document timestamp that [vouches for](crate::timestamp::Link::vouches_for)
/// this signature — its range names every byte up to the signature's end and its imprint is the
/// digest of those bytes.
///
/// A token whose imprint is not its range's digest states an instant about other bytes, so it is
/// no time stamp over this signature, and EN 319 102-1 clause 5.5.4 step 3) a) drops it from the
/// tokens a best signature time is taken from; the report lists the same tokens that
/// the timestamp module's `establish` threads an instant through (ADR 9094).
fn document_timestamps(
    asked: &Asked<'_, '_>,
    times: &mut Vec<Timing>,
    imprints: &mut Vec<Digest>,
    tokens: &mut Vec<TokenKeys>,
) {
    for link in asked
        .chain
        .links
        .iter()
        .filter(|link| link.vouches_for(asked.index))
    {
        if let Ok(claim) = &link.claim {
            let cms = asked
                .signatures
                .get(link.signature)
                .and_then(|signature| signature.signed_data().ok());
            imprints.push(claim.imprint_digest);
            tokens.extend(token_keys(cms.as_ref(), &link.time));
            times.push(Timing {
                kind: TimeKind::DocumentTimestamp,
                at: claim.gen_time,
                assurance: token(claim, &link.time, cms.as_ref(), asked.lists),
            });
        }
    }
}

/// d) ii) 3): the signature timestamp attribute, where it reads and is about this signature.
fn signature_timestamp(
    cms: &SignedData<'_>,
    asked: &Asked<'_, '_>,
    times: &mut Vec<Timing>,
    imprints: &mut Vec<Digest>,
    tokens: &mut Vec<TokenKeys>,
) {
    let Some(Ok(attribute)) = timestamp::signature_timestamp(cms) else {
        return;
    };
    if !attribute.covers_the_signature {
        return;
    }
    // The attribute read above, so the token is there to establish.
    let Some(time) = timestamp::signature_timestamp_established(
        cms,
        asked.anchors,
        asked.lists,
        asked.material,
        AskedAt::TheCallersInstant(asked.now),
    ) else {
        return;
    };
    let token_cms = timestamp::signature_timestamp_token(cms).and_then(Result::ok);
    imprints.push(attribute.claim.imprint_digest);
    tokens.extend(token_keys(
        token_cms.as_ref().map(|(token, _)| token),
        &time,
    ));
    let assurance = token(
        &attribute.claim,
        &time,
        token_cms.as_ref().map(|(token, _)| token),
        asked.lists,
    );
    times.push(Timing {
        kind: TimeKind::SignatureTimestamp,
        at: attribute.claim.gen_time,
        assurance,
    });
}

/// The key of the time-stamping unit that signed a token, with the padding its signature used.
fn unit(token: &SignedData<'_>) -> Option<CertifiedKey> {
    let certificate = crate::signature::signer_certificate(token)?;
    let certificate = x509::read(certificate).ok()?;
    Some(CertifiedKey::of(
        &certificate,
        Some(token.signature_algorithm),
    ))
}

/// A token's keys for clause 9.5: the path its time was established through, with the unit's key
/// as [`unit()`] reads it — the path's own first key has no signature of its own seen, and the
/// token's signature is the one that decides Table 2's row — or the unit alone where the token's
/// time was not established, because then no path validated to name its issuer.
fn token_keys(token: Option<&SignedData<'_>>, time: &Time) -> Option<TokenKeys> {
    let unit = token.and_then(unit);
    match time {
        Time::Established {
            keys, responders, ..
        } if !keys.is_empty() => {
            let mut path = keys.clone();
            if let (Some(unit), Some(first)) = (unit, path.first_mut()) {
                *first = unit;
            }
            Some(TokenKeys {
                path,
                responders: responders.clone(),
            })
        }
        _ => unit.map(|unit| TokenKeys {
            path: vec![unit],
            responders: Vec::new(),
        }),
    }
}

/// Whose key sits where on one path, for [`other_keys`].
struct Roles {
    /// The key at position 0: the signer's, or a time-stamping unit's.
    first: KeyRole,
    /// Whether clause 9.5 asks the key at position 0 itself — a unit's, yes; the signer's is
    /// clause 9.3's, asked by [`ts_119_312::Assessment::signer_key`].
    first_is_other: bool,
    /// An authority's role, by its position.
    authority: fn(usize) -> KeyRole,
    /// A delegated responder's role, by the position of the certificate it answered about.
    responder: fn(usize) -> KeyRole,
}

/// Clause 9.5's keys and the pairs of a certifying key and the key it certifies.
///
/// Over the signer's path and over each token's own (ADR 3056), alike. A certification authority
/// at position `i` of a path certifies the key at `i - 1`, and every certificate below it relies
/// on its validity, so its period ends at the latest `notAfter` among its own and theirs. A
/// delegated responder about the certificate at `about` is certified by that certificate's issuer,
/// the path's key at `about + 1` (RFC 6960 section 4.2.2.2's same issuing key), and is in no pair
/// where that issuer is the anchor, which clause 9.4 asks and this report does not (ADR 3058). A
/// responder's and a time-stamping unit's period is their own certificate's: no certificate here
/// relies on theirs.
fn other_keys(
    path: &[CertifiedKey],
    responders: &[Responder],
    tokens: &[TokenKeys],
) -> (Vec<ts_119_312::OtherKey>, Vec<ts_119_312::Certification>) {
    let mut others = Vec::new();
    let mut pairs = Vec::new();
    let signer = Roles {
        first: KeyRole::Signer,
        first_is_other: false,
        authority: |position| KeyRole::CertificationAuthority { position },
        responder: |about| KeyRole::OcspResponder { about },
    };
    one_path(path, responders, &signer, &mut others, &mut pairs);
    let unit = Roles {
        first: KeyRole::TimeStampingUnit,
        first_is_other: true,
        authority: |position| KeyRole::TimeStampingAuthority { position },
        responder: |about| KeyRole::TimeStampingResponder { about },
    };
    for token in tokens {
        one_path(
            &token.path,
            &token.responders,
            &unit,
            &mut others,
            &mut pairs,
        );
    }
    (others, pairs)
}

/// [`other_keys`] over one path, its roles named by `roles`.
fn one_path(
    path: &[CertifiedKey],
    responders: &[Responder],
    roles: &Roles,
    others: &mut Vec<ts_119_312::OtherKey>,
    pairs: &mut Vec<ts_119_312::Certification>,
) {
    use ts_119_312::{Certification, OtherKey};
    let role = |position: usize| {
        if position == 0 {
            roles.first
        } else {
            (roles.authority)(position)
        }
    };
    let own = |key: &CertifiedKey, role| OtherKey {
        role,
        key: key.key,
        until: key.validity.map(|validity| validity.not_after),
    };
    if roles.first_is_other
        && let Some(first) = path.first()
    {
        others.push(own(first, roles.first));
    }
    for (position, authority) in path.iter().enumerate().skip(1) {
        let until = authority.validity.map(|own| {
            path.get(..position)
                .unwrap_or_default()
                .iter()
                .filter_map(|below| below.validity)
                .map(|below| below.not_after)
                .fold(own.not_after, Instant::max)
        });
        others.push(OtherKey {
            role: role(position),
            key: authority.key,
            until,
        });
        // `skip(1)` makes every position at least 1, so the one below always exists.
        if let Some(below) = position.checked_sub(1)
            && let Some(key) = path.get(below)
        {
            pairs.push(Certification {
                certifier: (role(position), authority.key),
                certified: (role(below), key.key),
            });
        }
    }
    for responder in responders {
        let responder_role = (roles.responder)(responder.about);
        others.push(own(&responder.key, responder_role));
        let issuer = responder.about.saturating_add(1);
        if let Some(certifier) = path.get(issuer) {
            pairs.push(Certification {
                certifier: (role(issuer), certifier.key),
                certified: (responder_role, responder.key.key),
            });
        }
    }
}

/// d) iii) for a token: items 1) and 2) from the token, 3) by ETSI TS 119 615 clause 4.7 at the
/// instant its authority was asked about and at its `genTime`, and d) i) by clause 4.3 at its
/// `genTime`.
fn token(
    claim: &timestamp::Claim,
    time: &Time,
    cms: Option<&SignedData<'_>>,
    lists: &[TrustedList],
) -> Assurance {
    let listed = cms.map_or_else(Vec::new, |cms| {
        time_stamp::listed_authorities(lists, cms, claim.gen_time)
            .into_iter()
            .map(|(listed, _)| listed)
            .collect()
    });
    let eu_qualified = if lists.is_empty() {
        EuQualified::NoListSupplied
    } else if let Time::Established { asked_at, .. } = time {
        cms.and_then(|cms| {
            time_stamp::qualified_time_stamp_of(lists, cms, claim.gen_time, asked_at.instant())
        })
        .map_or(EuQualified::NoCertificate, EuQualified::Determined)
    } else {
        EuQualified::TokenNotEstablished
    };
    Assurance::Token {
        established: time.usable().is_some(),
        policy: claim.policy.clone(),
        accuracy: claim.accuracy,
        eu_qualified,
        listed,
    }
}

/// d) ii) 4) and 5): what the document's material states about the signer's certificate.
fn revocation_times<'i>(
    certificate: &x509::Certificate<'i>,
    issuers: &Issuers<'i>,
    material: &Material<'_>,
    times: &mut Vec<Timing>,
) {
    listed_times(certificate, issuers, material, times);
    answered_times(certificate, issuers, material, times);
}

/// [`revocation_times`], by the lists.
///
/// **A list states something about the certificate where RFC 5280 section 6.3.3 (b) takes it for
/// the certificate** — the test the validation path makes, [`revocation::interim_reasons`] — and
/// not where its issuer merely equals the certificate's: an indirect list (section 5.2.5's
/// `indirectCRL`) whose distribution point the certificate names speaks for it from another
/// issuer, and a list from the certificate's own issuer whose issuing distribution point leaves
/// the certificate out speaks for others. Its entries are searched under section 5.3.3's
/// attribution with every name of the certificate's issuer, the distinguished name and
/// section 4.2.1.7's `issuerAltName` (ADR 4248), as the validation path searches them.
/// A list under that issuer's name is asked for its signature first. Where `issuers` holds the
/// issuer's key and nobody under the name signed the list, it states no time (ADR 10345); one signed
/// by another key under the name is reported as that ([`Assurance::StatedUnderTheName`]), and one
/// whose signature could not be checked, the issuer's key not being at hand among the reasons, as
/// that ([`Assurance::StatedUnchecked`], ADRs 10359 and 10381). An indirect list's signer is
/// another authority, whose key this report does not look for, so its list is unchecked too.
fn listed_times<'i>(
    certificate: &x509::Certificate<'i>,
    issuers: &Issuers<'i>,
    material: &Material<'_>,
    times: &mut Vec<Timing>,
) {
    let serial = certificate.serial_number;
    let scope = revocation::Scope::of(certificate);
    let alternative = scope.alternative_names();
    for list in &material.lists {
        let about = match list.scope() {
            Ok(stated) => {
                revocation::interim_reasons(certificate.issuer, &scope, list, stated.as_ref())
                    .is_some()
            }
            // A scope that will not read cannot be compared; a list from the certificate's own
            // issuer is still reported, as one whose entries were not searched (below).
            Err(_) => list.issuer == certificate.issuer,
        };
        if !about {
            continue;
        }
        let assurance = if list.issuer == certificate.issuer {
            match issuers.of_a_list(list) {
                Some(assurance) => assurance,
                None => continue,
            }
        } else {
            Assurance::StatedUnchecked(Evidence::CertificateRevocationList)
        };
        times.push(Timing {
            kind: if list.is_delta() {
                TimeKind::DeltaListSetAside {
                    next_update: list.next_update,
                }
            } else {
                TimeKind::ListIssued {
                    next_update: list.next_update,
                }
            },
            at: list.this_update,
            assurance: assurance.clone(),
        });
        match list.entry_named(certificate.issuer, &alternative, serial) {
            Ok(Some(entry)) => times.push(Timing {
                kind: TimeKind::Revocation {
                    suspended: entry.reason == Some(RevocationReason::CertificateHold),
                },
                at: entry.revoked_at,
                assurance: assurance.clone(),
            }),
            Ok(None) => {}
            // A search that stopped early has not said "not listed" (`entry_for`'s refusal), so
            // the list's answer to 4) is reported as not known, as the validation path reports it
            // `Undetermined`.
            Err(refusal) => times.push(Timing {
                kind: TimeKind::RevocationNotSearched {
                    why: match refusal {
                        MaterialRefusal::Unreadable(DerError::TooLarge) => {
                            Unsearched::TooManyEntries
                        }
                        _ => Unsearched::EntriesUnreadable,
                    },
                },
                at: list.this_update,
                assurance,
            }),
        }
    }
}

/// [`revocation_times`], by the responses.
///
/// **A response states something about it where its `CertID` names it**, and RFC 6960 section
/// 4.1.1 makes that the hashes of the issuer's name and of its key beside the serial number: two
/// authorities may each have issued that number. The issuer's name is the certificate's own word
/// and is always compared. Its key is known where `issuers` holds the issuer, and then the
/// response is one the validation path would take — the key's hash and an authorised responder's
/// signature too (ADR 9706) — or one whose signature could not be checked, reported as that, as is
/// every one where the issuer's key is not at hand (ADR 10381).
fn answered_times<'i>(
    certificate: &x509::Certificate<'i>,
    issuers: &Issuers<'i>,
    material: &Material<'_>,
    times: &mut Vec<Timing>,
) {
    let serial = certificate.serial_number;
    let issuer_name = sequence(certificate.issuer);
    for response in &material.responses {
        let answered = revocation::answered_about(&issuers.signed, response, material);
        let evidence = Evidence::OcspResponse;
        for single in response
            .responses
            .iter()
            .filter(|single| same_serial(single.serial_number, serial))
        {
            let mut signed = answered
                .iter()
                .filter(|(subject, _)| revocation::names(single, subject))
                .map(|&(_, signed)| signed)
                .peekable();
            let was_not_asked = signed.peek().is_none();
            let assurance = if signed.any(|signed| signed == Vouched::ByTheIssuer) {
                Assurance::StatedBy(evidence)
            } else if !was_not_asked
                || (issuers.signed.is_empty() || issuers.cut)
                    && revocation::names_issuer(single, &issuer_name)
            {
                Assurance::StatedUnchecked(evidence)
            } else {
                continue;
            };
            times.push(Timing {
                kind: TimeKind::ResponseProduced {
                    next_update: single.next_update,
                },
                at: response.produced_at,
                assurance: assurance.clone(),
            });
            if let CertStatus::Revoked { at, reason } = single.status {
                times.push(Timing {
                    kind: TimeKind::Revocation {
                        suspended: reason == Some(RevocationReason::CertificateHold),
                    },
                    at,
                    assurance,
                });
            }
        }
    }
}

/// How many keys under the issuer's name a list or a response is asked of, those that signed the
/// certificate and the others counted apart. An authority has one or two; the certificates of a
/// signature stand under no digest, and each key more is one more signature checked for every list.
const MAX_ISSUER_KEYS: usize = 8;

/// The keys at hand under the name a certificate states as its issuer, each once however many
/// certificates carry it.
struct Issuers<'i> {
    /// The certificate as the subject of a status question, once for each key that signed it.
    signed: Vec<revocation::Subject<'i>>,
    /// The same for each key that is under the name and did not: another key of the same authority,
    /// or anybody's.
    namesakes: Vec<revocation::Subject<'i>>,
    /// Whether a key was left out, so that a list none of these signed may still be the issuer's.
    cut: bool,
}

impl Issuers<'_> {
    /// Who stands behind `list`, which is under the issuer's name; `None` where the issuer's keys
    /// are at hand and nobody under its name signed it.
    fn of_a_list(&self, list: &revocation::CertificateList<'_>) -> Option<Assurance> {
        let evidence = Evidence::CertificateRevocationList;
        let by_the_issuer = revocation::listed_by_an_issuer(&self.signed, list);
        if by_the_issuer == Vouched::ByTheIssuer {
            return Some(Assurance::StatedBy(evidence));
        }
        let by_another = revocation::listed_by_an_issuer(&self.namesakes, list);
        if by_another == Vouched::ByTheIssuer {
            return Some(Assurance::StatedUnderTheName(evidence));
        }
        let was_asked = !self.signed.is_empty()
            && !self.cut
            && by_the_issuer == Vouched::ByNobodyKnown
            && by_another == Vouched::ByNobodyKnown;
        (!was_asked).then_some(Assurance::StatedUnchecked(evidence))
    }
}

/// The keys at hand under the name `certificate` states as its issuer: the anchors', and those of
/// the certificates the signature `carried` and the document `stored`.
///
/// Those certificates stand under no digest, and a name is anybody's to write. RFC 5280 section
/// 6.1.3 (a)(1) has the issuer be the one whose key verifies the certificate, so one that does not
/// is not held against a list or a response as its issuer (ADR 10360), and what it did sign is
/// reported as signed under the name alone (ADR 10381). A key is asked once however many
/// certificates repeat it, and a certificate whose name is not DER is none RFC 5280 section 4.1
/// describes.
fn issuers_of<'i>(
    certificate: &x509::Certificate<'i>,
    anchors: &TrustAnchors<'i>,
    carried: &[x509::Certificate<'i>],
    stored: &[x509::Certificate<'i>],
) -> Issuers<'i> {
    let subject = |name, key_bits, key, key_usage| revocation::Subject {
        issuer: certificate.issuer,
        serial_number: certificate.serial_number,
        issuer_name: name,
        issuer_key_bits: key_bits,
        issuer_key: key,
        issuer_key_usage: key_usage,
        position: 0,
        scope: revocation::Scope::of(certificate),
    };
    let encoded = sequence(certificate.issuer);
    let anchored = anchors
        .anchors()
        .iter()
        .filter(|anchor| anchor.name == certificate.issuer)
        .map(|anchor| {
            subject(
                anchor.name_encoding,
                anchor.key_bits,
                anchor.key,
                anchor.key_usage,
            )
        });
    let held = carried
        .iter()
        .chain(stored)
        .filter(|held| held.subject_encoding == encoded)
        .map(|held| {
            subject(
                held.subject_encoding,
                held.public_key_bits,
                held.public_key,
                held.extensions.key_usage,
            )
        });
    let mut found = Issuers {
        signed: Vec::new(),
        namesakes: Vec::new(),
        cut: false,
    };
    let mut asked = std::collections::HashSet::new();
    for subject in anchored.chain(held) {
        // One key under two certificates, of which one forbids it to sign lists, is asked as each.
        let signs_lists = subject.issuer_key_usage.is_none_or(KeyUsage::crl_sign);
        if !asked.insert((subject.issuer_key_bits, signs_lists)) {
            continue;
        }
        if found.signed.len() >= MAX_ISSUER_KEYS {
            found.cut = true;
            break;
        }
        let signed_it = crate::certificate_signature::verify(
            certificate.tbs,
            certificate.signature_algorithm,
            certificate.signature_parameters,
            certificate.signature,
            subject.issuer_key,
        )
        .is_ok_and(|signed| signed);
        if signed_it {
            found.signed.push(subject);
        } else if found.namesakes.len() < MAX_ISSUER_KEYS {
            found.namesakes.push(subject);
        } else {
            found.cut = true;
        }
    }
    found
}

/// `contents` under a DER `SEQUENCE` header (ITU-T X.690 clauses 8.1.3 and 10.1): a `Name` as the
/// certificate that states it encodes it.
fn sequence(contents: &[u8]) -> Vec<u8> {
    let length = contents.len();
    let mut out = vec![0x30];
    if length < 0x80 {
        out.push(length.to_le_bytes()[0]);
    } else {
        let octets = length.to_be_bytes();
        let zeros = octets.iter().take_while(|octet| **octet == 0).count();
        let significant = &octets[zeros..];
        out.push(0x80 | significant.len().to_le_bytes()[0]);
        out.extend_from_slice(significant);
    }
    out.extend_from_slice(contents);
    out
}

/// Two serial numbers as the same integer, leading zero octets aside — the comparison
/// [`x509::Certificate::is_named_by`] makes.
fn same_serial(left: &[u8], right: &[u8]) -> bool {
    let trimmed = |octets: &[u8]| {
        let start = octets
            .iter()
            .position(|&octet| octet != 0)
            .unwrap_or(octets.len());
        octets[start..].to_vec()
    };
    trimmed(left) == trimmed(right)
}

/// f): every attribute of the first signer, both sets, in the file's order.
#[must_use]
pub fn attributes(cms: &SignedData<'_>) -> Vec<SignatureAttribute> {
    cms.attributes
        .iter()
        .map(|attribute| SignatureAttribute {
            identifier: x509::dotted(attribute.kind).unwrap_or_default(),
            name: attribute_name(attribute.kind),
            signed: attribute.signed,
            commitment: (attribute.kind == cms::ID_AA_ETS_COMMITMENT_TYPE)
                .then(|| commitment(attribute.first.as_ref()?))
                .flatten(),
            assertions: match (&attribute.first, attribute.signed) {
                (Some(value), true) if attribute.kind == cms::ID_AA_ETS_SIGNER_ATTR_V2 => {
                    assertions(value)
                }
                _ => Vec::new(),
            },
        })
        .collect()
}

/// The SAML assertions a `signer-attributes-v2` value carries: each `claimed-SAML-assertion` among
/// its claimed attributes (ETSI EN 319 122-1 clause 5.2.6.2) and each signed assertion (clause
/// 5.2.6.3's form, or another named). A value that does not read carries none here; the departure
/// it is is §12.8.3.4.3 (j)'s report.
fn assertions(value: &crate::der::Value<'_>) -> Vec<CarriedAssertion> {
    let Ok(carried) = signer_attributes::carried_by_v2(value) else {
        return Vec::new();
    };
    let shown = |kind, saml: Saml| {
        let signer = match &saml.signature {
            SignatureCheck::Verified(der) => x509::parse(der)
                .ok()
                .and_then(|certificate| signer(&certificate).ok()),
            _ => None,
        };
        CarriedAssertion {
            kind,
            saml: Some(saml),
            signer,
        }
    };
    let mut out = Vec::new();
    for (kind, values) in carried.claimed.iter().zip(&carried.claimed_values) {
        if *kind != saml::ID_AA_ETS_CLAIMED_SAML {
            continue;
        }
        // Clause 5.2.6.2: exactly one value, a `ClaimedSAMLAssertion ::= OCTET STRING`.
        let octets = values
            .children()
            .ok()
            .and_then(|mut members| {
                let first = members.next_value().ok().flatten()?;
                members.next_value().ok()?.is_none().then_some(first)
            })
            .filter(|value| value.identifier == crate::der::OCTET_STRING)
            .map(|value| value.contents);
        let saml = octets.map_or_else(
            || Saml {
                assertion: Err(saml::Unreadable::Malformed(
                    "ClaimedSAMLAssertion OCTET STRING",
                )),
                signature: SignatureCheck::Unsigned,
            },
            Saml::of,
        );
        out.push(shown(AssertionKind::Claimed, saml));
    }
    for assertion in &carried.assertions {
        if assertion.identifier != saml::ID_ETS_SIGNED_SAML {
            out.push(CarriedAssertion {
                kind: AssertionKind::OtherForm(
                    x509::dotted(assertion.identifier).unwrap_or_default(),
                ),
                saml: None,
                signer: None,
            });
            continue;
        }
        match (assertion.saml_octets(), assertion.assertion) {
            (Some(octets), _) => out.push(shown(AssertionKind::Signed, Saml::of(octets))),
            (None, None) => out.push(CarriedAssertion {
                kind: AssertionKind::Signed,
                saml: None,
                signer: None,
            }),
            (None, Some(_)) => out.push(shown(
                AssertionKind::Signed,
                Saml {
                    assertion: Err(saml::Unreadable::Malformed(
                        "SignedSAMLAssertion OCTET STRING",
                    )),
                    signature: SignatureCheck::Unsigned,
                },
            )),
        }
    }
    out
}

/// `CommitmentTypeIndication ::= SEQUENCE { commitmentTypeId OBJECT IDENTIFIER, ... }` (ETSI EN
/// 319 122-1 clause 5.2.3): the identifier and, for the six that clause defines, its name.
fn commitment(value: &crate::der::Value<'_>) -> Option<(String, Option<&'static str>)> {
    let identifier = value.children().ok()?.next_value().ok()??;
    let oid = identifier.object_identifier()?;
    let dotted = x509::dotted(oid)?;
    let name = match dotted.as_str() {
        "1.2.840.113549.1.9.16.6.1" => Some("proof of origin"),
        "1.2.840.113549.1.9.16.6.2" => Some("proof of receipt"),
        "1.2.840.113549.1.9.16.6.3" => Some("proof of delivery"),
        "1.2.840.113549.1.9.16.6.4" => Some("proof of sender"),
        "1.2.840.113549.1.9.16.6.5" => Some("proof of approval"),
        "1.2.840.113549.1.9.16.6.6" => Some("proof of creation"),
        _ => None,
    };
    Some((dotted, name))
}

/// The name of an attribute type this tree reads, under the document that defines it.
#[must_use]
pub fn attribute_name(kind: &[u8]) -> Option<&'static str> {
    Some(match kind {
        cms::ID_CONTENT_TYPE => "content-type (RFC 5652)",
        cms::ID_MESSAGE_DIGEST => "message-digest (RFC 5652)",
        cms::ID_SIGNING_TIME => "signing-time (RFC 5652)",
        cms::ID_COUNTERSIGNATURE => "countersignature (RFC 5652)",
        cms::ID_AA_SIGNING_CERTIFICATE => "signing-certificate (RFC 5035)",
        cms::ID_AA_SIGNING_CERTIFICATE_V2 => "signing-certificate-v2 (RFC 5035)",
        cms::ID_AA_CONTENT_HINT => "content-hints (RFC 2634)",
        cms::ID_AA_CONTENT_IDENTIFIER => "content-identifier (RFC 2634)",
        cms::ID_AA_CONTENT_REFERENCE => "content-reference (RFC 2634)",
        cms::ID_AA_ETS_SIGNER_LOCATION => "signer-location (ETSI EN 319 122-1)",
        cms::ID_AA_ETS_CONTENT_TIMESTAMP => "content-time-stamp (ETSI EN 319 122-1)",
        cms::ID_AA_ETS_SIGNER_ATTR_V2 => "signer-attributes-v2 (ETSI EN 319 122-1)",
        cms::ID_AA_ETS_SIGNER_ATTR => "signer-attributes (RFC 5126)",
        cms::ID_AA_ETS_SIG_POLICY_ID => "signature-policy-identifier (ETSI EN 319 122-1)",
        cms::ID_AA_ETS_SIG_POLICY_STORE => "signature-policy-store (ETSI EN 319 122-1)",
        cms::ID_AA_ETS_COMMITMENT_TYPE => "commitment-type-indication (ETSI EN 319 122-1)",
        cms::ID_AA_ETS_MIME_TYPE => "mime-type (ETSI EN 319 122-1)",
        cms::ID_AA_TIME_STAMP_TOKEN => "signature-time-stamp (RFC 3161)",
        SMIME_CAPABILITIES => "smime-capabilities (RFC 8551)",
        _ => return None,
    })
}

pub mod ts_119_312;

#[cfg(test)]
mod tests;
