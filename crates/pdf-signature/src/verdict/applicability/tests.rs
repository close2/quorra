//! ETSI TS 119 172-4 REQ-4.5-01's report items and REQ-4.2-03 e) and f), a test per item.
//!
//! Every expected value is the clause's item read against the fixture's own construction: the
//! verdict fixture's signature (`openssl cms -sign`, this tree's), the revocation fixtures' CA, CRL
//! and OCSP response (this tree's), and a certificate generated for this module with `openssl req
//! -x509 -subj "/C=AT/pseudonym=Fuchs42/CN=Fuchs42 (pseudonym)" -addext
//! "subjectAltName=email:fuchs42@example.org,URI:https://example.org/fuchs42"` on a P-256 key this
//! tree made. Instants are the fixtures' stated times as seconds since the epoch.

use super::ts_119_312::{Class, Issue, Rule};
use super::*;
use crate::revocation::tests::fixtures as revocation_fixtures;
use crate::signature::Signed;
use crate::verdict::tests::{AT, fixtures, opened};
use crate::x509_fixtures::hex;

/// The pseudonymous signer's certificate.
const PSEUDONYMOUS: &str = "\
        308201fa308201a1a003020102020151300a06082a8648ce3d040302303d310b\
        30090603550406130241543110300e06035504410c0746756368733432311c30\
        1a06035504030c1346756368733432202870736575646f6e796d29301e170d32\
        36313131353233333734395a170d3336313131323233333734395a303d310b30\
        090603550406130241543110300e06035504410c0746756368733432311c301a\
        06035504030c1346756368733432202870736575646f6e796d29305930130607\
        2a8648ce3d020106082a8648ce3d03010703420004cf2257128e27d788b3d33b\
        35916cf2ebf22da83fa5ffc172f74d1d9bc1867745322e44b8d94c6ddab5b17e\
        3f8a2f3e942f89361151c7620f1529bd0e02c57d25a3819130818e301d060355\
        1d0e041604149fc413575b6a4660e26196dc145db2247e3b84ef301f0603551d\
        230418301680149fc413575b6a4660e26196dc145db2247e3b84ef300f060355\
        1d130101ff040530030101ff303b0603551d1104343032811366756368733432\
        406578616d706c652e6f7267861b68747470733a2f2f6578616d706c652e6f72\
        672f66756368733432300a06082a8648ce3d04030203470030440220261c9f80\
        ee545ee722645f3e512a9a5e5813fa3a12942e40b8cd614087e6c27002200d73\
        a6d0cc5515b61e7cc4b4475c77797d4ec39c781c51f49d74463e628b8c4e";

/// The keys of a certificate's issuer where none is at hand.
fn unknown() -> Issuers<'static> {
    Issuers {
        signed: Vec::new(),
        namesakes: Vec::new(),
        cut: false,
    }
}

/// b): every subject attribute in the certificate's order, and every `subjectAltName` name.
/// c): the `pseudonym` attribute's value is the indication.
#[test]
fn the_signer_is_its_subject_and_alternative_names_and_a_pseudonym_is_indicated() {
    let der = hex(PSEUDONYMOUS);
    let certificate = x509::parse(&der).expect("the fixture parses");
    let signer = signer(&certificate).expect("its names read");
    let subject: Vec<_> = signer
        .subject
        .iter()
        .map(|attribute| (attribute.kind.as_str(), attribute.text.as_deref()))
        .collect();
    assert_eq!(
        subject,
        [
            ("2.5.4.6", Some("AT")),
            ("2.5.4.65", Some("Fuchs42")),
            ("2.5.4.3", Some("Fuchs42 (pseudonym)")),
        ]
    );
    assert_eq!(
        signer.alternative_names,
        [
            Name::Rfc822("fuchs42@example.org".to_owned()),
            Name::Uri("https://example.org/fuchs42".to_owned()),
        ]
    );
    assert_eq!(signer.pseudonym.as_deref(), Some("Fuchs42"));
}

/// c) with the pseudonym absent: the verdict fixture's signer states only a common name, and no
/// alternative name.
#[test]
fn a_signer_without_a_pseudonym_indicates_none() {
    let (_, signature) = opened(fixtures::signed());
    let der = signature
        .signer_certificate()
        .expect("the fixture carries its signer");
    let signer = signer(&x509::parse(&der).expect("it parses")).expect("its names read");
    assert_eq!(signer.pseudonym, None);
    assert_eq!(signer.alternative_names, [] as [Name; 0]);
    assert!(
        signer
            .subject
            .iter()
            .any(|attribute| attribute.kind == "2.5.4.3"),
        "{:?}",
        signer.subject
    );
}

/// f): the fixture's four signed attributes in the file's order, named where this tree knows the
/// identifier, and no unsigned one — `openssl cms -sign` writes `contentType`, `signingTime`,
/// `messageDigest` and `smimeCapabilities` (RFC 8551 section 2.5.2).
#[test]
fn every_attribute_is_listed_with_whether_it_was_signed() {
    let (_, signature) = opened(fixtures::signed());
    let cms = signature.signed_data().expect("the fixture reads");
    let listed: Vec<_> = attributes(&cms)
        .into_iter()
        .map(|attribute| (attribute.identifier, attribute.name, attribute.signed))
        .collect();
    assert_eq!(
        listed,
        [
            (
                "1.2.840.113549.1.9.3".to_owned(),
                Some("content-type (RFC 5652)"),
                true
            ),
            (
                "1.2.840.113549.1.9.5".to_owned(),
                Some("signing-time (RFC 5652)"),
                true
            ),
            (
                "1.2.840.113549.1.9.4".to_owned(),
                Some("message-digest (RFC 5652)"),
                true
            ),
            (
                "1.2.840.113549.1.9.15".to_owned(),
                Some("smime-capabilities (RFC 8551)"),
                true
            ),
        ]
    );
}

/// f)'s NOTE 5: a `commitment-type-indication` names its commitment — `id-cti-ets-proofOfOrigin`,
/// `1.2.840.113549.1.9.16.6.1`, the first of ETSI EN 319 122-1 clause 5.2.3's six — and one
/// outside the six is named by its identifier alone.
#[test]
fn a_commitment_is_named_by_its_identifier() {
    let origin = [
        0x30, 0x0D, 0x06, 0x0B, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x10, 0x06, 0x01,
    ];
    let value = crate::der::Reader::new(&origin)
        .expect("a reader")
        .next_value()
        .expect("reads")
        .expect("a value");
    assert_eq!(
        commitment(&value),
        Some((
            "1.2.840.113549.1.9.16.6.1".to_owned(),
            Some("proof of origin")
        ))
    );
    let other = [0x30, 0x05, 0x06, 0x03, 0x2A, 0x03, 0x04];
    let value = crate::der::Reader::new(&other)
        .expect("a reader")
        .next_value()
        .expect("reads")
        .expect("a value");
    assert_eq!(commitment(&value), Some(("1.2.3.4".to_owned(), None)));
}

/// h) and REQ-4.2-03 e): a computed signature's suite is its digest, algorithm and key size.
/// REQ-4.2-03 f): each kind of unsupported suite is
/// `NotSupported` naming what the file named; an answer that never reached a suite says so.
#[test]
fn the_suite_is_reported_and_an_unsupported_one_is_named() {
    let verified = Authenticity::Verified {
        digest: Digest::Sha256,
        family: Family::Rsa,
        key_bits: 2048,
        over: Signed::TheDocumentsBytes,
    };
    assert_eq!(
        Cryptography::of(&verified),
        Cryptography::Suite {
            digest: Digest::Sha256,
            family: Family::Rsa,
            key_bits: 2048,
        }
    );
    for (authenticity, suite) in [
        (
            Authenticity::AlgorithmNotVerifiable {
                algorithm: "1.2.3".to_owned(),
            },
            "1.2.3",
        ),
        (
            Authenticity::KeyNotVerifiable {
                algorithm: "1.3.101.110".to_owned(),
            },
            "1.3.101.110",
        ),
        (
            Authenticity::CurveNotVerifiable {
                curve: "1.3.132.0.10".to_owned(),
            },
            "1.3.132.0.10",
        ),
        (
            Authenticity::UnknownDigest {
                algorithm: "1.2.840.113549.2.5".to_owned(),
            },
            "1.2.840.113549.2.5",
        ),
    ] {
        assert_eq!(
            Cryptography::of(&authenticity),
            Cryptography::NotSupported {
                suite: suite.to_owned()
            }
        );
    }
    assert_eq!(
        Cryptography::of(&Authenticity::NoSignerCertificate { certificates: 0 }),
        Cryptography::NotReached
    );
}

/// d) ii) 4) and 5) from a CRL: the revocation fixtures' CRL by their CA, `thisUpdate` 2026-06-01,
/// `nextUpdate` 2036-06-01, listing serial `2A` revoked 2026-09-14T20:09:02Z for `keyCompromise`;
/// and from the OCSP response about the same serial, `producedAt` 2026-09-14T20:09:14Z,
/// `nextUpdate` 2036-09-11T20:09:14Z, revoked at the same instant. Each is the material's
/// statement, by its kind.
#[test]
fn revocation_times_are_what_the_material_states_about_the_signers_certificate() {
    let leaf = hex(revocation_fixtures::REVOKED_LEAF);
    let leaf = x509::parse(&leaf).expect("the leaf parses");
    let crl = hex(revocation_fixtures::CRL);
    let ocsp = hex(revocation_fixtures::OCSP_REVOKED_BY_CA);
    let material = Material::read(&[&crl], &[&ocsp]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let mut times = Vec::new();
    let ca = hex(revocation_fixtures::CA);
    let ca = x509::parse(&ca).expect("their authority parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let known = issuers_of(&leaf, &anchors, &[], &[]);
    revocation_times(&leaf, &known, &material, &mut times);
    let at = Instant::from_unix_seconds;
    let list = Assurance::StatedBy(Evidence::CertificateRevocationList);
    let response = Assurance::StatedBy(Evidence::OcspResponse);
    assert_eq!(
        times,
        [
            Timing {
                kind: TimeKind::ListIssued {
                    next_update: Some(at(2_095_891_200)),
                },
                at: at(1_780_272_000),
                assurance: list.clone(),
            },
            Timing {
                kind: TimeKind::Revocation { suspended: false },
                at: at(1_789_416_542),
                assurance: list,
            },
            Timing {
                kind: TimeKind::ResponseProduced {
                    next_update: Some(at(2_104_776_554)),
                },
                at: at(1_789_416_554),
                assurance: response.clone(),
            },
            Timing {
                kind: TimeKind::Revocation { suspended: false },
                at: at(1_789_416_542),
                assurance: response,
            },
        ]
    );
}

/// d) ii) 4) and 5) need the material to be about the signer: a certificate by another issuer
/// with another serial gets no time from the same material.
#[test]
fn material_about_another_certificate_states_no_time() {
    let der = hex(PSEUDONYMOUS);
    let other = x509::parse(&der).expect("it parses");
    let crl = hex(revocation_fixtures::CRL);
    let ocsp = hex(revocation_fixtures::OCSP_REVOKED_BY_CA);
    let material = Material::read(&[&crl], &[&ocsp]);
    let mut times = Vec::new();
    revocation_times(&other, &unknown(), &material, &mut times);
    assert!(times.is_empty(), "{times:?}");
}

/// The whole report over the verdict fixture, at [`AT`] on the reader's clock: a) the scope, d)
/// ii) 1) the `signingTime` attribute's 2026-09-14T23:33:43Z as a claim, no document or signature
/// timestamp and no revocation material, and 6) the best signature time last, fixed by nothing but
/// the clock; h) SHA-256 under RSA PKCS #1 v1.5 with a 2048-bit key.
#[test]
fn the_report_over_a_signature_holds_each_item_in_the_clauses_order() {
    let (document, signature) = opened(fixtures::signed());
    let authenticity = signature.authenticity(document.bytes());
    let anchors = TrustAnchors::of(&[]);
    let report = Report::of(&Asked {
        signature: &signature,
        authenticity: &authenticity,
        when: BestSignatureTime::now(AT),
        chain: &Chain::default(),
        index: 0,
        material: &Material::none(),
        stored: &StoredCertificates::none(),
        anchors: &anchors,
        now: AT,
        signatures: &[],
        lists: &[],
        path: &[],
        responders: &[],
        revocation_issued: None,
        revocation_issuer: None,
    });
    assert_eq!(report.scope, Scope::EuQualifiedUsingTrustedLists);
    assert_eq!(
        report.times,
        [
            Timing {
                kind: TimeKind::ClaimedSigningTime(ClaimedIn::SigningTimeAttribute),
                at: Instant::from_unix_seconds(1_789_428_823),
                assurance: Assurance::Claimed,
            },
            Timing {
                kind: TimeKind::BestSignatureTime,
                at: AT,
                assurance: Assurance::Best(Proof::NothingButTheReadersClock),
            },
        ]
    );
    assert_eq!(
        report.cryptography,
        Cryptography::Suite {
            digest: Digest::Sha256,
            family: Family::Rsa,
            key_bits: 2048,
        }
    );
    assert!(report.signer.is_ok());
    assert_eq!(report.attributes.len(), 4);
    // h) against ETSI TS 119 312: SHA-256 is recommended (its Table 1), PKCS #1 v1.5 is a bare
    // legacy `L` (its Table 2) and so is `sha256-with-rsa` (its Table 4), and a 2048-bit modulus
    // is `L[2026]` (its Table 6) — not yet phased out at 2026-10-01, the best signature time and
    // the instant of validation both. The signer's certificate is valid until 2036-09-11, past
    // both phase-outs of its key — Table 2's at the end of 2034 and Table 6's at the end of 2026 —
    // so clause 9.3 raises each against that `notAfter`; Table 4's row is the signature's, not the
    // key's, and is not asked again (ADR 2927).
    let not_after = Instant::from_unix_seconds(2_104_788_759);
    let security = report.security.expect("a suite was reached");
    assert_eq!(
        security.issues,
        [
            Issue::Legacy {
                rule: Rule::SignatureAlgorithms,
                entry: "RSA-PKCS#1v1_5",
                class: Class::LEGACY,
            },
            Issue::Legacy {
                rule: Rule::SignatureSuites,
                entry: "sha256-with-rsa",
                class: Class::LEGACY,
            },
            Issue::Legacy {
                rule: Rule::RsaKeySizes,
                entry: "at least 1 900 and below 3 000 bits",
                class: Class::legacy_until(2026),
            },
            Issue::KeyOutlived {
                rule: Rule::SignatureAlgorithms,
                entry: "RSA-PKCS#1v1_5",
                class: Class::LEGACY,
                not_after,
            },
            Issue::KeyOutlived {
                rule: Rule::RsaKeySizes,
                entry: "at least 1 900 and below 3 000 bits",
                class: Class::legacy_until(2026),
                not_after,
            },
        ]
    );
}

/// TS 119 312 clause 9.5 over the path handed in, the signer's first (ADR 2928). The authority
/// at position 1 has a 3072-bit PKCS #1 v1.5 key on a certificate valid to 2030, and the signer's
/// certificate relying on it is valid to 2036-09-11: Table 2's bare `L` ends with 2034, inside the
/// period that runs to the later `notAfter`, and Table 6's row is recommended; its modulus is not
/// smaller than the signer's 2048 bits. The authority at position 2 has a P-256 key, whose rows are
/// recommended, and an RSA key under an elliptic-curve key is a pair the document gives no measure
/// across.
#[test]
fn the_authorities_keys_are_asked_by_clause_9_5_in_the_report() {
    use super::ts_119_312::KeyRole;
    use crate::trust::{CertifiedKey, KeyParameters};
    let (document, signature) = opened(fixtures::signed());
    let authenticity = signature.authenticity(document.bytes());
    let anchors = TrustAnchors::of(&[]);
    let validity = |not_after| {
        Some(x509::Validity {
            not_before: Instant::from_unix_seconds(1_767_225_600),
            not_after: Instant::from_unix_seconds(not_after),
        })
    };
    let signer_not_after = Instant::from_unix_seconds(2_104_788_759);
    let path = [
        CertifiedKey {
            key: KeyParameters::Rsa {
                modulus_bits: 2_048,
                pss: None,
            },
            validity: validity(signer_not_after.unix_seconds()),
        },
        CertifiedKey {
            key: KeyParameters::Rsa {
                modulus_bits: 3_072,
                pss: Some(false),
            },
            // 2030-01-01T00:00:00Z.
            validity: validity(1_893_456_000),
        },
        CertifiedKey {
            key: KeyParameters::Ecdsa(crate::ecdsa::Curve::P256),
            // 2040-01-01T00:00:00Z.
            validity: validity(2_208_988_800),
        },
    ];
    let report = Report::of(&Asked {
        signature: &signature,
        authenticity: &authenticity,
        when: BestSignatureTime::now(AT),
        chain: &Chain::default(),
        index: 0,
        material: &Material::none(),
        stored: &StoredCertificates::none(),
        anchors: &anchors,
        now: AT,
        signatures: &[],
        lists: &[],
        path: &path,
        responders: &[],
        revocation_issued: None,
        revocation_issuer: None,
    });
    let security = report.security.expect("a suite was reached");
    let clause_9_5: Vec<&Issue> = security
        .issues
        .iter()
        .filter(|issue| {
            matches!(
                issue,
                Issue::OtherKeyOutlived { .. }
                    | Issue::OtherKeyNotListed { .. }
                    | Issue::OtherKeyValidityNotRead { .. }
                    | Issue::WeakerThanCertified { .. }
                    | Issue::NotCompared { .. }
            )
        })
        .collect();
    assert_eq!(
        clause_9_5,
        [
            &Issue::OtherKeyOutlived {
                key: KeyRole::CertificationAuthority { position: 1 },
                rule: Rule::SignatureAlgorithms,
                entry: "RSA-PKCS#1v1_5",
                class: Class::LEGACY,
                until: signer_not_after,
            },
            &Issue::NotCompared {
                certifier: KeyRole::CertificationAuthority { position: 2 },
                certified: KeyRole::CertificationAuthority { position: 1 },
            },
        ]
    );
}

/// TS 119 312 clause 9.5 over the issuer an end-entity anchor's revocation was asked through (ADR
/// 4195): a path of no certificates holds no authority, but the issuer the document carries signed
/// the anchor and the revocation information about it, so its key is asked as the first authority
/// above the signer. Its RSA PKCS#1 v1.5 key, `LEGACY` and so usable only until its certificate's
/// own end, is relied on for as long as the signer's certificate is, and that outlives it. The
/// control is the same report with no issuer, which asks no authority's key at all.
#[test]
fn an_end_entity_anchors_issuer_key_is_asked_by_clause_9_5_in_the_report() {
    use super::ts_119_312::KeyRole;
    use crate::trust::{CertifiedKey, KeyParameters};
    let (document, signature) = opened(fixtures::signed());
    let authenticity = signature.authenticity(document.bytes());
    let anchors = TrustAnchors::of(&[]);
    let signer = signature
        .signer_certificate()
        .expect("the fixture names its signer");
    let signer_not_after = x509::parse(&signer)
        .expect("the fixture's signer parses")
        .validity
        .expect("the fixture's signer states a validity")
        .not_after;
    let issuer = CertifiedKey {
        key: KeyParameters::Rsa {
            modulus_bits: 3_072,
            pss: Some(false),
        },
        validity: Some(x509::Validity {
            not_before: Instant::from_unix_seconds(1_767_225_600),
            // 2030-01-01T00:00:00Z, before the signer's certificate ends.
            not_after: Instant::from_unix_seconds(1_893_456_000),
        }),
    };
    let clause_9_5 = |revocation_issuer| {
        let report = Report::of(&Asked {
            signature: &signature,
            authenticity: &authenticity,
            when: BestSignatureTime::now(AT),
            chain: &Chain::default(),
            index: 0,
            material: &Material::none(),
            stored: &StoredCertificates::none(),
            anchors: &anchors,
            now: AT,
            signatures: &[],
            lists: &[],
            path: &[],
            responders: &[],
            revocation_issued: None,
            revocation_issuer,
        });
        report
            .security
            .expect("a suite was reached")
            .issues
            .into_iter()
            .filter(|issue| {
                matches!(
                    issue,
                    Issue::OtherKeyOutlived { .. }
                        | Issue::OtherKeyNotListed { .. }
                        | Issue::OtherKeyValidityNotRead { .. }
                        | Issue::WeakerThanCertified { .. }
                        | Issue::NotCompared { .. }
                )
            })
            .collect::<Vec<Issue>>()
    };
    assert_eq!(
        clause_9_5(Some(issuer)),
        [Issue::OtherKeyOutlived {
            key: KeyRole::CertificationAuthority { position: 1 },
            rule: Rule::SignatureAlgorithms,
            entry: "RSA-PKCS#1v1_5",
            class: Class::LEGACY,
            until: signer_not_after,
        }]
    );
    assert_eq!(clause_9_5(None), []);
}

/// a): the scope text REQ-4.5-01 a) prints, carried as printed (`doc/questions/A855`). Each
/// expected string is ETSI TS 119 172-4 V1.2.1 clause 4.5's item a), its heading and its sentence —
/// the sentence's lower-case first word and its two bibliography markers as V1.2.1 prints them
/// (`doc/questions/A1171`, ADR 4006) — with the item's closing semicolon left to the list it
/// belongs to.
#[test]
fn the_scope_is_the_clauses_heading_and_sentence() {
    let scope = Scope::EuQualifiedUsingTrustedLists;
    assert_eq!(
        scope.heading(),
        "Signature applicability rules checking (validation rules) for European qualified \
         electronic signatures/seals using trusted lists"
    );
    assert_eq!(
        scope.text(),
        "validation of digital signature to identify whether it can be considered technically \
         suitable to implement a European qualified electronic signature/seal using EUMS trusted \
         lists in the sense of the applicable European legislation at the time of signing, i.e. \
         either Directive 1999/93/EC [i.2] or Regulation (EU) No 910/2014 [i.1]"
    );
}

/// d) iii) 3) and d) i) for a token, end to end over the `openssl ts` token of
/// `trusted_list::time_stamp`'s tests, carried as a signature timestamp attribute.
///
/// With Austria's list publishing the unit's root as a granted `TSA/QTST` service of the unit's
/// provider, the token is established through that service, ETSI TS 119 615 clause 4.7 answers
/// `Qualified` with `PROCESS_PASSED` by the list of `AT` (PRO-4.7.4-03, the two runs agreeing),
/// and d) i) names the service. With no list nothing is asked; with a list publishing the root only
/// as a `CA/QC` service the token is not established, so clause 4.7 is not asked (its clause
/// 4.7.1's proviso), and d) i) expresses the absence.
#[test]
fn a_tokens_qualification_and_listing_are_reported_from_the_lists() {
    use crate::trusted_list::CA_QC;
    use crate::trusted_list::tests::Written;
    use crate::trusted_list::time_stamp::tests::{ASKED, PROVIDER, ROOT, TOKEN, list, qtst};
    use crate::trusted_list::time_stamp::{Answer, Indication, Outputs, TSA_QTST};
    let root = hex(ROOT);
    let bytes = cms::fixtures::detached_with_signature_timestamp(&[0x00; 32], &hex(TOKEN));
    let outer = cms::signed_data(&bytes).expect("a SignedData");
    let (token_cms, info) = timestamp::signature_timestamp_token(&outer)
        .expect("the attribute is there")
        .expect("the token reads");
    let claim = timestamp::Claim::from(&info);
    let assured = |lists: &[TrustedList]| {
        let time = timestamp::signature_timestamp_established(
            &outer,
            &TrustAnchors::none(),
            lists,
            &Material::none(),
            AskedAt::TheCallersInstant(ASKED),
        )
        .expect("the attribute is there");
        token(&claim, &time, Some(&token_cms), lists)
    };

    let lists = [list("AT", PROVIDER, &[qtst(&root)])];
    let Assurance::Token {
        established,
        eu_qualified,
        listed,
        ..
    } = assured(&lists)
    else {
        panic!("a token's assurance");
    };
    assert!(established);
    assert_eq!(
        eu_qualified,
        EuQualified::Determined(Answer::Determined(Outputs {
            results: Indication::Qualified,
            status: crate::trusted_list::Status::Passed,
            sub_status: Vec::new(),
            country: Some("AT".to_owned()),
            tsp_name: None,
        }))
    );
    let [service] = listed.as_slice() else {
        panic!("one listed service: {listed:?}");
    };
    assert_eq!(service.service_type, TSA_QTST);

    let Assurance::Token {
        eu_qualified,
        listed,
        ..
    } = assured(&[])
    else {
        panic!("a token's assurance");
    };
    assert_eq!(eu_qualified, EuQualified::NoListSupplied);
    assert_eq!(listed, [] as [ListedAuthority; 0]);

    let issuer_only = Written {
        service_type: CA_QC,
        ..qtst(&root)
    };
    let lists = [list("AT", PROVIDER, &[issuer_only])];
    let Assurance::Token {
        established,
        eu_qualified,
        listed,
        ..
    } = assured(&lists)
    else {
        panic!("a token's assurance");
    };
    assert!(!established);
    assert_eq!(eu_qualified, EuQualified::TokenNotEstablished);
    assert!(listed.is_empty(), "the absence d) i) asks to be expressed");
}

/// h) against ETSI TS 119 312 clause 9.2: "A hash function used to compute the imprint of a
/// message placed in a time-stamp token should never be a legacy mechanism at the time of time
/// stamp creation." The report asks Table 1 about every token it takes as a time, after the suite's
/// own components. The fixture is the timestamp module's two-revision document, whose second
/// document timestamp covers the first: asked about the first, d) ii) 2) takes the second's token
/// as a time, and its `messageImprint` is SHA-256, which Table 1 lists as recommended. The suite is
/// set by hand, because what is pinned here is the token's component and not the suite's.
#[test]
fn every_tokens_imprint_hash_is_asked_of_table_1_in_the_report() {
    use super::ts_119_312::Component;
    use crate::timestamp::chain;
    use crate::timestamp::tests::fixtures::two_timestamps;
    let document = pdf_syntax::Document::open(two_timestamps(false)).expect("the fixture opens");
    let found = crate::signature::signatures(&document);
    let anchors = TrustAnchors::none();
    let chain = chain(&document, &anchors, &[], &Material::none(), AT);
    let authenticity = Authenticity::Verified {
        digest: Digest::Sha256,
        family: Family::Rsa,
        key_bits: 3_072,
        over: Signed::TheDocumentsBytes,
    };
    let report = Report::of(&Asked {
        signature: &found[0],
        authenticity: &authenticity,
        when: BestSignatureTime::now(AT),
        chain: &chain,
        index: 0,
        material: &Material::none(),
        stored: &StoredCertificates::none(),
        anchors: &anchors,
        now: AT,
        signatures: &found,
        lists: &[],
        path: &[],
        responders: &[],
        revocation_issued: None,
        revocation_issuer: None,
    });
    assert_eq!(
        report
            .times
            .iter()
            .filter(|timing| timing.kind == TimeKind::DocumentTimestamp)
            .count(),
        1,
        "the later timestamp is the one time stamp over the first: {:?}",
        report.times
    );
    let security = report.security.expect("a suite was reached");
    let imprints: Vec<&Component> = security
        .components
        .iter()
        .filter(|component| component.rule == Rule::TimeStampImprints)
        .collect();
    assert_eq!(
        imprints,
        [&Component {
            rule: Rule::TimeStampImprints,
            listed: Some(("SHA-256", Class::Recommended)),
        }]
    );
    assert_eq!(
        security.components.last().map(|component| component.rule),
        Some(Rule::TimeStampImprints),
        "the token's component follows the suite's"
    );
}

/// TS 119 312 clause 9.5's time-stamping unit: the key of the certificate a token's `SignerInfo`
/// names among the ones the token carries, with that certificate's validity. The fixture token's
/// unit, which `openssl ts` signed with PKCS #1 v1.5, has a 2048-bit key on a certificate valid
/// from 2026-01-01 to 2036-01-01: Table 2's bare `L` ends with 2034 and Table 6's `L[2026]` with
/// 2026, both inside that period. A token carrying no certificate gives no key, rather than
/// another certificate's.
#[test]
fn a_tokens_unit_is_the_certificate_its_signer_info_names() {
    use super::ts_119_312::{Assessment, KeyRole, OtherKey};
    use crate::trust::{CertifiedKey, KeyParameters};
    let token = hex(timestamp::tests::fixtures::TOKEN);
    let cms = cms::signed_data(&token).expect("the token reads");
    let not_after = Instant::from_unix_seconds(2_082_758_400);
    let carried = unit(&cms).expect("the unit's key is carried");
    assert_eq!(
        carried,
        CertifiedKey {
            key: KeyParameters::Rsa {
                modulus_bits: 2_048,
                pss: Some(false),
            },
            validity: Some(x509::Validity {
                not_before: Instant::from_unix_seconds(1_767_225_600),
                not_after,
            }),
        }
    );
    let mut assessment = Assessment {
        components: Vec::new(),
        issues: Vec::new(),
        kept_by_certificate: false,
    };
    assessment.other_keys(&[OtherKey {
        role: KeyRole::TimeStampingUnit,
        key: carried.key,
        until: Some(not_after),
    }]);
    assert_eq!(
        assessment.issues,
        [
            Issue::OtherKeyOutlived {
                key: KeyRole::TimeStampingUnit,
                rule: Rule::SignatureAlgorithms,
                entry: "RSA-PKCS#1v1_5",
                class: Class::LEGACY,
                until: not_after,
            },
            Issue::OtherKeyOutlived {
                key: KeyRole::TimeStampingUnit,
                rule: Rule::RsaKeySizes,
                entry: "at least 1 900 and below 3 000 bits",
                class: Class::legacy_until(2026),
                until: not_after,
            },
        ]
    );
    let mut bare = cms.clone();
    bare.certificates.clear();
    assert_eq!(unit(&bare), None);
}

/// TS 119 312 clause 9.5's time-stamping unit, asked in the report itself: the two-revision
/// document whose tokens carry and name [`timestamp::tests::fixtures::TOKEN`]'s unit, asked about
/// the first timestamp, takes the second's token as a time (d) ii) 2)), and `Report::of` asks that
/// token's unit — 2048-bit RSA under PKCS #1 v1.5, its certificate valid to 2036-01-01 — against
/// Tables 2 and 6, as [`a_tokens_unit_is_the_certificate_its_signer_info_names`] does by hand. The
/// same document whose tokens name no certificate raises neither.
#[test]
fn the_report_asks_the_unit_of_each_token_it_takes_as_a_time() {
    use super::ts_119_312::KeyRole;
    use crate::timestamp::chain;
    use crate::timestamp::tests::fixtures::{two_timestamps, two_timestamps_by_a_unit};
    let unit_issues = |bytes: Vec<u8>| {
        let document = pdf_syntax::Document::open(bytes).expect("the fixture opens");
        let found = crate::signature::signatures(&document);
        let anchors = TrustAnchors::none();
        let chain = chain(&document, &anchors, &[], &Material::none(), AT);
        let authenticity = Authenticity::Verified {
            digest: Digest::Sha256,
            family: Family::Rsa,
            key_bits: 3_072,
            over: Signed::TheDocumentsBytes,
        };
        let report = Report::of(&Asked {
            signature: &found[0],
            authenticity: &authenticity,
            when: BestSignatureTime::now(AT),
            chain: &chain,
            index: 0,
            material: &Material::none(),
            stored: &StoredCertificates::none(),
            anchors: &anchors,
            now: AT,
            signatures: &found,
            lists: &[],
            path: &[],
            responders: &[],
            revocation_issued: None,
            revocation_issuer: None,
        });
        report
            .security
            .expect("a suite was reached")
            .issues
            .into_iter()
            .filter(|issue| {
                matches!(
                    issue,
                    Issue::OtherKeyOutlived {
                        key: KeyRole::TimeStampingUnit,
                        ..
                    }
                )
            })
            .collect::<Vec<_>>()
    };
    let not_after = Instant::from_unix_seconds(2_082_758_400);
    assert_eq!(
        unit_issues(two_timestamps_by_a_unit()),
        [
            Issue::OtherKeyOutlived {
                key: KeyRole::TimeStampingUnit,
                rule: Rule::SignatureAlgorithms,
                entry: "RSA-PKCS#1v1_5",
                class: Class::LEGACY,
                until: not_after,
            },
            Issue::OtherKeyOutlived {
                key: KeyRole::TimeStampingUnit,
                rule: Rule::RsaKeySizes,
                entry: "at least 1 900 and below 3 000 bits",
                class: Class::legacy_until(2026),
                until: not_after,
            },
        ]
    );
    assert_eq!(unit_issues(two_timestamps(false)), []);
}

/// TS 119 312 clause 9.5's OCSP responder: the delegate a response about the signer's
/// certificate names, carries and is authorised by (RFC 6960 section 4.2.2.2 criterion 3), found
/// by the path validation that read the response and certified by the signer's issuer. The
/// fixture's responder has a 3072-bit key under a CA whose key is 2048 bits, so the CA's modulus
/// is smaller than the key it certifies — clause 9.5's *shall*. Validated with the CA as the
/// anchor, the responder is asked and in no pair, the anchor being clause 9.4's; the pair is asked
/// over a path that carries the CA as position 1. Another leaf of the same CA, which the response
/// is not about, names none.
#[test]
fn a_delegated_responder_is_asked_and_compared_with_its_issuer() {
    use super::ts_119_312::{Assessment, KeyRole, Parameter};
    use crate::trust::{CertifiedKey, KeyParameters, Responder, Trust};
    // The revocation module's instant, inside the fixture response's window.
    let at = Instant::from_unix_seconds(1_790_812_800);
    let ca = hex(revocation_fixtures::CA);
    let leaf = hex(revocation_fixtures::GOOD_LEAF);
    let (ca, leaf) = (
        x509::parse(&ca).expect("the CA parses"),
        x509::parse(&leaf).expect("the leaf parses"),
    );
    let response = hex(revocation_fixtures::OCSP_GOOD_BY_DELEGATE);
    let material = Material::read(&[], &[&response]);
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let trust = crate::trust::validate(&leaf, &[], &anchors, &material, at);
    let Trust::Anchored { responders, .. } = &trust else {
        panic!("the leaf chains to its CA: {trust:?}");
    };
    let [responder] = responders.as_slice() else {
        panic!("one delegate: {responders:?}");
    };
    assert_eq!(responder.about, 0);
    assert_eq!(
        responder.key.key,
        KeyParameters::Rsa {
            modulus_bits: 3_072,
            pss: Some(false),
        }
    );
    assert!(responder.key.validity.is_some());
    let (others, pairs) = other_keys(&[CertifiedKey::of(&leaf, None)], responders, &[]);
    assert_eq!(
        others.iter().map(|other| other.role).collect::<Vec<_>>(),
        [KeyRole::OcspResponder { about: 0 }]
    );
    assert_eq!(pairs, [], "the responder's certifier is the anchor");
    let path = [
        CertifiedKey::of(&leaf, None),
        CertifiedKey::of(&ca, Some(leaf.signature_algorithm)),
    ];
    let (_, pairs) = other_keys(&path, responders, &[]);
    let mut assessment = Assessment {
        components: Vec::new(),
        issues: Vec::new(),
        kept_by_certificate: false,
    };
    assessment.certifications(&pairs);
    let ca_role = KeyRole::CertificationAuthority { position: 1 };
    assert_eq!(
        assessment.issues,
        [Issue::WeakerThanCertified {
            certifier: ca_role,
            certified: KeyRole::OcspResponder { about: 0 },
            parameter: Parameter::Modulus,
            certifier_bits: 2_048,
            certified_bits: 3_072,
        }]
    );
    let other = hex(revocation_fixtures::REVOKED_LEAF);
    let other = x509::parse(&other).expect("the other leaf parses");
    let unanswered = crate::trust::validate(&other, &[], &anchors, &material, at);
    let Trust::Anchored { responders, .. } = &unanswered else {
        panic!("the leaf chains to its CA: {unanswered:?}");
    };
    assert_eq!(responders.as_slice(), &[] as &[Responder]);
}

/// The fixture of `tests/fixtures/token_path/generate.sh`: a token whose time-stamping unit is
/// issued by an intermediate authority under a test root, and the two delegated responders'
/// answers about that path's certificates. Every certificate names itself a test.
mod token_path {
    pub(super) const TOKEN: &[u8] = include_bytes!("../../../tests/fixtures/token_path/token.der");
    pub(super) const ROOT: &[u8] = include_bytes!("../../../tests/fixtures/token_path/root.der");
    pub(super) const UNIT_STATUS: &[u8] =
        include_bytes!("../../../tests/fixtures/token_path/unit-status.der");
    pub(super) const INTERMEDIATE_STATUS: &[u8] =
        include_bytes!("../../../tests/fixtures/token_path/intermediate-status.der");
}

/// TS 119 312 clause 9.5 over a token's own path, in the report itself (ADRs 3056 and 3057). The
/// document's second timestamp, taken as a time for the first, holds a token whose unit (RSA 3072,
/// to 2031-01-01) an intermediate authority (RSA 2048, to 2030-01-01) issued under the supplied
/// root, and the material holds a response about the unit by a delegate the intermediate certified
/// (RSA 3072, to 2028-01-01) and one about the intermediate by a delegate the root certified (RSA
/// 2048, to 2036-01-01). Read against the clause and Tables 2 and 6:
///
/// - the unit resists to its own `notAfter` under both rows: nothing;
/// - the intermediate's period runs to the unit's later `notAfter`, 2031, past Table 6's
///   `L[2026]` for 1 900 to 3 000 bits: outlived; and its modulus is smaller than the unit's and
///   than its responder's, each a *shall* broken;
/// - the unit's responder resists to 2028: nothing, and its pair is the one just named;
/// - the intermediate's responder runs to 2036, past Table 2's bare `L` (2034) and Table 6's
///   `L[2026]`: outlived twice, and in no pair, its certifier being the anchor.
///
/// With no anchor supplied the token's time is not established, no path validated, and only the
/// unit is asked, which raises nothing: the control that the path is what the issues come from.
#[test]
fn a_tokens_own_path_and_its_responders_are_asked_by_clause_9_5_in_the_report() {
    use super::ts_119_312::{KeyRole, Parameter};
    // 2027-01-01T00:00:00Z: after the token's `genTime`, inside every certificate's validity and
    // every response's window.
    let at = Instant::from_unix_seconds(1_798_761_600);
    let root = x509::parse(token_path::ROOT).expect("the fixture root parses");
    let material = Material::read(
        &[],
        &[token_path::UNIT_STATUS, token_path::INTERMEDIATE_STATUS],
    );
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let issues = |anchors: &TrustAnchors<'_>| token_path_report(anchors, &material, at);
    let authority = KeyRole::TimeStampingAuthority { position: 1 };
    let (established, asked) = issues(&TrustAnchors::of(std::slice::from_ref(&root)));
    assert!(established, "the token chains to the supplied root");
    assert_eq!(
        asked,
        [
            Issue::OtherKeyOutlived {
                key: authority,
                rule: Rule::RsaKeySizes,
                entry: "at least 1 900 and below 3 000 bits",
                class: Class::legacy_until(2026),
                // 2031-01-01T00:00:00Z, the unit's `notAfter`.
                until: Instant::from_unix_seconds(1_924_992_000),
            },
            Issue::OtherKeyOutlived {
                key: KeyRole::TimeStampingResponder { about: 1 },
                rule: Rule::SignatureAlgorithms,
                entry: "RSA-PKCS#1v1_5",
                class: Class::LEGACY,
                until: Instant::from_unix_seconds(2_082_758_400),
            },
            Issue::OtherKeyOutlived {
                key: KeyRole::TimeStampingResponder { about: 1 },
                rule: Rule::RsaKeySizes,
                entry: "at least 1 900 and below 3 000 bits",
                class: Class::legacy_until(2026),
                // 2036-01-01T00:00:00Z.
                until: Instant::from_unix_seconds(2_082_758_400),
            },
            Issue::WeakerThanCertified {
                certifier: authority,
                certified: KeyRole::TimeStampingUnit,
                parameter: Parameter::Modulus,
                certifier_bits: 2_048,
                certified_bits: 3_072,
            },
            Issue::WeakerThanCertified {
                certifier: authority,
                certified: KeyRole::TimeStampingResponder { about: 0 },
                parameter: Parameter::Modulus,
                certifier_bits: 2_048,
                certified_bits: 3_072,
            },
        ]
    );
    let (established, asked) = issues(&TrustAnchors::none());
    assert!(!established, "no anchor, no established time");
    assert_eq!(asked, []);
}

/// How [`report_on_token_path`] takes the token's imprint.
#[derive(Clone, Copy)]
enum Imprint {
    /// As the document reads: not the digest of the range.
    AsRead,
    /// With the second link's integrity set to what an honest imprint reads, which is how the
    /// report is asked about a token minted outside this tree.
    AsThoughItHeld,
}

/// The report on the first timestamp of [`token_path`]'s document, asked with `anchors` and
/// `material` at `at`, its token's imprint taken as `imprint` says.
fn report_on_token_path(
    anchors: &TrustAnchors<'_>,
    material: &Material<'_>,
    at: Instant,
    imprint: Imprint,
) -> Report {
    use crate::timestamp::chain;
    use crate::timestamp::tests::fixtures::two_timestamps_holding;
    let document = pdf_syntax::Document::open(two_timestamps_holding(token_path::TOKEN))
        .expect("the fixture opens");
    let found = crate::signature::signatures(&document);
    let mut chain = chain(&document, anchors, &[], material, at);
    if matches!(imprint, Imprint::AsThoughItHeld) {
        for link in chain
            .links
            .iter_mut()
            .filter(|link| link.covers.contains(&0))
        {
            link.integrity = crate::signature::Integrity::Unchanged {
                digest: Digest::Sha256,
            };
        }
    }
    let authenticity = Authenticity::Verified {
        digest: Digest::Sha256,
        family: Family::Rsa,
        key_bits: 3_072,
        over: Signed::TheDocumentsBytes,
    };
    Report::of(&Asked {
        signature: &found[0],
        authenticity: &authenticity,
        when: BestSignatureTime::now(at),
        chain: &chain,
        index: 0,
        material,
        stored: &StoredCertificates::none(),
        anchors,
        now: at,
        signatures: &found,
        lists: &[],
        path: &[],
        responders: &[],
        revocation_issued: None,
        revocation_issuer: None,
    })
}

/// d) ii) 2) asks for the "time of the document time-stamp/time assertion", and a token whose
/// imprint is not the digest of the bytes its range names is a time stamp over other bytes: ISO
/// 32000-2 §12.8.1, Table 255, has its `messageImprint` "a hash of the bytes of the document
/// indicated by the `ByteRange`", and EN 319 102-1 clause 5.5.4 step 3) a) drops such a token. The token's authority
/// is established under the supplied root either way, so its imprint is the only difference: read
/// as the document holds it, the report takes no time from it; with the imprint holding, it
/// takes one, established — the calibration (ADR 9094).
#[test]
fn a_document_timestamp_whose_imprint_is_not_its_ranges_is_no_time_over_the_signature() {
    // 2027-01-01T00:00:00Z, as in the clause 9.5 test over the same fixture.
    let at = Instant::from_unix_seconds(1_798_761_600);
    let root = x509::parse(token_path::ROOT).expect("the fixture root parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&root));
    let material = Material::read(
        &[],
        &[token_path::UNIT_STATUS, token_path::INTERMEDIATE_STATUS],
    );
    let stamps = |imprint| -> Vec<Assurance> {
        report_on_token_path(&anchors, &material, at, imprint)
            .times
            .into_iter()
            .filter(|timing| timing.kind == TimeKind::DocumentTimestamp)
            .map(|timing| timing.assurance)
            .collect()
    };
    let held = stamps(Imprint::AsThoughItHeld);
    assert!(
        matches!(
            held.as_slice(),
            [Assurance::Token {
                established: true,
                ..
            }]
        ),
        "the calibration: an honest imprint is one established time: {held:?}"
    );
    assert_eq!(stamps(Imprint::AsRead), []);
}

/// The report on the first timestamp of [`token_path`]'s document, asked with `anchors` and
/// `material` at `at`: whether a document timestamp's time was established, and the report's
/// clause 9.5 issues in its order.
///
/// The token was minted once outside this tree, so in this document its imprint is not the
/// digest of its range, and d) ii) 2) would take no time from it
/// (`a_document_timestamp_whose_imprint_is_not_its_ranges_is_no_time_over_the_signature`). What
/// these tests ask is clause 9.5 about the token's keys, a question its imprint does not enter, so
/// the report is asked as though the imprint held.
fn token_path_report(
    anchors: &TrustAnchors<'_>,
    material: &Material<'_>,
    at: Instant,
) -> (bool, Vec<Issue>) {
    let report = report_on_token_path(anchors, material, at, Imprint::AsThoughItHeld);
    let established = report.times.iter().any(|timing| {
        timing.kind == TimeKind::DocumentTimestamp
            && matches!(
                timing.assurance,
                Assurance::Token {
                    established: true,
                    ..
                }
            )
    });
    let clause_9_5: Vec<Issue> = report
        .security
        .expect("a suite was reached")
        .issues
        .into_iter()
        .filter(|issue| {
            matches!(
                issue,
                Issue::OtherKeyOutlived { .. }
                    | Issue::OtherKeyNotListed { .. }
                    | Issue::OtherKeyValidityNotRead { .. }
                    | Issue::WeakerThanCertified { .. }
                    | Issue::NotCompared { .. }
            )
        })
        .collect();
    (established, clause_9_5)
}

/// The signature's own `signature-time-stamp` attribute (§12.8.3.3.1), whose token carries its
/// time-stamping unit's certificate *and* the intermediate authority that issued it — the root
/// left out, an anchor being the reader's to supply — in the report end to end: the fixture of
/// `policy_rules::revocation_checks` (every key 2048-bit RSA, every certificate valid 2026-01-01
/// to 2036-01-01, the token's imprint over the `SignerInfo`'s signature `DE AD`, `genTime`
/// 2026-11-05T21:40:30Z, policy `1.2.3.4.1`, accuracy one second), signed into a document.
///
/// - **Validation and trust.** With the root as the anchor and both CRLs current, the time is
///   established; with no anchor it is not (step 4, `NoAnchorSupplied`).
/// - **§12.8.3.4.8.** With the intermediate's CRL listing the unit `keyCompromise` instead, the
///   four steps still hold, and the time "cannot be considered as reliable", so the report does
///   not state it established (ADR 3106).
/// - **Listing.** With no anchor and Austria's list publishing the root as a granted `TSA/QTST`
///   service, the token is established through that service and d) i) names it; ETSI TS 119 615
///   clause 4.6 is asked and finds no Member State, the unit's subject stating no `countryName`
///   (PRO-4.6.4-02), so clause 4.7 is `INDETERMINATE` with no `CC`.
/// - **TS 119 312 clause 9.5.** Where a path validated, the unit at position 0 and the intermediate
///   at position 1 are asked: each runs to 2036-01-01, past Table 2's `L` for PKCS #1 v1.5 and
///   Table 6's `L[2026]` for 1 900 to 3 000 bits, and neither modulus is smaller than the one it
///   certifies. With no path, the unit alone.
#[test]
fn a_signature_timestamps_unit_and_its_authority_are_reported_validated_trusted_and_listed() {
    use super::ts_119_312::KeyRole;
    use crate::policy_rules::revocation_checks::tests::fixtures as minted;
    use crate::trusted_list::time_stamp::tests::{PROVIDER, list, qtst};
    use crate::trusted_list::time_stamp::{Indication, TSA_QTST};
    let root_certificate = hex(minted::ROOT);
    let root = x509::parse(&root_certificate).expect("the fixture root parses");
    let (root_crl, intermediate_crl, revoked) = (
        hex(minted::ROOT_CRL),
        hex(minted::INTERMEDIATE_CRL),
        hex(minted::INTERMEDIATE_CRL_REVOKED),
    );
    let current = Material::read(&[&root_crl, &intermediate_crl], &[]);
    let compromised = Material::read(&[&root_crl, &revoked], &[]);
    let unit = KeyRole::TimeStampingUnit;
    let authority = KeyRole::TimeStampingAuthority { position: 1 };
    let anchored = TrustAnchors::of(std::slice::from_ref(&root));

    let (established, eu_qualified, listed, roles) = stamped_report(&anchored, &current, &[]);
    assert!(established, "the token's path reaches the supplied root");
    assert_eq!(eu_qualified, EuQualified::NoListSupplied);
    assert_eq!(listed, []);
    assert_eq!(roles, [unit, unit, authority, authority]);

    let (established, _, _, roles) = stamped_report(&TrustAnchors::none(), &current, &[]);
    assert!(!established, "no anchor, no established time");
    assert_eq!(roles, [unit, unit]);

    let (established, _, _, roles) = stamped_report(&anchored, &compromised, &[]);
    assert!(
        !established,
        "§12.8.3.4.8: a keyCompromise on the unit's path"
    );
    assert_eq!(roles, [unit, unit, authority, authority]);

    let lists = [list("AT", PROVIDER, &[qtst(&root_certificate)])];
    let (established, eu_qualified, listed, roles) =
        stamped_report(&TrustAnchors::none(), &current, &lists);
    assert!(established, "the list's service is the anchor");
    let EuQualified::Determined(time_stamp::Answer::Determined(outputs)) = eu_qualified else {
        panic!("clause 4.7 was asked: {eu_qualified:?}");
    };
    assert_eq!(outputs.results, Indication::Indeterminate);
    assert_eq!(outputs.country, None);
    assert_eq!(
        listed
            .iter()
            .map(|listed| (
                listed.territory.as_str(),
                listed.provider.as_str(),
                listed.service_type.as_str()
            ))
            .collect::<Vec<_>>(),
        [("AT", PROVIDER, TSA_QTST)]
    );
    assert_eq!(roles, [unit, unit, authority, authority]);
}

/// What [`a_signature_timestamps_unit_and_its_authority_are_reported_validated_trusted_and_listed`]
/// reads of the report under `anchors`, `material` and `lists`: the signature timestamp's
/// `established`, `eu_qualified` and `listed`, and the keys clause 9.5 found outlived, in order.
fn stamped_report(
    anchors: &TrustAnchors<'_>,
    material: &Material<'_>,
    lists: &[TrustedList],
) -> (bool, EuQualified, Vec<ListedAuthority>, Vec<KeyRole>) {
    use crate::policy_rules::revocation_checks::tests::fixtures as minted;
    use std::fmt::Write as _;
    // 2027-01-01T00:00:00Z: after `genTime` and every CRL's issue, inside every validity.
    let at = Instant::from_unix_seconds(1_798_761_600);
    let stamped =
        cms::fixtures::detached_with_signature_timestamp(&[0x00; 32], &hex(minted::TOKEN));
    let value = stamped.iter().fold(String::new(), |mut value, octet| {
        let _ = write!(value, "{octet:02x}");
        value
    });
    let (document, signature) = opened(fixtures::document(&value));
    let found = crate::signature::signatures(&document);
    let report = Report::of(&Asked {
        signature: &signature,
        authenticity: &Authenticity::Verified {
            digest: Digest::Sha256,
            family: Family::Rsa,
            key_bits: 3_072,
            over: Signed::TheDocumentsBytes,
        },
        when: BestSignatureTime::now(at),
        chain: &Chain::default(),
        index: 0,
        material,
        stored: &StoredCertificates::none(),
        anchors,
        now: at,
        signatures: &found,
        lists,
        path: &[],
        responders: &[],
        revocation_issued: None,
        revocation_issuer: None,
    });
    let stamp = report
        .times
        .into_iter()
        .find(|timing| timing.kind == TimeKind::SignatureTimestamp)
        .expect("the attribute covers the signature, so its time is reported");
    // 2026-11-05T21:40:30Z, the token's `genTime`.
    assert_eq!(stamp.at, Instant::from_unix_seconds(1_793_914_830));
    let Assurance::Token {
        established,
        policy,
        accuracy,
        eu_qualified,
        listed,
    } = stamp.assurance
    else {
        panic!("a token's assurance: {:?}", stamp.assurance);
    };
    assert_eq!(policy, "1.2.3.4.1");
    assert_eq!(
        accuracy.map(|accuracy| accuracy.micros_total()),
        Some(1_000_000)
    );
    let roles = report
        .security
        .expect("a suite was reached")
        .issues
        .into_iter()
        .filter_map(|issue| match issue {
            Issue::OtherKeyOutlived {
                key, class, until, ..
            } => {
                // 2036-01-01T00:00:00Z, every certificate's `notAfter`.
                assert_eq!(until, Instant::from_unix_seconds(2_082_758_400), "{key:?}");
                assert!(matches!(class, Class::Legacy { .. }), "{key:?}");
                Some(key)
            }
            Issue::WeakerThanCertified { .. } => panic!("no modulus is smaller: {issue:?}"),
            _ => None,
        })
        .collect();
    (established, eu_qualified, listed, roles)
}

/// A list from the signer's certificate's issuer, written with more entries than
/// [`crate::revocation::MAX_REVOKED_ENTRIES`] and the signer's serial after them, and
/// `entry_for`'s refusal for it: "a search that stopped early may not report \"not listed\"". RFC
/// 5280 section 6.3.3 (j) searches the complete list, so the search that stopped did not answer
/// d) ii) 4), and the times say so rather than read as a list naming nobody.
#[test]
fn a_list_too_long_to_search_is_a_revocation_not_searched() {
    use crate::revocation::MAX_REVOKED_ENTRIES;
    use crate::x509_built::tlv;
    let leaf = hex(revocation_fixtures::REVOKED_LEAF);
    let leaf = x509::parse(&leaf).expect("the leaf parses");
    let entry = |serial: &[u8]| {
        tlv(
            0x30,
            &[tlv(0x02, serial), tlv(0x17, b"260601000000Z")].concat(),
        )
    };
    // Twenty octets an entry, so that the list stays inside `der::MAX_VALUE`'s two mebibytes and
    // it is the entry bound, not the reader's, that stops the search.
    let filler = entry(&[0x7e]);
    assert_ne!(
        leaf.serial_number,
        [0x7e],
        "the leaf is listed after the bound"
    );
    let mut entries = Vec::new();
    for _ in 0..=MAX_REVOKED_ENTRIES {
        entries.extend_from_slice(&filler);
    }
    entries.extend(entry(leaf.serial_number));
    // sha256WithRSAEncryption, with its NULL parameters.
    let algorithm = [
        0x30, 0x0d, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b, 0x05, 0x00,
    ];
    let tbs = [
        tlv(0x02, &[1]),
        algorithm.to_vec(),
        tlv(0x30, leaf.issuer),
        tlv(0x17, b"260601000000Z"),
        tlv(0x17, b"360601000000Z"),
        tlv(0x30, &entries),
    ]
    .concat();
    let crl = tlv(
        0x30,
        &[
            tlv(0x30, &tbs),
            algorithm.to_vec(),
            tlv(0x03, &[0, 1, 2, 3]),
        ]
        .concat(),
    );
    let material = Material::read(&[&crl], &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let mut times = Vec::new();
    revocation_times(&leaf, &unknown(), &material, &mut times);
    assert_eq!(
        times,
        [
            Timing {
                kind: TimeKind::ListIssued {
                    next_update: Some(Instant::from_unix_seconds(2_095_891_200)),
                },
                at: Instant::from_unix_seconds(1_780_272_000),
                assurance: Assurance::StatedUnchecked(Evidence::CertificateRevocationList),
            },
            Timing {
                kind: TimeKind::RevocationNotSearched {
                    why: Unsearched::TooManyEntries,
                },
                at: Instant::from_unix_seconds(1_780_272_000),
                assurance: Assurance::StatedUnchecked(Evidence::CertificateRevocationList),
            },
        ]
    );
}

/// What [`revocation_times`] reports about `leaf` under `lists`, as `(kind, instant)` pairs.
fn times_about(leaf: &[u8], lists: &[&[u8]]) -> Vec<(TimeKind, i64)> {
    let leaf = x509::parse(leaf).expect("a fixture certificate parses");
    let material = Material::read(lists, &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let mut times = Vec::new();
    revocation_times(&leaf, &unknown(), &material, &mut times);
    times
        .into_iter()
        .map(|time| {
            assert_eq!(
                time.assurance,
                Assurance::StatedUnchecked(Evidence::CertificateRevocationList)
            );
            (time.kind, time.at.unix_seconds())
        })
        .collect()
}

/// `tests/fixtures/scoped_revocation/`'s and `alternative_names/`'s lists' `thisUpdate`, and every
/// entry's revocation date: 2026-09-01T00:00:00Z.
const SEPTEMBER_2026: i64 = 1_788_220_800;

/// Their `nextUpdate`, 2027-09-01T00:00:00Z.
const SEPTEMBER_2027: Instant = Instant::from_unix_seconds(1_819_756_800);

/// **d) ii) 4)'s revocation time comes from the list that revokes the certificate, an indirect one
/// included** (review 2468-S08). `leaf-named.der` names one distribution point whose `cRLIssuer`
/// is the signer; the signer's `indirect.crl` attributes its second entry to the CA and names the
/// leaf's serial (RFC 5280 sections 6.3.3 (b)(1) and 5.3.3, the fixture's README). The root's
/// list is the root's and says nothing about a certificate the CA issued.
#[test]
fn an_indirect_lists_revocation_is_reported_with_its_time() {
    macro_rules! scoped {
        ($name:literal) => {
            include_bytes!(concat!("../../../tests/fixtures/scoped_revocation/", $name)).as_slice()
        };
    }
    assert_eq!(
        times_about(
            scoped!("leaf-named.der"),
            &[scoped!("root.crl"), scoped!("indirect.crl")]
        ),
        [
            (
                TimeKind::ListIssued {
                    next_update: Some(SEPTEMBER_2027),
                },
                SEPTEMBER_2026
            ),
            (TimeKind::Revocation { suspended: false }, SEPTEMBER_2026),
        ]
    );
    // The other direction: the CA's list of CA certificates alone (section 5.2.5's
    // `onlyContainsCACerts`) leaves an end-entity certificate out, so it states nothing about it.
    assert_eq!(
        times_about(scoped!("leaf-kept.der"), &[scoped!("authorities-only.crl")]),
        []
    );
}

/// **An indirect entry that names the certificate's issuer by its alternative name is that
/// issuer's** (section 5.3.3, ADR 4248): `alternative_names/indirect.crl`'s first entry names the
/// CA by the alias `leaf-indirect.der` states in `issuerAltName`, and revokes it.
#[test]
fn an_entry_naming_the_issuer_by_an_alternative_name_is_reported() {
    macro_rules! alternative {
        ($name:literal) => {
            include_bytes!(concat!("../../../tests/fixtures/alternative_names/", $name)).as_slice()
        };
    }
    let times = times_about(
        alternative!("leaf-indirect.der"),
        &[alternative!("root.crl"), alternative!("indirect.crl")],
    );
    assert_eq!(
        times.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
        [
            TimeKind::ListIssued {
                next_update: Some(SEPTEMBER_2027),
            },
            TimeKind::Revocation { suspended: false },
        ]
    );
}

/// **A delta CRL beside the complete list that answered is named as set aside** (review
/// 2468-S07, ADR 4249). `tests/fixtures/delta_revocation/`: the CA's complete list (issued
/// 2026-09-01) and its delta (issued 2026-09-15, section 5.2.4's `deltaCRLIndicator`), neither
/// naming the leaf. The validation path answers from the complete list alone; the report names
/// the delta with its own time, so a reader can see that a newer list was not applied.
#[test]
fn a_delta_list_is_reported_as_set_aside() {
    macro_rules! delta {
        ($name:literal) => {
            include_bytes!(concat!("../../../tests/fixtures/delta_revocation/", $name)).as_slice()
        };
    }
    assert_eq!(
        times_about(
            delta!("leaf.der"),
            &[delta!("complete.crl"), delta!("delta.crl")]
        ),
        [
            (
                TimeKind::ListIssued {
                    next_update: Some(SEPTEMBER_2027),
                },
                SEPTEMBER_2026
            ),
            (
                TimeKind::DeltaListSetAside {
                    next_update: Some(SEPTEMBER_2027),
                },
                // 2026-09-15T00:00:00Z.
                1_789_430_400
            ),
        ]
    );
}

/// **An answer about another authority's certificate of the same number is not this one's**
/// (review 3201 T13). RFC 6960 section 4.1.1 names a certificate by its issuer's name and key as
/// well as its serial number, whether or not the issuer's certificate is at hand to check the key.
#[test]
fn another_authoritys_answer_for_the_same_serial_states_no_time() {
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let known = issuers_of(&leaf, &anchors, &[], &[]);
    assert_eq!(known.signed.len(), 1);
    let nobody = unknown();
    let stated = |response: &[u8], issuers: &Issuers<'_>| {
        let material = Material::read(&[], &[response]);
        assert!(material.refused.is_empty(), "{:?}", material.refused);
        let mut times = Vec::new();
        revocation_times(&leaf, issuers, &material, &mut times);
        times.len()
    };
    let other = include_bytes!("../../../tests/fixtures/path_answers/other.ocsp");
    let own = include_bytes!("../../../tests/fixtures/path_answers/current.ocsp");
    let late = include_bytes!("../../../tests/fixtures/path_answers/late.ocsp");
    assert_eq!(stated(other, &nobody), 0);
    assert_eq!(stated(other, &known), 0);
    assert_eq!(stated(own, &nobody), 1);
    assert_eq!(stated(own, &known), 1);
    // Its delegate's certificate had ended, so the validation path takes no answer from it.
    assert_eq!(stated(late, &known), 0);
}

/// RFC 5280 section 6.3.3 (g) has the signature on a list validated before anything it states is
/// taken. Where the issuer's key is at hand, a list under its name whose signature is not that
/// key's states no time and no revocation; without the key nobody can ask, and it is reported as
/// one whose signature was not checked.
#[test]
fn a_list_its_issuer_did_not_sign_states_no_time() {
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let known = issuers_of(&leaf, &anchors, &[], &[]);
    assert_eq!(known.signed.len(), 1);
    let nobody = unknown();
    let stated = |list: &[u8], issuers: &Issuers<'_>| {
        let material = Material::read(&[list], &[]);
        assert!(material.refused.is_empty(), "{:?}", material.refused);
        let mut times = Vec::new();
        revocation_times(&leaf, issuers, &material, &mut times);
        times.len()
    };
    let own = include_bytes!("../../../tests/fixtures/path_answers/leaf-compromised.crl");
    let mut forged = own.to_vec();
    *forged.last_mut().expect("a list has octets") ^= 1;
    // When the list was issued, and when the certificate was revoked.
    assert_eq!(stated(own, &known), 2);
    assert_eq!(stated(&forged, &known), 0);
    assert_eq!(stated(&forged, &nobody), 2);
}

/// `octets` with the last octet of every `ecdsa-with-SHA256` (RFC 5758 section 3.2) changed, so that
/// it names an algorithm nobody assigned.
fn signed_otherwise(octets: &[u8]) -> Vec<u8> {
    const ECDSA_WITH_SHA256: [u8; 10] =
        [0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];
    let mut out = octets.to_vec();
    let places: Vec<usize> = octets
        .windows(ECDSA_WITH_SHA256.len())
        .enumerate()
        .filter(|(_, window)| **window == ECDSA_WITH_SHA256)
        .map(|(at, _)| at.saturating_add(ECDSA_WITH_SHA256.len()).saturating_sub(1))
        .collect();
    assert!(!places.is_empty(), "a structure signed with ECDSA");
    for at in places {
        out[at] = 0x7F;
    }
    out
}

/// **What could not be asked is said, and is not a no** (review 3356 C05). A list and a response
/// under an algorithm this program does not compute keep the times they state, each marked as one
/// whose signature was not checked; a list the key did not sign still states none.
#[test]
fn a_statement_whose_signature_is_not_computed_is_reported_as_that() {
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let known = issuers_of(&leaf, &anchors, &[], &[]);
    let stated = |lists: &[&[u8]], responses: &[&[u8]]| {
        let material = Material::read(lists, responses);
        assert!(material.refused.is_empty(), "{:?}", material.refused);
        let mut times = Vec::new();
        revocation_times(&leaf, &known, &material, &mut times);
        times
            .into_iter()
            .map(|time| time.assurance)
            .collect::<Vec<_>>()
    };
    let list = include_bytes!("../../../tests/fixtures/path_answers/leaf-compromised.crl");
    let response = include_bytes!("../../../tests/fixtures/path_answers/current.ocsp");
    let (by_list, by_response) = (Evidence::CertificateRevocationList, Evidence::OcspResponse);
    // When the list was issued, and when the certificate was revoked.
    assert_eq!(stated(&[list], &[]), vec![Assurance::StatedBy(by_list); 2]);
    assert_eq!(
        stated(&[&signed_otherwise(list)], &[]),
        vec![Assurance::StatedUnchecked(by_list); 2]
    );
    assert_eq!(stated(&[], &[response]), [Assurance::StatedBy(by_response)]);
    assert_eq!(
        stated(&[], &[&signed_otherwise(response)]),
        [Assurance::StatedUnchecked(by_response)]
    );
}

/// **A certificate that did not sign the signer's is not its issuer, whatever it is called** (review
/// 3356 C06). The certificates a signature carries are covered by no digest, so one of anybody's
/// making under the issuer's name may stand there; the list the issuer made stays in the report.
#[test]
fn a_planted_certificate_under_the_issuers_name_hides_no_list() {
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let mut planted = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/root.der"
    ))
    .expect("another authority parses");
    assert_ne!(planted.public_key_bits, ca.public_key_bits);
    planted.subject = ca.subject;
    planted.subject_encoding = ca.subject_encoding;
    let list = include_bytes!("../../../tests/fixtures/path_answers/leaf-compromised.crl");
    let material = Material::read(&[list], &[]);
    let nobody = TrustAnchors::of(&[]);
    let as_an_anchor = TrustAnchors::of(std::slice::from_ref(&planted));
    let the_issuers = std::slice::from_ref(&ca);
    for (anchors, carried, keys) in [
        (&nobody, std::slice::from_ref(&planted), 0),
        (&as_an_anchor, &[], 0),
        (&as_an_anchor, the_issuers, 1),
    ] {
        let issuers = issuers_of(&leaf, anchors, carried, &[]);
        assert_eq!(issuers.signed.len(), keys);
        let mut times = Vec::new();
        revocation_times(&leaf, &issuers, &material, &mut times);
        let assurance = if keys == 0 {
            Assurance::StatedUnchecked(Evidence::CertificateRevocationList)
        } else {
            Assurance::StatedBy(Evidence::CertificateRevocationList)
        };
        let said: Vec<_> = times.into_iter().map(|time| time.assurance).collect();
        assert_eq!(said, vec![assurance; 2]);
    }
}

/// The signature RFC 6960 section 4.2.1 puts on a response is over all of its statuses, so who
/// signed it is asked once, however many of them name the certificate.
#[test]
fn who_signed_a_response_is_asked_once_for_all_its_statuses() {
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let known = issuers_of(&leaf, &anchors, &[], &[]);
    let own: &[u8] = include_bytes!("../../../tests/fixtures/path_answers/current.ocsp");
    let mut material = Material::read(&[], &[own]);
    let response = material.responses.first_mut().expect("the response reads");
    let status = *response.responses.first().expect("it states a status");
    response.responses = vec![status; revocation::MAX_SINGLE_RESPONSES];

    revocation::AUTHORISED.with(|count| count.set(0));
    let mut times = Vec::new();
    revocation_times(&leaf, &known, &material, &mut times);
    assert_eq!(times.len(), revocation::MAX_SINGLE_RESPONSES);
    assert_eq!(revocation::AUTHORISED.with(std::cell::Cell::get), 1);
}

/// **A signature value that is none is a no, and not a check that could not be made** (review 3362
/// C08). A list whose `r` no ECDSA signature can hold, and a response stated under RSA where the
/// issuer's key is on a curve and nobody else was named to answer, are nobody's this report knows.
#[test]
fn a_statement_no_key_at_hand_can_have_signed_states_no_time() {
    const SHA256_WITH_RSA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B];
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let anchors = TrustAnchors::of(std::slice::from_ref(&ca));
    let known = issuers_of(&leaf, &anchors, &[], &[]);
    let own = include_bytes!("../../../tests/fixtures/path_answers/leaf-compromised.crl");
    let genuine = Material::read(&[own], &[]);
    // `ECDSA-Sig-Value` (RFC 3279 section 2.2.3) ends the list: a header of two octets, then `r`'s.
    let value = own.len() - genuine.lists.first().expect("a list").signature.len();
    let width = usize::from(own[value + 3]);
    let mut forged = own.to_vec();
    forged[value + 4..value + 4 + width].fill(0xFF);
    let material = Material::read(&[&forged], &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let mut times = Vec::new();
    revocation_times(&leaf, &known, &material, &mut times);
    assert_eq!(times, []);

    let answer: &[u8] = include_bytes!("../../../tests/fixtures/path_answers/current.ocsp");
    let mut material = Material::read(&[], &[answer]);
    let response = material.responses.first_mut().expect("the response reads");
    response.signature_algorithm = SHA256_WITH_RSA;
    response.certificates = Vec::new();
    revocation_times(&leaf, &known, &material, &mut times);
    assert_eq!(times, []);
}

/// **A list signed by another key under the issuer's name is reported as that** (review 3362 C09).
/// The certificate of that key is carried or stored beside the issuer's, and nothing here decides
/// whether it is the authority's second key or somebody's who took the name.
#[test]
fn a_list_by_another_key_of_the_issuers_name_is_reported_as_signed_under_the_name() {
    macro_rules! fixture {
        ($name:literal) => {
            include_bytes!(concat!(
                "../../../tests/fixtures/two_keys_of_one_name/",
                $name
            ))
            .as_slice()
        };
    }
    let parsed = |octets| x509::parse(octets).expect("a fixture certificate parses");
    let leaf = parsed(fixture!("leaf.der"));
    let (first, second) = (
        parsed(fixture!("first.der")),
        parsed(fixture!("second.der")),
    );
    let nobody = TrustAnchors::of(&[]);
    let material = Material::read(&[fixture!("by-the-second.crl")], &[]);
    let list = Evidence::CertificateRevocationList;
    let said = |carried: &[x509::Certificate<'_>], stored: &[x509::Certificate<'_>]| {
        let issuers = issuers_of(&leaf, &nobody, carried, stored);
        let mut times = Vec::new();
        revocation_times(&leaf, &issuers, &material, &mut times);
        times
            .into_iter()
            .map(|time| time.assurance)
            .collect::<Vec<_>>()
    };
    let under_the_name = vec![Assurance::StatedUnderTheName(list); 2];
    assert_eq!(said(&[first, second], &[]), under_the_name);
    assert_eq!(said(&[first], &[second]), under_the_name);
    // The issuer's key alone: it did not sign the list, and nobody else is named.
    assert_eq!(said(&[first], &[]), []);
    // No key that signed the signer's certificate, so the list's own is not known to be another's.
    assert_eq!(said(&[], &[]), vec![Assurance::StatedUnchecked(list); 2]);
}

/// **A copy of the issuer's certificate is no further issuer** (review 3362 C10): each list is asked
/// of each key once, however many certificates of the signature repeat it, so what is checked grows
/// with the certificates and the lists and not with their product. Keys without end under the name
/// are cut, and then a list none of those asked signed is not known to be nobody's.
#[test]
fn copies_of_the_issuers_certificate_multiply_no_signature_check() {
    let leaf = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/leaf.der"
    ))
    .expect("the signer parses");
    let ca = x509::parse(include_bytes!(
        "../../../tests/fixtures/path_answers/ca.der"
    ))
    .expect("its authority parses");
    let nobody = TrustAnchors::of(&[]);
    let list: &[u8] = include_bytes!("../../../tests/fixtures/path_answers/leaf-compromised.crl");
    let checked = |copies: usize| {
        let material = Material::read(&vec![list; copies], &[]);
        let lists = material.lists.len();
        crate::certificate_signature::CHECKED.with(|count| count.set(0));
        let issuers = issuers_of(&leaf, &nobody, &vec![ca; copies], &[]);
        assert_eq!(issuers.signed.len(), 1);
        let mut times = Vec::new();
        revocation_times(&leaf, &issuers, &material, &mut times);
        assert_eq!(times.len(), 2 * lists);
        (
            crate::certificate_signature::CHECKED.with(std::cell::Cell::get),
            lists,
        )
    };
    for copies in [1, 40] {
        let (asked, lists) = checked(copies);
        assert_eq!(asked, 1 + lists);
    }

    // Fifty keys under the name, none of which signed anything.
    let keys: Vec<[u8; 65]> = (0..50).map(|n| [n; 65]).collect();
    let planted: Vec<_> = keys
        .iter()
        .map(|key| {
            let mut planted = ca;
            planted.public_key_bits = key;
            planted.public_key = x509::PublicKey::Unverifiable { algorithm: key };
            planted
        })
        .collect();
    let issuers = issuers_of(&leaf, &nobody, &planted, &[]);
    assert_eq!(issuers.signed.len(), 0);
    assert_eq!(issuers.namesakes.len(), MAX_ISSUER_KEYS);
    assert!(issuers.cut);
}
