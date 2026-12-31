//! RFC 5652 section 6's `EnvelopedData`, written: something only the holders of certain
//! certificates can read.
//!
//! ISO 32000-2 §7.6.5.3 puts what is to be written in two sentences: the key that encrypts the
//! enveloped data "shall be encrypted for each recipient, using that recipient's public key, and
//! shall be stored in the CMS object". This is RFC 5652 section 6.1's four steps — a
//! content-encryption key drawn for this envelope alone, that key encrypted for each recipient, each
//! encrypted key in a `RecipientInfo`, the content encrypted under the key — and like the reading
//! half above it, it knows nothing of PDF.
//!
//! # What is written, of what the standards leave open
//!
//! One form of each, the one [`super::EnvelopedData::open`] and every other reader of such
//! envelopes has (ADR 11544):
//!
//! - The content under AES in CBC mode with a key of 256 bits, the one cipher §7.6.5.3 does not
//!   call "deprecated in PDF 2.0".
//! - For an RSA key, section 6.2.1's key transport under RFC 8017's `RSAES-PKCS1-v1_5`.
//! - For an elliptic-curve key, section 6.2.2's key agreement, as RFC 5753 section 3.1 runs it: an
//!   ephemeral key on the recipient's curve, the standard Diffie-Hellman scheme with the hash of the
//!   curve's own strength, and RFC 3394's wrap under a key of 256 bits.
//! - Each recipient named by issuer and serial number, which section 6.2.1 has every implementation
//!   read, and which a certificate always has; a key identifier it need not have.
//!
//! # Whom it can be written for
//!
//! [`key_of`] answers that of a certificate before anything is drawn, and is the only thing that
//! decides it: RFC 5280 says of its own extensions when a certificate must not be used, and those
//! sentences are refusals here. **Whether the certificate is in its time is not among them.** The
//! period is "the time interval during which the CA warrants that it will maintain information about
//! the status of the certificate" (section 4.1.2.5): it is about the authority's word and not about
//! the key, which opens the envelope on the day after as on the day before. Nobody follows a path
//! here either, so nobody has the authority's word at all; a caller tells the person both.

use aes::Aes256;
use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockModeEncrypt, KeyIvInit};
use sha2::{Sha256, Sha384, Sha512};

use super::agreement::{
    ID_AES256_WRAP, ID_EC_PUBLIC_KEY, STD_SHA256, STD_SHA384, STD_SHA512, shared_info, x963_kdf,
};
use super::{AES_BLOCK, ID_AES256_CBC, ID_ENVELOPED_DATA, dotted};
use crate::der::{INTEGER, MAX_VALUE, NULL, OBJECT_IDENTIFIER, OCTET_STRING, SEQUENCE, SET, tlv};
use crate::x509::{Certificate, EcCurve, EcPublicKey, PublicKey, RSA_ENCRYPTION, RsaPublicKey};
use crate::{ec, key_wrap, rsa};

/// The width of the content-encryption key and of the key that wraps it, in octets.
const KEY: usize = 32;

/// RFC 5652 section 4's `id-data`, 1.2.840.113549.1.7.1: what the envelope holds is octets.
const ID_DATA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x01];

/// X.690's `BIT STRING`, primitive and universal.
const BIT_STRING: u8 = 0x03;
/// A primitive context-specific `[0]`: `encryptedContent [0] IMPLICIT OCTET STRING`.
const IMPLICIT_0: u8 = 0x80;
/// A constructed context-specific `[0]`.
const EXPLICIT_0: u8 = 0xA0;
/// A constructed context-specific `[1]`.
const EXPLICIT_1: u8 = 0xA1;

/// RFC 5280 section 4.2.1.12's purposes that are something other than keeping words from others:
/// `id-kp-serverAuth`, `id-kp-clientAuth`, `id-kp-codeSigning`, `id-kp-timeStamping` and
/// `id-kp-OCSPSigning`.
const OTHER_PURPOSES: [const_oid::ObjectIdentifier; 5] = [
    const_oid::db::rfc5280::ID_KP_SERVER_AUTH,
    const_oid::db::rfc5280::ID_KP_CLIENT_AUTH,
    const_oid::db::rfc5280::ID_KP_CODE_SIGNING,
    const_oid::db::rfc5280::ID_KP_TIME_STAMPING,
    const_oid::db::rfc5280::ID_KP_OCSP_SIGNING,
];

/// Why nothing can be sealed for the holder of a certificate.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unservable {
    /// The key is of a kind this program does not seal for: one that only signs, one on a curve it
    /// does not compute on, or one it does not know. The string names it.
    #[error("the certificate's key is {0}, for which this program cannot encrypt")]
    Kind(String),
    /// The key is of a kind that is served, and is no key: a modulus or an exponent RFC 8017 does
    /// not admit, one too short to carry a key, or a point that is not on its curve.
    #[error("the certificate's key is damaged or far too short")]
    Key,
    /// RFC 5280 section 4.2.1.3's key usage is stated and does not have the bit that lets the key
    /// be used so; the string is the bit's name.
    #[error("the certificate does not allow its key to be used to encrypt: it lacks {0}")]
    Usage(&'static str),
    /// RFC 5280 section 4.2.1.12's extended key usage states purposes, and every one of them is
    /// another than this.
    #[error("the certificate is only for other purposes than to encrypt something for a person")]
    Purpose,
    /// A critical extension this program does not know, or extensions past the bound it reads: RFC
    /// 5280 section 4.2's "MUST reject the certificate". The string is the identifier, where there
    /// is one.
    #[error("the certificate has a condition this program does not know ({0})")]
    Condition(String),
}

/// Why nothing was sealed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SealError {
    /// `recipients` is empty, and section 6.1's `RecipientInfos` is `SIZE (1..MAX)`.
    #[error("an envelope for nobody")]
    Nobody,
    /// One of them cannot be served: the first, by its place.
    #[error("recipient {at}: {why}")]
    Recipient {
        /// Its place in the list, from zero.
        at: usize,
        /// Why not.
        why: Unservable,
    },
    /// The source of unpredictable octets refused.
    #[error("no unpredictable octets were to be had")]
    Random,
    /// The envelope would be longer than [`MAX_VALUE`], which is the most this crate reads.
    #[error("an envelope for so many recipients would be longer than any that is read")]
    TooLong,
    /// A cipher refused what this module handed it, which is of the lengths it takes.
    #[error("the cipher refused")]
    Cipher,
}

/// The key something is sealed under for one person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealingKey<'a> {
    /// An RSA key.
    Rsa(RsaPublicKey<'a>),
    /// A key on one of the six curves.
    Ec(EcPublicKey<'a>),
}

/// The key of `certificate`, where RFC 5280 and the key itself let something be sealed under it.
///
/// # Errors
///
/// [`Unservable`], which says which of them does not.
pub fn key_of<'a>(certificate: &Certificate<'a>) -> Result<SealingKey<'a>, Unservable> {
    let extensions = &certificate.extensions;
    // RFC 5280 section 4.2: "A certificate-using system MUST reject the certificate if it encounters
    // a critical extension it does not recognize or a critical extension that contains information
    // that it cannot process."
    if let Some(critical) = extensions.unrecognised_critical {
        return Err(Unservable::Condition(dotted(critical)));
    }
    if extensions.truncated {
        return Err(Unservable::Condition(
            "more of them than are read".to_owned(),
        ));
    }
    let usage = extensions.key_usage;
    let key = match certificate.public_key {
        PublicKey::Rsa(key) => {
            // Section 4.2.1.3: "this bit shall be set when an RSA public key is to be used for
            // encrypting a symmetric content-decryption key".
            if usage.is_some_and(|usage| !usage.asserts(KEY_ENCIPHERMENT)) {
                return Err(Unservable::Usage("keyEncipherment"));
            }
            if !rsa::takes(&key, KEY) {
                return Err(Unservable::Key);
            }
            SealingKey::Rsa(key)
        }
        PublicKey::Ec(key) => {
            // "The keyAgreement bit is asserted when the subject public key is used for key
            // agreement", and with decipherOnly beside it "the subject public key may be used only
            // for deciphering data while performing key agreement", which is not what a sender does
            // with it.
            if usage.is_some_and(|usage| !usage.asserts(KEY_AGREEMENT)) {
                return Err(Unservable::Usage("keyAgreement"));
            }
            if usage.is_some_and(|usage| usage.asserts(DECIPHER_ONLY)) {
                return Err(Unservable::Usage(
                    "encipherOnly, having decipherOnly instead",
                ));
            }
            if !ec::is_on_curve(key.curve, key.point) {
                return Err(Unservable::Key);
            }
            SealingKey::Ec(key)
        }
        // RFC 4055 section 1.2: `id-RSASSA-PSS` in a certificate restricts the key to signing.
        PublicKey::RsaPss { .. } => {
            return Err(Unservable::Kind("an RSA key only for signing".to_owned()));
        }
        PublicKey::Dsa(_) => {
            return Err(Unservable::Kind("a DSA key, which only signs".to_owned()));
        }
        PublicKey::EdDsa(key) => {
            return Err(Unservable::Kind(format!(
                "an {} key, which only signs",
                key.curve.name()
            )));
        }
        PublicKey::EcCurveNotVerifiable { curve } => {
            return Err(Unservable::Kind(curve.map_or_else(
                || "an elliptic-curve key that does not name its curve".to_owned(),
                |curve| format!("an elliptic-curve key on the curve {}", dotted(curve)),
            )));
        }
        PublicKey::Unverifiable { algorithm } => {
            return Err(Unservable::Kind(format!(
                "a key of the algorithm {}",
                dotted(algorithm)
            )));
        }
    };
    // Section 4.2.1.12: "If the extension is present, then the certificate MUST only be used for one
    // of the purposes indicated." No purpose is registered for encrypting a document, so a purpose
    // this list does not know may be the one that means it; the five the RFC defines for something
    // else do not.
    if extensions
        .extended_key_usage
        .is_some_and(only_other_purposes)
    {
        return Err(Unservable::Purpose);
    }
    Ok(key)
}

/// `keyEncipherment`, RFC 5280 section 4.2.1.3's bit 2.
const KEY_ENCIPHERMENT: u8 = 2;
/// `keyAgreement`, bit 4.
const KEY_AGREEMENT: u8 = 4;
/// `decipherOnly`, bit 8.
const DECIPHER_ONLY: u8 = 8;

/// Whether an `ExtKeyUsageSyntax` names nothing beside [`OTHER_PURPOSES`]. One that does not read
/// names no purpose, so nothing is consistent with it.
fn only_other_purposes(encoded: &[u8]) -> bool {
    let purposes = || {
        let mut out = Vec::new();
        let mut list = crate::der::Reader::new(encoded)
            .ok()?
            .next_value()
            .ok()??
            .children()
            .ok()?;
        while let Some(purpose) = list.next_value().ok()? {
            out.push(purpose.object_identifier()?);
        }
        Some(out)
    };
    // not a repair: a list that does not read answers that the certificate cannot be used.
    purposes().is_none_or(|purposes| {
        purposes.iter().all(|purpose| {
            OTHER_PURPOSES
                .iter()
                .any(|other| other.as_bytes() == *purpose)
        })
    })
}

/// Seals `content` for the holders of `recipients`: a DER `ContentInfo` around an `EnvelopedData`.
///
/// `random` fills a slice with unpredictable octets and answers whether it could. Everything the
/// envelope has that its arguments do not decide is drawn from it: the content-encryption key, the
/// initialisation vector, an RSA recipient's padding, and an elliptic-curve recipient's ephemeral
/// key.
///
/// # Errors
///
/// [`SealError`]. Each certificate is asked of [`key_of`] before anything is drawn.
pub fn seal(
    content: &[u8],
    recipients: &[Certificate<'_>],
    random: &mut dyn FnMut(&mut [u8]) -> bool,
) -> Result<Vec<u8>, SealError> {
    if recipients.is_empty() {
        return Err(SealError::Nobody);
    }
    let keys = recipients
        .iter()
        .enumerate()
        .map(|(at, certificate)| {
            key_of(certificate).map_err(|why| SealError::Recipient { at, why })
        })
        .collect::<Result<Vec<_>, _>>()?;

    // Section 6.1 step 1: "A content-encryption key for a particular content-encryption algorithm is
    // generated at random."
    let mut content_key = [0u8; KEY];
    let mut iv = [0u8; AES_BLOCK];
    if !random(&mut content_key) || !random(&mut iv) {
        return Err(SealError::Random);
    }

    // Steps 2 and 3. X.690 clause 11.6 orders a `SET OF` by its members' encodings, so the order
    // the caller named them in is not in the file.
    let mut infos = recipients
        .iter()
        .zip(&keys)
        .enumerate()
        .map(|(at, (certificate, key))| {
            match key {
                SealingKey::Rsa(key) => key_transport(certificate, key, &content_key, random),
                SealingKey::Ec(key) => key_agreement(certificate, key, &content_key, random),
            }
            .map_err(|failure| failure.of(at))
        })
        .collect::<Result<Vec<_>, _>>()?;
    infos.sort_unstable();

    // Step 4, with section 6.3's padding.
    let body = cbc::Encryptor::<Aes256>::new(&content_key.into(), &iv.into());
    let mut encrypted = vec![0u8; content.len().saturating_add(AES_BLOCK)];
    let length = body
        .encrypt_padded_b2b::<Pkcs7>(content, &mut encrypted)
        .map_err(|_| SealError::Cipher)?
        .len();
    encrypted.truncate(length);

    // "EncryptedContentInfo ::= SEQUENCE { contentType, contentEncryptionAlgorithm,
    // encryptedContent [0] IMPLICIT OCTET STRING OPTIONAL }".
    let encrypted_content = tlv(
        SEQUENCE,
        &[
            tlv(OBJECT_IDENTIFIER, ID_DATA),
            // RFC 3565 section 2.3: "AES-IV ::= OCTET STRING (SIZE(16))".
            algorithm(ID_AES256_CBC, &tlv(OCTET_STRING, &iv)),
            tlv(IMPLICIT_0, &encrypted),
        ]
        .concat(),
    );
    // Section 6.1's version: 0 where every `RecipientInfo` is version 0, which a key transport by
    // issuer and serial number is, and otherwise 2, as beside a key agreement's 3.
    let agreed = keys.iter().any(|key| matches!(key, SealingKey::Ec(_)));
    let enveloped = tlv(
        SEQUENCE,
        &[
            version(if agreed { 2 } else { 0 }),
            tlv(SET, &infos.concat()),
            encrypted_content,
        ]
        .concat(),
    );
    let sealed = tlv(
        SEQUENCE,
        &[
            tlv(OBJECT_IDENTIFIER, ID_ENVELOPED_DATA),
            tlv(EXPLICIT_0, &enveloped),
        ]
        .concat(),
    );
    if sealed.len() > MAX_VALUE {
        return Err(SealError::TooLong);
    }
    Ok(sealed)
}

/// What went wrong while one recipient's entry was made.
enum Failure {
    /// The key is none.
    Key,
    /// The source of unpredictable octets refused.
    Random,
    /// The key wrap refused a key of the length it takes.
    Cipher,
}

impl Failure {
    /// The same, for the recipient at `at`.
    fn of(self, at: usize) -> SealError {
        match self {
            Self::Key => SealError::Recipient {
                at,
                why: Unservable::Key,
            },
            Self::Random => SealError::Random,
            Self::Cipher => SealError::Cipher,
        }
    }
}

/// Section 6.2.1's `KeyTransRecipientInfo`, under `rsaEncryption`.
fn key_transport(
    certificate: &Certificate<'_>,
    key: &RsaPublicKey<'_>,
    content_key: &[u8; KEY],
    random: &mut dyn FnMut(&mut [u8]) -> bool,
) -> Result<Vec<u8>, Failure> {
    let encrypted = rsa::encrypt(key, content_key, random).map_err(|error| match error {
        rsa::RsaError::Random => Failure::Random,
        _ => Failure::Key,
    })?;
    Ok(tlv(
        SEQUENCE,
        &[
            // "If the RecipientIdentifier is the CHOICE issuerAndSerialNumber, then the version MUST
            // be 0."
            version(0),
            issuer_and_serial_number(certificate),
            // RFC 3370 section 4.2.1: "The AlgorithmIdentifier parameters field MUST be present, and
            // the parameters field MUST contain NULL."
            algorithm(RSA_ENCRYPTION, &[NULL, 0x00]),
            tlv(OCTET_STRING, &encrypted),
        ]
        .concat(),
    ))
}

/// Section 6.2.2's `KeyAgreeRecipientInfo`, with RFC 5753 section 3.1.1's members.
///
/// One for each recipient, with an ephemeral key of its own, so that no entry says of another that
/// the two are on one curve and nothing is shared between two people but the content's key.
fn key_agreement(
    certificate: &Certificate<'_>,
    key: &EcPublicKey<'_>,
    content_key: &[u8; KEY],
    random: &mut dyn FnMut(&mut [u8]) -> bool,
) -> Result<Vec<u8>, Failure> {
    let ephemeral = ec::PrivateKey::ephemeral(key.curve, random).map_err(|_| Failure::Random)?;
    let shared = ephemeral.agree(key.point).map_err(|_| Failure::Key)?;
    let info = shared_info(ID_AES256_WRAP, false, None, KEY);
    let (scheme, derived) = match key.curve {
        EcCurve::P256 | EcCurve::BrainpoolP256r1 => {
            (STD_SHA256, x963_kdf::<Sha256>(&shared, &info, KEY))
        }
        EcCurve::P384 | EcCurve::BrainpoolP384r1 => {
            (STD_SHA384, x963_kdf::<Sha384>(&shared, &info, KEY))
        }
        EcCurve::P521 | EcCurve::BrainpoolP512r1 => {
            (STD_SHA512, x963_kdf::<Sha512>(&shared, &info, KEY))
        }
    };
    let kek: [u8; KEY] = derived.try_into().map_err(|_| Failure::Cipher)?;
    let wrapped = key_wrap::wrap_aes256(&kek, content_key).map_err(|_| Failure::Cipher)?;

    // "OriginatorPublicKey ::= SEQUENCE { algorithm AlgorithmIdentifier, publicKey BIT STRING }",
    // [1] IMPLICIT in `OriginatorIdentifierOrKey`, the `CHOICE` that `originator [0] EXPLICIT` holds.
    let point = [&[0u8][..], &ephemeral.public_point()].concat();
    let originator = tlv(
        EXPLICIT_0,
        &tlv(
            EXPLICIT_1,
            &[
                algorithm(
                    ID_EC_PUBLIC_KEY,
                    &tlv(OBJECT_IDENTIFIER, key.curve.oid().as_bytes()),
                ),
                tlv(BIT_STRING, &point),
            ]
            .concat(),
        ),
    );
    // "RecipientEncryptedKey ::= SEQUENCE { rid KeyAgreeRecipientIdentifier, encryptedKey }".
    let recipient = tlv(
        SEQUENCE,
        &[
            issuer_and_serial_number(certificate),
            tlv(OCTET_STRING, &wrapped),
        ]
        .concat(),
    );
    Ok(tlv(
        // `kari [1] IMPLICIT KeyAgreeRecipientInfo`.
        EXPLICIT_1,
        &[
            // "version is the syntax version number. It MUST always be 3."
            version(3),
            originator,
            // RFC 5753 section 7.1.4: the scheme's parameters are the `KeyWrapAlgorithm`, and RFC
            // 3565 section 2.3.2 has the AES wraps' own parameters absent.
            algorithm(scheme, &algorithm(ID_AES256_WRAP, &[])),
            tlv(SEQUENCE, &recipient),
        ]
        .concat(),
    ))
}

/// Section 10.2.4's `IssuerAndSerialNumber`, in the certificate's own octets.
fn issuer_and_serial_number(certificate: &Certificate<'_>) -> Vec<u8> {
    tlv(
        SEQUENCE,
        &[
            tlv(SEQUENCE, certificate.issuer),
            tlv(INTEGER, certificate.serial_number),
        ]
        .concat(),
    )
}

/// An `AlgorithmIdentifier` with `parameters`, which are encoded already and may be none.
fn algorithm(identifier: &[u8], parameters: &[u8]) -> Vec<u8> {
    tlv(
        SEQUENCE,
        &[&tlv(OBJECT_IDENTIFIER, identifier), parameters].concat(),
    )
}

/// A `CMSVersion`, all of which are below 128.
fn version(number: u8) -> Vec<u8> {
    tlv(INTEGER, &[number])
}

#[cfg(test)]
mod tests;
