//! A delta CRL, which this program does not apply (RFC 5280 section 6.3.1 (b)'s `use-deltas`
//! false, ADR 4249), on `tests/fixtures/delta_revocation/`: the CA's complete list and its delta,
//! neither naming the leaf (review 2468-S07).
//!
//! Each expected value is the algorithm's with `use-deltas` false: section 6.3.3 (a)(2), (c), (h)
//! and (i) are not taken, so the delta is a list with a critical extension this reader does not
//! process, whose silence section 5.2.5 makes unknown; the complete list answers on its own.

use super::{Evidence, Material, Revocation, Subject, Undetermined, status};
use crate::x509::{self, Certificate, Instant};

/// 2026-10-01T00:00:00Z, inside both lists' windows.
const AT: Instant = Instant::from_unix_seconds(1_790_812_800);

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("../../tests/fixtures/delta_revocation/", $name)).as_slice()
    };
}

const CA: &[u8] = fixture!("ca.der");
const LEAF: &[u8] = fixture!("leaf.der");
const COMPLETE: &[u8] = fixture!("complete.crl");
const DELTA: &[u8] = fixture!("delta.crl");

fn parse(bytes: &[u8]) -> Certificate<'_> {
    x509::parse(bytes).expect("a fixture certificate parses")
}

/// The leaf's status at [`AT`] under `lists`.
fn asked(lists: &[&[u8]]) -> Revocation {
    let (ca, leaf) = (parse(CA), parse(LEAF));
    let subject = Subject {
        issuer: leaf.issuer,
        serial_number: leaf.serial_number,
        issuer_name: ca.subject_encoding,
        issuer_key_bits: ca.public_key_bits,
        issuer_key: ca.public_key,
        issuer_key_usage: ca.extensions.key_usage,
        position: 0,
        scope: super::Scope::of(&leaf),
    };
    status(&subject, &Material::read(lists, &[]), AT)
}

/// **A delta alone answers unknown, and says it is a delta** — not the bare identifier
/// 2.5.29.27 that section 5.2.4's critical `deltaCRLIndicator` is.
#[test]
fn a_delta_list_alone_is_said_as_a_delta_not_applied() {
    let material = Material::read(&[DELTA], &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    assert_eq!(
        asked(&[DELTA]),
        Revocation::Unknown {
            why: Undetermined::DeltaNotApplied,
            position: 0,
        }
    );
}

/// **The complete list answers whatever delta stands beside it**, in either order: the delta
/// never makes a signature more valid, and here it does not make it less (its one entry is
/// another serial's). The report on the signer's certificate names the delta as set aside
/// (`verdict::applicability`'s `a_delta_list_is_reported_as_set_aside`).
#[test]
fn the_complete_list_answers_beside_a_delta() {
    let good = Revocation::Good {
        from: Evidence::CertificateRevocationList,
        covered: 1,
    };
    assert_eq!(asked(&[COMPLETE, DELTA]), good);
    assert_eq!(asked(&[DELTA, COMPLETE]), good);
}
