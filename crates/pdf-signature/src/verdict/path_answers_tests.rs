//! Each certificate of a path is held to the signature's time by itself, and what answers about
//! one is held to its own authority, over the hierarchy `tests/fixtures/path_answers/generate.py`
//! issued (EN 319 102-1 clause 5.5.4, ISO 32000-2 §12.8.3.4.8, RFC 5280 and RFC 6960).

use super::{Acceptance, Anchored, BestSignatureTime, Proof, Reservation, Timestamps, Verdict};
use crate::revocation::{Evidence, Material, Revocation, RevocationReason, Undetermined};
use crate::signature::{Authenticity, Integrity};
use crate::timestamp::{AskedAt, Authority, Time};
use crate::trust::{PathRefusal, Purpose, Trust, TrustAnchors, validate, validate_for};
use crate::x509::{self, Certificate, Instant};

/// One fixture's bytes.
macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("../../tests/fixtures/path_answers/", $name)).as_slice()
    };
}

/// The instant a token proves the signature existed at: 2026-10-01T00:00:00Z.
const STAMPED: Instant = Instant::from_unix_seconds(1_790_812_800);
/// A month later, the reader's clock.
const NOW: Instant = Instant::from_unix_seconds(1_793_491_200);
/// A day.
const DAY: i64 = 86_400;

/// A fixture certificate.
fn certificate(bytes: &'static [u8]) -> Certificate<'static> {
    x509::parse(bytes).expect("a fixture certificate")
}

/// What `lists` make of the signer's path, asked at `at`.
fn path(lists: &[&[u8]], at: Instant) -> Trust {
    let anchors = TrustAnchors::of(&[certificate(fixture!("root.der"))]);
    let material = Material::read(lists, &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    validate(
        &certificate(fixture!("leaf.der")),
        &[certificate(fixture!("ca.der"))],
        &anchors,
        &material,
        at,
    )
}

/// The verdict on an unchanged, verifying signature whose path is `trust`, proven at [`STAMPED`].
fn verdict(trust: &Trust, acceptance: Acceptance) -> Verdict {
    Verdict::reached(
        &Integrity::Unchanged {
            digest: crate::cms::Digest::Sha256,
        },
        &crate::verdict::Binding::whole(),
        &Authenticity::Verified {
            digest: crate::cms::Digest::Sha256,
            family: crate::signature::Family::Rsa,
            key_bits: 2048,
            over: crate::signature::Signed::SignedAttributes,
        },
        &Anchored::of(trust).expect("the path reaches the root"),
        acceptance,
        Timestamps::None,
        BestSignatureTime::now(NOW).proven_at(STAMPED, Proof::ADocumentTimestamp),
    )
}

/// **An authority revoked after the signature does not excuse a signer revoked before it**
/// (review 3201 T12). Clause 5.5.4 step 4) a) sets a revocation aside where it is "posterior to
/// best-signature-time"; the authority's is and the signer's is not. The control is the
/// authority's alone, which the clause does set aside.
#[test]
fn a_signer_revoked_before_the_signature_is_not_hidden_by_its_authoritys_later_revocation() {
    let both = path(
        &[fixture!("ca-later.crl"), fixture!("leaf-earlier.crl")],
        STAMPED,
    );
    assert_eq!(
        verdict(&both, Acceptance::UnknownRevocationAccepted),
        Verdict::Reserved(Reservation::Revoked {
            position: 0,
            from: Instant::from_unix_seconds(STAMPED.unix_seconds() - DAY)
        }),
        "{both:?}"
    );

    let authority_alone = path(&[fixture!("ca-later.crl")], STAMPED);
    assert!(
        verdict(&authority_alone, Acceptance::UnknownRevocationAccepted)
            .valid()
            .is_some(),
        "{authority_alone:?}"
    );
    // And the signer nothing answers about is still unanswered beside it, for a host that asks
    // for an answer.
    assert!(matches!(
        verdict(&authority_alone, Acceptance::RevocationMustBeGood),
        Verdict::Reserved(Reservation::RevocationUndetermined { .. })
    ));
}

/// The same with the signer held rather than revoked: clause 5.2.6.4 step 4) c) makes a hold
/// `TRY_LATER`, whatever became of the authority afterwards.
#[test]
fn a_signer_on_hold_is_not_hidden_by_its_authoritys_later_revocation() {
    let trust = path(
        &[fixture!("ca-later.crl"), fixture!("leaf-held.crl")],
        STAMPED,
    );
    assert_eq!(
        verdict(&trust, Acceptance::UnknownRevocationAccepted),
        Verdict::Reserved(Reservation::RevocationUndetermined {
            why: Undetermined::OnHold {
                since: Instant::from_unix_seconds(STAMPED.unix_seconds() - DAY)
            }
        }),
        "{trust:?}"
    );
}

/// A token's time over the path `lists` make, its authority asked about as `asked_at` says.
fn token_time(lists: &[&[u8]], asked_at: AskedAt) -> Time {
    let Trust::Anchored {
        revocation,
        each,
        keys,
        responders,
        ..
    } = path(lists, asked_at.instant())
    else {
        panic!("the path reaches the root");
    };
    Time::Established {
        at: STAMPED,
        accuracy: None,
        revocation,
        each,
        asked_at,
        through: Authority::ReadersAnchor,
        keys,
        responders,
    }
}

/// **§12.8.3.4.8 asks "each certificate of the certification path of the timestamping unit's
/// certificate"**: its authority superseded after the token leaves the time usable, and the unit's
/// own compromised key, or its revocation before the token, does not, whichever is the worse
/// answer.
#[test]
fn a_tokens_time_is_usable_only_where_every_certificate_of_its_path_lets_it_be() {
    let now = AskedAt::TheCallersInstant(NOW);
    let later = fixture!("ca-later.crl");
    assert_eq!(token_time(&[later], now).usable(), Some(STAMPED));
    for signer in [
        fixture!("leaf-compromised.crl"),
        fixture!("leaf-earlier.crl"),
        fixture!("leaf-held.crl"),
    ] {
        let time = token_time(&[later, signer], now);
        assert_eq!(time.usable(), None, "{time:?}");
    }
}

/// §12.8.5.3 asks an earlier document timestamp's path about a compromise "at the time when the
/// new timestamp token has been applied to the document", so one the authority dates after that
/// leaves the earlier token what it was, and one dated before it does not.
#[test]
fn a_compromise_after_a_later_timestamp_leaves_the_earlier_one_usable() {
    let asked = |days: i64| AskedAt::ALaterTimestamp {
        at: Instant::from_unix_seconds(STAMPED.unix_seconds() + days * DAY),
        link: 1,
    };
    let compromised = [fixture!("leaf-compromised.crl")];
    let before = Time::Established {
        at: STAMPED,
        accuracy: None,
        revocation: Revocation::Revoked {
            at: Instant::from_unix_seconds(STAMPED.unix_seconds() + DAY),
            invalid_from: None,
            reason: Some(RevocationReason::KeyCompromise),
            from: Evidence::CertificateRevocationList,
            position: 0,
        },
        each: Vec::new(),
        asked_at: asked(0),
        through: Authority::ReadersAnchor,
        keys: Vec::new(),
        responders: Vec::new(),
    };
    assert_eq!(before.usable(), Some(STAMPED));
    assert_eq!(token_time(&compromised, asked(3)).usable(), None);
}

/// **A signer's `extKeyUsage` naming only other purposes is refused by name** (review 3201 T09,
/// RFC 5280 section 4.2.1.12). Email protection is what RFC 9336 section 1 records document
/// signers are issued under, and a purpose nobody has named to this program may be a vendor's for
/// documents, so neither is refused.
#[test]
fn a_signer_whose_extended_key_usage_names_only_other_purposes_is_refused_by_name() {
    let anchors = TrustAnchors::of(&[certificate(fixture!("root.der"))]);
    let asked = |leaf: &'static [u8], purpose| {
        validate_for(
            &certificate(leaf),
            &[certificate(fixture!("ca.der"))],
            &anchors,
            &Material::none(),
            STAMPED,
            purpose,
        )
    };
    for other in [fixture!("leaf-timestamping.der"), fixture!("leaf-tls.der")] {
        let trust = asked(other, Purpose::DocumentSigning);
        let Trust::Refused { refusal, .. } = &trust else {
            panic!("{trust:?}");
        };
        assert_eq!(
            *refusal,
            PathRefusal::ExtendedKeyUsageForbidsDocumentSigning
        );
        assert!(refusal.to_string().contains("extKeyUsage"), "{refusal}");
        assert!(matches!(
            asked(other, Purpose::Unstated),
            Trust::Anchored { .. }
        ));
    }
    for admitted in [
        fixture!("leaf.der"),
        fixture!("leaf-email.der"),
        fixture!("leaf-vendor.der"),
    ] {
        assert!(matches!(
            asked(admitted, Purpose::DocumentSigning),
            Trust::Anchored { .. }
        ));
    }
}

/// **A delegated responder's certificate is relied on inside its validity period** (review 3201
/// T14): RFC 5280 section 6.1.3 (a)(2), asked at the `producedAt` the delegate signed. The control
/// is the same answer by a delegate whose certificate had not ended.
#[test]
fn an_answer_by_a_responder_whose_certificate_had_ended_is_refused_by_its_own_reason() {
    let anchors = TrustAnchors::of(&[certificate(fixture!("ca.der"))]);
    let answered = |response: &[u8]| {
        let material = Material::read(&[], &[response]);
        assert!(material.refused.is_empty(), "{:?}", material.refused);
        let produced = material.responses[0].produced_at;
        validate(
            &certificate(fixture!("leaf.der")),
            &[],
            &anchors,
            &material,
            produced,
        )
    };
    let late = answered(fixture!("late.ocsp"));
    assert!(
        matches!(
            &late,
            Trust::Anchored {
                revocation: Revocation::Unknown {
                    why: Undetermined::ResponderNotValidWhenItAnswered,
                    ..
                },
                ..
            }
        ),
        "{late:?}"
    );
    let current = answered(fixture!("current.ocsp"));
    assert!(
        matches!(
            &current,
            Trust::Anchored {
                revocation: Revocation::Good { .. },
                ..
            }
        ),
        "{current:?}"
    );
}
