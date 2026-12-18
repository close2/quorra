//! RFC 5280 section 6.3.3 over indirect and partitioned CRLs (ADR 4223), on the hierarchy
//! `tests/fixtures/scoped_revocation/generate.py` issued: each expected value is the clause's
//! answer for what the fixture's README says each certificate and list states.

use super::{Evidence, Material, Revocation, RevocationReason, Undetermined};
use crate::trust::{PathInputs, Purpose, Trust, TrustAnchors, validate_constrained};
use crate::x509::{self, Certificate, Instant};

/// 2026-10-01T00:00:00Z, inside every certificate's validity and every list's window.
const AT: Instant = Instant::from_unix_seconds(1_790_812_800);

/// The fixture's one revocation date, 2026-09-01T00:00:00Z.
const REVOKED_AT: Instant = Instant::from_unix_seconds(1_788_220_800);

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!("../../tests/fixtures/scoped_revocation/", $name)).as_slice()
    };
}

const ROOT: &[u8] = fixture!("root.der");
const CA: &[u8] = fixture!("ca.der");
const SIGNER: &[u8] = fixture!("signer.der");
const STRANGER: &[u8] = fixture!("stranger.der");
const STRAY_SIGNER: &[u8] = fixture!("stray-signer.der");
const LEAF_KEPT: &[u8] = fixture!("leaf-kept.der");
const LEAF_NAMED: &[u8] = fixture!("leaf-named.der");
const LEAF_CARRIED: &[u8] = fixture!("leaf-carried.der");
const LEAF_PARTITIONED: &[u8] = fixture!("leaf-partitioned.der");
const LEAF_COMPROMISED: &[u8] = fixture!("leaf-compromised.der");
const ROOT_CRL: &[u8] = fixture!("root.crl");
const INDIRECT_CRL: &[u8] = fixture!("indirect.crl");
const STRAY_INDIRECT_CRL: &[u8] = fixture!("stray-indirect.crl");
const COMPROMISE_CRL: &[u8] = fixture!("compromise.crl");
const ROUTINE_CRL: &[u8] = fixture!("routine.crl");
const AUTHORITIES_ONLY_CRL: &[u8] = fixture!("authorities-only.crl");
const USERS_ONLY_CRL: &[u8] = fixture!("users-only.crl");

fn parse(bytes: &[u8]) -> Certificate<'_> {
    x509::parse(bytes).expect("a fixture certificate parses")
}

/// The revocation answer for `leaf`'s path to the anchors, the document carrying `others` and
/// `lists`, as [`crate::trust`] composes it over every certificate on the path.
fn path_status(leaf: &[u8], anchors: &[&[u8]], others: &[&[u8]], lists: &[&[u8]]) -> Revocation {
    let leaf = parse(leaf);
    let anchors: Vec<Certificate<'_>> = anchors.iter().map(|bytes| parse(bytes)).collect();
    let anchors = TrustAnchors::of(&anchors);
    let others: Vec<Certificate<'_>> = others.iter().map(|bytes| parse(bytes)).collect();
    let material = Material::read(lists, &[]);
    let validation = validate_constrained(
        &leaf,
        &others,
        &anchors,
        &material,
        AT,
        Purpose::Unstated,
        &PathInputs::default(),
    );
    match validation.trust {
        Trust::Anchored {
            length: 2,
            revocation,
            ..
        } => revocation,
        other => panic!("the leaf's path is leaf, CA, root: {other:?}"),
    }
}

fn revoked(reason: RevocationReason) -> Revocation {
    Revocation::Revoked {
        at: REVOKED_AT,
        invalid_from: None,
        reason: Some(reason),
        from: Evidence::CertificateRevocationList,
        position: 0,
    }
}

const GOOD: Revocation = Revocation::Good {
    from: Evidence::CertificateRevocationList,
    covered: 2,
};

/// **An indirect CRL answers for the certificates its entries attribute to their issuer** —
/// section 6.3.3 (b)(1) takes the signer's list for a point whose `cRLIssuer` names it, and (j)
/// matches issuer and serial under section 5.3.3: the root's 1001 is not the CA's 1001, the CA's
/// 1002 is named, and 1003 is the CA's by the entry before it.
#[test]
fn an_indirect_list_attributes_each_entry_to_its_issuer() {
    let others = [CA, SIGNER];
    let lists = [ROOT_CRL, INDIRECT_CRL];
    assert_eq!(path_status(LEAF_KEPT, &[ROOT], &others, &lists), GOOD);
    assert_eq!(
        path_status(LEAF_NAMED, &[ROOT], &others, &lists),
        revoked(RevocationReason::KeyCompromise)
    );
    assert_eq!(
        path_status(LEAF_CARRIED, &[ROOT], &others, &lists),
        revoked(RevocationReason::Superseded)
    );
}

/// **An indirect CRL's issuer is validated to the leaf's own anchor, and its own status is part
/// of that** (section 6.3.3 (f)). A certificate under the signer's name that another anchor issued
/// does not sign for it, even where that anchor is supplied too; nor does the signer where nothing
/// covers its own certificate, nor where the document carries no certificate of it at all.
#[test]
fn an_indirect_lists_issuer_is_validated_to_the_same_anchor() {
    let not_validated = Revocation::Unknown {
        why: Undetermined::CrlIssuerNotValidated,
        position: 0,
    };
    assert_eq!(
        path_status(
            LEAF_KEPT,
            &[ROOT, STRANGER],
            &[CA, STRAY_SIGNER],
            &[ROOT_CRL, STRAY_INDIRECT_CRL]
        ),
        not_validated
    );
    assert_eq!(
        path_status(LEAF_KEPT, &[ROOT], &[CA], &[ROOT_CRL, INDIRECT_CRL]),
        not_validated
    );
    // Without the root's list neither the CA nor the signer is covered: the path's worst answer is
    // the CA's, and the leaf's list has no validated issuer.
    assert!(matches!(
        path_status(LEAF_KEPT, &[ROOT], &[CA, SIGNER], &[INDIRECT_CRL]),
        Revocation::Unknown { position: 1, .. }
    ));
    // The control: the same lists with the signer validated.
    assert_eq!(
        path_status(LEAF_KEPT, &[ROOT], &[CA, SIGNER], &[ROOT_CRL, INDIRECT_CRL]),
        GOOD
    );
}

/// **A list partitioned by reason answers good only together with lists covering the rest**
/// (section 6.3.3 (d) and (l)), and a revocation in one partition stands alone.
#[test]
fn partitioned_lists_answer_good_only_once_every_reason_is_covered() {
    assert_eq!(
        path_status(
            LEAF_PARTITIONED,
            &[ROOT],
            &[CA],
            &[ROOT_CRL, COMPROMISE_CRL]
        ),
        Revocation::Unknown {
            why: Undetermined::NotAllReasons,
            position: 0
        }
    );
    assert_eq!(
        path_status(
            LEAF_PARTITIONED,
            &[ROOT],
            &[CA],
            &[ROOT_CRL, COMPROMISE_CRL, ROUTINE_CRL]
        ),
        GOOD
    );
    assert_eq!(
        path_status(
            LEAF_COMPROMISED,
            &[ROOT],
            &[CA],
            &[ROOT_CRL, COMPROMISE_CRL]
        ),
        revoked(RevocationReason::KeyCompromise)
    );
}

/// **A list's issuing distribution point confines it** (section 6.3.3 (b)(2)): `onlyContainsCACerts`
/// and `onlyContainsUserCerts` to one kind of certificate — the CA's list of authorities says
/// nothing of an end-entity certificate, and the root's list of end entities nothing of the CA,
/// while it still covers the signer, which is one — and a `distributionPoint` to the certificates
/// that name it: the CA's compromise partition says nothing of a certificate that names only the
/// indirect point.
#[test]
fn a_list_confined_to_one_kind_of_certificate_says_nothing_of_the_other() {
    assert_eq!(
        path_status(
            LEAF_KEPT,
            &[ROOT],
            &[CA, SIGNER],
            &[ROOT_CRL, COMPROMISE_CRL]
        ),
        Revocation::Unknown {
            why: Undetermined::ScopedByDistributionPoint,
            position: 0
        }
    );
    assert_eq!(
        path_status(
            LEAF_PARTITIONED,
            &[ROOT],
            &[CA],
            &[ROOT_CRL, AUTHORITIES_ONLY_CRL]
        ),
        Revocation::Unknown {
            why: Undetermined::ScopedByDistributionPoint,
            position: 0
        }
    );
    assert_eq!(
        path_status(
            LEAF_KEPT,
            &[ROOT],
            &[CA, SIGNER],
            &[USERS_ONLY_CRL, INDIRECT_CRL]
        ),
        Revocation::Unknown {
            why: Undetermined::ScopedByDistributionPoint,
            position: 1
        }
    );
}

/// **Indirect and partitioned points are named for a fetch** (ADR 4199 as amended by ADR 4223):
/// what they publish is now read.
#[test]
fn indirect_and_partitioned_points_are_named() {
    let root = parse(ROOT);
    let anchors = TrustAnchors::of(std::slice::from_ref(&root));
    let others = [parse(CA)];
    let material = Material::default();
    let wanted = |leaf: &Certificate<'_>| {
        let validation = validate_constrained(
            leaf,
            &others,
            &anchors,
            &material,
            AT,
            Purpose::Unstated,
            &PathInputs::default(),
        );
        validation
            .wanted
            .into_iter()
            .find(|wanted| wanted.position == 0)
            .expect("the leaf's status is wanted")
            .crls
    };
    assert_eq!(
        wanted(&parse(LEAF_KEPT)),
        ["http://crl.example.test/indirect.crl"]
    );
    assert_eq!(
        wanted(&parse(LEAF_PARTITIONED)),
        [
            "http://crl.example.test/compromise.crl",
            "http://crl.example.test/routine.crl"
        ]
    );
}

/// **An indirect list's entries before the first `certificateIssuer` are the list issuer's** —
/// RFC 5280 section 5.3.3: "If this extension is not present on the first entry in an indirect
/// CRL, the certificate issuer defaults to the CRL issuer." The list is written here, unsigned
/// (the search reads no signature): an indirect issuing distribution point (section 5.2.5's
/// `indirectCRL`), serial 5 with no entry extension, then serial 6 attributed to another
/// authority. The list issuer's 5 is found, and 6 is the other authority's (review 2474-G09).
#[test]
fn an_indirect_lists_entries_before_any_certificate_issuer_are_the_list_issuers() {
    use crate::x509_built::tlv;
    let name = |common: &[u8]| {
        // `Name ::= SEQUENCE OF SET OF AttributeTypeAndValue`, one `commonName` (2.5.4.3).
        tlv(
            0x31,
            &tlv(
                0x30,
                &[tlv(0x06, &[0x55, 0x04, 0x03]), tlv(0x0C, common)].concat(),
            ),
        )
    };
    let (list_issuer, other) = (name(b"list signer"), name(b"other authority"));
    let extension = |id: &[u8], value: &[u8]| {
        tlv(
            0x30,
            &[tlv(0x06, id), tlv(0x01, &[0xFF]), tlv(0x04, value)].concat(),
        )
    };
    // `certificateIssuer` (2.5.29.29): `GeneralNames` holding one `directoryName`, `[4]` explicit.
    let attributed = extension(
        &[0x55, 0x1D, 0x1D],
        &tlv(0x30, &tlv(0xA4, &tlv(0x30, &other))),
    );
    let entries = [
        tlv(
            0x30,
            &[tlv(0x02, &[5]), tlv(0x17, b"260601000000Z")].concat(),
        ),
        tlv(
            0x30,
            &[
                tlv(0x02, &[6]),
                tlv(0x17, b"260601000000Z"),
                tlv(0x30, &attributed),
            ]
            .concat(),
        ),
    ]
    .concat();
    // `issuingDistributionPoint` (2.5.29.28) with `indirectCRL [4] BOOLEAN` asserted.
    let scope = extension(&[0x55, 0x1D, 0x1C], &tlv(0x30, &tlv(0x84, &[0xFF])));
    // ecdsa-with-SHA256 (1.2.840.10045.4.3.2).
    let algorithm = tlv(
        0x30,
        &tlv(0x06, &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02]),
    );
    let tbs = [
        tlv(0x02, &[1]),
        algorithm.clone(),
        tlv(0x30, &list_issuer),
        tlv(0x17, b"260601000000Z"),
        tlv(0x17, b"270601000000Z"),
        tlv(0x30, &entries),
        tlv(0xA0, &tlv(0x30, &scope)),
    ]
    .concat();
    let encoded = tlv(
        0x30,
        &[tlv(0x30, &tbs), algorithm, tlv(0x03, &[0, 1, 2, 3])].concat(),
    );
    let list = super::certificate_list(&encoded).expect("the list reads");
    assert!(
        list.scope()
            .expect("the scope reads")
            .is_some_and(|scope| scope.indirect)
    );
    assert_eq!(list.issuer, list_issuer.as_slice());
    let found = |issuer: &[u8], serial: u8| {
        list.entry_for(issuer, &[serial])
            .expect("the entries read")
            .map(|entry| entry.serial_number.to_vec())
    };
    assert_eq!(found(&list_issuer, 5), Some(vec![5]));
    assert_eq!(found(&list_issuer, 6), None);
    assert_eq!(found(&other, 6), Some(vec![6]));
    assert_eq!(found(&other, 5), None);
}
