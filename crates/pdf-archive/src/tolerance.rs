//! Where the rest of the PDF world tolerates what a failed requirement reports.
//!
//! **This is evidence about the ecosystem, and it is never a reading of the standard.** A finding
//! that carries a [`Tolerance`] is still a finding: its requirement is still
//! [`crate::Outcome::Failed`], and [`crate::Report::verdict`] still answers
//! [`crate::Verdict::Fails`]. What the annotation adds is the other fact a caller needs to triage a
//! failure — that a later edition of the base standard admits what ISO 19005 forbids here, that
//! assistive technology presents it, or that another validator passes it — so that a strict
//! verdict and a file that every reader opens can be told apart without weakening the verdict.
//!
//! The owner's amended answer to `doc/questions/Q2355` (`A2355`) rules out the other shape, a
//! `Warning` outcome: a published `shall` is a failure until an erratum
//! ([`crate::Judgement::amended_by`]) or a clarification ([`crate::Judgement::clarified_by`],
//! [`crate::Outcome::OutsideValidation`]) says otherwise, and evidence that the ecosystem
//! disagrees is neither (`CLAUDE.md` principle 5). ADR 7509 argues the shape.
//!
//! # Who sets it, and on what
//!
//! **The check that decides the departure**, through [`crate::Findings::record_tolerated`], with
//! a constant from this module that names its evidence. It is never inferred from another tool's
//! output at run time, and it is attached to the one arm of a check whose departure the evidence
//! is about, not to the row: a row whose other arms report malformed bytes keeps those findings
//! unannotated. **An unannotated failure is not thereby "hard breakage"**: it is a failure for
//! which no tolerance has been argued, and only the arms argued in an ADR carry one.

use crate::finding::Finding;

/// One fact about the PDF world that tolerates what a finding reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    /// A standard of the PDF family, other than the one the verdict is about, admits it — the
    /// clause, as cited.
    Standard(&'static str),
    /// Assistive technology presents the content regardless — what was observed, and where it is
    /// recorded.
    AssistiveTechnology(&'static str),
    /// Another validator passes it.
    Validator {
        /// The validator, as it names itself.
        name: &'static str,
        /// Why it passes, and where that is recorded.
        because: &'static str,
    },
}

impl Evidence {
    /// A stable word for the kind of evidence, for the report's machine-readable form.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Standard(_) => "standard",
            Self::AssistiveTechnology(_) => "assistive-technology",
            Self::Validator { .. } => "validator",
        }
    }

    /// The evidence in one phrase a person reads.
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            Self::Standard(clause) => (*clause).to_owned(),
            Self::AssistiveTechnology(observed) => format!("assistive technology: {observed}"),
            Self::Validator { name, because } => format!("{name} passes it: {because}"),
        }
    }
}

/// The ecosystem's tolerance of one finding's departure, with its evidence and its argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tolerance {
    /// What is tolerated, in one sentence of this crate's own words.
    pub tolerated: &'static str,
    /// The facts that tolerate it, each one evidence about the ecosystem.
    pub evidence: &'static [Evidence],
    /// The record that argued the annotation onto this arm of the check.
    pub argued_in: &'static str,
}

/// What ISO 32000-2 asks of every CMS signature value, and what veraPDF checks of Annex B.1.
///
/// Every signing scheme the RFC 2315 arm reports shares these two facts; a scheme that a table of
/// the base standard names adds its row.
const ANY_SCHEME: [Evidence; 2] = [
    Evidence::Standard(
        "ISO 32000-2:2020 12.8.3.3.1: the CMS object conforms to RFC 5652, whose \
         signatureAlgorithm admits any signature scheme",
    ),
    Evidence::Validator {
        name: "veraPDF",
        because: "it does not check ISO 19005-2 Annex B.1's PKCS #7 sentence \
                  (doc/questions/Q2355)",
    },
];

/// The sentence every signing-scheme tolerance shares.
const NOT_A_DIGEST_ENCRYPTION: &str = "a signature scheme RFC 2315 sections 6.4 and 9.4 do not \
     admit, where RFC 5652 and PDF 2.0's signatures do";

/// The RFC 2315 arm's tolerance of a DSA signer: ISO 32000-1, the base standard of PDF/A-2
/// itself, names DSA under `adbe.pkcs7.detached`.
pub const DSA_SIGNER: Tolerance = Tolerance {
    tolerated: NOT_A_DIGEST_ENCRYPTION,
    evidence: &[
        Evidence::Standard(
            "ISO 32000-1:2008 Table 257 and ISO 32000-2:2020 Table 260: DSA under \
             adbe.pkcs7.detached (PDF 1.6)",
        ),
        ANY_SCHEME[0],
        ANY_SCHEME[1],
    ],
    argued_in: "ADR 7509",
};

/// The RFC 2315 arm's tolerance of an ECDSA signer.
pub const ECDSA_SIGNER: Tolerance = Tolerance {
    tolerated: NOT_A_DIGEST_ENCRYPTION,
    evidence: &[
        Evidence::Standard("ISO 32000-2:2020 Table 260: ECDSA under adbe.pkcs7.detached (PDF 2.0)"),
        ANY_SCHEME[0],
        ANY_SCHEME[1],
    ],
    argued_in: "ADR 7509",
};

/// The RFC 2315 arm's tolerance of an `EdDSA` signer.
pub const EDDSA_SIGNER: Tolerance = Tolerance {
    tolerated: NOT_A_DIGEST_ENCRYPTION,
    evidence: &[
        Evidence::Standard(
            "ISO/TS 32002:2022 Table 2: EdDSA added to ISO 32000-2:2020 Table 260 (PDF 2.x)",
        ),
        ANY_SCHEME[0],
        ANY_SCHEME[1],
    ],
    argued_in: "ADR 7509",
};

/// The RFC 2315 arm's tolerance of an RSASSA-PSS signer, which no algorithm table names.
pub const RSASSA_PSS_SIGNER: Tolerance = Tolerance {
    tolerated: NOT_A_DIGEST_ENCRYPTION,
    evidence: &ANY_SCHEME,
    argued_in: "ADR 7509",
};

/// veraPDF's part in every PKCS #7 tolerance: it does not read the sentence the row reads.
const VERAPDF_ON_THE_ANNEX: Evidence = ANY_SCHEME[1];

/// RFC 5652's version 2 attribute certificate among `certificates`: both base standards say the
/// object should carry the signer's attribute certificates (ADR 7566).
pub const ATTRIBUTE_CERTIFICATE: Tolerance = Tolerance {
    tolerated: "an attribute certificate among the certificates, RFC 5652's v2AttrCert [2] \
                choice, which RFC 2315 section 6.5 does not admit",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-1:2008 12.8.3.3.1, the base standard of PDF/A-2: the PKCS #7 object should \
             carry RFC 3281 attribute certificates associated with the signer certificate \
             (PDF 1.7)",
        ),
        Evidence::Standard(
            "ISO 32000-2:2020 12.8.3.3.1: the same of RFC 5755 attribute certificates, in a CMS \
             object conforming to RFC 5652",
        ),
        VERAPDF_ON_THE_ANNEX,
    ],
    argued_in: "ADR 7566",
};

/// RFC 5652's `other [3]` certificate format among `certificates`.
pub const OTHER_CERTIFICATE_FORMAT: Tolerance = Tolerance {
    tolerated: "a certificate of RFC 5652's other [3] format, which RFC 2315 section 6.5 does not \
                admit",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-2:2020 12.8.3.3.1: the CMS object conforms to RFC 5652, whose section \
             10.2.2 admits any other certificate format",
        ),
        VERAPDF_ON_THE_ANNEX,
    ],
    argued_in: "ADR 7566",
};

/// RFC 5652's `other [1]` revocation information among `crls`.
pub const OTHER_REVOCATION_INFORMATION: Tolerance = Tolerance {
    tolerated: "revocation information of RFC 5652's other [1] format, which RFC 2315 section 6.1 \
                does not admit",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-2:2020 12.8.3.3.1: the CMS object conforms to RFC 5652, whose section \
             10.2.1 admits any other revocation information format, OCSP responses its example",
        ),
        VERAPDF_ON_THE_ANNEX,
    ],
    argued_in: "ADR 7566",
};

/// A signer named by `subjectKeyIdentifier` under `SignerInfo` version 3.
pub const SUBJECT_KEY_IDENTIFIER: Tolerance = Tolerance {
    tolerated: "a signer named by its subjectKeyIdentifier under SignerInfo version 3, which RFC \
                2315 section 9.2 does not admit",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-2:2020 12.8.3.3.1: the CMS object conforms to RFC 5652, whose section 5.3 \
             has every implementation accept a signer named by subjectKeyIdentifier",
        ),
        VERAPDF_ON_THE_ANNEX,
    ],
    argued_in: "ADR 7566",
};

/// `SignedData` version 3, 4 or 5, where it is the version RFC 5652 assigns to what the value
/// holds.
pub const SIGNED_DATA_VERSION: Tolerance = Tolerance {
    tolerated: "a SignedData version other than 1, where it is the one RFC 5652 section 5.1 \
                assigns, which RFC 2315 section 9.1 does not admit",
    evidence: &[
        Evidence::Standard(
            "ISO 32000-2:2020 12.8.3.3.1: the CMS object conforms to RFC 5652, whose section 5.1 \
             assigns versions 3, 4 and 5 by what the object holds",
        ),
        VERAPDF_ON_THE_ANNEX,
    ],
    argued_in: "ADR 7566",
};

/// Whether every one of `places` carries a tolerance and `total` says they are all there were.
///
/// A list that is a prefix answers `false`: a place past the bound was never kept, so whether it
/// was tolerated is not known, and the answer that cannot be wrong in the tolerant direction is
/// that the failure as a whole is not.
#[must_use]
pub fn wholly_tolerated(places: &[Finding], total: usize) -> bool {
    !places.is_empty()
        && total == places.len()
        && places.iter().all(|finding| finding.tolerated.is_some())
}
