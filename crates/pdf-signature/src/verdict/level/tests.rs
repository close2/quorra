//! ETSI TS 119 172-4 clause 4.4.2's process, a test per branch of each requirement.
//!
//! The inputs are clause 4.4's and clause 4.5's outputs (ETSI TS 119 615 V1.3.1 clauses 4.4.3 and
//! 4.5.3) written out, and clause 4.2's result as a flag; each expected value is the branch the
//! test names, read off TS 119 172-4 V1.2.1's text (`doc/questions/A1171`), and Annex A's
//! identifiers off its items 1) b) and 2) b). [`determine`] over a real signature is pinned by the
//! tests after [`listed_level`], over this crate's own fixture range
//! (`crate::verdict::tests::fixtures`) signed by certificates generated for them.

use super::*;
use crate::trusted_list::determination::qscd::Qscd;
use crate::trusted_list::determination::{Determination, Indication};

/// A validation whose signed reference is present and whose status run did not pass.
const NOT_FRESH: Validation = Validation {
    references_its_certificate: true,
    status_checked_and_fresh: false,
};

/// Clause 4.4's outputs with `status` and `results`, and clause 4.5's with `device_status` and
/// `device`.
fn determined(
    status: QcStatus,
    results: &[Indication],
    device_status: QcStatus,
    device: Option<QscdIndication>,
) -> Qualification {
    Qualification::Determined {
        territory: "AT".to_owned(),
        sequence_number: 1,
        determination: Determination {
            status,
            sub_status: Vec::new(),
            results: results.to_vec(),
            sets_of_qe: [Vec::new(), Vec::new(), Vec::new()],
        },
        qscd: Qscd {
            status: device_status,
            sub_status: Vec::new(),
            result: device,
        },
    }
}

/// A certificate clause 4.4 passed with `results`, whose key clause 4.5 found `QSCD_YES`.
fn on_a_device(results: &[Indication]) -> Qualification {
    determined(
        QcStatus::Passed,
        results,
        QcStatus::Passed,
        Some(QscdIndication::Yes),
    )
}

/// REQ-4.4.2-06, first branch, for signatures: `QC_For_eSig` passed (-02 a)), `QSCD_YES` passed
/// (-05 a)), and clause 4.2 `TOTAL-PASSED` — an EU qualified electronic signature, Annex A i).
#[test]
fn a_qualified_certificate_on_a_device_with_a_passed_validation_is_a_qualified_signature() {
    let level = join(&on_a_device(&[Indication::QcForESig]), Validation::PASSED);
    assert_eq!(
        level,
        Level {
            answer: Answer::Qualified(Purpose::Signature),
            decided_by: Requirement::Join,
            certificate: Some(Purpose::Signature),
            validation: Validation::PASSED,
        }
    );
    assert_eq!(level.annex_a(), Some(Type::QualifiedSignature));
    assert_eq!(
        Type::QualifiedSignature.identifier(),
        Some("0.4.0.191724.1.2.1"),
        "Annex A: id-etsi-dst-euqesig is id-etsi-sars-SigType 1, id-etsi-sars-SigType is \
         id-etsi-sars 2, and id-etsi-sars is {{ 0 4 0 191724 1 }}"
    );
}

/// REQ-4.4.2-06, first branch, "respectively" for seals: `QC_For_eSeal` — Annex A iv).
#[test]
fn a_qualified_seal_certificate_on_a_device_with_a_passed_validation_is_a_qualified_seal() {
    let level = join(&on_a_device(&[Indication::QcForESeal]), Validation::PASSED);
    assert_eq!(level.answer, Answer::Qualified(Purpose::Seal));
    assert_eq!(level.certificate, Some(Purpose::Seal));
    assert_eq!(level.annex_a(), Some(Type::QualifiedSeal));
    assert_eq!(Type::QualifiedSeal.identifier(), Some("0.4.0.191724.1.2.4"));
}

/// REQ-4.4.2-06, second branch: certificate and device determined, clause 4.2 not
/// `TOTAL-PASSED` — not determined as qualified, and NOTE 5 supports no Annex A type.
#[test]
fn without_a_passed_validation_the_join_does_not_determine_a_qualified_signature() {
    let level = join(&on_a_device(&[Indication::QcForESig]), NOT_FRESH);
    assert_eq!(
        level,
        Level {
            answer: Answer::NotQualified,
            decided_by: Requirement::Join,
            certificate: Some(Purpose::Signature),
            validation: NOT_FRESH,
        }
    );
    assert_eq!(level.annex_a(), None);
}

/// REQ-4.4.2-05 b): `QSCD_NO` stops the process, indeterminate; the certificate stays determined
/// under -02 a), so with a passed validation Annex A ii) — an advanced signature supported by an
/// EU qualified certificate.
#[test]
fn a_key_not_on_a_device_is_indeterminate_and_advanced_on_a_qualified_certificate() {
    let qualification = determined(
        QcStatus::Passed,
        &[Indication::QcForESig],
        QcStatus::Passed,
        Some(QscdIndication::No),
    );
    let level = join(&qualification, Validation::PASSED);
    assert_eq!(
        level,
        Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Device,
            certificate: Some(Purpose::Signature),
            validation: Validation::PASSED,
        }
    );
    assert_eq!(
        level.annex_a(),
        Some(Type::AdvancedSignatureOnQualifiedCertificate)
    );
    assert_eq!(
        Type::AdvancedSignatureOnQualifiedCertificate.identifier(),
        Some("0.4.0.191724.1.2.2")
    );
    assert_eq!(join(&qualification, NOT_FRESH).annex_a(), None);
}

/// REQ-4.4.2-05 b) for a seal: `QSCD_INDETERMINATE` (PRO-4.5.4-03 a) 2) sets it with
/// `PROCESS_PASSED_WITH_WARNING`) — indeterminate, Annex A v).
#[test]
fn an_indeterminate_device_for_a_seal_is_indeterminate_and_advanced_on_a_qualified_certificate() {
    let level = join(
        &determined(
            QcStatus::Passed,
            &[Indication::QcForESeal],
            QcStatus::PassedWithWarning,
            Some(QscdIndication::Indeterminate),
        ),
        Validation::PASSED,
    );
    assert_eq!(level.answer, Answer::Indeterminate);
    assert_eq!(level.decided_by, Requirement::Device);
    assert_eq!(
        level.annex_a(),
        Some(Type::AdvancedSealOnQualifiedCertificate)
    );
    assert_eq!(
        Type::AdvancedSealOnQualifiedCertificate.identifier(),
        Some("0.4.0.191724.1.2.5")
    );
}

/// REQ-4.4.2-05 names `PROCESS_PASSED`: `QSCD_YES` under `PROCESS_PASSED_WITH_WARNING` is the
/// other value, and the process stops.
#[test]
fn a_device_found_with_a_warning_does_not_meet_req_05() {
    let level = join(
        &determined(
            QcStatus::Passed,
            &[Indication::QcForESig],
            QcStatus::PassedWithWarning,
            Some(QscdIndication::Yes),
        ),
        Validation::PASSED,
    );
    assert_eq!(level.answer, Answer::Indeterminate);
    assert_eq!(level.decided_by, Requirement::Device);
}

/// REQ-4.4.2-05 b): clause 4.5 failed and set no result (PRO-4.5.4-02).
#[test]
fn a_failed_device_determination_is_indeterminate() {
    let level = join(
        &determined(
            QcStatus::Passed,
            &[Indication::QcForESig],
            QcStatus::Failed,
            None,
        ),
        Validation::PASSED,
    );
    assert_eq!(level.answer, Answer::Indeterminate);
    assert_eq!(level.decided_by, Requirement::Device);
}

/// REQ-4.4.2-02 b): a certificate clause 4.4 found `Not_Qualified` stops the process before the
/// device is asked — even a `QSCD_YES` does not reach the join — and with a passed validation
/// NOTE 5 supports an advanced signature or seal, Annex A iii) or vi), which no single identifier
/// names.
#[test]
fn a_certificate_not_qualified_is_indeterminate_and_advanced() {
    let qualification = on_a_device(&[Indication::NotQualified]);
    let level = join(&qualification, Validation::PASSED);
    assert_eq!(
        level,
        Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Certificate,
            certificate: None,
            validation: Validation::PASSED,
        }
    );
    assert_eq!(level.annex_a(), Some(Type::Advanced));
    assert_eq!(Type::Advanced.identifier(), None);
    assert_eq!(join(&qualification, NOT_FRESH).annex_a(), None);
}

/// REQ-4.4.2-02 names `PROCESS_PASSED`: `QC_For_eSig` under `PROCESS_PASSED_WITH_WARNING` (PRO-4.4.4-36
/// b)) is the other value, and the process stops at -02.
#[test]
fn a_certificate_found_with_a_warning_does_not_meet_req_02() {
    let level = join(
        &determined(
            QcStatus::PassedWithWarning,
            &[Indication::QcForESig],
            QcStatus::Passed,
            Some(QscdIndication::Yes),
        ),
        Validation::PASSED,
    );
    assert_eq!(level.answer, Answer::Indeterminate);
    assert_eq!(level.decided_by, Requirement::Certificate);
    assert_eq!(level.certificate, None);
}

/// REQ-4.4.2-02 b): a failed clause 4.4, `INDET_QC_For_eSig` and a QWAC alone each hold neither
/// `QC_For_eSig` nor `QC_For_eSeal` under `PROCESS_PASSED`.
#[test]
fn every_other_certificate_answer_stops_at_req_02() {
    for (status, results) in [
        (QcStatus::Failed, vec![Indication::QcForESig]),
        (QcStatus::Passed, vec![Indication::IndetQcForESig]),
        (QcStatus::Passed, vec![Indication::Qwac]),
        (QcStatus::Passed, vec![Indication::NotQualifiedForESeal]),
        // Table 4's error pair, which a passed run never holds (PRO-4.4.4-32 b)).
        (
            QcStatus::Passed,
            vec![Indication::QcForESig, Indication::QcForESeal],
        ),
    ] {
        let level = join(&on_a_device_with(status, &results), Validation::PASSED);
        assert_eq!(
            (level.answer, level.decided_by),
            (Answer::Indeterminate, Requirement::Certificate),
            "{status:?} {results:?}"
        );
    }
}

fn on_a_device_with(status: QcStatus, results: &[Indication]) -> Qualification {
    determined(status, results, QcStatus::Passed, Some(QscdIndication::Yes))
}

/// REQ-4.4.2-02 b): where clause 4.4 did not run — no list of the issuer's territory, an issuer
/// naming no country — its `QC-Status` holds no `PROCESS_PASSED`.
#[test]
fn a_clause_4_4_that_did_not_run_stops_at_req_02() {
    for qualification in [
        Qualification::NoListForTerritory("AT".to_owned()),
        Qualification::IssuerStatesNoCountry,
        Qualification::NoCertificate,
    ] {
        let level = join(&qualification, Validation::PASSED);
        assert_eq!(level.decided_by, Requirement::Certificate);
        assert_eq!(level.answer, Answer::Indeterminate);
    }
}

/// ADR 2834: a locally valid signature's anchor is the reader's own, not REQ-4.2-03 a)'s, so it
/// has no level at all.
#[test]
fn a_locally_valid_signature_has_no_level() {
    use crate::verdict::tests::fixtures;
    let (document, signature) = crate::verdict::tests::opened(fixtures::signed());
    let root = crate::x509_fixtures::hex(fixtures::ROOT);
    let parsed = [crate::x509::parse(&root).expect("the root parses")];
    let at = crate::verdict::tests::AT;
    let trust = signature.trust(&TrustAnchors::of(&parsed), &Material::none(), at);
    let anchored = Anchored::of(&trust).expect("the path reaches the root");
    let integrity = signature.integrity(document.bytes());
    let authenticity = signature.authenticity(document.bytes());
    let verdict = Verdict::reached(
        &integrity,
        &crate::verdict::Binding::whole(),
        &authenticity,
        &anchored,
        Acceptance::UnknownRevocationAccepted,
        Timestamps::None,
        crate::verdict::BestSignatureTime::now(at),
    );
    let valid = verdict.valid().expect("locally valid");
    let asked = Asked {
        signature: &signature,
        integrity: &integrity,
        binding: &crate::verdict::Binding::whole(),
        authenticity: &authenticity,
        lists: &[],
        material: &Material::none(),
        timestamps: Timestamps::None,
        rules: Rules::default(),
        stored: &crate::signature::StoredCertificates::none(),
    };
    assert_eq!(determine(valid, &asked), None);
}

/// REQ-4.2-03 c) i): a listed path a host's acceptance made valid with no revocation material is
/// not clause 4.2's `TOTAL-PASSED`, because that validation checks the status and accepts no
/// unknown one. The fixture's issuer names no country, so the process stops at REQ-4.4.2-02 with
/// no Annex A type.
#[test]
fn a_listed_path_valid_only_by_the_hosts_acceptance_is_not_total_passed() {
    use crate::trusted_list::tests::{GRANTED_AT_LATER, Written, list_xml};
    use crate::verdict::tests::fixtures;
    let (document, signature) = crate::verdict::tests::opened(fixtures::signed());
    let root = crate::x509_fixtures::hex(fixtures::ROOT);
    let service = Written {
        identity: Some(&root),
        ..GRANTED_AT_LATER
    };
    let lists = [
        TrustedList::read(list_xml("AT", &[("A provider", &[service])]).as_bytes())
            .expect("the written list reads"),
    ];
    let at = crate::verdict::tests::AT;
    let found = crate::trusted_list::listed_anchors(
        &lists,
        &signature,
        &crate::signature::StoredCertificates::none(),
        at,
    );
    let [(listing, identities)] = found.as_slice() else {
        panic!("one service issued the signer: {found:?}");
    };
    let parsed: Vec<_> = identities
        .iter()
        .map(|der| crate::x509::parse(der).expect("the identity parses"))
        .collect();
    let trust = signature.trust(&TrustAnchors::of(&parsed), &Material::none(), at);
    let anchored = Anchored::listed(&trust, listing.clone()).expect("the path reaches the root");
    let integrity = signature.integrity(document.bytes());
    let authenticity = signature.authenticity(document.bytes());
    let verdict = Verdict::reached(
        &integrity,
        &crate::verdict::Binding::whole(),
        &authenticity,
        &anchored,
        Acceptance::UnknownRevocationAccepted,
        Timestamps::None,
        crate::verdict::BestSignatureTime::now(at),
    );
    let valid = verdict.valid().expect("valid under the host's acceptance");
    let asked = Asked {
        signature: &signature,
        integrity: &integrity,
        binding: &crate::verdict::Binding::whole(),
        authenticity: &authenticity,
        lists: &lists,
        material: &Material::none(),
        timestamps: Timestamps::None,
        rules: Rules::default(),
        stored: &crate::signature::StoredCertificates::none(),
    };
    assert_eq!(
        determine(valid, &asked),
        Some(Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Certificate,
            certificate: None,
            validation: Validation {
                references_its_certificate: false,
                status_checked_and_fresh: false,
            },
        })
    );
}

/// A root generated for these tests, `C=AT, O=quorra`, 2026 to 2036, which the written list
/// publishes as a `CA/QC` service.
const LISTED_ROOT: &str = "\
    3082033d30820225a003020102020160300d06092a864886f70d01010b05003040310b3009060355040613024154310f\
    300d060355040a0c0671756f7272613120301e06035504030c1771756f727261206c6973746564207465737420726f6f\
    74301e170d3236303130313030303030305a170d3336303130313030303030305a3040310b3009060355040613024154\
    310f300d060355040a0c0671756f7272613120301e06035504030c1771756f727261206c697374656420746573742072\
    6f6f7430820122300d06092a864886f70d01010105000382010f003082010a0282010100c00b49339fbc12459e1fefe4\
    437d524051cfa34b4b6be6a836f97e38669d780383db58b423c80244380af4f53130c2c2b6f1f9d5752c650128fbcedd\
    91a4bfe57499ccc6abb3b74d76dbb788220ac4a74dbfc39520a14289b5ab503d7b253b93cacbaa6e13105eb7208c5b0b\
    e6e2ad598955eac0ccfdc889cde8c11465e83b2e252963a2a049347b9b6b80001456fde7c8b84ae011bcfe4d39a69f40\
    ffb504c8fe806804f4cae6957ba1d184823303aeffaa1c18dcaaec85eadf02232914b7371a2f9865930ee33c8ce1a437\
    4ebfe5bd12ce5e22bb0ebb1b4646d52cf969cedbc383ad2c6994caf20fd5ea5db6831962cbfba801a3ba372c30f49f9a\
    4a9f24f30203010001a3423040300f0603551d130101ff040530030101ff300e0603551d0f0101ff040403020106301d\
    0603551d0e04160414c68d04232ec93ac5ecb061ed184aeca5370f793e300d06092a864886f70d01010b050003820101\
    002e2caf4345242280a02887f057f3509dd865b734f052f7da54014e2d60d520454dd3e047eb27924d028e4456d9f35d\
    7a4c7cfcd2ea509b12f0ef8386090dfb1d920b3d386356709e97a6201522e664415bbbec75398f0d5330950223a01bca\
    b054d4df351065a9dad9a7f10624dcb59979924042860ad7ea711b9eba977a8e00602b4c542f2359b1d6fe35ccd9f3d5\
    fc7369e192077a8cd4d4349a41a80a6aacae093bff8fac16ea93664c5260d293c7adbb3f077f1ab21495574fb7e5dfc5\
    805d758ca7a20c952b7cc620bad63e062ff203a7c3370433bd4c808f1336fb7122f8fb9dcaabd251d225d41e877545f6\
    9c03dec9fbb0a67feb2b7e5b5ddb1a63df";

/// `openssl cms -sign -binary -md sha256` over the verdict fixture's signed range, by a signer
/// [`LISTED_ROOT`] issued, `C=AT`, 2026 to 2036, stating no QC statement.
const LISTED_SIGNATURE: &str = "\
    308205df06092a864886f70d010702a08205d0308205cc020101310d300b0609608648016503040201300b06092a8648\
    86f70d010701a08203503082034c30820234a003020102020161300d06092a864886f70d01010b05003040310b300906\
    0355040613024154310f300d060355040a0c0671756f7272613120301e06035504030c1771756f727261206c69737465\
    64207465737420726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a3031310b30\
    090603550406130241543122302006035504030c1971756f727261206c69737465642074657374207369676e65723082\
    0122300d06092a864886f70d01010105000382010f003082010a0282010100dde82ace51d8d3d18197fb42d7dd61ba8a\
    1148ddb628784bdbe73a16f165005595ff0cbecdfbae050ec5690717b2756d4c18b913274ea6ecf653ef50f6587e8f5b\
    386aa627f329df28929fc02a64c6966e9ebbefa4fec3475a4846d4b82df87511231bb9847afa23b3b9bc47a93921d71c\
    c28001ed151d7f920a33b921d33a872ae741945ac0132b0d0b372a4edee64e5d5463a74037c15dfc4c65ab9c8ca9019d\
    e1d874ae3f4c51e027d8ca778651a7a8ae9965f83e9a6702b66457dad6af4c63a11cd7d1bce249056820d28e157faa3d\
    74d8d4611a82d9e912d6bb902638a82b16697b0219f4e0726b5cf7f601a4ceb0057bb66cf23c8e6dae8bd0721980dd02\
    03010001a360305e300c0603551d130101ff04023000300e0603551d0f0101ff0404030206c0301d0603551d0e041604\
    1462018c4b5b7783450334b3bf5ae826e1229e95f8301f0603551d23041830168014c68d04232ec93ac5ecb061ed184a\
    eca5370f793e300d06092a864886f70d01010b050003820101001f77adb59c4af372859641fbff00ed80ef9ccbe583bd\
    e5338debeaf2729203a3c3ed7cc42a0599e5b69336ad58a8621f48a130ad060f515db7e0db68ed0cebfd5def7e2a8166\
    0e0cc85254e85e424f7e9d63488c906e191a03c96fb9d6c03c64a6510a180dff920913378065f5572246b76d2b011cdc\
    849f1fbe88c21022872f05ce240a6ab65deb6ab5c4644238e8dc3ea5a8ebdd725879c8b854abc6ce417b13bf5d89a060\
    35e266472f3c874f67ddaf726e0cbb42b04dee7b26a1765fa288d6bdadb6ee8bea39f9fe2abf2a84867c7240febcff08\
    283e3d4d256d8a2e2bb105b81676949a577882ded97bc457cbce78071fb15d40704cf5362f308baa50d8318202553082\
    025102010130453040310b3009060355040613024154310f300d060355040a0c0671756f7272613120301e0603550403\
    0c1771756f727261206c6973746564207465737420726f6f74020161300b0609608648016503040201a081e430180609\
    2a864886f70d010903310b06092a864886f70d010701301c06092a864886f70d010905310f170d323631313135323335\
    3332385a302f06092a864886f70d01090431220420a4a4c68c931b0e4f52b432969673d37c545bc784291231a7aff3f2\
    568fc45797307906092a864886f70d01090f316c306a300b060960864801650304012a300b0609608648016503040116\
    300b0609608648016503040102300a06082a864886f70d0307300e06082a864886f70d030202020080300d06082a8648\
    86f70d0302020140300706052b0e030207300d06082a864886f70d0302020128300d06092a864886f70d010101050004\
    8201006290fecca2ab428ad68fd53d1b34806381fea08cd9a9ccb5979267f2b636bc360e99d977da1dcf24cc40a8f90c\
    88aaaccaeb450050983db91ab603005bd8e7949c9aadd41ecb7dae8d1d6c9c4631f3df2c3ae1741942d78b563b2a2899\
    f0751419e1d998f84cb258a4558400b85b9244933493bc4d9854bd415d3bc9337d007927a3363a6eaa1628dc29295dd4\
    6b9b4b662b313b756654c79f454853bfa66f3ee1122e3fd846a71cb6dd3d0ef7ee6fb5a2aa8c4f926a536ab6f793a4fa\
    3eff86945ab6ade44c4e3e0f9da4709ae034c994fd366aa30f32299447dcb4425fd9803173447ccbf78d124426ef281e\
    71805c310675f82e6fd4fc53ff6310801698b0";

/// The root's CRL, `thisUpdate` 2026-12-02, `nextUpdate` 2036-12-02, listing nothing.
const CRL_AFTER: &str = "\
    30820199308182020101300d06092a864886f70d01010b05003040310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613120301e06035504030c1771756f727261206c6973746564207465737420726f6f74170d323631\
    3230323030303030305a170d3336313230323030303030305aa00e300c300a0603551d140403020101300d06092a8648\
    86f70d01010b050003820101008934d274c028f94163907cf01850b740b2cc59ec0e68e1a885bbad1395e3309c3d5afc\
    6c6456d443d4f32b15fd0275a206c56de80e02b3e4519eab7c7118674b82ad5d9c936e6c70f555caa727e1a1f2d5d63a\
    1ec5a39c1b899a153746fc467a2150fa9fa568a58f36d730a9a479d8e441aa18da2790b93c69f7c04e76c9dc45547adc\
    af95d7bda6625c16c660a0f083c43f08294061bf2c22274a0634b9a8599be691e8999c397cbd7cf2564a5a7892d94922\
    067a49e84b5b123d3a80aa3919d26bf8586adb210b4bdf7d6d15e27ca5a88b29130c4a502ffbed8ffe0d0209275235dd\
    02f13b2e27a16224da2e528c875e49cf4e32c33238baab6c6442bda2cf";

/// The same root's CRL, `thisUpdate` 2026-11-01, `nextUpdate` 2036-11-01, listing nothing.
const CRL_BEFORE: &str = "\
    30820199308182020101300d06092a864886f70d01010b05003040310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613120301e06035504030c1771756f727261206c6973746564207465737420726f6f74170d323631\
    3130313030303030305a170d3336313130313030303030305aa00e300c300a0603551d140403020102300d06092a8648\
    86f70d01010b05000382010100606ef00c1137d74a15d4611eb116bd17207a1eb9629f2c9c87039d74b1063a4aa07e91\
    499439155c9e3925a06d62ede64a8b54821aaf8671c1de37028abe165595f4cac21ec1f24fee84e2f73f716a6251b091\
    11f73fca3b05ff63de7ed60646f41e4b18460fc431ca63eef7a4e1ce0409c048b1e19d1bca44cd71a10e87fa237bf421\
    48118ce70e22b1bce3db4d7542f4642efa7834865e94c9c79a1e18eff91be4d87be50e23b7bd04da0a0689abbb5a4cae\
    9cf7fc86bb40409fc96fde884f654956d74761b4aae822dacd30a39430b3af71185e3a21e537421d514a89d5b4b32893\
    e9933da83fc1917bc91588632418473efdcd5cac51c8efb123f7ce0910";

/// 2026-12-01T00:00:00Z: inside the listed hierarchy's validity, after the signer was issued and
/// before [`CRL_AFTER`] was.
const LISTED_AT: crate::x509::Instant = crate::x509::Instant::from_unix_seconds(1_796_083_200);

/// The listed fixture's verdict and level with `crl` as the document's material, the best
/// signature time the reader's clock at [`LISTED_AT`], and the host accepting nothing short of a
/// computed status — the path `viewer_core::notes` takes.
fn listed_level(crl: &str) -> Option<Level> {
    level_of(LISTED_SIGNATURE, LISTED_ROOT, Some(crl), Rules::default())
}

/// The verdict and level of `signature` over the verdict fixture's range, with a list publishing
/// `identity` as a `CA/QC` service, `crl` as the document's material where there is one, the best
/// signature time the reader's clock at [`LISTED_AT`], and the host choosing `rules` — the path
/// `viewer_core::notes` takes. Its listed run accepts an end-entity anchor that is current
/// ([`EndEntityAnchors::Current`]), and the host here accepts an unknown status, which is the
/// one acceptance under which such a path of no certificates reaches the reader's word (ADR
/// 4059); every other path these tests take has the CRL's good status.
fn level_of(signature: &str, identity: &str, crl: Option<&str>, rules: Rules) -> Option<Level> {
    use crate::trusted_list::tests::{GRANTED_AT_LATER, Written, list_xml};
    let (document, signature) =
        crate::verdict::tests::opened(crate::verdict::tests::fixtures::document(signature));
    let identity = crate::x509_fixtures::hex(identity);
    let service = Written {
        identity: Some(&identity),
        ..GRANTED_AT_LATER
    };
    let lists = [
        TrustedList::read(list_xml("AT", &[("A provider", &[service])]).as_bytes())
            .expect("the written list reads"),
    ];
    let crl = crl.map(crate::x509_fixtures::hex);
    let crls: Vec<&[u8]> = crl.iter().map(Vec::as_slice).collect();
    let material = Material::read(&crls, &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let found = crate::trusted_list::listed_anchors(
        &lists,
        &signature,
        &crate::signature::StoredCertificates::none(),
        LISTED_AT,
    );
    let [(listing, identities)] = found.as_slice() else {
        panic!("one service issued the signer: {found:?}");
    };
    let parsed: Vec<_> = identities
        .iter()
        .map(|der| crate::x509::parse(der).expect("the identity parses"))
        .collect();
    let trust = signature.trust_under(
        &TrustAnchors::of(&parsed),
        &material,
        LISTED_AT,
        KeyUse::Unstated,
        &PathInputs {
            end_entity_anchors: EndEntityAnchors::Current,
            ..PathInputs::default()
        },
    );
    let anchored = Anchored::listed(&trust, listing.clone()).expect("the path reaches the anchor");
    let integrity = signature.integrity(document.bytes());
    let authenticity = signature.authenticity(document.bytes());
    let verdict = Verdict::reached(
        &integrity,
        &crate::verdict::Binding::whole(),
        &authenticity,
        &anchored,
        Acceptance::UnknownRevocationAccepted,
        Timestamps::None,
        crate::verdict::BestSignatureTime::now(LISTED_AT),
    );
    let valid = verdict
        .valid()
        .expect("valid: the CRL lists nothing, or the path holds no certificate");
    determine(
        valid,
        &Asked {
            signature: &signature,
            integrity: &integrity,
            binding: &crate::verdict::Binding::whole(),
            authenticity: &authenticity,
            lists: &lists,
            material: &material,
            timestamps: Timestamps::None,
            rules,
            stored: &crate::signature::StoredCertificates::none(),
        },
    )
}

/// REQ-4.2-03 h): the listed fixture's signer passes every other constraint — its issuer's CRL
/// was issued after the best signature time — but its signed attributes carry neither RFC 5035
/// attribute (`openssl cms -sign` without `-cades`), so nothing the signer signed references its
/// certificate, and clause 4.2's validation is not `TOTAL-PASSED`. [`CADES_SIGNATURE`] is the
/// control that carries one.
#[test]
fn a_signature_without_a_signed_reference_to_its_certificate_is_not_total_passed() {
    let level = listed_level(CRL_AFTER).expect("a listed path has a level");
    assert_eq!(
        level,
        Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Certificate,
            certificate: None,
            validation: Validation {
                references_its_certificate: false,
                status_checked_and_fresh: true,
            },
        }
    );
    assert_eq!(level.annex_a(), None);
}

/// The listed fixture with its issuer's CRL issued a month before the best signature time: not
/// fresh under REQ-4.2-03 c) ii) 2)'s zero either, so clause 4.2's validation does not pass and no
/// Annex A type is said.
#[test]
fn the_same_signer_with_revocation_issued_before_the_best_signature_time_is_not_total_passed() {
    let level = listed_level(CRL_BEFORE).expect("a listed path has a level");
    // The two are said apart: the CRL is not fresh, and nothing signed references the
    // certificate, so the notes can name each (review 2388 Y12, ADR 9283).
    assert_eq!(
        level.validation,
        Validation {
            references_its_certificate: false,
            status_checked_and_fresh: false,
        },
        "{level:?}"
    );
    assert_eq!(level.annex_a(), None);
}

/// REQ-4.2-03 h) and REQ-4.4.2-06, the control to the test above: a signer whose signed
/// attributes reference its certificate (`signing-certificate-v2`), its issuer's CRL issued after
/// the best signature time, passes clause 4.2's validation under the default rules. Its
/// certificate states no `QcCompliance`, so the process stops at REQ-4.4.2-02 b), and with the
/// validation passed Annex A's type is the advanced one.
#[test]
fn a_listed_signer_with_revocation_issued_after_the_best_signature_time_is_total_passed() {
    let level = level_of(
        CADES_SIGNATURE,
        CADES_ROOT,
        Some(CADES_CRL_AFTER),
        Rules::default(),
    )
    .expect("a listed path has a level");
    assert_eq!(
        level,
        Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Certificate,
            certificate: None,
            validation: Validation::PASSED,
        }
    );
    assert_eq!(level.annex_a(), Some(Type::Advanced));
}

/// REQ-4.2-03 c) ii): a CRL issued twelve hours before the best signature time is fresh under
/// `id-etsi-sarc-realTimeReq`'s 24 hours and not under `id-etsi-sarc-realTimeNotReq`'s zero, which
/// is the default (`doc/questions/A1171`): the rule set a host chose is the whole difference.
#[test]
fn revocation_issued_within_a_day_before_passes_only_under_the_real_time_rules() {
    let under = |rules| {
        level_of(CADES_SIGNATURE, CADES_ROOT, Some(CADES_CRL_DAY), rules)
            .expect("a listed path has a level")
            .validation
            .total_passed()
    };
    assert!(under(Rules::RealTimeRequired));
    assert!(!under(Rules::RealTimeNotRequired));
    assert_eq!(Rules::default(), Rules::RealTimeNotRequired);
}

/// REQ-4.2-03 c) ii) 1)'s bound is 24 hours and not more: a CRL issued a month before the best
/// signature time is not fresh under either set.
#[test]
fn revocation_issued_a_month_before_passes_under_neither_set() {
    for rules in [Rules::RealTimeRequired, Rules::RealTimeNotRequired] {
        let level = level_of(CADES_SIGNATURE, CADES_ROOT, Some(CADES_CRL_BEFORE), rules)
            .expect("a listed path has a level");
        assert!(
            !level.validation.status_checked_and_fresh,
            "{rules:?}: {level:?}"
        );
    }
}

/// Annex A item 1) b)'s two identifiers, read under `id-etsi-sars-SpCompliance` (0.4.0.191724.1.1)
/// and numbered 1 and 2 as the annex numbers them, and REQ-4.2-03 c) ii)'s two freshness values.
#[test]
fn the_two_rule_sets_are_named_numbered_and_bounded_as_annex_a_and_req_4_2_03_state() {
    assert_eq!(Rules::RealTimeRequired.name(), "id-etsi-sarc-realTimeReq");
    assert_eq!(Rules::RealTimeRequired.identifier(), "0.4.0.191724.1.1.1");
    assert_eq!(Rules::RealTimeRequired.freshness_seconds(), 86_400);
    assert_eq!(
        Rules::RealTimeNotRequired.name(),
        "id-etsi-sarc-realTimeNotReq"
    );
    assert_eq!(
        Rules::RealTimeNotRequired.identifier(),
        "0.4.0.191724.1.1.2"
    );
    assert_eq!(Rules::RealTimeNotRequired.freshness_seconds(), 0);
}

/// REQ-4.2-03 d): the list publishes the signing certificate itself, an end-entity certificate, as
/// the service's identity. It represents a trust anchor, so no constraint applies to it — no
/// revocation material is in the document at all and clause 4.2's validation still passes.
#[test]
fn an_end_entity_certificate_representing_a_trust_anchor_is_held_to_no_constraint() {
    let level = level_of(
        DIRECTLY_LISTED_SIGNATURE,
        DIRECTLY_LISTED,
        None,
        Rules::default(),
    )
    .expect("a listed path has a level");
    assert!(level.validation.total_passed(), "{level:?}");
}

/// EN 319 102-1 clause 5.2.6.4 step 1) b) as [`EndEntityAnchors`] puts it: a target that is
/// itself one of the anchors is accepted as a path of no certificates only where the caller asks,
/// and only where it is an end entity. RFC 5280 section 6.1's search alone finds no path for it —
/// its issuer is no anchor — and a self-signed authority is still validated as its own issuer.
#[test]
fn only_an_unconstrained_search_accepts_an_end_entity_target_that_is_an_anchor() {
    use crate::trust::{Trust, validate_constrained};
    let listed = crate::x509_fixtures::hex(DIRECTLY_LISTED);
    let listed = crate::x509::parse(&listed).expect("the certificate parses");
    let root = crate::x509_fixtures::hex(CADES_ROOT);
    let root = crate::x509::parse(&root).expect("the root parses");
    let run = |target, end_entity_anchors| {
        let anchors = TrustAnchors::of(std::slice::from_ref(target));
        validate_constrained(
            target,
            &[],
            &anchors,
            &Material::none(),
            LISTED_AT,
            KeyUse::Unstated,
            &PathInputs {
                end_entity_anchors,
                ..PathInputs::default()
            },
        )
        .trust
    };
    assert!(
        matches!(
            run(&listed, EndEntityAnchors::IssuersOnly),
            Trust::NoPathToAnyAnchor { .. }
        ),
        "{:?}",
        run(&listed, EndEntityAnchors::IssuersOnly)
    );
    assert!(matches!(
        run(&listed, EndEntityAnchors::Unconstrained),
        Trust::Anchored { length: 0, .. }
    ));
    assert!(matches!(
        run(&root, EndEntityAnchors::Unconstrained),
        Trust::Anchored { length: 1, .. }
    ));
}

/// **The reader's own verdict still asks the signer's validity** (review 2388 Y11, ADR 4059):
/// [`EndEntityAnchors::Current`] accepts an end-entity anchor current at the instant asked about,
/// as [`EndEntityAnchors::Unconstrained`] does, and refuses one past its `notAfter` with RFC 5280
/// section 6.1.3 (a)(2)'s refusal, which `Unconstrained` — REQ-4.2-03 d)'s EU validation — does
/// not ask.
#[test]
fn a_current_search_refuses_an_end_entity_anchor_past_its_validity() {
    use crate::trust::{PathRefusal, Trust, validate_constrained};
    let listed = crate::x509_fixtures::hex(DIRECTLY_LISTED);
    let listed = crate::x509::parse(&listed).expect("the certificate parses");
    let after = listed
        .validity
        .expect("the fixture's validity reads")
        .not_after
        .unix_seconds()
        .saturating_add(1);
    let run = |at, end_entity_anchors| {
        let anchors = TrustAnchors::of(std::slice::from_ref(&listed));
        validate_constrained(
            &listed,
            &[],
            &anchors,
            &Material::none(),
            at,
            KeyUse::Unstated,
            &PathInputs {
                end_entity_anchors,
                ..PathInputs::default()
            },
        )
        .trust
    };
    let expired = crate::x509::Instant::from_unix_seconds(after);
    assert!(matches!(
        run(LISTED_AT, EndEntityAnchors::Current),
        Trust::Anchored { length: 0, .. }
    ));
    assert!(
        matches!(
            run(expired, EndEntityAnchors::Current),
            Trust::Refused {
                refusal: PathRefusal::NotCurrent,
                ..
            }
        ),
        "{:?}",
        run(expired, EndEntityAnchors::Current)
    );
    assert!(matches!(
        run(expired, EndEntityAnchors::Unconstrained),
        Trust::Anchored { length: 0, .. }
    ));
}

/// **A path of no certificates does not waive a host's required status** (ADR 4059): its target's
/// revocation was never asked, so `RevocationMustBeGood` is not met, and the reader's verdict says
/// so; [`determine`] keeps REQ-4.2-03 d)'s waiver for its own run, which
/// [`an_end_entity_certificate_representing_a_trust_anchor_is_held_to_no_constraint`] holds.
#[test]
fn a_path_of_no_certificates_is_not_valid_where_good_revocation_is_required() {
    use crate::verdict::Reservation;
    let (document, signature) = crate::verdict::tests::opened(
        crate::verdict::tests::fixtures::document(DIRECTLY_LISTED_SIGNATURE),
    );
    let identity = crate::x509_fixtures::hex(DIRECTLY_LISTED);
    let identity = crate::x509::parse(&identity).expect("the identity parses");
    let trust = signature.trust_under(
        &TrustAnchors::of(std::slice::from_ref(&identity)),
        &Material::none(),
        LISTED_AT,
        KeyUse::Unstated,
        &PathInputs {
            end_entity_anchors: EndEntityAnchors::Current,
            ..PathInputs::default()
        },
    );
    let anchored = Anchored::of(&trust).expect("the path reaches the anchor");
    let verdict = Verdict::reached(
        &signature.integrity(document.bytes()),
        &crate::verdict::Binding::whole(),
        &signature.authenticity(document.bytes()),
        &anchored,
        Acceptance::RevocationMustBeGood,
        Timestamps::None,
        crate::verdict::BestSignatureTime::now(LISTED_AT),
    );
    assert!(
        matches!(
            verdict,
            Verdict::Reserved(Reservation::RevocationNotChecked)
        ),
        "{verdict:?}"
    );
}

/// A second root generated for these tests, `C=AT, O=quorra`, 2026 to 2036, whose key signs
/// [`CADES_CRL_AFTER`], [`CADES_CRL_DAY`] and [`CADES_CRL_BEFORE`] and issued both signers below.
const CADES_ROOT: &str = "\
    3082034930820231a003020102020101300d06092a864886f70d01010b05003046310b3009060355040613024154310f\
    300d060355040a0c0671756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465\
    737420726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a3046310b3009060355\
    040613024154310f300d060355040a0c0671756f7272613126302406035504030c1d71756f727261206c697374656420\
    6361646573207465737420726f6f7430820122300d06092a864886f70d01010105000382010f003082010a0282010100\
    8f0df90268d30e988e867203e7ab50e0d055d669ea4ebb0bd0d0ec60383b6828c741e43425414b637095dec8af8bfac9\
    0a8177ce42a3e73fc19d79935191cc9b160a399b7e39f165a3a4ed4c313a0f41c3db0ed397656c6401ea816870767534\
    c03c7b5d711418948ef85f3f6edca57315f95a4b1c362e09e076e0b324d8d359118c657342c2b09e41885adb6182e4dc\
    06b8047422c13313c2cc3d556dd9a5c7b63b1c64a907af4eb11e5c7c22f394b34cc4146524fa3114ff884b0ac3ed7974\
    ff57275e92b0694930238a73335fc5d71674b2ffee5354c41a4e08a94eeec3accefc10c39d14aabf54061746cd00c4ec\
    9e0a4f582f270782a760187bb018727b0203010001a3423040300f0603551d130101ff040530030101ff300e0603551d\
    0f0101ff040403020106301d0603551d0e041604149492dbcfc996a50a52f811f4f25782353ef657c6300d06092a8648\
    86f70d01010b050003820101002f34d70f884280460187a280ca7747a76f9de2b34573a0f847c5c607c75ff3978c6401\
    b20c04432d511b30b8ad5b2f96081a09486f16831e159cf405110c488058954e728ec08b1a2176c05d5987ba5d9c585b\
    32fd7022dcf529208597d586914943b606bd87ac5a02bffbddb4f260b4d2978280d1689318c00f3ff62a426c4139f594\
    1b70390c357d1e7665653af002773cd29cd29a30c5bb1b3efc2fc26e155fa358fc8be8b27a6cac2ea530ace64249f0cb\
    8c24581c33de7c3c10086ff4c38a109bdbe9af0a6b0ca19cf87c2aa1382aa70195ee0010667e088799439b1cb35a0fc8\
    37bde46dbff333af110c1718bf48c5d692d7e542ff0b639d004e51290b";

/// `openssl cms -sign -binary -md sha256 -cades` over the verdict fixture's signed range, by a
/// signer [`CADES_ROOT`] issued, `C=AT`, 2026 to 2036, stating no QC statement: `-cades` adds RFC
/// 5035's `signing-certificate-v2` among the signed attributes.
const CADES_SIGNATURE: &str = "\
    3082067d06092a864886f70d010702a082066e3082066a020101310d300b0609608648016503040201300b06092a8648\
    86f70d010701a082035c3082035830820240a003020102020102300d06092a864886f70d01010b05003046310b300906\
    0355040613024154310f300d060355040a0c0671756f7272613126302406035504030c1d71756f727261206c69737465\
    64206361646573207465737420726f6f74301e170d3236303130313030303030305a170d333630313031303030303030\
    5a3037310b30090603550406130241543128302606035504030c1f71756f727261206c69737465642063616465732074\
    657374207369676e657230820122300d06092a864886f70d01010105000382010f003082010a0282010100cdea03e0d0\
    5212566f5dd89d2b5d5dac5518276a6ed576c4db1c060097376f9a0f5a8551107b8e91b88f3010ecf73fbd9fa914dfa0\
    1da1f76aae916c23a172f3804cd9897164e804f864f877e32f919fd3693131f577d1da34e03e8fcdb679ed177141329b\
    d3a3e794340be3774cec0747100154701ebbcb4c2c41ae9840ab946a1c11d35cc15c2c94feb5c7752f5cbb3db1c43316\
    dc798e655e1299299763eed1110c7e8e192a1bbbeda38a3c3301b0e0c97aaa47fa529c9fdd0db0ae255f5b626e96b1bd\
    2cd0ad35c1ee17fb83ffdf87d93875055f308d930407b46396be69614df2e8e460573adde003e3c91149993ca1dbcd15\
    a313c563347279ffe461c50203010001a360305e300c0603551d130101ff04023000300e0603551d0f0101ff04040302\
    06c0301d0603551d0e04160414e19bd39316d9a1f2f6bec0b432f0d05db42ff824301f0603551d230418301680149492\
    dbcfc996a50a52f811f4f25782353ef657c6300d06092a864886f70d01010b050003820101007c5be4597bb209f6b9f2\
    ecf4da1be2c22e86f63f9c5088357eb5436eed119619df26708c51baa2dc84ce87acf637216680d962c7112bd9682166\
    277db66d2e7e403e0bb44371e5e4ec8b31783a6694e85e8e079d915cd56b1f02d231aecfb19ae2b683bb81cb1b87318f\
    8164ecb65bc7af77fa7457aa2871262bf2cd45551e7b8f9a3eba91062b10bcc9885c77bb24a3c99d0e667a1b3c7c28da\
    ac9f80d328f62b23fd8794a8190f3d9575175fc4b5076865511dc543597100162a51f406cd884a8802b3dda9198894b6\
    7b86e31259d85b93859426b3036d1817454d9d51f016bb0ce70f62286be333a6bff7c01b6ec531f7cb1d028a0fecd8bb\
    9e372634d41f318202e7308202e3020101304b3046310b3009060355040613024154310f300d060355040a0c0671756f\
    7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f74020102300b\
    0609608648016503040201a082016f301806092a864886f70d010903310b06092a864886f70d010701301c06092a8648\
    86f70d010905310f170d3236313132393130323531375a302f06092a864886f70d01090431220420a4a4c68c931b0e4f\
    52b432969673d37c545bc784291231a7aff3f2568fc45797307906092a864886f70d01090f316c306a300b0609608648\
    01650304012a300b0609608648016503040116300b0609608648016503040102300a06082a864886f70d0307300e0608\
    2a864886f70d030202020080300d06082a864886f70d0302020140300706052b0e030207300d06082a864886f70d0302\
    020128308188060b2a864886f70d010910022f3179307730753073042024d995c88a0cf0ee9d3a14b7bb516a3461f9a5\
    44d73cee81c182a487254c3026304f304aa4483046310b3009060355040613024154310f300d060355040a0c0671756f\
    7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f74020102300d\
    06092a864886f70d01010105000482010042063fceeef5fb0ec8f86e9ee8f3dedc2ca964cc2881513e2684f7c9755634\
    a7bd357e573baf19c60e21b50132136710d067da4a2972af5fa226c85d828dfd806ec1d9c71406ba2b74b5647cbf397e\
    3fb113d4680a6f67ac1a255f7c106d298f16e2cb2b447452a1dda3c57a8e51d77fdd617ed8efc193bd76c4a26b5884fc\
    45747ddc1028a9a2c0bd77aeaf48d833c07da565d8b849058dfb2d2c9ac113b45d530abd3e9090873f00709ebba67fc8\
    ac9aabe92c971c0ea2c0652df0f2c560ada89102a5b3ac65b1bfbef12c773b5af3a090ef144392630193d9bf5e8dee09\
    3cbeee41782f0aa0f15892cec61c16fd6cb8a1280d73e6f8f588c00d1c23b31811";

/// [`CADES_ROOT`]'s CRL, `thisUpdate` 2026-12-02, `nextUpdate` 2036-12-02, listing nothing.
const CADES_CRL_AFTER: &str = "\
    308201b430819d020101300d06092a864886f70d01010b05003046310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f\
    74170d3236313230323030303030305a170d3336313230323030303030305aa0233021301f0603551d23041830168014\
    9492dbcfc996a50a52f811f4f25782353ef657c6300d06092a864886f70d01010b050003820101000448463f6a5d71e6\
    1b8ede309948eceb495eaaf5bb411a6e3f782f3f237ccf5284896bba7a68a0a1d60b166df0de3f46535e71aa31858e8b\
    7312fd9b703aae87c25f397ecab0bfffe65e4d5e53b61987d204a2bf735a4725573f633ef4ffc5c3800e0fd937439a2b\
    d35b113e7873d4f756911217abff906e24e21979f806657b8a0cfafd7d29317899700de1739013f612564a8d87e18103\
    51c25df82de0929f20b5de8b0d18add9378d9562223361ee5af7c9e366ea40f87ca2bea5b254d83de0f1a6c242fa85ea\
    e20857bfb020420429bf38ff762a372171bfad6fc1f2929cf05062fdc3dd3c38db48836821ece708e63fab4a6bd695ba\
    636bba9b70b3ca46";

/// [`CADES_ROOT`]'s CRL, `thisUpdate` 2026-11-30T12:00:00Z — twelve hours before [`LISTED_AT`] —
/// `nextUpdate` 2036-11-30T12:00:00Z, listing nothing.
const CADES_CRL_DAY: &str = "\
    308201b430819d020101300d06092a864886f70d01010b05003046310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f\
    74170d3236313133303132303030305a170d3336313133303132303030305aa0233021301f0603551d23041830168014\
    9492dbcfc996a50a52f811f4f25782353ef657c6300d06092a864886f70d01010b050003820101000f9eea12f8536277\
    c8fab4b386dd9bbb63b3ff30cb3395102a66980a07c44e84925d0201ad542e1b418e67f055ffc90bcc214cdfcf1c0929\
    1c230fb652d18d0fd0f7dbbba99bcaa9307ec5107c9a4b368c4080516f221681c795f9b7d46695368fe714faf8f3ca68\
    14ed5ada0d717c5ade089eb50a209e81886760c76e853a5507edc40d2e8939245cba322ca5733bdc5e099ba155511e63\
    9348f35ef4e7895d04fa91898ad284347d227f0be59ffce7992c69a8de02358cd335fd778044b94048344cee1add1f22\
    a4e4d33efdc486d41335f5cd8bbfe3316218b587176b5e52ea631c1c19b8abbe110247914001bb6d070c42705113d517\
    7e05059232273acf";

/// [`CADES_ROOT`]'s CRL, `thisUpdate` 2026-11-01, `nextUpdate` 2036-11-01, listing nothing.
const CADES_CRL_BEFORE: &str = "\
    308201b430819d020101300d06092a864886f70d01010b05003046310b3009060355040613024154310f300d06035504\
    0a0c0671756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f\
    74170d3236313130313030303030305a170d3336313130313030303030305aa0233021301f0603551d23041830168014\
    9492dbcfc996a50a52f811f4f25782353ef657c6300d06092a864886f70d01010b0500038201010079bbb1c6e53e2387\
    969a52985caf9f305de2c8b334413756c911addd0513cd48b08d136d9ea729887891eb9129b44d9f3d47f547d2e02f7c\
    97bd9108cb249f71a4f574c12bf4acce7be00a36f6151edafee2841aca7275937dbc52b33270011b23108b4167185989\
    1a4bb05ee2361fc237e6e01ef141d09b0e1c579c144dafe647cd3638fb1754c0f7a221d6a0eccbfeef318e888c7fb106\
    35fa0bb3b1cb12c1d294a48f73ec230b502caf00d9f017b6c5b7742d88c1385081885987cf0f486bd79487d2ef1bc102\
    1f27af5fc7ad962aca50aae4c521ce389eb27d5196b8b9d9129ef8336f53d86e27c8b7c166b61e678d11ea042f0a736b\
    6c569709b3ea5c31";

/// An end-entity certificate [`CADES_ROOT`] issued, `C=AT, CN=quorra directly listed test signer`,
/// `cA` `FALSE`, 2026 to 2036, which the written list publishes as the `CA/QC` service's digital
/// identity itself.
const DIRECTLY_LISTED: &str = "\
    3082035b30820243a003020102020103300d06092a864886f70d01010b05003046310b3009060355040613024154310f\
    300d060355040a0c0671756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465\
    737420726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a303a310b3009060355\
    040613024154312b302906035504030c2271756f727261206469726563746c79206c6973746564207465737420736967\
    6e657230820122300d06092a864886f70d01010105000382010f003082010a02820101009d7c19fb9c1530c72d33ffc9\
    19754ea6ffb84bad916eb844f9206a2bd95e41c869bdba898666da7a3241e515340b27a9125118e97de1d62a44c89f6b\
    33d9e5365bee70f402b10643bcd9aa14a36212ca897c6a475afb3fda0628d167bb07906ad051eafc940c683b88a144c1\
    22c0198cf84ce55338f4bca6fea869d1959a9ee61722fdf4642cd34854c929fc86a766c33abe3aa81ac5213d1a480b7e\
    f21621f9572e57f02a34925f07446ff7b2d98bcccc3a575822158538c5dced34d8c58851e4b5b93f02c1a7a40819e6d3\
    b478961cb7ab0786cf45926a57afc96f81ad9a99bf87b93b9fc0a6a3f0f7b428e0cc604ad563f96316c2d337e2730d1e\
    d163ac410203010001a360305e300c0603551d130101ff04023000300e0603551d0f0101ff0404030206c0301d060355\
    1d0e04160414bb58db49cc776fd7b5db75ce23bf42d20173a9cb301f0603551d230418301680149492dbcfc996a50a52\
    f811f4f25782353ef657c6300d06092a864886f70d01010b050003820101002db29cd3aa15d09e977104ec4b2171ed71\
    18556cc10c96d648f1d461e82306b90c78ddf3de74312908c21b0e003e00d2addb6842989e64afcdecac21145b04d736\
    c006b0f983b22e52f4b9d819e0d76c06679d2c046fa923c4d17a82b7d005a0d1d91b0cad115a7babda7de67e387a4790\
    99569ff77837f771adb330df466d152a0cb06fd5387c891370cdf2dd82f2b9f07fd5a164c40edf9c0654deb44c890cbc\
    7c209a3ba3a1682bbe60540decd4a28161b0a682dbbd71c3a93763ad007c5df7d45d1658caa37568719433851555e8d6\
    3e668d4eab23b20e70bc80b66c4444ad93a42d9e14b26143f545c6d8e30acfabcbda5e673fa93974e8dda6cb278413";

/// `openssl cms -sign -binary -md sha256 -cades` over the verdict fixture's signed range, by
/// [`DIRECTLY_LISTED`]'s key.
const DIRECTLY_LISTED_SIGNATURE: &str = "\
    3082068006092a864886f70d010702a08206713082066d020101310d300b0609608648016503040201300b06092a8648\
    86f70d010701a082035f3082035b30820243a003020102020103300d06092a864886f70d01010b05003046310b300906\
    0355040613024154310f300d060355040a0c0671756f7272613126302406035504030c1d71756f727261206c69737465\
    64206361646573207465737420726f6f74301e170d3236303130313030303030305a170d333630313031303030303030\
    5a303a310b3009060355040613024154312b302906035504030c2271756f727261206469726563746c79206c69737465\
    642074657374207369676e657230820122300d06092a864886f70d01010105000382010f003082010a02820101009d7c\
    19fb9c1530c72d33ffc919754ea6ffb84bad916eb844f9206a2bd95e41c869bdba898666da7a3241e515340b27a91251\
    18e97de1d62a44c89f6b33d9e5365bee70f402b10643bcd9aa14a36212ca897c6a475afb3fda0628d167bb07906ad051\
    eafc940c683b88a144c122c0198cf84ce55338f4bca6fea869d1959a9ee61722fdf4642cd34854c929fc86a766c33abe\
    3aa81ac5213d1a480b7ef21621f9572e57f02a34925f07446ff7b2d98bcccc3a575822158538c5dced34d8c58851e4b5\
    b93f02c1a7a40819e6d3b478961cb7ab0786cf45926a57afc96f81ad9a99bf87b93b9fc0a6a3f0f7b428e0cc604ad563\
    f96316c2d337e2730d1ed163ac410203010001a360305e300c0603551d130101ff04023000300e0603551d0f0101ff04\
    04030206c0301d0603551d0e04160414bb58db49cc776fd7b5db75ce23bf42d20173a9cb301f0603551d230418301680\
    149492dbcfc996a50a52f811f4f25782353ef657c6300d06092a864886f70d01010b050003820101002db29cd3aa15d0\
    9e977104ec4b2171ed7118556cc10c96d648f1d461e82306b90c78ddf3de74312908c21b0e003e00d2addb6842989e64\
    afcdecac21145b04d736c006b0f983b22e52f4b9d819e0d76c06679d2c046fa923c4d17a82b7d005a0d1d91b0cad115a\
    7babda7de67e387a479099569ff77837f771adb330df466d152a0cb06fd5387c891370cdf2dd82f2b9f07fd5a164c40e\
    df9c0654deb44c890cbc7c209a3ba3a1682bbe60540decd4a28161b0a682dbbd71c3a93763ad007c5df7d45d1658caa3\
    7568719433851555e8d63e668d4eab23b20e70bc80b66c4444ad93a42d9e14b26143f545c6d8e30acfabcbda5e673fa9\
    3974e8dda6cb278413318202e7308202e3020101304b3046310b3009060355040613024154310f300d060355040a0c06\
    71756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f740201\
    03300b0609608648016503040201a082016f301806092a864886f70d010903310b06092a864886f70d010701301c0609\
    2a864886f70d010905310f170d3236313132393130323531375a302f06092a864886f70d01090431220420a4a4c68c93\
    1b0e4f52b432969673d37c545bc784291231a7aff3f2568fc45797307906092a864886f70d01090f316c306a300b0609\
    60864801650304012a300b0609608648016503040116300b0609608648016503040102300a06082a864886f70d030730\
    0e06082a864886f70d030202020080300d06082a864886f70d0302020140300706052b0e030207300d06082a864886f7\
    0d0302020128308188060b2a864886f70d010910022f3179307730753073042026b0b4e2671ce589a050e1f59a099d26\
    f611034061ab706bd4b81ebdbea69d70304f304aa4483046310b3009060355040613024154310f300d060355040a0c06\
    71756f7272613126302406035504030c1d71756f727261206c6973746564206361646573207465737420726f6f740201\
    03300d06092a864886f70d0101010500048201003e811cecdca3998e4c36f9857f4cd3dfae81339e6a6ed8befcfb7684\
    e0a7dffa06690ad3095fb72a7bed2a71d2337cb00e69b3f111c352641fa7e69a1062ee650df990c6634f60995c668652\
    6f2555219aa65bd096e5b42abb9561669f07b64bff55a3528acf46a69c36ef68f4a4da42d0fa9ad900c36cdc3d3f47cd\
    0cff12005c1baf96e8b3792920abbc8f6db598715535ee4651e3351c2c308e08cdb2f38ba6e94ecaa36e255dac0a9bd0\
    c35d7654daaacadd2175e2aca4a844fae54999b5f70fb786720c492cc60142c294eac4b032cb804e44f951a7b40ae0a7\
    7cf7b36efa07e0c142740525ffea9d35507fdbb74ca2e71c85b0ee2eae52da377f065433";

/// ETSI TS 119 172-4 V1.2.1 REQ-4.5-01 i) (ADR 4013): the revocation information that decided the
/// signing certificate's status is [`CADES_CRL_DAY`], issued at 2026-11-30T12:00:00Z, so its
/// freshness against a best signature time of [`LISTED_AT`] is twelve hours before it. With no
/// material, nothing decided and there is no freshness.
#[test]
fn the_freshness_of_the_revocation_information_used_is_measured_from_the_best_signature_time() {
    use crate::verdict::applicability::Freshness;
    let valid_under = |crl: Option<&str>| {
        let (document, signature) = crate::verdict::tests::opened(
            crate::verdict::tests::fixtures::document(CADES_SIGNATURE),
        );
        let root = crate::x509_fixtures::hex(CADES_ROOT);
        let parsed = [crate::x509::parse(&root).expect("the root parses")];
        let crl = crl.map(crate::x509_fixtures::hex);
        let crls: Vec<&[u8]> = crl.iter().map(Vec::as_slice).collect();
        let material = Material::read(&crls, &[]);
        let trust = signature.trust_under(
            &TrustAnchors::of(&parsed),
            &material,
            LISTED_AT,
            KeyUse::Unstated,
            &PathInputs::default(),
        );
        let anchored = Anchored::of(&trust).expect("the path reaches the root");
        Verdict::reached(
            &signature.integrity(document.bytes()),
            &crate::verdict::Binding::whole(),
            &signature.authenticity(document.bytes()),
            &anchored,
            Acceptance::UnknownRevocationAccepted,
            Timestamps::None,
            crate::verdict::BestSignatureTime::now(LISTED_AT),
        )
        .valid()
        .expect("valid: the CRL lists nothing")
        .clone()
    };
    let issued = valid_under(Some(CADES_CRL_DAY)).revocation_issued();
    // 2026-11-30T12:00:00Z.
    assert_eq!(
        issued,
        Some(crate::x509::Instant::from_unix_seconds(1_796_040_000))
    );
    let freshness = Freshness {
        issued: issued.expect("a CRL decided"),
        best_signature_time: LISTED_AT,
    };
    assert_eq!(freshness.seconds_after_best_signature_time(), -43_200);
    assert_eq!(valid_under(None).revocation_issued(), None);
}

/// §12.8.4.2 puts a certificate "not already present in the signature" in the document security
/// store, so clause 4.2's validation builds its path over the store's `/Certs` as the reader's own
/// run does (ADR 4196). [`STORED_SIGNATURE`] carries its signer alone, and the authority between it
/// and the listed root is in the store: with the store, clause 4.3 finds the service and the path
/// of two certificates has a good status from each issuer's CRL, so the validation passes and
/// Annex A's type is the advanced one. The control determines the same valid signature without the
/// store, and finds no path to the listed identity.
///
/// The answer is indeterminate, decided by REQ-4.4.2-02, because the signer states no
/// `QcCompliance` statement: ETSI TS 119 615 clause 4.4's tables then read rows 8 to 15, and the
/// listed service's qualifiers add no `QCStatement`, so clause 4.4's `QC-Results` hold neither
/// `QC_For_eSig` nor `QC_For_eSeal` and REQ-4.4.2-02 stops the process. That cause is asserted, and
/// a second control gives the same run's outputs `QC_For_eSig`, passed, which moves the answer past
/// REQ-4.4.2-02, so the requirement field is judged rather than frozen (review 2488's X08).
#[test]
fn the_stores_certificates_build_the_path_clause_4_2_validates() {
    let (level, qualification) = stored_level(true);
    let level = level.expect("a listed path has a level");
    let Qualification::Determined { determination, .. } = &qualification else {
        panic!("clause 4.4 ran on the written list: {qualification:?}");
    };
    assert!(
        !determination.results.contains(&Indication::QcForESig)
            && !determination.results.contains(&Indication::QcForESeal),
        "a signer stating no QcCompliance is determined no EU qualified certificate: \
         {determination:?}"
    );
    let qualified = Qualification::Determined {
        territory: "AT".to_owned(),
        sequence_number: 1,
        determination: Determination {
            status: QcStatus::Passed,
            results: vec![Indication::QcForESig],
            ..determination.clone()
        },
        qscd: Qscd {
            status: QcStatus::Passed,
            sub_status: Vec::new(),
            result: None,
        },
    };
    assert_eq!(
        join(&qualified, level.validation).decided_by,
        Requirement::Device,
        "with QC_For_eSig the process passes REQ-4.4.2-02 and stops at the device"
    );
    assert_eq!(
        level,
        Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Certificate,
            certificate: None,
            validation: Validation::PASSED,
        }
    );
    assert_eq!(level.annex_a(), Some(Type::Advanced));
    let without = stored_level(false).0.expect("a listed path has a level");
    assert!(!without.validation.total_passed(), "{without:?}");
}

/// [`STORED_SIGNATURE`]'s verdict as the reader reaches it — the list publishing [`STORED_ROOT`],
/// the store holding [`STORED_INTERMEDIATE`], both CRLs as the material, nothing short of a good
/// status accepted — and its level, determined with the store where `with_store` and with none
/// otherwise.
fn stored_level(with_store: bool) -> (Option<Level>, Qualification) {
    use crate::trusted_list::tests::{GRANTED_AT_LATER, Written, list_xml};
    let (document, signature) =
        crate::verdict::tests::opened(crate::verdict::tests::fixtures::document(STORED_SIGNATURE));
    let root = crate::x509_fixtures::hex(STORED_ROOT);
    let intermediate = crate::x509_fixtures::hex(STORED_INTERMEDIATE);
    let stored = crate::signature::StoredCertificates::read(&[&intermediate]);
    let service = Written {
        identity: Some(&root),
        ..GRANTED_AT_LATER
    };
    let lists = [
        TrustedList::read(list_xml("AT", &[("A provider", &[service])]).as_bytes())
            .expect("the written list reads"),
    ];
    let crls = [
        crate::x509_fixtures::hex(STORED_ROOT_CRL),
        crate::x509_fixtures::hex(STORED_INTERMEDIATE_CRL),
    ];
    let crls: Vec<&[u8]> = crls.iter().map(Vec::as_slice).collect();
    let material = Material::read(&crls, &[]);
    assert!(material.refused.is_empty(), "{:?}", material.refused);
    let found = crate::trusted_list::listed_anchors(&lists, &signature, &stored, LISTED_AT);
    let [(listing, identities)] = found.as_slice() else {
        panic!("one service issued the signer through the stored authority: {found:?}");
    };
    let parsed: Vec<_> = identities
        .iter()
        .map(|der| crate::x509::parse(der).expect("the identity parses"))
        .collect();
    let trust = signature.trust_beside(
        &stored,
        &TrustAnchors::of(&parsed),
        &material,
        LISTED_AT,
        KeyUse::Unstated,
        &PathInputs {
            end_entity_anchors: EndEntityAnchors::Current,
            ..PathInputs::default()
        },
    );
    let anchored = Anchored::listed(&trust, listing.clone()).expect("the path reaches the anchor");
    assert_eq!(
        anchored.path_length(),
        2,
        "the signer and the stored authority"
    );
    let integrity = signature.integrity(document.bytes());
    let authenticity = signature.authenticity(document.bytes());
    let verdict = Verdict::reached(
        &integrity,
        &crate::verdict::Binding::whole(),
        &authenticity,
        &anchored,
        Acceptance::RevocationMustBeGood,
        Timestamps::None,
        crate::verdict::BestSignatureTime::now(LISTED_AT),
    );
    let valid = verdict
        .valid()
        .expect("valid: each CRL lists nothing and was issued after the best signature time");
    let none = crate::signature::StoredCertificates::none();
    let stored = if with_store { &stored } else { &none };
    let level = determine(
        valid,
        &Asked {
            signature: &signature,
            integrity: &integrity,
            binding: &crate::verdict::Binding::whole(),
            authenticity: &authenticity,
            lists: &lists,
            material: &material,
            timestamps: Timestamps::None,
            rules: Rules::default(),
            stored,
        },
    );
    let qualification =
        crate::trusted_list::determination::qualification(&lists, &signature, stored, LISTED_AT);
    (level, qualification)
}

/// A third root generated for these tests, `C=AT, O=quorra`, 2026 to 2036, which the written list
/// publishes as the `CA/QC` service's identity, and whose key signs [`STORED_ROOT_CRL`] and issued
/// [`STORED_INTERMEDIATE`].
const STORED_ROOT: &str = "\
    308203573082023fa003020102020101300d06092a864886f70d01010b0500304d310b3009060355040613024154310f\
    300d060355040a0c0671756f727261312d302b06035504030c2471756f7272612073746f72656420696e7465726d6564\
    69617465207465737420726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a304d\
    310b3009060355040613024154310f300d060355040a0c0671756f727261312d302b06035504030c2471756f72726120\
    73746f72656420696e7465726d656469617465207465737420726f6f7430820122300d06092a864886f70d0101010500\
    0382010f003082010a0282010100b422b9eb52b08f66a4e46711e6208595a2bb3e17b1c9268c9f3c94034a20db791c17\
    b808bcbd6bd8b6ca7b44982c21c71141882f991a8404d05519776c7f7ee2780040d932e3afbb4ff1c09145fb6ef71305\
    7b3e3da97d79475c964f8101f690f5a87a0c72ca1b748dc37a5016c631903c70f7407a5d9f05dcd34adeceaa395c30a1\
    d1a41976cde5d6dbd628fd76c43535ae012dd4ae34be6bd670fbaec05cadc61da5b972f3f39d19aff7eb19f355e35e7f\
    8f656456cb2cee7d1028de9c8780d16b5ac31469c4f0f2036153bd06dcb8cbe27f66dfbf28868d4c2ab988f4264b2de0\
    1e9ab24b53fdee3f8406cf5fd9c80feb7616522c52157ab2e744520aea850203010001a3423040300f0603551d130101\
    ff040530030101ff300e0603551d0f0101ff040403020106301d0603551d0e04160414cfb8002609885ae6d238edf396\
    32ce9c3aeb4bf8300d06092a864886f70d01010b0500038201010021ac36004357b1c2b99ec185361a9fe67c0f8e01eb\
    6ec7228926af49e6505226ef79e7ee151d386547b7baf5ef8a6cec738d032c2fbaa137b4ded75412ec8a4b2eadc85326\
    1c06e711f2a120b4799c7c27aac0820397d2b6b845c658e31cb371208b79789d3b005d511cb027fb16240f3bdbd01f8c\
    f11914a50d7273577ccbbece1809813791d1d59711373d0d5756acc8e35dbf9b4b970ff7236337b216a47fa80168bf94\
    b87301cb4520bcfe6539ce005381253efca18bbd2053a6df1475b0a37a293a3695c3184a26f8fc23eb1d6c062e8b223d\
    cf3165538e1ba4232330f679b84a260977ddfddefe6947c170ba763c94ed40737a33873012b4fc27b2c09a";

/// A certification authority [`STORED_ROOT`] issued, `cA` `TRUE`, key usage `keyCertSign` and
/// `cRLSign`, 2026 to 2036, whose key signs [`STORED_INTERMEDIATE_CRL`] and issued the signer of
/// [`STORED_SIGNATURE`]. The signature does not carry it: only a store does.
const STORED_INTERMEDIATE: &str = "\
    308203553082023da003020102020102300d06092a864886f70d01010b0500304d310b3009060355040613024154310f\
    300d060355040a0c0671756f727261312d302b06035504030c2471756f7272612073746f72656420696e7465726d6564\
    69617465207465737420726f6f74301e170d3236303130313030303030305a170d3336303130313030303030305a304b\
    310b3009060355040613024154310f300d060355040a0c0671756f727261312b302906035504030c2271756f72726120\
    73746f72656420696e7465726d656469617465207465737420434130820122300d06092a864886f70d01010105000382\
    010f003082010a0282010100ecf0267d2abcbd40d06683d280adcc8ed35eeab81d8cf42302bb6b5a095e86411f8d4cf2\
    dd4a9001a644dec002e47b0324dc4825e80d660d2b9a8e324ce67cd7fef920a9d98ada416e1e18f7889c74d9c76491aa\
    c9bb7cd7454313baea645e14bdc40d64bd5ad449cfc844c3856180e85880d71b904a774f496543b5b0f55479ba338798\
    1c5857c1d32d0410ffc7f4db881b109c80891a77f1e2ab4ca788bfd6201ff9978a79e2d79c36c6c282770b6c5439cd3d\
    f6e7353ac1cbec55a9d74126fca08959373af9d1ff211b630065f99139810191e08cb98bb453075eff568c6bbf2db76d\
    7bf08808ce9c36ba9014d67432a6714ab8ee76e41e8ed0a7ab642fd50203010001a3423040300f0603551d130101ff04\
    0530030101ff300e0603551d0f0101ff040403020106301d0603551d0e04160414af55bb327190186f6cbc222c72b242\
    4476f9a83c300d06092a864886f70d01010b05000382010100648048b67318eca14b11c12548075b3ccf991d123c8c3a\
    47931ef071efaef47d0cad13abddee9b4a9faebbbc9c4fe8f5a8e5c0126914f282e17f8e229d929c799034cc5e9e2b4b\
    4386659de9c8a31f9251428e560ee66024506f013be4ce79912c5760ef624af027baf7427b39f0a81c62635c69ffe6ae\
    17b5115d9fd53f3a192b42cd0e02e562e1becf01cb53d72fdfe28b33e34827ce5af6499f7da08d717ae7f28b17dae73c\
    b16435b10b2637db4d4540a41d9180ca62590eb9e7ab3a166b0b2ac3b47d8df4f11de81c4309877412a593f8bdbfea4e\
    fb9f525f9146c7e85810cc3a87cb6ce4a87aac39bb702d8d4ed1fbfd25b7d1cf60582ec2c96c8ca336";

/// `openssl cms -sign -binary -md sha256 -cades` over the verdict fixture's signed range, by a
/// signer [`STORED_INTERMEDIATE`] issued, `C=AT`, 2026 to 2036, stating no QC statement; its
/// `certificates` field holds the signer's certificate alone.
const STORED_SIGNATURE: &str = "\
    3082067206092a864886f70d010702a08206633082065f020101310d300b0609608648016503040201300b06092a8648\
    86f70d010701a0820347308203433082022ba003020102020103300d06092a864886f70d01010b0500304b310b300906\
    0355040613024154310f300d060355040a0c0671756f727261312b302906035504030c2271756f7272612073746f7265\
    6420696e7465726d6564696174652074657374204341301e170d3236303130313030303030305a170d33363031303130\
    30303030305a303e310b3009060355040613024154312f302d06035504030c2671756f7272612073746f72656420696e\
    7465726d6564696174652074657374207369676e657230820122300d06092a864886f70d01010105000382010f003082\
    010a0282010100a03df5dfff0b4bab95b92127aaa0828ee1cc349ac645aac574bc9545d533c8622ac307f72d5f602876\
    9d88133bc53d954236193ec7186693521f74a71e02d4e739705575d9a089aba1a2dc8da1add45e22dd8dd4de93ea012b\
    ce5969caa5680bc1687c16b7a527337f2d469a765a9bb1a277a9ca934b0ad6aa951459ed98de7a3ffdb98abe25153616\
    eee33d2c82b22b1dcc3dd54b3c5203e3c197474390a977c96046cce1f21b589a6ec4767cfc65479ec1cb044ae42d6adf\
    34b6032d5e63399eece05ac34afc8bd4003e3e8b928da58e4c967647aa0a667abb005173fe8ff23c4291c5d34a78535b\
    0a3be95f1e7f54056bd365e598ac6a1193ab314d8bd8510203010001a33f303d300c0603551d130101ff04023000300e\
    0603551d0f0101ff0404030206c0301d0603551d0e04160414bb8006706b16efce8cad2f1c8746e29acd7e9809300d06\
    092a864886f70d01010b0500038201010014c813c766ee21a9161ce16ca3b414f4bbdff1558e81da9b32c7c2637860a3\
    fedd533b123faf469e95d377816a97a91dc3a98d2b63f1f901a5b31d818df94ab76a7da9aa5b5d6623ea795e76c05026\
    9116999fbd06a44c97ed90f4bfcdbed1fe9ac980c4afd5adf28ab5d842048bfff2a7897ada886768a2cafbefa8e77ecc\
    d0a71d5b6360679f2dd093dfee3629107629f2f4ffcce3e0f497fadf0eca9fea8ae02ec0fb549ba7120bfef86e42bf5b\
    ab64f2c04080901985f2409e7f379d6dee4285311196635e3ee1251dd2b5d7d80537b35903ae6cd5001506223afa2edb\
    03c82ce5d3a977cfc27f884ede252bd894a0145f1a3eecd331701958e4f18a2d54318202f1308202ed0201013050304b\
    310b3009060355040613024154310f300d060355040a0c0671756f727261312b302906035504030c2271756f72726120\
    73746f72656420696e7465726d6564696174652074657374204341020103300b0609608648016503040201a082017430\
    1806092a864886f70d010903310b06092a864886f70d010701301c06092a864886f70d010905310f170d323631323031\
    3131343331395a302f06092a864886f70d01090431220420a4a4c68c931b0e4f52b432969673d37c545bc784291231a7\
    aff3f2568fc45797307906092a864886f70d01090f316c306a300b060960864801650304012a300b0609608648016503\
    040116300b0609608648016503040102300a06082a864886f70d0307300e06082a864886f70d030202020080300d0608\
    2a864886f70d0302020140300706052b0e030207300d06082a864886f70d030202012830818d060b2a864886f70d0109\
    10022f317e307c307a307804201a9d9dff681965e90315528e56aad8b685a505504e730cb6b4dbec0cf45b66a7305430\
    4fa44d304b310b3009060355040613024154310f300d060355040a0c0671756f727261312b302906035504030c227175\
    6f7272612073746f72656420696e7465726d6564696174652074657374204341020103300d06092a864886f70d010101\
    0500048201006319f419bab2193f2992c92be6a1dfe419031e8cc374871ebbe22d852caa5981ebc24970520307b23bc4\
    cce5f6355b67fa2f420d55223be05bd54ebbe824b641f48761b8bbe704943a617ae1f2c5887c3c15316797c584a2faa1\
    02b866b94326b48a67863f3825bc6e85467975f50c70a4ccdafccc6e46f0e90da618f0bd4ed0eb22ffe78cfedb2a0716\
    066ca70276524bc0997bf0cedc2d4285525e5ad4ff72f85ca2ba1104abac757e5595dfbef1c15496abd8879ffef68af9\
    d00be1bc519a3dc733bb09d8699f256b07e2dd7924dda6bb7e6c8a4fa8a67774aa304f6cdef86688c7d6d13d9f603056\
    b8645862b0f74132a72dc18a1f27d44e5b481e28d774";

/// [`STORED_ROOT`]'s CRL, `thisUpdate` 2026-12-02, `nextUpdate` 2036-12-02, listing nothing.
const STORED_ROOT_CRL: &str = "\
    308201a630818f020101300d06092a864886f70d01010b0500304d310b3009060355040613024154310f300d06035504\
    0a0c0671756f727261312d302b06035504030c2471756f7272612073746f72656420696e7465726d6564696174652074\
    65737420726f6f74170d3236313230323030303030305a170d3336313230323030303030305aa00e300c300a0603551d\
    140403020101300d06092a864886f70d01010b050003820101000ec02bdd0a2a6aa474c24a813a3fcec04a45d32bff3b\
    c25e11b02440b2e837a49c5e42f7fabbd2f3e33008fa68f4af12dd464478ac072ab52511e431316615e95208ba519fe6\
    245c8b527045675db3f77c608e4ba68661a1fbac4a7c6363061d9c7aad066ac25f89c5724f09352ec95373f6dafdedf4\
    4717a38b035a7f1fe10e3bafa629a28406661f1e822a1a29ce6501230ba1831a91802f3a7722d568f29482a7adc3af58\
    810547c09e2e40b9486a572f04aeec3d408ac9b5f8c4a72098621c5e6f38d890ae73edb35105faca2e467afc716dcafa\
    b74ace8a827db33adb047d2c850da61c5a3916742e6bf82dcb3dd6ad3573c6816a2f0e87c51be8fa2ad1";

/// [`STORED_INTERMEDIATE`]'s CRL, `thisUpdate` 2026-12-02, `nextUpdate` 2036-12-02, listing
/// nothing.
const STORED_INTERMEDIATE_CRL: &str = "\
    308201a430818d020101300d06092a864886f70d01010b0500304b310b3009060355040613024154310f300d06035504\
    0a0c0671756f727261312b302906035504030c2271756f7272612073746f72656420696e7465726d6564696174652074\
    657374204341170d3236313230323030303030305a170d3336313230323030303030305aa00e300c300a0603551d1404\
    03020101300d06092a864886f70d01010b0500038201010025da54edaf9646b12d2a68261cec8f664fae51f6872d7661\
    453fe819d82c5825f108263881ca7e021fd97721395c8cdde25f80ab2440006ffcd3243da3b550c9d3a2c2eefb0cdc63\
    6ef6ce32d7487c868321e934f66475f0ae223d651a405ca4db160dac0fac412ce107797a23f3555501ffafb6d8f51198\
    ece78f240ead44ad4fa53407a69b127d2696850b0d9a90a729ca2e438da9ba2279ef5b0b4eea348ec332f915db555e88\
    df4b8a9afdc68355f1b5c41f62988ce899a523486bf63c9362dcb5f3f2fb345f56f26b5184f879458b9155a22f716396\
    d47e8f804a87d34c53c4bd65e89b36280516138b8f3c027d9459b09f5fd778752318cd4b46b01768";
