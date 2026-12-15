//! ISO 19005-2 Annex B.1's sentence that the signature value is a PKCS #7 object conforming to
//! the specification the annex names, which is RFC 2315 (PKCS #7 version 1.5), read against that
//! document's own grammar.
//!
//! # Why this is not `pdf_signature::cms`
//!
//! `pdf_signature::cms` reads RFC 5652's `SignedData`, the object a PDF processor verifies, and
//! it reads it by shape so that a signature with an absent optional member still verifies. RFC
//! 5652 is RFC 2315's successor and admits more, so a value that parses there may still not be
//! the object the annex names. ADR 7037 argues the comparison member by member; what RFC 2315
//! forbids that the later object permits, and what this module therefore reports, is:
//!
//! - **versions**: RFC 2315 section 9.1 requires `SignedData`'s version to be 1 for that version
//!   of the document, and section 9.2 the same of `SignerInfo`'s; RFC 5652 admits 1, 3,
//!   4 and 5, and 1 and 3;
//! - **the signer's identifier**: section 9.2 names the signer by `issuerAndSerialNumber` alone,
//!   where RFC 5652 adds the `subjectKeyIdentifier [0]` choice;
//! - **certificates and revocation lists**: section 6.5's choice is an X.509 `Certificate` or
//!   an `extendedCertificate [0]`, and section 6.1's set holds `CertificateRevocationList`s only,
//!   where RFC 5652 adds attribute certificates, `other` certificate formats and `other`
//!   revocation information;
//! - **the encapsulated content**: section 7's `content [0] EXPLICIT ANY DEFINED BY
//!   contentType` holds the value of the type itself, which section 8 makes an `OCTET STRING`
//!   for `data` and sections 9 to 13 make a `SEQUENCE` for the other five, where RFC 5652's
//!   `eContent` is always an `OCTET STRING`;
//! - **the signing algorithm**: section 9.4 makes the `encryptedDigest` the BER encoding of a
//!   `DigestInfo` encrypted with the signer's private key, and section 6.4
//!   names the algorithm a digest-encryption algorithm with encryption and decryption operations,
//!   where RFC 5652's `signatureAlgorithm` admits any signature scheme.
//!
//! RFC 2315 is cited by section and paraphrased, never quoted (`doc/third-party-data.md`).
//!
//! **Where the PDF world tolerates a departure, the finding says so and still fails** (ADRs 7509
//! and 7566). The signing algorithm, the version 2 attribute certificate, the `other` certificate
//! and revocation formats and the signer named by its key identifier carry a tolerance where the
//! value is RFC 5652's own object, which ISO 32000-2 12.8.3.3.1 names: the versions RFC 5652
//! sections 5.1 and 5.3 assign to what it holds. A version 1 attribute certificate, which RFC 5652
//! calls obsolete, and encapsulated content of a type other than data, which ISO 32000's two
//! sub-filters forbid, carry none.
//!
//! Two of RFC 2315's own requirements are checked beside them though RFC 5652 states them too,
//! because the row asks for conformance to RFC 2315 and not for its difference from RFC 5652:
//! section 9.2's `authenticatedAttributes` present whenever the content signed is not `data`,
//! holding the content-type and message-digest attributes; and section 3's definition of an
//! `Attribute` as a type with one or more values.
//!
//! What is not judged here, each for its reason: DER, and the count of signers and the signer's
//! certificate, are the annex's other sentence, which `signatures/signature-is-a-single-signer-cms-object`
//! reports; the message digest's *value*, and the `DigestInfo` an RSA signature decrypts to, need
//! the signed bytes and the key, which `pdf_signature::verdict` reads; a content type RFC 2315 does
//! not define leaves its content's encoding undefined there, so its content is not judged; and an
//! algorithm identifier `pdf_signature::cms::SignatureAlgorithm` does not recognise is not called a
//! signature scheme it might not be.

use pdf_signature::cms::{ID_CONTENT_TYPE, ID_MESSAGE_DIGEST, SignatureAlgorithm};
use pdf_signature::der::{DerError, INTEGER, OCTET_STRING, Reader, SEQUENCE, SET, Value};

use crate::tolerance::{self, Tolerance};

/// RFC 2315 section 14's `pkcs-7` arc, `1.2.840.113549.1.7`, as encoded object-identifier octets.
const PKCS_7: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07];

/// Section 14's `data`, `{ pkcs-7 1 }`.
const DATA: u8 = 1;
/// Section 14's `signedData`, `{ pkcs-7 2 }`.
const SIGNED_DATA: u8 = 2;
/// Section 14's last content type, `encryptedData`, `{ pkcs-7 6 }`.
const ENCRYPTED_DATA: u8 = 6;

/// The identifier octet of a constructed `[0]`, which is how an `IMPLICIT` tag over a `SET OF`
/// or an `EXPLICIT` one is written.
const CONTEXT_0: u8 = 0xA0;
/// The identifier octet of a constructed `[1]`.
const CONTEXT_1: u8 = 0xA1;

/// How a step of the reading departs from RFC 2315.
type Verdict<T = ()> = Result<T, Departure>;

/// One way the value departs from RFC 2315: the sentence a report shows, and where the PDF world
/// tolerates it (`crate::tolerance`, ADR 7509).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Departure {
    /// The sentence a report shows.
    pub(super) what: String,
    /// The ecosystem's tolerance, set by the arms ADRs 7509 and 7566 argued: the signing algorithm,
    /// and RFC 5652's additions where the value is that document's own form.
    pub(super) tolerated: Option<Tolerance>,
}

impl From<String> for Departure {
    fn from(what: String) -> Self {
        Self {
            what,
            tolerated: None,
        }
    }
}

/// The first way `contents` departs from RFC 2315's `ContentInfo` of type `signedData`, or `None`
/// where it is that object as far as its grammar goes.
///
/// **A tolerated departure is returned only where every departure found is tolerated.** A tolerated
/// arm is read where its member falls and held ([`Held`]) until every member of every signer has
/// been read, so a value that is malformed past it is reported for the malformation, unannotated,
/// and never shelters it under the tolerance.
pub(super) fn pkcs7_departure(contents: &[u8]) -> Option<Departure> {
    content_info(contents).err()
}

/// Which of section 14's six content types `oid` is, by its last arc, or `None` for an identifier
/// RFC 2315 does not define.
fn pkcs7_type(oid: &[u8]) -> Option<u8> {
    match oid.strip_prefix(PKCS_7) {
        Some(&[arc]) if (DATA..=ENCRYPTED_DATA).contains(&arc) => Some(arc),
        _ => None,
    }
}

fn unreadable(error: DerError) -> Departure {
    Departure::from(format!(
        "the signature value is not readable as ASN.1: {error}"
    ))
}

fn fail<T>(why: impl Into<String>) -> Verdict<T> {
    Err(Departure::from(why.into()))
}

fn next<'a>(members: &mut Reader<'a>) -> Verdict<Option<Value<'a>>> {
    members.next_value().map_err(unreadable)
}

fn children<'a>(value: &Value<'a>) -> Verdict<Reader<'a>> {
    value.children().map_err(unreadable)
}

/// The one value an `EXPLICIT` tag wraps, refused where it wraps none or more than one.
fn explicit<'a>(tagged: &Value<'a>, what: &str) -> Verdict<Value<'a>> {
    let mut inside = children(tagged)?;
    let Some(value) = next(&mut inside)? else {
        return fail(format!(
            "RFC 2315 section 7: {what}'s content [0] EXPLICIT holds no value"
        ));
    };
    if next(&mut inside)?.is_some() {
        return fail(format!(
            "RFC 2315 section 7: {what}'s content [0] EXPLICIT holds more than the one value \
             an explicit tag wraps"
        ));
    }
    Ok(value)
}

/// Section 7: the outer `ContentInfo`, whose content type is `signedData` and whose content is
/// therefore section 9.1's `SignedData`.
fn content_info(contents: &[u8]) -> Verdict {
    let mut reader = Reader::new(contents).map_err(unreadable)?;
    let Some(info) = next(&mut reader)? else {
        return fail("the signature value holds no ASN.1 object");
    };
    if info.identifier != SEQUENCE {
        return fail("RFC 2315 section 7: the signature value is not a ContentInfo SEQUENCE");
    }
    let mut members = children(&info)?;
    let Some(kind) = next(&mut members)?.and_then(|value| value.object_identifier()) else {
        return fail("RFC 2315 section 7: the ContentInfo does not begin with its contentType");
    };
    if pkcs7_type(kind) != Some(SIGNED_DATA) {
        return fail(
            "RFC 2315 section 7: the ContentInfo's contentType is not section 14's signedData",
        );
    }
    // Section 7 lets `content` be absent only where its value is supplied by other means, and a signature dictionary supplies a `SignedData` by no other means.
    let Some(content) = next(&mut members)?.filter(|value| value.identifier == CONTEXT_0) else {
        return fail(
            "RFC 2315 section 7: the ContentInfo of type signedData carries no content [0] \
             EXPLICIT, and a signature dictionary supplies the SignedData by no other means",
        );
    };
    if next(&mut members)?.is_some() {
        return fail(
            "RFC 2315 section 7: the ContentInfo holds a member after its content, and it \
             has two",
        );
    }
    signed_data(explicit(&content, "the ContentInfo")?)
}

/// Section 9.1's `SignedData`, read in its order: `version`, `digestAlgorithms`, `contentInfo`,
/// `certificates [0]`, `crls [1]`, `signerInfos`.
fn signed_data(signed: Value<'_>) -> Verdict {
    if signed.identifier != SEQUENCE {
        return fail("RFC 2315 section 9.1: the signed-data content is not a SignedData SEQUENCE");
    }
    let mut members = children(&signed)?;
    let stated = version(next(&mut members)?, "SignedData", "9.1", &[3, 4, 5])?;
    match next(&mut members)? {
        Some(set) if set.identifier == SET => {
            let mut algorithms = children(&set)?;
            while let Some(algorithm) = next(&mut algorithms)? {
                if algorithm_identifier(algorithm).is_none() {
                    return fail(
                        "RFC 2315 section 9.1: digestAlgorithms holds a member that is not a \
                         DigestAlgorithmIdentifier",
                    );
                }
            }
        }
        _ => {
            return fail(
                "RFC 2315 section 9.1: SignedData's second member is not digestAlgorithms, a SET \
                 OF DigestAlgorithmIdentifier",
            );
        }
    }
    let Some(inner) = next(&mut members)? else {
        return fail("RFC 2315 section 9.1: SignedData ends before its contentInfo");
    };
    let inner_type = inner_content_info(inner)?;
    let mut held = Held::default();
    let mut member = next(&mut members)?;
    if let Some(certificates) = member.filter(|value| value.identifier == CONTEXT_0) {
        certificate_set(certificates, &mut held)?;
        member = next(&mut members)?;
    }
    if let Some(crls) = member.filter(|value| value.identifier == CONTEXT_1) {
        revocation_lists(crls, &mut held)?;
        member = next(&mut members)?;
    }
    let Some(signer_infos) = member.filter(|value| value.identifier == SET) else {
        return fail(
            "RFC 2315 section 9.1: after contentInfo come only certificates [0], crls [1] and the \
             signerInfos SET, in that order, and the value holds something else there",
        );
    };
    if next(&mut members)?.is_some() {
        return fail(
            "RFC 2315 section 9.1: signerInfos is SignedData's last member, and the value holds \
             another after it",
        );
    }
    let mut infos = children(&signer_infos)?;
    let mut ordinal = 0_usize;
    while let Some(info) = next(&mut infos)? {
        ordinal = ordinal.saturating_add(1);
        signer_info(info, inner_type, ordinal, &mut held).map_err(|departure| Departure {
            what: format!("signer {ordinal}: {}", departure.what),
            ..departure
        })?;
    }
    held.verdict(stated, pkcs7_type(inner_type) == Some(DATA))
}

/// The tolerated departures a reading has found, held until it ends, and what RFC 5652 section
/// 5.1 assigns `SignedData`'s version by.
///
/// **RFC 5652's additions are tolerated only where the value is RFC 5652's own form** (ADR 7566):
/// the evidence for each is ISO 32000-2 12.8.3.3.1's sentence that the CMS object conforms to RFC
/// 5652, and a value that states RFC 2315's version 1 over a choice for which RFC 5652 section 5.1
/// assigns a later one is neither RFC's object. So an addition's tolerance stands or falls with
/// the version stated, which is read first and judged last.
#[derive(Default)]
struct Held {
    /// The first of RFC 5652's additions the reading met, tolerated: an attribute certificate,
    /// an `other` certificate or revocation format, or a signer named by its key identifier.
    addition: Option<Departure>,
    /// The first signing scheme section 9.4 does not admit, tolerated (ADR 7509).
    scheme: Option<Departure>,
    /// Whether a certificate or revocation entry is of the `other` type: section 5.1's version 5.
    other_format: bool,
    /// Whether a version 2 attribute certificate is among the certificates: its version 4.
    attribute_certificate: bool,
    /// Whether a `SignerInfo` states version 3: its version 3.
    signer_version_three: bool,
}

impl Held {
    /// Holds `departure`, an addition, where it is the first.
    fn addition(&mut self, departure: Departure) {
        self.addition.get_or_insert(departure);
    }

    /// The version RFC 5652 section 5.1 assigns to what was read, besides the content type.
    fn assigned_by_additions(&self) -> u8 {
        if self.other_format {
            5
        } else if self.attribute_certificate {
            4
        } else if self.signer_version_three {
            3
        } else {
            1
        }
    }

    /// The reading's answer, once every member has been read and none departed untolerated:
    /// `stated` is `SignedData`'s version, and `data` whether the content signed is of type data.
    fn verdict(self, stated: u8, data: bool) -> Verdict {
        let by_additions = self.assigned_by_additions();
        // Section 5.1 assigns 3 to an `eContentType` other than `id-data` where nothing later does.
        let assigned = if by_additions == 1 && !data {
            3
        } else {
            by_additions
        };
        if stated == assigned {
            let version = (stated != 1).then(|| Departure {
                what: format!(
                    "{}, the version RFC 5652 section 5.1 assigns to what the value holds",
                    version_text("SignedData", "9.1", stated)
                ),
                tolerated: Some(tolerance::SIGNED_DATA_VERSION),
            });
            // The cause before its consequence: an addition is what moved the version.
            return self
                .addition
                .or(version)
                .or(self.scheme)
                .map_or(Ok(()), Err);
        }
        if stated == 1 {
            return match self.addition {
                Some(addition) => fail(format!(
                    "{}; and SignedData states version 1, where RFC 5652 section 5.1 assigns \
                     {assigned} to a value holding it, so the value is neither RFC's object",
                    addition.what
                )),
                // RFC 2315's version over content of a type other than data, which is RFC
                // 2315's own form.
                None => self.scheme.map_or(Ok(()), Err),
            };
        }
        fail(format!(
            "{}, and RFC 5652 section 5.1 assigns {assigned} to what the value holds, so neither \
             RFC admits it",
            version_text("SignedData", "9.1", stated)
        ))
    }
}

/// The sentence a version other than 1 departs with.
fn version_text(structure: &str, section: &str, stated: u8) -> String {
    format!(
        "RFC 2315 section {section} requires {structure} version 1, and the value states {stated}"
    )
}

/// Section 6.9's `Version ::= INTEGER`, which sections 9.1 and 9.2 require to be 1, as the
/// version stated: 1, or one of `later`, the versions RFC 5652 assigns to its own forms, which the
/// caller judges once it has read what decides them (ADR 7566).
///
/// Section 9.1's note 2 lets an implementation *process* a version-0 value, PKCS #7 version
/// 1.4's, as version 1; the object is still the older document's, and the annex names version
/// 1.5, so a 0 is reported with that said (ADR 7037).
fn version(value: Option<Value<'_>>, structure: &str, section: &str, later: &[u8]) -> Verdict<u8> {
    let Some(value) = value.filter(|value| value.identifier == INTEGER) else {
        return fail(format!(
            "RFC 2315 section {section}: {structure} does not begin with its version"
        ));
    };
    match value.contents {
        [1] => Ok(1),
        [stated] if later.contains(stated) => Ok(*stated),
        [0] => fail(format!(
            "RFC 2315 section {section} requires {structure} version 1, and the value states 0, \
             PKCS #7 version 1.4's, which note 2 of section 9.1 lets a processor accept but which \
             is not the version the annex names"
        )),
        [octet] => fail(format!(
            "RFC 2315 section {section} requires {structure} version 1, and the value states {}",
            i8::from_be_bytes([*octet])
        )),
        other => fail(format!(
            "RFC 2315 section {section} requires {structure} version 1, and the value states an \
             integer of {} octets",
            other.len()
        )),
    }
}

/// X.509's `AlgorithmIdentifier ::= SEQUENCE { algorithm OBJECT IDENTIFIER, parameters ANY
/// OPTIONAL }`, the type RFC 2315 section 3 takes from there, as its identifier.
fn algorithm_identifier(value: Value<'_>) -> Option<&[u8]> {
    if value.identifier != SEQUENCE {
        return None;
    }
    let mut parts = value.children().ok()?;
    let algorithm = parts.next_value().ok()??.object_identifier()?;
    let _parameters = parts.next_value().ok()?;
    parts.next_value().ok()?.is_none().then_some(algorithm)
}

/// Section 9.1's `contentInfo`, the content signed, as its content type.
fn inner_content_info(inner: Value<'_>) -> Verdict<&[u8]> {
    if inner.identifier != SEQUENCE {
        return fail(
            "RFC 2315 section 9.1: SignedData's contentInfo is not a ContentInfo SEQUENCE",
        );
    }
    let mut parts = children(&inner)?;
    let Some(kind) = next(&mut parts)?.and_then(|value| value.object_identifier()) else {
        return fail(
            "RFC 2315 section 7: the signed ContentInfo does not begin with its contentType",
        );
    };
    let Some(content) = next(&mut parts)? else {
        // Section 7's note 3: the content omitted is an external signature, which is what
        // `adbe.pkcs7.detached` is.
        return Ok(kind);
    };
    if content.identifier != CONTEXT_0 {
        return fail(
            "RFC 2315 section 7: the signed ContentInfo's second member is not its content [0] \
             EXPLICIT",
        );
    }
    let value = explicit(&content, "the signed ContentInfo")?;
    match pkcs7_type(kind) {
        Some(DATA) if value.identifier != OCTET_STRING => {
            return fail(
                "RFC 2315 section 8: content of type data is an OCTET STRING, and the signed \
                 content is not",
            );
        }
        Some(defined) if defined != DATA && value.identifier != SEQUENCE => {
            return fail(format!(
                "RFC 2315 sections 9 to 13 define each content type but data as a SEQUENCE, and \
                 the signed content of section 14's type {{ pkcs-7 {defined} }} is not one; an \
                 OCTET STRING there is RFC 5652's eContent, a form RFC 2315 lacks"
            ));
        }
        // A conforming value of a section 14 type, or a type RFC 2315 does not define, whose
        // content's encoding it therefore leaves unstated.
        Some(_) | None => {}
    }
    if next(&mut parts)?.is_some() {
        return fail(
            "RFC 2315 section 7: the signed ContentInfo holds a member after its content, and it \
             has two",
        );
    }
    Ok(kind)
}

/// Section 6.6's `ExtendedCertificatesAndCertificates ::= SET OF ExtendedCertificateOrCertificate`,
/// each entry section 6.5's choice of an X.509 `Certificate` (a `SEQUENCE`) or an
/// `extendedCertificate [0] IMPLICIT`.
///
/// RFC 5652 section 10.2.2's three additions are told apart, because they are argued apart (ADR
/// 7566): a version 2 attribute certificate is what ISO 32000-1 and ISO 32000-2 12.8.3.3.1 both
/// say the object should carry, and `other [3]` is admitted by RFC 5652 without reservation, so
/// both are held as tolerated; a version 1 attribute certificate is one RFC 5652 itself calls
/// obsolete and says should not be used, so it is reported as it stands.
fn certificate_set(certificates: Value<'_>, held: &mut Held) -> Verdict {
    let mut entries = children(&certificates)?;
    while let Some(entry) = next(&mut entries)? {
        let (what, tolerated) = match entry.identifier {
            SEQUENCE | CONTEXT_0 => continue,
            0xA1 => (
                "an attribute certificate, RFC 5652's v1AttrCert [1], which that document calls \
                 obsolete",
                None,
            ),
            0xA2 => {
                held.attribute_certificate = true;
                (
                    "an attribute certificate, RFC 5652's v2AttrCert [2]",
                    Some(tolerance::ATTRIBUTE_CERTIFICATE),
                )
            }
            0xA3 => {
                held.other_format = true;
                (
                    "RFC 5652's other [3] certificate format",
                    Some(tolerance::OTHER_CERTIFICATE_FORMAT),
                )
            }
            _ => ("a value of neither type", None),
        };
        let departure = Departure {
            what: format!(
                "RFC 2315 section 6.5: a certificates entry is neither an X.509 Certificate nor an \
                 extendedCertificate [0]; it is {what}, a choice RFC 2315 lacks"
            ),
            tolerated,
        };
        if departure.tolerated.is_none() {
            return Err(departure);
        }
        held.addition(departure);
    }
    Ok(())
}

/// Section 6.1's `CertificateRevocationLists ::= SET OF CertificateRevocationList`, each entry a
/// `SEQUENCE`; RFC 5652 section 10.2.1's `other [1]` revocation information is held as tolerated
/// (ADR 7566).
fn revocation_lists(crls: Value<'_>, held: &mut Held) -> Verdict {
    let mut entries = children(&crls)?;
    while let Some(entry) = next(&mut entries)? {
        if entry.identifier == SEQUENCE {
            continue;
        }
        if entry.identifier != CONTEXT_1 {
            return fail(
                "RFC 2315 section 6.1: a crls entry is not a CertificateRevocationList; it is a \
                 value of another type",
            );
        }
        held.other_format = true;
        held.addition(Departure {
            what: "RFC 2315 section 6.1: a crls entry is not a CertificateRevocationList; it is \
                   RFC 5652's other [1] revocation information, a choice RFC 2315 lacks"
                .to_owned(),
            tolerated: Some(tolerance::OTHER_REVOCATION_INFORMATION),
        });
    }
    Ok(())
}

/// Section 9.2's `SignerInfo`, read in its order: `version`, `issuerAndSerialNumber`,
/// `digestAlgorithm`, `authenticatedAttributes [0]`, `digestEncryptionAlgorithm`,
/// `encryptedDigest`, `unauthenticatedAttributes [1]`, as signer `ordinal`, holding its tolerated
/// departures in `held`.
///
/// RFC 5652 section 5.3 ties the version to the identifier: 1 for `issuerAndSerialNumber`, 3
/// for `subjectKeyIdentifier`. A signer named by its key identifier under version 3 is that
/// document's form and is held as tolerated; under version 1 it is neither RFC's, and an
/// `issuerAndSerialNumber` under version 3 is neither either (ADR 7566).
fn signer_info(info: Value<'_>, signed_type: &[u8], ordinal: usize, held: &mut Held) -> Verdict {
    if info.identifier != SEQUENCE {
        return fail("RFC 2315 section 9.2: a signerInfos entry is not a SignerInfo SEQUENCE");
    }
    let signer = |departure: Departure| Departure {
        what: format!("signer {ordinal}: {}", departure.what),
        ..departure
    };
    let mut members = children(&info)?;
    let stated = version(next(&mut members)?, "SignerInfo", "9.2", &[3])?;
    match next(&mut members)? {
        Some(identifier) if issuer_and_serial_number(identifier) => {
            if stated != 1 {
                return fail(format!(
                    "{}, which RFC 5652 section 5.3 forbids too for a signer named by \
                     issuerAndSerialNumber",
                    version_text("SignerInfo", "9.2", stated)
                ));
            }
        }
        Some(identifier) if identifier.is_context(0) => {
            if stated != 3 {
                return fail(
                    "RFC 2315 section 9.2 names the signer by issuerAndSerialNumber alone, and the \
                     value names it by subjectKeyIdentifier [0], RFC 5652's choice RFC 2315 lacks, \
                     under SignerInfo version 1, where RFC 5652 section 5.3 requires 3 for that \
                     choice, so the value is neither RFC's object",
                );
            }
            held.signer_version_three = true;
            held.addition(signer(Departure {
                what: "RFC 2315 section 9.2 names the signer by issuerAndSerialNumber alone and \
                       requires SignerInfo version 1, and the value names it by \
                       subjectKeyIdentifier [0] under version 3, RFC 5652 section 5.3's form, \
                       which RFC 2315 lacks"
                    .to_owned(),
                tolerated: Some(tolerance::SUBJECT_KEY_IDENTIFIER),
            }));
        }
        _ => {
            return fail(
                "RFC 2315 sections 9.2 and 6.7: the signer is not named by an \
                 IssuerAndSerialNumber",
            );
        }
    }
    if next(&mut members)?.and_then(algorithm_identifier).is_none() {
        return fail("RFC 2315 section 9.2: digestAlgorithm is not a DigestAlgorithmIdentifier");
    }
    let mut member = next(&mut members)?;
    let mut authenticated = None;
    if let Some(attributes) = member.filter(|value| value.identifier == CONTEXT_0) {
        attribute_set(attributes, "authenticatedAttributes")?;
        authenticated = Some(attributes);
        member = next(&mut members)?;
    }
    let Some(encryption) = member.and_then(algorithm_identifier) else {
        return fail(
            "RFC 2315 section 9.2: where digestEncryptionAlgorithm falls, the value holds no \
             DigestEncryptionAlgorithmIdentifier",
        );
    };
    // Read here, reported last: a tolerated departure never hides a later member's.
    let scheme = digest_encryption(encryption);
    if next(&mut members)?
        .as_ref()
        .is_none_or(|value| value.identifier != OCTET_STRING)
    {
        return fail("RFC 2315 section 9.2: encryptedDigest is not an OCTET STRING");
    }
    if let Some(attributes) = next(&mut members)? {
        if attributes.identifier != CONTEXT_1 {
            return fail(
                "RFC 2315 section 9.2: after encryptedDigest comes only unauthenticatedAttributes \
                 [1], and the value holds something else there",
            );
        }
        attribute_set(attributes, "unauthenticatedAttributes")?;
    }
    if next(&mut members)?.is_some() {
        return fail(
            "RFC 2315 section 9.2: SignerInfo holds a member after unauthenticatedAttributes",
        );
    }
    authenticated_attributes(authenticated, signed_type)?;
    if let Err(departure) = scheme {
        held.scheme.get_or_insert(signer(departure));
    }
    Ok(())
}

/// Section 6.7's `IssuerAndSerialNumber ::= SEQUENCE { issuer Name, serialNumber
/// CertificateSerialNumber }`: X.501's `Name` a `SEQUENCE` and X.509's serial number an
/// `INTEGER`.
fn issuer_and_serial_number(value: Value<'_>) -> bool {
    if value.identifier != SEQUENCE {
        return false;
    }
    let Ok(mut parts) = value.children() else {
        return false;
    };
    matches!(parts.next_value(), Ok(Some(name)) if name.identifier == SEQUENCE)
        && matches!(parts.next_value(), Ok(Some(serial)) if serial.identifier == INTEGER)
        && matches!(parts.next_value(), Ok(None))
}

/// The `Attributes` a `[0]` or `[1]` carries, each section 3's `Attribute`: an attribute type named
/// by an object identifier and one or more values of it, which X.501 writes as a
/// `SEQUENCE` of the identifier and a `SET` of the values.
fn attribute_set(attributes: Value<'_>, field: &str) -> Verdict {
    let mut entries = children(&attributes)?;
    while let Some(entry) = next(&mut entries)? {
        let shaped = entry.identifier == SEQUENCE && {
            let mut parts = children(&entry)?;
            let kind = next(&mut parts)?.and_then(|value| value.object_identifier());
            let values = next(&mut parts)?.filter(|value| value.identifier == SET);
            let after = next(&mut parts)?;
            match (kind, values, after) {
                (Some(_), Some(values), None) => {
                    if next(&mut children(&values)?)?.is_none() {
                        return fail(format!(
                            "RFC 2315 section 3 makes an Attribute a type and one or more values, \
                             and one of {field} holds no value"
                        ));
                    }
                    true
                }
                _ => false,
            }
        };
        if !shaped {
            return fail(format!(
                "RFC 2315 section 3: {field} holds an entry that is not an Attribute, a type \
                 and a SET of its values"
            ));
        }
    }
    Ok(())
}

/// The first value of the attribute of type `oid` in `attributes`, already read by
/// [`attribute_set`].
fn first_value<'a>(attributes: Value<'a>, oid: &[u8]) -> Verdict<Option<Value<'a>>> {
    let mut entries = children(&attributes)?;
    while let Some(entry) = next(&mut entries)? {
        let mut parts = children(&entry)?;
        if next(&mut parts)?.and_then(|value| value.object_identifier()) == Some(oid) {
            return match next(&mut parts)? {
                Some(values) => next(&mut children(&values)?),
                None => Ok(None),
            };
        }
    }
    Ok(None)
}

/// Section 9.2's `authenticatedAttributes`: optional, but required whenever the content type of
/// the `ContentInfo` signed is not `data`, and where present holding at least PKCS #9's
/// content-type attribute, whose value is that content type, and its message-digest attribute.
///
/// The two attribute types' identifiers are PKCS #9's, which this tree does not hold; RFC 5652
/// section 11 states the same two (`id-contentType` and `id-messageDigest`), and those are the
/// constants `pdf_signature::cms` names.
fn authenticated_attributes(attributes: Option<Value<'_>>, signed_type: &[u8]) -> Verdict {
    let Some(attributes) = attributes else {
        if pkcs7_type(signed_type) == Some(DATA) {
            return Ok(());
        }
        return fail(
            "RFC 2315 section 9.2: authenticatedAttributes must be present when the content \
             signed is not of type data, and the signer omits it",
        );
    };
    match first_value(attributes, ID_CONTENT_TYPE)? {
        None => {
            return fail(
                "RFC 2315 section 9.2: authenticatedAttributes holds no PKCS #9 content-type \
                 attribute",
            );
        }
        Some(value) if value.object_identifier() != Some(signed_type) => {
            return fail(
                "RFC 2315 section 9.2: the content-type attribute's value is not the content \
                 type of the ContentInfo signed",
            );
        }
        Some(_) => {}
    }
    if first_value(attributes, ID_MESSAGE_DIGEST)?
        .as_ref()
        .is_none_or(|value| value.identifier != OCTET_STRING)
    {
        return fail(
            "RFC 2315 section 9.2: authenticatedAttributes holds no PKCS #9 message-digest \
             attribute with an OCTET STRING value",
        );
    }
    Ok(())
}

/// Sections 6.4 and 9.4: the `digestEncryptionAlgorithm` encrypts, under the signer's private
/// key, the encoding of a `DigestInfo`, and so is an algorithm with encryption and decryption
/// operations.
///
/// PKCS #1 version 1.5's RSA is that construction — section 9.4's note 1 says the only
/// difference from PKCS #1's signature is the octet string — and so is every `<hash>WithRSAEncryption`
/// identifier, which names the same operation. RSASSA-PSS encodes the digest otherwise than as a
/// `DigestInfo`, and DSA, ECDSA and `EdDSA` encrypt nothing; RFC 5652 renamed the member
/// `signatureAlgorithm` to admit them, and the annex names the older object (ADR 7037; Q2355
/// asks the owner whether this reading stands).
fn digest_encryption(oid: &[u8]) -> Verdict {
    let (scheme, tolerated) = match SignatureAlgorithm::from_oid(oid) {
        SignatureAlgorithm::RsaPkcs1V15 | SignatureAlgorithm::Unrecognised(_) => return Ok(()),
        SignatureAlgorithm::RsaPss => {
            return Err(Departure {
                what: "RFC 2315 section 9.4: the encryptedDigest is the encryption of a \
                       DigestInfo, and RSASSA-PSS encodes the digest as something else"
                    .to_owned(),
                tolerated: Some(tolerance::RSASSA_PSS_SIGNER),
            });
        }
        SignatureAlgorithm::Dsa => ("DSA", tolerance::DSA_SIGNER),
        SignatureAlgorithm::Ecdsa => ("ECDSA", tolerance::ECDSA_SIGNER),
        SignatureAlgorithm::EdDsa(_) => ("EdDSA", tolerance::EDDSA_SIGNER),
    };
    Err(Departure {
        what: format!(
            "RFC 2315 sections 6.4 and 9.4: the encryptedDigest is a DigestInfo encrypted under \
             the signer's private key by an algorithm with encryption and decryption operations, \
             and {scheme} is a signature scheme with neither"
        ),
        tolerated: Some(tolerated),
    })
}
