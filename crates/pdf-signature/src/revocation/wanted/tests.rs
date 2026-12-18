use super::{GET_LIMIT, base64, get_url, request};
use crate::der::{INTEGER, OCTET_STRING, Reader, SEQUENCE, Value};
use crate::revocation::Material;
use crate::trust::{PathInputs, Purpose, Trust, TrustAnchors, validate_constrained};
use crate::x509::{self, Instant};

const ROOT: &[u8] = include_bytes!("../../../tests/fixtures/fetched_revocation/root.der");
const LEAF: &[u8] = include_bytes!("../../../tests/fixtures/fetched_revocation/leaf.der");
const CRL: &[u8] = include_bytes!("../../../tests/fixtures/fetched_revocation/crl.der");
const OPENSSL_REQUEST: &[u8] =
    include_bytes!("../../../tests/fixtures/fetched_revocation/ocsp-request.der");
const HOST_TIME: &str =
    include_str!("../../../tests/fixtures/fetched_revocation/host-time-unix.txt");

fn at() -> Instant {
    Instant::from_unix_seconds(HOST_TIME.trim().parse().expect("a Unix instant"))
}

/// The one `CertID` inside an `OCSPRequest`, as its four members' values.
fn cert_id(request: &[u8]) -> Vec<Value<'_>> {
    let mut value = Reader::new(request)
        .and_then(|mut reader| reader.next_value())
        .expect("DER")
        .expect("an OCSPRequest");
    // OCSPRequest > TBSRequest > requestList > Request > CertID.
    for _ in 0..4 {
        value = value
            .children()
            .and_then(|mut children| children.next_value())
            .expect("DER")
            .expect("the first member");
    }
    let mut members = value.children().expect("DER");
    std::iter::from_fn(|| members.next_value().expect("DER")).collect()
}

/// A signer whose status nothing answered names its issuer's CRL and responder, and the responder's
/// URL carries RFC 6960 Appendix A.1's request.
#[test]
fn a_signer_nothing_answered_names_its_distribution_point_and_its_responder() {
    let root = x509::parse(ROOT).expect("the root");
    let leaf = x509::parse(LEAF).expect("the signer");
    let anchors = TrustAnchors::of(&[root]);
    let material = Material::default();
    let validation = validate_constrained(
        &leaf,
        &[],
        &anchors,
        &material,
        at(),
        Purpose::Unstated,
        &PathInputs::default(),
    );
    assert!(
        matches!(validation.trust, Trust::Anchored { length: 1, .. }),
        "{:?}",
        validation.trust
    );
    let [wanted] = validation.wanted.as_slice() else {
        panic!("one certificate on the path: {:?}", validation.wanted);
    };
    assert_eq!(wanted.position, 0);
    assert_eq!(wanted.serial_number, leaf.serial_number);
    assert_eq!(wanted.crls, ["http://crl.example.test/root.crl"]);
    let [ocsp] = wanted.ocsp.as_slice() else {
        panic!("one responder: {:?}", wanted.ocsp);
    };
    let encoded = ocsp
        .strip_prefix("http://ocsp.example.test/responder/")
        .expect("Appendix A.1's {url}/");
    assert!(
        !encoded.contains(['+', '/', '=']),
        "base 64's three reserved characters are percent-encoded: {encoded}"
    );
    let subject = crate::revocation::Subject {
        issuer: leaf.issuer,
        serial_number: leaf.serial_number,
        issuer_name: root.subject_encoding,
        issuer_key_bits: root.public_key_bits,
        issuer_key: root.public_key,
        issuer_key_usage: root.extensions.key_usage,
        position: 0,
        scope: crate::revocation::Scope::of(&leaf),
    };
    let composed = request(&subject);
    assert!(composed.len() < GET_LIMIT, "small enough for a GET");
    assert_eq!(
        get_url("http://ocsp.example.test/responder", &composed).as_deref(),
        Some(ocsp.as_str())
    );
    // RFC 6960 section 4.1.1's three CertID values, each from the input the section names for it
    // (`cert_id_inputs`): the SHA-1 digest of the DER encoding of the issuer's name in the
    // certificate being checked, the SHA-1 digest of the issuer certificate's public key, and the
    // certificate's serial number. OpenSSL's request for the same pair (`ocsp-request.der`, the
    // fixture's README) holds the same three values; it is evidence that this reading agrees with
    // another, and the assertion does not rest on it.
    let (issuer_name, issuer_key, serial) = cert_id_inputs(LEAF, ROOT);
    let ours = cert_id(&composed);
    assert_eq!(ours.len(), 4);
    assert_eq!(
        (ours[1].identifier, ours[1].contents),
        (OCTET_STRING, sha1(issuer_name).as_slice()),
        "issuerNameHash"
    );
    assert_eq!(
        (ours[2].identifier, ours[2].contents),
        (OCTET_STRING, sha1(issuer_key).as_slice()),
        "issuerKeyHash"
    );
    assert_eq!(
        (ours[3].identifier, ours[3].contents),
        (INTEGER, serial),
        "serialNumber"
    );
}

/// SHA-1, as this crate computes it, checked first against the one-block example of FIPS 180-2
/// Appendix A.1, which NIST's published examples for FIPS 180-4 repeat: the message "abc" digests
/// to `a9993e36 4706816a ba3e2571 7850c26c 9cd0d89d`.
fn sha1(message: &[u8]) -> Vec<u8> {
    assert_eq!(
        crate::cms::Digest::Sha1.compute(&[b"abc"]),
        [
            0xA9, 0x99, 0x3E, 0x36, 0x47, 0x06, 0x81, 0x6A, 0xBA, 0x3E, 0x25, 0x71, 0x78, 0x50,
            0xC2, 0x6C, 0x9C, 0xD0, 0xD8, 0x9D,
        ]
    );
    crate::cms::Digest::Sha1.compute(&[message])
}

/// The three inputs RFC 6960 section 4.1.1 names for a `CertID` about `certificate`, issued by
/// `issuer`, sliced from the two certificates' DER by RFC 5280 section 4.1's structure rather than
/// read through the parser the request is composed from:
///
/// - `issuerNameHash` is over "the issuer's distinguished name", "calculated over the DER
///   encoding of the issuer's name field in the certificate being checked" — `certificate`'s
///   `tbsCertificate.issuer`, its whole encoding;
/// - `issuerKeyHash` is over "the value (excluding tag and length) of the subject public key
///   field in the issuer's certificate" — `issuer`'s `subjectPublicKeyInfo.subjectPublicKey`.
///   That field is a `BIT STRING`, whose contents octets are an initial octet stating the number
///   of unused bits followed by the octets of the value (ITU-T X.690 clause 8.6.2), so the value
///   is what follows the initial octet;
/// - `serialNumber` is "the serial number of the certificate for which status is being
///   requested" — `certificate`'s `tbsCertificate.serialNumber`'s contents.
fn cert_id_inputs<'a>(certificate: &'a [u8], issuer: &'a [u8]) -> (&'a [u8], &'a [u8], &'a [u8]) {
    /// `TBSCertificate`'s members in order: `version` (the explicit `[0]`), `serialNumber`,
    /// `signature`, `issuer`, `validity`, `subject`, `subjectPublicKeyInfo`.
    fn tbs_members(encoded: &[u8]) -> Vec<Value<'_>> {
        let certificate = Reader::new(encoded)
            .and_then(|mut reader| reader.next_value())
            .expect("DER")
            .expect("a Certificate");
        let tbs = certificate
            .children()
            .and_then(|mut children| children.next_value())
            .expect("DER")
            .expect("a tbsCertificate");
        let mut members = tbs.children().expect("DER");
        let members: Vec<Value<'_>> =
            std::iter::from_fn(|| members.next_value().expect("DER")).collect();
        assert_eq!(members.first().map(|first| first.identifier), Some(0xA0));
        members
    }
    let checked = tbs_members(certificate);
    let (serial, name) = (checked[1], checked[3]);
    assert_eq!((serial.identifier, name.identifier), (INTEGER, SEQUENCE));
    let key_info = tbs_members(issuer)[6];
    let mut key_fields = key_info.children().expect("DER");
    let _algorithm = key_fields.next_value().expect("DER");
    let key = key_fields
        .next_value()
        .expect("DER")
        .expect("a subjectPublicKey");
    assert_eq!(key.identifier, 0x03, "a BIT STRING");
    let (unused, value) = key.contents.split_first().expect("an initial octet");
    assert_eq!(*unused, 0, "a key's bits fill its octets");
    (name.encoding(), value, serial.contents)
}

/// OpenSSL's request for the same certificate holds the same three `CertID` values as section
/// 4.1.1's inputs give — evidence that the reading agrees with another implementation's. The
/// algorithm identifiers differ by RFC 3370 section 2.1's NULL, which OpenSSL writes and this
/// crate omits, so only the three values are compared.
#[test]
fn openssls_request_agrees_with_section_4_1_1s_inputs() {
    let (issuer_name, issuer_key, serial) = cert_id_inputs(LEAF, ROOT);
    let theirs = cert_id(OPENSSL_REQUEST);
    assert_eq!(theirs.len(), 4);
    assert_eq!(theirs[1].contents, sha1(issuer_name).as_slice());
    assert_eq!(theirs[2].contents, sha1(issuer_key).as_slice());
    assert_eq!(theirs[3].contents, serial);
}

/// A signer the material answers as good is wanted nowhere.
#[test]
fn a_signer_a_current_crl_answers_is_wanted_nowhere() {
    let root = x509::parse(ROOT).expect("the root");
    let leaf = x509::parse(LEAF).expect("the signer");
    let anchors = TrustAnchors::of(&[root]);
    let material = Material::read(&[CRL], &[]);
    let validation = validate_constrained(
        &leaf,
        &[],
        &anchors,
        &material,
        at(),
        Purpose::Unstated,
        &PathInputs::default(),
    );
    assert!(
        matches!(
            validation.trust,
            Trust::Anchored {
                revocation: crate::revocation::Revocation::Good { .. },
                ..
            }
        ),
        "{:?}",
        validation.trust
    );
    assert!(validation.wanted.is_empty(), "{:?}", validation.wanted);
}

/// RFC 4648 section 10's test vectors.
#[test]
fn base_64_is_rfc_4648s() {
    for (input, output) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(base64(input.as_bytes()), output);
    }
}

/// A request at Appendix A.1's 255 bytes is not sent as a GET.
#[test]
fn a_request_past_the_get_bound_names_no_url() {
    assert_eq!(get_url("http://r/", &[0; GET_LIMIT]), None);
    assert_eq!(
        get_url("http://r/", &[0xFB]).as_deref(),
        Some("http://r/%2Bw%3D%3D")
    );
}
