//! RFC 5280 section 6.1's certification path validation, with the anchors supplied from outside.
//!
//! ISO 32000-2 §12.8.1 divides a signature into three questions and this module is the third's
//! machinery: "\[t]he signer's certificate shall be determined and verified by the signature
//! handler to match with any of the validation parameters and other conditions". [`crate::cms`]
//! and [`crate::x509`] determine the certificate and [`crate::signature`] verifies the signature
//! value under its key — questions 1 and 2. What is left is whether that certificate is anybody's,
//! and §12.8.3.4.5 (b) says by whose rules: "validate the certification path according to the
//! validation model with the rules given in Internet RFC 5280".
//!
//! # The trust anchors are an input, and that is the whole design decision
//!
//! RFC 5280 section 6.1.1 lists nine inputs to path validation and makes the anchors one of them,
//! input (d). The RFC is explicit about whose choice they are: "The selection of a trust anchor is
//! a matter of policy: it could be the top CA in a hierarchical PKI, the CA that issued the
//! verifier's own certificate(s), or any other CA in a network PKI."
//!
//! That sentence and `CLAUDE.md` principle 3 say the same thing from two directions, so this
//! module holds no certificate list, reads no file, opens no socket and asks no clock. A host
//! supplies [`TrustAnchors`] and the instant to validate at; an empty set is the default and
//! yields [`Trust::NoAnchorSupplied`], which is a statement about this program rather than about
//! the signature. ADR 1039 prices the two alternatives — a compiled-in root list and the
//! platform's store — and says why neither is the default.
//!
//! # What this validates, and what it refuses rather than assumes
//!
//! Section 6.1 permits an implementation to leave parts out: "support for some of the certificate
//! extensions processed in this algorithm are OPTIONAL for compliant implementations. Clients that
//! do not support these extensions MAY omit the corresponding steps in the path validation
//! algorithm." It also states the sentence that makes an omission safe rather than silent: "Note
//! that clients MUST reject the certificate if it contains an unsupported critical extension."
//!
//! Done, per certificate, in section 6.1.3's and 6.1.4's own lettering:
//!
//! - **(a)(1)** the signature on the certificate, verified under the working public key with
//!   [`crate::pkcs1`], [`crate::pss`], [`crate::dsa`], [`crate::ecdsa`] or [`crate::eddsa`];
//! - **(a)(2)** the validity period against the instant the caller supplied;
//! - **(a)(4)** the issuer name against the working issuer name;
//! - **(k)** `basicConstraints` with `cA` asserted on every certificate that signs another, and
//!   version 1 and version 2 intermediates rejected, which the step permits in as many words;
//! - **(l)** and **(m)** `max_path_length`, decremented and lowered by `pathLenConstraint`;
//! - **(n)** `keyUsage`, where present, asserting `keyCertSign`;
//! - **(o)** every critical extension this reader does not recognise, as a refusal;
//! - **the policy tree** — section 6.1.2 (a), 6.1.3 (d) to (f), 6.1.4 (a), (b) and (h) to (j) and
//!   6.1.5 (a), (b) and (g) — in [`policies`] and `constrained`, under the inputs
//!   [`PathInputs`] carries: `user-initial-policy-set`, `initial-explicit-policy`,
//!   `initial-policy-mapping-inhibit` and `initial-any-policy-inhibit`;
//! - **the name constraints** — section 6.1.2 (b) and (c), 6.1.3 (b) and (c) and 6.1.4 (g) — in
//!   [`names`], for directory names, `rfc822Name`, `dNSName`, URIs and IP addresses, with
//!   `initial-permitted-subtrees` and `initial-excluded-subtrees` from [`PathInputs`] too.
//!
//! [`validate`] and its siblings pass section 6.1.1's defaults — `any-policy` and every flag
//! clear, no initial subtrees — under which a path no certificate on it constrains validates as it
//! always did; a signature policy's trust point supplies its own inputs (ADR 2724).
//!
//! **(a)(3), revocation, is done from the material the document carries** — §12.8.4's document
//! security store, whose whole purpose is that a verifier needs no network to reach it.
//! [`crate::revocation`] is the reader and the algorithm; [`Trust::Anchored`] carries what it
//! answered, and [`Revocation::Unknown`] rather than [`Revocation::Good`] is what a certificate no
//! material covers gets. ADR 1067.
//!
//! **Not done, and named rather than assumed:**
//!
//! - **Name *chaining* is byte comparison**, not section 7.1's. Two encodings of one name that
//!   section 7.1 would call equal compare unequal here, so a path that should chain may fail to —
//!   never the other way round. The cost is a false [`Trust::NoPathToAnyAnchor`] on a producer
//!   that re-encoded a name between certificates; the alternative is a comparison that could join
//!   two names one authority did not, which is the failure that matters.
//!
//! # The bounds, because a certificate chain is a stranger's
//!
//! Every certificate here came out of a PDF somebody else wrote, so nothing is walked without a
//! limit: [`MAX_PATH_LENGTH`] bounds how many certificates a path may hold, [`MAX_CANDIDATES`]
//! how many of the file's certificates are considered as issuers at all, [`MAX_STEPS`] the whole
//! search, and no certificate appears twice in one path — which is also RFC 5280 section 6.1's own
//! rule: "A certificate MUST NOT appear more than once in a prospective certification path."

pub mod names;
pub mod policies;

mod constrained;

pub use constrained::Policies;

use crate::revocation::{self, CrlSigner, Material, Scope, Subject};
use crate::x509::{self, Certificate, Instant, KeyUsage, PublicKey};

pub use crate::certificate_signature::{Stopped, Unverified};

pub use crate::revocation::{Evidence, Revocation, RevocationReason, Undetermined};

/// How many certificates a prospective certification path may hold, the target included.
///
/// RFC 5280 states no ceiling — section 6.1.2 (k) initialises `max_path_length` to the length of
/// whatever path it was handed — so this is a bound on work over untrusted input rather than a
/// reading of the standard. Eight is far past anything a real hierarchy uses: the deepest chains
/// in public practice are a root, two intermediates and an end entity.
pub const MAX_PATH_LENGTH: usize = 8;

/// How many of the file's certificates are considered as candidate issuers.
///
/// A CMS `SignedData` may carry any number of certificates and the search below looks at each of
/// them at every level, so this is what keeps the product finite alongside [`MAX_STEPS`]. The
/// bound is applied to the certificates whose subject some chain of issuer names from the target,
/// or from an indirect CRL's issuer, asks for, never to the file's order of the rest, and a search
/// it cut that found no path says so as [`Trust::Cut`] (review 2499's G10, ADR 6054).
pub const MAX_CANDIDATES: usize = 64;

/// How many certificates the search will validate before giving up, and how many it will place
/// on prospective paths.
///
/// Two counts under one bound. The certificates the walks validate are what a report means by
/// "examined". The placements are counted apart, because a search no anchor's name ever closes
/// runs no walk at all, and [`MAX_PATH_LENGTH`] and [`MAX_CANDIDATES`] alone admit sixty-four to
/// the seventh of them, which is no bound (review 2499's G01, ADR 6005).
pub const MAX_STEPS: usize = 256;

/// RFC 5280 section 6.1.1 input (d): a CA this reader has been told to believe.
///
/// RFC 5280 section 6.1.1 (d): "The trust anchor information includes: (1) the trusted issuer
/// name, (2) the trusted public key algorithm, (3) the trusted public key, and (4) optionally, the
/// trusted public key parameters associated with the public key."
///
/// The name and the key are held; the algorithm and its parameters travel inside [`PublicKey`],
/// which is how [`crate::x509`] reads a `subjectPublicKeyInfo`. Nothing about where the anchor
/// came from is recorded here, deliberately: this type is the same whether a host read it from a
/// file, a platform store or a command line, and the difference is the host's to explain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrustAnchor<'a> {
    /// The trusted issuer name — the encoded `Name`, compared and never decoded.
    pub name: &'a [u8],
    /// The trusted public key.
    pub key: PublicKey<'a>,
    /// The same name with its header, which is what RFC 6960 section 4.1.1's `issuerNameHash`
    /// hashes. Carried because an anchor issues the topmost certificate on a path, and an OCSP
    /// response about that certificate names this anchor by the hash of these octets.
    pub name_encoding: &'a [u8],
    /// The trusted public key's `subjectPublicKey` octets, for `issuerKeyHash`.
    pub key_bits: &'a [u8],
    /// The anchor certificate's `keyUsage`, where it stated one.
    ///
    /// RFC 5280 section 6.3.3 (f) asks for it and asks conditionally — "If a key usage extension
    /// is present in the CRL issuer's certificate" — so `None` is a certificate that stated none
    /// and is not a gap.
    pub key_usage: Option<KeyUsage>,
}

impl<'a> TrustAnchor<'a> {
    /// The anchor a self-signed certificate stands for.
    ///
    /// RFC 5280 section 6.1.1 (d): "When the trust anchor information is provided in the form of a
    /// certificate, the name in the subject field is used as the trusted issuer name and the
    /// contents of the subjectPublicKeyInfo field is used as the source of the trusted public key
    /// algorithm and the trusted public key."
    ///
    /// Nothing about the certificate is checked here — not its dates, not its own signature, not
    /// its basic constraints — because section 6.1's paragraph on the subject says why there would
    /// be nothing to check against: "The trust anchor information is trusted because it was
    /// delivered to the path processing procedure by some trustworthy out-of-band procedure." The
    /// host vouched for it; this program's job starts at the certificate below it.
    #[must_use]
    pub const fn of(certificate: &Certificate<'a>) -> Self {
        Self {
            name: certificate.subject,
            key: certificate.public_key,
            name_encoding: certificate.subject_encoding,
            key_bits: certificate.public_key_bits,
            key_usage: certificate.extensions.key_usage,
        }
    }
}

/// The set of trust anchors a host supplies, and the default is empty.
///
/// Empty is not a failure and not a refusal: it is this program saying nobody has told it whom to
/// believe, which is what [`Trust::NoAnchorSupplied`] reports, in words (ADR 0215).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustAnchors<'a> {
    anchors: Vec<TrustAnchor<'a>>,
}

impl<'a> TrustAnchors<'a> {
    /// An empty set — nobody to believe.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            anchors: Vec::new(),
        }
    }

    /// The set a host's certificates stand for.
    #[must_use]
    pub fn of(certificates: &[Certificate<'a>]) -> Self {
        Self {
            anchors: certificates.iter().map(TrustAnchor::of).collect(),
        }
    }

    /// One more anchor.
    pub fn push(&mut self, anchor: TrustAnchor<'a>) {
        self.anchors.push(anchor);
    }

    /// Whether nobody has been named.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.anchors.is_empty()
    }

    /// How many anchors there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.anchors.len()
    }

    /// The anchors, in the order the host supplied them.
    #[must_use]
    pub fn anchors(&self) -> &[TrustAnchor<'a>] {
        &self.anchors
    }
}

/// Why one of the certificates a host handed over is not an anchor.
///
/// Said out loud rather than dropped, which is trap 5 on the one path where this program declines
/// to use something a *reader* asked it to use: a host that pointed at a directory of six files and
/// got four anchors is owed the two names, because a verdict computed under four anchors is not the
/// verdict that host asked for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{name} is not a certificate this reader can use as a trust anchor: {error}")]
pub struct AnchorRefusal {
    /// What the host called it — a file name, an index, whatever it named it by.
    pub name: String,
    /// What reading it as RFC 5280's `Certificate` produced.
    pub error: x509::X509Error,
}

/// A host's anchors as the host holds them: the DER itself, where it came from, and when to ask.
///
/// **This is the input ADR 1039 named and did not build.** That decision settled that a trust store
/// is "an input to path validation, supplied by the host", priced a compiled-in root programme and
/// the platform's store, and refused both *as defaults* — and then nothing in this tree supplied
/// one, so every document's answer stayed [`Trust::NoAnchorSupplied`]. [`TrustAnchors`] is the
/// borrowed set section 6.1.1 input (d) actually wants; a host cannot hold one, because every
/// anchor in it borrows from certificate bytes somebody has to own. This is the owner.
///
/// Three things travel together because a verdict is not separable from any of them:
///
/// - **the certificates**, as DER, exactly as the host read them;
/// - **[`Self::source`], the sentence saying where they came from.** RFC 5280 section 6.1 says why
///   an anchor is believable at all — "The trust anchor information is trusted because it was
///   delivered to the path processing procedure by some trustworthy out-of-band procedure" — and
///   that procedure is the host's, so only the host can describe it. A reader told that a signature
///   is valid is owed *valid according to whom*, and this is the half of that answer this crate
///   cannot invent;
/// - **[`Self::at`], section 6.1.1's input (b)**, "the current date/time". This crate asks no clock
///   (`CLAUDE.md` principle 3), so the instant arrives with the anchors from the party that has one.
///
/// [`Self::none`] is the default and is what every host in this tree supplied before this type
/// existed: no anchors, and therefore [`Trust::NoAnchorSupplied`] unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supply {
    certificates: Vec<(String, Vec<u8>)>,
    source: String,
    at: Instant,
}

impl Default for Supply {
    fn default() -> Self {
        Self::none()
    }
}

impl Supply {
    /// Nobody named an anchor — this program's default, and its answer is unchanged by this type
    /// existing.
    #[must_use]
    pub fn none() -> Self {
        Self {
            certificates: Vec::new(),
            source: String::new(),
            at: Instant::from_unix_seconds(0),
        }
    }

    /// The anchors a host read, the sentence saying where, and the instant to validate at.
    ///
    /// Each certificate arrives with the name the host knows it by — a file name, usually — so that
    /// [`AnchorRefusal`] can say which one this reader would not take.
    #[must_use]
    pub fn of(certificates: Vec<(String, Vec<u8>)>, source: String, at: Instant) -> Self {
        Self {
            certificates,
            source,
            at,
        }
    }

    /// Whether nobody named an anchor.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.certificates.is_empty()
    }

    /// How many certificates the host handed over, before any of them was read.
    #[must_use]
    pub fn len(&self) -> usize {
        self.certificates.len()
    }

    /// Where the host says these came from, for the sentence a report owes a reader.
    ///
    /// Empty where [`Self::none`] made it, which is a host that named nothing rather than a host
    /// that named something and would not say where.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// RFC 5280 section 6.1.1's input (b), as the host supplied it.
    #[must_use]
    pub const fn at(&self) -> Instant {
        self.at
    }

    /// The DER, with the name the host knows each certificate by.
    #[must_use]
    pub fn certificates(&self) -> &[(String, Vec<u8>)] {
        &self.certificates
    }

    /// The anchors themselves, and the ones this reader would not take.
    ///
    /// Reading happens here rather than when the host handed the bytes over, because
    /// [`TrustAnchor`] borrows from the DER and the DER is owned by `self`. Nothing about an anchor
    /// certificate is checked — not its dates, not its own signature — for the reason
    /// [`TrustAnchor::of`] states: the host vouched for it, and section 6.1's own paragraph says
    /// there would be nothing to check it against.
    #[must_use]
    pub fn read(&self) -> Reading<'_> {
        let mut anchors = TrustAnchors::none();
        let mut refused = Vec::new();
        for (name, der) in &self.certificates {
            match x509::parse(der) {
                Ok(certificate) => anchors.push(TrustAnchor::of(&certificate)),
                Err(error) => refused.push(AnchorRefusal {
                    name: name.clone(),
                    error,
                }),
            }
        }
        Reading { anchors, refused }
    }
}

/// What [`Supply::read`] made of a host's certificates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading<'a> {
    /// The anchors, in the order the host supplied them.
    pub anchors: TrustAnchors<'a>,
    /// The certificates that are not anchors, each by the name the host gave it.
    pub refused: Vec<AnchorRefusal>,
}

/// What this program intends to use the target certificate's key for.
///
/// RFC 5280 section 4.2.1.12 makes an `extKeyUsage` a statement about *use* — "If the extension is
/// present, then the certificate MUST only be used for one of the purposes indicated" — so the only
/// party that can check it is the one with a use in mind. That makes the purpose an input to path
/// validation, the same shape as the anchors and the instant and for the same reason (ADR 1039,
/// ADR 1071 section 4).
///
/// **The check is on the target certificate alone.** Section 4.2.1.12: "In general, this extension
/// will appear only in end entity certificates." A CA on the path that states a critical
/// `extKeyUsage` restricts a use this program has no name for, and that stays
/// [`PathRefusal::UnrecognisedCriticalExtension`] — the conservative branch section 4.2 requires of
/// a system that cannot process an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Purpose {
    /// The caller has not said, so a certificate restricting its purposes cannot be checked.
    ///
    /// A critical `extKeyUsage` is then [`PathRefusal::UnrecognisedCriticalExtension`], which is
    /// what section 4.2 leaves a system that cannot process one: "A certificate-using system MUST
    /// reject the certificate if it encounters a critical extension it does not recognize or a
    /// critical extension that contains information that it cannot process." A *non*-critical one
    /// is passed over, which is the whole of what non-critical means.
    #[default]
    Unstated,
    /// RFC 3161 section 2.3's `id-kp-timeStamping`, for a document timestamp's authority.
    ///
    /// The clause makes it mandatory and makes it critical: "The corresponding certificate MUST
    /// contain only one instance of the extended key usage field extension as defined in \[RFC2459]
    /// Section 4.2.1.13 with KeyPurposeID having value: id-kp-timeStamping. This extension MUST be
    /// critical." So a conforming timestamp authority's certificate is refused by every validator
    /// that treats a critical `extKeyUsage` as unrecognised, which is what this variant exists to
    /// stop being true here.
    #[expect(
        clippy::doc_markdown,
        reason = "RFC 3161 section 2.3 is quoted verbatim and spells its KeyPurposeID in camel \
                  case; a quotation with backticks added to please a lint is no longer a quotation"
    )]
    TimeStamping,
    /// A §12.8 document signature: the signer's key verifies a signature over the document's bytes.
    ///
    /// No `KeyPurposeId` is required — §12.8 names none — but RFC 5280 section 4.2.1.3's `keyUsage`
    /// is, where the certificate states one. The two bits that say a key verifies signatures other
    /// than on certificates and CRLs are `digitalSignature` — "asserted when the subject public key
    /// is used for verifying digital signatures, other than signatures on certificates (bit 5) and
    /// CRLs (bit 6)" — and `nonRepudiation`, the same verification where it provides a
    /// non-repudiation service.
    /// A certificate asserting neither has said its key is for something else, `keyEncipherment`
    /// say, and a document signature verified under it is a signature the certificate disowns.
    ///
    /// **Nor an `extKeyUsage` that names only other purposes.** Section 4.2.1.12: "the certificate
    /// MUST only be used for one of the purposes indicated". Four of the purposes that section
    /// defines are each a protocol of its own — TLS server and client authentication, time
    /// stamping, signing OCSP responses — and a certificate naming nothing but those is not for
    /// documents. RFC 9336 section 1 records that document signers are issued under email
    /// protection, code signing or a vendor's own purpose, so a certificate naming one of these,
    /// or any purpose this program has no name for, is admitted (ADR 9705).
    DocumentSigning,
}

impl Purpose {
    /// The `KeyPurposeId` a certificate has to indicate, where this purpose names one.
    #[must_use]
    pub const fn key_purpose(self) -> Option<&'static [u8]> {
        match self {
            Self::Unstated | Self::DocumentSigning => None,
            Self::TimeStamping => Some(x509::ID_KP_TIME_STAMPING),
        }
    }

    /// Whether a target certificate's RFC 5280 section 4.2.1.3 `keyUsage` admits this purpose.
    ///
    /// Only [`Self::DocumentSigning`] asks: it needs `digitalSignature` or `nonRepudiation`. An
    /// absent extension restricts nothing, which is what section 4.2.1.3's "might be employed when
    /// a key that could be used for more than one operation is to be restricted" leaves it.
    #[must_use]
    pub const fn admits(self, usage: KeyUsage) -> bool {
        match self {
            Self::Unstated | Self::TimeStamping => true,
            Self::DocumentSigning => usage.digital_signature() || usage.non_repudiation(),
        }
    }
}

/// Whether an `ExtKeyUsageSyntax` names purposes and each is one of RFC 5280 section 4.2.1.12's
/// that is a protocol of its own and no document's: `id-kp` 1, 2, 8 and 9.
fn names_only_other_purposes(encoded: &[u8]) -> bool {
    const ID_KP: &[u8] = &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03];
    let Ok(mut reader) = crate::der::Reader::new(encoded) else {
        return false;
    };
    let Ok(Some(list)) = reader.next_value() else {
        return false;
    };
    let Ok(mut purposes) = list.children() else {
        return false;
    };
    let mut named = false;
    loop {
        match purposes.next_value() {
            Ok(Some(purpose)) => match purpose.contents.strip_prefix(ID_KP) {
                Some([1 | 2 | 8 | 9]) => named = true,
                _ => return false,
            },
            Ok(None) => return named,
            Err(_) => return false,
        }
    }
}

/// Why a prospective path was refused, in RFC 5280 section 6.1's own terms.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PathRefusal {
    /// A certificate carries a critical extension this reader does not recognise.
    ///
    /// RFC 5280 section 4.2's `MUST`, and the sentence that makes the omitted steps safe.
    #[error("a certificate states the critical extension {0}, which this reader does not process")]
    UnrecognisedCriticalExtension(String),
    /// A certificate has more extensions than [`x509::MAX_EXTENSIONS`], so one of the unread ones
    /// may be critical and unrecognised.
    #[error("a certificate states more extensions than this reader walks, so one may be critical")]
    ExtensionsUnread,
    /// A certificate uses X.690's indefinite length, so what its issuer signed is not pinned.
    #[error("a certificate is written with indefinite lengths, which DER forbids")]
    NotDerEncoded,
    /// A certificate's validity period is not one this reader can place on a line.
    #[error("a certificate's validity period is not readable")]
    ValidityUnreadable,
    /// A certificate is not current at the instant validation was asked about — section 6.1.3
    /// (a)(2).
    #[error("a certificate is not valid at the instant asked about")]
    NotCurrent,
    /// The issuer's signature over a certificate does not verify — section 6.1.3 (a)(1).
    #[error("a certificate's signature does not verify under its issuer's key")]
    SignatureNotUnderIssuersKey,
    /// The issuer's key, or the certificate's signature algorithm, is one this program does not
    /// compute — named by the identifier the certificate states.
    #[error("a certificate is signed with {0}")]
    AlgorithmNotVerifiable(Unverified),
    /// A certificate that signs another states no `basicConstraints` with `cA` asserted, or is a
    /// version 1 or version 2 intermediate — section 6.1.4 (k).
    #[error("a certificate in the path is not a certification authority")]
    NotACertificationAuthority,
    /// A certificate that signs another states a `keyUsage` without `keyCertSign` — section 6.1.4
    /// (n).
    #[error("a certificate in the path states a key usage that forbids signing certificates")]
    KeyUsageForbidsCertificateSigning,
    /// `max_path_length` reached zero with certificates left — section 6.1.4 (l).
    #[error("the path is longer than a pathLenConstraint in it permits")]
    PathLengthExceeded,
    /// The target certificate's `extKeyUsage` does not indicate the purpose the caller stated.
    ///
    /// RFC 5280 section 4.2.1.12: "Certificate using applications MAY require that the extended key
    /// usage extension be present and that a particular purpose be indicated in order for the
    /// certificate to be acceptable to that application." [`Purpose`] is where this program states
    /// one, and RFC 3161 section 2.3 is why it has to for a timestamp.
    #[error("the certificate does not indicate the key purpose this use requires")]
    PurposeNotIndicated,
    /// The target certificate's `keyUsage` asserts neither `digitalSignature` nor
    /// `nonRepudiation`, so it does not admit verifying a document signature
    /// ([`Purpose::DocumentSigning`], RFC 5280 section 4.2.1.3).
    #[error("the signer's certificate states a key usage that does not include signing documents")]
    KeyUsageForbidsDocumentSigning,
    /// The target certificate's `extKeyUsage` names purposes and every one of them is something
    /// other than signing documents ([`Purpose::DocumentSigning`], RFC 5280 section 4.2.1.12).
    #[error(
        "the signer's certificate states an extended key usage (extKeyUsage) that names only \
         other purposes than signing documents"
    )]
    ExtendedKeyUsageForbidsDocumentSigning,
    /// A certificate's issuer is not the name of the certificate above it — section 6.1.3 (a)(4).
    ///
    /// **Reaching this is this program disagreeing with itself rather than a file being wrong.**
    /// [`validate`] builds a path by matching each certificate's subject to the next one's issuer
    /// and closes it on an anchor whose name is the topmost issuer, so the step can only fail if
    /// the search and the walk read those two fields differently. It is checked anyway, because
    /// section 6.1.3 states it and a validation that trusted its own path builder would be
    /// asserting the thing it is for.
    #[error("a certificate's issuer is not the name of the certificate that signed it")]
    IssuerNameDoesNotChain,
    /// `explicit_policy` reached zero with the `valid_policy_tree` NULL — section 6.1.3 (f), or
    /// section 6.1.5 (g)'s success condition after the intersection with the caller's set.
    #[error(
        "the path requires an explicit policy and no policy the caller accepts is valid for it"
    )]
    NoAcceptablePolicy,
    /// A `policyMappings` maps to or from `anyPolicy` — section 6.1.4 (a).
    #[error("a certificate maps a policy to or from anyPolicy, which section 6.1.4 (a) forbids")]
    PolicyMappingOfAnyPolicy,
    /// The `valid_policy_tree` grew past [`policies::MAX_POLICY_NODES`] — this program's bound.
    #[error(
        "the path's policy tree grows past the {} nodes this program builds",
        policies::MAX_POLICY_NODES
    )]
    PolicyTreeTooLarge,
    /// A policy or name extension, named, does not read as its type.
    #[error("a certificate's {0} extension is malformed")]
    ExtensionUnreadable(&'static str),
    /// A policy or name extension, named, holds a value whose encoding could not be read, and why.
    #[error("a certificate's {0} extension could not be read: {1}")]
    ExtensionEncoding(&'static str, crate::der::DerError),
    /// A policy or name extension, named, states more entries than this program reads.
    #[error("a certificate's {0} states more entries than this program reads")]
    ExtensionPastBound(&'static str),
    /// A name constraint states a `minimum` or `maximum` distance — section 4.2.1.10 forbids both,
    /// and this program does not process them.
    #[error(
        "a name constraint states a minimum or maximum distance, which this program does not process"
    )]
    SubtreeDistanceStated,
    /// A name lies outside the permitted subtrees for its form — section 6.1.3 (b).
    #[error("a certificate's {0} is outside the subtrees the path permits")]
    NameNotPermitted(&'static str),
    /// A name lies inside an excluded subtree — section 6.1.3 (c).
    #[error("a certificate's {0} is inside a subtree the path excludes")]
    NameExcluded(&'static str),
    /// A URI under a URI constraint has no domain host — section 4.2.1.10's rejection.
    #[error("a certificate states a URI with no domain host under a URI name constraint")]
    UriWithoutDomainHost,
    /// A name of a form this program does not compare stands under a constraint on that form.
    #[error(
        "a certificate states a {0} under a constraint on that form, which this program does not compare"
    )]
    NameFormNotProcessed(&'static str),
    /// A section 7.1 comparison this program cannot decide: a value RFC 4518's preparation fails
    /// on, or a string type it does not decode.
    #[error("a certificate's {0} compares with a constraint in a way this program cannot decide")]
    NameComparisonUndecided(&'static str),
}

/// RFC 5280 section 6.1.1's inputs (c) and (e) to (i), which a signature policy's trust point
/// states and a host's path does not.
///
/// The three flags are held as section 4.2.1.11's `SkipCerts` counts, so that a trust point's
/// `PolicyConstraints` (ETSI TS 119 172-2 clause 4.22.4) applies as the trust point's own
/// certificate would: `Some(0)` is the section's flag set, `Some(k)` lets `k` certificates pass
/// first, and `None` is the flag clear. The default is section 6.1.1's default for every input.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathInputs {
    /// (c) `user-initial-policy-set`; `None` is `any-policy`.
    pub policy_set: Option<Vec<policies::Oid>>,
    /// (f) `initial-explicit-policy`, as a count.
    pub require_explicit_policy: Option<usize>,
    /// (e) `initial-policy-mapping-inhibit`, as a count.
    pub inhibit_policy_mapping: Option<usize>,
    /// (g) `initial-any-policy-inhibit`, as a count.
    pub inhibit_any_policy: Option<usize>,
    /// (h) and (i), `initial-permitted-subtrees` and `initial-excluded-subtrees`.
    pub name_constraints: Option<names::NameConstraints>,
    /// When the material that answers section 6.1.3 (a)(3) for each certificate must have been
    /// issued: none by default. ETSI TS 119 172-4 REQ-4.2-03 c) ii)'s freshness for the validation
    /// an EU qualified level rests on — the host's [`crate::trusted_list::Rules`] choose zero or 24
    /// hours ([`crate::verdict::level`]) — is [`Self::target_revocation_issuance`]'s, because the
    /// clause sets it for the signing certificate alone.
    pub revocation_issuance: revocation::Issuance,
    /// Where stated, the issuance the material answering for the target certificate — the signing
    /// certificate, position 0 of the path — must meet, in place of
    /// [`Self::revocation_issuance`]; every other certificate on the path, and every path a search
    /// for a list's issuer opens, keeps that one.
    ///
    /// ETSI TS 119 172-4 V1.2.1 REQ-4.2-03 c) ii) sets the revocation freshness of the validation
    /// an EU qualified level rests on for the signing certificate of the signature only, and its
    /// NOTE 3 recalls that TS 119 172-1's revocation constraints may differ by certificate type —
    /// signer, CA, responder, list issuer, time-stamping unit (review 2388 Y09, ADR 9040).
    pub target_revocation_issuance: Option<revocation::Issuance>,
    /// What the search does with a target certificate that is itself one of the anchors.
    pub end_entity_anchors: EndEntityAnchors,
}

/// ETSI EN 319 102-1 clause 5.2.6.4 step 1)'s question, for a target certificate that represents a
/// trust anchor: whether the search accepts it as it stands.
///
/// The clause leaves the answer to a signature policy or a local configuration, which may accept
/// such a certificate at once; RFC 5280 section 6.1 asks no such question, because its anchor only
/// ever issues the path's topmost certificate. ETSI TS 119 172-4 V1.2.1 REQ-4.2-03 d) answers it for
/// the validation an EU qualified level rests on — no constraint at all is applied to an end-entity
/// certificate that represents a trust anchor — and its NOTE 6 reads that as step 1) always
/// passing (ADR 4005). ETSI's text is paraphrased here, never quoted (ADR 1085).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EndEntityAnchors {
    /// RFC 5280 section 6.1's search alone: an anchor closes a path as the issuer of its topmost
    /// certificate, and a target that is itself an anchor is validated like any other.
    #[default]
    IssuersOnly,
    /// Step 1) b)'s `PASSED`: an end-entity target whose subject and public key are an anchor's
    /// is accepted with no constraint applied — no validity, no revocation, no policy — as a path
    /// of no certificates beneath the anchor.
    Unconstrained,
    /// Step 1) b)'s acceptance as a local configuration may give it, with RFC 5280 section 6.1.3
    /// (a)(2)'s validity still asked of the target: an end-entity anchor current at the instant
    /// asked about is a path of no certificates, and one that is not is refused as
    /// [`PathRefusal::NotCurrent`] — the refusal any path gives it.
    ///
    /// This is the reader's own verdict (ISO 32000-2 §12.8.3.4.5 (b)), where a list naming the
    /// signer's certificate as a service identity is a constraint of the EU validation and not
    /// a waiver of the signer's validity (review 2388 Y11, ADR 4059). No issuer's key is on a
    /// path of no certificates, so the anchor's revocation is asked through the certificate the
    /// caller's `others` carry that issued it, where one does ([`Trust::Anchored`]'s
    /// `revocation_issuer`, ADR 4160); with none it is [`Revocation::NotChecked`], which
    /// [`crate::verdict::Acceptance::RevocationMustBeGood`] refuses.
    Current,
}

/// Whether `target` is an end-entity certificate representing one of `anchors`: RFC 5280 section
/// 6.1.1 (d) takes an anchor given as a certificate by "the name in the subject field" and "the
/// contents of the subjectPublicKeyInfo field", so those two are what it is compared by, and
/// section 4.2.1.9's `cA` (absent or `FALSE`) is what makes it an end entity.
fn represents_an_anchor(target: &Certificate<'_>, anchors: &TrustAnchors<'_>) -> bool {
    let end_entity = target
        .extensions
        .basic_constraints
        .is_none_or(|constraints| !constraints.ca);
    end_entity
        && anchors.anchors().iter().any(|anchor| {
            anchor.name == target.subject && anchor.key_bits == target.public_key_bits
        })
}

/// What [`anchor_revocation`] asked about an end-entity anchor.
struct AnchorRevocation {
    /// The status, [`Revocation::NotChecked`] where no issuer is carried or no material supplied.
    revocation: Revocation,
    /// The issue instant of the information that decided it.
    issued: Option<Instant>,
    /// The delegated responders the material names about it.
    responders: Vec<Responder>,
    /// The issuer it was asked through.
    issuer: Option<CertifiedKey>,
}

/// An end-entity anchor's revocation, asked through the certificate among `others` that issued it
/// (ADR 4160).
///
/// RFC 5280 section 6.1.3 (a)(3) asks a certificate's status of its issuer, and section 6.3.3
/// verifies a CRL under the issuer's key; a path of no certificates has no issuer on it. The
/// certificate taken is one the document carries whose subject is the anchor's issuer name, whose
/// key the anchor's own signature verifies under — so it is the key that issued the anchor and no
/// other — and which section 6.1.4 (k), (n) and 6.1.3 (a)(2) would admit as an issuer at `at`: a
/// version 3 certification authority whose key usage permits signing certificates, current at the
/// instant asked about. The first such certificate is asked; with none, or with no material, the
/// status is [`Revocation::NotChecked`] and a reader is told which of the two it was.
///
/// Only the key binding is verified: the issuer certificate's validity, `cA` and key usage are its
/// own claims and serve to narrow, and its own path and status are not asked, because section
/// 6.3.3 (f) wants a list's issuer to reach the target's anchor and no path ends at an end entity.
/// The notes say that limit wherever a status came this way (ADR 9238).
fn anchor_revocation(
    target: &Certificate<'_>,
    others: &[Certificate<'_>],
    material: &Material<'_>,
    at: Instant,
    issuance: revocation::Issuance,
) -> AnchorRevocation {
    let issuer = others
        .iter()
            .filter(|candidate| candidate.tbs != target.tbs && candidate.subject == target.issuer)
        .filter(|candidate| {
            candidate.version >= 3
                && candidate
                    .extensions
                    .basic_constraints
                    .is_some_and(|constraints| constraints.ca)
                && candidate
                    .extensions
                    .key_usage
                    .is_none_or(KeyUsage::key_cert_sign)
                && candidate
                    .validity
                    .is_some_and(|validity| validity.includes(at))
        })
        // The signature checks are what is bounded, so the cheap tests by name and extension go
        // first and certificates with another subject never use up the bound (ADR 6054).
        .take(MAX_CANDIDATES)
        .find(|candidate| matches!(verify_certificate(target, candidate.public_key), Ok(true)));
    let Some(issuer) = issuer else {
        return AnchorRevocation {
            revocation: Revocation::NotChecked,
            issued: None,
            responders: Vec::new(),
            issuer: None,
        };
    };
    let key = Some(CertifiedKey::of(issuer, None));
    if material.is_empty() {
        return AnchorRevocation {
            revocation: Revocation::NotChecked,
            issued: None,
            responders: Vec::new(),
            issuer: key,
        };
    }
    let subject = Subject {
        issuer: target.issuer,
        serial_number: target.serial_number,
        issuer_name: issuer.subject_encoding,
        issuer_key_bits: issuer.public_key_bits,
        issuer_key: issuer.public_key,
        issuer_key_usage: issuer.extensions.key_usage,
        position: 0,
        scope: Scope::of(target),
    };
    let (revocation, issued_at) =
        revocation::status_within_issued(&subject, material, at, issuance);
    let responders = revocation::delegated_responders(&subject, material)
        .into_iter()
        .map(|(delegate, algorithm)| Responder {
            about: 0,
            key: CertifiedKey::of(&delegate, Some(algorithm)),
        })
        .collect();
    AnchorRevocation {
        revocation,
        issued: issued_at,
        responders,
        issuer: key,
    }
}

/// What [`validate_constrained`] answers: the verdict, the path, and section 6.1.6's policy output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation<'p, 'c> {
    /// The verdict.
    pub trust: Trust,
    /// The path that validated, target first and the anchor excluded; empty unless anchored.
    pub path: Vec<&'p Certificate<'c>>,
    /// The policy output of the path that validated; empty unless anchored.
    pub policies: Policies,
    /// Every certificate on the path that validated whose status the material did not answer as
    /// good, and where it names more of that status — RFC 5280 sections 4.2.1.13 and 4.2.2.1;
    /// empty unless anchored, and empty for a target accepted as its own anchor (ADR 4199).
    pub wanted: Vec<revocation::wanted::Wanted>,
}

impl Validation<'_, '_> {
    /// A verdict with no path beside it — none validated, or a target accepted as its own anchor —
    /// so no policy output and no location either.
    fn pathless(trust: Trust) -> Self {
        Self {
            trust,
            path: Vec::new(),
            policies: Policies::default(),
            wanted: Vec::new(),
        }
    }
}

/// What this program can say about whose certificate signed a document.
///
/// **No variant says *valid* and none says *trusted***, which is the same discipline
/// [`crate::signature::Authenticity`] keeps for question 2 and for the same reason: a path that
/// reached an anchor is a statement about the path and about what the file's own revocation
/// material says of it, and whether that earns the word is [`crate::verdict`]'s decision under the
/// host's [`crate::verdict::Acceptance`] (ADR 1076). So the strongest true sentence here is the one
/// [`Self::Anchored`] spells out.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Trust {
    /// Nobody supplied an anchor, so there was no question to answer.
    ///
    /// The default state of this program, and not a defect in the document.
    NoAnchorSupplied,
    /// A path was built to a supplied anchor and every check this module makes passed.
    Anchored {
        /// How many certificates the path holds, the target included and the anchor excluded —
        /// RFC 5280 section 6.1's `n`; zero where the target is itself the anchor and was accepted
        /// as one ([`EndEntityAnchors::Unconstrained`]).
        length: usize,
        /// What §12.8.4's material in this document said about revocation, over every
        /// certificate on the path — [`Revocation::NotChecked`] where the caller supplied none.
        revocation: Revocation,
        /// The same material's answer about each certificate of the path, the anchor's subject
        /// first, of which [`Self::Anchored::revocation`] is the worst; empty where nothing was
        /// asked.
        ///
        /// **A caller that sets a revocation aside for its date asks each of these**: one
        /// certificate's revocation may postdate the signature while another's does not, and the
        /// worst answer is one certificate's alone (ADR 9704).
        each: Vec<Revocation>,
        /// Each certificate's key and validity, target first and the anchor excluded, so
        /// `length` of them: what ETSI TS 119 312 clause 9.5 asks of the authorities' keys.
        keys: Vec<CertifiedKey>,
        /// The delegated OCSP responders the material's responses about the path's certificates
        /// name, each by the position of the certificate it answered about: clause 9.5's "OCSP
        /// responder keys" for every certificate on the path, not the target's alone (ADR 3057).
        responders: Vec<Responder>,
        /// The issue instant of the revocation information that decided the target
        /// certificate's status — ETSI EN 319 102-1 clause 5.2.6.4 step 4)'s latest issued
        /// instance, [`revocation::status_within_issued`] — or `None` where none answered about
        /// it: what ETSI TS 119 172-4 REQ-4.5-01 i) measures the freshness of (ADR 4013).
        revocation_issued: Option<Instant>,
        /// The key and validity of the certificate a target that is itself an anchor had its
        /// revocation asked through ([`EndEntityAnchors::Current`]): the issuer the document
        /// carries whose key signed the target, so that a reader is told which authority the
        /// status rests on (ADR 4160). `None` on every path of one or more certificates — their
        /// issuers are the path's — and where the document carries no such issuer.
        revocation_issuer: Option<CertifiedKey>,
    },
    /// No path from the signer's certificate to any supplied anchor could be built.
    ///
    /// Nothing was wrong with any certificate: the search never reached an anchor, which is what a
    /// host supplying the wrong store looks like, and what a file carrying too few certificates
    /// looks like too.
    NoPathToAnyAnchor {
        /// How many certificates the search looked at before giving up, which is zero where no
        /// prospective path ever reached an anchor.
        examined: usize,
    },
    /// Every path the search found was refused, and this is why the furthest one was.
    Refused {
        /// The first refusal any prospective path produced.
        refusal: PathRefusal,
        /// How many certificates the search looked at.
        examined: usize,
    },
    /// The search reached one of its bounds before any path validated, so "no path" is not
    /// known: a path may exist among what the bound left unexamined (review 2499's G10,
    /// ADR 6054). Never a statement that the signature is or is not trusted.
    Cut {
        /// The bound that was reached.
        bound: SearchBound,
        /// How many certificates the search looked at.
        examined: usize,
        /// The first refusal any prospective path produced before the cut, where one did.
        refusal: Option<PathRefusal>,
    },
}

/// A bound of the certification path search, named where it ended a search that found no path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SearchBound {
    /// More certificates could issue on a chain of names than [`MAX_CANDIDATES`]: the first
    /// `MAX_CANDIDATES` of them, in the order the signature and then the store hold them, were
    /// considered.
    Candidates {
        /// How many certificates a chain of names asked for.
        named: usize,
    },
    /// [`MAX_STEPS`] certificates were validated or placed on prospective paths.
    Steps,
}

impl std::fmt::Display for SearchBound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Candidates { named } => write!(
                f,
                "{named} certificates could issue on the way to an anchor and the first {MAX_CANDIDATES} were considered"
            ),
            Self::Steps => write!(
                f,
                "the search stopped after {MAX_STEPS} certificates were validated or placed"
            ),
        }
    }
}

/// One certificate's key and validity, owned, as ETSI TS 119 312's key tables classify a key.
///
/// What a path, an OCSP responder or a time-stamping unit hands on to the report of ETSI TS
/// 119 172-4 REQ-4.5-01 h), where TS 119 312 clause 9.5 asks each key to resist over its
/// certificate's validity and to be at least as strong as the keys it certifies (ADR 2928). A
/// certificate borrows the file's bytes and a [`Trust`] does not, so the two facts the clause asks
/// about are carried rather than the certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CertifiedKey {
    /// The key.
    pub key: KeyParameters,
    /// The certificate's validity, where it read.
    pub validity: Option<x509::Validity>,
}

/// A public key's parameters, as TS 119 312 Tables 2, 3, 6 and 7 name them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyParameters {
    /// An RSA key, by its modulus's bits (Table 6).
    Rsa {
        /// The modulus's length in bits.
        modulus_bits: usize,
        /// Whether the key signs under RSASSA-PSS, which is Table 2's row: always for an
        /// `id-RSASSA-PSS` key (RFC 4055 section 1.2), otherwise as the signature the key was
        /// seen to make, and `None` where none was seen.
        pss: Option<bool>,
    },
    /// A DSA key, by its primes' bits (Table 7).
    Dsa {
        /// `p`'s length in bits.
        p_bits: usize,
        /// `q`'s length in bits.
        q_bits: usize,
    },
    /// An ECDSA key, by its curve (Table 3).
    Ecdsa(crate::ecdsa::Curve),
    /// An `EdDSA` key, by its curve (Table 2's one row).
    EdDsa(crate::eddsa::Curve),
    /// A key on a curve or under an algorithm this reader does not classify.
    Unclassified,
}

impl CertifiedKey {
    /// The key and validity of `certificate`, where `signed_with` is the signature algorithm
    /// identifier of a signature the key was seen to make. It decides an `rsaEncryption` key's
    /// padding: `id-RSASSA-PSS` names RSASSA-PSS (RFC 4055 section 3.1), and every other RSA
    /// identifier PKCS #1 v1.5.
    #[must_use]
    pub fn of(certificate: &Certificate<'_>, signed_with: Option<&[u8]>) -> Self {
        let key = match certificate.public_key {
            PublicKey::Rsa(key) => KeyParameters::Rsa {
                modulus_bits: key.bits(),
                pss: signed_with.map(|algorithm| algorithm == crate::pss::ID_RSASSA_PSS),
            },
            PublicKey::RsaPss { key, .. } => KeyParameters::Rsa {
                modulus_bits: key.bits(),
                pss: Some(true),
            },
            PublicKey::Dsa(key) => KeyParameters::Dsa {
                p_bits: key.bits(),
                q_bits: key.subgroup_bits(),
            },
            PublicKey::Ec(key) => KeyParameters::Ecdsa(key.curve),
            PublicKey::EdDsa(key) => KeyParameters::EdDsa(key.curve),
            PublicKey::EcCurveNotVerifiable { .. } | PublicKey::Unverifiable { .. } => {
                KeyParameters::Unclassified
            }
        };
        Self {
            key,
            validity: certificate.validity,
        }
    }

    /// The keys of a path that validated, target first and the anchor excluded, each key's
    /// padding read from the certificate below it, which that key signed.
    #[must_use]
    pub fn of_path(path: &[&Certificate<'_>]) -> Vec<Self> {
        path.iter()
            .enumerate()
            .map(|(position, certificate)| {
                let signed = position
                    .checked_sub(1)
                    .and_then(|below| path.get(below))
                    .map(|below| below.signature_algorithm);
                Self::of(certificate, signed)
            })
            .collect()
    }
}

/// A delegated OCSP responder, RFC 6960 section 4.2.2.2's criterion 3, about one certificate on a
/// path that validated.
///
/// What [`revocation::delegated_responders`] names for the certificate at `about`, owned as a
/// [`CertifiedKey`] for [`Trust`]'s reason. Its certifier is the issuer of the certificate it
/// answered about — the path's key at `about + 1`, or the anchor where `about` is the path's last
/// position — because the criterion asks the delegation certificate to be "signed by the same key"
/// as the certificate in question (ADR 3057).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Responder {
    /// The position on the path of the certificate the response answered about, the target being 0.
    pub about: usize,
    /// The responder's key and validity, its padding the response's signature's.
    pub key: CertifiedKey,
}

/// RFC 5280 section 6.1's path validation, over the certificates a file carries.
///
/// `target` is the signer's certificate — section 6.1's certificate `n` — `others` the rest of
/// what the signature carried, `anchors` what the host supplied, `material` §12.8.4's CRLs and
/// OCSP responses out of the document, and `at` section 6.1.1's input (b), "the current
/// date/time", which is the caller's to know.
///
/// [`Material::none`] is a caller that asks nothing about revocation and gets
/// [`Revocation::NotChecked`]; a non-empty one runs section 6.3.3 over every certificate on the
/// path and the answer is the worst of theirs.
///
/// The path is *built* here as well as validated, which section 6.1 leaves open: "The procedure
/// performed to obtain this sequence of certificates is outside the scope of this specification."
/// The search is depth-first from the target upwards, bounded by [`MAX_PATH_LENGTH`],
/// [`MAX_CANDIDATES`] and [`MAX_STEPS`], and it returns the first path that validates.
#[must_use]
pub fn validate<'p, 'c: 'p>(
    target: &'p Certificate<'c>,
    others: &'p [Certificate<'c>],
    anchors: &'p TrustAnchors<'c>,
    material: &'p Material<'c>,
    at: Instant,
) -> Trust {
    validate_for(target, others, anchors, material, at, Purpose::Unstated)
}

/// [`validate`] with the use the caller has for the target's key stated.
///
/// The one thing the purpose changes is RFC 5280 section 4.2.1.12's `extKeyUsage` on the *target*:
/// with a purpose stated the extension is processed and a certificate that does not indicate that
/// purpose is [`PathRefusal::PurposeNotIndicated`]; with none it is unrecognised when critical,
/// which is section 4.2's refusal. [`Purpose`] carries the argument.
#[must_use]
pub fn validate_for<'p, 'c: 'p>(
    target: &'p Certificate<'c>,
    others: &'p [Certificate<'c>],
    anchors: &'p TrustAnchors<'c>,
    material: &'p Material<'c>,
    at: Instant,
    purpose: Purpose,
) -> Trust {
    validate_path(target, others, anchors, material, at, purpose).0
}

/// [`validate_for`], with the certificates of the path that validated, target first and the
/// anchor excluded — empty unless the answer is [`Trust::Anchored`].
///
/// A signature policy's constraints on the path itself — which certificates its signing-certificate
/// attribute references, which algorithms the issuers along it used — need the path and not only
/// its length (ETSI TR 102 272 clauses 6.5.1 and 6.10, ADR 2714), and the path is what section
/// 6.1.5's success says was validated, so it is handed out exactly as the walk saw it.
#[must_use]
pub fn validate_path<'p, 'c: 'p>(
    target: &'p Certificate<'c>,
    others: &'p [Certificate<'c>],
    anchors: &'p TrustAnchors<'c>,
    material: &'p Material<'c>,
    at: Instant,
    purpose: Purpose,
) -> (Trust, Vec<&'p Certificate<'c>>) {
    let validation = validate_constrained(
        target,
        others,
        anchors,
        material,
        at,
        purpose,
        &PathInputs::default(),
    );
    (validation.trust, validation.path)
}

/// [`validate_path`] under section 6.1.1's policy and name inputs, with section 6.1.6's policy
/// output beside the path.
///
/// A signature policy's trust point is the caller that states inputs (ETSI TR 102 272 clause
/// 6.6.1, TS 119 172-2 clause 4.22.5); every other caller passes [`PathInputs::default`].
#[must_use]
pub fn validate_constrained<'p, 'c: 'p>(
    target: &'p Certificate<'c>,
    others: &'p [Certificate<'c>],
    anchors: &'p TrustAnchors<'c>,
    material: &'p Material<'c>,
    at: Instant,
    purpose: Purpose,
    inputs: &PathInputs,
) -> Validation<'p, 'c> {
    if anchors.is_empty() {
        return Validation::pathless(Trust::NoAnchorSupplied);
    }
    if inputs.end_entity_anchors != EndEntityAnchors::IssuersOnly
        && represents_an_anchor(target, anchors)
    {
        if inputs.end_entity_anchors == EndEntityAnchors::Current {
            let refusal = match target.validity {
                None => Some(PathRefusal::ValidityUnreadable),
                Some(validity) if !validity.includes(at) => Some(PathRefusal::NotCurrent),
                Some(_) => None,
            };
            if let Some(refusal) = refusal {
                return Validation::pathless(Trust::Refused {
                    refusal,
                    examined: 1,
                });
            }
            let asked = anchor_revocation(
                target,
                others,
                material,
                at,
                inputs
                    .target_revocation_issuance
                    .unwrap_or(inputs.revocation_issuance),
            );
            return Validation::pathless(Trust::Anchored {
                length: 0,
                each: vec![asked.revocation.clone()],
                revocation: asked.revocation,
                keys: Vec::new(),
                responders: asked.responders,
                revocation_issued: asked.issued,
                revocation_issuer: asked.issuer,
            });
        }
        return Validation::pathless(Trust::Anchored {
            length: 0,
            revocation: Revocation::NotChecked,
            each: Vec::new(),
            keys: Vec::new(),
            responders: Vec::new(),
            revocation_issued: None,
            revocation_issuer: None,
        });
    }
    let mut candidates = issuers_by_name(target, others, material);
    let named = candidates.len();
    candidates.truncate(MAX_CANDIDATES);
    let mut search = Search {
        candidates: &candidates,
        reach: reach(&candidates, anchors),
        anchors,
        material,
        at,
        purpose,
        inputs: inputs.clone(),
        target: target.tbs,
        steps: 0,
        placed: 0,
        stopped: false,
        first_refusal: None,
        revocation: Revocation::NotChecked,
        revocation_issued: None,
        each: Vec::new(),
        responders: Vec::new(),
        policies: Policies::default(),
        wanted: Vec::new(),
        crl_signers_wanted: true,
    };
    // The path is held target-first while it is built and reversed before validation, because
    // section 6.1 numbers certificates from the anchor down and every step reads in that order.
    let mut path = vec![target];
    if let Some(validated) = search.extend(&mut path) {
        return Validation {
            trust: Trust::Anchored {
                length: validated.len(),
                revocation: search.revocation,
                each: std::mem::take(&mut search.each),
                keys: CertifiedKey::of_path(&validated),
                responders: std::mem::take(&mut search.responders),
                revocation_issued: search.revocation_issued,
                revocation_issuer: None,
            },
            path: validated,
            policies: search.policies,
            wanted: search.wanted,
        };
    }
    let trust = unanchored(&mut search, named);
    Validation {
        trust,
        path: Vec::new(),
        policies: Policies::default(),
        wanted: Vec::new(),
    }
}

/// The answer of a search that validated no path: cut where a bound ended it with work left,
/// refused where a path was, and otherwise no path (ADR 6054). The steps bound is named before the
/// candidates', because a search that ran out of steps had not finished even the candidates it
/// was given.
fn unanchored(search: &mut Search<'_, '_, '_>, named: usize) -> Trust {
    let bound = if search.stopped {
        Some(SearchBound::Steps)
    } else {
        (named > MAX_CANDIDATES).then_some(SearchBound::Candidates { named })
    };
    match (bound, search.first_refusal.take()) {
        (Some(bound), refusal) => Trust::Cut {
            bound,
            examined: search.steps,
            refusal,
        },
        (None, Some(refusal)) => Trust::Refused {
            refusal,
            examined: search.steps,
        },
        (None, None) => Trust::NoPathToAnyAnchor {
            examined: search.steps,
        },
    }
}

/// The certificates of `others` that some chain of issuer names asks for, in `others`' order: each
/// whose subject is the target's issuer, or an indirect CRL issuer in `material`, or the issuer of
/// one already chosen, followed for as many levels as a path may hold.
///
/// Section 6.1 leaves how a path is built to the implementation, and a certificate no such chain
/// names can be placed on no path the search would try, nor on the path of an indirect CRL's
/// issuer ([`Search::crl_signers`]). So choosing these before [`MAX_CANDIDATES`] is applied loses
/// no path, and a file that lists unrelated certificates first does not push the issuer out of the
/// bound (review 2499's G10, ADR 6054). Names compared by their bytes, as the search compares them.
fn issuers_by_name<'p, 'c: 'p>(
    target: &'p Certificate<'c>,
    others: &'p [Certificate<'c>],
    material: &Material<'c>,
) -> Vec<&'p Certificate<'c>> {
    let mut asked: std::collections::HashSet<&'c [u8]> = std::iter::once(target.issuer)
        .chain(indirect_list_issuers(material))
        .collect();
    let mut chosen = vec![false; others.len()];
    // Each level chooses the certificates whose subject the previous one asked for and asks for
    // their issuers; a path holds at most `MAX_PATH_LENGTH` certificates, the target among them.
    for _ in 1..MAX_PATH_LENGTH {
        let mut next = std::collections::HashSet::new();
        for (certificate, taken) in others.iter().zip(chosen.iter_mut()) {
            if !*taken && asked.contains(certificate.subject) {
                *taken = true;
                next.insert(certificate.issuer);
            }
        }
        if next.is_empty() {
            break;
        }
        asked = next;
    }
    others
        .iter()
        .zip(&chosen)
        .filter_map(|(certificate, taken)| taken.then_some(certificate))
        .collect()
}

/// The issuers of `material`'s indirect CRLs (RFC 5280 section 5.2.5's `indirectCRL`).
fn indirect_list_issuers<'m, 'c>(
    material: &'m Material<'c>,
) -> impl Iterator<Item = &'c [u8]> + 'm {
    material.lists.iter().filter_map(|list| {
        list.scope()
            .ok()
            .flatten()
            .filter(|scope| scope.indirect)
            .map(|_| list.issuer)
    })
}

/// For each candidate, by position, the fewest further certificates a path needs above it before
/// its top is issued by one of `anchors`: none where an anchor's name is its issuer, and otherwise
/// one more than the nearest candidate bearing its issuer's name as subject. `None` where no chain
/// of names reaches an anchor within [`MAX_PATH_LENGTH`].
///
/// Names alone, without section 6.1's "MUST NOT appear more than once" and without any signature,
/// so the figure is never larger than a real path's: a candidate it rules out could close no path
/// the walk would accept, and the search prunes on it without losing one (review 2499's G01,
/// ADR 6005). Relaxed once per possible path length, each pass over the candidates' pairs.
fn reach(candidates: &[&Certificate<'_>], anchors: &TrustAnchors<'_>) -> Vec<Option<usize>> {
    let mut reach: Vec<Option<usize>> = candidates
        .iter()
        .map(|candidate| {
            anchors
                .anchors()
                .iter()
                .any(|anchor| anchor.name == candidate.issuer)
                .then_some(0)
        })
        .collect();
    for _ in 0..MAX_PATH_LENGTH {
        let before = reach.clone();
        for (candidate, more) in candidates.iter().zip(reach.iter_mut()) {
            let above = candidates
                .iter()
                .zip(&before)
                .filter(|(issuer, _)| issuer.subject == candidate.issuer)
                .filter_map(|(_, known)| *known)
                .min()
                .map(|nearest| nearest.saturating_add(1));
            *more = match (*more, above) {
                (Some(held), Some(found)) => Some(held.min(found)),
                (held, found) => held.or(found),
            };
        }
        if reach == before {
            break;
        }
    }
    reach
}

/// The depth-first walk from the target certificate up towards an anchor.
///
/// Two lifetimes: `'c` is the buffer the certificates were read out of and `'p` the borrow of the
/// slice holding them, which outlives nothing and is what lets a caller keep its certificates in a
/// local.
struct Search<'s, 'p, 'c: 'p> {
    /// The certificates [`issuers_by_name`] chose, at most [`MAX_CANDIDATES`] of them.
    candidates: &'s [&'p Certificate<'c>],
    /// For each of [`Self::candidates`], by position, how many more certificates a path needs
    /// above it before its top is issued by an anchor, or `None` where no chain of names reaches
    /// one ([`reach`]).
    reach: Vec<Option<usize>>,
    anchors: &'p TrustAnchors<'c>,
    material: &'p Material<'c>,
    at: Instant,
    /// What the caller will use the target's key for — RFC 5280 section 4.2.1.12's question.
    purpose: Purpose,
    /// Section 6.1.1's policy and name inputs.
    inputs: PathInputs,
    /// The target certificate's `tbsCertificate`, which is how the walk tells it from the rest.
    ///
    /// Compared by the bytes each certificate occupies, the same identity the path's own
    /// no-duplicates rule uses.
    target: &'c [u8],
    steps: usize,
    /// How many candidates the search has placed on prospective paths, bounded by [`MAX_STEPS`]
    /// apart from [`Self::steps`].
    placed: usize,
    /// Whether [`MAX_STEPS`] ended the search with work left, which [`Trust::Cut`] reports.
    stopped: bool,
    /// The first refusal any prospective path produced.
    ///
    /// The first rather than the last, and the distinction is worth the field name: a search that
    /// tried several paths refused each for its own reason, and reporting the newest would make
    /// the answer depend on the order the file happened to list its certificates in.
    first_refusal: Option<PathRefusal>,
    /// What section 6.1.3 (a)(3) answered over the path that validated.
    ///
    /// Written by [`Self::walk`] on the one path that passes, so a prospective path that was
    /// refused for some other reason leaves nothing behind here.
    revocation: Revocation,
    /// What it answered about each certificate of that path, written as [`Self::revocation`] is.
    each: Vec<Revocation>,
    /// The issue instant of the instance that decided the target's status on the path that
    /// validated, written as [`Self::revocation`] is.
    revocation_issued: Option<Instant>,
    /// The delegated responders of the material's responses about the path that validated,
    /// written as [`Self::revocation`] is.
    responders: Vec<Responder>,
    /// Section 6.1.6's policy output over the path that validated, written as [`Self::revocation`]
    /// is.
    policies: Policies,
    /// Where the certificates on the path that validated whose status is not good name more of
    /// it, written as [`Self::revocation`] is.
    wanted: Vec<revocation::wanted::Wanted>,
    /// Whether the indirect CRL issuers of the material are validated for each prospective path
    /// ([`Self::crl_signers`]) — false inside that validation, which is what bounds its recursion.
    crl_signers_wanted: bool,
}

impl<'p, 'c: 'p> Search<'_, 'p, 'c> {
    /// Whether [`MAX_STEPS`] is spent, either count; marks the search as stopped where it is.
    fn spent(&mut self) -> bool {
        let spent = self.steps >= MAX_STEPS || self.placed >= MAX_STEPS;
        self.stopped |= spent;
        spent
    }

    /// The first extension of `path` that reaches an anchor and validates, target first.
    ///
    /// `path` is ordered target-first, and the copy returned is the one it was at the moment it
    /// validated — the recursion unwinds on its way out, so reading `path` afterwards would give
    /// the target alone. The walk is bounded by [`MAX_PATH_LENGTH`] on the way down and by
    /// [`MAX_STEPS`] across the whole search, so a file carrying sixty-four mutually-issuing
    /// certificates cannot make this run long.
    fn extend(&mut self, path: &mut Vec<&'p Certificate<'c>>) -> Option<Vec<&'p Certificate<'c>>> {
        if path.len() > MAX_PATH_LENGTH || self.spent() {
            return None;
        }
        let &top = path.last()?;
        // An anchor whose name is this certificate's issuer closes the path: section 6.1's
        // condition (b), "certificate 1 is issued by the trust anchor".
        for anchor in self.anchors.anchors() {
            if anchor.name != top.issuer {
                continue;
            }
            match self.walk(anchor, path) {
                Ok(()) => return Some(path.clone()),
                Err(refusal) => self.remember(refusal),
            }
        }
        if path.len() >= MAX_PATH_LENGTH {
            return None;
        }
        let candidates = self.candidates;
        for (position, &candidate) in candidates.iter().enumerate() {
            if candidate.subject != top.issuer {
                continue;
            }
            // A candidate whose names lead to no anchor within the path's remaining length can
            // close no path, so it is not placed: the walk below would never run above it.
            let reach = self.reach.get(position).copied().flatten();
            if reach.is_none_or(|more| {
                path.len().saturating_add(1).saturating_add(more) > MAX_PATH_LENGTH
            }) {
                continue;
            }
            // "A certificate MUST NOT appear more than once in a prospective certification path."
            // Compared by the bytes each certificate occupies, which is what identity means for a
            // value read out of one buffer.
            if path.iter().any(|held| held.tbs == candidate.tbs) {
                continue;
            }
            if self.spent() {
                return None;
            }
            // One certificate placed on a prospective path, counted whether or not a walk ever
            // runs above it: a search no anchor's name closes is bounded by this count alone.
            self.placed = self.placed.saturating_add(1);
            path.push(candidate);
            let found = self.extend(path);
            path.pop();
            if found.is_some() {
                return found;
            }
            if self.spent() {
                return None;
            }
        }
        None
    }

    /// The issuers of the material's indirect CRLs whose certification paths validate to `anchor`
    /// — RFC 5280 section 6.3.3 (f): "Obtain and validate the certification path for the issuer of
    /// the complete CRL. The trust anchor for the certification path MUST be the same as the trust
    /// anchor used to validate the target certificate."
    ///
    /// The anchor itself where it bears the list issuer's name; otherwise each certificate the
    /// document carries under that name, validated by section 6.1 to `anchor` alone with no
    /// policy or name inputs and no purpose, and taken only where its own status came out
    /// [`Revocation::Good`]: a path of which (a)(3) was not established has not been validated.
    /// That inner validation asks for no indirect issuers of its own, so an indirect list never
    /// vouches for its own issuer's certificate and the recursion is one level deep; its steps
    /// count against this search's [`MAX_STEPS`]. A material without an indirect list costs one
    /// pass over its lists.
    fn crl_signers(&mut self, anchor: &TrustAnchor<'c>) -> Vec<CrlSigner<'c>> {
        let mut signers: Vec<CrlSigner<'c>> = Vec::new();
        if !self.crl_signers_wanted {
            return signers;
        }
        let issuers = indirect_list_issuers(self.material);
        let mut asked: Vec<&'c [u8]> = Vec::new();
        for name in issuers {
            if asked.contains(&name) {
                continue;
            }
            asked.push(name);
            if anchor.name == name {
                signers.push(CrlSigner {
                    name,
                    key: anchor.key,
                    key_usage: anchor.key_usage,
                });
                continue;
            }
            let mut only = TrustAnchors::none();
            only.push(*anchor);
            for &candidate in self.candidates.iter().filter(|held| held.subject == name) {
                let mut inner = Search {
                    candidates: self.candidates,
                    reach: reach(self.candidates, &only),
                    anchors: &only,
                    material: self.material,
                    at: self.at,
                    purpose: Purpose::Unstated,
                    inputs: PathInputs {
                        revocation_issuance: self.inputs.revocation_issuance,
                        ..PathInputs::default()
                    },
                    target: candidate.tbs,
                    steps: self.steps,
                    placed: self.placed,
                    stopped: false,
                    first_refusal: None,
                    revocation: Revocation::NotChecked,
                    revocation_issued: None,
                    each: Vec::new(),
                    responders: Vec::new(),
                    policies: Policies::default(),
                    wanted: Vec::new(),
                    crl_signers_wanted: false,
                };
                let validated = inner.extend(&mut vec![candidate]).is_some();
                self.steps = inner.steps;
                self.placed = inner.placed;
                self.stopped |= inner.stopped;
                if validated && matches!(inner.revocation, Revocation::Good { .. }) {
                    signers.push(CrlSigner {
                        name,
                        key: candidate.public_key,
                        key_usage: candidate.extensions.key_usage,
                    });
                    break;
                }
            }
        }
        signers
    }

    /// Keeps the first refusal and discards the rest, for the reason the field documents.
    fn remember(&mut self, refusal: PathRefusal) {
        if self.first_refusal.is_none() {
            self.first_refusal = Some(refusal);
        }
    }

    /// RFC 5280 section 6.1.2 to 6.1.5 over one prospective path, anchor first.
    fn walk(
        &mut self,
        anchor: &TrustAnchor<'c>,
        path: &[&Certificate<'_>],
    ) -> Result<(), PathRefusal> {
        // Section 6.1.2: the state this reduced algorithm keeps. `working_issuer_name` (f) and
        // `working_public_key` (h) start at the anchor's; `max_path_length` (k) is "initialized to
        // n", which here is the bound this program imposes rather than a number off the file.
        let mut working_issuer_name = anchor.name;
        let mut working_public_key = anchor.key;
        // Three more pieces of the same issuer, for section 6.3.3 and RFC 6960 section 4.1.1: the
        // name with its header, the key's own octets, and whether the issuer's certificate limits
        // what its key may sign. All three start at the anchor's.
        let mut working_issuer_encoding = anchor.name_encoding;
        let mut working_issuer_key_bits = anchor.key_bits;
        let mut working_issuer_key_usage = anchor.key_usage;
        let mut max_path_length = MAX_PATH_LENGTH;
        let last = path.len().saturating_sub(1);
        let mut constraints = constrained::State::new(&self.inputs, path.len())?;
        let mut revocation = if self.material.is_empty() {
            Revocation::NotChecked
        } else {
            Revocation::Good {
                from: Evidence::CertificateRevocationList,
                covered: 0,
            }
        };
        let mut responders = Vec::new();
        let mut wanted = Vec::new();
        let mut target_issued = None;
        let mut each = Vec::new();
        let crl_signers = self.crl_signers(anchor);
        for (index, certificate) in path.iter().rev().enumerate() {
            // One certificate looked at, whether it passes or not: `examined` is the cost this
            // search paid, which is what a bound is about, rather than the number that passed.
            self.steps = self.steps.saturating_add(1);
            basic_processing(
                certificate,
                working_issuer_name,
                working_public_key,
                self.at,
                if certificate.tbs == self.target {
                    self.purpose
                } else {
                    Purpose::Unstated
                },
            )?;
            // (b) to (f): the names against the subtrees above, then the policy tree.
            constraints.certificate(certificate, index.saturating_add(1), path.len())?;
            // (a)(3). Asked of every certificate on the path rather than of the target alone,
            // which is what the step's position inside section 6.1.3's per-certificate loop makes
            // it: an intermediate whose own certificate was revoked invalidates everything under
            // it.
            let subject = Subject {
                issuer: certificate.issuer,
                serial_number: certificate.serial_number,
                issuer_name: working_issuer_encoding,
                issuer_key_bits: working_issuer_key_bits,
                issuer_key: working_public_key,
                issuer_key_usage: working_issuer_key_usage,
                position: last.saturating_sub(index),
                scope: Scope {
                    crl_signers: &crl_signers,
                    ..Scope::of(certificate)
                },
            };
            if self.material.is_empty() {
                // Nothing answered, so this certificate's status is wanted wherever it names one
                // (ADR 4197).
                wanted.extend(named(&subject, certificate, self.material));
            } else {
                let issuance = match self.inputs.target_revocation_issuance {
                    Some(target) if subject.position == 0 => target,
                    _ => self.inputs.revocation_issuance,
                };
                let (answer, issued) =
                    revocation::status_within_issued(&subject, self.material, self.at, issuance);
                if subject.position == 0 {
                    target_issued = issued;
                }
                if !matches!(answer, Revocation::Good { .. }) {
                    wanted.extend(named(&subject, certificate, self.material));
                }
                each.push(answer.clone());
                revocation = revocation::worst(revocation, answer);
                // ETSI TS 119 312 clause 9.5's responder keys. The authorisation is checked a
                // second time here rather than threaded out of the status decision, which keeps
                // `status_within` one answer; a path holds a handful of responses, so the cost is
                // that many signature verifications, and none of them is on the launch path.
                responders.extend(
                    revocation::delegated_responders(&subject, self.material)
                        .into_iter()
                        .map(|(delegate, algorithm)| Responder {
                            about: subject.position,
                            key: CertifiedKey::of(&delegate, Some(algorithm)),
                        }),
                );
            }
            if index < last {
                // Section 6.1.4 (a), (b) and (g) to (j), then (k) to (n).
                constraints.prepare(certificate, index.saturating_add(1))?;
                prepare_for_next(certificate, &mut max_path_length)?;
                working_issuer_name = certificate.subject;
                working_public_key = certificate.public_key;
                working_issuer_encoding = certificate.subject_encoding;
                working_issuer_key_bits = certificate.public_key_bits;
                working_issuer_key_usage = certificate.extensions.key_usage;
            }
        }
        // A path is covered only if every certificate on it was, which is why the count is written
        // once at the end rather than accumulated: `worst` keeps the *worst* answer, and the
        // number of certificates it covers is only meaningful when that answer is `Good`.
        if let Revocation::Good { from, .. } = revocation {
            revocation = Revocation::Good {
                from,
                covered: path.len(),
            };
        }
        // Section 6.1.5 (a), (b) and (g), and its success condition. (c) to (e) assign the target's
        // key to the working key, which nothing after this reads.
        let target = path.first().ok_or(PathRefusal::IssuerNameDoesNotChain)?;
        self.policies = constraints.wrap_up(target, path.len(), &self.inputs)?;
        self.revocation = revocation;
        self.each = each;
        self.revocation_issued = target_issued;
        self.responders = responders;
        self.wanted = wanted;
        Ok(())
    }
}

/// Where a certificate whose status is not good names more of it, and where the signers of the
/// indirect lists `material` holds for it publish their certificates, where anything does.
fn named(
    subject: &Subject<'_>,
    certificate: &Certificate<'_>,
    material: &Material<'_>,
) -> Option<revocation::wanted::Wanted> {
    let mut wanted = revocation::wanted::of(subject, certificate);
    wanted.certificates = revocation::wanted::crl_signers(subject, material);
    Some(wanted).filter(|wanted| !wanted.is_empty())
}

/// RFC 5280 section 6.1.3 (a) for one certificate, plus section 4.2's rule about critical
/// extensions, which section 6.1.3 (o) and 6.1.5 (f) each restate for their own step.
fn basic_processing(
    certificate: &Certificate<'_>,
    working_issuer_name: &[u8],
    working_public_key: PublicKey<'_>,
    at: Instant,
    purpose: Purpose,
) -> Result<(), PathRefusal> {
    if certificate.indefinite_lengths {
        return Err(PathRefusal::NotDerEncoded);
    }
    if certificate.extensions.truncated {
        return Err(PathRefusal::ExtensionsUnread);
    }
    // Section 4.2.1.12's extension, processed where the caller stated what the key is for and
    // unrecognised where it did not. The order matters: a stated purpose *recognises* the
    // extension, so this has to run before the refusal below can name it.
    if let Some(wanted) = purpose.key_purpose() {
        if let Some(stated) = certificate.extensions.extended_key_usage {
            if !x509::indicates_purpose(stated, wanted) {
                return Err(PathRefusal::PurposeNotIndicated);
            }
        } else {
            // "Certificate using applications MAY require that the extended key usage extension be
            // present and that a particular purpose be indicated." RFC 3161 section 2.3 does
            // require it — "[t]he corresponding certificate MUST contain … id-kp-timeStamping" —
            // so an absent extension is a refusal rather than a permission.
            return Err(PathRefusal::PurposeNotIndicated);
        }
    }
    // Section 4.2.1.3's extension, for the target alone and only where the purpose asks.
    if let Some(usage) = certificate.extensions.key_usage
        && !purpose.admits(usage)
    {
        return Err(PathRefusal::KeyUsageForbidsDocumentSigning);
    }
    if purpose == Purpose::DocumentSigning
        && certificate
            .extensions
            .extended_key_usage
            .is_some_and(names_only_other_purposes)
    {
        return Err(PathRefusal::ExtendedKeyUsageForbidsDocumentSigning);
    }
    if let Some(oid) = certificate.extensions.unrecognised_critical {
        // A critical `extKeyUsage` this call recognised is not unrecognised, and `x509` records it
        // in both places precisely so that the decision can be made here.
        if !(purpose.key_purpose().is_some() && oid == x509::EXTENDED_KEY_USAGE_OID) {
            return Err(PathRefusal::UnrecognisedCriticalExtension(
                x509::dotted(oid).unwrap_or_else(|| "an unreadable object identifier".to_owned()),
            ));
        }
    }
    // (a)(4), before the arithmetic, and by its own name: see `IssuerNameDoesNotChain` for why
    // this cannot fire on a path this module built and is checked regardless.
    if certificate.issuer != working_issuer_name {
        return Err(PathRefusal::IssuerNameDoesNotChain);
    }
    // (a)(2).
    let Some(validity) = certificate.validity else {
        return Err(PathRefusal::ValidityUnreadable);
    };
    if !validity.includes(at) {
        return Err(PathRefusal::NotCurrent);
    }
    // (a)(1).
    if !verify_certificate(certificate, working_public_key)? {
        return Err(PathRefusal::SignatureNotUnderIssuersKey);
    }
    // (a)(3), revocation, is asked by the caller as soon as this returns, because its answer is a
    // `Revocation` carried with the path rather than a refusal of it.
    Ok(())
}

/// RFC 5280 section 6.1.4's steps (k), (l), (m) and (n) — the ones that decide whether a
/// certificate may sign the next one.
fn prepare_for_next(
    certificate: &Certificate<'_>,
    max_path_length: &mut usize,
) -> Result<(), PathRefusal> {
    // (k). "If certificate i is a version 3 certificate, verify that the basicConstraints
    // extension is present and that cA is set to TRUE. (If certificate i is a version 1 or version
    // 2 certificate, then the application MUST either verify that certificate i is a CA
    // certificate through out-of-band means or reject the certificate. Conforming implementations
    // may choose to reject all version 1 and version 2 intermediate certificates.)" This program
    // has no out-of-band means, so it takes the permission the parenthesis grants.
    if certificate.version < 3 {
        return Err(PathRefusal::NotACertificationAuthority);
    }
    if !certificate
        .extensions
        .basic_constraints
        .is_some_and(|constraints| constraints.ca)
    {
        return Err(PathRefusal::NotACertificationAuthority);
    }
    // (l). Self-issued certificates are not counted, which is section 6.1's own rule: "These
    // self-issued certificates are not counted when evaluating path length or name constraints."
    if certificate.subject != certificate.issuer {
        if *max_path_length == 0 {
            return Err(PathRefusal::PathLengthExceeded);
        }
        *max_path_length = max_path_length.saturating_sub(1);
    }
    // (m).
    if let Some(constraints) = certificate.extensions.basic_constraints
        && let Some(stated) = constraints.path_len
    {
        let stated = usize::try_from(stated).unwrap_or(usize::MAX);
        if stated < *max_path_length {
            *max_path_length = stated;
        }
    }
    // (n).
    if certificate
        .extensions
        .key_usage
        .is_some_and(|usage| !usage.key_cert_sign())
    {
        return Err(PathRefusal::KeyUsageForbidsCertificateSigning);
    }
    Ok(())
}

/// RFC 5280 section 6.1.3 (a)(1): "\[t]he signature on the certificate can be verified using" the
/// working public key algorithm, the working public key and its parameters — which travel together
/// here as the [`PublicKey`] the certificate above this one carried.
///
/// Section 4.1.1.3 says what is signed — the `signatureValue` is "generated upon the ASN.1 DER
/// encoded tbsCertificate" — so [`Certificate::tbs`] is the message and no re-encoding happens
/// anywhere on this path. The arithmetic is `certificate_signature::verify`, which a CRL and an OCSP
/// response reach for the same three fields.
fn verify_certificate(
    certificate: &Certificate<'_>,
    key: PublicKey<'_>,
) -> Result<bool, PathRefusal> {
    crate::certificate_signature::verify(
        certificate.tbs,
        certificate.signature_algorithm,
        certificate.signature_parameters,
        certificate.signature,
        key,
    )
    .map_err(PathRefusal::AlgorithmNotVerifiable)
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod pkits;
