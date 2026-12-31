//! Envelopes this program wrote, opened by the reading half, and the certificates none is written for.
//!
//! What a sealed envelope has to be is what [`crate::enveloped`] reads of RFC 5652, and that reader is
//! pinned by the RFCs' own vectors and by envelopes other programs wrote; so an envelope it opens for
//! each recipient, to the octets that were sealed, is one. The people are `tests/people/make.sh`'s.

use super::{SealError, Unservable, key_of, seal};
use crate::enveloped::{EnvelopeError, RecipientInfo, parse};
use crate::key::PrivateKey;
use crate::x509;

macro_rules! person {
    ($name:literal) => {
        &include_bytes!(concat!("../../../tests/people/", $name))[..]
    };
}

/// §7.6.5.3's 24 octets, or as many as anybody seals.
const CONTENT: &[u8] = b"twenty octets of seed\xff\xff\xfc";

/// Octets that differ from each other and from call to call, so that a test says the same each time.
fn counting() -> impl FnMut(&mut [u8]) -> bool {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    move |out: &mut [u8]| {
        for octet in out {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *octet = state.to_be_bytes()[3];
        }
        true
    }
}

/// Everybody a list names opens it with their own key, whichever family it is of, and nobody else
/// is in it.
#[test]
fn each_recipient_opens_the_envelope_and_another_does_not() {
    let people = [
        (person!("anna.cer"), person!("anna.key.der")),
        (person!("ben.cer"), person!("ben.key.der")),
        (person!("carla.cer"), person!("carla.key.der")),
        (person!("dora.cer"), person!("dora.key.der")),
    ];
    let certificates: Vec<_> = people
        .iter()
        .map(|(certificate, _)| x509::parse(certificate).unwrap())
        .collect();
    let sealed = seal(CONTENT, &certificates, &mut counting()).unwrap();
    assert_eq!(crate::der::is_canonical(&sealed), Ok(None));
    let envelope = parse(&sealed).unwrap();
    assert_eq!(envelope.recipients.len(), 4);
    for (certificate, (_, key)) in certificates.iter().zip(people) {
        let key = PrivateKey::from_der(key).unwrap();
        assert_eq!(envelope.open(certificate, &key).unwrap(), CONTENT);
    }
    let emil = x509::parse(person!("emil.cer")).unwrap();
    let key = PrivateKey::from_der(person!("emil.key.der")).unwrap();
    assert_eq!(
        envelope.open(&emil, &key),
        Err(EnvelopeError::NotARecipient)
    );
    // Nor does another's key open an entry that is not its own.
    assert_eq!(
        envelope.open(&certificates[0], &key),
        Err(EnvelopeError::Decryption)
    );
}

/// Every curve the reader computes on, over the certificates its own tests are written with.
#[test]
fn an_envelope_opens_on_each_of_the_six_curves() {
    macro_rules! on {
        ($curve:literal) => {
            (
                &include_bytes!(concat!(
                    "../../../tests/envelopes/kari/",
                    $curve,
                    ".cert.der"
                ))[..],
                &include_bytes!(concat!("../../../tests/envelopes/kari/", $curve, ".p8.der"))[..],
            )
        };
    }
    for (certificate, key) in [
        on!("p256"),
        on!("p384"),
        on!("p521"),
        on!("bp256"),
        on!("bp384"),
        on!("bp512"),
    ] {
        let certificate = x509::parse(certificate).unwrap();
        let key = PrivateKey::from_der(key).unwrap();
        let sealed = seal(CONTENT, std::slice::from_ref(&certificate), &mut counting()).unwrap();
        assert_eq!(
            parse(&sealed).unwrap().open(&certificate, &key).unwrap(),
            CONTENT
        );
    }
}

/// RFC 5652 section 6.1: the version is 0 for key transports by issuer and serial number alone, and
/// 2 where a key agreement is among them; and nothing is said of who was named first.
#[test]
fn the_version_and_the_order_are_the_standards() {
    let version = |sealed: &[u8]| {
        let mut content = crate::der::Reader::new(sealed)
            .unwrap()
            .next_value()
            .unwrap()
            .unwrap()
            .children()
            .unwrap();
        content.next_value().unwrap();
        let enveloped = content.next_value().unwrap().unwrap().children();
        let enveloped = enveloped.unwrap().next_value().unwrap().unwrap();
        enveloped
            .children()
            .unwrap()
            .next_value()
            .unwrap()
            .unwrap()
            .contents
            .to_vec()
    };
    let anna = x509::parse(person!("anna.cer")).unwrap();
    let ben = x509::parse(person!("ben.cer")).unwrap();
    let transported = seal(CONTENT, &[anna], &mut counting()).unwrap();
    assert_eq!(version(&transported), [0]);
    for both in [[anna, ben], [ben, anna]] {
        let sealed = seal(CONTENT, &both, &mut counting()).unwrap();
        assert_eq!(version(&sealed), [2]);
        let kinds = parse(&sealed).unwrap().recipients;
        assert!(matches!(
            kinds.as_slice(),
            [
                RecipientInfo::KeyTransport { .. },
                RecipientInfo::KeyAgreement(_)
            ]
        ));
    }
}

/// Who cannot be served is said before anything is drawn, each for the reason that is theirs.
#[test]
fn a_certificate_nothing_can_be_encrypted_for_is_refused_by_name() {
    let why = |certificate: &[u8]| {
        let certificate = x509::parse(certificate).unwrap();
        let why = key_of(&certificate).unwrap_err();
        let mut never = |_: &mut [u8]| panic!("nothing is drawn for a list that is refused");
        assert_eq!(
            seal(
                CONTENT,
                &[x509::parse(person!("anna.cer")).unwrap(), certificate],
                &mut never
            ),
            Err(SealError::Recipient {
                at: 1,
                why: why.clone()
            })
        );
        why
    };
    assert_eq!(
        why(person!("signs.cer")),
        Unservable::Usage("keyEncipherment")
    );
    assert_eq!(why(person!("web.cer")), Unservable::Purpose);
    assert!(matches!(why(person!("agrees.cer")), Unservable::Usage(_)));
    assert_eq!(
        why(person!("edwards.cer")),
        Unservable::Kind("an Ed25519 key, which only signs".to_owned())
    );
    assert_eq!(
        why(person!("curve.cer")),
        Unservable::Kind("an elliptic-curve key on the curve 1.3.132.0.10".to_owned())
    );
    assert_eq!(
        why(person!("condition.cer")),
        Unservable::Condition("1.3.6.1.4.1.99999.1".to_owned())
    );
}

/// RFC 5280 leaves all of these: a certificate for mail beside another purpose, one with no
/// extension about it, one out of its time, and a short key.
#[test]
fn a_certificate_that_is_only_worth_a_word_is_served() {
    for certificate in [
        person!("emil.cer"),
        person!("carla.cer"),
        person!("past.cer"),
        person!("future.cer"),
        person!("short.cer"),
    ] {
        assert!(key_of(&x509::parse(certificate).unwrap()).is_ok());
    }
}

/// A list of nobody, and a source that has nothing unpredictable to give, write nothing.
#[test]
fn an_envelope_for_nobody_or_out_of_nothing_is_none() {
    assert_eq!(seal(CONTENT, &[], &mut counting()), Err(SealError::Nobody));
    for certificate in [person!("anna.cer"), person!("ben.cer")] {
        let certificate = x509::parse(certificate).unwrap();
        for given in 0..3 {
            // The key, the vector and what the recipient's own entry is made with.
            let mut left = given;
            let mut runs_dry = |out: &mut [u8]| {
                out.fill(0x5A);
                left -= 1;
                left >= 0
            };
            assert_eq!(
                seal(CONTENT, &[certificate], &mut runs_dry),
                Err(SealError::Random)
            );
        }
    }
}

/// RFC 8017 section 7.2.1 step 1 and section 3.1: a modulus with no room for the key, an even one,
/// and an exponent of one, under which the message would stand in the file as it is.
#[test]
fn an_rsa_key_that_is_none_takes_nothing() {
    use crate::rsa::{RsaError, encrypt, takes};
    use crate::x509::RsaPublicKey;
    let key = |modulus: &'static [u8], exponent: &'static [u8]| RsaPublicKey { modulus, exponent };
    let odd = &[0xFF; 43];
    assert!(takes(&key(odd, &[3]), 32));
    for (key, why) in [
        (key(&[0xFF; 42], &[3]), RsaError::MessageTooLong),
        (key(odd, &[1]), RsaError::PublicKey),
        (key(odd, &[4]), RsaError::PublicKey),
        (key(&[0xFE; 43], &[3]), RsaError::PublicKey),
    ] {
        assert!(!takes(&key, 32));
        assert_eq!(encrypt(&key, &[7; 32], &mut counting()), Err(why));
    }
}
