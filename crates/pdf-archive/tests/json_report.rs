//! The JSON report says what the text report says, and a tolerance never softens a verdict.
//!
//! Two claims (ADRs 7509 and 7510). **The two forms agree**: every judgement the JSON carries is
//! one the text names in the same section with the same words, so a program reading one and a
//! person reading the other are told the same thing. And **a failure the ecosystem tolerates is
//! still a failure**: the owner's amended `doc/questions/A2355` keeps `Outcome::Failed` strict, so
//! a report whose every failure is tolerated still answers `Verdict::Fails`.
//!
//! The JSON is parsed by `serde_json`, a reader independent of the writer in `src/json.rs`.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture or a report that cannot be read must fail loudly"
)]

use std::fmt::Write as _;

use pdf_archive::json::{SCHEMA, TOLERANCE_IS};
use pdf_archive::tolerance::{ECDSA_SIGNER, RSASSA_PSS_SIGNER};
use pdf_archive::{
    Findings, Judgement, Level, Named, Outcome, Report, Target, Verdict, Where, check,
};
use pdf_syntax::{Document, ObjectId};
use serde_json::Value;

/// Wraps a body of numbered objects in a header, a cross-reference table and a trailer.
fn assemble(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A one-page document that claims nothing and fails a good deal, which is what makes its
/// report exercise every section the text has.
fn one_page() -> Document {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
                /Contents 4 0 R >>\nendobj\n\
                4 0 obj\n<< /Length 18 >>\nstream\n0 0 1 rg 0 0 9 9 re f\nendstream\nendobj\n";
    Document::open(assemble(body)).expect("the fixture is a valid PDF")
}

fn member<'a>(value: &'a Value, name: &str) -> &'a Value {
    value
        .get(name)
        .unwrap_or_else(|| panic!("the report has no member {name:?}"))
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    member(value, name)
        .as_str()
        .unwrap_or_else(|| panic!("{name:?} is not a string"))
}

fn count(value: &Value, name: &str) -> u64 {
    member(value, name)
        .as_u64()
        .unwrap_or_else(|| panic!("{name:?} is not a count"))
}

fn items<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    member(value, name)
        .as_array()
        .unwrap_or_else(|| panic!("{name:?} is not an array"))
}

/// Holds `report`'s JSON to its text, section by section, and returns the parsed JSON.
fn agree(report: &Report) -> Value {
    let said = report.render();
    let json: Value = serde_json::from_str(&report.to_json()).expect("the report is JSON");
    assert_eq!(text(&json, "schema"), SCHEMA);
    let verdict = text(&json, "verdict");
    let mut lines = said.lines();
    assert_eq!(
        lines.next(),
        Some(format!("{}: {}", text(&json, "target"), verdict.replace('-', " ")).as_str())
    );
    assert_eq!(
        lines.next(),
        Some(
            format!(
                "  {} of {} requirements about this file checked",
                count(&json, "checked"),
                count(&json, "about_the_file")
            )
            .as_str()
        )
    );
    let judgements = items(&json, "judgements");
    assert_eq!(
        judgements
            .iter()
            .map(|judgement| text(judgement, "id"))
            .collect::<Vec<_>>(),
        report
            .judgements
            .iter()
            .map(|judgement| judgement.id)
            .collect::<Vec<_>>(),
        "every judgement, in table order"
    );
    let (mut failed, mut unchecked, mut processor) = (0_usize, 0_usize, 0_usize);
    for judgement in judgements {
        let (id, citation) = (text(judgement, "id"), text(judgement, "citation"));
        let headline = format!("  {id} ({citation}) — {}", text(judgement, "asks"));
        let places = items(judgement, "places");
        match text(judgement, "outcome") {
            "failed" => {
                failed = failed.saturating_add(1);
                assert!(said.contains(&headline), "{id} is not listed as failed");
                let total = count(judgement, "total");
                assert!(total >= u64::try_from(places.len()).expect("a count"));
                for place in places {
                    assert!(said.contains(&format!(": {}\n", text(place, "what"))));
                    let tolerance = member(place, "tolerated");
                    if tolerance.is_null() {
                        continue;
                    }
                    assert_eq!(text(tolerance, "is"), TOLERANCE_IS);
                    assert!(said.contains(&format!(
                        "tolerated elsewhere ({TOLERANCE_IS}, {}): {}\n",
                        text(tolerance, "argued_in"),
                        text(tolerance, "tolerated")
                    )));
                    for evidence in items(tolerance, "evidence") {
                        assert!(said.contains(&format!("          {}\n", text(evidence, "says"))));
                    }
                }
            }
            "unchecked" => {
                unchecked = unchecked.saturating_add(1);
                assert_eq!(places, &[] as &[Value]);
                assert!(said.contains(&format!(
                    "  {id} ({citation}) — {}\n",
                    text(judgement, "reason")
                )));
            }
            "outside-validation" => {
                assert!(said.contains(&format!("  {id} — {}\n", text(judgement, "reason"))));
            }
            "processor" => processor = processor.saturating_add(1),
            "met" => {
                assert_eq!(places, &[] as &[Value]);
                assert!(!said.contains(&headline), "{id} met, and listed as failed");
            }
            other => panic!("{id}: an outcome the schema does not name, {other:?}"),
        }
    }
    assert_eq!(failed, report.failures().count());
    assert_eq!(verdict == "does-not-conform", failed > 0);
    assert!(said.contains(&format!("\nnot checked ({unchecked}):\n")));
    if processor > 0 {
        assert!(said.contains(&format!("  {processor} further requirements bind")));
    }
    json
}

/// Every target's report over one document, in both forms.
#[test]
fn the_json_and_the_text_report_agree_for_every_target() {
    let document = one_page();
    for target in Target::ALL {
        let report = check(&document, target);
        assert!(report.failures().count() > 0, "{target}: the fixture fails");
        agree(&report);
    }
}

/// One failed judgement under `id`, with the places `record` puts there.
fn failed_row(id: &'static str, record: impl FnOnce(&mut Findings)) -> Judgement {
    let mut findings = Findings::default();
    record(&mut findings);
    Judgement {
        id,
        citation: "ISO 19005-2 Annex B.1".to_owned(),
        asks: "The signature value shall be a PKCS#7 object.",
        amended_by: None,
        clarified_by: None,
        outcome: Outcome::Failed {
            places: findings.kept().to_vec(),
            total: findings.seen(),
        },
        named: findings.named().clone(),
        withdrawn: 0,
        noted: Vec::new(),
    }
}

fn signature(number: u32) -> Where {
    Where::object(ObjectId {
        number,
        generation: 0,
    })
    .named("Contents")
}

/// `doc/questions/A2355`, amended: a report whose every failure the ecosystem tolerates still
/// does not conform, in both forms, and says the tolerance is evidence rather than a reading.
#[test]
fn a_wholly_tolerated_failure_still_fails() {
    let report = Report {
        target: Target::Two(Level::B),
        judgements: vec![failed_row(
            "signatures/signature-object-conforms-to-pkcs7",
            |found| {
                found.record_tolerated(signature(7), "ECDSA encrypts no DigestInfo", ECDSA_SIGNER);
            },
        )],
        cuts: Vec::new(),
    };
    let judgement = report.judgements.first().expect("one row");
    assert!(judgement.tolerated());
    assert_eq!(report.verdict(), Verdict::Fails);
    assert_eq!(report.failures().count(), 1);
    let json = agree(&report);
    assert_eq!(text(&json, "verdict"), "does-not-conform");
    let row = items(&json, "judgements").first().expect("one row");
    assert_eq!(member(row, "tolerated"), &Value::Bool(true));
    let evidence = items(
        member(
            items(row, "places").first().expect("one place"),
            "tolerated",
        ),
        "evidence",
    );
    assert_eq!(
        evidence
            .iter()
            .map(|evidence| text(evidence, "kind"))
            .collect::<Vec<_>>(),
        ["standard", "standard", "validator"]
    );
}

/// ADR 7509: a failure is tolerated as a whole only where every place it found is — one
/// unannotated place, or a list that is a prefix of what was found, and it is not.
#[test]
fn a_failure_is_tolerated_only_where_every_place_is() {
    let mixed = failed_row("signatures/signature-object-conforms-to-pkcs7", |found| {
        found.record_tolerated(signature(7), "RSASSA-PSS", RSASSA_PSS_SIGNER);
        found.record(signature(8), "the value is not readable as ASN.1");
    });
    assert!(!mixed.tolerated());
    let many = failed_row("signatures/signature-object-conforms-to-pkcs7", |found| {
        for number in 1..=40 {
            found.record_tolerated(signature(number), "ECDSA", ECDSA_SIGNER);
        }
    });
    assert!(
        matches!(&many.outcome, Outcome::Failed { places, total } if *total > places.len()),
        "the fixture outruns the bound on kept places"
    );
    assert!(!many.tolerated());
    let met = Judgement {
        id: "a-row-that-was-met",
        outcome: Outcome::Met,
        named: Named::default(),
        ..mixed.clone()
    };
    assert!(!met.tolerated());
    let report = Report {
        target: Target::Two(Level::B),
        judgements: vec![mixed, many, met],
        cuts: Vec::new(),
    };
    let json = agree(&report);
    assert_eq!(
        items(&json, "judgements")
            .iter()
            .map(|row| member(row, "tolerated").clone())
            .collect::<Vec<_>>(),
        [Value::Bool(false), Value::Bool(false), Value::Bool(false)]
    );
}

/// RFC 8259 section 7: a finding's sentence, which may carry a document's own text, is escaped.
#[test]
fn a_finding_with_quotation_marks_and_control_characters_stays_json() {
    let report = Report {
        target: Target::Two(Level::B),
        judgements: vec![failed_row("escaping", |found| {
            found.record(Where::file(), "a \"name\"\\with\ttab\u{1}and\nline");
        })],
        cuts: Vec::new(),
    };
    let json: Value = serde_json::from_str(&report.to_json()).expect("the report is JSON");
    let row = items(&json, "judgements").first().expect("one row");
    let place = items(row, "places").first().expect("one place");
    assert_eq!(text(place, "what"), "a \"name\"\\with\ttab\u{1}and\nline");
}
