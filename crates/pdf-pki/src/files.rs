//! The files certificates are handed from person to person in.
//!
//! A certificate is DER, and a file of one is that or the same in base64 between two lines that name
//! it (RFC 7468's textual encoding). An address book or a mail program also writes RFC 5652's
//! `SignedData` with nothing signed and only its `certificates` in it, the file whose name ends in
//! `p7b` or `p7c`, either way round.
//!
//! What a certificate *says* is [`crate::x509`]'s. This module only finds where one begins.

use crate::der::{INTEGER, OBJECT_IDENTIFIER, Reader, SEQUENCE};

/// RFC 5652 section 5.1's `id-signedData`, 1.2.840.113549.1.7.2.
const ID_SIGNED_DATA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02];

/// The most certificates one file is read for: a budget on a list a stranger wrote.
const MOST: usize = 4096;

/// Why a file is not one person's certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum NotOne {
    /// It holds no certificate this module finds.
    #[error("it holds no certificate")]
    None,
    /// It holds a private key, alone or in the locked file a person keeps their own in (RFC 7292's
    /// `PFX`, whose name ends in `p12` or `pfx`).
    #[error("it holds a private key, which is its owner's alone, and not a certificate to hand on")]
    PrivateKey,
    /// It holds the certificates of several people.
    #[error("it holds {0} certificates of different people")]
    Several(usize),
}

/// The certificate of the one person `bytes` are about, as DER.
///
/// A file may hold beside it the certificates of the authorities that vouch for it. They are those
/// that say of themselves that they are one (RFC 5280 section 4.2.1.9's `cA`), and they are left out
/// where a person's is there.
///
/// # Errors
///
/// [`NotOne`].
pub fn of_one_person(bytes: &[u8]) -> Result<Vec<u8>, NotOne> {
    let mut found = everything_in(bytes)?;
    found.sort_unstable();
    found.dedup();
    let of_a_person = |der: &Vec<u8>| {
        crate::x509::parse(der).is_ok_and(|certificate| {
            !certificate
                .extensions
                .basic_constraints
                .is_some_and(|constraints| constraints.ca)
        })
    };
    if found.iter().any(of_a_person) {
        found.retain(of_a_person);
    }
    match found.len() {
        0 => Err(NotOne::None),
        // not a repair: the arm is taken where there is exactly one.
        1 => found.pop().ok_or(NotOne::None),
        several => Err(NotOne::Several(several)),
    }
}

/// Every certificate `bytes` hold, in any of the forms the module names.
fn everything_in(bytes: &[u8]) -> Result<Vec<Vec<u8>>, NotOne> {
    if bytes.first() == Some(&SEQUENCE) {
        // Each of the structures that begin so has a first member of its own: a certificate its
        // `tbsCertificate`, RFC 5652's `ContentInfo` an identifier, and a private key and a `PFX`
        // a version.
        let first = Reader::new(bytes)
            .and_then(|mut reader| reader.next_value())
            .ok()
            .flatten()
            .and_then(|outer| outer.children().ok()?.next_value().ok()?);
        return match first.map(|first| first.identifier) {
            Some(OBJECT_IDENTIFIER) => Ok(in_signed_data(bytes).unwrap_or_default()),
            Some(INTEGER) => Err(NotOne::PrivateKey),
            _ => Ok(vec![bytes.to_vec()]),
        };
    }
    let mut found = blocks(bytes, "CERTIFICATE");
    for label in ["PKCS7", "CMS"] {
        for block in blocks(bytes, label) {
            found.extend(in_signed_data(&block).unwrap_or_default());
        }
    }
    if found.is_empty() && String::from_utf8_lossy(bytes).contains("PRIVATE KEY-----") {
        return Err(NotOne::PrivateKey);
    }
    Ok(found)
}

/// Every certificate one file holds, as DER: the file itself, or each PEM block in it.
///
/// X.690 clause 8.1.2's identifier octet for a constructed `SEQUENCE` is `0x30`, and RFC 5280
/// section 4.1 makes a `Certificate` one, so a file starting with it is offered whole and read by
/// [`crate::x509`], which is the only thing entitled to decide whether it is a certificate.
#[must_use]
pub fn certificates(bytes: &[u8]) -> Vec<Vec<u8>> {
    if bytes.first() == Some(&SEQUENCE) {
        return vec![bytes.to_vec()];
    }
    blocks(bytes, "CERTIFICATE")
}

/// The `certificates [0] IMPLICIT CertificateSet` of RFC 5652 section 5.1's `SignedData`; of section
/// 10.2.2's alternatives only the plain certificate, a `SEQUENCE`, is one.
fn in_signed_data(bytes: &[u8]) -> Option<Vec<Vec<u8>>> {
    let info = Reader::new(bytes).ok()?.next_value().ok()??;
    let mut members = info.children().ok()?;
    if members.next_value().ok()??.object_identifier() != Some(ID_SIGNED_DATA) {
        return None;
    }
    let content = members.next_value().ok()??;
    let signed = content.children().ok()?.next_value().ok()??;
    let mut members = signed.children().ok()?;
    while let Some(member) = members.next_value().ok()? {
        if !member.is_context(0) {
            continue;
        }
        let mut out = Vec::new();
        let mut set = member.children().ok()?;
        while let Some(certificate) = set.next_value().ok()? {
            if certificate.identifier == SEQUENCE && out.len() < MOST {
                out.push(certificate.encoding().to_vec());
            }
        }
        return Some(out);
    }
    None
}

/// What stands between the lines that begin and end each block called `label`, decoded.
///
/// RFC 7468 is what the lines are defined by and this tree does not hold it, so this is written to
/// the shape the format has in practice: text before and between blocks is skipped, and a block that
/// is no base64 is one certificate lost rather than a file rejected.
fn blocks(bytes: &[u8], label: &str) -> Vec<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let text = String::from_utf8_lossy(bytes);
    let mut out = Vec::new();
    let mut rest = text.as_ref();
    while let Some((_, after)) = rest.split_once(&begin) {
        let Some((body, next)) = after.split_once(&end) else {
            break;
        };
        if out.len() >= MOST {
            break;
        }
        out.extend(base64(body));
        rest = next;
    }
    out
}

/// RFC 4648 section 4's alphabet, decoded, with whitespace skipped and anything else refusing.
///
/// Written here rather than taken from a package because it is thirty lines and the alternative is
/// a dependency on the path that reads a stranger's file.
#[must_use]
pub fn base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut accumulator: u32 = 0;
    let mut bits = 0_u32;
    let mut padding = 0_usize;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => u32::from(byte.wrapping_sub(b'A')),
            b'a'..=b'z' => u32::from(byte.wrapping_sub(b'a')).saturating_add(26),
            b'0'..=b'9' => u32::from(byte.wrapping_sub(b'0')).saturating_add(52),
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                padding = padding.saturating_add(1);
                continue;
            }
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            _ => return None,
        };
        if padding > 0 {
            return None;
        }
        accumulator = (accumulator << 6) | value;
        bits = bits.saturating_add(6);
        if bits >= 8 {
            bits = bits.saturating_sub(8);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the shift leaves exactly the eight bits this takes"
            )]
            out.push((accumulator >> bits) as u8);
        }
    }
    // The leftover bits must be the zero padding RFC 4648 section 3.5 requires, not data: a block
    // whose final group carries bits nobody encoded is not base64 this reader will act on.
    let mask = 1_u32.checked_shl(bits).unwrap_or(1).saturating_sub(1);
    (bits == 0 || accumulator & mask == 0).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{NotOne, certificates, of_one_person};

    macro_rules! person {
        ($name:literal) => {
            &include_bytes!(concat!("../tests/people/", $name))[..]
        };
    }

    /// Each form a certificate is handed on in gives the same one, and an authority's beside it is
    /// not taken for the person's.
    #[test]
    fn a_person_is_found_in_each_form_of_file() {
        let anna = person!("anna.cer");
        for file in [
            anna,
            person!("anna.pem"),
            person!("anna-and-authority.pem"),
            person!("anna-and-authority.p7b"),
            person!("anna-and-authority.p7b.pem"),
        ] {
            assert_eq!(of_one_person(file).as_deref(), Ok(anna));
        }
        assert_eq!(certificates(person!("two-people.pem")).len(), 2);
    }

    /// A file that is not one person's says which of the three it is.
    #[test]
    fn what_is_not_one_certificate_says_so() {
        assert_eq!(
            of_one_person(person!("two-people.pem")),
            Err(NotOne::Several(2))
        );
        assert_eq!(
            of_one_person(person!("anna.key.der")),
            Err(NotOne::PrivateKey)
        );
        assert_eq!(
            of_one_person(b"-----BEGIN ENCRYPTED PRIVATE KEY-----\nAA==\n"),
            Err(NotOne::PrivateKey)
        );
        for nothing in [&b""[..], b"a letter", b"-----BEGIN CERTIFICATE-----\n!"] {
            assert_eq!(of_one_person(nothing), Err(NotOne::None));
        }
    }
}
