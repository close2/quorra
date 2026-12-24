//! Synthetic ETSI TS 119 172-3 policy documents, each built to the clause 4 rule it tests, one
//! constraint broken per test.

use super::*;
use crate::policy_rules::tests::{
    POLICY, PROOF_OF_ORIGIN, SHA256, SHA256_RSA, facts, oid, policy, seq, signed_data, tagged,
    time, tlv, verdict_of,
};
use crate::policy_rules::{self, Enforcement, NotEnforced, enforce};

fn ia5(text: &str) -> Vec<u8> {
    tlv(IA5_STRING, text.as_bytes())
}

fn utf8(text: &str) -> Vec<u8> {
    tlv(UTF8_STRING, text.as_bytes())
}

fn enumeration(number: u8) -> Vec<u8> {
    tlv(ENUMERATED, &[number])
}

/// A non-negative `INTEGER` below 2^31, minimally encoded.
fn int(number: u32) -> Vec<u8> {
    let octets: Vec<u8> = number
        .to_be_bytes()
        .into_iter()
        .skip_while(|octet| *octet == 0)
        .collect();
    match octets.first() {
        None => tlv(INTEGER, &[0]),
        Some(first) if first & 0x80 != 0 => tlv(INTEGER, &[&[0][..], &octets].concat()),
        Some(_) => tlv(INTEGER, &octets),
    }
}

/// A `PolicyRuleWithScope` holding one `BasicRule` alternative.
fn basic(number: u8, rule: &[u8], scope: Option<u8>) -> Vec<u8> {
    let mut members = vec![tagged(1, &tagged(number, rule))];
    members.extend(scope.map(enumeration));
    seq(&members)
}

/// The components of a policy with the given rules and signing period's end.
fn components(rules: &[Vec<u8>], not_after: Option<&str>) -> Vec<u8> {
    let mut period = vec![time("20260101000000Z")];
    period.extend(not_after.map(time));
    let details = seq(&[time("20251201000000Z"), tagged(0, &seq(&period))]);
    let general = seq(&[
        seq(&[oid(POLICY), seq(&[seq(&[tlv(0x13, b"en"), utf8("tests")])])]),
        tagged(1, &details),
    ]);
    seq(&[general, seq(rules)])
}

/// A whole `SignaturePolicy` over `components`, its digest computed as clause 4.3.2 says.
fn document_of(components: &[u8]) -> Vec<u8> {
    let digest = Digest::Sha256.compute(&[components]);
    seq(&[
        seq(&[seq(&[oid(SHA256)]), tlv(OCTET_STRING, &digest)]),
        components.to_vec(),
    ])
}

fn document(rules: &[Vec<u8>]) -> Vec<u8> {
    document_of(&components(rules, None))
}

/// The findings of `rules` against the default signature, signed at `at` by its timestamp.
fn judged(rules: &[Vec<u8>], cms: &SignedData<'_>, facts: &SignerFacts<'_>) -> Vec<Finding> {
    let octets = document(rules);
    let parsed = PolicyDocument::parse(&octets).expect("a clause 4 document");
    findings(&parsed, cms, facts)
}

fn default_cms() -> SignedData<'static> {
    signed_data(
        vec![cms::ID_CONTENT_TYPE, cms::ID_MESSAGE_DIGEST],
        vec![],
        vec![],
    )
}

fn component_verdicts(findings: &[Finding], wanted: impl Fn(&Constraint) -> bool) -> Vec<Verdict> {
    verdict_of(
        findings,
        |constraint| matches!(constraint, policy_rules::Constraint::PolicyComponent(inner) if wanted(inner)),
    )
}

/// The plant's document: a signing period that ended before the timestamp's instant, bound by
/// the digest of its whole octets, is enforced and broken; and the same octets read as TR 102
/// 272's type are refused by name as the other syntax.
#[test]
fn a_signing_period_that_ended_before_the_signing_time_is_broken() {
    let octets = document_of(&components(
        &[basic(
            2,
            &seq(&[tagged(1, &seq(&[int(1), enumeration(1)]))]),
            None,
        )],
        Some("20260601000000Z"),
    ));
    let whole = Digest::Sha256.compute(&[&octets]);
    let Enforcement::Enforced {
        syntax, findings, ..
    } = enforce(
        &policy(&octets, &whole, "1.2.3.4"),
        &default_cms(),
        &facts(Some("20260701000000Z")),
    )
    else {
        panic!("a bound document is enforced");
    };
    assert_eq!(syntax, Syntax::Ts1191723);
    let broken: Vec<&Finding> = findings
        .iter()
        .filter(|finding| finding.verdict == Verdict::Broken)
        .collect();
    assert_eq!(broken.len(), 1, "{findings:?}");
    assert!(matches!(
        broken[0].constraint,
        policy_rules::Constraint::SigningPeriod { .. }
    ));
    assert_eq!(
        policy_rules::PolicyDocument::parse(&octets),
        Err(PolicyDocumentError::OtherSyntax(Syntax::Tr102272))
    );
    assert_eq!(Syntax::of(&octets), Some(Syntax::Ts1191723));
}

#[test]
fn the_first_syntax_is_refused_by_name_as_the_other() {
    // TR 102 272's top level opens with an `AlgorithmIdentifier` whose first value is an OID.
    let octets = seq(&[seq(&[oid(SHA256)]), seq(&[]), tlv(OCTET_STRING, &[0; 32])]);
    assert_eq!(Syntax::of(&octets), Some(Syntax::Tr102272));
    assert_eq!(
        PolicyDocument::parse(&octets),
        Err(PolicyDocumentError::OtherSyntax(Syntax::Ts1191723))
    );
}

#[test]
fn a_media_type_list_that_leaves_out_pdf_is_broken() {
    let rule = |member: u8, types: &[&str]| {
        let list = seq(&types.iter().map(|text| utf8(text)).collect::<Vec<_>>());
        basic(0, &seq(&[seq(&[tagged(member, &list)])]), None)
    };
    let found = judged(
        &[
            rule(0, &["text/plain"]),
            rule(0, &["Application/PDF"]),
            rule(1, &["application/pdf"]),
            rule(1, &["image/png"]),
        ],
        &default_cms(),
        &facts(None),
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(
            c,
            Constraint::AnyOfMediaType(_) | Constraint::NoneOfMediaType(_)
        )),
        [Verdict::Broken, Verdict::Met, Verdict::Broken, Verdict::Met]
    );
}

#[test]
fn a_cardinality_one_document_does_not_meet_is_broken() {
    let bound = |member: u8, number: u32, qualifier: u8| {
        tagged(member, &seq(&[int(number), enumeration(qualifier)]))
    };
    let found = judged(
        &[
            basic(2, &seq(&[bound(0, 1, 0)]), None),
            basic(2, &seq(&[bound(0, 1, 1), bound(1, 1, 1)]), None),
            basic(1, &seq(&[seq(&[bound(1, 2, 2)])]), None),
        ],
        &default_cms(),
        &facts(None),
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(c, Constraint::DataObjectCount { .. })),
        [Verdict::Broken, Verdict::Met, Verdict::Met, Verdict::Broken]
    );
}

#[test]
fn a_position_other_than_enveloped_is_broken_and_asic_is_not_evaluated() {
    let positions = |values: &[u8]| {
        basic(
            3,
            &seq(&values
                .iter()
                .map(|value| enumeration(*value))
                .collect::<Vec<_>>()),
            None,
        )
    };
    let found = judged(
        &[
            positions(&[2]),
            positions(&[1]),
            positions(&[3]),
            positions(&[1, 0]),
        ],
        &default_cms(),
        &facts(None),
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(c, Constraint::RelativePosition(_))),
        [
            Verdict::Broken,
            Verdict::Met,
            Verdict::NotEvaluated,
            Verdict::Broken
        ]
    );
    assert_eq!(
        PolicyDocument::parse(&document(&[positions(&[3, 1])])),
        Err(PolicyDocumentError::ComponentMalformed(
            "SigDTBSRelativePosition"
        ))
    );
}

#[test]
fn a_signing_certificate_the_signature_does_not_carry_is_broken() {
    let rule = basic(
        6,
        &seq(&[
            seq(&[seq(&[]), seq(&[seq(&[enumeration(4), enumeration(4)])])]),
            enumeration(0),
        ]),
        None,
    );
    let mut without = facts(None);
    without.carries_signer_certificate = false;
    let found = judged(&[rule], &default_cms(), &without);
    assert_eq!(
        verdict_of(&found, |c| matches!(
            c,
            policy_rules::Constraint::CertificateInfo(CertificateInfo::SignerOnly)
        )),
        [Verdict::Broken]
    );
    assert_eq!(
        verdict_of(&found, |c| matches!(
            c,
            policy_rules::Constraint::TrustPath {
                condition: SIGNING_CERT_TRUST,
                ..
            }
        )),
        [Verdict::NotEvaluated],
        "trust trees naming no trust point leave nothing to build a path to"
    );
}

#[test]
fn a_timestamp_later_than_the_delay_allows_is_broken() {
    let delay = |seconds: u32| {
        let condition = seq(&[tagged(3, &seq(&[int(seconds), int(0), int(0), int(0)]))]);
        basic(
            7,
            &seq(&[seq(&[seq(&[ia5("urn:tst")]), ia5("high"), condition])]),
            None,
        )
    };
    let claimed = tlv(GENERALIZED_TIME, b"20260301000000Z");
    let claimed = der::Reader::new(&claimed)
        .expect("small")
        .next_value()
        .expect("well formed");
    let cms = signed_data(
        vec![
            cms::ID_CONTENT_TYPE,
            cms::ID_MESSAGE_DIGEST,
            cms::ID_SIGNING_TIME,
        ],
        vec![],
        vec![cms::Attribute {
            kind: cms::ID_SIGNING_TIME,
            signed: true,
            values: 1,
            first: claimed,
        }],
    );
    let found = judged(
        &[delay(60), delay(7200)],
        &cms,
        &facts(Some("20260301010000Z")),
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(c, Constraint::TimestampDelay { .. })),
        [Verdict::Broken, Verdict::Met]
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(c, Constraint::TimeEvidence { .. })),
        [Verdict::NotEvaluated, Verdict::NotEvaluated]
    );
    // No claimed signing time: TS 119 172-2 clause 4.25.1 has no instant to measure from.
    let unclaimed = judged(
        &[delay(60)],
        &default_cms(),
        &facts(Some("20260301010000Z")),
    );
    assert_eq!(
        component_verdicts(&unclaimed, |c| matches!(
            c,
            Constraint::TimestampDelay { .. }
        )),
        [Verdict::NotEvaluated]
    );
}

#[test]
fn a_signer_attribute_the_policy_prohibits_is_broken() {
    let rule = basic(8, &seq(&[tlv(BOOLEAN, &[0xFF]), seq(&[])]), None);
    let carrying = signed_data(
        vec![
            cms::ID_CONTENT_TYPE,
            cms::ID_MESSAGE_DIGEST,
            cms::ID_AA_ETS_SIGNER_ATTR_V2,
        ],
        vec![],
        vec![],
    );
    let none = |c: &Constraint| matches!(c, Constraint::NoSignerAttributes);
    assert_eq!(
        component_verdicts(
            &judged(std::slice::from_ref(&rule), &carrying, &facts(None)),
            none
        ),
        [Verdict::Broken]
    );
    assert_eq!(
        component_verdicts(
            &judged(std::slice::from_ref(&rule), &default_cms(), &facts(None)),
            none
        ),
        [Verdict::Met]
    );
    // Finding 3270-C14: one not found among attributes read only in part may be past the bound.
    let mut in_part = default_cms();
    in_part.attributes_truncated = true;
    assert_eq!(
        component_verdicts(&judged(&[rule], &in_part, &facts(None)), none),
        [Verdict::NotEvaluated]
    );
}

fn suite(algorithm: &[u8], usages: &[&str], key: Option<u32>, hash: Option<u32>) -> Vec<u8> {
    let mut members = vec![
        oid(algorithm),
        seq(&usages.iter().map(|usage| ia5(usage)).collect::<Vec<_>>()),
    ];
    members.extend(key.map(|bits| tagged(0, &int(bits))));
    members.extend(hash.map(|bits| tagged(1, &int(bits))));
    seq(&members)
}

#[test]
fn an_algorithm_a_suite_does_not_admit_or_a_key_too_short_is_broken() {
    // A usage this program does not judge: algorithms that generate revocation status data.
    const REV_STAT_DATA: &str = "http://uri.etsi.org/19172/v1.1.1/Usage#RevStatData";
    let suites = |entries: &[Vec<u8>]| basic(11, &seq(entries), None);
    let found = judged(
        &[
            suites(&[
                suite(SHA256, &[SIGNATURE_USAGE], None, Some(256)),
                suite(
                    SHA256_RSA,
                    &[SIGNATURE_USAGE, REV_STAT_DATA],
                    Some(3072),
                    None,
                ),
                suite(SHA256_RSA, &[SIGNING_CERT_USAGE[0]], None, None),
            ]),
            suites(&[suite(SHA256, &[SIGNATURE_USAGE], None, Some(384))]),
        ],
        &default_cms(),
        &facts(None),
    );
    let verdicts = |usage: Usage| {
        component_verdicts(
            &found,
            |c| matches!(c, Constraint::SuiteAlgorithm { usage: u, .. } if *u == usage),
        )
    };
    // The first list: the digest is long enough, the 2048-bit key is short of 3072, and the
    // certificate's algorithm is listed. The second: a 256-bit hash is short of 384, and the
    // signature algorithm is not listed for the signature at all.
    assert_eq!(
        verdicts(Usage::Signature),
        [
            Verdict::Met,
            Verdict::Broken,
            Verdict::Broken,
            Verdict::Broken
        ]
    );
    assert_eq!(verdicts(Usage::SigningCertificate), [Verdict::Met]);
    assert_eq!(
        component_verdicts(
            &found,
            |c| matches!(c, Constraint::SuiteUsage(u) if u == REV_STAT_DATA)
        ),
        [Verdict::NotEvaluated]
    );
}

#[test]
fn a_rule_scoped_to_generation_is_named_and_not_enforced() {
    let fewer_than_one = seq(&[tagged(0, &seq(&[int(1), enumeration(0)]))]);
    let found = judged(
        &[basic(2, &fewer_than_one, Some(0))],
        &default_cms(),
        &facts(None),
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(
            c,
            Constraint::OutsideValidation {
                scope: Scope::Generation,
                ..
            }
        )),
        [Verdict::NotEvaluated]
    );
    assert!(
        found
            .iter()
            .all(|finding| finding.verdict != Verdict::Broken)
    );
}

#[test]
fn a_commitment_rule_is_enforced_only_where_its_matching_indicator_selects_the_signature() {
    let fewer_than_one = basic_alternative(2, &seq(&[tagged(0, &seq(&[int(1), enumeration(0)]))]));
    let commitment = |matching: u8| {
        seq(&[tagged(
            0,
            &seq(&[seq(&[
                seq(&[seq(&[oid(PROOF_OF_ORIGIN)])]),
                enumeration(matching),
                seq(std::slice::from_ref(&fewer_than_one)),
            ])]),
        )])
    };
    let indication = seq(&[oid(PROOF_OF_ORIGIN)]);
    let indication = der::Reader::new(&indication)
        .expect("small")
        .next_value()
        .expect("well formed");
    let stating = signed_data(
        vec![cms::ID_CONTENT_TYPE, cms::ID_MESSAGE_DIGEST],
        vec![],
        vec![cms::Attribute {
            kind: cms::ID_AA_ETS_COMMITMENT_TYPE,
            signed: true,
            values: 1,
            first: indication,
        }],
    );
    let count = |rules: &[Vec<u8>], cms: &SignedData<'_>| {
        component_verdicts(&judged(rules, cms, &facts(None)), |c| {
            matches!(c, Constraint::DataObjectCount { .. })
        })
    };
    // `all`: applies to the signature stating the commitment and not to one stating none.
    assert_eq!(count(&[commitment(0)], &stating), [Verdict::Broken]);
    assert_eq!(count(&[commitment(0)], &default_cms()), [] as [Verdict; 0]);
    // `none`: the other way round.
    assert_eq!(count(&[commitment(1)], &stating), [] as [Verdict; 0]);
    assert_eq!(count(&[commitment(1)], &default_cms()), [Verdict::Broken]);
}

/// A `BasicRule` alternative on its own, as a commitment rule lists it.
fn basic_alternative(number: u8, rule: &[u8]) -> Vec<u8> {
    tagged(number, rule)
}

#[test]
fn the_rules_this_program_does_not_evaluate_are_named_and_never_met() {
    let found = judged(
        &[
            basic(4, &seq(&[tagged(1, &seq(&[ia5("urn:level:B-T")]))]), None),
            basic(
                5,
                &seq(&[tlv(BOOLEAN, &[0]), ia5("urn:level"), enumeration(1)]),
                None,
            ),
            basic(9, &seq(&[seq(&[tagged(0, &ia5("urn:level:B-B"))])]), None),
            basic(10, &ia5("urn:loa:high"), None),
            basic(12, &seq(&[oid(&[0x2A, 0x03, 0x09])]), None),
        ],
        &default_cms(),
        &facts(None),
    );
    assert_eq!(found.len(), 6, "a signing period and five rules: {found:?}");
    assert!(
        found[1..]
            .iter()
            .all(|finding| finding.verdict == Verdict::NotEvaluated),
        "{found:?}"
    );
    for finding in &found[1..] {
        assert!(finding.to_string().contains("not evaluated"), "{finding}");
    }
}

#[test]
fn a_digest_that_disagrees_with_its_components_is_refused() {
    let mut octets = document(&[basic(10, &ia5("urn:loa"), None)]);
    let last = octets.len() - 1;
    octets[last] ^= 1;
    assert_eq!(
        PolicyDocument::parse(&octets),
        Err(PolicyDocumentError::DigestDisagrees)
    );
}

#[test]
fn a_document_in_the_basic_encoding_rules_is_read() {
    // Clause 4.1.3.2 admits BER: the outer value here states the indefinite length.
    let definite = document(&[basic(10, &ia5("urn:loa"), None)]);
    let contents = der::Reader::new(&definite)
        .expect("small")
        .next_value()
        .expect("well formed")
        .expect("one value")
        .contents;
    let indefinite = [&[0x30, 0x80][..], contents, &[0, 0]].concat();
    assert!(PolicyDocument::parse(&indefinite).is_ok());
}

#[test]
fn the_deepest_rule_read_inside_a_commitment_rule_is_within_the_depth_budget() {
    let delay = seq(&[tagged(3, &seq(&[int(1), int(0), int(0), int(0)]))]);
    let evidences = basic_alternative(7, &seq(&[seq(&[seq(&[]), ia5("high"), delay])]));
    let rule = seq(&[tagged(
        0,
        &seq(&[seq(&[
            seq(&[seq(&[oid(PROOF_OF_ORIGIN)])]),
            enumeration(1),
            seq(&[evidences]),
        ])]),
    )]);
    assert!(PolicyDocument::parse(&document(&[rule])).is_ok());
}

#[test]
fn the_entry_budget_holds_at_its_bound_and_refuses_past_it() {
    // One entry for the scoped rule, one for the media-type rule, and the rest its types.
    let with = |types: usize| {
        let list = seq(&vec![utf8("a/b"); types]);
        document(&[basic(0, &seq(&[seq(&[tagged(0, &list)])]), None)])
    };
    assert!(PolicyDocument::parse(&with(MAX_ENTRIES - 2)).is_ok());
    assert_eq!(
        PolicyDocument::parse(&with(MAX_ENTRIES - 1)),
        Err(PolicyDocumentError::TooManyEntries)
    );
}

#[test]
fn a_nesting_past_the_depth_budget_or_a_document_past_the_byte_budget_is_refused() {
    // The grammar is of a fixed depth and a definite-length value this module does not read is
    // stepped over unopened, so indefinite lengths are what make the reader nest: finding where
    // one ends walks inside it, and that walk is what the depth budget holds.
    let levels = usize::from(der::MAX_DEPTH) + 1;
    let nested = [[0x30, 0x80].repeat(levels), [0, 0].repeat(levels)].concat();
    assert_eq!(
        PolicyDocument::parse(&nested),
        Err(PolicyDocumentError::Encoding(der::DerError::TooDeep))
    );
    let mut long = vec![0u8; MAX_POLICY_OCTETS];
    long.push(0);
    assert_eq!(
        PolicyDocument::parse(&long),
        Err(PolicyDocumentError::TooLarge { octets: long.len() })
    );
}

#[test]
fn only_a_bound_document_naming_the_signers_policy_is_enforced() {
    let octets = document(&[basic(10, &ia5("urn:loa"), None)]);
    let cms = default_cms();
    let whole = Digest::Sha256.compute(&[&octets]);
    let enforced = |value: &[u8], identifier: &str| {
        enforce(&policy(&octets, value, identifier), &cms, &facts(None))
    };
    assert!(matches!(
        enforced(&whole, "1.2.3.4"),
        Enforcement::Enforced {
            syntax: Syntax::Ts1191723,
            ..
        }
    ));
    let parsed = PolicyDocument::parse(&octets).expect("a clause 4 document");
    assert!(matches!(
        enforced(parsed.digest.1, "1.2.3.4"),
        Enforcement::Enforced { .. }
    ));
    assert!(matches!(
        enforced(&[0x55; 32], "1.2.3.4"),
        Enforcement::NotEnforced(NotEnforced::NotBound(_))
    ));
    assert_eq!(
        enforced(&whole, "1.2.3.9"),
        Enforcement::NotEnforced(NotEnforced::IdentifierDiffers {
            document: "1.2.3.4".to_owned()
        })
    );
}

/// The memory probe's population, ignored by the ordinary run: a document as long as the byte
/// budget admits that opens nested indefinite-length values behind this syntax's first member,
/// and one a single entry past the entry budget, each parsed a thousand times.
#[test]
#[ignore = "the memory probe's population, run under getrusage"]
fn hostile_policy_documents_are_refused_within_their_budgets() {
    let mut deep = vec![0x30_u8; MAX_POLICY_OCTETS];
    for octet in deep.iter_mut().skip(1).step_by(2) {
        *octet = 0x80;
    }
    let list = seq(&vec![utf8("a/b"); MAX_ENTRIES - 1]);
    let past = document(&[basic(0, &seq(&[seq(&[tagged(0, &list)])]), None)]);
    for _ in 0..1000 {
        assert!(PolicyDocument::parse(&deep).is_err());
        assert_eq!(
            PolicyDocument::parse(&past),
            Err(PolicyDocumentError::TooManyEntries)
        );
    }
}

/// Clause 4.24's trust conditions over the fixture hierarchy: clause 4.22.5's trust point with
/// clause 4.22.2's certificate anchor, a pathLenConstraint, a trusted-list anchor, and clause
/// 4.29's path-certificate usage and signing-certificate key length read off the path.
#[test]
fn the_signing_certificate_trust_conditions_are_judged_on_a_path_to_the_policys_trust_point() {
    use crate::policy_rules::certification_path::tests::{WITHIN, cms, hierarchy};
    let held = hierarchy();
    let signed = cms(&held.signer, &held.intermediate);
    let no_check = seq(&[seq(&[enumeration(4), enumeration(4)])]);
    let rule = |point: Vec<u8>| {
        basic(
            6,
            &seq(&[seq(&[seq(&[point]), no_check.clone()]), enumeration(1)]),
            None,
        )
    };
    let certificate = |extra: Vec<Vec<u8>>| {
        let mut members = vec![seq(&[seq(std::slice::from_ref(&held.root))])];
        members.extend(extra);
        seq(&members)
    };
    let suites = basic(
        11,
        &seq(&[
            suite(SHA256_RSA, &[PATH_CERT_USAGE], Some(2048), None),
            suite(SHA256_RSA, &[SIGNING_CERT_USAGE[0]], Some(3072), None),
        ]),
        None,
    );
    let facts = facts(None).validated_at(WITHIN);
    let trust =
        |c: &policy_rules::Constraint| matches!(c, policy_rules::Constraint::TrustPath { .. });
    let full = |c: &policy_rules::Constraint| {
        matches!(
            c,
            policy_rules::Constraint::CertificateInfo(CertificateInfo::FullPath)
        )
    };
    let found = judged(
        &[rule(certificate(vec![])), suites.clone()],
        &signed,
        &facts,
    );
    assert_eq!(verdict_of(&found, trust), [Verdict::Met]);
    assert_eq!(
        verdict_of(&found, full),
        [Verdict::Met],
        "clause 4.24.3: fullPath, carried"
    );
    let usage = |wanted: Usage| {
        component_verdicts(
            &found,
            |c| matches!(c, Constraint::SuiteAlgorithm { usage, .. } if *usage == wanted),
        )
    };
    assert_eq!(
        usage(Usage::PathCertificate),
        [Verdict::Met],
        "the intermediate, issued under a listed algorithm by the root's 2048-bit key"
    );
    assert_eq!(
        usage(Usage::SigningCertificate),
        [Verdict::Broken],
        "the signer's certificate was made by a 2048-bit key, short of 3072"
    );
    // pathLenConstraint [0] of zero: the intermediate is one CA certificate too many.
    let limited = judged(
        &[rule(certificate(vec![tagged(0, &int(0))]))],
        &signed,
        &facts,
    );
    assert_eq!(verdict_of(&limited, trust), [Verdict::Broken]);
    // userCertPath [4] asInSignature [0] TRUE asks for the path the signature carries: processed.
    let as_in_signature = judged(
        &[rule(certificate(vec![tagged(
            4,
            &tagged(0, &tlv(0x01, &[0xFF])),
        )]))],
        &signed,
        &facts,
    );
    assert_eq!(verdict_of(&as_in_signature, trust), [Verdict::Met]);
    // A trusted-list anchor alone is one this program does not fetch.
    let listed = judged(
        &[rule(seq(&[seq(&[seq(&[ia5(
            "https://example.invalid/tl.xml",
        )])])]))],
        &signed,
        &facts,
    );
    assert_eq!(verdict_of(&listed, trust), [Verdict::NotEvaluated]);
    assert!(
        listed.iter().any(|finding| matches!(
            &finding.constraint,
            policy_rules::Constraint::TrustPath { unexamined: 1, .. }
        )),
        "the trusted-list anchor is counted, not dropped"
    );
}

/// Clause 4.22.2.2's `TAsInTrustedList` in the ASN.1 syntax, whose semantics clause 4.22.2.1
/// takes from TS 119 172-2's: the `uri`, and the `serviceTypes [0]` and `serviceStatuses [1]` lists
/// of the module's `EXPLICIT` tags, judged against the lists a host supplied, where the root is the
/// identity of Austria's granted `CA/QC` service.
#[test]
fn the_asn1_trusted_list_anchor_is_determined_from_the_hosts_lists() {
    use crate::policy_rules::certification_path::tests::{WITHIN, cms, hierarchy, listing};
    use crate::trusted_list::{CA_QC, GRANTED, anchors::Supplied};
    let held = hierarchy();
    let signed = cms(&held.signer, &held.intermediate);
    let lists = listing(&held.root);
    let no_check = seq(&[seq(&[enumeration(4), enumeration(4)])]);
    let rule = |anchor: Vec<u8>| {
        basic(
            6,
            &seq(&[
                seq(&[seq(&[seq(&[seq(&[anchor])])]), no_check.clone()]),
                enumeration(1),
            ]),
            None,
        )
    };
    let trust =
        |c: &policy_rules::Constraint| matches!(c, policy_rules::Constraint::TrustPath { .. });
    let facts = facts(None).validated_at(WITHIN).with_lists(Supplied {
        reading: &lists,
        now: WITHIN,
    });
    let verdicts = |members: Vec<Vec<u8>>| {
        let mut anchor = vec![ia5("https://example.at/tl.xml")];
        anchor.extend(members);
        verdict_of(&judged(&[rule(seq(&anchor))], &signed, &facts), trust)
    };
    let strings = |uris: &[&str]| seq(&uris.iter().map(|uri| ia5(uri)).collect::<Vec<_>>());
    assert_eq!(verdicts(vec![]), [Verdict::Met], "step 1");
    assert_eq!(
        verdicts(vec![
            tagged(0, &strings(&[CA_QC])),
            tagged(1, &strings(&[GRANTED]))
        ]),
        [Verdict::Met],
        "steps 2 and 3"
    );
    assert_eq!(
        verdicts(vec![tagged(
            1,
            &strings(&["http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/withdrawn"])
        )]),
        [Verdict::NotEvaluated],
        "step 3: the root's service is granted, not withdrawn, at current time"
    );
    // The same anchors with no list supplied: the reference is counted, not examined.
    let unsupplied = judged(
        &[rule(seq(&[ia5("https://example.at/tl.xml")]))],
        &signed,
        &facts_without_lists(),
    );
    assert_eq!(verdict_of(&unsupplied, trust), [Verdict::NotEvaluated]);
}

fn facts_without_lists() -> SignerFacts<'static> {
    facts(None).validated_at(certification_path::tests::WITHIN)
}

/// Clause 4.22.5.1 item 5's `userCertPath` `path [1]` names the certification path to be used,
/// which the search builds over in place of the signature's certificates (ADR 2781): over a
/// signature carrying the signer's certificate alone, the policy's intermediate completes the path,
/// and without it no chain reaches the root.
#[test]
fn a_trust_points_mandated_path_is_the_one_validated() {
    use crate::policy_rules::certification_path::tests::{WITHIN, cms, hierarchy};
    let held = hierarchy();
    let no_check = seq(&[seq(&[enumeration(4), enumeration(4)])]);
    let rule = |extra: Vec<Vec<u8>>| {
        let mut members = vec![seq(&[seq(std::slice::from_ref(&held.root))])];
        members.extend(extra);
        let point = seq(&members);
        basic(
            6,
            &seq(&[seq(&[seq(&[point]), no_check.clone()]), enumeration(1)]),
            None,
        )
    };
    let facts = facts(None).validated_at(WITHIN);
    let trust =
        |c: &policy_rules::Constraint| matches!(c, policy_rules::Constraint::TrustPath { .. });
    let mut alone = cms(&held.signer, &held.intermediate);
    alone.certificates.truncate(1);
    let mandated = judged(
        &[rule(vec![tagged(
            4,
            &tagged(1, &seq(std::slice::from_ref(&held.intermediate))),
        )])],
        &alone,
        &facts,
    );
    assert_eq!(verdict_of(&mandated, trust), [Verdict::Met]);
    // Finding 3270-C12: the rule asks for the full path in the signature, which holds one
    // certificate of it; the policy held the other.
    let full = |c: &policy_rules::Constraint| {
        matches!(
            c,
            policy_rules::Constraint::CertificateInfo(CertificateInfo::FullPath)
        )
    };
    assert_eq!(verdict_of(&mandated, full), [Verdict::Broken]);
    let unmandated = judged(&[rule(vec![])], &alone, &facts);
    assert_eq!(verdict_of(&unmandated, trust), [Verdict::NotEvaluated]);
}

/// Finding 3270-C11: two signing-certificate rules that name different trust points are two
/// conditions, and a path to the first one's root does not meet the second (TS 119 172-2 clause
/// 4.24).
#[test]
fn a_second_signing_certificate_rule_is_judged_on_its_own_trust_points() {
    use crate::policy_rules::certification_path::tests::{WITHIN, cms, hierarchy};
    let held = hierarchy();
    let signed = cms(&held.signer, &held.intermediate);
    let no_check = seq(&[seq(&[enumeration(4), enumeration(4)])]);
    let trusting = |certificate: &Vec<u8>| {
        let point = seq(&[seq(&[seq(std::slice::from_ref(certificate))])]);
        basic(
            6,
            &seq(&[seq(&[seq(&[point]), no_check.clone()]), enumeration(1)]),
            None,
        )
    };
    let verdicts = |rules: &[Vec<u8>]| {
        verdict_of(
            &judged(rules, &signed, &facts(None).validated_at(WITHIN)),
            |c| matches!(c, policy_rules::Constraint::TrustPath { .. }),
        )
    };
    let stranger = certification_path::tests::hex(crate::x509_fixtures::EC_CERTIFICATE);
    let (root, other) = (trusting(&held.root), trusting(&stranger));
    let alone = verdicts(std::slice::from_ref(&other));
    assert_ne!(alone, [Verdict::Met]);
    assert_eq!(verdicts(&[root.clone(), other]), [Verdict::Met, alone[0]]);
    assert_eq!(verdicts(&[root.clone(), root]), [Verdict::Met; 2]);
}

/// Clause 4.22.3's name constraints and 4.22.4's policy constraints of a trust point, and clause
/// 4.22.5's acceptable policy set, evaluated as RFC 5280 section 6.1.1's inputs for the path to it
/// (ADR 2724), each met and unmet over the fixture hierarchy, whose certificates assert no policy.
#[test]
fn a_trust_points_policy_and_name_constraints_are_section_6_1_inputs() {
    use crate::policy_rules::certification_path::tests::{WITHIN, cms, hierarchy};
    let held = hierarchy();
    let signed = cms(&held.signer, &held.intermediate);
    let no_check = seq(&[seq(&[enumeration(4), enumeration(4)])]);
    let rule = |point: Vec<u8>| {
        basic(
            6,
            &seq(&[seq(&[seq(&[point]), no_check.clone()]), enumeration(1)]),
            None,
        )
    };
    let certificate = |extra: Vec<Vec<u8>>| {
        let mut members = vec![seq(&[seq(std::slice::from_ref(&held.root))])];
        members.extend(extra);
        seq(&members)
    };
    let facts = facts(None).validated_at(WITHIN);
    let trust =
        |c: &policy_rules::Constraint| matches!(c, policy_rules::Constraint::TrustPath { .. });
    // Clause 4.22.3's name constraints [2] and 4.22.4's policy constraints [3] are RFC 5280
    // section 6.1.1's inputs for the path to the trust point (ADR 2724), each in Annex A's
    // EXPLICIT TAGS: a GeneralSubtrees inside [0] or [1], a SkipCerts inside [0].
    let signer_subject = x509::parse(&held.signer)
        .expect("the fixture signer reads")
        .subject_encoding
        .to_vec();
    let subtrees =
        |which: u8, base: Vec<u8>| tagged(2, &seq(&[tagged(which, &seq(&[seq(&[base])]))]));
    let judge = |members: Vec<Vec<u8>>| {
        verdict_of(
            &judged(&[rule(certificate(members))], &signed, &facts),
            trust,
        )
    };
    assert_eq!(
        judge(vec![subtrees(0, tlv(0x82, b"example.invalid"))]),
        [Verdict::Met],
        "RFC 5280 section 4.2.1.10: a constraint on dNSName binds no certificate that states none"
    );
    assert_eq!(
        judge(vec![subtrees(1, tlv(0xA4, &signer_subject))]),
        [Verdict::Broken],
        "section 6.1.3 (c): the signer's subject lies in the subtree the trust point excludes"
    );
    assert_eq!(
        judge(vec![subtrees(0, tlv(0xA4, &signer_subject))]),
        [Verdict::Broken],
        "section 6.1.3 (b): the intermediate's subject is outside the one subtree permitted"
    );
    // requireExplicitPolicy 0 is section 6.1.1 (f)'s flag set: the fixture certificates assert no
    // policy, so section 6.1.3 (f) finds explicit_policy zero and the tree NULL.
    let explicit = tagged(3, &seq(&[tagged(0, &int(0))]));
    assert_eq!(judge(vec![explicit.clone()]), [Verdict::Broken]);
    // An acceptable policy set [1] alone is section 6.1.1 (c)'s initial set, and A796 reads it as
    // requiring the path to be valid for one of its policies (ADR 2798): no certificate here
    // asserts one, so the path is refused as it is with an explicit policy required.
    let acceptable = tagged(1, &seq(&[oid(&[0x2A, 0x03, 0x04])]));
    assert_eq!(judge(vec![acceptable.clone()]), [Verdict::Broken]);
    assert_eq!(judge(vec![acceptable, explicit]), [Verdict::Broken]);
}

/// Clause 4.25's time-stamp trust condition — TS 119 172-2 clause 4.25.1 item 3: trust trees
/// for the authority that issued the signature's time-stamp token, clause 4.23.2's checks for its
/// path, and its name constraints — judged on the authority's own path (ADR 2720), over the
/// hierarchy `revocation_checks` minted. Each member is tagged as Annex A's
/// `TimestampTrustCondition` tags it: `[0]` trees, `[1]` revocation requirement, `[2]` names.
#[test]
fn the_time_stamp_trust_condition_is_judged_on_the_authoritys_own_path() {
    use crate::policy_rules::certification_path::tests::hex;
    use crate::policy_rules::revocation_checks::tests::fixtures as minted;
    let token = hex(minted::TOKEN);
    let bytes = cms::fixtures::detached_with_signature_timestamp(&[0x00; 32], &token);
    let signed = cms::signed_data(&bytes).expect("a SignedData");
    let (root_crl, intermediate_crl) = (hex(minted::ROOT_CRL), hex(minted::INTERMEDIATE_CRL));
    let material = crate::revocation::Material::read(&[&root_crl, &intermediate_crl], &[]);
    // 2027-01-01T00:00:00Z, after every piece of the minted material was issued.
    let facts = facts(None)
        .validated_at(x509::Instant::from_unix_seconds(1_798_761_600))
        .with_material(&material);
    let point = seq(&[seq(&[seq(&[hex(minted::ROOT)])])]);
    let rule = |members: Vec<Vec<u8>>| {
        basic(
            7,
            &seq(&[seq(&[seq(&[ia5("urn:tst")]), ia5("high"), seq(&members)])]),
            None,
        )
    };
    let stamp = |c: &policy_rules::Constraint| {
        matches!(
            c,
            policy_rules::Constraint::TrustPath { condition, .. }
                | policy_rules::Constraint::RevocationCheck { condition, .. }
                | policy_rules::Constraint::TrustCondition(condition)
                | policy_rules::Constraint::ConditionMember { condition, .. }
                | policy_rules::Constraint::AuthorityName { condition, .. }
                if *condition == TIMESTAMP_TRUST
        )
    };
    // clrCheck (0) on the authority, ocspCheck (1) on the intermediate.
    let requirement = tagged(1, &seq(&[enumeration(0), enumeration(1)]));
    let found = judged(
        &[rule(vec![
            tagged(0, &seq(std::slice::from_ref(&point))),
            requirement.clone(),
        ])],
        &signed,
        &facts,
    );
    assert_eq!(
        verdict_of(&found, stamp),
        [Verdict::Met, Verdict::Met, Verdict::NotEvaluated],
        "the authority's path, its CRL check, and the intermediate's OCSP check, which no response in the material answers"
    );
    // Name constraints [2] on the authority's own name (RFC 3125 section 6.8): its subject inside
    // an excluded subtree is broken, and a dNSName constraint binds a certificate stating none.
    let (authority, _) = crate::timestamp::signature_timestamp_token(&signed)
        .and_then(Result::ok)
        .expect("the fixture's token reads");
    let authority = crate::signature::signer_certificate(&authority)
        .and_then(|value| x509::read(value).ok())
        .expect("the token carries its authority's certificate")
        .subject_encoding
        .to_vec();
    let names = |which: u8, base: Vec<u8>| tagged(2, &seq(&[tagged(which, &seq(&[seq(&[base])]))]));
    let trees = tagged(0, &seq(std::slice::from_ref(&point)));
    let excluded = judged(
        &[rule(vec![trees.clone(), names(1, tlv(0xA4, &authority))])],
        &signed,
        &facts,
    );
    assert_eq!(
        verdict_of(&excluded, stamp),
        [Verdict::Met, Verdict::Broken]
    );
    let permitted = judged(
        &[rule(vec![trees, names(0, tlv(0x82, b"example.invalid"))])],
        &signed,
        &facts,
    );
    assert_eq!(verdict_of(&permitted, stamp), [Verdict::Met, Verdict::Met]);
    // Trees absent, no rule of clause 4.25 supplies another condition's, so the condition is named,
    // its checks have no path, and no certificate is the authority's to judge the names on.
    let unprocessed = judged(
        &[rule(vec![
            requirement,
            names(0, tlv(0x82, b"example.invalid")),
        ])],
        &signed,
        &facts,
    );
    assert_eq!(
        verdict_of(&unprocessed, stamp),
        [
            Verdict::NotEvaluated,
            Verdict::NotEvaluated,
            Verdict::NotEvaluated,
            Verdict::NotEvaluated
        ],
        "{unprocessed:?}"
    );
}

/// Clause 4.23.3.2's `sigCertIssuedByCAKeepsExpiredRevokedCertsInfo [1] Duration` on the signing
/// certificate's revocation trust is the period the signer's issuer must keep revocation notices
/// for, answered by RFC 6960 section 4.4.4's archive cutoff in an authorised OCSP response (ADR
/// 2785): the minted CA's responder states ten years, which exceeds five and does not exceed ten.
#[test]
fn the_signing_certificates_retention_is_read_and_answered_by_an_archive_cutoff() {
    use crate::policy_rules::certification_path::tests::{cms, hex};
    use crate::policy_rules::revocation_checks::retention_tests::{AT, fixtures};
    let (ca, leaf, ocsp) = (
        hex(fixtures::CA),
        hex(fixtures::SIGNER),
        hex(fixtures::OCSP_TEN_YEARS),
    );
    let signed = cms(&leaf, &ca);
    let material = crate::revocation::Material::read(&[], &[&ocsp]);
    let facts = facts(None).validated_at(AT).with_material(&material);
    let rule = |bound: &str| {
        let point = seq(&[seq(&[seq(std::slice::from_ref(&ca))])]);
        let trust = seq(&[
            seq(&[enumeration(4), enumeration(4)]),
            tagged(1, &tlv(0x13, bound.as_bytes())),
        ]);
        basic(
            6,
            &seq(&[seq(&[seq(&[point]), trust]), enumeration(1)]),
            None,
        )
    };
    let kept =
        |c: &policy_rules::Constraint| matches!(c, policy_rules::Constraint::Retention { .. });
    assert_eq!(
        verdict_of(&judged(&[rule("P5Y")], &signed, &facts), kept),
        [Verdict::Met]
    );
    assert_eq!(
        verdict_of(&judged(&[rule("P10Y")], &signed, &facts), kept),
        [Verdict::Broken],
        "a retention of exactly ten years does not exceed ten years"
    );
}

/// Clause 4.26.2's `AttributeSetConstraints` with `howCertAttribute` `how` and, where given, an
/// `AttributeConstraints` naming `identifier` with `values` value constraints.
fn attribute_set(how: u8, identifier: Option<&[u8]>, values: usize) -> Vec<u8> {
    let mut members = vec![enumeration(how)];
    let mut parts = Vec::new();
    if let Some(identifier) = identifier {
        parts.push(tagged(0, &oid(identifier)));
    }
    if values > 0 {
        parts.push(tagged(1, &seq(&vec![seq(&[oid(&[0x2A, 0x03])]); values])));
    }
    if !parts.is_empty() {
        members.push(tagged(2, &seq(&parts)));
    }
    seq(&members)
}

#[test]
fn a_signer_attribute_set_is_judged_on_the_attributes_the_signature_carries() {
    use crate::policy_rules::signer_attributes::Check;
    use crate::policy_rules::signer_attributes::tests::{ROLE, carrying, v2};
    // Clause 4.26 item 4: `certifiedAttribtes` (1) and the role identified, so a claimed role is
    // below the level and the certified one the policy mandates is missing.
    let rule = basic(
        8,
        &seq(&[
            tlv(BOOLEAN, &[0x00]),
            seq(&[attribute_set(1, Some(ROLE), 0)]),
        ]),
        None,
    );
    let kinds = |found: &[Finding]| -> Vec<(Verdict, bool)> {
        found
            .iter()
            .filter_map(|finding| match &finding.constraint {
                policy_rules::Constraint::SignerAttribute(Check::Level { .. }) => {
                    Some((finding.verdict, true))
                }
                policy_rules::Constraint::SignerAttribute(Check::MustBePresent { .. }) => {
                    Some((finding.verdict, false))
                }
                _ => None,
            })
            .collect()
    };
    let claimed = v2(&[ROLE], 0, 0);
    let found = judged(
        std::slice::from_ref(&rule),
        &carrying(cms::ID_AA_ETS_SIGNER_ATTR_V2, &claimed),
        &facts(None),
    );
    assert_eq!(
        kinds(&found),
        [(Verdict::Broken, true), (Verdict::Broken, false)]
    );
    let sentence = found
        .iter()
        .find(|finding| {
            matches!(
                finding.constraint,
                policy_rules::Constraint::SignerAttribute(Check::Level { .. })
            )
        })
        .map_or_default(ToString::to_string);
    assert!(
        sentence.contains("a claimed attribute") && sentence.contains("certified"),
        "{sentence}"
    );
    let certified = v2(&[], 1, 0);
    let found = judged(
        &[rule],
        &carrying(cms::ID_AA_ETS_SIGNER_ATTR_V2, &certified),
        &facts(None),
    );
    assert_eq!(
        kinds(&found),
        [(Verdict::Met, true), (Verdict::NotEvaluated, false)]
    );
}

#[test]
fn a_value_constraint_without_an_identifier_or_an_unknown_level_is_refused() {
    // TS 119 172-2 clause 4.26.1, which clause 4.26.1 here adopts: no value component without the
    // identifier; and `HowCertAttribute` has four values.
    for (set, member) in [
        (
            attribute_set(0, None, 1),
            "AttributeConstraints.attributeIdMustBePresent",
        ),
        (
            attribute_set(4, None, 0),
            "AttributeSetConstraints.howCertAttribute",
        ),
    ] {
        let rule = basic(8, &seq(&[tlv(BOOLEAN, &[0x00]), seq(&[set])]), None);
        assert_eq!(
            PolicyDocument::parse(&document(&[rule])),
            Err(PolicyDocumentError::ComponentMalformed(member))
        );
    }
}

#[test]
fn a_sets_revocation_trust_is_read_whole_and_its_retention_named() {
    use crate::policy_rules::revocation_checks::{Check, Requirement};
    use crate::policy_rules::signer_attributes::tests::{carrying, v2};
    // Clause 4.26.2's `attrRevReq [1] CertificateRevTrust`, clause 4.23.3.2's syntax: clause
    // 4.23.2's `ocspCheck` (1) on end certificates and `noCheck` (4) on CA certificates, and the
    // retention of item 2, which clause 4.23.3.1 defines for the signing certificate alone (ADRs
    // 2785, 2890).
    let revocation_trust = |retention: bool| {
        let mut members = vec![seq(&[enumeration(1), enumeration(4)])];
        if retention {
            members.push(tagged(1, &tlv(PRINTABLE_STRING, b"P10Y")));
        }
        tagged(1, &seq(&members))
    };
    let rule = |retention: bool| {
        basic(
            8,
            &seq(&[
                tlv(BOOLEAN, &[0x00]),
                seq(&[seq(&[enumeration(1), revocation_trust(retention)])]),
            ]),
            None,
        )
    };
    let octets = document(&[rule(false)]);
    let parsed = PolicyDocument::parse(&octets).expect("a clause 4 document");
    let sets = parsed.rules.iter().find_map(|scoped| match &scoped.rule {
        PolicyRule::Basic(BasicRule::SignerAttributes { sets, .. }) => Some(sets),
        _ => None,
    });
    assert_eq!(
        sets.and_then(|sets| sets.first())
            .map(|set| set.revocation.clone()),
        Some(Some(Requirement {
            end_entity: Check::Ocsp,
            authorities: Check::NoCheck,
            freshness: None,
            retention: None,
        }))
    );
    let attributes = v2(&[], 1, 0);
    let signed = carrying(cms::ID_AA_ETS_SIGNER_ATTR_V2, &attributes);
    let retention = |found: &[Finding]| {
        verdict_of(found, |c| {
            matches!(c, policy_rules::Constraint::ConditionMember { member, .. }
                if *member == revocation_checks::RETENTION)
        })
    };
    assert_eq!(
        retention(&judged(&[rule(true)], &signed, &facts(None))),
        [Verdict::NotEvaluated]
    );
    assert_eq!(
        retention(&judged(&[rule(false)], &signed, &facts(None))),
        [] as [Verdict; 0]
    );
}

#[test]
fn an_attribute_authority_is_held_to_the_suites_usage_for_attribute_certificates() {
    use crate::attribute_certificate::tests::fixtures::AA;
    use crate::policy_rules::certification_path::tests::{hex, value};
    use crate::policy_rules::signer_attributes::tests::{carrying, v2};
    use crate::policy_rules::tests::ECDSA_SHA256;
    // TS 119 172-2 clause 4.29.1's usage for algorithms "used for generating attribute
    // certificates", read by TS 119 172-3 clause 4.29 (ADR 2891): the fixture authority signs
    // with `ecdsa-with-SHA256` under a P-256 key, 256 bits.
    let authority = hex(AA);
    let suites = |entries: &[Vec<u8>]| basic(11, &seq(entries), None);
    let verdicts = |entries: &[Vec<u8>], certified: usize| {
        let attributes = v2(&[], certified, 0);
        let mut signed = carrying(cms::ID_AA_ETS_SIGNER_ATTR_V2, &attributes);
        signed.certificates.push(value(&authority));
        component_verdicts(&judged(&[suites(entries)], &signed, &facts(None)), |c| {
            matches!(
                c,
                Constraint::SuiteAlgorithm {
                    usage: Usage::AttributeCertificate(_),
                    ..
                }
            )
        })
    };
    assert_eq!(
        verdicts(&[suite(ECDSA_SHA256, &[AA_CERT_USAGE], Some(256), None)], 1),
        [Verdict::Met]
    );
    assert_eq!(
        verdicts(&[suite(ECDSA_SHA256, &[AA_CERT_USAGE], Some(384), None)], 1),
        [Verdict::Broken]
    );
    // Listed only for the signature, so not for attribute certificates.
    assert_eq!(
        verdicts(
            &[
                suite(SHA256_RSA, &[AA_CERT_USAGE], None, None),
                suite(ECDSA_SHA256, &[SIGNATURE_USAGE], None, None),
            ],
            1
        ),
        [Verdict::Broken]
    );
    // No attribute certificate: nothing for the usage to constrain.
    assert_eq!(
        verdicts(&[suite(ECDSA_SHA256, &[AA_CERT_USAGE], None, None)], 0),
        [Verdict::Met]
    );
    // A list whose entries name other usages only says nothing of attribute certificates.
    assert_eq!(
        verdicts(&[suite(ECDSA_SHA256, &[SIGNATURE_USAGE], None, None)], 1),
        [] as [Verdict; 0]
    );
    // The usage is no longer among those named and not evaluated.
    let attributes = v2(&[], 1, 0);
    let signed = carrying(cms::ID_AA_ETS_SIGNER_ATTR_V2, &attributes);
    let found = judged(
        &[suites(&[suite(ECDSA_SHA256, &[AA_CERT_USAGE], None, None)])],
        &signed,
        &facts(None),
    );
    assert_eq!(
        component_verdicts(&found, |c| matches!(c, Constraint::SuiteUsage(_))),
        [] as [Verdict; 0]
    );
}

#[test]
fn a_time_stamping_authority_is_held_to_the_suites_usage_for_time_stamp_tokens() {
    use crate::policy_rules::certification_path::tests::hex;
    use crate::policy_rules::revocation_checks::tests::fixtures as minted;
    use crate::policy_rules::tests::RSA_ENCRYPTION;
    // TS 119 172-2 clause 4.29.1's usage for algorithms "used for generating time-stamp tokens",
    // read by TS 119 172-3 clause 4.29 (ADR 2894). The minted token states `id-sha256` as its
    // digest algorithm and `rsaEncryption` as its signature algorithm, and its authority's key is
    // RSA 2048, the key that verifies it.
    let token = hex(minted::TOKEN);
    let bytes = cms::fixtures::detached_with_signature_timestamp(&[0x00; 32], &token);
    let stamped = cms::signed_data(&bytes).expect("a SignedData");
    let suites = |entries: &[Vec<u8>]| basic(11, &seq(entries), None);
    let verdicts = |entries: &[Vec<u8>], signed: &SignedData<'_>| {
        component_verdicts(&judged(&[suites(entries)], signed, &facts(None)), |c| {
            matches!(
                c,
                Constraint::SuiteAlgorithm {
                    usage: Usage::TimestampToken,
                    ..
                }
            )
        })
    };
    let digest = suite(SHA256, &[TSTK_USAGE], None, None);
    assert_eq!(
        verdicts(
            &[
                digest.clone(),
                suite(RSA_ENCRYPTION, &[TSTK_USAGE], Some(2048), None)
            ],
            &stamped
        ),
        [Verdict::Met, Verdict::Met]
    );
    assert_eq!(
        verdicts(
            &[
                digest.clone(),
                suite(RSA_ENCRYPTION, &[TSTK_USAGE], Some(3072), None)
            ],
            &stamped
        ),
        [Verdict::Met, Verdict::Broken],
        "a 3072-bit minimum the 2048-bit authority key is under"
    );
    // The authority's certificate is signed under SHA-256 with RSA; that is its issuer's
    // algorithm, not the one the authority made the token with.
    assert_eq!(
        verdicts(
            &[
                digest.clone(),
                suite(SHA256_RSA, &[TSTK_USAGE], Some(2048), None)
            ],
            &stamped
        ),
        [Verdict::Met, Verdict::Broken]
    );
    // Listed only for the signature, so not for time-stamp tokens.
    assert_eq!(
        verdicts(
            &[
                digest.clone(),
                suite(RSA_ENCRYPTION, &[SIGNATURE_USAGE], None, None)
            ],
            &stamped
        ),
        [Verdict::Met, Verdict::Broken]
    );
    // No token: said only where an entry names the usage outright.
    assert_eq!(
        verdicts(std::slice::from_ref(&digest), &default_cms()),
        [Verdict::Met]
    );
    // A list whose entries name other usages only says nothing of time-stamp tokens.
    assert_eq!(
        verdicts(&[suite(SHA256, &[SIGNATURE_USAGE], None, None)], &stamped),
        [] as [Verdict; 0]
    );
    // The usage is no longer among those named and not evaluated.
    let found = judged(&[suites(&[digest])], &stamped, &facts(None));
    assert_eq!(
        component_verdicts(&found, |c| matches!(c, Constraint::SuiteUsage(_))),
        [] as [Verdict; 0]
    );
}
