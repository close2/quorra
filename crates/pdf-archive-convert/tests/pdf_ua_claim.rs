//! `doc/todo/81`'s gate over the archive conversion: each conversion of a document claiming PDF/UA
//! either keeps the identification and meets the part as `pdf_model::pdfua::check` reads it, or
//! drops the identification and names the loss. A third outcome — a file still claiming a part
//! the conversion did not show it kept — fails. The conversion's half of `pdf-transform`'s
//! `tests/pdf_ua_claim.rs`, over the same fixtures and the same corpus walk (ADR 5725).

#![expect(
    clippy::expect_used,
    clippy::print_stderr,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and the gate \
              prints each operation's verdict"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pdf_archive::{Flavour, Level, Target};
use pdf_archive_convert::{ArchivePlan, Authorisations, Clock, FormAnswers, Rewrite};
use pdf_model::pdfua::{self, Claim, Settlement, Unshown};
use pdf_model::xmp::Xmp;
use pdf_syntax::Document;
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, MemorySinks, Policy, Refusal, Report, Source};

#[path = "../../pdf-transform/tests/pdf_ua_claim/shared.rs"]
mod shared;
use shared::{Marks, Outputs, Part, build, claiming, judge, kept, require_the_sandbox};

/// A two-page document claiming `part`, each page drawing one line inside one `Figure`.
pub(crate) fn drawn(part: Part) -> Vec<u8> {
    build(part, "", "en", "Figure", Marks::Line)
}

/// The archive's four targets, by the name the gate prints; the conversion takes one source.
fn operations() -> Vec<(&'static str, ArchivePlan, bool)> {
    vec![
        ("archive 2b", archive(Target::Two(Level::B)), false),
        ("archive 2u", archive(Target::Two(Level::U)), false),
        ("archive 2a", archive(Target::Two(Level::A)), false),
        ("archive 4", archive(Target::Four(Flavour::Plain)), false),
    ]
}

/// An archival conversion to `target`, authorising nothing.
fn archive(target: Target) -> ArchivePlan {
    ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: Authorisations::default(),
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: FormAnswers::default(),
        derivations: Vec::new(),
        supplies: Vec::new(),
        preservations: Vec::new(),
        annotation_flags: None,
        stopped: pdf_archive_convert::SiteAnswers::default(),
        resolutions: Vec::new(),
        tool_outputs: ToolOutputs::new(),
        external_data: BTreeMap::new(),
        clock: Clock::System,
        source_modified: None,
        envelope: None,
    }
}

/// The plan `operations` lists under `name`.
fn operation(name: &str) -> ArchivePlan {
    operations()
        .into_iter()
        .find(|(operation, ..)| *operation == name)
        .expect("the operation is listed")
        .1
}

/// What one conversion did to one input's claim: `Ok` for each output, or the refusal.
fn run(bytes: &[u8], plan: &ArchivePlan, second: bool) -> Result<(Report, Outputs), Refusal> {
    let sinks = MemorySinks::new();
    let mut sources = vec![Source::new(bytes.to_vec())];
    if second {
        sources.push(Source::new(bytes.to_vec()));
    }
    let borrowed: Vec<&Source> = sources.iter().collect();
    let report = pdf_archive_convert::convert(
        plan,
        &borrowed,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?
    .report;
    Ok((report, sinks.into_outputs()))
}

/// [`run`], with the rewrites the conversion made by the stable words its report names them with,
/// so that the corpus walk can say which inputs kept the claim across which rewrites.
fn run_naming_rewrites(
    bytes: &[u8],
    plan: &ArchivePlan,
    second: bool,
) -> Result<shared::Ran, Refusal> {
    let mut sources = vec![Source::new(bytes.to_vec())];
    if second {
        sources.push(Source::new(bytes.to_vec()));
    }
    let borrowed: Vec<&Source> = sources.iter().collect();
    let sinks = MemorySinks::new();
    let converted = pdf_archive_convert::convert(
        plan,
        &borrowed,
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    let rewrites: BTreeSet<Rewrite> = converted
        .conversion
        .decided
        .iter()
        .filter_map(|decided| decided.decision.rewrite())
        .collect();
    Ok((
        converted.report,
        sinks.into_outputs(),
        rewrites.into_iter().map(Rewrite::word).collect(),
    ))
}

/// `doc/todo/81` section 3's gate over both parts' fixtures, through the conversion. The archive
/// meets a page of text in an unembedded font with a substitute face, and a page of line art with
/// nothing to embed: both inputs are converted to each target.
#[test]
fn every_conversion_keeps_the_claim_and_the_part_or_names_the_loss() {
    let mut failures = Vec::new();
    let mut verdicts = Vec::new();
    for part in [Part::One, Part::Two] {
        for (operation, plan, second) in operations() {
            for (described, input) in [
                (format!("{operation} of a line"), drawn(part)),
                (operation.to_owned(), claiming(part, "")),
            ] {
                let read = Document::open(input.clone()).expect("the fixture opens");
                let claim = Claim::of(&read).expect("the fixture claims a part");
                assert_eq!(
                    pdfua::check(&read, &claim),
                    Vec::new(),
                    "the input meets its part"
                );
                match run(&input, &plan, second) {
                    Ok((report, outputs)) => {
                        // A plan that declines by name writes no file, and so no claim either.
                        if outputs.is_empty() {
                            assert!(
                                !report.refused.is_empty(),
                                "{described}: wrote nothing and refused nothing"
                            );
                            for declined in &report.refused {
                                verdicts.push(format!(
                                    "{described}: declined: {}: {}",
                                    declined.subject, declined.detail
                                ));
                            }
                        }
                        for (name, bytes) in outputs {
                            match judge(&described, &report, &name, &bytes) {
                                Ok(verdict) => verdicts.push(verdict),
                                Err(failure) => failures.push(failure),
                            }
                        }
                    }
                    // A refusal writes no file, so it writes no claim either.
                    Err(refusal) => verdicts.push(format!("{described}: refused: {refusal}")),
                }
            }
        }
    }
    for verdict in &verdicts {
        eprintln!("{verdict}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The line-art fixture asks each target for its identification, an output intent for its
/// `DeviceGray` and, at PDF/A-2, the extension schema describing `pdfuaid` (ISO 19005-2 section
/// 6.6.2.3.2); none of them reads what ISO 14289 reads.
#[test]
fn an_archive_whose_every_rewrite_is_neutral_keeps_the_claim() {
    for (part, targets) in [
        (Part::One, vec!["archive 2b", "archive 2u", "archive 2a"]),
        (Part::Two, vec!["archive 4"]),
    ] {
        let input = drawn(part);
        for name in targets {
            let (report, outputs) = run(&input, &operation(name), false).expect("it runs");
            assert_eq!(outputs.len(), 1, "{name}: {:?}", report.refused);
            if let Some(directory) = std::env::var_os("PDF_UA_ARCHIVE_ARTIFACTS") {
                let path = Path::new(&directory).join(format!("line-{name}.pdf"));
                std::fs::write(path, &outputs[0].1).expect("the artifact is written");
            }
            let output = kept(&report, &outputs[0].1);
            let packet = Xmp::document(&output)
                .expect("a packet")
                .expect("a readable packet");
            assert!(
                packet
                    .text("http://www.aiim.org/pdfa/ns/id/", "part")
                    .is_some(),
                "{name}: the conversion states its own identification beside the claim"
            );
        }
    }
}

/// 2505-P09's second half: the claim is never carried into an output that does not meet the part.
/// The line-art fixture with `/DisplayDocTitle` stated as `null`, which ISO 32000-2 §7.3.9 makes
/// the entry absent, fails part 1 section 7.1; the archive's rewrites are neutral to the part, so
/// the output would fail it the same way, and the claim goes with the reason named.
#[test]
fn an_archive_of_a_document_that_does_not_meet_its_part_takes_the_claim() {
    let input = String::from_utf8(drawn(Part::One))
        .expect("the fixture is text")
        .replacen("/DisplayDocTitle true", "/DisplayDocTitle null", 1)
        .into_bytes();
    let read = Document::open(input.clone()).expect("it opens");
    let claim = Claim::of(&read).expect("it claims part 1");
    assert_ne!(pdfua::check(&read, &claim), Vec::new());
    let (report, outputs) = run(&input, &operation("archive 2b"), false).expect("it runs");
    assert_eq!(outputs.len(), 1, "{:?}", report.refused);
    let output = Document::open(outputs[0].1.clone()).expect("it opens");
    assert_eq!(Claim::of(&output), None);
    let Settlement::Removed { because, .. } = &report.accessibility[0].settlement else {
        panic!("{:?}", report.accessibility);
    };
    let [Unshown::PartNotMet(shortfall)] = because.as_slice() else {
        panic!("{because:?}");
    };
    assert_eq!(shortfall.unmet(), pdfua::check(&read, &claim).as_slice());
    assert_eq!(
        shortfall.tolerated(),
        None,
        "a missing /DisplayDocTitle is argued no tolerance"
    );
    let json = report.to_json().render();
    assert!(json.contains("\"tolerated\": null"), "{json}");
}

/// ADR 8781, from the Reuse working group's conclusion on `pdf-association/pdf-issues` #873: a part
/// 1 document whose lines sit directly in `Caption`s or `BlockQuote`s breaches no requirement a
/// validator reports, ISO 32000-1 14.8.4.2 notwithstanding, so the archive keeps the claim over
/// either. A `Div` holding the same lines is still a breach and takes it.
#[test]
fn an_archive_keeps_the_claim_over_a_caption_or_a_blockquote_holding_lines() {
    for element in ["Caption", "BlockQuote"] {
        let input = build(Part::One, "", "en", element, Marks::Line);
        let read = Document::open(input.clone()).expect("it opens");
        let claim = Claim::of(&read).expect("it claims part 1");
        assert_eq!(pdfua::check(&read, &claim), Vec::new(), "{element}");
        let (report, outputs) = run(&input, &operation("archive 2b"), false).expect("it runs");
        assert_eq!(outputs.len(), 1, "{element}: {:?}", report.refused);
        kept(&report, &outputs[0].1);
    }
    let input = build(Part::One, "", "en", "Div", Marks::Line);
    let read = Document::open(input.clone()).expect("it opens");
    let claim = Claim::of(&read).expect("it claims part 1");
    assert_ne!(pdfua::check(&read, &claim), Vec::new());
    let (report, outputs) = run(&input, &operation("archive 2b"), false).expect("it runs");
    assert_eq!(outputs.len(), 1, "{:?}", report.refused);
    let output = Document::open(outputs[0].1.clone()).expect("it opens");
    assert_eq!(Claim::of(&output), None);
}

/// ISO 14289-1 section 6.1: a part 1 file's version "may be any value from 1.0 to 1.7", and
/// ISO 19005-4 asks for a PDF 2.0 header, so PDF/A-4 takes a part 1 claim with it, named.
#[test]
fn an_archive_to_pdf_a_4_takes_a_part_one_claim() {
    let (report, outputs) =
        run(&drawn(Part::One), &operation("archive 4"), false).expect("it runs");
    assert_eq!(outputs.len(), 1, "{:?}", report.refused);
    let output = Document::open(outputs[0].1.clone()).expect("it opens");
    assert_eq!(Claim::of(&output), None);
    let Settlement::Removed { because, .. } = &report.accessibility[0].settlement else {
        panic!("{:?}", report.accessibility);
    };
    assert!(
        because.iter().any(|reason| matches!(
            reason,
            Unshown::ArchivalRewrite {
                rewrite: "file-header",
                ..
            }
        )),
        "{because:?}"
    );
}

/// The mirror at part 2: ISO/TS 32005 5.1, which ISO 14289-2 section 6.2 requires, has a
/// conforming file versioned as PDF 2.0 in its header or its catalog, and PDF/A-2 writes the
/// source's 2.0 as 1.7 (`doc/adr/4774`), so the claim goes, named by the header's rewrite.
#[test]
fn an_archive_to_pdf_a_2_takes_a_part_two_claim() {
    for name in ["archive 2b", "archive 2u"] {
        let (report, outputs) = run(&drawn(Part::Two), &operation(name), false).expect("it runs");
        assert_eq!(outputs.len(), 1, "{name}: {:?}", report.refused);
        assert!(outputs[0].1.starts_with(b"%PDF-1.7"), "{name}");
        let output = Document::open(outputs[0].1.clone()).expect("it opens");
        assert_eq!(Claim::of(&output), None, "{name}");
        let Settlement::Removed { because, .. } = &report.accessibility[0].settlement else {
            panic!("{name}: {:?}", report.accessibility);
        };
        assert!(
            because.iter().any(|reason| matches!(
                reason,
                Unshown::ArchivalRewrite {
                    rewrite: "file-header",
                    ..
                }
            )),
            "{name}: {because:?}"
        );
    }
}

/// `doc/todo/81` section 4 step 2: the gate over the PDF/UA corpus, through the conversion to each
/// target (`shared::walk`).
#[test]
#[ignore = "needs the PDF/UA samples tools/places.sh names PDF_UA_SAMPLES, and veraPDF on PATH"]
fn every_conversion_over_the_pdf_ua_corpus_keeps_the_claim_or_names_the_loss() {
    require_the_sandbox();
    shared::walk(&operations(), run_naming_rewrites, false, None);
}
