//! The digest and the arithmetic a certificate, a CRL or an OCSP response is signed with.
//!
//! RFC 5280 section 4.1.1.3 shapes the triple — algorithm, signature, key — the same way for all
//! three, and `pdf_pki::x509` reads the key and the algorithm out of the certificate. Naming the
//! digest and running the verification need [`crate::cms::Digest`] and this crate's `pkcs1`,
//! `pss`, `dsa`, `ecdsa` and `eddsa`, so they are here.

use pdf_pki::der::Value;
use pdf_pki::x509::{PublicKey, dotted};

use crate::{dsa, ecdsa, eddsa, pkcs1, pss};

/// Why the arithmetic certificates, CRLs and OCSP responses share gave no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Unverified {
    /// The algorithm and key pair is none this program computes, named by the algorithm
    /// identifier as dotted decimal.
    #[error("{0}, which this program does not verify")]
    NotComputed(String),
    /// The pair is computed, and the scheme stopped before its arithmetic ran — on the
    /// parameters, the key or the signature value — for the reason carried.
    #[error("{algorithm}, whose verification stopped: {cause}")]
    Stopped {
        /// The algorithm identifier as dotted decimal.
        algorithm: String,
        /// What the scheme refused.
        cause: Stopped,
    },
}

/// What stopped a computed scheme before its arithmetic, as the scheme's own module says it.
///
/// None of these depends on a secret: the key, the signature and the parameters are all public,
/// so the cause is carried whole.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Stopped {
    /// RSASSA-PKCS1-v1_5's or RSASSA-PSS's refusal of the key or the signature value.
    #[error(transparent)]
    Rsa(pkcs1::Pkcs1Error),
    /// RSASSA-PSS's parameters, or their agreement with the key's (RFC 4055 section 3.3), as the
    /// sentence [`pss::ParameterProblem`] or [`pss::KeyParameterProblem`] gives: both borrow
    /// the file's bytes.
    #[error("{0}")]
    PssParameters(String),
    /// DSA's refusal.
    #[error(transparent)]
    Dsa(dsa::DsaError),
    /// ECDSA's refusal.
    #[error(transparent)]
    Ecdsa(ecdsa::EcdsaError),
    /// `EdDSA`'s refusal.
    #[error(transparent)]
    EdDsa(eddsa::EdDsaError),
}

impl Unverified {
    /// Whether what stopped the check is the signature value itself: none the scheme could have
    /// written under any key of that size, so nobody's signature, and nothing a further check could
    /// find to be one.
    pub(crate) fn is_no_signature_value(&self) -> bool {
        use dsa::DsaError;
        use ecdsa::EcdsaError;
        use pkcs1::Pkcs1Error;
        let Self::Stopped { cause, .. } = self else {
            return false;
        };
        match cause {
            Stopped::Rsa(cause) => matches!(
                cause,
                Pkcs1Error::SignatureLength | Pkcs1Error::SignatureNotReduced
            ),
            Stopped::PssParameters(_) => false,
            Stopped::Dsa(cause) => matches!(
                cause,
                DsaError::SignatureMalformed
                    | DsaError::SignatureEncoding(_)
                    | DsaError::SignatureTooLarge
            ),
            Stopped::Ecdsa(cause) => matches!(
                cause,
                EcdsaError::NotASignatureValue
                    | EcdsaError::SignatureEncoding(_)
                    | EcdsaError::NegativeScalar
                    | EcdsaError::ScalarTooWide
                    | EcdsaError::ScalarOutOfRange
            ),
            Stopped::EdDsa(cause) => matches!(cause, eddsa::EdDsaError::MalformedSignature),
        }
    }
}

/// Whether `algorithm` is one of a family of keys that `key` is not of, so that `key` made no
/// signature stated under it. An algorithm or a key this program does not know is not answered for.
pub(crate) fn is_of_another_family(algorithm: &[u8], key: PublicKey<'_>) -> bool {
    use crate::cms::SignatureAlgorithm;
    let stated = SignatureAlgorithm::from_oid(algorithm);
    if matches!(stated, SignatureAlgorithm::Unrecognised(_)) {
        return false;
    }
    match key {
        PublicKey::Rsa(_) | PublicKey::RsaPss { .. } => !matches!(
            stated,
            SignatureAlgorithm::RsaPkcs1V15 | SignatureAlgorithm::RsaPss
        ),
        PublicKey::Dsa(_) => stated != SignatureAlgorithm::Dsa,
        PublicKey::Ec(_) | PublicKey::EcCurveNotVerifiable { .. } => {
            stated != SignatureAlgorithm::Ecdsa
        }
        PublicKey::EdDsa(key) => stated != SignatureAlgorithm::EdDsa(key.curve),
        PublicKey::Unverifiable { .. } => false,
    }
}

/// Which digest a combined signature algorithm identifier names.
///
/// A certificate, a CRL and an OCSP response all differ from a CMS `SignerInfo` here, and the
/// difference is the whole reason this exists: RFC 5652 puts the digest in its own
/// `digestAlgorithm` member, which [`crate::cms`] reads, while RFC 5280 section 4.1.1.2 carries
/// one identifier for the pair — so `sha256WithRSAEncryption` is the only place such a structure
/// says SHA-256.
///
/// The identifiers come from `const_oid`'s database, which is a second party's reading of the
/// registries that assign them rather than digits typed here; `id-RSASSA-PSS` is deliberately
/// absent, because its hash is in its parameters and [`crate::pss::parameters`] is what reads it.
pub(crate) fn digest(oid: &[u8]) -> Option<crate::cms::Digest> {
    use crate::cms::Digest;
    use const_oid::db::{rfc5912, rfc9688};
    let table: [(const_oid::ObjectIdentifier, Digest); 13] = [
        (rfc5912::MD_5_WITH_RSA_ENCRYPTION, Digest::Md5),
        (rfc5912::SHA_1_WITH_RSA_ENCRYPTION, Digest::Sha1),
        (rfc5912::SHA_256_WITH_RSA_ENCRYPTION, Digest::Sha256),
        (rfc5912::SHA_384_WITH_RSA_ENCRYPTION, Digest::Sha384),
        (rfc5912::SHA_512_WITH_RSA_ENCRYPTION, Digest::Sha512),
        (rfc5912::DSA_WITH_SHA_1, Digest::Sha1),
        (rfc5912::DSA_WITH_SHA_256, Digest::Sha256),
        (rfc5912::ECDSA_WITH_SHA_256, Digest::Sha256),
        (rfc5912::ECDSA_WITH_SHA_384, Digest::Sha384),
        (rfc5912::ECDSA_WITH_SHA_512, Digest::Sha512),
        (rfc9688::ID_ECDSA_WITH_SHA_3_256, Digest::Sha3_256),
        (rfc9688::ID_ECDSA_WITH_SHA_3_384, Digest::Sha3_384),
        (rfc9688::ID_ECDSA_WITH_SHA_3_512, Digest::Sha3_512),
    ];
    table
        .iter()
        .find(|(identifier, _)| identifier.as_bytes() == oid)
        .map(|&(_, digest)| digest)
}

#[cfg(test)]
thread_local! {
    /// How often this thread has asked [`verify`], each a digest over a whole structure.
    pub(crate) static CHECKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One signature over one message under one key, as RFC 5280 section 4.1.1.3 shapes the triple.
///
/// Three structures in this crate are signed the same way — a `tbsCertificate` (section 4.1.1.3),
/// a `tbsCertList` (section 5.1.1.3) and an OCSP `ResponseData` (RFC 6960 section 4.2.1) — so the
/// arithmetic is written once here and reached from [`crate::trust`] and [`crate::revocation`].
///
/// The algorithm and the key are matched as a *pair* rather than either alone, for the reason
/// [`crate::signature::Authenticity`] states: an identifier naming one family over a key of
/// another is two contradictory claims by one producer, and choosing between them would be this
/// program inventing a fact.
///
/// # Errors
///
/// [`Unverified`], naming the algorithm identifier as the dotted decimal a report can print, where
/// this program does not compute that pair or the scheme stopped before its arithmetic.
/// `Ok(false)` is the arithmetic saying no.
pub(crate) fn verify(
    message: &[u8],
    algorithm: &[u8],
    parameters: Option<Value<'_>>,
    signature: &[u8],
    key: PublicKey<'_>,
) -> Result<bool, Unverified> {
    use crate::cms::SignatureAlgorithm;
    #[cfg(test)]
    CHECKED.with(|count| count.set(count.get().saturating_add(1)));
    let name = || dotted(algorithm).unwrap_or_else(|| "an unreadable object identifier".to_owned());
    let named = || Unverified::NotComputed(name());
    let stopped = |cause| Unverified::Stopped {
        algorithm: name(),
        cause,
    };
    let key_parameters = key.pss_parameters();
    match (SignatureAlgorithm::from_oid(algorithm), key) {
        (SignatureAlgorithm::RsaPkcs1V15, PublicKey::Rsa(key)) => {
            let digest = digest(algorithm).ok_or_else(named)?;
            let computed = digest.compute(&[message]);
            pkcs1::verify(key, signature, digest, &computed)
                .map_err(|cause| stopped(Stopped::Rsa(cause)))
        }
        // RFC 4055 section 1.2: an `id-RSASSA-PSS` key verifies this scheme only, and under its
        // own parameters where it states any (section 3.3).
        (SignatureAlgorithm::RsaPss, PublicKey::Rsa(key) | PublicKey::RsaPss { key, .. }) => {
            let parameters = pss::parameters(parameters)
                .map_err(|cause| stopped(Stopped::PssParameters(cause.to_string())))?;
            pss::admitted_by_key(parameters, key_parameters)
                .map_err(|cause| stopped(Stopped::PssParameters(cause.to_string())))?;
            let computed = parameters.hash.compute(&[message]);
            pss::verify(key, signature, parameters, &computed)
                .map_err(|cause| stopped(Stopped::Rsa(cause)))
        }
        (SignatureAlgorithm::Dsa, PublicKey::Dsa(key)) => {
            let digest = digest(algorithm).ok_or_else(named)?;
            let computed = digest.compute(&[message]);
            dsa::verify(key, signature, &computed).map_err(|cause| stopped(Stopped::Dsa(cause)))
        }
        (SignatureAlgorithm::Ecdsa, PublicKey::Ec(key)) => {
            let digest = digest(algorithm).ok_or_else(named)?;
            let computed = digest.compute(&[message]);
            ecdsa::verify(key, signature, &computed).map_err(|cause| stopped(Stopped::Ecdsa(cause)))
        }
        (SignatureAlgorithm::EdDsa(stated), PublicKey::EdDsa(key)) if stated == key.curve => {
            // RFC 8032 signs the message rather than a digest of it, which is why this arm has no
            // `digest` call and why a structure signed with EdDSA states no hash.
            eddsa::verify(key, signature, &[message])
                .map_err(|cause| stopped(Stopped::EdDsa(cause)))
        }
        _ => Err(named()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::x509_fixtures::{CERTIFICATE, PKCS1_SIGNATURE, hex};
    use crate::pkcs1;
    use pdf_pki::x509::{PublicKey, parse};

    /// The key this certificate carries is the key that verifies the signature `pkcs1` tests.
    ///
    /// The two modules are only joined here, and this is the join that matters: a certificate
    /// reader that produced a *plausible* modulus would pass every assertion above.
    #[test]
    fn the_key_read_out_of_a_certificate_verifies_a_signature_made_with_it() {
        let bytes = hex(CERTIFICATE);
        let certificate = parse(&bytes).expect("a certificate");
        let PublicKey::Rsa(key) = certificate.public_key else {
            panic!("rsaEncryption");
        };
        let signature = hex(PKCS1_SIGNATURE);
        let digest = crate::cms::Digest::Sha256.compute(&[b"the signed bytes"]);
        assert_eq!(
            pkcs1::verify(key, &signature, crate::cms::Digest::Sha256, &digest),
            Ok(true)
        );
    }

    /// A refusal names what stopped it: a pair this program does not compute by the algorithm
    /// alone, and a computed one by the algorithm and the scheme's own reason — here a signature
    /// shorter than the modulus, which RFC 8017 section 8.2.2 step 1 refuses before any
    /// arithmetic.
    #[test]
    fn a_signature_not_verified_says_whether_the_pair_or_the_scheme_stopped_it() {
        let bytes = hex(CERTIFICATE);
        let certificate = parse(&bytes).expect("a certificate");
        let algorithm =
            pdf_pki::x509::dotted(certificate.signature_algorithm).expect("a readable identifier");
        assert_eq!(
            super::verify(
                certificate.tbs,
                certificate.signature_algorithm,
                certificate.signature_parameters,
                &[0x01, 0x02, 0x03],
                certificate.public_key,
            ),
            Err(super::Unverified::Stopped {
                algorithm,
                cause: super::Stopped::Rsa(pkcs1::Pkcs1Error::SignatureLength),
            })
        );
        assert_eq!(
            super::verify(
                certificate.tbs,
                &[0x2A, 0x03],
                None,
                certificate.signature,
                certificate.public_key,
            ),
            Err(super::Unverified::NotComputed("1.2.3".to_owned()))
        );
    }
}
