//! Who signed, who issued the certificate and which time an embedded timestamp states, as the signature's
//! own value says (ADR 11653).
//!
//! `/Name` and `/M` are what the signing program wrote into the dictionary, and many write neither. The
//! signature's value says it better: §12.8.3.3's CMS object carries the signer's certificate, whose
//! subject and issuer are names; its `signingTime` attribute is the signer's clock; and its
//! `signature-time-stamp` attribute (§12.8.3.3.1), or a document timestamp's own value (§12.8.5), is a
//! token that states an instant (RFC 3161 section 2.4.2). All of it is gone from an archive with the value, so
//! the archive's statement repeats it.
//!
//! **Each is what the source states and nothing here is proved.** No path to an authority anybody trusts is
//! built, no revocation is asked and no token is verified, so every sentence says *states*.

use std::fmt::Write as _;
use std::time::{Duration, UNIX_EPOCH};

use pdf_signature::cms::{self, SignedData};
use pdf_signature::signature::{self, Signature};
use pdf_signature::timestamp;
use pdf_signature::trust::names;
use pdf_signature::{
    der,
    x509::{self, Instant},
};

/// The most characters of one name repeated, so that a name made to be long does not fill the page.
const MOST_OF_A_NAME: usize = 300;

/// What a certificate states of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatedCertificate {
    /// The subject: whose certificate it says it is.
    pub subject: String,
    /// The issuer: who it says issued it.
    pub issuer: String,
    /// Its serial number, hexadecimal: with the issuer, what finds it again (RFC 5280 section 4.1.2.2).
    pub serial: String,
    /// The first and the last instant it says it is good for.
    pub valid: Option<(String, String)>,
}

impl std::fmt::Display for StatedCertificate {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "{}, issued by {}, serial number {}",
            self.subject, self.issuer, self.serial
        )?;
        match &self.valid {
            Some((from, to)) => write!(out, ", for use from {from} to {to}"),
            None => Ok(()),
        }
    }
}

/// The instant a time-stamp token states, and whose certificate it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatedTime {
    /// The instant.
    pub at: String,
    /// The certificate of the authority that signed the token, where the token carries it.
    pub by: Option<StatedCertificate>,
}

/// What a signature's value states: see the module comment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatedByTheValue {
    /// The signer's certificate.
    pub certificate: Option<StatedCertificate>,
    /// The `signingTime` attribute.
    pub signing_time: Option<String>,
    /// The timestamp inside the value, or the value itself where it is a document timestamp.
    pub timestamp: Option<StatedTime>,
}

impl StatedByTheValue {
    /// What `value` states.
    pub(super) fn of(value: &Signature) -> Self {
        let certificate = value
            .signer_certificate()
            .as_deref()
            .and_then(certificate_in);
        value.signed_data().map_or_else(
            |_| Self {
                certificate: certificate.clone(),
                ..Self::default()
            },
            |cms| Self {
                certificate: certificate.clone(),
                ..Self::in_the_message(&cms, value.timestamp)
            },
        )
    }

    /// What the message itself states of time, `is_a_token` where it is a time-stamp token.
    fn in_the_message(cms: &SignedData<'_>, is_a_token: bool) -> Self {
        let timestamp = if is_a_token {
            time_of(cms)
        } else {
            cms.signature_timestamp
                .and_then(|token| cms::signed_data(token.encoding()).ok())
                .and_then(|token| time_of(&token))
        };
        Self {
            certificate: None,
            signing_time: cms
                .attribute(cms::ID_SIGNING_TIME)
                .filter(|attribute| attribute.signed)
                .and_then(|attribute| attribute.first.as_ref())
                .and_then(x509::read_time)
                .and_then(written),
            timestamp,
        }
    }

    /// Each thing stated, by what it is.
    #[must_use]
    pub fn each(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        if let Some(certificate) = &self.certificate {
            out.push(("Signer's certificate states", certificate.to_string()));
        }
        if let Some(at) = &self.signing_time {
            out.push(("Signer's clock states", at.clone()));
        }
        if let Some(time) = &self.timestamp {
            let mut said = time.at.clone();
            if let Some(by) = &time.by {
                let _ = write!(said, ", by the certificate of {by}");
            }
            out.push(("Embedded timestamp states", said));
        }
        out
    }
}

/// The instant `token` states and its signer's certificate.
fn time_of(token: &SignedData<'_>) -> Option<StatedTime> {
    let info = timestamp::token_of(token).ok()?;
    Some(StatedTime {
        at: written(info.gen_time)?,
        by: signature::signer_certificate(token)
            .and_then(|certificate| certificate_in(certificate.encoding())),
    })
}

/// What the certificate encoded in `bytes` states.
fn certificate_in(bytes: &[u8]) -> Option<StatedCertificate> {
    let encoded = der::Reader::new(bytes).ok()?.next_value().ok()??;
    let certificate = x509::read(encoded).ok()?;
    let serial = certificate
        .serial_number
        .iter()
        .take(MOST_OF_A_NAME / 2)
        .fold(String::new(), |mut serial, byte| {
            // Writing into a `String` cannot fail.
            let _ = write!(serial, "{byte:02X}");
            serial
        });
    Some(StatedCertificate {
        subject: name(certificate.subject),
        issuer: name(certificate.issuer),
        serial,
        valid: certificate
            .validity
            .and_then(|valid| Some((written(valid.not_before)?, written(valid.not_after)?))),
    })
}

/// `at` in ISO 8601's form in UTC; `None` before 1970, which no signature of a PDF file is.
fn written(at: Instant) -> Option<String> {
    let since = Duration::from_secs(u64::try_from(at.unix_seconds()).ok()?);
    pdf_model::xmp::instant(UNIX_EPOCH.checked_add(since)?)
}

/// A distinguished name as a person reads it: RFC 4514 section 3's short names, in the order written.
fn name(contents: &[u8]) -> String {
    let Ok(attributes) = names::attributes_of(contents) else {
        return "a name that cannot be read".to_owned();
    };
    let whole = attributes
        .iter()
        .map(|attribute| {
            format!(
                "{}={}",
                short_name(&attribute.kind),
                attribute.text.as_deref().unwrap_or("(not text)")
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    if whole.is_empty() {
        return "no name".to_owned();
    }
    whole
        .chars()
        .filter(|character| !character.is_control())
        .take(MOST_OF_A_NAME)
        .collect()
}

/// The short name of an attribute type, RFC 4514 section 3's and X.520's, or the identifier itself.
fn short_name(kind: &str) -> &str {
    match kind {
        "2.5.4.3" => "CN",
        "2.5.4.4" => "surname",
        "2.5.4.5" => "serialNumber",
        "2.5.4.6" => "C",
        "2.5.4.7" => "L",
        "2.5.4.8" => "ST",
        "2.5.4.10" => "O",
        "2.5.4.11" => "OU",
        "2.5.4.12" => "title",
        "2.5.4.42" => "givenName",
        "2.5.4.65" => "pseudonym",
        "2.5.4.97" => "organizationIdentifier",
        "1.2.840.113549.1.9.1" => "emailAddress",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A token of `pdf-signature`'s fixtures; `openssl ts -reply -token_in -text` says its time stamp is
    /// 18 November 2026, 14:08:25 GMT.
    const TOKEN: &[u8] =
        include_bytes!("../../../pdf-signature/tests/fixtures/token_path/token.der");

    /// A DER value of `tag` around `parts` (X.690 clause 8.1.3).
    fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
        let contents = parts.concat();
        let length = u32::try_from(contents.len()).expect("a small value");
        let mut out = vec![tag];
        if length < 0x80 {
            out.extend(length.to_be_bytes().last());
        } else {
            out.push(0x84);
            out.extend(length.to_be_bytes());
        }
        out.extend(contents);
        out
    }

    #[test]
    fn a_timestamp_inside_a_signature_and_the_signers_own_clock_are_read_apart() {
        // RFC 5652 section 5.3's SignerInfo with a signed `signingTime` (section 11.3) of 7 August 2026 and
        // RFC 3161 Appendix A's `signature-time-stamp` in its unsigned attributes, 1.2.840.113549.1.9.16.2.14.
        let sha_256 = der(
            0x30,
            &[&der(0x06, &[&[0x60, 0x86, 0x48, 0x01, 0x65, 3, 4, 2, 1]])],
        );
        let attribute =
            |oid: &[u8], value: &[u8]| der(0x30, &[&der(0x06, &[oid]), &der(0x31, &[value])]);
        let signing_time = attribute(cms::ID_SIGNING_TIME, &der(0x17, &[b"260807000000Z"]));
        let token = attribute(
            &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 9, 16, 2, 14],
            TOKEN,
        );
        let signer = der(
            0x30,
            &[
                &der(0x02, &[&[1]]),
                &der(0x30, &[&der(0x02, &[&[42]])]),
                &sha_256,
                &der(0xA0, &[&signing_time]),
                &sha_256,
                &der(0x04, &[&[0xDE, 0xAD]]),
                &der(0xA1, &[&token]),
            ],
        );
        let content = der(
            0x30,
            &[
                &der(0x02, &[&[1]]),
                &der(0x31, &[&sha_256]),
                &der(
                    0x30,
                    &[&der(
                        0x06,
                        &[&[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 7, 1]],
                    )],
                ),
                &der(0x31, &[&signer]),
            ],
        );
        let message = der(
            0x30,
            &[
                &der(0x06, &[&[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 1, 7, 2]]),
                &der(0xA0, &[&content]),
            ],
        );
        let cms = cms::signed_data(&message).expect("the message reads");
        let stated = StatedByTheValue::in_the_message(&cms, false);
        assert_eq!(stated.signing_time.as_deref(), Some("2026-08-07T00:00:00Z"));
        let time = stated.timestamp.expect("the token states an instant");
        assert_eq!(time.at, "2026-11-18T14:08:25Z");
        let token = cms::signed_data(TOKEN).expect("the token reads");
        assert_eq!(
            StatedByTheValue::in_the_message(&token, true)
                .timestamp
                .map(|time| time.at),
            Some("2026-11-18T14:08:25Z".to_owned())
        );
    }

    #[test]
    fn a_name_made_to_be_long_is_cut_and_one_that_does_not_read_is_said_to() {
        let long = "a".repeat(5_000);
        let entry = der(
            0x31,
            &[&der(
                0x30,
                &[&der(0x06, &[&[0x55, 4, 3]]), &der(0x0C, &[long.as_bytes()])],
            )],
        );
        assert_eq!(name(&entry).chars().count(), MOST_OF_A_NAME);
        assert_eq!(name(&[0xFF, 0x01]), "a name that cannot be read");
    }
}
