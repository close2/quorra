//! `archive`: the PDF/A converter, held to the requirements it claims to meet.
//!
//! # The fixture is built here, and that is the point
//!
//! Every test below starts from [`Conforming`], a five-object document this file constructs and
//! `pdf_archive::check` finds conforming to PDF/A-4. **Nothing about it is read off a corpus**:
//! its header, its cross-reference section, its XMP identification packet and its one empty page
//! are written from the clauses, so a test's expected value is derivable from the standard
//! rather than from what some other producer happened to emit. `crates/pdf-archive/tests/corpus.rs`
//! is where the veraPDF corpus is read, and it is read there as a population of witnesses.
//!
//! One violation is then added at a time, so that each test asks one question: does the
//! converter fix *this* requirement, does it say so, and is the file it wrote still everything
//! the source was?
//!
//! # Where the expected values come from
//!
//! ISO 19005-2:2011 and ISO 19005-4:2020 are licensed to a single reader, so this file cites
//! their clauses and does not quote them; ISO 32000-2 is quoted where a rule turns on its words.
//! A section sign marks a clause of ISO 32000-2 and nothing else.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a fixture that cannot be built, and a requirement the converter was \
              expected to decide about and did not, must both fail loudly"
)]

use std::collections::BTreeSet;
use std::fmt::Write as _;

#[path = "../../../tools/conformance/test-support/scratch_dir.rs"]
mod scratch_dir;
use scratch_dir::ScratchDir;

#[path = "archive/shared.rs"]
mod shared;
use shared::{
    Conforming, PRESS, Packet, a_derive_configuration, a_document_whose_stream_names_a_url,
    a_part_four_document_with_an_attachment, a_resolve_configuration, a_stand_in_converter, holds,
    identification, paints_in_device_cmyk, plan_from, stream,
};

use pdf_archive::{Flavour, Level, Outcome, Target, Verdict};
use pdf_archive_convert::{
    ArchivePlan, Authorisations, Because, Converted, Decision, Fitting, FormAnswers, Loss, Losses,
    Rewrite,
};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Limits};
use pdf_transform::tool::ToolOutputs;
use pdf_transform::{Budget, Exit, MemorySinks, Policy, Source};

/// §7.4.4.2's LZW encoding of `data`, using literal codes only.
///
/// > Data encoded using the LZW compression method shall consist of a sequence of codes that are
/// > 9 to 12 bits long. Each code shall represent a single character of input data (0 -255), a
/// > clear-table marker (256), an EOD marker (257), or a table entry representing a
/// > multiple-character sequence that has been encountered previously in the input (258 or
/// > greater).
///
/// So a clear-table marker, one nine-bit code per byte, and an EOD marker is a valid encoding of
/// any input — it simply exploits none of the compression. It stays nine bits wide for as long
/// as the decoder's next table entry is below 511, which §7.4.4.3's `EarlyChange` default makes
/// the threshold, so this refuses anything long enough to reach it rather than widening codes it
/// would then have to test.
fn lzw_literals(data: &[u8]) -> Vec<u8> {
    assert!(
        data.len() < 200,
        "a literal-code encoding stays nine bits wide only while the decoder's next entry is \
         below §7.4.4.3's early-change threshold"
    );
    let mut bits = String::new();
    let mut push = |code: u16| {
        for shift in (0..9).rev() {
            bits.push(if code >> shift & 1 == 1 { '1' } else { '0' });
        }
    };
    push(256);
    for byte in data {
        push(u16::from(*byte));
    }
    push(257);
    while !bits.len().is_multiple_of(8) {
        bits.push('0');
    }
    bits.as_bytes()
        .chunks(8)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0_u8, |value, bit| (value << 1) | u8::from(*bit == b'1'))
        })
        .collect()
}

/// Converts `bytes` to `target`, answering the report and the output where one was written.
fn convert(
    bytes: &[u8],
    target: Target,
    authorised: Authorisations,
) -> (Converted, Option<Vec<u8>>) {
    convert_at(
        bytes,
        target,
        authorised,
        pdf_archive_convert::Clock::System,
    )
}

/// [`convert`], its recorded actions stated at `clock`'s instant.
fn convert_at(
    bytes: &[u8],
    target: Target,
    authorised: Authorisations,
    clock: pdf_archive_convert::Clock,
) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &ArchivePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            target,
            authorised,
            profile: None,
            press: None,
            substitute_fonts: true,
            supplied_fonts: std::collections::BTreeMap::new(),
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
            external_data: std::collections::BTreeMap::new(),
            clock,
            source_modified: None,
            envelope: None,
        },
        &[&Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, output)
}

/// The same, to PDF/A-4 with nothing authorised.
fn to_part_four(bytes: &[u8]) -> (Converted, Option<Vec<u8>>) {
    convert(
        bytes,
        Target::Four(Flavour::Plain),
        Authorisations::default(),
    )
}

/// The conversion's own report, which every test reads.
fn conversion(report: &Converted) -> &pdf_archive_convert::Conversion {
    &report.conversion
}

/// The decision taken about one requirement.
fn decision(report: &Converted, requirement: &str) -> Decision {
    conversion(report)
        .decided
        .iter()
        .find(|decided| decided.requirement == requirement)
        .unwrap_or_else(|| panic!("{requirement} was not among the requirements that failed"))
        .decision
        .clone()
}

#[test]
fn the_fixture_conforms_to_part_four_before_anything_is_converted() {
    let report = holds(&Conforming::default().build(), Target::Four(Flavour::Plain));
    assert_eq!(
        report.verdict(),
        Verdict::Conforms,
        "the fixture every other test starts from:\n{}",
        report.render()
    );
}

#[test]
fn a_document_that_already_conforms_is_not_rewritten() {
    let (report, output) = to_part_four(&Conforming::default().build());
    let conversion = conversion(&report);
    assert!(
        conversion.decided.is_empty(),
        "nothing failed, so nothing was decided: {:?}",
        conversion.decided
    );
    assert_eq!(report.report.exit(false, false), Exit::Success);
    let output = output.expect("a conforming document still gets a file");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let achieved = conversion
        .achieved
        .as_ref()
        .expect("the output was held to the target");
    assert!(achieved.conforms, "and the report says so");
    assert_eq!(achieved.still_failing, [] as [&str; 0]);
}

#[test]
fn the_same_input_twice_produces_identical_bytes() {
    // RFC 0002 section 9: "the same inputs produce the same bytes, with no flag needed". The
    // conversion reads a path or an environment nowhere. It reads a *clock* in exactly one
    // place — the `stEvt:when` of the `xmpMM:History` entry ISO 19005-2 section 6.6.6 asks of a
    // recorded action, which is a fact about when the action happened and cannot be anything
    // else — so this fixture is one no action is recorded for, and
    // `a_device_cmyk_page_under_part_two_gets_the_devicen_default` is where that entry is
    // checked instead.
    let source = Conforming {
        catalog: "/Requirements [<< /Type /Requirement /S /EnableJavaScripts >>]".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (_, first) = to_part_four(&source);
    let (_, second) = to_part_four(&source);
    assert_eq!(first, second, "the same document converted twice");
    assert!(first.is_some(), "and it was converted");
}

#[test]
fn a_limit_only_the_trailer_is_past_is_met_by_the_trailer_written() {
    // ISO 19005-2 section 6.1.13 bounds every integer of the file at 2147483647, and
    // the output's trailer is this writer's: ISO 32000-2 Table 15's entries and no private one.
    let bytes = Conforming::part_two().build();
    let at = bytes
        .windows(9)
        .rposition(|window| window == b"trailer\n<")
        .expect("the fixture writes a classic trailer")
        + b"trailer\n<<".len();
    let mut source = bytes[..at].to_vec();
    source.extend_from_slice(b" /Private 4294967296");
    source.extend_from_slice(&bytes[at..]);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(&report, "implementation-limits/integer-values"),
        Decision::Mechanical(Rewrite::WholeFileRewritten)
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_requirements_dictionary_is_removed_and_the_removal_is_reported() {
    // ISO 19005-4 section 6.12 forbids the catalog's Requirements key outright.
    let source = Conforming {
        catalog: "/Requirements [<< /Type /Requirement /S /EnableJavaScripts >>]".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "document-requirements/no-requirements-dictionary"),
        Decision::Mechanical(Rewrite::RequirementsDictionary)
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        !String::from_utf8_lossy(&output).contains("Requirements"),
        "the key is gone from the file, not only from the verdict"
    );
}

#[test]
fn a_pages_presentation_steps_are_removed() {
    // ISO 19005-4 section 6.11.
    let source = Conforming {
        page: "/PresSteps << /Type /NavNode >>".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "alternate-presentations/no-presentation-steps"),
        Decision::Mechanical(Rewrite::PresentationSteps)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
}

#[test]
fn the_name_dictionarys_alternate_presentations_are_removed() {
    // ISO 19005-4 section 6.11, the other half of the same subclause. The name dictionary is
    // reached through §7.7.2's `/Names`, and this states it *indirectly* on purpose: an
    // indirect one is a separate object, which is the harder of the two paths through the
    // rewriter.
    let source = Conforming {
        catalog: "/Names 6 0 R".to_owned(),
        objects: vec!["<< /AlternatePresentations << >> >>".to_owned()],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(
            &report,
            "alternate-presentations/none-in-the-name-dictionary"
        ),
        Decision::Mechanical(Rewrite::AlternatePresentations)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
}

#[test]
fn an_lzw_stream_becomes_flate_and_its_decoded_bytes_are_unchanged() {
    // ISO 19005-2 section 6.1.7.2 and ISO 19005-4 section 6.1.6.2 forbid the LZWDecode filter.
    // What the rewrite promises is §7.4.4's own claim about the two filters — they "decode data
    // that has been encoded using the LZW or Flate data compression method, respectively" — so
    // the decoded bytes are the test, and the encoded ones are expected to differ.
    let marks = b"0 0 200 200 re W n\n";
    let source = Conforming {
        contents: Some(("/Filter /LZWDecode".to_owned(), lzw_literals(marks))),
        ..Conforming::default()
    }
    .build();
    let before = decoded_contents(&source);
    assert_eq!(
        before, marks,
        "the fixture's own stream decodes to its marks"
    );

    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "file-structure/no-lzw-filter"),
        Decision::Mechanical(Rewrite::FlateInsteadOfLzw)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(
        decoded_contents(&output),
        marks,
        "every mark the producer specified is the same mark"
    );
    assert!(
        String::from_utf8_lossy(&output).contains("FlateDecode"),
        "and the filter it is stated under is the one the clause admits"
    );
}

#[test]
fn a_filter_named_by_its_inline_image_abbreviation_is_named_in_full_and_its_bytes_kept() {
    // ISO 19005-2 section 6.1.7.2 and ISO 19005-4 section 6.1.6.2 admit only the standard
    // filters, and ISO 32000-2 §8.9.7 says Table 92's abbreviations "are valid only in inline
    // images". This reader decodes `AHx` as ASCIIHexDecode wherever it meets it, so the name is
    // written out and the producer's bytes stay as they were (`doc/adr/1952`).
    let marks = b"0 0 200 200 re W n\n";
    let hex: Vec<u8> = marks
        .iter()
        .flat_map(|byte| format!("{byte:02X}").into_bytes())
        .chain(*b">")
        .collect();
    let source = Conforming {
        contents: Some(("/Filter /AHx".to_owned(), hex.clone())),
        ..Conforming::default()
    }
    .build();
    assert_eq!(decoded_contents(&source), marks, "the fixture decodes");
    let row = "file-structure/stream-filters-are-standard";
    assert!(
        holds(&source, Target::Four(Flavour::Plain))
            .failures()
            .any(|failed| failed.id == row),
        "the abbreviation fails the filter rule before anything is converted"
    );

    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::FilterNamesSpelledOut,
            ..
        }
    ));
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(decoded_contents(&output), marks, "the same marks");
    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("/ASCIIHexDecode"), "the name in full");
    assert!(
        text.contains(&*String::from_utf8_lossy(&hex)),
        "and the producer's encoded bytes, not a re-encoding"
    );
}

#[test]
fn a_filter_no_reader_decodes_is_a_loss_nothing_authorised_refuses() {
    // The other half: a name that is no abbreviation names nothing a reader of the standard
    // decodes, so the stream can only be written absent, which is the loss `undecodable-stream`
    // (`doc/adr/2689`, and `archive/undecodable_streams.rs` for the profiles that take it).
    let source = Conforming {
        contents: Some(("/Filter /BrotliDecode".to_owned(), b"xyz".to_vec())),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "file-structure/stream-filters-are-standard"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::UndecodableStream),
            rewrite: Rewrite::UndecodableStreamRemoved,
        }
    );
    assert!(output.is_none(), "and no file is written");
}

/// The first page's content stream, decoded.
fn decoded_contents(bytes: &[u8]) -> Vec<u8> {
    let document =
        Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("the document opens");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("one page");
    let contents = document.get_key(&page.dict, "Contents");
    let stream = contents.as_stream().expect("one content stream");
    document
        .decoded_stream_data(stream)
        .expect("the content stream decodes")
        .to_vec()
}

#[test]
fn the_catalogs_version_is_restated_in_the_shape_part_four_requires() {
    // ISO 19005-4 section 6.1.12 fixes the shape of the catalog's Version: a 2, a full stop and
    // one decimal digit. §7.7.2's Table 28 gives the entry its meaning, "[t]he version of the
    // PDF specification to which this document conforms", so restating it as the header's own
    // version says what the file already asserts.
    let source = Conforming {
        catalog: "/Version /2".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "file-structure/catalog-version-key"),
        Decision::Mechanical(Rewrite::CatalogVersion)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert!(
        String::from_utf8_lossy(&output).contains("/Version /2.0"),
        "the value is three characters, as the clause requires"
    );
}

#[test]
fn a_page_tree_nodes_integer_count_other_than_its_leaves_is_restated_from_them() {
    // ISO 19005-2 and ISO 19005-4 section 5.1, at ISO 32000-2 §7.7.3.2's Table 30 and its NOTE:
    // "A PDF writer shall ensure that the value of the Count key is consistent with the number of
    // entries in the Kids array and its descendants which definitively determines the number of
    // descendant pages." The fixture's root states `0` over its one page, an integer of the same
    // length, so every offset holds; the row fails, and the count written is the one leaf
    // (ADR 2819).
    let sound = b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>";
    for (fixture, target) in [
        (Conforming::part_two(), Target::Two(Level::B)),
        (Conforming::default(), Target::Four(Flavour::Plain)),
    ] {
        let mut source = fixture.build();
        let at = source
            .windows(sound.len())
            .position(|window| window == sound)
            .expect("the fixture's page tree node");
        source[at..at + sound.len()].copy_from_slice(b"<< /Type /Pages /Kids [3 0 R] /Count 0 >>");
        assert_ne!(
            holds(&source, target).verdict(),
            Verdict::Conforms,
            "the source fails the row"
        );
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(
                &report,
                "file-structure/page-tree-node-count-counts-its-leaves"
            ),
            Decision::Mechanical(Rewrite::PageCountRestated)
        );
        let output = output.expect("the document converts");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let catalog = document.catalog().expect("a catalog");
        let root = document.get_key(&catalog, "Pages");
        let count = root.as_dict().map(|node| document.get_key(node, "Count"));
        assert_eq!(count.and_then(|count| count.as_integer()), Some(1));
    }
}

#[test]
fn a_page_object_stating_no_type_page_is_given_it() {
    // ISO 19005-2 and ISO 19005-4 section 5.1, at ISO 32000-2 §7.7.3.3's Table 31: `/Type` is
    // required, and "shall be Page for a page object". The format corpus's
    // `T02-03_001_page-object-no-type` and `_002_page-object-wrong-type` are the two shapes; this
    // reader draws each leaf of the tree as a page, so the page written states what its place in
    // the tree already says. The fixture's entry is blanked or renamed in the same number of bytes,
    // so every offset holds (ADR 5870).
    let sound = b"<< /Type /Page /Parent 2 0 R";
    for broken in [
        &b"<<             /Parent 2 0 R"[..],
        &b"<< /Type /Font /Parent 2 0 R"[..],
    ] {
        for (fixture, target) in [
            (Conforming::part_two(), Target::Two(Level::B)),
            (Conforming::default(), Target::Four(Flavour::Plain)),
        ] {
            let mut source = fixture.build();
            let at = source
                .windows(sound.len())
                .position(|window| window == sound)
                .expect("the fixture's page");
            source[at..at + sound.len()].copy_from_slice(broken);
            assert_ne!(
                holds(&source, target).verdict(),
                Verdict::Conforms,
                "the source fails the row"
            );
            let (report, output) = convert(&source, target, Authorisations::default());
            assert_eq!(
                decision(&report, "file-structure/page-object-states-type-page"),
                Decision::Mechanical(Rewrite::PageTypeStated)
            );
            let output = output.expect("the document converts");
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
            let page = pdf_model::Pages::new(&document)
                .every()
                .into_iter()
                .flatten()
                .next()
                .expect("one page");
            let declared = document.get_key(&page.dict, "Type");
            assert_eq!(
                declared.as_name().map(pdf_syntax::Name::as_bytes),
                Some(&b"Page"[..])
            );
        }
    }
}

#[test]
fn a_page_tree_nodes_count_that_is_no_integer_is_restated_from_its_leaves() {
    // ISO 19005-2 and ISO 19005-4 section 5.1, at ISO 32000-2 §7.7.3.2's Table 30: `/Count` is a
    // required integer, "[t]he number of leaf nodes (page objects) that are descendants of this
    // node within the page tree", and the NOTE puts its consistency on the writer. The fixture's
    // root states a string of the same length as `1`, so every cross-reference offset still holds;
    // its one page is the one leaf, and that is the count written (ADR 2456).
    let sound = b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>";
    for (fixture, target) in [
        (Conforming::part_two(), Target::Two(Level::B)),
        (Conforming::default(), Target::Four(Flavour::Plain)),
    ] {
        let mut source = fixture.build();
        let at = source
            .windows(sound.len())
            .position(|window| window == sound)
            .expect("the fixture's page tree node");
        source[at..at + sound.len()].copy_from_slice(b"<< /Type /Pages /Kids [3 0 R] /Count() >>");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, "file-structure/page-tree-node-count-is-an-integer"),
            Decision::Mechanical(Rewrite::PageCountRestated)
        );
        let output = output.expect("the document converts");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let catalog = document.catalog().expect("a catalog");
        let root = document.get_key(&catalog, "Pages");
        let count = root.as_dict().map(|node| document.get_key(node, "Count"));
        assert_eq!(count.and_then(|count| count.as_integer()), Some(1));
    }
}

#[test]
fn a_header_stating_the_wrong_part_is_rewritten() {
    // ISO 19005-4 section 6.1.2 admits 2.0 to 2.9; a 1.7 header is a failure rather than a
    // curiosity. Raising the version is allowed and lowering it is not — the other half is
    // `a_pdf_two_source_cannot_be_lowered_to_part_two`.
    let source = Conforming {
        header: Some("%PDF-1.7"),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Mechanical(Rewrite::FileHeader)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert!(output.starts_with(b"%PDF-2.0"));
}

#[test]
fn a_header_stating_no_version_is_written_as_the_targets_and_kept_in_the_history() {
    // ISO 32000-2 §7.5.2 makes the header `%PDF-` and one digit either side of a point; this
    // source's has one byte above 7Fh where the `D` belongs (PDFBOX-6040-nodeloop's shape), and no
    // catalog states a `/Version`, so the file names no version at all. The output is a file this
    // program writes, so its header is the target's, and the bytes the producer put there are kept
    // in the output's own `xmpMM:History` and in the report, escaped so they read back byte for
    // byte (`doc/adr/2558`).
    for (target, header) in [
        (Target::Two(Level::B), "%PDF-1.7"),
        (Target::Four(Flavour::Plain), "%PDF-2.0"),
    ] {
        let mut source = Conforming {
            target,
            ..Conforming::default()
        }
        .build();
        let stray: &[u8] = b"%P\xB5F-1.4";
        assert!(source.starts_with(b"%PDF-") && source.get(8) == Some(&b'\n'));
        source.splice(..8, stray.iter().copied());
        assert_eq!(
            Document::open(source.clone())
                .expect("the source opens")
                .version(),
            None,
            "the fixture states no version"
        );
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, "file-structure/file-header"),
            Decision::Mechanical(Rewrite::FileHeader)
        );
        let output = output.unwrap_or_else(|| panic!("the document converts to {target}"));
        assert!(output.starts_with(header.as_bytes()), "{target}");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let recorded = format!(
            "the header {header} written for {target}, because the source's header states no \
             version ISO 32000-2 \u{a7}7.5.2 defines; the source's first line was \"%P\\xB5F-1.4\""
        );
        let held = Document::open(output).expect("the output opens");
        assert!(
            the_packet_of(&held).contains(&recorded),
            "{}",
            the_packet_of(&held)
        );
        assert!(
            conversion(&report)
                .recorded
                .as_deref()
                .is_some_and(|said| said.contains(&recorded)),
            "{:?}",
            conversion(&report).recorded
        );
    }
}

/// The trailer's `/ID` pair a file states, as the two strings' bytes.
fn identifiers_of(document: &Document) -> (Vec<u8>, Vec<u8>) {
    let pair = document
        .trailer()
        .get("ID")
        .and_then(pdf_syntax::object::Object::as_array)
        .expect("the file states an /ID");
    let string = |at: usize| match pair.get(at) {
        Some(pdf_syntax::object::Object::String(bytes)) => bytes.to_vec(),
        other => panic!("/ID element {at} is no string: {other:?}"),
    };
    (string(0), string(1))
}

#[test]
fn a_history_entry_added_moves_the_changing_identifier_of_a_file_written_whole() {
    // ISO 19005-4 section 6.7.4 (and ISO 19005-2 section 6.6.5): where an `xmpMM:History` entry is
    // added to a conforming file, the second string of §14.4's `/ID` is modified. The source is
    // the conforming fixture with a header naming no version, which this conversion records in a
    // history entry of its own (`doc/adr/2558`), and one incremental update (ISO 32000-2 §7.5.6)
    // adding a producer's entry under an unchanged `/ID`, so the source fails the row. The output
    // is one revision written whole: the row has nothing to compare in it, the source's permanent
    // identifier is kept, and the changing one differs from the source's (`doc/adr/5621`).
    const ROW: &str = "metadata/file-identifier-changes-with-history";
    let target = Target::Four(Flavour::Plain);
    let mut source = Conforming {
        target,
        ..Conforming::default()
    }
    .build();
    source.splice(..8, b"%P\xB5F-1.4".iter().copied());
    let previous = {
        let text = String::from_utf8_lossy(&source);
        let at = text.rfind("startxref\n").expect("a startxref") + "startxref\n".len();
        text[at..]
            .lines()
            .next()
            .expect("an offset")
            .trim()
            .to_owned()
    };
    let packet = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" \
         xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\">\n\
         <pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n\
         <xmpMM:History><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
         <stEvt:action>saved</stEvt:action><stEvt:when>2026-12-09T10:00:00Z</stEvt:when>\
         </rdf:li></rdf:Seq></xmpMM:History>\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>";
    let replaced = source.len();
    source.extend_from_slice(
        format!(
            "5 0 obj\n<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\n\
             endstream\nendobj\n",
            packet.len()
        )
        .as_bytes(),
    );
    let section = source.len();
    let identifier = "1D3A4B5C6D7E8F90A1B2C3D4E5F60718";
    source.extend_from_slice(
        format!(
            "xref\n0 1\n0000000000 65535 f \n5 1\n{replaced:010} 00000 n \n\
             trailer\n<< /Size 6 /Root 1 0 R /Prev {previous} \
             /ID [<{identifier}> <{identifier}>] >>\nstartxref\n{section}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let before = Document::open(source.clone()).expect("the source opens");
    let mut revisions = 0_usize;
    before.each_revision(|_| revisions += 1);
    assert_eq!(revisions, 2, "the fixture is written once and updated once");

    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, ROW),
        Decision::Mechanical(Rewrite::WholeFileRewritten),
        "the source fails the row, and the whole-file rewrite answers it"
    );
    let output = output.expect("the document converts");
    let verdict = holds(&output, target);
    assert_eq!(verdict.verdict(), Verdict::Conforms, "{}", verdict.render());
    let after = Document::open(output).expect("the output opens");
    let mut revisions = 0_usize;
    after.each_revision(|_| revisions += 1);
    assert_eq!(revisions, 1, "the output is one revision");
    let packet = the_packet_of(&after);
    assert!(
        packet.contains("<stEvt:action>saved</stEvt:action>")
            && packet.contains("the source's first line was"),
        "the output's history holds the producer's entry and the conversion's own: {packet}"
    );
    let (was_permanent, was_changing) = identifiers_of(&before);
    let (permanent, changing) = identifiers_of(&after);
    assert_eq!(permanent, was_permanent, "the permanent identifier is kept");
    assert_ne!(changing, was_changing, "the changing identifier moved");
}

#[test]
fn a_permanent_identifier_shorter_than_table_15_allows_is_not_carried_into_the_output() {
    // ISO 19005-2 section 6.1.3 asks the trailer for the ID key the base standard defines, and
    // ISO 32000-2 Table 15 says what that is: "Each PDF file identifier byte-string shall have a
    // minimum length of 16 bytes." §14.4 keeps a rewritten file's permanent identifier, so a
    // source stating a shorter one — the veraPDF suite's `/ID [<><>]` is the empty case — has
    // none to keep, and carrying it would write an output its own second verdict refuses. The
    // output is then written as §14.4's first-written file: both halves one value, of the
    // minimum length (ADR 7229).
    let target = Target::Two(Level::B);
    let identifier = "<1D3A4B5C6D7E8F90A1B2C3D4E5F60718>";
    for stated in ["<> <>", "<0102030405060708> <0102030405060708>"] {
        let mut source = Conforming::part_two().build();
        let text = String::from_utf8_lossy(&source).into_owned();
        let at = text
            .rfind(&format!("/ID [{identifier} {identifier}]"))
            .expect("the fixture's trailer states its /ID");
        let span = at + "/ID [".len()..at + "/ID [".len() + identifier.len() * 2 + 1;
        source.splice(span, stated.bytes());
        let (report, output) = convert(&source, target, Authorisations::default());
        let output =
            output.unwrap_or_else(|| panic!("{stated}: the document converts: {report:?}"));
        let verdict = holds(&output, target);
        assert_eq!(
            verdict.verdict(),
            Verdict::Conforms,
            "{stated}: {}",
            verdict.render()
        );
        let (permanent, changing) =
            identifiers_of(&Document::open(output).expect("the output opens"));
        assert_eq!(permanent.len(), 16, "{stated}: Table 15's minimum length");
        assert_eq!(permanent, changing, "{stated}: §14.4's first-written file");
    }
}

#[test]
fn a_pdf_two_source_holding_a_construct_past_iso_32000_1_is_refused_naming_it() {
    // ISO 19005-2 section 6.1.2 requires a %PDF-1.n header and section 5.1 a file meeting ISO
    // 32000-1. Table 31's `/Tabs` value `/A` is "(PDF 2.0)", and nothing restates it in ISO
    // 32000-1's terms, so the conversion refuses and names the construct rather than the version
    // (doc/adr/4718, doc/adr/4774).
    let source = Conforming {
        header: Some("%PDF-2.0"),
        page: "/Tabs /A".to_owned(),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none(), "no file is written");
    assert_eq!(report.report.exit(false, false), Exit::Refused);
    let Decision::Refused(Because::NotThisTarget(sentence)) =
        decision(&report, "file-structure/file-header")
    else {
        panic!("the header is refused as not this target's");
    };
    assert!(
        sentence.starts_with(
            "this document states PDF 2.0 and holds constructs ISO 32000-1 does not define"
        ),
        "{sentence}"
    );
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        ["the value /A of a PageObject's /Tabs (1): no restatement reaches it"]
    );
}

#[test]
fn a_pdf_two_source_whose_annotation_part_two_keeps_out_is_decided_by_the_annotation_s_row() {
    // ISO 32000-2 Table 171 lists `RichMedia` as "(PDF 2.0)", and ISO 19005-2 section 6.3.1
    // admits no annotation type ISO 32000-1 does not define, so no PDF/A-2 file holds this one.
    // The header therefore does not answer for it: section 6.3.1's row does, and once its loss
    // is authorised the file is written as 1.7 (doc/adr/6853).
    let source = Conforming {
        header: Some("%PDF-2.0"),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec!["<< /Type /Annot /Subtype /RichMedia /Rect [0 0 10 10] /F 4 >>".to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Mechanical(Rewrite::FileHeader)
    );
    assert_eq!(conversion(&report).past_iso_32000_1, Vec::<String>::new());
    assert_eq!(
        decision(&report, "annotations/subtype-defined-in-iso-32000-1"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        }
    );
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::ForbiddenAnnotation);
    let (report, output) = convert(&source, target, authorised);
    let output = written(&report, output);
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
}

/// A PDF 2.0 source painting in `DeviceRGB` whose page states `/OutputIntents [6 0 R]`, object 6
/// an output intent of subtype `subtype` naming object 7, the shipped sRGB profile; `catalog` is
/// added to the catalog.
fn a_page_stating_an_output_intent(subtype: &str, catalog: &str) -> Vec<u8> {
    let profile = stream(&format!("/N 3 /Length {}", SRGB.len()), SRGB);
    Conforming {
        header: Some("%PDF-2.0"),
        catalog: catalog.to_owned(),
        page: "/OutputIntents [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /OutputIntent /S /{subtype} /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R >>"
        )],
        binary_objects: vec![profile],
        contents: Some(paints_in_device_rgb()),
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_output_intent_every_page_states_is_written_on_a_catalog_that_states_none() {
    // ISO 32000-2 Table 31's page `/OutputIntents` is "(PDF 2.0)", and §14.11.5 has a page read
    // under its own array. Every page states this one and the catalog none, so the catalog
    // stating it leaves every page read as before, and the pages' key is taken off: the file is
    // written as 1.7 (doc/adr/6869). A PDF/A entry is the catalog's PDF/A entry and no second one
    // is added; a PDF/X entry gets a PDF/A one beside it naming the same profile, which ISO
    // 19005-2 section 6.2.3 requires of two entries.
    for (subtype, entries) in [("GTS_PDFA1", 1), ("GTS_PDFX", 2)] {
        let source = a_page_stating_an_output_intent(subtype, "");
        let target = Target::Two(Level::B);
        let (report, output) = convert(&source, target, Authorisations::default());
        let output =
            output.unwrap_or_else(|| panic!("{subtype}: {}", conversion(&report).render()));
        assert!(output.starts_with(b"%PDF-1.7\n"), "{subtype}");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{subtype}"
        );
        assert_eq!(
            conversion(&report).past_iso_32000_1,
            [
                "the key /OutputIntents in a PageObject (1): written on the catalog, which states \
                 no OutputIntents array of its own, and taken off the pages, since every page \
                 states the same array and a page's own output intent is the one its page is \
                 read under (ISO 32000-2 14.11.5)"
            ],
            "{subtype}"
        );
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let catalog = document.catalog().expect("a catalog");
        let stated = document.get_key(&catalog, "OutputIntents");
        let stated = stated.as_array().expect("an array").to_vec();
        assert_eq!(stated.len(), entries, "{subtype}: {stated:?}");
        let profiles: BTreeSet<_> = stated
            .iter()
            .filter_map(|entry| document.resolve(entry).as_dict().cloned())
            .filter_map(|entry| {
                entry
                    .get("DestOutputProfile")
                    .and_then(pdf_syntax::Object::as_reference)
            })
            .collect();
        assert_eq!(profiles.len(), 1, "{subtype}: one profile object");
        let page = pdf_model::Pages::new(&document).get(0).expect("one page");
        assert!(
            page.dict.get("OutputIntents").is_none(),
            "{subtype}: the page's is taken off"
        );
        assert!(
            the_packet_of(&document).contains(
                "the output intents every page stated are stated by the catalog, which stated \
                 none, and taken off the pages (doc/adr/6869)"
            ),
            "{subtype}: the file's history names the move"
        );
    }
}

#[test]
fn a_page_output_intent_over_a_catalog_stating_its_own_stays_refused_naming_why() {
    // §14.11.5 reads the page under its own array in place of the catalog's, so taking the page's
    // off would put the page under the catalog's: the key stays refused, and says so.
    let source = a_page_stating_an_output_intent(
        "GTS_PDFX",
        "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (Other) \
         /DestOutputProfile 7 0 R >>]",
    );
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "the key /OutputIntents in a PageObject, which the catalog's own OutputIntents array \
             would replace for that page if it were taken off it, since a page's array is used \
             for its page in place of the catalog's (ISO 32000-2 14.11.5) (1): no restatement \
             reaches it"
        ]
    );
}

/// A PDF 2.0 source whose page lists one square annotation, object 6, stating `/BM /{mode}`,
/// with its normal appearance, object 7.
fn an_annotation_blending_in(mode: &str) -> Vec<u8> {
    Conforming {
        header: Some("%PDF-2.0"),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            format!(
                "<< /Type /Annot /Subtype /Square /Rect [10 10 50 50] /F 4 /BM /{mode} \
                 /AP << /N 7 0 R >> >>"
            ),
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0",
                b"",
            ))
            .into_owned(),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_annotation_s_normal_blend_mode_is_taken_off_and_any_other_stays_refused() {
    // ISO 32000-2 Table 166's `/BM` is "(PDF 2.0)", and the row paints an annotation stating none
    // in the Normal blend mode: `/Normal` taken off is drawn alike, and the file is written as 1.7
    // (doc/adr/6870). `/Multiply` is one a PDF 1.7 reader would paint as Normal, and stays refused.
    let target = Target::Two(Level::B);
    let (report, output) = convert(
        &an_annotation_blending_in("Normal"),
        target,
        Authorisations::default(),
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "an annotation's /BM /Normal (1): taken off, since an annotation stating no /BM is \
             painted in the Normal blend mode (ISO 32000-2 Table 166)"
        ]
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let annots = document.get_key(&page.dict, "Annots");
    let annotation = document.resolve(
        annots
            .as_array()
            .expect("annotations")
            .first()
            .expect("one"),
    );
    assert!(
        annotation
            .as_dict()
            .expect("a dictionary")
            .get("BM")
            .is_none()
    );
    assert!(
        the_packet_of(&document).contains(
            "an annotation's /BM /Normal, the blend mode it is painted in without one, is taken \
             off (doc/adr/6870)"
        ),
        "the file's history names the removal"
    );

    let (report, output) = convert(
        &an_annotation_blending_in("Multiply"),
        target,
        Authorisations::default(),
    );
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "the key /BM in a AnnotSquare, which names a blend mode other than Normal, and a PDF \
             1.7 reader, which reads no blend mode in an annotation, would paint it in Normal \
             (ISO 32000-2 Table 166) (1): no restatement reaches it"
        ]
    );
}

/// For veraPDF, the second reader of every archive fixture's output.
fn for_verapdf(name: &str, output: &[u8]) {
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join(name);
        std::fs::write(path, output).expect("the artifact is written");
    }
}

/// A PDF 2.0 source with a structure element, object 8 under the root 7, whose content is on the
/// page, object 3; object 6 is `six`, the catalog states `catalog` and the page `page`.
fn a_structure_element_on_the_page(catalog: &str, page: &str, six: &str) -> Vec<u8> {
    Conforming {
        header: Some("%PDF-2.0"),
        catalog: format!("/StructTreeRoot 7 0 R {catalog}"),
        page: page.to_owned(),
        objects: vec![
            six.to_owned(),
            "<< /Type /StructTreeRoot /K 8 0 R >>".to_owned(),
            "<< /Type /StructElem /S /P /P 7 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_structure_destination_beside_the_same_page_destination_is_taken_off() {
    // ISO 32000-2 Table 202's `/SD` is "(PDF 2.0)", and §12.3.2.3 has a structure destination
    // "behave identically to a destination" on the page its element identifies: element 8's `/Pg`
    // is page 3, so `[8 0 R /Fit]` is `[3 0 R /Fit]`, the `/D` beside it, and every reader goes to
    // the same place without it (doc/adr/6893).
    let source = a_structure_element_on_the_page(
        "/OpenAction 6 0 R",
        "",
        "<< /Type /Action /S /GoTo /D [3 0 R /Fit] /SD [8 0 R /Fit] >>",
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    for_verapdf("structure-destination-taken-off.pdf", &output);
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "a go-to action's /SD (1): taken off, since the D beside it names the same page and \
             view, and a structure destination behaves as a destination on the page its element \
             identifies (ISO 32000-2 12.3.2.3)"
        ]
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let action = document.get_key(&catalog, "OpenAction");
    let action = action.as_dict().expect("an action");
    assert!(action.get("SD").is_none(), "{action:?}");
    assert!(action.get("D").is_some(), "{action:?}");
    assert!(
        the_packet_of(&document).contains(
            "a go-to action's /SD is taken off where the D beside it names the same page and view \
             (doc/adr/6893)"
        ),
        "the file's history names the removal"
    );
}

#[test]
fn a_structure_destination_elsewhere_or_alone_stays_refused_naming_why() {
    // Where `/D` names another view, a PDF 2.0 reader, which Table 202 has prefer `/SD`, and a PDF
    // 1.7 reader would go to different places; where a destination's own first element is the
    // structure element, nothing says where a PDF 1.7 reader goes (doc/adr/6893).
    let target = Target::Two(Level::B);
    let elsewhere = a_structure_element_on_the_page(
        "/OpenAction 6 0 R",
        "",
        "<< /Type /Action /S /GoTo /D [3 0 R /XYZ 0 200 0] /SD [8 0 R /Fit] >>",
    );
    let (report, output) = convert(&elsewhere, target, Authorisations::default());
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "the key /SD in a ActionGoTo, whose structure destination this reader does not read \
             as the page and view the D beside it names, and a PDF 2.0 reader should go to the \
             structure destination (ISO 32000-2 Table 202) where a PDF 1.7 reader goes to D (1): \
             no restatement reaches it"
        ]
    );
    let alone = a_structure_element_on_the_page(
        "",
        "/Annots [6 0 R]",
        "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /F 4 /Dest [8 0 R /Fit] >>",
    );
    let (report, output) = convert(&alone, target, Authorisations::default());
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "a Dest0StructArray, reached through a AnnotLink's /Dest, a structure destination \
             with no page destination beside it: a PDF 1.7 reader reads a destination's first \
             element as a page object (ISO 32000-1 12.3.2.2), and this one names a structure \
             element (1): no restatement reaches it"
        ]
    );
}

/// A PDF 2.0 source whose page draws through one graphics state, object 6, stating `entries`.
fn a_graphics_state_stating(entries: &str) -> Vec<u8> {
    Conforming {
        header: Some("%PDF-2.0"),
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![format!("<< /Type /ExtGState {entries} >>")],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_default_black_point_compensation_is_taken_off_and_a_stated_one_stays_refused() {
    // ISO 32000-2 Table 57's `/UseBlackPtComp` is "(PDF 2.0)"; Table 51 makes `Default` its
    // initial value, and §8.6.5.9 leaves `Default` to the processor, as a PDF 1.7 reader leaves
    // it. `ON` asks for ISO 18619's compensation, which a PDF 1.7 reader decides for itself
    // (doc/adr/6894).
    let target = Target::Two(Level::B);
    let (report, output) = convert(
        &a_graphics_state_stating("/UseBlackPtComp /Default"),
        target,
        Authorisations::default(),
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    for_verapdf("default-compensation-taken-off.pdf", &output);
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "a graphics state's /UseBlackPtComp /Default (1): taken off, since Default is the \
             parameter's initial value and leaves black point compensation to the processor, as \
             a PDF 1.7 reader leaves it (ISO 32000-2 Table 51, 8.6.5.9)"
        ]
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let resources = document.get_key(&page.dict, "Resources");
    let states = document.get_key(resources.as_dict().expect("resources"), "ExtGState");
    let state = document.get_key(states.as_dict().expect("graphics states"), "G0");
    assert!(
        state
            .as_dict()
            .expect("a graphics state")
            .get("UseBlackPtComp")
            .is_none()
    );

    let (report, output) = convert(
        &a_graphics_state_stating("/UseBlackPtComp /ON"),
        target,
        Authorisations::default(),
    );
    assert!(output.is_none(), "no file is written");
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "the key /UseBlackPtComp in a GraphicsStateParameter, which states ON or OFF, \
             deciding whether a CIE-based colour conversion compensates for black point, which a \
             PDF 1.7 reader decides for itself (ISO 32000-2 8.6.5.9) (1): no restatement reaches \
             it"
        ]
    );
}

#[test]
fn a_halftone_origin_goes_at_the_loss_halftone_where_authorised_and_stays_refused_where_not() {
    // ISO 32000-2 Table 57's `/HTO` is "(PDF 2.0)" and places a press's screen; nothing a screen
    // shows moves without it, and taking it off is the loss `halftone` (doc/adr/2034). The header's
    // decision asks that loss of the operator's authorisations, as the rows do (doc/adr/6917).
    let source = a_graphics_state_stating("/HTO [0 1]");
    let line = "a graphics state's /HTO (1): taken off at the loss halftone, since a halftone \
                origin places a press's screen and nothing a screen shows moves without it \
                (doc/adr/2034)";
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "the loss is not authorised");
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::Halftone),
            rewrite: Rewrite::FileHeader,
        }
    );
    assert_eq!(conversion(&report).past_iso_32000_1, [line]);

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::Halftone);
    for level in [Level::B, Level::U] {
        let target = Target::Two(level);
        let (report, output) = convert(&source, target, authorised);
        assert_eq!(
            decision(&report, "file-structure/file-header"),
            Decision::Authorised {
                losses: Losses::one(Loss::Halftone),
                rewrite: Rewrite::FileHeader,
            },
            "{target:?}"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert!(output.starts_with(b"%PDF-1.7\n"));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_eq!(conversion(&report).past_iso_32000_1, [line]);
        if level == Level::B {
            for_verapdf("halftone-origin-taken-off.pdf", &output);
        }
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let page = pdf_model::Pages::new(&document).get(0).expect("one page");
        let resources = document.get_key(&page.dict, "Resources");
        let states = document.get_key(resources.as_dict().expect("resources"), "ExtGState");
        let state = document.get_key(states.as_dict().expect("graphics states"), "G0");
        assert!(
            state
                .as_dict()
                .expect("a graphics state")
                .get("HTO")
                .is_none()
        );
    }

    // A shipped profile's `discard` at the part 2 halftone row is the same authorisation.
    let shipped = pdf_archive_convert::profiles::named("as-shown").expect("shipped");
    let authorised = pdf_archive_convert::Configuration::read(shipped.text, target)
        .expect("it reads")
        .authorisations(target);
    let (report, output) = convert(&source, target, authorised);
    assert!(output.is_some(), "{}", conversion(&report).render());
}

#[test]
fn a_profile_reference_beside_an_embedded_profile_is_taken_off() {
    // ISO 32000-2 Table 401's `/DestOutputProfileRef` is "(PDF 2.0)". The same intent embeds its
    // `/DestOutputProfile`, so the profile its colours are referred to is in the file, ADR 2083's
    // statement (doc/adr/6896).
    let profile = stream(&format!("/N 3 /Length {}", SRGB.len()), SRGB);
    let source = Conforming {
        header: Some("%PDF-2.0"),
        catalog: "/OutputIntents [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 7 0 R /DestOutputProfileRef << /ProfileName (desc) >> >>"
                .to_owned(),
        ],
        binary_objects: vec![profile],
        contents: Some(paints_in_device_rgb()),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    for_verapdf("profile-reference-taken-off.pdf", &output);
    assert_eq!(
        conversion(&report).past_iso_32000_1,
        [
            "an output intent's /DestOutputProfileRef (1): taken off, since the same intent \
             embeds its DestOutputProfile, so the profile its colours are referred to is in the \
             file (doc/adr/2083)"
        ]
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    for intent in intents.as_array().expect("an array") {
        let intent = document.resolve(intent);
        assert!(
            intent
                .as_dict()
                .expect("a dictionary")
                .get("DestOutputProfileRef")
                .is_none()
        );
    }
}

#[test]
fn a_navigation_requirement_is_left_to_the_requirements_row() {
    // ISO 32000-2 Table 275's `Navigation` requirement is PDF 2.0's, and ISO 19005-2 section 6.11
    // keeps the catalog's `/Requirements` out of every PDF/A-2 file: the array leaves the file by
    // that row, and the header has nothing of it to answer for (doc/adr/6895).
    let source = Conforming {
        header: Some("%PDF-2.0"),
        catalog: "/Requirements [6 0 R]".to_owned(),
        objects: vec!["<< /Type /Requirement /S /Navigation >>".to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    for_verapdf("navigation-requirement-left.pdf", &output);
    assert!(
        conversion(&report).past_iso_32000_1.is_empty(),
        "{:?}",
        conversion(&report).past_iso_32000_1
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    assert!(catalog.get("Requirements").is_none());
}

#[test]
fn a_pdf_two_source_holding_nothing_past_iso_32000_1_is_written_as_one_point_seven() {
    // ISO 19005-2 section 5.1 says the version number decides nothing about conformance, so a
    // source whose header and catalog state 2.0 over constructs ISO 32000-1 all defines is an ISO
    // 32000-1 file with a later number. Both are written 1.7 — Table 29's `/Version` is the
    // document's version where it is later than the header's — and Annex I.2's *should* is answered
    // by the record of the source's header (doc/adr/3748, doc/adr/4774).
    let source = Conforming {
        header: Some("%PDF-2.0"),
        catalog: "/Version /2.0".to_owned(),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Mechanical(Rewrite::FileHeader)
    );
    let output = output.expect("the document converts to PDF/A-2b");
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let held = Document::open(output).expect("the output opens");
    assert_eq!(
        held.version(),
        Some(pdf_syntax::Version { major: 1, minor: 7 }),
        "the catalog states no later version than the header"
    );
    let recorded = "the header %PDF-1.7 written for PDF/A-2b, because the source states PDF 2.0, \
                    and ISO 19005-2 section 6.1.2 admits only %PDF-1.0 to %PDF-1.7; nothing in it \
                    is past ISO 32000-1 but what a PDF 1.7 reader reads alike (doc/adr/4774); the \
                    source's first line was \"%PDF-2.0\"";
    assert!(
        the_packet_of(&held).contains(recorded),
        "{}",
        the_packet_of(&held)
    );
    assert_eq!(conversion(&report).past_iso_32000_1, Vec::<String>::new());
}

/// A structure tree of one element in the PDF 2.0 namespace, of type `kind`, with the role maps
/// the test states: objects 6 to 8.
fn namespaced(kind: &str, role_map: &str, role_map_ns: &str) -> Conforming {
    Conforming {
        header: Some("%PDF-2.0"),
        catalog: "/StructTreeRoot 6 0 R /MarkInfo << /Marked true >>".to_owned(),
        page: "/StructParents 0".to_owned(),
        objects: vec![
            format!(
                "<< /Type /StructTreeRoot /K 7 0 R /Namespaces [8 0 R] {role_map} \
                 /ParentTree << /Nums [0 [7 0 R]] >> >>"
            ),
            format!("<< /Type /StructElem /S /{kind} /P 6 0 R /NS 8 0 R /Pg 3 0 R >>"),
            format!("<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) {role_map_ns} >>"),
        ],
        ..Conforming::part_two()
    }
}

#[test]
fn namespaces_a_pdf_one_point_seven_reader_reads_alike_are_kept_and_the_file_is_one_point_seven() {
    // §14.8.6.1 has an element stating no namespace read in the default namespace, the PDF 1.7
    // one. `P` is defined in both namespaces (Annex M; ISO/TS 32005 clause 5.3), so a PDF 1.7
    // reader that ignores `/NS` reads the element as its producer stated it, and the keys ISO
    // 32000-1 does not define are kept, since it does not forbid them (doc/adr/4775).
    let source = namespaced("P", "", "").build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("the document converts to PDF/A-2b");
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let past = &conversion(&report).past_iso_32000_1;
    assert_eq!(past.len(), 2, "{past:?}");
    assert!(past.iter().all(|line| line.contains("kept")), "{past:?}");
}

/// §14.8.6.1 has a PDF 1.7 reader look a type up in `/RoleMap` whatever namespace its element
/// states. `Foo` of one namespace is mapped to `P` and `Foo` of another to nothing, so an entry
/// written for the first would have the second read as a paragraph: neither is written one, and
/// both are said to be read as no standard type.
#[test]
fn a_type_another_namespace_leaves_unmapped_is_given_no_role_map_entry() {
    let source = |second: &str| {
        Conforming {
            header: Some("%PDF-2.0"),
            catalog: "/StructTreeRoot 6 0 R /MarkInfo << /Marked true >>".to_owned(),
            page: "/StructParents 0".to_owned(),
            objects: vec![
                "<< /Type /StructTreeRoot /K [7 0 R 8 0 R] /Namespaces [9 0 R 10 0 R 11 0 R] \
                 /ParentTree << /Nums [0 [7 0 R]] >> >>"
                    .to_owned(),
                "<< /Type /StructElem /S /Foo /P 6 0 R /NS 9 0 R /Pg 3 0 R >>".to_owned(),
                format!("<< /Type /StructElem /S /{second} /P 6 0 R /NS 10 0 R /Pg 3 0 R >>"),
                "<< /Type /Namespace /NS (http://example.org/a) /RoleMapNS \
                 << /Foo [/P 11 0 R] >> >>"
                    .to_owned(),
                "<< /Type /Namespace /NS (http://example.org/b) >>".to_owned(),
                "<< /Type /Namespace /NS (http://iso.org/pdf/ssn) >>".to_owned(),
            ],
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);
    let kept = Authorisations {
        unmapped_structure_type: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source("Bar"), target, kept);
    let foo = ("Foo".to_owned(), "P".to_owned());
    assert_eq!(role_map_of(&written(&report, output)), [foo]);
    let (report, output) = convert(&source("Foo"), target, kept);
    assert_eq!(role_map_of(&written(&report, output)), []);
}

/// `namespaced`'s tree with the PDF 1.7 namespace as object 9, which a `/RoleMapNS` targets.
fn namespaced_with_pdf_1_7(kind: &str, role_map: &str, role_map_ns: &str) -> Conforming {
    let tree = namespaced(kind, role_map, role_map_ns);
    Conforming {
        objects: [
            tree.objects.clone(),
            vec!["<< /Type /Namespace /NS (http://iso.org/pdf/ssn) >>".to_owned()],
        ]
        .concat(),
        ..tree
    }
}

/// The structure tree root's `/RoleMap` in a written file, as `(key, value)` names.
fn role_map_of(output: &[u8]) -> Vec<(String, String)> {
    let held = Document::open(output.to_vec()).expect("the output opens");
    let catalog = held.catalog().expect("a catalog");
    let root = held.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("a structure tree root");
    let map = held.get_key(root, "RoleMap");
    map.as_dict().map_or_default(|map| {
        map.iter()
            .filter_map(|(key, value)| {
                Some((
                    String::from_utf8_lossy(&key.0).into_owned(),
                    String::from_utf8_lossy(&value.as_name()?.0).into_owned(),
                ))
            })
            .collect()
    })
}

#[test]
fn a_type_only_pdf_two_defines_is_read_alike_through_the_documents_own_maps() {
    // `Title` is defined in the PDF 2.0 namespace alone (Annex M). Where the namespace's
    // `/RoleMapNS` maps it to `H1` and `/RoleMap` states the same, the PDF 1.7 reading and the
    // stated one end at the same type and the file is written as it is (doc/adr/4775).
    let mapped = namespaced_with_pdf_1_7(
        "Title",
        "/RoleMap << /Title /H1 >>",
        "/RoleMapNS << /Title [/H1 9 0 R] >>",
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert(&mapped.build(), target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{:?}", conversion(&report).past_iso_32000_1));
    assert_eq!(
        role_map_of(&output),
        vec![("Title".to_owned(), "H1".to_owned())]
    );
}

#[test]
fn a_type_only_pdf_two_defines_and_nobody_mapped_stays_refused_at_part_two() {
    // ISO 19005-2 section 6.7.3.4 names ISO 32000-1's 14.8.4 as its list of standard types, and
    // `Artifact` is in none of its tables (ADR 5857). No clause, Annex M of ISO 32000-2 nor ISO/TS
    // 32005 names the ISO 32000-1 type it is nearest to, so with no map the producer wrote and no
    // operator's `role-map` the row stays the refusal that asks for one; a default is
    // `doc/questions/Q2218`'s (ADR 5946).
    let source = namespaced("Artifact", "", "").build();
    let target = Target::Two(Level::A);
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "the type is not standard at part 2 before anything is converted"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(&report, row);
    let Decision::Refused(Because::NotBuiltYet(why)) = &decided else {
        panic!("the row is refused as a question for the owner: {decided:?}");
    };
    assert!(why.contains("role-map table"), "{why}");
    assert!(output.is_none(), "and no file is written");
}

#[test]
fn a_mapping_the_namespace_alone_states_is_written_into_the_role_map() {
    // ISO 32000-2 §14.8.6.2: an element stating a namespace is read through that namespace's
    // `/RoleMapNS`, one stating none through `/RoleMap`, and a PDF 1.7 reader knows only the
    // second. The producer mapped `Title` to the PDF 1.7 `H1` in its namespace, so `/RoleMap`
    // gains `/Title /H1` and a PDF 1.7 reader reads the element as its producer mapped it; no
    // loss is asked (doc/adr/4814).
    let source = namespaced_with_pdf_1_7("Title", "", "/RoleMapNS << /Title [/H1 9 0 R] >>");
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source.build(), target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{:?}", conversion(&report).past_iso_32000_1));
    assert!(output.starts_with(b"%PDF-1.7\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(
        role_map_of(&output),
        vec![("Title".to_owned(), "H1".to_owned())]
    );
    let past = &conversion(&report).past_iso_32000_1;
    assert!(
        past.iter().any(|line| line.starts_with(
            "a structure element of type Title (1): /RoleMap states /Title /H1, the mapping its \
             namespace's /RoleMapNS states"
        )),
        "{past:?}"
    );

    // An entry naming `Title` already — here as the target of another type — would have the new
    // entry change that type's reading, so nothing is written for it and the element is the
    // loss `unmapped-structure-type` instead.
    let named = namespaced_with_pdf_1_7(
        "Title",
        "/RoleMap << /Heading /Title >>",
        "/RoleMapNS << /Title [/H1 9 0 R] >>",
    );
    let (report, output) = convert(&named.build(), target, Authorisations::default());
    assert!(output.is_none(), "the loss is not authorised");
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::UnmappedStructureType),
            rewrite: Rewrite::FileHeader,
        }
    );
}

/// Which shipped profile takes the loss `unmapped-structure-type`, each by its own sentence
/// (ADR 4919, ADR 4942): `as-shown` and `at-least-a-scan` discard what a window or a printed page
/// never carried, and a PDF 1.7 reader's reading of a structure type is neither; `no-data-loss`
/// and `state-every-loss` take it and state it on the appended page; the rest leave it refused.
#[test]
fn the_profiles_that_take_an_unmapped_structure_type_discard_it_or_state_it() {
    use pdf_archive_convert::profiles::named;
    for target in [Target::Two(Level::B), Target::Two(Level::U)] {
        let read = |profile: &str| {
            let authorised = pdf_archive_convert::Configuration::read(
                named(profile).expect("a shipped profile").text,
                target,
            )
            .expect("a shipped profile reads")
            .authorisations(target);
            (
                authorised.grants(Loss::UnmappedStructureType),
                authorised.unmapped_structure_type_stated,
            )
        };
        assert_eq!(read("as-shown"), (true, false), "{target:?}");
        assert_eq!(read("at-least-a-scan"), (true, false), "{target:?}");
        assert_eq!(read("no-data-loss"), (true, true), "{target:?}");
        assert_eq!(read("state-every-loss"), (true, true), "{target:?}");
        for refused in ["refuse-any-loss", "only-metadata-loss", "keep-everything"] {
            assert_eq!(read(refused), (false, false), "{refused} at {target:?}");
        }
    }

    // And the profile's answer reaches the conversion: the element the loss is about is kept.
    let named_type = namespaced_with_pdf_1_7(
        "Title",
        "/RoleMap << /Heading /Title >>",
        "/RoleMapNS << /Title [/H1 9 0 R] >>",
    );
    let target = Target::Two(Level::B);
    let authorised =
        pdf_archive_convert::Configuration::read(named("as-shown").expect("shipped").text, target)
            .expect("it reads")
            .authorisations(target);
    let (report, output) = convert(&named_type.build(), target, authorised);
    assert!(output.is_some(), "{}", conversion(&report).render());
}

/// ADR 4942: under `append-statement` the appended page lists each type the header's lowering
/// keeps unmapped — the file-header requirement, the loss word and its line, the type as the
/// element's `/S` spells it and how many elements are of it, every one a fact read from the source
/// — and the output conforms with the page appended. Under `discard` no page is appended for it.
#[test]
fn an_unmapped_structure_type_stated_is_listed_on_the_appended_page() {
    let source = namespaced("Title", "", "").build();
    for level in [Level::B, Level::U] {
        let target = Target::Two(level);
        let stated = Authorisations {
            unmapped_structure_type: true,
            unmapped_structure_type_stated: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, stated);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        let statement = conversion(&report)
            .statement
            .as_ref()
            .expect("a statement page");
        let document =
            Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
        let pages = pdf_model::Pages::new(&document);
        let text: String = statement
            .pages
            .iter()
            .map(|at| pdf_model::interpret(&document, &pages.get(*at).expect("a page")).text)
            .collect::<String>()
            .split_whitespace()
            .collect();
        for expected in [
            "Requirement:file-structure/file-header",
            "Loss:unmapped-structure-type,",
            "Structuretype:Title",
            "Elementsofthistype:1",
        ] {
            assert!(text.contains(expected), "{target}: {expected} in {text}");
        }
        let discarded = Authorisations {
            unmapped_structure_type: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, discarded);
        assert!(output.is_some(), "{target}");
        assert!(
            conversion(&report).statement.is_none(),
            "{target}: nothing stated"
        );
    }
}

#[test]
fn a_type_no_mapping_reaches_is_a_named_loss_at_2b_and_2u_and_refused_at_2a() {
    // ADR 4718's third decision. MathML's `math` (§14.8.6.3) and a PDF 2.0 type no map in the
    // file reaches are read by a PDF 1.7 reader as no standard type. ISO 19005-2 holds a
    // structure's types to section 6.7.3.4 at level A only, so at 2b and 2u the element is kept
    // with its namespace at the loss `unmapped-structure-type`; at 2a section 6.7.3.4's mapping
    // cannot be met from the file, and the header is refused by name (doc/adr/4815).
    let math = Conforming {
        objects: vec![
            "<< /Type /StructTreeRoot /K 7 0 R /Namespaces [8 0 R] \
             /ParentTree << /Nums [0 [7 0 R]] >> >>"
                .to_owned(),
            "<< /Type /StructElem /S /math /P 6 0 R /NS 8 0 R /Pg 3 0 R >>".to_owned(),
            "<< /Type /Namespace /NS (http://www.w3.org/1998/Math/MathML) >>".to_owned(),
        ],
        ..namespaced("P", "", "")
    };
    for (source, kind) in [(math, "math"), (namespaced("Title", "", ""), "Title")] {
        let source = source.build();
        for level in [Level::B, Level::U] {
            let target = Target::Two(level);
            let (report, output) = convert(&source, target, Authorisations::default());
            assert!(
                output.is_none(),
                "{kind} at {target}: the loss is not authorised"
            );
            assert_eq!(
                decision(&report, "file-structure/file-header"),
                Decision::Unauthorised {
                    losses: Losses::one(Loss::UnmappedStructureType),
                    rewrite: Rewrite::FileHeader,
                },
                "{kind} at {target}"
            );
            let authorised = Authorisations {
                unmapped_structure_type: true,
                ..Authorisations::default()
            };
            let (report, output) = convert(&source, target, authorised);
            let output = output.unwrap_or_else(|| {
                panic!(
                    "{kind} at {target}: {:?}",
                    conversion(&report).past_iso_32000_1
                )
            });
            assert!(output.starts_with(b"%PDF-1.7\n"));
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{kind} at {target}"
            );
            let past = &conversion(&report).past_iso_32000_1;
            assert!(
                past.iter().any(|line| line.starts_with(&format!(
                    "a structure element of type {kind} (1): kept with its namespace, and a PDF \
                     1.7 reader reads it as no standard type"
                ))),
                "{past:?}"
            );
            let packet = the_packet_of(&Document::open(output).expect("the output opens"));
            assert!(
                packet.contains("unmapped-structure-type"),
                "{kind} at {target}: the loss is recorded in the file's own history: {packet}"
            );
        }
        let (report, output) = convert(&source, Target::Two(Level::A), Authorisations::default());
        assert!(output.is_none(), "{kind} at 2a");
        let Decision::Refused(Because::NotThisTarget(sentence)) =
            decision(&report, "file-structure/file-header")
        else {
            panic!("{kind}: the header is refused at 2a as not this target's");
        };
        assert!(sentence.contains("section 6.7.3.4"), "{sentence}");
    }
}

#[test]
fn a_source_later_than_the_standard_is_written_as_part_four_with_its_header_kept() {
    // ISO 32000-2 §7.5.2's header is `%PDF-1.n` or `%PDF-2.n`, and a 3.1 names a version later
    // than any it defines; ISO 19005-4 section 6.1.2 admits only `%PDF-2.n`. The output holds only
    // what this reader of ISO 32000-2 read, so its header is 2.0, and Annex I's "a PDF file's
    // version should never be changed to an older version" is answered by keeping the source's
    // header line in the output's own `xmpMM:History` and the report (`doc/adr/2692`).
    let source = Conforming {
        header: Some("%PDF-3.1"),
        ..Conforming::default()
    }
    .build();
    assert_eq!(
        Document::open(source.clone())
            .expect("the source opens")
            .version(),
        Some(pdf_syntax::Version { major: 3, minor: 1 }),
        "the reader reads the version the header states"
    );
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Mechanical(Rewrite::FileHeader)
    );
    let output = output.expect("the document converts to PDF/A-4");
    assert!(output.starts_with(b"%PDF-2.0\n"));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let recorded = "the header %PDF-2.0 written for PDF/A-4, because the source states PDF 3.1, a \
                    version later than any ISO 32000-2 \u{a7}7.5.2 defines, and ISO 19005-4 \
                    section 6.1.2 admits only %PDF-2.n; the source's first line was \"%PDF-3.1\"";
    let held = Document::open(output).expect("the output opens");
    assert!(
        the_packet_of(&held).contains(recorded),
        "{}",
        the_packet_of(&held)
    );
    assert!(
        conversion(&report)
            .recorded
            .as_deref()
            .is_some_and(|said| said.contains(recorded)),
        "{:?}",
        conversion(&report).recorded
    );
}

#[test]
fn a_source_later_than_the_standard_is_refused_at_part_two_by_a_sentence_true_of_part_two() {
    // ISO 19005-2 section 6.1.2 requires `%PDF-1.n`, and a source stating 3.1 states at least what
    // PDF 2.0 added and whatever a later standard adds, which no survey over ISO 32000-2's model
    // can rule out; the sentence names the part it is true of and the part that admits the header
    // (`doc/adr/2692`).
    for header in ["%PDF-3.1", "%PDF-4.0"] {
        let source = Conforming {
            header: Some(header),
            ..Conforming::part_two()
        }
        .build();
        let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
        assert!(output.is_none(), "{header}: no file is written");
        let Decision::Refused(Because::NotThisTarget(sentence)) =
            decision(&report, "file-structure/file-header")
        else {
            panic!("{header}: the header is refused as not this target's");
        };
        assert!(
            sentence.starts_with(
                "this document states a version later than PDF 2.0 and PDF/A-2 requires a \
                 %PDF-1.n header (ISO 19005-2 section 6.1.2)"
            ),
            "{sentence}"
        );
        assert!(
            sentence.ends_with("PDF/A-4 admits its header"),
            "{sentence}"
        );
        assert!(conversion(&report).recorded.is_none(), "{header}");
    }
}

/// The authorisation of the one loss `postscript-for-print` (ADR 9858).
fn print_statements_go() -> Authorisations {
    Authorisations {
        postscript_for_print: true,
        ..Authorisations::default()
    }
}

#[test]
fn an_images_alternates_and_opi_are_removed() {
    // ISO 19005-4 section 6.2.7.1 forbids both keys on an image XObject.
    let source = Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /OPI << >> /Alternates [] /Length 1",
                b"\x00",
            ))
            .into_owned(),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), print_statements_go());
    assert_eq!(
        decision(&report, "graphics/no-image-alternates-or-opi"),
        Decision::Authorised {
            losses: Losses::one(Loss::PostscriptForPrint),
            rewrite: Rewrite::ImageAlternatesAndOpi,
        }
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // Outside the packet: the history entry names what went (ADR 9278).
    let text = outside_the_packet(&output);
    assert!(!text.contains("/OPI") && !text.contains("/Alternates"));
}

#[test]
fn image_interpolation_is_a_loss_and_needs_authorising() {
    // doc/pdf-a-conversion-limits.md section 4.7 marks this row **not quite mechanical**: turning
    // interpolation off is what ISO 19005-4 section 6.2.7.1 requires, and a low-resolution image
    // will look blockier for it. So the conversion stops until somebody says it may.
    let source = Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
             /BitsPerComponent 8 /Interpolate true /Length 1",
                b"\x00",
            ))
            .into_owned(),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        ..Conforming::default()
    }
    .build();

    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(report.report.exit(false, false), Exit::Refused);
    assert_eq!(
        decision(&report, "graphics/image-interpolation-is-off"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::ImageSmoothing),
            rewrite: Rewrite::InterpolationOff,
        }
    );

    let authorised = Authorisations {
        image_smoothing: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert_eq!(
        decision(&report, "graphics/image-interpolation-is-off"),
        Decision::Authorised {
            losses: Losses::one(Loss::ImageSmoothing),
            rewrite: Rewrite::InterpolationOff,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert!(String::from_utf8_lossy(&output).contains("/Interpolate false"));
}

#[test]
fn an_annotation_with_no_appearance_is_given_the_one_its_clause_states() {
    // ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 require an appearance dictionary of
    // every annotation but three subtypes and the degenerate rectangle. §12.5.2's Table 166
    // requires the same of a writer, and §12.5.6.8 says what a square's marks are — its /IC
    // interior and its border — so the construction is the standard's rather than this program's
    // invention. doc/questions/A21 allows it on condition every one written is reported.
    //
    // The page paints in a device colour of its own, because the constructed stream paints in
    // the annotation's: ISO 19005-4 section 6.2.4.3 licenses a device colour space through an
    // output intent, and a document that had none of its own would need one added for marks the
    // conversion itself wrote. Nothing is changed that no failed requirement asked for, so this
    // conversion does not add one on its own account — the output's own verdict refuses such a
    // file instead, which is the net doc/adr/0947 built.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Square /Rect [10 10 90 90] /F 4 /IC [0 0 1] >>".to_owned(),
        ],
        contents: Some(paints_in_device_rgb()),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(
            &report,
            "annotations/appearance-dictionary-present-from-base-standard"
        ),
        Decision::Stated {
            rewrite: Rewrite::AppearanceDictionary,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so no authorisation is asked for");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let appearances = &conversion(&report).appearances;
    assert_eq!(appearances.len(), 1, "one appearance: {appearances:?}");
    let written = appearances.first().expect("the appearance written");
    assert_eq!(written.subtype, "Square");
    assert_eq!(written.page, 0);

    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("/AP"), "the annotation names its appearance");
    assert!(
        text.contains("/Subtype /Form"),
        "and §12.5.5 makes the thing it names a form XObject"
    );
    assert!(
        text.contains("/BBox [10 10 90 90]"),
        "whose box is the annotation rectangle §12.5.5 renders it inside"
    );
}

#[test]
fn an_annotation_whose_clause_states_no_artwork_refuses_rather_than_inventing_one() {
    // §12.5.6.12's stamp displays an icon whose artwork no clause states: Table 184's names are
    // legends rather than symbols, and the clause **recommends** rather than requires a
    // predefined appearance. So there is nothing to construct, and constructing something would
    // put a mark on the page the document never described — doc/questions/A48's line.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /Name /Approved >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();

    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "nothing derivable, so nothing is written");
    assert_eq!(report.report.exit(false, false), Exit::Refused);
    assert!(matches!(
        decision(
            &report,
            "annotations/appearance-dictionary-present-from-base-standard"
        ),
        Decision::Refused(Because::TheFence(_))
    ));
}

#[test]
fn an_annotation_stating_no_flags_is_made_printable_only_with_authorisation() {
    // ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 require every annotation but a
    // Popup to state an /F, and require its Print bit set. §12.5.2's Table 166 defaults /F to 0,
    // and §12.5.3's Table 167 says a clear Print bit means the annotation is never printed — so
    // the entry the requirement asks for says the opposite of what the file said, which is why
    // doc/pdf-a-conversion-limits.md section 3.7 makes this an Ask.
    //
    // A Link, because Table 166 exempts that subtype from needing an appearance dictionary: the
    // fixture then fails this requirement and no other. It states one all the same, because at
    // part 4 ISO 32000-2 Table 167 ignores the Print flag of an annotation with no appearance
    // stream, and the row then decides itself (A2235, ADR 6198).
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /AP << /N 7 0 R >> >>".to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, "annotations/flags-entry-present"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        }
    );

    let authorised = Authorisations {
        annotation_printing: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, "annotations/flags-entry-present"),
        Decision::Authorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        String::from_utf8_lossy(&output).contains("/F 4"),
        "Table 167 numbers Print at bit position 3, so the value is 4 and every other flag is \
         the default it already had"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "three shapes at two parts, a profile that would discard, and the two that still ask"
)]
fn an_annotation_stating_no_flags_that_marks_nothing_is_given_print_without_a_profile() {
    // ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 require the /F entry and its Print
    // bit, and A448 keeps writing it a loss to authorise wherever it may change what prints.
    // A2079 (ADR 5013) lets the case where it cannot decide itself: a Link states no appearance
    // dictionary (6.3.3 exempts the subtype), so what it draws is §12.5.6.5's border — none where
    // Table 166's /Border or Table 168's /BS /W states a width of 0 ("no border shall be drawn"),
    // and none where /C is Table 166's empty array ("No colour; transparent"). Table 167's Print
    // bit then prints nothing, so `refuse-any-loss` — no answer to any loss — converts, the
    // decision naming why it cost nothing.
    let named = |report: &Converted| {
        conversion(report)
            .decided
            .iter()
            .find(|decided| decided.requirement == "annotations/flags-entry-present")
            .and_then(|decided| decided.in_this_file)
    };
    let profiled = |source: &[u8], profile: &str, target: Target| {
        let text = pdf_archive_convert::profiles::named(profile)
            .expect("a shipped profile")
            .text;
        let mut plan = plan_from(text, target);
        plan.authorised = pdf_archive_convert::Configuration::read(text, target)
            .expect("a shipped profile reads")
            .authorisations(target);
        convert_with_plan(source, &plan)
    };
    let with_links = |target: Target, links: &[&str]| {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let numbers: Vec<String> = (6..)
            .take(links.len())
            .map(|number| format!("{number} 0 R"))
            .collect();
        Conforming {
            page: format!("/Annots [{}]", numbers.join(" ")),
            objects: links
                .iter()
                .map(|entries| {
                    format!("<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] {entries} >>")
                })
                .collect(),
            ..base
        }
        .build()
    };
    for entries in ["/Border [0 0 0]", "/BS << /W 0 >> /Border [0 0 3]", "/C []"] {
        for target in [Target::Four(Flavour::Plain), Target::Two(Level::B)] {
            let source = with_links(target, &[entries]);
            let (report, output) = profiled(&source, "refuse-any-loss", target);
            assert_eq!(
                decision(&report, "annotations/flags-entry-present"),
                Decision::Mechanical(Rewrite::AnnotationFlags),
                "{entries} at {target:?}: {}",
                conversion(&report).render()
            );
            assert!(
                named(&report).is_some_and(|cost| cost.contains("marks nothing")),
                "{entries} at {target:?}: the decision says why it asked nothing"
            );
            let output =
                output.unwrap_or_else(|| panic!("{entries} at {target:?}: nothing is lost"));
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{entries} at {target:?}"
            );
            assert!(
                String::from_utf8_lossy(&output).contains("/F 4"),
                "{entries} at {target:?}: Table 167 numbers Print at bit position 3"
            );
            // For veraPDF, the second reader of every archive fixture's output.
            if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
                let part = match target {
                    Target::Two(_) => "2b",
                    Target::Four(_) => "4",
                };
                let name = format!("link-marking-nothing-{part}-{}.pdf", entries.len());
                std::fs::write(std::path::Path::new(&directory).join(name), &output)
                    .expect("the artifact is written");
            }
        }

        // A profile answers refusals and nothing else, so one that would remove a flagless
        // annotation and state it finds nothing refused here: the link stays, given Print.
        let target = Target::Four(Flavour::Plain);
        let (report, output) = profiled(&with_links(target, &[entries]), "no-data-loss", target);
        assert_eq!(
            decision(&report, "annotations/flags-entry-present"),
            Decision::Mechanical(Rewrite::AnnotationFlags),
            "{entries} under no-data-loss"
        );
        assert!(
            conversion(&report).removed_annotations.is_empty(),
            "{entries}: the link is not removed"
        );
        assert!(output.is_some(), "{entries} under no-data-loss");
    }

    // A width of 0 beside a /BS that states a width is not this case: Table 166 has the /BS
    // decide, and its width of 1 strokes a border in /C's colour, so at part 2 Print may change
    // what is printed and A448's loss is asked — alone, and beside a link that marks nothing.
    // (At part 4 the same link states no appearance stream, which A2235 decides: the test below.)
    let marks = "/Border [0 0 0] /BS << /W 1 >> /C [1 0 0]";
    for links in [&[marks][..], &["/C []", marks][..]] {
        let target = Target::Two(Level::B);
        let (report, output) = profiled(&with_links(target, links), "refuse-any-loss", target);
        assert!(
            output.is_none(),
            "{links:?}: a border that prints is a loss to authorise"
        );
        assert_eq!(
            decision(&report, "annotations/flags-entry-present"),
            Decision::Unauthorised {
                losses: Losses::one(Loss::AnnotationPrinting),
                rewrite: Rewrite::AnnotationFlags,
            },
            "{links:?}"
        );
        assert_eq!(named(&report), None, "{links:?}");
    }
}

/// ISO 19005-2 and ISO 19005-4 section 6.3.2's Hidden flag, met at no cost where the annotation
/// gives a reader nothing (ADR 6200): Table 167's Hidden says "Do not render the annotation or allow
/// it to interact with the user", and where no hide action, no script and no XFA form in the file
/// can clear it, the flag stays set for good. A Line stating nothing but its appearance and Table
/// 178's /L then loses nothing by its removal, and no profile is needed. A hide action anywhere in
/// the file, or a /Contents a reader could be given, keeps the loss.
#[test]
fn a_hidden_annotation_nothing_can_show_is_removed_without_a_profile() {
    let source = |annotation: &str, catalog: &str| {
        Conforming {
            catalog: catalog.to_owned(),
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                format!(
                    "<< /Type /Annot /Subtype /Line /Rect [0 0 200 200] /L [40 50 150 50] \
                     /Border [0 0 0] /F 6 /AP << /N 7 0 R >> {annotation} >>"
                ),
                "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Length 0 >>\nstream\n\nendstream"
                    .to_owned(),
            ],
            ..Conforming::default()
        }
        .build()
    };
    let row = "annotations/printable-and-visible";
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source("", ""), target, Authorisations::default());
    assert_eq!(
        decision(&report, row),
        Decision::Mechanical(Rewrite::HiddenAnnotationRemoved),
        "{}",
        conversion(&report).render()
    );
    let output = output.expect("nothing a reader is given is lost");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        !String::from_utf8_lossy(&output).contains("/Line"),
        "the annotation is removed"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("hidden-for-good.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }

    for (annotation, catalog) in [
        ("", "/OpenAction << /S /Hide /T 6 0 R /H false >>"),
        ("/Contents (a note)", ""),
    ] {
        let (report, output) = convert(
            &source(annotation, catalog),
            target,
            Authorisations::default(),
        );
        assert!(output.is_none(), "{annotation}{catalog}: the loss is asked");
        assert!(
            matches!(
                decision(&report, row),
                Decision::Unauthorised {
                    rewrite: Rewrite::HiddenAnnotationRemoved,
                    ..
                }
            ),
            "{annotation}{catalog}: {:?}",
            decision(&report, row)
        );
    }
}

/// ISO 19005-4 section 6.3.2's Print bit at a part 4 target, on the owner's answer A2235 (ADR
/// 6198): ISO 32000-2 Table 167 ends the Print entry with "If the annotation does not contain any
/// appearance streams this flag shall be ignored", so where no annotation the rewrite gives /F
/// states /AP, writing /F 4 changes nothing the base standard says about the printed page and the
/// row decides itself — even for a link whose border is stroked. At part 2 ISO 32000-1's Table 165
/// has no such sentence and A448's loss is asked; at part 4 an annotation stating /AP is asked too.
#[test]
fn a_flagless_annotation_with_no_appearance_stream_is_given_print_at_part_four() {
    let profiled = |source: &[u8], target: Target| {
        let text = pdf_archive_convert::profiles::named("refuse-any-loss")
            .expect("a shipped profile")
            .text;
        let mut plan = plan_from(text, target);
        plan.authorised = pdf_archive_convert::Configuration::read(text, target)
            .expect("a shipped profile reads")
            .authorisations(target);
        convert_with_plan(source, &plan)
    };
    let with = |target: Target, annotations: &[&str], extra: &[&str]| {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let numbers: Vec<String> = (6..)
            .take(annotations.len())
            .map(|number| format!("{number} 0 R"))
            .collect();
        Conforming {
            page: format!("/Annots [{}]", numbers.join(" ")),
            objects: annotations
                .iter()
                .chain(extra)
                .map(|object| (*object).to_owned())
                .collect(),
            ..base
        }
        .build()
    };
    let stroked = "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /BS << /W 1 >> /C [1 0 0] >>";
    let target = Target::Four(Flavour::Plain);

    let (report, output) = profiled(&with(target, &[stroked], &[]), target);
    assert_eq!(
        decision(&report, "annotations/flags-entry-present"),
        Decision::Mechanical(Rewrite::AnnotationFlags),
        "{}",
        conversion(&report).render()
    );
    let named = conversion(&report)
        .decided
        .iter()
        .find(|decided| decided.requirement == "annotations/flags-entry-present")
        .and_then(|decided| decided.in_this_file);
    assert!(
        named.is_some_and(|why| why.contains("shall be ignored")),
        "the decision says why it asked nothing: {named:?}"
    );
    let output = output.expect("nothing the base standard prints changes");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        String::from_utf8_lossy(&output).contains("/F 4"),
        "Table 167 numbers Print at bit position 3"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("print-ignored-without-appearance.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }

    // At part 2 the base standard reads a clear Print bit as "never print", appearance or none.
    let two = Target::Two(Level::B);
    let (report, output) = profiled(&with(two, &[stroked], &[]), two);
    assert!(output.is_none(), "A448's loss is asked at part 2");
    assert_eq!(
        decision(&report, "annotations/flags-entry-present"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        }
    );

    // At part 4, one annotation with an appearance stream beside the link is asked about as well.
    let drawn = "<< /Type /Annot /Subtype /Square /Rect [20 20 60 60] /AP << /N 8 0 R >> >>";
    let form =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream";
    let (report, output) = profiled(&with(target, &[stroked, drawn], &[form]), target);
    assert!(output.is_none(), "an appearance stream prints by the flag");
    assert_eq!(
        decision(&report, "annotations/flags-entry-present"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        }
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one Authorisations literal names every loss, a line each"
)]
fn a_property_its_own_schema_does_not_define_is_removed_only_with_authorisation() {
    // ISO 19005-2 section 6.6.2.3.1 requires every property to *use* the schema whose namespace
    // it names, and a packet can name a predefined namespace without using it: the XMP basic
    // schema defines `xmp:CreateDate` as a date, and this one states a sentence.
    // doc/pdf-a-conversion-limits.md section 3.9 is the reading, and it closes two of the three
    // routes out — correcting the value would be inventing content, and describing a predefined
    // schema in section 6.6.2.3.2's extension container would misrepresent it in the file. What
    // is left is removing the property, which is a loss and therefore an Ask.
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
    packet.push_str("xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ");
    packet.push_str("xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n");
    packet.push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
    packet.push_str("<xmp:CreateDate>the day we shipped it</xmp:CreateDate>\n");
    packet.push_str("<pdf:Producer>Somebody's exporter</pdf:Producer>\n");
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(report.report.exit(false, false), Exit::Refused);
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );

    let authorised = Authorisations {
        image_smoothing: false,
        metadata_property: true,
        annotation_printing: false,
        jpeg2000_colour_fallback: false,
        signature_assertion: false,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Authorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    // section 3.9's condition: the report names the property, its namespace and what was there,
    // because a removed property leaves nothing in the output to find it by.
    let removed = &conversion(&report).removed;
    assert_eq!(removed.len(), 1, "one property went: {removed:?}");
    let gone = removed.first().expect("the property that went");
    assert_eq!(gone.spelled, "xmp:CreateDate");
    assert_eq!(gone.name.namespace, "http://ns.adobe.com/xap/1.0/");
    assert_eq!(gone.stated, "the day we shipped it");

    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("the day we shipped it"),
        "the property is out of the packet, value and all"
    );
    assert!(
        written.contains("Somebody's exporter"),
        "and every other byte of the producer's packet crosses unchanged"
    );
    assert!(
        written.contains("<stEvt:action>converted</stEvt:action>"),
        "section 4.2: every Ask writes one xmpMM:History entry, which is the audit trail that \
         makes it defensible"
    );
}

/// ISO 19005-2 section 6.6.2.3.1 by restatement rather than removal (ADR 4610): the Dublin Core
/// schema defines `dc:creator` as an ordered array, and an unordered array of one item states the
/// same value as the ordered array of that item, because one item has one order. So the packet's
/// `rdf:Bag` becomes an `rdf:Seq`, nothing is cut, and the conversion needs nobody's authorisation.
/// An unordered array of two keeps the refusal: ordering its items would state an order its
/// producer did not.
#[test]
fn an_unordered_creator_of_one_is_restated_as_ordered_and_nothing_is_lost() {
    let packet = |creators: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet.push_str("<dc:creator><rdf:Bag>");
        packet.push_str(creators);
        packet.push_str("</rdf:Bag></dc:creator>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);

    let (report, output) = convert(
        &packet("<rdf:li>Ada Writer</rdf:li>"),
        target,
        Authorisations::default(),
    );
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Mechanical(Rewrite::OneItemArrayOrdered)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("one-item-creator.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    assert!(conversion(&report).removed.is_empty(), "no property went");
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<dc:creator><rdf:Seq><rdf:li>Ada Writer</rdf:li></rdf:Seq></dc:creator>"),
        "the one item crosses, in the ordered array the schema defines"
    );

    let (report, output) = convert(
        &packet("<rdf:li>Ada Writer</rdf:li><rdf:li>Bo Editor</rdf:li>"),
        target,
        Authorisations::default(),
    );
    assert!(output.is_none(), "two items have no order of their own");
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );
}

/// ISO 19005-2 section 6.6.2.3.1 by restatement rather than removal, the other way from ADR 4610
/// (ADR 6029): the Dublin Core schema defines `dc:subject` as an unordered array, and ISO 16684-1
/// section 6.3 gives an unordered array's order no meaning at all, so an ordered array of one item
/// — which has no order to lose — states the same value as the unordered array of that item. The
/// packet's `rdf:Seq` becomes an `rdf:Bag`, nothing is cut, and the conversion needs nobody's
/// authorisation. An ordered array of two keeps the refusal: its order is something its producer
/// stated, and the unordered array would say it means nothing.
#[test]
fn an_ordered_subject_of_one_is_restated_as_unordered_and_nothing_is_lost() {
    let stated = |subjects: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet.push_str("<dc:subject><rdf:Seq>");
        packet.push_str(subjects);
        packet.push_str("</rdf:Seq></dc:subject>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        packet
    };
    let packet = |subjects: &str| {
        Conforming {
            metadata: Packet::Stated(stated(subjects)),
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);

    assert!(
        pdf_archive::properties_outside_their_schema(
            stated("<rdf:li>archives</rdf:li>").as_bytes()
        )
        .iter()
        .any(|misused| misused.spelled == "dc:subject"),
        "the source fails the row at dc:subject, so the conversion below has something to answer"
    );
    let source = packet("<rdf:li>archives</rdf:li>");
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Mechanical(Rewrite::OneItemArrayUnordered)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("one-item-subject.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    assert!(conversion(&report).removed.is_empty(), "no property went");
    let restated = &conversion(&report).restated_properties;
    assert_eq!(
        restated.len(),
        1,
        "the report names the one restated: {restated:?}"
    );
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<dc:subject><rdf:Bag><rdf:li>archives</rdf:li></rdf:Bag></dc:subject>"),
        "the one item crosses, in the unordered array the schema defines"
    );

    let (report, output) = convert(
        &packet("<rdf:li>archives</rdf:li><rdf:li>records</rdf:li>"),
        target,
        Authorisations::default(),
    );
    assert!(
        output.is_none(),
        "two items carry an order the producer stated"
    );
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );
}

/// ISO 19005-2 section 6.6.2.3.1 by restatement rather than removal (ADR 4717): `xmp:ModifyDate`
/// is a `Date`, `TechNote 0010` A020 reads that as ISO 8601, and the working draft this tree holds
/// keeps one expression in one format, so `2025-01-15T02:23:57+0100` — eleven PDF/UA samples write
/// it — is refused as written. Its basic `+0100` has one reading, one hour and no minutes, so the
/// same instant written `+01:00` is in the format its date and time already chose; nothing is
/// cut, the conversion needs nobody's authorisation, and the report lists what the producer wrote.
/// A basic date beside an extended time is not restated, and keeps the refusal.
#[test]
fn a_date_whose_zone_alone_is_basic_is_restated_and_nothing_is_lost() {
    let packet = |date: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet.push_str("<xmp:MetadataDate>");
        packet.push_str(date);
        packet.push_str("</xmp:MetadataDate>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);

    let (report, output) = convert(
        &packet("2025-01-15T02:23:57+0100"),
        target,
        Authorisations::default(),
    );
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Mechanical(Rewrite::DateZoneInOneFormat)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("date-zone-in-one-format.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let conversion = conversion(&report);
    assert!(conversion.removed.is_empty(), "no property went");
    assert_eq!(
        conversion
            .restated_properties
            .iter()
            .map(|property| property.stated.as_str())
            .collect::<Vec<_>>(),
        ["2025-01-15T02:23:57+0100"],
        "the report keeps the producer's spelling"
    );
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<xmp:MetadataDate>2025-01-15T02:23:57+01:00</xmp:MetadataDate>"),
        "the same instant crosses, in the extended format of its date and time"
    );

    let (report, output) = convert(
        &packet("20250115T02:23:57+01:00"),
        target,
        Authorisations::default(),
    );
    assert!(output.is_none(), "a basic date is not respelled");
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );
}

/// ADR 6077's restatement one level down (ADR 6374): `tiff:BitsPerSample` is an ordered array of
/// `Integer`, so an item written `8.0` names the integer eight exactly as a simple value would, and
/// is written `8`, the other items and every other byte as they were. `8.5` names no integer and
/// keeps the removal. veraPDF's `6-6-2-3-1-t14-fail-c` and `6-7-2-t14-fail-c` are this shape.
#[test]
fn an_integer_arrays_item_with_a_zero_fraction_is_restated_and_nothing_is_lost() {
    let packet = |last: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:tiff=\"http://ns.adobe.com/tiff/1.0/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet
            .push_str("<tiff:BitsPerSample>\n<rdf:Seq>\n<rdf:li>8</rdf:li>\n<rdf:li>8</rdf:li>\n");
        packet.push_str("<rdf:li>");
        packet.push_str(last);
        packet.push_str("</rdf:li>\n</rdf:Seq>\n</tiff:BitsPerSample>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);
    let row = "metadata/properties-use-known-schemas";

    let (report, output) = convert(&packet("8.0"), target, Authorisations::default());
    assert_eq!(
        decision(&report, row),
        Decision::Mechanical(Rewrite::ValueInItsTypesSpelling)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(conversion(&report).removed.is_empty(), "no property went");
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<rdf:Seq>\n<rdf:li>8</rdf:li>\n<rdf:li>8</rdf:li>\n<rdf:li>8</rdf:li>\n"),
        "the item is written as its integer, in its place: {written}"
    );

    let (report, output) = convert(&packet("8.5"), target, Authorisations::default());
    assert!(output.is_none(), "8.5 names no integer");
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );
}

/// ISO 19005-2 section 6.6.2.3.1 by restatement rather than removal (ADR 6077): the XMP
/// Specification spells an `Integer` as a decimal integer and a `Boolean` as `True` or `False`.
/// `tiff:SamplesPerPixel` written `8.0` names the integer eight, and `xmpRights:Marked` written
/// `FALSE` names the value `False` names, so each is written in its type's spelling, nothing is
/// cut and nobody's authorisation is needed. `2.3` names no integer and keeps the removal.
#[test]
fn an_integer_with_a_zero_fraction_and_a_truth_value_in_other_case_are_restated_and_nothing_is_lost()
 {
    let packet = |samples: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:tiff=\"http://ns.adobe.com/tiff/1.0/\" ");
        packet.push_str("xmlns:xmpRights=\"http://ns.adobe.com/xap/1.0/rights/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet.push_str("<tiff:SamplesPerPixel>");
        packet.push_str(samples);
        packet.push_str("</tiff:SamplesPerPixel>\n");
        packet.push_str("<xmpRights:Marked>FALSE</xmpRights:Marked>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);

    let (report, output) = convert(&packet("8.0"), target, Authorisations::default());
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Mechanical(Rewrite::ValueInItsTypesSpelling)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("value-in-its-types-spelling.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let conversion = conversion(&report);
    assert!(conversion.removed.is_empty(), "no property went");
    let mut stated: Vec<&str> = conversion
        .restated_properties
        .iter()
        .map(|property| property.stated.as_str())
        .collect();
    stated.sort_unstable();
    assert_eq!(
        stated,
        ["8.0", "FALSE"],
        "the report keeps the producer's spelling"
    );
    let written = String::from_utf8_lossy(&output);
    assert!(written.contains("<tiff:SamplesPerPixel>8</tiff:SamplesPerPixel>"));
    assert!(written.contains("<xmpRights:Marked>False</xmpRights:Marked>"));

    let (report, output) = convert(&packet("2.3"), target, Authorisations::default());
    assert!(
        output.is_none(),
        "a numeral naming no integer is not rounded"
    );
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataProperty),
            rewrite: Rewrite::PropertyOutsideItsSchema,
        }
    );
}

/// ISO 19005-2 section 6.6.2.3.1 by restatement rather than removal, on the owner's answer A2229
/// (ADR 6197): the Media Management schema defines `xmpMM:VersionID` as text, and old Acrobat
/// packets state it as an ordered array of one item. The item's text is written as the simple
/// value, nothing is cut and nobody's authorisation is needed. An empty array and an array of two
/// have no single value to become, and text where the schema defines an array (`dc:creator`) is
/// the inverse shape, which would state a count the producer never wrote: all three keep the
/// removal.
/// ISO 19005-2 section 6.6.2.3.1 and ISO 32000-2 §7.9.4: an XMP date written in the PDF's own
/// date grammar names the instant §7.9.4 defines, so the converter writes that instant in ISO 8601,
/// as it writes the information dictionary's dates, and nobody's authorisation is needed. Text
/// that is not §7.9.4's date (ADR 6341) keeps the removal.
#[test]
fn a_date_in_the_pdf_grammar_is_restated_in_iso_8601_and_nothing_is_lost() {
    let packet = |created: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet.push_str("<xmp:CreateDate>");
        packet.push_str(created);
        packet.push_str("</xmp:CreateDate>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build()
    };
    let target = Target::Two(Level::B);
    let row = "metadata/properties-use-known-schemas";

    let (report, output) = convert(
        &packet("D:20221116191452+01'00"),
        target,
        Authorisations::default(),
    );
    assert_eq!(
        decision(&report, row),
        Decision::Mechanical(Rewrite::DateFromThePdfGrammar)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("date-from-the-pdf-grammar.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("2022-11-16T19:14:52"),
        "the instant, in ISO 8601"
    );
    assert!(
        !written.contains("D:20221116191452"),
        "and not in the PDF's grammar"
    );
    let conversion = conversion(&report);
    assert!(conversion.removed.is_empty(), "no property went");
    assert_eq!(conversion.restated_properties.len(), 1);

    // A `D:` that §7.9.4's grammar does not read names no instant, and keeps the removal.
    let (report, output) = convert(&packet("D:2022-11-16"), target, Authorisations::default());
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised { .. }
    ));
}

#[test]
fn a_version_stated_as_an_array_of_one_is_restated_as_its_item_and_nothing_is_lost() {
    let packet = |version: &str, creator: &str| {
        let mut packet = String::new();
        packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
        packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
        packet.push_str("xmlns:dc=\"http://purl.org/dc/elements/1.1/\" ");
        packet.push_str("xmlns:xapMM=\"http://ns.adobe.com/xap/1.0/mm/\">\n");
        packet
            .push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
        packet.push_str(version);
        packet.push_str(creator);
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
        Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build()
    };
    let version =
        |items: &str| format!("<xapMM:VersionID><rdf:Seq>{items}</rdf:Seq></xapMM:VersionID>\n");
    let target = Target::Two(Level::B);

    let (report, output) = convert(
        &packet(&version("<rdf:li>1 &amp; 2</rdf:li>"), ""),
        target,
        Authorisations::default(),
    );
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Mechanical(Rewrite::OneItemArrayAsItsItem)
    );
    let output = output.expect("nothing is lost, so it converts unauthorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("one-item-array-as-its-item.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let conversion = conversion(&report);
    assert!(conversion.removed.is_empty(), "no property went");
    assert_eq!(
        conversion.restated_properties.len(),
        1,
        "the report names the one restated: {:?}",
        conversion.restated_properties
    );
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains(">1 &amp; 2</xapMM:VersionID>"),
        "the item's text crosses as the simple value the schema defines"
    );
    assert!(!written.contains("<rdf:Seq><rdf:li>1"), "the array is gone");

    let refused = [
        packet(&version(""), ""),
        packet(&version("<rdf:li>1</rdf:li><rdf:li>2</rdf:li>"), ""),
        packet("", "<dc:creator>An author</dc:creator>\n"),
    ];
    for source in refused {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "no single value, or the inverse shape");
        assert_eq!(
            decision(&report, "metadata/properties-use-known-schemas"),
            Decision::Unauthorised {
                losses: Losses::one(Loss::MetadataProperty),
                rewrite: Rewrite::PropertyOutsideItsSchema,
            }
        );
    }
}

/// One packet describing an extension schema, with the four value-type prefixes the caller
/// chooses rather than the four ISO 19005-2 section 6.6.2.3.3's tables require.
///
/// The description is complete in every other respect: every field each table names is stated, in
/// the field namespace that table gives it, with a value. What varies between the two calls below
/// is only how the name is *spelled*, which is what section 6.6.2.2 makes load-bearing here.
fn container_packet(schema: &str, property: &str, kind: &str, field: &str) -> String {
    format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n\
         <pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n\
         </rdf:Description>\n\
         <rdf:Description rdf:about=\"\" \
         xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:{schema}=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:{property}=\"http://www.aiim.org/pdfa/ns/property#\" \
         xmlns:{kind}=\"http://www.aiim.org/pdfa/ns/type#\" \
         xmlns:{field}=\"http://www.aiim.org/pdfa/ns/field#\">\n\
         <pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\n\
         <{schema}:schema>Machines</{schema}:schema>\n\
         <{schema}:namespaceURI>http://example.invalid/ns/machines/</{schema}:namespaceURI>\n\
         <{schema}:prefix>mc</{schema}:prefix>\n\
         <{schema}:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <{property}:name>Serial</{property}:name>\n\
         <{property}:valueType>PartNumber</{property}:valueType>\n\
         <{property}:category>external</{property}:category>\n\
         <{property}:description>the machine's serial</{property}:description>\n\
         </rdf:li></rdf:Seq></{schema}:property>\n\
         <{schema}:valueType><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <{kind}:type>PartNumber</{kind}:type>\n\
         <{kind}:namespaceURI>http://example.invalid/ns/part/</{kind}:namespaceURI>\n\
         <{kind}:prefix>pt</{kind}:prefix>\n\
         <{kind}:description>a part number</{kind}:description>\n\
         <{kind}:field><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <{field}:name>Digits</{field}:name>\n\
         <{field}:valueType>Text</{field}:valueType>\n\
         <{field}:description>the digits</{field}:description>\n\
         </rdf:li></rdf:Seq></{kind}:field>\n\
         </rdf:li></rdf:Seq></{schema}:valueType>\n\
         </rdf:li></rdf:Bag></pdfaExtension:schemas>\n\
         </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
    )
}

#[test]
fn a_container_field_spelled_with_another_prefix_is_respelled_and_nothing_else_moves() {
    // ISO 19005-2 section 6.6.2.3.3's four tables each name the prefix their fields are to be
    // spelled with, and section 6.6.2.2 is what makes that a requirement rather than a
    // convenience: a prefix means nothing *except* where one is identified as required. So a
    // description stating every field its table names, in that table's own field namespace, and
    // spelling them with another prefix, is a file that says the right thing in the wrong
    // letters — and correcting the letters invents nothing.
    let source = Conforming {
        metadata: Packet::Stated(container_packet(
            "nonpdfaSchema",
            "nonpdfaProperty",
            "nonpdfaType",
            "nonpdfaField",
        )),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);

    // No authorisation, because nothing is lost: the decision is Mechanical.
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "metadata/extension-schema-container-fields"),
        Decision::Mechanical(Rewrite::ExtensionSchemaSpellings)
    );
    let output = output.expect("nothing is lost, so it converts with nothing authorised");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("nonpdfa"),
        "every name in one of the four field namespaces now carries the prefix its table requires"
    );
    assert!(
        written.contains("<pdfaSchema:schema>Machines</pdfaSchema:schema>")
            && written.contains("<pdfaProperty:name>Serial</pdfaProperty:name>")
            && written.contains("<pdfaType:type>PartNumber</pdfaType:type>")
            && written.contains("<pdfaField:name>Digits</pdfaField:name>"),
        "and each keeps the local name and the value the producer wrote: {written}"
    );
    assert!(
        written.contains("<pdfaSchema:prefix>mc</pdfaSchema:prefix>")
            && written.contains("the machine's serial"),
        "the prefixes this schema declares for its *own* namespaces are values rather than \
         spellings, and nothing touches them"
    );
}

#[test]
fn a_container_stated_as_a_sequence_is_restated_as_a_bag_and_keeps_every_description() {
    // ISO 19005-2 section 6.6.2.3.2 types `pdfaExtension:schemas` `Bag Schema`. A container
    // written as an `rdf:Seq` holds the producer's own descriptions under one claim the type does
    // not admit, that their order means something; restating it as a bag keeps every item and
    // drops only that claim, so nothing is authorised and nothing is removed (doc/adr/5941). An
    // `rdf:Alt` says its items are alternatives, which is more than an order, and stays the
    // container's discard at `metadata-property`.
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let target = Target::Two(Level::B);
    let stated = |kind: &str| {
        whole
            .replace(
                "<pdfaExtension:schemas><rdf:Bag>",
                &format!("<pdfaExtension:schemas><rdf:{kind}>"),
            )
            .replace(
                "</rdf:Bag></pdfaExtension:schemas>",
                &format!("</rdf:{kind}></pdfaExtension:schemas>"),
            )
    };
    let source = Conforming {
        metadata: Packet::Stated(stated("Seq")),
        ..Conforming::part_two()
    }
    .build();
    let failed: Vec<&str> = holds(&source, target).failures().map(|f| f.id).collect();
    assert!(
        failed.contains(&"metadata/extension-schema-container-fields"),
        "the sequence fails the container row: {failed:?}"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "metadata/extension-schema-container-fields"),
        Decision::Mechanical(Rewrite::ExtensionSchemaSpellings)
    );
    let output = output.expect("nothing is lost, so it converts with nothing authorised");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("container-seq-as-bag.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<pdfaExtension:schemas><rdf:Bag>")
            && written.contains("</rdf:Bag></pdfaExtension:schemas>"),
        "the container is a bag: {written}"
    );
    assert!(
        written.contains("<pdfaSchema:schema>Machines</pdfaSchema:schema>")
            && written.contains("<pdfaProperty:name>Serial</pdfaProperty:name>")
            && written.contains("<pdfaSchema:property><rdf:Seq>"),
        "every description stays, and the sequences inside it are their own fields' types: \
         {written}"
    );

    let source = Conforming {
        metadata: Packet::Stated(stated("Alt")),
        ..Conforming::part_two()
    }
    .build();
    let (_, output) = convert(&source, target, Authorisations::default());
    assert!(
        output.is_none(),
        "an alternative array is not restated, and its discard loses what nobody authorised"
    );
}

#[test]
fn a_category_in_other_letter_case_is_restated_as_the_value_it_names() {
    // ISO 19005-2 section 6.6.2.3.3's Table 4 types `pdfaProperty:category` a closed choice of
    // `internal` and `external`. The PDF/UA-2 samples state `Internal`: one of the two values in
    // other letter case, which names that value and no other, so it is restated in the
    // choice's own letters with nothing authorised, in either of ISO 16684-1 section 7.6's
    // spellings (doc/adr/4813). A category naming neither value states none the table admits,
    // which is the container's discard, at `metadata-property`.
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let target = Target::Two(Level::B);
    for (stated, restated) in [
        (
            "<pdfaProperty:category>External</pdfaProperty:category>",
            "<pdfaProperty:category>external</pdfaProperty:category>",
        ),
        (
            "<pdfaProperty:category>EXTERNAL</pdfaProperty:category>",
            "<pdfaProperty:category>external</pdfaProperty:category>",
        ),
    ] {
        let packet = whole.replace(
            "<pdfaProperty:category>external</pdfaProperty:category>",
            stated,
        );
        assert_ne!(packet, whole, "the category was there to restate");
        let source = Conforming {
            metadata: Packet::Stated(packet),
            ..Conforming::part_two()
        }
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, "metadata/extension-schema-container-fields"),
            Decision::Mechanical(Rewrite::ExtensionSchemaSpellings),
            "{stated}"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{stated}"
        );
        let written = String::from_utf8_lossy(&document_packet(&output)).into_owned();
        assert!(written.contains(restated), "{stated}: {written}");
    }

    // The attribute spelling on the array item, as the samples write it.
    let attribute = whole.replace(
        "<rdf:li rdf:parseType=\"Resource\">\n<pdfaProperty:name>Serial</pdfaProperty:name>\n\
         <pdfaProperty:valueType>PartNumber</pdfaProperty:valueType>\n\
         <pdfaProperty:category>external</pdfaProperty:category>\n\
         <pdfaProperty:description>the machine's serial</pdfaProperty:description>\n</rdf:li>",
        "<rdf:li pdfaProperty:name=\"Serial\" pdfaProperty:valueType=\"PartNumber\" \
         pdfaProperty:category=\"Internal\" pdfaProperty:description=\"the serial\"/>",
    );
    assert_ne!(attribute, whole, "the description was there to respell");
    let source = Conforming {
        metadata: Packet::Stated(attribute),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let written = String::from_utf8_lossy(&document_packet(&output)).into_owned();
    assert!(
        written.contains("pdfaProperty:category=\"internal\""),
        "{written}"
    );

    // A category naming neither value: the container's discard, asked of the caller.
    let neither = whole.replace(
        "<pdfaProperty:category>external</pdfaProperty:category>",
        "<pdfaProperty:category>supplied</pdfaProperty:category>",
    );
    let source = Conforming {
        metadata: Packet::Stated(neither),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "nothing is written");
    let decided = decision(&report, "metadata/extension-schema-container-fields");
    assert!(
        matches!(
            decided,
            Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::MetadataProperty)
        ),
        "{decided:?}"
    );
}

/// Trap 13's control for the test above: the same fixture spelled correctly.
///
/// An instrument that respells a packet already spelling every field with its required prefix
/// would report a rewrite over a conforming file, which `doc/adr/1006` forbids outright — so the
/// calibration is that this document is the identity conversion and the one above is not.
#[test]
fn a_container_already_spelling_every_field_correctly_is_not_rewritten() {
    let source = Conforming {
        metadata: Packet::Stated(container_packet(
            "pdfaSchema",
            "pdfaProperty",
            "pdfaType",
            "pdfaField",
        )),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    assert_eq!(
        holds(&source, target).verdict(),
        Verdict::Conforms,
        "the fixture differs from the one above only in how four prefixes are spelled"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("a conforming document converts");
    assert!(
        conversion(&report).decided.is_empty(),
        "a conforming document has nothing decided about it: {:?}",
        conversion(&report).decided
    );
    assert_eq!(output, source, "and is copied byte for byte");
}

/// A field the packet does not state is not invented: the container is discarded with the
/// properties it described, a loss the caller authorises and the file's history records.
#[test]
fn a_container_missing_a_field_outright_is_discarded_with_what_it_described() {
    // The same description with `pdfaProperty:category` taken out — the field ISO 19005-2 section
    // 6.6.2.3.3's Table 4 uses to say whether a value is derived from the document or supplied
    // from outside it. Nothing in the file answers that, so writing one would be this converter
    // inventing metadata about metadata; `doc/pdf-a-mitigations.md`'s `discard` is what is left —
    // the container goes, and the one property it described goes with it, because section
    // 6.6.2.3.1 admits a property only where its schema is described.
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let packet = whole
        .replace(
            "<pdfaProperty:category>external</pdfaProperty:category>\n",
            "",
        )
        .replace(
            "</rdf:RDF>",
            "<rdf:Description rdf:about=\"\" xmlns:mc=\"http://example.invalid/ns/machines/\" \
             xmlns:pt=\"http://example.invalid/ns/part/\">\n\
             <mc:Serial rdf:parseType=\"Resource\"><pt:Digits>42</pt:Digits></mc:Serial>\n\
             </rdf:Description>\n</rdf:RDF>",
        );
    assert_ne!(packet, whole, "the field was there to take out");
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);

    // Nothing authorised: the loss is a question put to the caller, and nothing is written.
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "nothing is written");
    let decided = decision(&report, "metadata/extension-schema-container-fields");
    assert!(
        matches!(
            decided,
            Decision::Unauthorised {
                losses,
                ..
            } if losses == Losses::one(Loss::MetadataProperty)
        ),
        "the discard is section 3.9's loss, asked of the caller: {decided:?}"
    );

    // Authorised: the container and the property go, each named, and the history says so.
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MetadataProperty);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let removed: Vec<&str> = conversion(&report)
        .removed
        .iter()
        .map(|property| property.spelled.as_str())
        .collect();
    assert_eq!(removed, vec!["pdfaExtension:schemas", "mc:Serial"]);
    let bytes = document_packet(&output);
    let read = pdf_model::xmp::Xmp::parse(&bytes).expect("it parses");
    assert!(
        read.value("http://www.aiim.org/pdfa/ns/extension/", "schemas")
            .is_none()
    );
    assert!(
        read.value("http://example.invalid/ns/machines/", "Serial")
            .is_none()
    );
    let packet = String::from_utf8(bytes).expect("the packet is UTF-8");
    assert!(
        packet.contains("6.6.2.3.3") && packet.contains("was discarded"),
        "the file's own history names the clause and the discard: {packet}"
    );
}

/// Where the field the container leaves out is the property's name, the property is described
/// nowhere and section 6.6.2.3.2's row fails beside section 6.6.2.3.3's; the discard takes the
/// property with the container, so nothing is left to describe and the discard's decision is
/// both rows' (ADR 8653).
#[test]
fn a_property_its_container_does_not_name_goes_with_the_discarded_container() {
    // ISO 19005-2 section 6.6.2.3.3's Table 4 requires `pdfaProperty:name`, and section
    // 6.6.2.3.2 requires every property a packet uses to be described: a description naming no
    // property describes none, so `mc:Serial` fails the second as well as the container the first.
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let packet = whole
        .replace("<pdfaProperty:name>Serial</pdfaProperty:name>\n", "")
        .replace(
            "</rdf:RDF>",
            "<rdf:Description rdf:about=\"\" xmlns:mc=\"http://example.invalid/ns/machines/\" \
             xmlns:pt=\"http://example.invalid/ns/part/\">\n\
             <mc:Serial rdf:parseType=\"Resource\"><pt:Digits>42</pt:Digits></mc:Serial>\n\
             </rdf:Description>\n</rdf:RDF>",
        );
    assert_ne!(packet, whole, "the name was there to take out");
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let both = |report: &Converted| {
        (
            decision(report, "metadata/extension-schema-container-fields"),
            decision(report, "metadata/extension-schemas-embedded"),
        )
    };

    // Nothing authorised: both rows are the one question the discard puts to the caller.
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "nothing is written");
    let (container, schemas) = both(&report);
    assert!(
        matches!(
            container,
            Decision::Unauthorised { losses, .. } if losses == Losses::one(Loss::MetadataProperty)
        ),
        "the discard is asked of the caller: {container:?}"
    );
    assert_eq!(
        schemas, container,
        "the description row is met by the discard or not at all"
    );

    // Authorised: the container and the property go, and the output conforms.
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MetadataProperty);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let (container, schemas) = both(&report);
    assert!(container.proceeds(), "{container:?}");
    assert_eq!(schemas, container);
    let removed: Vec<&str> = conversion(&report)
        .removed
        .iter()
        .map(|property| property.spelled.as_str())
        .collect();
    assert_eq!(removed, vec!["pdfaExtension:schemas", "mc:Serial"]);
    assert!(
        conversion(&report).described_schemas.is_empty(),
        "nothing is left for a container of this conversion's to describe"
    );
}

/// Where a container holds a complete description beside an incomplete one, only the incomplete
/// one goes, and with it only the properties nothing left describes (ADR 2131).
#[test]
fn an_incomplete_description_goes_and_the_complete_one_beside_it_stays() {
    // A second schema description in the same bag, of a tools namespace, whose one property
    // states no `pdfaProperty:category` — which ISO 19005-2 section 6.6.2.3.3's Table 4 requires
    // and nothing in the file supplies. The first description is complete, so the properties of
    // its namespace are still described once the second goes.
    let tools = "<rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaSchema:schema>Tools</pdfaSchema:schema>\n\
         <pdfaSchema:namespaceURI>http://example.invalid/ns/tools/</pdfaSchema:namespaceURI>\n\
         <pdfaSchema:prefix>tl</pdfaSchema:prefix>\n\
         <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaProperty:name>Name</pdfaProperty:name>\n\
         <pdfaProperty:valueType>Text</pdfaProperty:valueType>\n\
         <pdfaProperty:description>the tool's name</pdfaProperty:description>\n\
         </rdf:li></rdf:Seq></pdfaSchema:property>\n\
         </rdf:li>";
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let packet = whole
        .replace(
            "</rdf:li></rdf:Bag></pdfaExtension:schemas>",
            &format!("</rdf:li>\n{tools}</rdf:Bag></pdfaExtension:schemas>"),
        )
        .replace(
            "</rdf:RDF>",
            "<rdf:Description rdf:about=\"\" xmlns:mc=\"http://example.invalid/ns/machines/\" \
             xmlns:pt=\"http://example.invalid/ns/part/\" \
             xmlns:tl=\"http://example.invalid/ns/tools/\">\n\
             <mc:Serial rdf:parseType=\"Resource\"><pt:Digits>42</pt:Digits></mc:Serial>\n\
             <tl:Name>lathe</tl:Name>\n\
             </rdf:Description>\n</rdf:RDF>",
        );
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MetadataProperty);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let removed: Vec<(&str, &str)> = conversion(&report)
        .removed
        .iter()
        .map(|property| (property.spelled.as_str(), property.stated.as_str()))
        .collect();
    assert_eq!(
        removed,
        vec![
            (
                "pdfaExtension:schemas",
                "the schema description of http://example.invalid/ns/tools/"
            ),
            ("tl:Name", "lathe"),
        ]
    );
    let read = pdf_model::xmp::Xmp::parse(&document_packet(&output)).expect("it parses");
    assert!(
        read.value("http://www.aiim.org/pdfa/ns/extension/", "schemas")
            .is_some(),
        "the container stays"
    );
    assert!(
        read.value("http://example.invalid/ns/machines/", "Serial")
            .is_some(),
        "and the property its complete description describes stays with it"
    );
    assert!(
        read.value("http://example.invalid/ns/tools/", "Name")
            .is_none()
    );
}

/// TCPDF's description of Adobe's PDF schema: a namespace, a prefix and a name, and no
/// `pdfaSchema:property`, which ISO 19005-2 section 6.6.2.3.3's Table 3 lists.
const PDF_SCHEMA_DESCRIBED_EMPTY: &str = "<rdf:li rdf:parseType=\"Resource\">\n\
     <pdfaSchema:namespaceURI>http://ns.adobe.com/pdf/1.3/</pdfaSchema:namespaceURI>\n\
     <pdfaSchema:prefix>pdf</pdfaSchema:prefix>\n\
     <pdfaSchema:schema>Adobe PDF Schema</pdfaSchema:schema>\n\
     </rdf:li>";

/// The packet stating `pdf:Keywords` beside the container, with `bag` as the container's items.
fn keywords_beside(bag: &str) -> String {
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let start = whole
        .find("<pdfaExtension:schemas><rdf:Bag>")
        .expect("the packet states its container");
    let end = whole
        .find("</rdf:Bag></pdfaExtension:schemas>")
        .expect("the container closes");
    format!(
        "{}<pdfaExtension:schemas><rdf:Bag>{bag}{}",
        whole.get(..start).expect("a position found in the text"),
        whole.get(end..).expect("a position found in the text"),
    )
    .replace(
        "</rdf:RDF>",
        "<rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n\
         <pdf:Keywords>lathe, mill</pdf:Keywords>\n\
         </rdf:Description>\n</rdf:RDF>",
    )
}

/// The authorised conversion of `packet` to 2b, the properties its report names as removed, and
/// whether the output still states `pdf:Keywords`.
fn discarded_beside_keywords(packet: String) -> (Vec<(String, String)>, bool) {
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MetadataProperty);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let removed = conversion(&report)
        .removed
        .iter()
        .map(|property| (property.spelled.clone(), property.stated.clone()))
        .collect();
    let read = pdf_model::xmp::Xmp::parse(&document_packet(&output)).expect("it parses");
    let kept = read.text("http://ns.adobe.com/pdf/1.3/", "Keywords") == Some("lathe, mill");
    (removed, kept)
}

/// A property of a predefined schema stays when the incomplete description of its namespace goes
/// (ADR 9294).
///
/// ISO 19005-2 section 6.6.2.3.1 admits a property of a schema the XMP Specification predefines
/// whether or not any container describes it, and `pdf:Keywords` is one of Adobe's PDF schema's
/// three. The description beside the complete one leaves out `pdfaSchema:property`, so it goes;
/// what it named stays admitted, so it stays.
#[test]
fn a_predefined_property_stays_when_the_description_of_its_namespace_goes() {
    let machines = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let start = machines
        .find("<pdfaExtension:schemas><rdf:Bag>")
        .expect("the packet states its container")
        + "<pdfaExtension:schemas><rdf:Bag>".len();
    let end = machines
        .find("</rdf:Bag></pdfaExtension:schemas>")
        .expect("the container closes");
    let complete = machines
        .get(start..end)
        .expect("a position found in the text");
    let (removed, kept) = discarded_beside_keywords(keywords_beside(&format!(
        "{complete}\n{PDF_SCHEMA_DESCRIBED_EMPTY}"
    )));
    assert_eq!(
        removed,
        vec![(
            "pdfaExtension:schemas".to_owned(),
            "the schema description of http://ns.adobe.com/pdf/1.3/".to_owned()
        )]
    );
    assert!(
        kept,
        "pdf:Keywords is the XMP Specification's, described or not"
    );
}

/// The same where that description is the container's only one, so the whole container goes
/// (ADR 9294).
#[test]
fn a_predefined_property_stays_when_the_whole_container_goes() {
    let (removed, kept) = discarded_beside_keywords(keywords_beside(PDF_SCHEMA_DESCRIBED_EMPTY));
    let spelled: Vec<&str> = removed
        .iter()
        .map(|(spelled, _)| spelled.as_str())
        .collect();
    assert_eq!(spelled, vec!["pdfaExtension:schemas"]);
    assert!(
        kept,
        "pdf:Keywords is the XMP Specification's, described or not"
    );
}

/// A property typed by a name neither the XMP Specification nor its own schema description
/// defines takes that description out, with what only it described, under the container's loss
/// (ADR 4918).
#[test]
fn a_description_typing_a_property_by_an_undefined_name_goes_with_what_it_described() {
    // ISO 19005-2 section 6.6.2.3.3 draws a property's value type from the XMP Specification or
    // from the custom types the same extension schema defines. The tools description is complete
    // but types its one property `mailaddress`, which neither defines; nothing in the file says
    // what type the producer meant, so the description goes as an incomplete one does (ADR 2131)
    // and the complete one beside it stays.
    let tools = "<rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaSchema:schema>Tools</pdfaSchema:schema>\n\
         <pdfaSchema:namespaceURI>http://example.invalid/ns/tools/</pdfaSchema:namespaceURI>\n\
         <pdfaSchema:prefix>tl</pdfaSchema:prefix>\n\
         <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaProperty:name>Name</pdfaProperty:name>\n\
         <pdfaProperty:valueType>mailaddress</pdfaProperty:valueType>\n\
         <pdfaProperty:category>external</pdfaProperty:category>\n\
         <pdfaProperty:description>the tool's owner</pdfaProperty:description>\n\
         </rdf:li></rdf:Seq></pdfaSchema:property>\n\
         </rdf:li>";
    let whole = container_packet("pdfaSchema", "pdfaProperty", "pdfaType", "pdfaField");
    let packet = whole
        .replace(
            "</rdf:li></rdf:Bag></pdfaExtension:schemas>",
            &format!("</rdf:li>\n{tools}</rdf:Bag></pdfaExtension:schemas>"),
        )
        .replace(
            "</rdf:RDF>",
            "<rdf:Description rdf:about=\"\" xmlns:mc=\"http://example.invalid/ns/machines/\" \
             xmlns:pt=\"http://example.invalid/ns/part/\" \
             xmlns:tl=\"http://example.invalid/ns/tools/\">\n\
             <mc:Serial rdf:parseType=\"Resource\"><pt:Digits>42</pt:Digits></mc:Serial>\n\
             <tl:Name>someone@example.invalid</tl:Name>\n\
             </rdf:Description>\n</rdf:RDF>",
        );
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let before = holds(&source, target);
    assert!(
        before
            .render()
            .contains("extension-property-value-types-are-defined"),
        "the source fails the row: {}",
        before.render()
    );

    // Nothing authorised: the cut is section 3.9's loss, asked of the caller.
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "nothing is written");
    let decided = decision(
        &report,
        "metadata/extension-property-value-types-are-defined",
    );
    assert!(
        matches!(
            decided,
            Decision::Unauthorised {
                losses,
                ..
            } if losses == Losses::one(Loss::MetadataProperty)
        ),
        "{decided:?}"
    );

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::MetadataProperty);
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("undefined-value-type.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let removed: Vec<&str> = conversion(&report)
        .removed
        .iter()
        .map(|property| property.spelled.as_str())
        .collect();
    assert_eq!(removed, vec!["pdfaExtension:schemas", "tl:Name"]);
    let read = pdf_model::xmp::Xmp::parse(&document_packet(&output)).expect("it parses");
    assert!(
        read.value("http://example.invalid/ns/machines/", "Serial")
            .is_some(),
        "the complete description's property stays"
    );
    assert!(
        read.value("http://example.invalid/ns/tools/", "Name")
            .is_none()
    );
}

#[test]
fn a_form_xobjects_opi_and_postscript_passthrough_are_removed() {
    // ISO 19005-2 section 6.2.9.1 forbids /OPI on a form XObject, and forbids the two keys PDF
    // 2.0 does not define at all: a /PS stream and a /Subtype2 of PS. ISO 32000-1's 8.8.2 says
    // a PostScript fragment has no effect when the document is viewed on screen or printed to a
    // non-PostScript device, so removing it takes nothing off the page.
    //
    // A part 2 target, because part 4 states only the /OPI half — the target is what decides
    // which requirements bind, and this is the case where they differ.
    let source = Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 1 1] /Resources << >> /OPI << >> \
                 /Subtype2 /PS /PS 7 0 R /Length 0",
                b"",
            ))
            .into_owned(),
            String::from_utf8_lossy(&stream("/Length 0", b"")).into_owned(),
        ],
        resources: "/XObject << /Fm0 6 0 R >>".to_owned(),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), print_statements_go());
    let conversion = conversion(&report);
    assert_eq!(
        decision(&report, "graphics/no-form-xobject-opi"),
        Decision::Authorised {
            losses: Losses::one(Loss::PostscriptForPrint),
            rewrite: Rewrite::FormOpi,
        },
        "{:?}",
        conversion.decided
    );
    assert_eq!(
        decision(
            &report,
            "graphics/no-postscript-passthrough-in-a-form-xobject"
        ),
        Decision::Authorised {
            losses: Losses::one(Loss::PostscriptForPrint),
            rewrite: Rewrite::FormPostScript,
        }
    );
    let output = output.expect("the document converts");
    // Outside the packet: the history entry names what went (ADR 9278).
    let text = outside_the_packet(&output);
    assert!(!text.contains("/OPI") && !text.contains("/Subtype2") && !text.contains("/PS "));
}

#[test]
fn a_postscript_xobject_no_page_invokes_is_exempt_rather_than_dropped() {
    // ISO 19005-2 section 6.2.9.3 forbids a PostScript XObject, and the converter can remove one
    // (ADR 0947). **Section 6.2.2's exemption answers first** (ADR 1021): a named resource no
    // content stream references is not judged, and a PostScript XObject is the one kind no viewer
    // ever draws: ISO 32000-1:2008, 8.8.2 — the edition part 2 delegates to, and the only one that
    // has them at all, since ISO 32000-2 8.8.1 names two kinds of XObject and not this — says its
    // fragments "shall have no effect either when viewing the document on-screen or when printing
    // it to a non-PostScript device". So no page invokes one and the entry is always exempt.
    //
    // The drawn case is `an_invoked_postscript_xobject_is_written_as_a_form_that_draws_nothing`
    // two hundred lines down.
    let source = Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream("/Type /XObject /Subtype /PS /Length 1", b" "))
                .into_owned(),
        ],
        resources: "/XObject << /Ps0 6 0 R >>".to_owned(),
        // Deliberately nothing rather than left to the builder, for the reason above.
        contents: Some((String::new(), Vec::new())),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        !conversion(&report)
            .decided
            .iter()
            .any(|decided| decided.requirement == "graphics/no-postscript-xobjects"),
        "a resource no page invokes is exempt, so the row does not fail and nothing is decided"
    );
    let output = output.expect("the document converts");
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("/Subtype /PS"),
        "and the object stays, because the conversion is the identity (ADR 1006)"
    );
}

#[test]
fn a_requirement_this_converter_cannot_meet_refuses_by_name_and_writes_nothing() {
    // ISO 19005-4 section 6.2.2 forbids an operator the base standard does not define. What a
    // page means with one is this reader's tolerance rather than the standard's, and removing it
    // edits the producer's content stream — ADR 0816's fence — so this converter says which
    // requirement it could not meet rather than writing a file that claims to have met it.
    let source = Conforming {
        contents: Some((
            String::new(),
            b"0 0 1 rg nonsense 10 10 50 50 re f".to_vec(),
        )),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "no file is written");
    assert_eq!(report.report.exit(false, false), Exit::Refused);
    assert!(matches!(
        decision(&report, "graphics/only-operators-the-base-standard-defines"),
        Decision::Refused(_)
    ));
    let declined = report
        .report
        .refused
        .first()
        .expect("the refusal is named beside the report");
    assert!(
        declined
            .subject
            .contains("graphics/only-operators-the-base-standard-defines"),
        "and it names the requirement and its clause: {}",
        declined.subject
    );
    assert!(declined.subject.contains("ISO 19005-4 section 6.2.2"));
}

#[test]
fn the_report_carries_what_the_verdict_does_not_cover() {
    // doc/pdf-a-conversion-limits.md section 7: "A pass is relative to a stated list", and the
    // list is printed with the verdict. `doc/questions/A20` adds that the reason may never be
    // softened, so the conversion carries the validator's own sentence rather than a summary of it.
    let (report, _) = to_part_four(&Conforming::default().build());
    let conversion = conversion(&report);
    assert!(
        !conversion.not_checked.is_empty(),
        "this crate does not check everything, and says which"
    );
    let held = holds(&Conforming::default().build(), Target::Four(Flavour::Plain));
    for judgement in held.unchecked() {
        let carried = conversion
            .not_checked
            .iter()
            .find(|row| row.requirement == judgement.id)
            .expect("every unchecked requirement reaches the conversion's report");
        let Outcome::Unchecked(why) = judgement.outcome else {
            unreachable!("`unchecked` yields only unchecked rows");
        };
        assert_eq!(carried.because, why, "word for word");
        assert_eq!(carried.citation, judgement.citation);
    }
}

#[test]
fn every_requirement_the_decision_table_answers_is_one_the_validator_states() {
    // The decision table is keyed by `pdf_archive`'s identifiers, and a typo in one would not
    // fail to compile: it would quietly become a requirement nobody answers, which this verb
    // then refuses. So the two tables are compared here, where a typo is a failing test rather
    // than a document that cannot be converted for a reason nobody can see.
    let mut stated: Vec<&'static str> = Vec::new();
    for target in Target::ALL {
        for requirement in pdf_archive::table::binding(target) {
            stated.push(requirement.id);
        }
    }
    for answered in pdf_archive_convert::answered() {
        assert!(
            stated.contains(&answered),
            "{answered} is answered by the converter and stated by no requirement"
        );
    }
    // The same trap, one table over: a refusal keyed by a name no requirement carries is a
    // refusal nobody ever reads, and the document gets the generic "a later slice owes this"
    // instead of the argument that was written for it.
    for refused in pdf_archive_convert::refused_by_name() {
        assert!(
            stated.contains(&refused),
            "{refused} is refused by name and stated by no requirement"
        );
    }
}

#[test]
fn the_unconsidered_requirements_are_the_ones_this_file_names() {
    // The coverage ratchet, in `doc/todo/00`'s shape: equality in both directions rather than a
    // ceiling. A requirement that reaches none of `decision.rs`'s three tables is answered with
    // the catch-all sentence — "this converter does not yet meet this requirement" — which is
    // true of every gap and informative about none, so the set of requirements in that state is
    // held where it is. Arriving fails the build on arrival; leaving means striking the line in
    // the commit that answered it.
    //
    // The corpus cannot do this job: it ranks requirements by how many documents exercise them,
    // and a requirement no document in the corpus exercises is invisible to it. `CLAUDE.md`'s
    // two denominators, and this is the one whose denominator is the specification.
    let named: BTreeSet<&str> = include_str!("archive_unconsidered.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let found: BTreeSet<&str> = pdf_archive_convert::unconsidered()
        .into_iter()
        .map(|requirement| requirement.id)
        .collect();
    let arrived: Vec<&&str> = found.difference(&named).collect();
    let left: Vec<&&str> = named.difference(&found).collect();
    assert!(
        arrived.is_empty(),
        "these requirements have no considered answer and archive_unconsidered.txt does not \
         name them: {arrived:?}. Give each one a row in its family's module under archive/decision/ — a remedy, a refusal with \
         its own argument, or a not-built-yet that names what it waits on — or add it here."
    );
    assert!(
        left.is_empty(),
        "archive_unconsidered.txt names requirements that now have a considered answer: \
         {left:?}. Strike them from the file."
    );
}

#[test]
fn the_json_report_names_the_target_the_decisions_and_the_outcome() {
    // RFC 0002 section 4.5's report, and `doc/adr/0927`'s condition: what was written is *named
    // in the report the conversion produces*, per document, rather than inferable from a diff.
    let source = Conforming {
        catalog: "/Requirements [<< /Type /Requirement /S /EnableJavaScripts >>]".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, _) = to_part_four(&source);
    let json = report.to_json().render();
    for expected in [
        "\"archive\"",
        "\"target\": \"PDF/A-4\"",
        "\"requirement\": \"document-requirements/no-requirements-dictionary\"",
        "\"clause\": \"ISO 19005-4 section 6.12\"",
        "\"decision\": \"mechanical\"",
        "\"rewrite\": \"requirements-dictionary\"",
        "\"conforms\": true",
        "\"not_checked\"",
    ] {
        assert!(
            json.contains(expected),
            "the report is missing {expected}:\n{json}"
        );
    }
}

#[test]
fn an_invoked_postscript_xobject_is_written_as_a_form_that_draws_nothing() {
    // ISO 19005-2 section 6.2.9.3 forbids a PostScript XObject, and the `Do` that names it may not
    // be edited (doc/pdf-a-conversion-limits.md section 5.2) — so the object keeps its number and
    // becomes §8.10's form with no content: it draws what it drew, which ISO 32000-1 8.8.2 says is
    // nothing on a screen, and the name stays defined, which removing the object would have broken
    // (`doc/adr/2115`). veraPDF's `6-2-9-3-t01-fail-a` is this shape.
    let source = Conforming {
        objects: vec![
            String::from_utf8_lossy(&stream("/Type /XObject /Subtype /PS /Length 0", b""))
                .into_owned(),
        ],
        resources: "/XObject << /Ps0 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"/Ps0 Do".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, print_statements_go());
    assert_eq!(
        decision(&report, "graphics/no-postscript-xobjects").rewrite(),
        Some(Rewrite::PostScriptXObject)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let resources = document
        .get_key(&page.dict, "Resources")
        .as_dict()
        .cloned()
        .expect("the page's resources");
    let forms = document
        .get_key(&resources, "XObject")
        .as_dict()
        .cloned()
        .expect("the XObject subdictionary");
    let form = document.get_key(&forms, "Ps0");
    let form = form.as_stream().expect("the name still names a stream");
    assert_eq!(
        document
            .get_key(&form.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Form".to_vec())
    );
    assert!(form.data.is_empty(), "a form with no content draws nothing");
}

#[test]
fn an_object_the_catalog_cannot_reach_is_not_carried_by_a_rewrite_and_is_by_a_copy() {
    // §7.5.5's Table 15 makes `/Root` "( Required; shall be an indirect reference ) The catalog
    // dictionary for the PDF file" and §7.7.2's Table 28 makes the catalog "the root of a
    // document's object hierarchy". An object no path from that root reaches is one no reader of
    // the output can ask for, so the *rewrite* does not carry it — and this is written down
    // because it is the one way a rewritten output holds less than the input without a decision
    // saying so. A source that already conforms is not rewritten at all: it is copied byte for
    // byte (ADR 1006), orphan included, because the one conversion that cannot regress a
    // requirement is the one that changes no byte.
    let conforming = Conforming {
        objects: vec!["<< /Unreachable true >>".to_owned()],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&conforming);
    let output = output.expect("the document converts");
    assert_eq!(
        output, conforming,
        "a conforming source is the identity conversion"
    );
    assert!(String::from_utf8_lossy(&output).contains("Unreachable"));
    assert!(
        conversion(&report).decided.is_empty(),
        "nothing was decided, because nothing failed"
    );

    // The same orphan behind a header the target refuses: the rewrite runs, and prunes.
    let rewritten = Conforming {
        header: Some("%PDF-1.7"),
        objects: vec!["<< /Unreachable true >>".to_owned()],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&rewritten);
    assert_eq!(
        decision(&report, "file-structure/file-header"),
        Decision::Mechanical(Rewrite::FileHeader)
    );
    let output = output.expect("the document converts");
    assert!(!String::from_utf8_lossy(&output).contains("Unreachable"));
}

#[test]
fn the_targets_are_all_six_and_the_verb_takes_each_of_them() {
    // `doc/pdf-a-conversion-limits.md` section 9: a user whose deposit rule names one target
    // cannot be answered with "use another one", so every target `pdf_archive` knows is selectable
    // here. What each *does* about a given document differs, and that is the report's business;
    // what this asserts is that none of them is unreachable.
    for target in Target::ALL {
        let (report, _) = convert(
            &Conforming::default().build(),
            target,
            Authorisations::default(),
        );
        assert_eq!(conversion(&report).target, target);
    }
}

#[test]
fn every_loss_has_a_word_a_caller_can_authorise_it_by() {
    for loss in Loss::ALL {
        assert_eq!(Loss::parse(loss.word()), Some(loss));
        let mut authorisations = Authorisations::default();
        assert!(!authorisations.grants(loss));
        authorisations.authorise(loss);
        assert!(authorisations.grants(loss));
    }
    assert_eq!(Loss::parse("everything"), None);
}

/// The `desc` and `cprt` tags `data/icc/PROVENANCE.md` read out of the shipped RGB profile by
/// hand.
///
/// Repeated here rather than imported so that a change to the shipped file fails a test in the
/// crate that embeds it as well as in the one that reads it.
const SHIPPED_PROFILE: (&str, &str) =
    ("sRGB2014", "Copyright International Color Consortium, 2015");

/// The same two tags of the shipped CMYK profile, read out of it by hand the same way.
///
/// The `cprt` text is the whole of the profile's licence, and `doc/questions/A18`'s second
/// sentence is why a test asserts it reaches a person: whoever embeds this profile is shipping
/// the terms `IDEAlliance` set with it.
const SHIPPED_CMYK_PROFILE: (&str, &str) = (
    "GRACoL2006_Coated1v2.icc",
    "Copyright X-Rite, Inc.. This profile is made available by IDEAlliance, with permission of \
     X-Rite, Inc., and may be used, embedded, exchanged, and shared without restriction.  It may \
     not be altered, or sold without written permission of IDEAlliance.",
);

/// The `desc` of the profile this program writes of its own assumed inks (`doc/adr/2700`).
const ASSUMED_INKS_PROFILE: &str =
    "quorra assumed process inks: DeviceCMYK as this renderer draws it, not a physical press";

/// A page that paints in `DeviceRGB`, which is the commonest reason a document needs an output
/// intent at all.
///
/// §8.6.8's `rg` "shall set the colour space to `DeviceRGB` … and set the colour to use for
/// filling operations", so this content selects the space the colour subclauses restrict.
fn paints_in_device_rgb() -> (String, Vec<u8>) {
    (String::new(), b"1 0 0 rg 0 0 10 10 re f".to_vec())
}

/// A page that paints in **both** device spaces, which one destination profile cannot license.
///
/// ISO 19005-2 section 6.2.3 and ISO 19005-4 section 6.2.3 make every entry of one
/// `OutputIntents` array name the same destination profile object, and section 6.2.4.3 of each
/// licenses a device space only through a profile of that space's own family. So this page is the
/// fixture for the one decision `prepare::colour_and_graphics::shipped_for` has to take and
/// `doc/adr/1153` argues.
fn paints_in_both_device_spaces() -> (String, Vec<u8>) {
    (
        String::new(),
        b"1 0 0 rg 0 0 10 10 re f 0 0 0 1 k 10 10 10 10 re f".to_vec(),
    )
}

/// The output intent dictionary a converted file states, where it states one.
fn output_intent(bytes: &[u8]) -> pdf_syntax::object::Dictionary {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT)
        .expect("a converted document opens");
    let catalog = document.catalog().expect("a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    let entries = intents.as_array().expect("an OutputIntents array");
    let entry = entries.first().expect("one entry");
    document
        .resolve(entry)
        .as_dict()
        .cloned()
        .expect("an output intent dictionary")
}

#[test]
fn a_device_rgb_page_gains_the_shipped_output_intent_and_the_report_says_what_that_asserts() {
    // ISO 19005-4 section 6.2.4.3 licenses DeviceRGB through a PDF/A output intent holding an RGB
    // destination profile, and section 6.2.3 requires that intent's /S to be GTS_PDFA1.
    // `doc/questions/A18` allows shipping the profile *and attaches the condition this test is
    // about*: the report says that adding one reinterprets the marks already in the file.
    let source = Conforming {
        contents: Some(paints_in_device_rgb()),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let decided = decision(
        &report,
        "graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent",
    );
    let Decision::Stated {
        rewrite,
        reinterprets,
    } = decided
    else {
        panic!("an output intent states an interpretation rather than losing nothing: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::OutputIntent);
    assert!(
        reinterprets.contains("colour-manages"),
        "the sentence a reader is owed: {reinterprets}"
    );

    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let intent = output_intent(&output);
    assert_eq!(
        intent
            .get("S")
            .and_then(|value| value.as_name())
            .map(|name| name.as_bytes().to_vec()),
        Some(b"GTS_PDFA1".to_vec()),
        "the value both parts' section 6.2.3 makes a PDF/A output intent"
    );
    assert_eq!(
        intent
            .get("OutputConditionIdentifier")
            .and_then(pdf_syntax::Object::as_string),
        Some(&b"Custom"[..]),
        "§14.11.5's own word for a production condition that is not a recognised standard"
    );

    let profile = conversion(&report)
        .profile
        .as_ref()
        .expect("the report names the profile the intent embeds");
    assert_eq!(profile.describes.as_deref(), Some(SHIPPED_PROFILE.0));
    assert_eq!(
        profile.copyright.as_deref(),
        Some(SHIPPED_PROFILE.1),
        "doc/pdf-a-conversion-limits.md section 10.1: whose profile this is, read out of the \
         profile"
    );
    assert_eq!(profile.space, "RGB");
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains(SHIPPED_PROFILE.1),
        "the copyright tag is in the report a person reads:\n{rendered}"
    );
}

#[test]
fn a_device_cmyk_page_gains_the_shipped_cmyk_intent_and_the_report_carries_its_licence() {
    // ISO 19005-4 section 6.2.4.3 licenses DeviceCMYK through a PDF/A output intent whose
    // destination profile is CMYK, and section 6.2.3 requires that profile to be an output or a
    // monitor profile over grey, RGB or CMYK. `doc/questions/A18` says to ship the standard
    // profile with a flag to override it, and `doc/adr/1153` decides which one: a document whose
    // unlicensed device colour is CMYK and none of it RGB gets the CMYK profile rather than the
    // RGB one, because one document takes one destination profile. The shipped press is the one a
    // profile accepting an assumed press gets (A780, `doc/adr/2701`), and its licence is reported.
    let source = Conforming {
        contents: Some(paints_in_device_cmyk()),
        ..Conforming::default()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PressAssumed);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    let decided = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent",
    );
    let Decision::Stated {
        rewrite,
        reinterprets,
    } = decided
    else {
        panic!("a CMYK destination profile answers the clause outright: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::OutputIntent);
    assert!(
        reinterprets.contains("colour-manages"),
        "`doc/questions/A18`'s second sentence, said of the marks already in the file: \
         {reinterprets}"
    );

    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms,
        "the output is held to the target again:\n{}",
        holds(&output, Target::Four(Flavour::Plain)).render()
    );
    let intent = output_intent(&output);
    assert_eq!(
        intent
            .get("S")
            .and_then(|value| value.as_name())
            .map(|name| name.as_bytes().to_vec()),
        Some(b"GTS_PDFA1".to_vec()),
        "the value both parts' section 6.2.3 makes a PDF/A output intent"
    );

    let profile = conversion(&report)
        .profile
        .as_ref()
        .expect("the report names the profile the intent embeds");
    assert_eq!(profile.source.word(), "shipped");
    assert_eq!(profile.describes.as_deref(), Some(SHIPPED_CMYK_PROFILE.0));
    assert_eq!(profile.space, "CMYK");
    assert_eq!(
        profile.copyright.as_deref(),
        Some(SHIPPED_CMYK_PROFILE.1),
        "doc/pdf-a-conversion-limits.md section 10.1: whose profile this is, read out of the \
         profile"
    );
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains(SHIPPED_CMYK_PROFILE.1),
        "the licence is in the report a person reads:\n{rendered}"
    );
    assert!(
        !rendered.contains(SHIPPED_PROFILE.0),
        "and the RGB profile is not what was embedded:\n{rendered}"
    );
    // The machine-readable half carries the same four facts, because a pipeline archiving in bulk
    // reads this and not the prose.
    let json = report.to_json().render();
    for expected in [
        "\"icc_profile\"",
        "\"shipped\"",
        SHIPPED_CMYK_PROFILE.0,
        "IDEAlliance",
        "\"CMYK\"",
    ] {
        assert!(
            json.contains(expected),
            "the JSON is missing {expected}:\n{json}"
        );
    }
}

#[test]
fn a_page_in_both_device_spaces_takes_the_rgb_profile_and_the_assumed_inks_as_its_default_cmyk() {
    // The decision `doc/adr/1153` takes, at the one fixture that forces it. ISO 19005-4 section
    // 6.2.3 makes every entry of one OutputIntents array name the same destination profile
    // object, so this page's two device spaces cannot both be licensed by output intents; section
    // 6.2.4.3's other licence for DeviceCMYK is a *device independent* DefaultCMYK, where ISO
    // 19005-2's also admits a DeviceN-based one. So the RGB row takes the intent, and the CMYK row
    // takes a DefaultCMYK over the profile of the inks this renderer drew it through, a statement
    // and no loss (`doc/adr/2747`).
    let source = Conforming {
        contents: Some(paints_in_both_device_spaces()),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let rgb = decision(
        &report,
        "graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent",
    );
    assert_eq!(
        rgb.rewrite(),
        Some(Rewrite::OutputIntent),
        "the RGB row is the intent's: {rgb:?}"
    );
    let cmyk = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent",
    );
    let Decision::Stated { rewrite, .. } = cmyk else {
        panic!("the CMYK row is the default's: {cmyk:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
}

#[test]
fn a_supplied_profile_is_the_one_embedded_and_its_copyright_tag_is_reported() {
    // doc/pdf-a-conversion-limits.md section 10.1: the ICC's guidance is that a profile's terms of
    // use live in its `cprt` tag, so a user embedding somebody else's profile is told whose it is.
    // The profile supplied here is the shipped one, which is the only ICC profile this tree may
    // redistribute — what the test establishes is that a *supplied* profile is read the same way
    // and reported as supplied.
    let source = Conforming {
        contents: Some(paints_in_device_rgb()),
        ..Conforming::default()
    }
    .build();
    let sinks = MemorySinks::new();
    let profile: std::sync::Arc<[u8]> = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the shipped profile is in the tree")
    .into();
    let report = pdf_archive_convert::convert(
        &ArchivePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            target: Target::Four(Flavour::Plain),
            authorised: Authorisations::default(),
            profile: Some(profile),
            press: None,
            substitute_fonts: true,
            supplied_fonts: std::collections::BTreeMap::new(),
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
            external_data: std::collections::BTreeMap::new(),
            clock: pdf_archive_convert::Clock::System,
            source_modified: None,
            envelope: None,
        },
        &[&Source::new(source)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let stated = conversion(&report)
        .profile
        .as_ref()
        .expect("a profile is reported");
    assert_eq!(stated.source.word(), "supplied");
    assert_eq!(stated.copyright.as_deref(), Some(SHIPPED_PROFILE.1));
    assert!(
        sinks.into_outputs().pop().is_some(),
        "the document converts"
    );
}

#[test]
fn a_destination_profile_the_file_already_holds_is_shared_rather_than_doubled() {
    // ISO 19005-2 section 6.2.3 and ISO 19005-4 section 6.2.3: where an OutputIntents array holds
    // more than one entry, every entry that states a DestOutputProfile states the same indirect
    // object. So a file holding a PDF/X intent over an RGB profile gets a PDF/A entry naming
    // *that* object, and a converter that embedded a second profile beside it would break the
    // requirement it was trying to meet.
    let icc = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the shipped profile is in the tree");
    // §7.4.2's ASCIIHexDecode, so that the fixture's object bodies stay text — which is also how
    // §14.11.5's own EXAMPLE writes a profile stream.
    let mut hex = String::new();
    for byte in &icc {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let source = Conforming {
        contents: Some(paints_in_device_rgb()),
        catalog: "/OutputIntents [ << /Type /OutputIntent /S /GTS_PDFX \
                  /OutputConditionIdentifier (Custom) /DestOutputProfile 6 0 R >> ]"
            .to_owned(),
        objects: vec![
            String::from_utf8_lossy(&stream(
                &format!("/N 3 /Filter /ASCIIHexDecode /Length {}", hex.len()),
                hex.as_bytes(),
            ))
            .into_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(
        conversion(&report)
            .profile
            .as_ref()
            .map(|profile| profile.source.word()),
        Some("already-in-the-file"),
        "the report says the profile was not this conversion's choice"
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let entries = document.get_key(&catalog, "OutputIntents");
    let entries = entries.as_array().expect("an array").to_vec();
    assert_eq!(entries.len(), 2, "the producer's entry and the one added");
    let named: Vec<_> = entries
        .iter()
        .filter_map(|entry| document.resolve(entry).as_dict().cloned())
        .filter_map(|entry| {
            entry
                .get("DestOutputProfile")
                .and_then(pdf_syntax::Object::as_reference)
        })
        .collect();
    assert_eq!(named.len(), 2, "both entries state a destination profile");
    assert_eq!(
        named.first(),
        named.get(1),
        "and they state the same object, which is what section 6.2.3 requires"
    );
}

#[test]
fn a_packet_claiming_another_part_is_edited_in_place_and_keeps_its_other_properties() {
    // ISO 19005-4 section 6.7.3 requires a part number of 4 and a revision year; the fixture's
    // part 2 packet states neither. What this test is really about is the *other* property: a
    // producer's `pdf:Producer` is metadata somebody wrote deliberately, and a conversion that
    // rebuilt the packet from this tree's own reading of it would drop what that reading drops.
    let source = Conforming {
        metadata: Packet::Stated(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" \
             xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" \
             xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n\
             <pdf:Producer>Somebody's exporter</pdf:Producer>\n\
             <pdfaid:part>2</pdfaid:part>\n\
             <pdfaid:conformance>B</pdfaid:conformance>\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
                .to_owned(),
        ),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "metadata/identification-part-number-four"),
        Decision::Mechanical(Rewrite::IdentificationSchema)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let packet = document_packet(&output);
    let read = pdf_model::xmp::Xmp::parse(&packet).expect("the written packet parses");
    assert_eq!(
        read.text("http://ns.adobe.com/pdf/1.3/", "Producer"),
        Some("Somebody's exporter"),
        "the producer's own property crosses the conversion"
    );
    // ISO 19005-4 section 6.7.3 as erratum #123 corrects it: the namespace is the `http` one
    // part 2 prints, and the `https` spelling is a reader's to accept rather than a writer's.
    assert_eq!(
        read.text("http://www.aiim.org/pdfa/ns/id/", "part"),
        Some("4")
    );
    assert_eq!(
        read.text("http://www.aiim.org/pdfa/ns/id/", "rev"),
        Some("2020")
    );
    assert_eq!(read.text("https://www.aiim.org/pdfa/ns/id/", "part"), None);
    for namespace in [
        "http://www.aiim.org/pdfa/ns/id/",
        "https://www.aiim.org/pdfa/ns/id/",
    ] {
        assert_eq!(
            read.text(namespace, "conformance"),
            None,
            "ISO 19005-4 section 6.7.3 reserves the conformance property for its two annexes, so \
             the old claim's is removed under both spellings of the namespace"
        );
    }
}

#[test]
fn a_document_with_no_metadata_stream_is_given_one() {
    // ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1 require the catalog to state a
    // metadata stream; section 4.2 of doc/pdf-a-conversion-limits.md makes synthesising one the
    // default where the document has none. §14.3.2's Table 347 decides the two entries it carries.
    let source = Conforming {
        metadata: Packet::Unnamed,
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "metadata/catalog-metadata-stream"),
        Decision::Mechanical(Rewrite::IdentificationSchema)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let read = pdf_model::xmp::Xmp::parse(&document_packet(&output)).expect("it parses");
    assert_eq!(
        read.text("http://www.aiim.org/pdfa/ns/id/", "part"),
        Some("4")
    );
}

/// The bytes of a converted document's catalog metadata stream.
fn document_packet(bytes: &[u8]) -> Vec<u8> {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let stream = document.get_key(&catalog, "Metadata");
    let stream = stream.as_stream().expect("a metadata stream");
    document
        .decoded_stream_data(stream)
        .expect("the packet decodes")
        .to_vec()
}

/// A converted file's bytes as text with its metadata packet taken out, so that a key a test expects
/// gone from the file's dictionaries is not found in the history that names it (`doc/adr/2693`).
fn outside_the_packet(bytes: &[u8]) -> String {
    let packet = String::from_utf8_lossy(&document_packet(bytes)).into_owned();
    String::from_utf8_lossy(bytes).replace(&packet, "")
}

/// The `/DefaultCMYK` a converted part-2 document states, resolved to its array.
fn default_cmyk(document: &Document) -> Vec<pdf_syntax::Object> {
    let page = pdf_model::Pages::new(document).get(0).expect("one page");
    let resources = document
        .get_key(&page.dict, "Resources")
        .as_dict()
        .cloned()
        .expect("the page's own resources");
    let spaces = document
        .get_key(&resources, "ColorSpace")
        .as_dict()
        .cloned()
        .expect("a ColorSpace subdictionary");
    document
        .get_key(&spaces, "DefaultCMYK")
        .as_array()
        .map(<[pdf_syntax::Object]>::to_vec)
        .expect("a DefaultCMYK colour space array")
}

#[test]
fn a_cmyk_only_page_under_part_two_takes_the_shipped_profile_over_the_devicen_default() {
    // ISO 19005-2 section 6.2.4.3 offers the CMYK sentence two licences, and they are not equal:
    // the DeviceN default reads every CMYK value through §10.4.2.5's transform, which §10.4.2.1
    // itself calls a crude approximation, while a CMYK destination profile leaves the numbers
    // meaning what a CMYK device makes of them. So where nothing on the page is DeviceRGB the one
    // destination profile goes to CMYK and the approximation is not written at all
    // (`doc/adr/1153`); the mixed page above is where the DeviceN default is still the answer.
    let source = Conforming {
        contents: Some(paints_in_device_cmyk()),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent",
    );
    assert_eq!(
        decided.rewrite(),
        Some(Rewrite::OutputIntent),
        "the better of the clause's two licences: {decided:?}"
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "the output is held to the target again:\n{}",
        holds(&output, Target::Two(Level::B)).render()
    );
    let profile = conversion(&report)
        .profile
        .as_ref()
        .expect("the report names the profile");
    assert_eq!(profile.space, "CMYK");
    // Nothing authorised an assumed press, so the profile is this renderer's own inks (A780).
    assert_eq!(profile.describes.as_deref(), Some(ASSUMED_INKS_PROFILE));
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let resources = document
        .get_key(&page.dict, "Resources")
        .as_dict()
        .cloned()
        .expect("the page's resources");
    assert!(
        document.get_key(&resources, "ColorSpace").is_null(),
        "nothing is changed that no failed requirement asked for"
    );
    assert!(
        conversion(&report).recorded.is_none(),
        "and nothing is recorded in the history, because nothing was interpreted"
    );
}

#[test]
fn a_device_cmyk_page_under_part_two_gets_the_devicen_default() {
    // ISO 19005-2 section 6.2.4.3 admits a **DeviceN-based** DefaultCMYK beside a device
    // independent one, and its NOTE 2 says why: such a space is subject to section 6.2.4.4 and is
    // thereby device independent. `doc/questions/A48` allows writing one, on two conditions —
    // that it is reported per document, and that it is recorded in xmpMM:History naming the
    // clause. Both are asserted here, because the permission is the two of them together.
    //
    // It is the answer only where the inks' `ICCBased` default cannot be written, and §8.6.5.6
    // then draws every mark through §10.4.2.5's formula, so it is the loss `cmyk-by-formula` a
    // caller authorises (`doc/adr/4065`). The page's mark overprints under mode 1, which §8.6.7
    // does not apply to the `DeviceN` space it is then painted in: `overprint-mode` beside it
    // (ADR 6798).
    let (report, output) = converted_cmyk_page();
    let decided = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent",
    );
    let Decision::Authorised { losses, rewrite } = decided else {
        panic!("the DeviceN default is the loss cmyk-by-formula: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::DefaultCmyk);
    assert_eq!(
        losses,
        Losses::one(Loss::CmykByFormula).with(Loss::OverprintMode)
    );
    assert!(
        Loss::CmykByFormula
            .describe()
            .contains("crude approximation"),
        "§10.4.2.1's own word for what this costs is in the sentence: {}",
        Loss::CmykByFormula.describe()
    );

    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "the output is held to the target again:\n{}",
        holds(&output, Target::Two(Level::B)).render()
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let space = default_cmyk(&document);

    // §8.6.6.5's DeviceN: the family, the names, the alternate space and the tint transform.
    assert_eq!(
        space
            .first()
            .and_then(|first| first.as_name())
            .map(|name| name.as_bytes().to_vec()),
        Some(b"DeviceN".to_vec())
    );
    let names: Vec<Vec<u8>> = document
        .resolve(space.get(1).expect("a names array"))
        .as_array()
        .expect("an array")
        .iter()
        .filter_map(|name| name.as_name().map(|name| name.as_bytes().to_vec()))
        .collect();
    assert_eq!(
        names,
        vec![
            b"Cyan".to_vec(),
            b"Magenta".to_vec(),
            b"Yellow".to_vec(),
            b"Black".to_vec()
        ],
        "the four names §8.6.6.5 reserves to a CMYK device's process colourants, in order"
    );
    let alternate = document.resolve(space.get(2).expect("an alternate space"));
    let alternate = alternate.as_array().expect("an ICCBased array");
    assert_eq!(
        alternate
            .first()
            .and_then(|first| first.as_name())
            .map(|name| name.as_bytes().to_vec()),
        Some(b"ICCBased".to_vec()),
        "the alternate is a device independent space, which is what section 6.2.4.4 requires"
    );

    // §10.4.2.5: "red = 1.0 - min(1.0, cyan + black)", and the same for green from magenta and
    // blue from yellow. The tint transform is that arithmetic and this is the check of it —
    // written out here rather than trusted, because the operators §7.10.5.2 defines have no min.
    let tint =
        pdf_model::function::Function::parse(&document, space.get(3).expect("a tint transform"))
            .expect("a type 4 function");
    for cmyk in [
        [0.0, 0.0, 0.0, 1.0],
        [0.25, 0.0, 0.76, 0.0],
        [1.0, 1.0, 1.0, 1.0],
        [0.6, 0.2, 0.1, 0.5],
        [0.0, 0.0, 0.0, 0.0],
    ] {
        let [cyan, magenta, yellow, black] = cmyk;
        let clause =
            [cyan, magenta, yellow].map(|component| 1.0_f32 - 1.0_f32.min(component + black));
        let evaluated = tint.eval(&cmyk);
        for (index, expected) in clause.iter().enumerate() {
            let got = evaluated.get(index).copied().unwrap_or(f32::NAN);
            assert!(
                (got - expected).abs() < 1e-6,
                "{cmyk:?} component {index}: the clause says {expected}, the function says {got}"
            );
        }
    }
}

/// A part-2 document whose one page paints in **both** device spaces, its `DeviceCMYK` mark
/// overprinting under mode 1, converted with `cmyk-by-formula` and `overprint-mode` authorised.
///
/// The `DeviceN` `/DefaultCMYK` is the second licence ISO 19005-2 section 6.2.4.3 offers, and
/// this is a document that needs it: the one destination profile section 6.2.3 allows goes to
/// the RGB row (`doc/adr/1153`), and the inks' `ICCBased` default would make the overprinting
/// mark one section 6.2.4.2 forbids mode 1 for, and the mode is set by a graphics state written
/// inside the resource dictionary, which no rewrite sets to 0 (`doc/adr/2749`, `doc/adr/4065`,
/// `doc/adr/6741`). The `DeviceN` default paints the mark in a space §8.6.7 does not apply the mode
/// to, so it costs `overprint-mode` too (ADR 6798). A page painting in CMYK *alone* gets the CMYK
/// intent instead, which is the ranking `prepare::Prepared::of` states and the test above asserts.
fn converted_cmyk_page() -> (Converted, Vec<u8>) {
    let source = Conforming {
        resources: "/ExtGState << /O << /Type /ExtGState /OP true /op true /OPM 1 >> >>".to_owned(),
        contents: Some((
            String::new(),
            b"1 0 0 rg 0 0 10 10 re f /O gs 0 0 0 1 k 10 10 10 10 re f".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let mut authorised = Authorisations {
        cmyk_by_formula: true,
        ..Authorisations::default()
    };
    authorised.authorise(Loss::OverprintMode);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    (report, output)
}

#[test]
fn the_devicen_default_is_reported_and_recorded_in_the_files_own_history() {
    // `doc/questions/A48` allows the construction on two conditions and this is both of them:
    // reported per document, and recorded in the file's own xmpMM:History naming the clause.
    // `doc/adr/0927`: what makes these permissions rather than a licence is that a reader can see
    // what was done, so a converter that met the first and not the second would have taken a
    // licence nobody granted.
    let (report, output) = converted_cmyk_page();
    let recorded = conversion(&report)
        .recorded
        .as_ref()
        .expect("the report names what was written into the history");
    assert!(
        recorded.contains("10.4.2.5"),
        "naming the clause: {recorded}"
    );
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains("xmpMM:History"),
        "and the report a person reads says where it went:\n{rendered}"
    );

    // Its second: the file's own provenance carries it, naming the clause.
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("xmpMM:History"),
        "the packet states a history:\n{packet}"
    );
    assert!(
        packet.contains("clause 10.4.2.5"),
        "and the entry names the clause that licensed the transform:\n{packet}"
    );
    let history = pdf_model::xmp::Xmp::parse_detail(packet.as_bytes()).expect("it parses");
    let entry = history
        .iter()
        .find(|property| {
            property.name.namespace == pdf_model::xmp::XMP_MM && property.name.local == "History"
        })
        .and_then(|property| property.value.array().and_then(<[_]>::first))
        .expect("one recorded action");
    for field in ["action", "parameters", "when"] {
        assert!(
            entry.field(pdf_model::xmp::RESOURCE_EVENT, field).is_some(),
            "ISO 19005-2 section 6.6.6 asks a recorded action for its {field}"
        );
    }
}

/// An ICC profile header naming a CMYK output profile, and nothing else.
///
/// ISO 15076-1's header is 128 bytes at the front of every profile, and three of its fields are
/// what ISO 19005-2 section 6.2.3 reads of a destination profile: the profile class at offset 12,
/// the data colour space at offset 16, and the `acsp` signature at offset 36 that says the bytes
/// are a profile at all. A tag count of zero follows it. That is a *fixture* rather than a usable
/// profile — no press is described by it — and it is enough for the question this test asks,
/// which is which of section 6.2.4.3's two licences a CMYK profile makes the converter take.
fn cmyk_header() -> std::sync::Arc<[u8]> {
    let mut out = vec![0u8; 132];
    out.splice(12..16, *b"prtr");
    out.splice(16..20, *b"CMYK");
    out.splice(20..24, *b"XYZ ");
    out.splice(36..40, *b"acsp");
    // The size field the header opens with, which a reader uses to bound the tag table.
    let size = u32::try_from(out.len()).unwrap_or(u32::MAX).to_be_bytes();
    out.splice(0..4, size);
    out.into()
}

/// Converts with a caller-supplied output intent profile.
fn convert_with_profile(
    bytes: &[u8],
    target: Target,
    profile: &std::sync::Arc<[u8]>,
) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &ArchivePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            target,
            authorised: Authorisations::default(),
            profile: Some(std::sync::Arc::clone(profile)),
            press: None,
            substitute_fonts: true,
            supplied_fonts: std::collections::BTreeMap::new(),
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
            external_data: std::collections::BTreeMap::new(),
            clock: pdf_archive_convert::Clock::System,
            source_modified: None,
            envelope: None,
        },
        &[&Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, output)
}

#[test]
fn a_cmyk_profile_answers_the_clause_and_no_default_is_written() {
    // The two licences ISO 19005-2 section 6.2.4.3 offers, and the ranking between them:
    // `doc/pdf-a-conversion-limits.md` section 10.1 says the correct answer is the owner's own
    // profile, so a supplied CMYK profile takes the output-intent route and the DeviceN default
    // — an approximation §10.4.2.1 calls crude — is not written at all.
    let source = Conforming {
        contents: Some(paints_in_device_cmyk()),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert_with_profile(&source, Target::Two(Level::B), &cmyk_header());
    let decided = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent",
    );
    assert_eq!(
        decided.rewrite(),
        Some(Rewrite::OutputIntent),
        "a CMYK destination profile answers the clause outright: {decided:?}"
    );
    let output = output.expect("the document converts");
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let resources = document
        .get_key(&page.dict, "Resources")
        .as_dict()
        .cloned()
        .expect("the page's resources");
    assert!(
        document.get_key(&resources, "ColorSpace").is_null(),
        "nothing is changed that no failed requirement asked for"
    );
    assert!(
        conversion(&report).recorded.is_none(),
        "and nothing is recorded in the history, because nothing was interpreted"
    );
}

/// A PDF/A-2 fixture whose one font states `widths` and embeds its program only if `embedded`.
///
/// The same shape as [`a_font_whose_cmap_states`] one clause over, and the two differences are
/// what the font tests turn on: the `/Widths` array is the test's, and the descriptor's
/// `/FontFile2` is present or absent. The font is non-symbolic `/WinAnsiEncoding` and the page
/// draws the single code 0x41, which that encoding names `A` — so which glyph is meant is the
/// standard's answer rather than this fixture's.
///
/// 667 is the width Liberation Sans itself states for that glyph: 1366 units of a 2048-unit em
/// is 0.66699, which is inside the thousandth ISO 19005-2 section 6.2.11.5 allows. So a fixture
/// stating 667 asks for section 4.9's first metric route and one stating anything else asks for
/// the second.
fn a_font_stating(widths: &str, embedded: bool) -> Vec<u8> {
    a_font_range_stating(widths, embedded, 65)
}

/// Whether the viewer draws the fixture's font `F1` (object 6) from a face of this machine's rather
/// than the shipped one: a TrueType font named for a face the machine has installed is drawn from
/// it, and embedding the shipped face over it is then the loss `machine-face` (`doc/adr/2279`).
fn drawn_from_a_machine_face(source: &[u8]) -> bool {
    let document = Document::open_with_limits(source.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = document.get(ObjectId::new(6, 0));
    let font = font.as_dict().expect("object 6 is the font");
    let drawn = pdf_font::LoadedFont::load(&document, font, "F1").expect("the font loads");
    let shipped =
        pdf_font::standard::shipped_face(&document, font, "F1").expect("a face is shipped");
    drawn
        .substitute_program()
        .is_some_and(|program| program != shipped.program)
}

/// The two losses embedding a shipped face can incur, for a test about something else: which of
/// them a fixture incurs depends on the faces the machine running it has installed.
fn the_face_losses_authorised() -> Authorisations {
    Authorisations {
        machine_face: true,
        substitute_stretch: true,
        glyphs_from_to_unicode: true,
        unknown_character: true,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: true,
        ..Authorisations::default()
    }
}

/// The same font with a range independent of its array's length, for Table 109's count.
fn a_font_range_stating(widths: &str, embedded: bool, last: u8) -> Vec<u8> {
    let program = if embedded { "/FontFile2 8 0 R" } else { "" };
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
                 /LastChar {last} /Widths [{widths}] /FontDescriptor 7 0 R \
                 /Encoding /WinAnsiEncoding >>"
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
                 /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
                 /CapHeight 716 /StemV 80 {program} >>"
            ),
        ],
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// One font dictionary's `/Widths` array, read out of a converted file.
fn stated_widths(bytes: &[u8]) -> Vec<f64> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    held.resolve(&held.get_key(&font, "Widths"))
        .as_array()
        .expect("a /Widths array")
        .iter()
        .filter_map(|entry| held.resolve(entry).as_number())
        .collect()
}

/// The width the converted font object 6 states for `code`, read through its `/FirstChar`.
fn stated_width_of(bytes: &[u8], code: u8) -> Option<f64> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    let first = held.get_key(&font, "FirstChar").as_integer()?;
    let index = i64::from(code).checked_sub(first)?;
    stated_widths(bytes)
        .get(usize::try_from(index).ok()?)
        .copied()
}

/// Table 109's count changes no advance: a missing entry and a code outside the range both
/// take `MissingWidth`, while entries past `LastChar` do not describe any code.
#[test]
fn mismatched_width_arrays_are_stated_without_moving_the_page() {
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for (widths, last) in [("667", 66), ("667 600", 65)] {
            let source = a_font_range_stating(widths, true, last);
            let (report, output) = convert(&source, target, Authorisations::default());
            assert!(matches!(
                decision(&report, "fonts/widths-array-covers-character-range"),
                Decision::Stated {
                    rewrite: Rewrite::FontWidthArrayRestated,
                    ..
                }
            ));
            let output = written(&report, output);
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(stated_widths(&output), vec![667.0]);
            assert_eq!(drawn(&source), drawn(&output));
            let before = Document::open(source).expect("source opens");
            let after = Document::open(output).expect("output opens");
            let load = |document: &Document| {
                let object = document.get(ObjectId::new(6, 0));
                pdf_font::LoadedFont::load(document, object.as_dict().expect("font"), "F1")
                    .expect("embedded font loads")
            };
            let (before, after) = (load(&before), load(&after));
            for code in 0..=u8::MAX {
                let code = pdf_font::Code::single_byte(code);
                assert_eq!(
                    before.advance(code).to_bits(),
                    after.advance(code).to_bits()
                );
            }
        }
    }
}

/// Table 109's `/Type`, written into a font its position names one: the name is the one the four
/// font tables admit, so nothing the page draws moves (`doc/adr/2608`).
#[test]
fn a_font_stating_no_type_or_another_is_given_type_font() {
    let stated: &[u8] = b"<< /Type /Font /Subtype /TrueType";
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for written_instead in [
            &b"<<             /Subtype /TrueType"[..],
            &b"<< /Type /Fnot /Subtype /TrueType"[..],
        ] {
            let mut source = a_font_range_stating("667", true, 65);
            let at = source
                .windows(stated.len())
                .position(|window| window == stated)
                .expect("the fixture's font dictionary");
            // The same length, so that every cross-reference offset still holds.
            source[at..at + stated.len()].copy_from_slice(written_instead);
            let (report, output) = convert(&source, target, Authorisations::default());
            assert_eq!(
                decision(&report, "fonts/font-dictionary-states-type-font"),
                Decision::Mechanical(Rewrite::FontTypeStated)
            );
            let output = written(&report, output);
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
            assert_eq!(drawn(&source), drawn(&output));
            let held = Document::open(output).expect("output opens");
            let font = held.get(ObjectId::new(6, 0));
            let font = font.as_dict().expect("the font object");
            assert_eq!(
                held.get_key(font, "Type")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                Some(b"Font".to_vec())
            );
        }
    }
}

#[test]
fn an_empty_width_array_is_refused_instead_of_inventing_metrics() {
    let source = a_font_range_stating("", true, 65);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, "fonts/widths-array-covers-character-range"),
        Decision::Refused(_)
    ));
}

#[test]
fn a_font_the_file_never_embedded_is_given_a_face_the_report_names() {
    // ISO 19005-2 section 6.2.11.4.1 requires the program of every rendered font to be in the
    // file, and `doc/pdf-a-conversion-limits.md` section 4.9 makes embedding one of the faces
    // this program ships the **default** rather than a refusal — `doc/questions/A47` settled
    // that. The width the fixture states is the face's own, so this is section 4.9's *first*
    // metric route and nothing inside the program is touched.
    // The machine offers no face here: one the window drew would go in ahead of the shipped one
    // (`doc/adr/10018`).
    no_face_of_this_machine();
    let source = a_font_stating("667", false);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(&report, "fonts/font-programs-embedded");
    assert!(
        matches!(decided, Decision::Stated { .. }),
        "embedding a face states an interpretation rather than losing something: {decided:?}"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    let substituted = &conversion(&report).substituted;
    assert_eq!(
        substituted.len(),
        1,
        "section 4.9 asks for one report line per font: {substituted:?}"
    );
    let font = substituted.first().expect("the one font");
    assert_eq!(
        (
            font.requested.as_str(),
            font.face.as_str(),
            font.authority,
            font.route
        ),
        (
            "LiberationSans",
            "Liberation Sans Regular",
            pdf_archive_convert::FaceAuthority::Shipped,
            pdf_archive_convert::MetricRoute::FaceMetrics
        ),
        "the face requested, the face used, whose it was, and which metric route was taken"
    );
    assert!(
        conversion(&report)
            .recorded
            .as_ref()
            .is_some_and(|recorded| recorded.contains("LiberationSans")),
        "ISO 19005-2 section 6.6.6's NOTE 1 names font substitution as an action to record in \
         the file's own xmpMM:History, and A47's permission is conditional on it"
    );
}

#[test]
fn an_embedded_face_whose_metrics_differ_has_the_program_restated_and_not_the_widths() {
    // `doc/pdf-a-conversion-limits.md` section 4.9's second metric route, and the third — "never"
    // — checked in the same breath. The fixture states a width the shipped face does not have, so
    // the face's advances are restated to it; what must *not* happen is the reverse, because
    // ISO 32000-2 §9.2.4 makes `/Widths` what positions the glyphs and rewriting it would move
    // every line of the page.
    let source = a_font_stating("500", false);
    let (report, output) = convert(&source, Target::Two(Level::B), the_face_losses_authorised());
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "the two statements of the advance now agree, which is what section 6.2.11.5 asks"
    );
    assert_eq!(
        conversion(&report)
            .substituted
            .first()
            .map(|font| font.route),
        Some(pdf_archive_convert::MetricRoute::RestatedProgram),
        "and the report says which of the two routes it was"
    );
    assert_eq!(
        stated_widths(&output),
        stated_widths(&source),
        "the widths the file states cross the conversion unchanged: section 4.9 calls restating \
         them **never**, because they are what positions the glyphs"
    );
}

#[test]
fn a_program_whose_advances_disagree_with_its_dictionary_is_restated_in_place() {
    // ISO 19005-2 section 6.2.11.5: the widths the font dictionary states and the ones the
    // embedded program states shall agree. This fixture embeds the real Liberation Sans and then
    // states 500 for a glyph the program makes 667 wide — the shape the corpus's own
    // `6.2.11.5` witnesses have — and the remedy is the program's number, never the file's.
    let source = a_font_stating("500", true);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(&report, "fonts/widths-agree-with-the-program");
    assert_eq!(
        decided.rewrite(),
        Some(Rewrite::RestateFontMetrics),
        "restating a program's advances loses nothing and moves no mark: {decided:?}"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    assert_eq!(
        stated_widths(&output),
        stated_widths(&source),
        "the dictionary's widths are untouched"
    );
    let restated = &conversion(&report).restated;
    assert_eq!(
        restated
            .first()
            .map(|font| (font.requested.as_str(), font.glyphs)),
        Some(("LiberationSans", 1)),
        "and the report names the font and how many glyphs were restated: {restated:?}"
    );
}

/// Two fonts drawing from one embedded program through one descriptor, object 7: `F1` (object 6)
/// states 500 for `A`, which the program makes 667 wide, and `F2` (object 8) states the program's
/// own 667.
fn two_fonts_sharing_one_program() -> Vec<u8> {
    let font = |widths: &str| {
        format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
             /LastChar 65 /Widths [{widths}] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
        )
    };
    Conforming {
        resources: "/Font << /F1 6 0 R /F2 8 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj /F2 12 Tf (A) Tj ET".to_vec(),
        )),
        objects: vec![
            font("500"),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
            font("667"),
        ],
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_program_two_fonts_share_is_restated_in_a_copy_where_their_widths_disagree() {
    // ISO 19005-2 section 6.2.11.5 holds each font dictionary's widths to the program it names.
    // Restating the shared program to `F1`'s 500 would make `F2`'s 667 disagree in its place, so
    // `F1` is given its own copy of the descriptor and a restated copy of the program, and `F2`
    // keeps the producer's two objects byte for byte (`doc/adr/2640`).
    let source = two_fonts_sharing_one_program();
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("the document converts: {report:?}"));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{:?}",
            holds(&output, target)
        );
        assert_eq!(stated_widths(&output), stated_widths(&source));
        // The output is renumbered, so each font is found by the width it states.
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let mut drawn_from: std::collections::BTreeMap<i64, (ObjectId, Vec<u8>)> =
            std::collections::BTreeMap::new();
        for number in 1..32 {
            let object = held.get(ObjectId::new(number, 0));
            let Some(font) = object.as_dict() else {
                continue;
            };
            let Some(width) = held
                .resolve(&held.get_key(font, "Widths"))
                .as_array()
                .and_then(|widths| {
                    widths
                        .first()
                        .and_then(|width| held.resolve(width).as_number())
                })
            else {
                continue;
            };
            let descriptor = font
                .get("FontDescriptor")
                .and_then(pdf_syntax::object::Object::as_reference)
                .expect("a descriptor");
            let program = held.get_key(
                held.get(descriptor).as_dict().expect("a dictionary"),
                "FontFile2",
            );
            let bytes = program
                .as_stream()
                .and_then(|stream| held.decoded_stream_data(stream))
                .expect("a program")
                .to_vec();
            #[expect(clippy::cast_possible_truncation, reason = "a width the fixture wrote")]
            drawn_from.insert(width as i64, (descriptor, bytes));
        }
        let (shared, kept) = drawn_from.get(&667).expect("F2");
        let (copy, restated_program) = drawn_from.get(&500).expect("F1");
        assert_ne!(shared, copy, "F1 names a copy of the descriptor");
        assert_eq!(
            kept.as_slice(),
            LIBERATION_SANS,
            "F2's program crosses unchanged"
        );
        assert_ne!(
            restated_program.as_slice(),
            LIBERATION_SANS,
            "F1's copy is restated"
        );
        let restated = &conversion(&report).restated;
        assert_eq!(
            restated
                .iter()
                .map(|font| (font.resource.as_str(), font.glyphs))
                .collect::<Vec<_>>(),
            [("F1", 1)],
            "{restated:?}"
        );
    }
}

#[test]
fn no_substitute_turns_the_font_back_into_a_refusal_the_caller_can_take_back() {
    // `doc/pdf-a-conversion-limits.md` section 4.9: "--no-substitute for the user who wants the
    // other behaviour, which turns every such font back into a refusal." The reason has to say
    // which of the four kinds of *no* it is — this one is the caller's own, and it goes away the
    // moment the flag does, which is what separates it from a gap and from a fence.
    let source = a_font_stating("667", false);
    let sinks = MemorySinks::default();
    let report = pdf_archive_convert::convert(
        &ArchivePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            target: Target::Two(Level::B),
            authorised: Authorisations::default(),
            profile: None,
            press: None,
            substitute_fonts: false,
            supplied_fonts: std::collections::BTreeMap::new(),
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
            external_data: std::collections::BTreeMap::new(),
            clock: pdf_archive_convert::Clock::System,
            source_modified: None,
            envelope: None,
        },
        &[&Source::new(source)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let decided = conversion(&report)
        .decided
        .iter()
        .find(|decided| decided.requirement == "fonts/font-programs-embedded")
        .map(|decided| decided.decision.clone())
        .expect("the embedding requirement is decided about");
    assert!(
        matches!(decided, Decision::Refused(Because::Declined(_))),
        "the caller asked for this, so it is not a gap and not a fence: {decided:?}"
    );
    assert!(
        sinks.into_outputs().is_empty(),
        "and no file is written, because the document does not conform without the face"
    );
}

/// The TrueType program the Unicode tests embed.
///
/// A real font is needed rather than a plausible one, because the derivation refuses a font
/// `pdf-font` had to substitute for: the glyph names would then be the substitute's, and what
/// ISO 32000-2 §9.10.2's second method asks for is the name *this file's* font selects.
/// `data/standard-fonts/PROVENANCE.md` and `/NOTICE` record the licence, which is the SIL OFL
/// 1.1 and permits embedding.
const LIBERATION_SANS: &[u8] =
    include_bytes!("../../../data/standard-fonts/LiberationSans-Regular.ttf");

/// Liberation Sans with a `vhea` and a `vmtx` added, stating `advance` for its first glyphs.
///
/// **A real program rather than a plausible one**, for [`a_vertical_font_stating`]'s reason: the
/// conversion loads the font, restates its `vmtx` and then reads the result back through
/// `skrifa`, so a fixture that was not a font would test the fixture. Liberation Sans carries no
/// vertical metrics of its own — few faces do, which is exactly why ISO 19005-4 section 6.2.10.5
/// states its vertical requirement conditionally — so the two tables are added here in the shape
/// ISO/IEC 14496-22 gives them: `pairs` advance-and-bearing pairs, then a top side bearing
/// apiece for every glyph past them.
fn with_vertical_metrics(program: &[u8], pairs: u16, advance: u16) -> Vec<u8> {
    let word = |at: usize| {
        u32::from_be_bytes(
            program
                .get(at..at.saturating_add(4))
                .expect("a field")
                .try_into()
                .expect("four bytes"),
        )
    };
    let half = |at: usize| {
        u16::from_be_bytes(
            program
                .get(at..at.saturating_add(2))
                .expect("a field")
                .try_into()
                .expect("two bytes"),
        )
    };
    let count = usize::from(half(4));
    let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    let mut glyphs = 0u16;
    for index in 0..count {
        let entry = 12usize.saturating_add(index.saturating_mul(16));
        let tag: [u8; 4] = program
            .get(entry..entry.saturating_add(4))
            .expect("a tag")
            .try_into()
            .expect("four bytes");
        let at = usize::try_from(word(entry.saturating_add(8))).expect("an offset");
        let length = usize::try_from(word(entry.saturating_add(12))).expect("a length");
        let bytes = program
            .get(at..at.saturating_add(length))
            .expect("a table")
            .to_vec();
        if &tag == b"maxp" {
            glyphs = u16::from_be_bytes([
                *bytes.get(4).expect("numGlyphs"),
                *bytes.get(5).expect("numGlyphs"),
            ]);
        }
        tables.push((tag, bytes));
    }
    assert!(pairs > 0 && pairs <= glyphs, "a plausible vmtx");
    // `vhea` is `hhea`'s layout field for field, so `numOfLongVerMetrics` is its last field.
    let mut vhea = vec![0u8; 36];
    vhea.get_mut(0..4)
        .expect("a version")
        .copy_from_slice(&0x0001_1000u32.to_be_bytes());
    vhea.get_mut(34..36)
        .expect("numOfLongVerMetrics")
        .copy_from_slice(&pairs.to_be_bytes());
    let mut vmtx = Vec::new();
    for _ in 0..pairs {
        vmtx.extend_from_slice(&advance.to_be_bytes());
        vmtx.extend_from_slice(&0i16.to_be_bytes());
    }
    for _ in pairs..glyphs {
        vmtx.extend_from_slice(&0i16.to_be_bytes());
    }
    tables.push((*b"vhea", vhea));
    tables.push((*b"vmtx", vmtx));
    tables.sort_by_key(|(tag, _)| *tag);

    let mut out = Vec::new();
    out.extend_from_slice(&word(0).to_be_bytes());
    let count = u16::try_from(tables.len()).expect("a few tables");
    out.extend_from_slice(&count.to_be_bytes());
    // The search fields both the TrueType Reference Manual and the OpenType specification derive
    // from the table count: the largest power of two no greater than it, times 16; its exponent;
    // and what the binary search does not cover.
    let selector = u16::try_from(count.ilog2()).expect("a small exponent");
    let range = 16u16 << selector;
    for field in [range, selector, (count << 4).saturating_sub(range)] {
        out.extend_from_slice(&field.to_be_bytes());
    }
    let directory = 12usize.saturating_add(16usize.saturating_mul(tables.len()));
    let mut offset = directory;
    let mut body = Vec::new();
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&u32::try_from(offset).expect("a small file").to_be_bytes());
        out.extend_from_slice(
            &u32::try_from(data.len())
                .expect("a small table")
                .to_be_bytes(),
        );
        body.extend_from_slice(data);
        while !body.len().is_multiple_of(4) {
            body.push(0);
        }
        offset = directory.saturating_add(body.len());
    }
    out.extend_from_slice(&body);
    summed(out)
}

/// `font` with each table's checksum and `head`'s `checkSumAdjustment` stated as the TrueType
/// Reference Manual's chapter 6 and the OpenType specification (*Calculating checksums*) define
/// them: the sum of the table's 32-bit words, `checkSumAdjustment` counted as zero, and
/// 0xB1B0AFBA less the whole program's sum. A fixture that stated zeros would depart from
/// `fonts/sfnt-programs-follow-their-format` as well as from the requirement it is written for.
fn summed(mut font: Vec<u8>) -> Vec<u8> {
    let words = |bytes: &[u8]| {
        bytes.chunks(4).fold(0u32, |sum, chunk| {
            let mut word = [0u8; 4];
            word.get_mut(..chunk.len())
                .expect("a chunk is at most four bytes")
                .copy_from_slice(chunk);
            sum.wrapping_add(u32::from_be_bytes(word))
        })
    };
    let field = |font: &[u8], at: usize| {
        usize::try_from(u32::from_be_bytes(
            font.get(at..at.saturating_add(4))
                .expect("a field")
                .try_into()
                .expect("four bytes"),
        ))
        .expect("a small file")
    };
    let count = usize::from(u16::from_be_bytes([
        *font.get(4).expect("numTables"),
        *font.get(5).expect("numTables"),
    ]));
    let mut head = None;
    for index in 0..count {
        let entry = 12usize.saturating_add(index.saturating_mul(16));
        let (at, length) = (
            field(&font, entry.saturating_add(8)),
            field(&font, entry.saturating_add(12)),
        );
        if font.get(entry..entry.saturating_add(4)) == Some(b"head".as_slice()) {
            font.get_mut(at.saturating_add(8)..at.saturating_add(12))
                .expect("checkSumAdjustment")
                .copy_from_slice(&[0; 4]);
            head = Some(at);
        }
        let sum = words(font.get(at..at.saturating_add(length)).expect("a table"));
        font.get_mut(entry.saturating_add(4)..entry.saturating_add(8))
            .expect("a checksum")
            .copy_from_slice(&sum.to_be_bytes());
    }
    let head = head.expect("the face has a head table");
    let adjustment = 0xB1B0_AFBAu32.wrapping_sub(words(&font));
    font.get_mut(head.saturating_add(8)..head.saturating_add(12))
        .expect("checkSumAdjustment")
        .copy_from_slice(&adjustment.to_be_bytes());
    font
}

/// A PDF/A-4 fixture showing one glyph of a composite font down the page.
///
/// `widths` is the glyph's *horizontal* advance, which the face states as zero: a fixture
/// passing `"0"` leaves `fonts/widths-agree-with-the-program` satisfied so that the vertical
/// requirement is the only thing the conversion has to answer, and one passing anything else
/// fails both at once — which is
/// [`one_program_disagreeing_in_both_directions_is_restated_in_both`]'s subject.
///
/// `/Identity-V` is §9.7.5.2's Table 116 vertical twin of `Identity-H`, so §9.7.5.1's `/WMode`
/// makes this writing mode 1 — which is the condition ISO 19005-4 section 6.2.10.5's third
/// paragraph states before it asks anything. `/W2` states the displacement of CID 1, and the
/// embedded program's `vmtx` states `program` design units for the same glyph; where the two
/// disagree, the requirement fails and the program is the side that may move.
fn a_vertical_font_stating(
    displacement: &str,
    program: u16,
    widths: &str,
    base: Conforming,
) -> Vec<u8> {
    let face = with_vertical_metrics(LIBERATION_SANS, 8, program);
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0001> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-V \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor 8 0 R /DW 1000 /W [1 [{widths}]] /DW2 [880 -1000] \
                 /W2 [1 [{displacement} 500 880]] /CIDToGIDMap /Identity >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(&format!("/Length {}", face.len()), &face)],
        ..base
    }
    .build()
}

/// A PDF/A-2 fixture whose one font states the `/Encoding` and the `/ToUnicode` `CMap` given.
///
/// Non-symbolic, and drawing the single code 0x41. That flag is ISO 19005-2 section
/// 6.2.11.7.2's fourth exemption, so `fonts/to-unicode-present` does not bind the font — which
/// leaves the *values* rule, the one sentence of the subclause stated with no exemption at all,
/// as the only thing the fixture fails.
///
/// The page selects a `CalGray` before it shows the text: §8.6.5.2 makes that colour space
/// device independent, so the fixture does not trip section 6.2.4.3's rule about `DeviceGray`
/// and the conversion has exactly one requirement to answer.
fn a_font_whose_cmap_states(encoding: &str, mapping: &str) -> Vec<u8> {
    let cmap = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         1 beginbfchar\n{mapping}\nendbfchar\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    );
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
                 /LastChar 65 /Widths [667] /FontDescriptor 7 0 R /Encoding {encoding} \
                 /ToUnicode 8 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_placeholder_unicode_value_is_replaced_by_the_one_the_encoding_derives() {
    // ISO 19005-2 section 6.2.11.7.2's last sentence: the values a `/ToUnicode` CMap states
    // "shall all be greater than zero (0), but not equal to either U+FEFF or U+FFFE". This
    // fixture writes U+0000 for the one code it draws, and the derivation answers it the way
    // §9.10.2's second method does — `/WinAnsiEncoding` names code 0x41 `A`, and the Adobe Glyph
    // List makes that U+0041. Nothing is guessed: both halves are tables the standard prints.
    let source = a_font_whose_cmap_states("/WinAnsiEncoding", "<41> <0000>");
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    let decided = decision(&report, "fonts/to-unicode-values-are-usable");
    assert_eq!(
        decided.rewrite(),
        Some(Rewrite::ToUnicode),
        "a code the font's own encoding names is a code the CMap can be derived for: {decided:?}"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::U)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    let derived = derived_cmap(&output);
    assert!(
        derived.contains("<41>") && derived.contains("<0041>"),
        "the derived CMap maps the drawn code to the character its glyph name stands for: \
         {derived}"
    );
}

#[test]
fn a_usable_value_the_producer_wrote_is_kept_rather_than_re_derived() {
    // The producer's own statement about their own file, which this converter has no better
    // evidence than. `/WinAnsiEncoding` would derive U+0041 for code 0x41; the fixture says the
    // code means U+00C4 instead, which is a usable value, so the derived CMap carries it across
    // unchanged and only the *second* code — the one whose value is a placeholder — is answered
    // from the encoding.
    let source = a_font_whose_cmap_states("/WinAnsiEncoding", "<41> <00C4>");
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    assert!(
        conversion(&report)
            .decided
            .iter()
            .all(|decided| decided.requirement != "fonts/to-unicode-values-are-usable"),
        "a usable value fails nothing, so nothing is decided about it"
    );
    let output = output.expect("the document converts");
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    assert!(
        matches!(
            held.get_key(&font, "ToUnicode"),
            pdf_syntax::Object::Stream(_)
        ),
        "the producer's own CMap is still the one the font names"
    );
}

/// The document refused at Level U for `row` alone until the loss `unknown-character` is accepted,
/// and then the map its one font is given: a file that conforms, says what is unknown in the
/// report, and shows the same page (`doc/adr/10021`).
fn unknown_only_where_accepted(source: &[u8], row: &str) -> String {
    let target = Target::Two(Level::U);
    let losses = Losses::one(Loss::UnknownCharacter);
    let rewrite = Rewrite::ToUnicode;
    let (report, output) = convert(source, target, Authorisations::default());
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised { losses, rewrite }
    );
    assert!(output.is_none(), "no file claims what it does not hold");
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    let (report, output) = convert(source, target, authorised);
    assert_eq!(
        decision(&report, row),
        Decision::Authorised { losses, rewrite }
    );
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(drawn(source), drawn(&output));
    let [font] = conversion(&report).unknown_characters.as_slice() else {
        panic!("one font: {}", conversion(&report).render());
    };
    assert!(
        conversion(&report).render().contains(&font.describe()),
        "{}",
        conversion(&report).render()
    );
    let map = derived_cmap(&output);
    assert_eq!(map.matches("<FFFD>").count(), font.unknown, "{map}");
    map
}

#[test]
fn a_code_whose_glyph_name_is_nobodys_is_unknown_rather_than_given_a_meaning() {
    // `doc/pdf-a-conversion-limits.md` section 4.3: a code whose meaning is not derivable is a
    // refusal, not an invention. The fixture's `/Differences` gives code 0x41 a subsetter's
    // private label, which is in neither list ISO 19005-2 section 6.2.11.7.2's second exemption
    // names — so the name says which glyph was drawn and not which character it stands for. The
    // font is a Type 3 one, which has no program to say it either.
    let map = unknown_only_where_accepted(
        &a_type_three_font_naming("g4711"),
        "fonts/to-unicode-values-are-usable",
    );
    assert!(map.contains("<41> <FFFD>"), "{map}");
}

/// Under a name that is nobody's, the program inside the file may still state the character of the
/// glyph drawn: the (3, 1) `cmap` of Liberation Sans names it `A` (ADR 10098).
#[test]
fn a_code_whose_glyph_name_is_nobodys_is_what_the_embedded_program_says_of_its_glyph() {
    let source = a_font_whose_cmap_states(
        "<< /Type /Encoding /BaseEncoding /WinAnsiEncoding /Differences [65 /g4711] >>",
        "<41> <0000>",
    );
    keeps_what_the_file_states(&source, Target::Two(Level::U), &[0x41], &["A"]);
}

#[test]
fn at_part_four_a_placeholder_nothing_derives_is_taken_out_of_the_producers_cmap() {
    // ISO 19005-4 section 6.2.10.7 states its mapping of every referenced code as a `should` and
    // its usable values as a `shall`, so where §9.10.2 derives nothing — a Type 3 glyph's private
    // name — the producer's own statement of U+0000 is what goes, and the code stays unmapped (ADR
    // 2294). The part 2 control is the Type 3 refusal test below: Level U requires the referenced
    // code mapped, so the same fixture is refused there.
    let source = a_type_three_font_naming("g4711");
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(&report, "fonts/to-unicode-values-are-usable");
    assert_eq!(decided.rewrite(), Some(Rewrite::ToUnicode), "{decided:?}");
    let output = output.expect("the document converts");
    assert!(
        holds(&output, target)
            .failures()
            .all(|judgement| judgement.id != "fonts/to-unicode-values-are-usable"),
        "and the CMap written states no placeholder"
    );
    let restated = derived_cmap(&output);
    assert!(
        !restated.contains("<41> <0000>") && restated.contains("begincodespacerange"),
        "the placeholder's statement is gone and the producer's codespace kept: {restated}"
    );
}

/// A PDF/A-2 fixture whose embedded `Type1` font shows codes 0x41 and 0x42, the second selecting
/// a glyph called `name`, under a `/ToUnicode` `CMap` that states only the first.
///
/// The program is Foxit Serif's bare CFF with its one custom string, `Euro`, respelled `name`:
/// the String INDEX follows the header, the Name INDEX and the Top DICT INDEX (Adobe TN 5176
/// section 2), and the four bytes occur once, so `name` must be four bytes too and no offset
/// moves. A name in
/// neither list ISO 19005-2 section 6.2.11.7.2's second exemption names is what makes the font owe
/// a complete map, and the `/Differences` sit on the program's built-in encoding rather than on a
/// `/BaseEncoding`, because a predefined one is the clause's third exemption. Both glyphs advance
/// 722 units.
fn a_type1_font_mapping_one_of_two_codes_with(name: &str) -> Vec<u8> {
    assert_eq!(
        name.len(),
        4,
        "the respelling keeps every CFF offset where it was"
    );
    let at = FOXIT_SERIF
        .windows(4)
        .position(|window| window == b"Euro")
        .expect("Foxit Serif's custom string");
    let mut program = FOXIT_SERIF.to_vec();
    program
        .get_mut(at..)
        .and_then(|rest| rest.get_mut(..4))
        .expect("the string's four bytes")
        .copy_from_slice(name.as_bytes());
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         1 beginbfchar\n<41> <0041>\nendbfchar\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (AB) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /FoxitSerif /FirstChar 65 \
                 /LastChar 66 /Widths [722 722] /FontDescriptor 7 0 R /Encoding << /Type \
                 /Encoding /Differences [66 /{name}] >> \
                 /ToUnicode 8 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /FoxitSerif /Flags 34 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile3 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Subtype /Type1C /Length {}", program.len()),
                &program,
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_shown_code_the_producers_cmap_leaves_out_is_derived_and_the_producers_value_kept() {
    // ISO 19005-2 section 6.2.11.7.2: the CMap maps "the character codes to Unicode values" of
    // "at least all referenced glyphs". `A.sc` is in neither list, so no exemption holds and the
    // producer's map, which states 0x41 only, leaves a shown code out. The Adobe Glyph List
    // Specification's algorithm drops the suffix and reads `A`, so §9.10.2's second method derives
    // U+0041 for 0x42, and the producer's own value for 0x41 is carried across (ADR 5944).
    let source = a_type1_font_mapping_one_of_two_codes_with("A.sc");
    let row = "fonts/to-unicode-maps-every-shown-code";
    assert!(
        holds(&source, Target::Two(Level::U))
            .failures()
            .any(|failed| failed.id == row),
        "the map leaves a shown code out before anything is converted"
    );
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    let decided = decision(&report, row);
    assert_eq!(decided.rewrite(), Some(Rewrite::ToUnicode), "{decided:?}");
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::U)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("every-shown-code-mapped.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let derived = derived_cmap(&output);
    assert!(
        derived.contains("<41> <0041>") && derived.contains("<42> <0041>"),
        "both shown codes are mapped: {derived}"
    );
}

#[test]
fn a_shown_code_nothing_in_the_file_maps_is_the_loss_unknown_character() {
    // `doc/pdf-a-conversion-limits.md` section 4.3: a code whose meaning is not derivable is
    // never given one. `g471` is a subsetter's label the Adobe Glyph List's algorithm reads nothing
    // from, and the producer's map is silent on it (ADR 5944), so it is U+FFFD where that loss is
    // accepted, and Level U is out of reach where it is not (`doc/adr/10021`).
    let source = a_type1_font_mapping_one_of_two_codes_with("g471");
    let map = unknown_only_where_accepted(&source, "fonts/to-unicode-maps-every-shown-code");
    assert_eq!(map.matches("<FFFD>").count(), 1, "{map}");
    assert_eq!(map.matches("beginbfchar").count(), 1, "{map}");
    assert!(
        map.contains("2 beginbfchar"),
        "the other code keeps its own: {map}"
    );
}

#[test]
fn a_private_use_character_no_actual_text_covers_is_refused_at_the_content_stream_fence() {
    // ISO 19005-2 section 6.2.11.7.3: at Level A a character the `/ToUnicode` maps into the
    // Private Use Area needs an `/ActualText`, which covers a span of the producer's content
    // stream and states what the character was for. Neither is in the file, so the row is a
    // refusal that names the fence rather than a value this converter would have to invent
    // (ADR 5858's row, ADR 5945).
    let source = a_font_whose_cmap_states("/WinAnsiEncoding", "<41> <E000>");
    let row = "fonts/actual-text-covers-private-use-characters";
    assert!(
        holds(&source, Target::Two(Level::A))
            .failures()
            .any(|failed| failed.id == row),
        "the showing no replacement text covers fails the row before anything is converted"
    );
    let (report, output) = convert(&source, Target::Two(Level::A), Authorisations::default());
    let decided = decision(&report, row);
    let Decision::Refused(Because::TheFence(why)) = &decided else {
        panic!("the row is refused at the fence: {decided:?}");
    };
    assert!(why.contains("Private Use Area"), "{why}");
    assert!(output.is_none(), "and no file is written");
}

/// 3330-C03, ADR 10220: a glyph called `uniE001` spells a private-use value (the Adobe Glyph List's
/// own algorithm), and ISO 19005-2 section 6.2.11.7.3 asks an `/ActualText` around such a value at
/// Level A. The name brings it into the map where every showing has one, and at Level U, which asks
/// nothing. Else the code is unknown, at the loss, and the file is written.
#[test]
fn a_private_use_value_a_name_spells_is_written_only_where_no_requirement_waits_for_it() {
    let tagged = "/MarkInfo << /Marked true >> /StructTreeRoot << /Type /StructTreeRoot >>";
    let covered = "/Span << /ActualText (seal) >> BDC (A) Tj EMC";
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    for (level, shows, value) in [
        (Level::A, "(A) Tj", "FFFD"),
        (Level::A, covered, "E001"),
        (Level::A, &format!("(A) Tj {covered}"), "FFFD"),
        (Level::U, "(A) Tj", "E001"),
    ] {
        let source = a_type_three_font_shown_by("uniE001", shows, tagged);
        let target = Target::Two(level);
        let (report, output) = convert(&source, target, authorised);
        let output = written(&report, output);
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let map = derived_cmap(&output);
        assert!(
            map.contains(&format!("<41> <{value}>")),
            "{target} {shows}: {map}"
        );
    }
}

/// A PDF/A-2 fixture whose one font is a Type 3 calling its single glyph `name`.
///
/// Drawing code 0x41, with a `/ToUnicode` `CMap` that states U+0000 for it — the placeholder
/// ISO 19005-2 section 6.2.11.7.2's last sentence forbids, and the only requirement the fixture
/// fails. §9.6.4 requires the `/Encoding` of a Type 3 font to be a dictionary whose
/// `/Differences` array describes the whole encoding, so the array below *is* the glyph
/// selection §9.10.2's second method asks about.
///
/// The glyph procedure opens with `d1`, which §9.6.4 makes a declaration of the glyph's width
/// and bounding box and after which "colour operators shall be ignored" — so the procedure
/// states no colour space and section 6.2.4's rules have nothing to catch. The page selects a
/// `CalGray` for the same reason [`a_font_whose_cmap_states`] does.
fn a_type_three_font_naming(name: &str) -> Vec<u8> {
    a_type_three_font_shown_by(name, "(A) Tj", "")
}

/// [`a_type_three_font_naming`]'s font, shown by `shows`, in a file with `catalog` in its catalogue.
fn a_type_three_font_shown_by(name: &str, shows: &str, catalog: &str) -> Vec<u8> {
    let glyph = b"1000 0 0 0 1000 1000 d1\n0 0 1000 1000 re f\n".to_vec();
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         1 beginbfchar\n<41> <0000>\nendbfchar\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    Conforming {
        catalog: catalog.to_owned(),
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td {shows} ET").into_bytes(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 7 0 R /Encoding 8 0 R /FirstChar 65 \
             /LastChar 65 /Widths [1000] /Resources << >> /ToUnicode 10 0 R >>"
                .to_owned(),
            format!("<< /{name} 9 0 R >>"),
            format!("<< /Type /Encoding /Differences [65 /{name}] >>"),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", glyph.len()), &glyph),
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The streams of a `/ToUnicode` and the maps it is based on, objects `first` on: each of `maps` is
/// the lines of one `beginbfchar` section, and each stream's `/UseCMap` names the next (ISO 32000-2
/// §9.10.3).
fn to_unicode_chain(codespace: &str, maps: &[&str], first: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut left = maps.iter().zip(first..).peekable();
    while let Some((mapping, _)) = left.next() {
        let cmap = format!(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CMapName /Test def\n/CMapType 2 def\n\
             1 begincodespacerange\n{codespace}\nendcodespacerange\n\
             {} beginbfchar\n{mapping}\nendbfchar\n\
             endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n",
            mapping.lines().count()
        );
        let base = left
            .peek()
            .map_or_else(String::new, |(_, next)| format!("/UseCMap {next} 0 R"));
        out.push(stream(
            &format!("{base} /Length {}", cmap.len()),
            cmap.as_bytes(),
        ));
    }
    out
}

/// A Type 3 font showing codes 0x41 and 0x42, whose `/Differences` names them `A` and `name`, with
/// a producer's `/ToUnicode` that maps 0x41 alone — the Type 3 twin of
/// [`a_type1_font_mapping_one_of_two_codes_with`], reaching `fonts/to-unicode-maps-every-shown-code`
/// through the validator's reading of a Type 3 font's codes as its bytes (ADR 5886).
fn a_type_three_font_mapping_one_of_two_codes_with(name: &str) -> Vec<u8> {
    a_type_three_font_mapped_by(name, &["<41> <0041>"])
}

/// The font above with a `/ToUnicode` of the first of `maps`, based through its `/UseCMap` on the
/// next.
fn a_type_three_font_mapped_by(name: &str, maps: &[&str]) -> Vec<u8> {
    a_type_three_font_showing("(AB) Tj", name, to_unicode_chain("<00> <FF>", maps, 10))
}

/// The font above shown by `shows`, with the streams `maps`, objects 10 on, whose first is its
/// `/ToUnicode`.
fn a_type_three_font_showing(shows: &str, name: &str, maps: Vec<Vec<u8>>) -> Vec<u8> {
    let glyph = b"1000 0 0 0 1000 1000 d1\n0 0 1000 1000 re f\n".to_vec();
    let mut binary_objects = vec![stream(&format!("/Length {}", glyph.len()), &glyph)];
    binary_objects.extend(maps);
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td {shows} ET").into_bytes(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 7 0 R /Encoding 8 0 R /FirstChar 65 \
             /LastChar 66 /Widths [1000 1000] /Resources << >> /ToUnicode 10 0 R >>"
                .to_owned(),
            format!("<< /A 9 0 R /{name} 9 0 R >>"),
            format!("<< /Type /Encoding /Differences [65 /A /{name}] >>"),
        ],
        binary_objects,
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_type_three_fonts_shown_code_its_cmap_leaves_out_is_derived_from_its_differences() {
    // ISO 19005-2 section 6.2.11.7.2 binds a Type 3 font's map as it binds a Type 1 font's, and
    // the validator now reads a Type 3 font's codes as its bytes (§9.4.3, ADR 5886), so the row
    // fires on it. Table 112 makes the font's `/Differences` "the complete character encoding",
    // so `/A.sc` is the name §9.10.2's second method reads, and the Adobe Glyph List
    // Specification's algorithm drops the suffix and answers U+0041; the producer's own value
    // for 0x41 is carried across (ADR 5944, ADR 5973).
    let source = a_type_three_font_mapping_one_of_two_codes_with("A.sc");
    let row = "fonts/to-unicode-maps-every-shown-code";
    assert!(
        holds(&source, Target::Two(Level::U))
            .failures()
            .any(|failed| failed.id == row),
        "the map leaves a shown code of a Type 3 font out before anything is converted"
    );
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    let decided = decision(&report, row);
    assert_eq!(decided.rewrite(), Some(Rewrite::ToUnicode), "{decided:?}");
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::U)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("type3-every-shown-code-mapped.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let derived = derived_cmap(&output);
    assert!(
        derived.contains("<41> <0041>") && derived.contains("<42> <0041>"),
        "both shown codes are mapped: {derived}"
    );
}

#[test]
fn a_type_three_fonts_shown_code_nothing_maps_is_the_loss_unknown_character() {
    // The Type 3 control: `/C66` is a glyph procedure's name the Adobe Glyph List's algorithm
    // reads nothing from, and the producer's map is silent on it, so the code is
    // unknown and the other keeps the character the map states (ADR 5974, ADR 10021).
    let source = a_type_three_font_mapping_one_of_two_codes_with("C66");
    let map = unknown_only_where_accepted(&source, "fonts/to-unicode-maps-every-shown-code");
    assert_eq!(map.matches("<FFFD>").count(), 1, "{map}");
}

#[test]
fn a_type_three_fonts_differences_array_is_the_glyph_selection_the_cmap_is_derived_from() {
    // ISO 19005-2 section 6.2.11.7.2's second exemption names Type 3 beside Type 1, and for the
    // same reason: both select a glyph by name. §9.6.4 makes a Type 3 glyph a `/CharProcs`
    // content stream rather than a program, so there is no font program to load — the name is in
    // the `/Differences` array instead, and `/A` is a name the Adobe Glyph List answers U+0041
    // for. Nothing is guessed: both halves are tables the standard prints (ADR 1115).
    let source = a_type_three_font_naming("A");
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    let decided = decision(&report, "fonts/to-unicode-values-are-usable");
    assert_eq!(
        decided.rewrite(),
        Some(Rewrite::ToUnicode),
        "a Type 3 font's own encoding names its glyph, so the CMap derives: {decided:?}"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::U)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    let derived = derived_cmap(&output);
    assert!(
        derived.contains("<41>") && derived.contains("<0041>"),
        "the derived CMap maps the drawn code to the character its glyph name stands for: \
         {derived}"
    );
}

#[test]
fn a_type_three_fonts_unlisted_name_is_unknown_and_the_font_is_read() {
    // The control for the test above, and the sentence is what it is about. A Type 3 font is one
    // `pdf_font` refuses to load at all, so a converter that reached for a `LoadedFont` first
    // told every one of them that its font could not be read — which is true of the program and
    // says nothing about the file. What is true of *this* file is that `/g4711` is a subsetter's
    // private label, in neither list ISO 19005-2 section 6.2.11.7.2's second exemption names.
    let source = a_type_three_font_naming("g4711");
    let map = unknown_only_where_accepted(&source, "fonts/to-unicode-values-are-usable");
    assert!(map.contains("<41> <FFFD>"), "{map}");
}

/// A Type 3 font in Pol.pdf's shape: two glyph procedures named `/0` and `/1`, shown by the codes
/// 48 and 49, and no `/ToUnicode` at all.
fn a_type_three_font_with_digit_names() -> Vec<u8> {
    let glyph = b"1000 0 0 0 1000 1000 d1\n0 0 1000 1000 re f\n".to_vec();
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (01) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 7 0 R /Encoding 8 0 R /FirstChar 48 \
             /LastChar 49 /Widths [1000 1000] /Resources << >> >>"
                .to_owned(),
            "<< /0 9 0 R /1 9 0 R >>".to_owned(),
            "<< /Type /Encoding /Differences [48 /0 /1] >>".to_owned(),
        ],
        binary_objects: vec![stream(&format!("/Length {}", glyph.len()), &glyph)],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_type_three_fonts_digit_names_state_no_character() {
    // ISO 19005-2 section 6.2.11.7.2 asks a level U file for a `/ToUnicode` on this font, and
    // §9.10.2's second method derives a value only from a glyph name the Adobe Glyph List or
    // Annex D lists. Annex D lists the digit glyphs as `zero` and `one`; `/0` and `/1` are names
    // the producer gave its `/CharProcs` entries (§9.6.4), which say which procedure draws and
    // not which character it stands for. The clause's last sentence lets a processor choose a
    // character to extract, which is not a statement a file may carry as its producer's
    // (`doc/adr/5974`), so each code is mapped to
    // U+FFFD, and only where that loss is accepted (`doc/adr/10021`).
    let map = unknown_only_where_accepted(
        &a_type_three_font_with_digit_names(),
        "fonts/to-unicode-present",
    );
    assert!(
        map.contains("<30> <FFFD>") && map.contains("<31> <FFFD>"),
        "{map}"
    );
    // The control: at level B the clause asks no map, so the same font converts.
    let (report, output) = convert(
        &a_type_three_font_with_digit_names(),
        Target::Two(Level::B),
        Authorisations::default(),
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("type3-digit-names-2b.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
}

/// A composite font over Liberation Sans, embedded, whose page shows CID `code`, `width` wide, and
/// which states no `/ToUnicode`.
fn a_composite_font_without_a_map(code: u16, width: u16) -> Vec<u8> {
    a_composite_font_mapped_by(code, width, &[])
}

/// The font above with a `/ToUnicode` of the first of `maps`, each a line of `beginbfchar`, based
/// through its `/UseCMap` on the next.
fn a_composite_font_mapped_by(code: u16, width: u16, maps: &[&str]) -> Vec<u8> {
    let maps = to_unicode_chain("<0000> <FFFF>", maps, 10);
    a_font_of_a_collection("Identity", (code, code), width, maps)
}

/// The font above of Adobe's collection `ordering`, whose page shows the CID and whose
/// `/CIDToGIDMap` sends it to the glyph given; `maps` are the streams of its `/ToUnicode`, objects 10
/// on.
fn a_font_of_a_collection(
    ordering: &str,
    (code, glyph): (u16, u16),
    width: u16,
    maps: Vec<Vec<u8>>,
) -> Vec<u8> {
    let glyphs = maps.len().saturating_add(10);
    let has_a_map = !maps.is_empty();
    let mut binary_objects = vec![stream(
        &format!("/Length {}", LIBERATION_SANS.len()),
        LIBERATION_SANS,
    )];
    binary_objects.extend(maps);
    let glyphs = if code == glyph {
        "/Identity".to_owned()
    } else {
        let mut map = vec![0_u8; usize::from(code) * 2];
        map.extend_from_slice(&glyph.to_be_bytes());
        binary_objects.push(stream(&format!("/Length {}", map.len()), &map));
        format!("{glyphs} 0 R")
    };
    let to_unicode = if has_a_map { "/ToUnicode 10 0 R" } else { "" };
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <{code:04X}> Tj ET").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
                 /DescendantFonts [7 0 R] {to_unicode} >>"
            ),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo \
                 << /Registry (Adobe) /Ordering ({ordering}) /Supplement 0 >> /FontDescriptor 8 0 R \
                 /DW 1000 /W [{code} [{width}]] /CIDToGIDMap {glyphs} >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects,
        ..Conforming::part_two()
    }
    .build()
}

/// The `Identity` ordering is none of the four character collections ISO 19005-2 section
/// 6.2.11.7.2's third exemption names, so this font needs a `/ToUnicode` map and has none.
/// §9.7.4.2 makes its codes select a CID, an index into the glyphs of the font that defined it,
/// which says nothing about any character; what can is the program's own Unicode `cmap`, which
/// names glyph 36 of Liberation Sans `A` and glyph 1 nothing. The first is the file's own statement
/// and loses nothing; the second is unknown (`doc/adr/10021`).
#[test]
fn a_composite_fonts_codes_are_read_through_its_programs_own_unicode_table() {
    let row = "fonts/to-unicode-present";
    let target = Target::Two(Level::U);
    let source = a_composite_font_without_a_map(36, 667);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, row),
        Decision::Mechanical(Rewrite::ToUnicode)
    );
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(drawn(&source), drawn(&output));
    assert_eq!(conversion(&report).unknown_characters, []);
    let map = derived_cmap(&output);
    assert!(map.contains("<0024> <0041>"), "{map}");
    let map = unknown_only_where_accepted(&a_composite_font_without_a_map(1, 0), row);
    assert!(map.contains("<0001> <FFFD>"), "{map}");
}

/// What the font of `output` maps `codes` to, read as a reader reads it: the map and the one it is
/// based on.
fn mapped(output: &[u8], codes: &[u32]) -> Vec<Option<String>> {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .xref()
        .object_numbers()
        .map(|number| held.get(ObjectId::new(number, 0)))
        .find_map(|object| {
            let dict = object.as_dict()?;
            dict.get("ToUnicode").is_some().then(|| dict.clone())
        })
        .expect("a font states a map");
    let map = pdf_font::to_unicode(&held, &font);
    codes
        .iter()
        .map(|code| {
            let mut text = String::new();
            map.append(*code, &mut text).then_some(text)
        })
        .collect()
}

/// `source` converts to `target` with nothing lost, and its font then maps `codes` to `wanted`.
fn keeps_what_the_file_states(source: &[u8], target: Target, codes: &[u32], wanted: &[&str]) {
    let (report, output) = convert(source, target, Authorisations::default());
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(drawn(source), drawn(&output));
    assert_eq!(conversion(&report).unknown_characters, []);
    let wanted: Vec<Option<String>> = wanted.iter().map(|&text| Some(text.to_owned())).collect();
    assert_eq!(mapped(&output, codes), wanted);
}

/// ISO 19005-2 section 6.2.11.7.2 refuses U+0000, U+FEFF and U+FFFE as "simply placeholders", so a
/// map that gives a code one of them has not said what it stands for. The program inside the file
/// has: the (3, 1) `cmap` of Liberation Sans names glyph 36 `A` (ADR 10098). Part 4 recommends the
/// mapping (section 6.2.10.7), and the character is written there as well.
#[test]
fn a_placeholder_in_the_producers_map_does_not_hide_what_the_program_states() {
    for placeholder in ["0000", "FEFF", "FFFE"] {
        let source = a_composite_font_mapped_by(36, 667, &[&format!("<0024> <{placeholder}>")]);
        for target in [Target::Two(Level::U), Target::Four(Flavour::Plain)] {
            keeps_what_the_file_states(&source, target, &[0x24], &["A"]);
        }
    }
}

/// ISO 32000-2 §9.10.3 lets a `/ToUnicode` be based on another through its `/UseCMap`, and Table 118
/// has it hold only what differs. A code whose character stands in the base is mapped, whichever
/// other code brings the font to be rewritten (ADR 10099).
#[test]
fn a_character_the_map_a_to_unicode_is_based_on_states_is_the_files() {
    let target = Target::Two(Level::U);
    // The first map leaves nothing to do, and the second has a placeholder the name answers for.
    for own in ["<41> <0041>", "<41> <0000>"] {
        let source = a_type_three_font_mapped_by("C66", &[own, "<42> <0042>"]);
        keeps_what_the_file_states(&source, target, &[0x41, 0x42], &["A", "B"]);
    }
    // A placeholder of the base's, of a code the page shows and of one it does not.
    let source = a_type_three_font_mapped_by("C66", &["<41> <0041>", "<42> <0000>"]);
    let map = unknown_only_where_accepted(&source, "fonts/to-unicode-values-are-usable");
    assert!(
        map.contains("<41> <0041>") && map.contains("<42> <FFFD>"),
        "{map}"
    );
    let source =
        a_composite_font_mapped_by(36, 667, &["<0024> <0041>\n<0025> <0042>", "<0026> <0000>"]);
    for target in [target, Target::Four(Flavour::Plain)] {
        keeps_what_the_file_states(&source, target, &[0x24, 0x25], &["A", "B"]);
    }
}

/// By the Adobe Glyph List Specification `uni0000` spells U+0000, which ISO 19005-2 section
/// 6.2.11.7.2 refuses in a map: the name states no character, and the document converts with the code
/// unknown.
#[test]
fn a_glyph_name_that_spells_a_refused_value_states_no_character() {
    for name in ["uni0000", "uniFEFF", "uniFFFE"] {
        let map = unknown_only_where_accepted(
            &a_type_three_font_naming(name),
            "fonts/to-unicode-values-are-usable",
        );
        assert!(map.contains("<41> <FFFD>"), "{name}: {map}");
    }
}

/// `source`, whose Type 3 font shows two codes, converted at Level U with an unknown character
/// accepted: the line of the report about the font.
fn said_of_the_unknown(source: &[u8]) -> String {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    // A map with an entry nobody can read is written as it was read, at a loss of its own.
    authorised.authorise(Loss::FontMapsAsRead);
    // A stream that does not decode is written as what was read of it, whatever it is for.
    authorised.authorise(Loss::DamagedDataAsDecoded);
    let (report, output) = convert(source, Target::Two(Level::U), authorised);
    let said = conversion(&report).render();
    assert!(output.is_some(), "{said}");
    let at = said
        .find("each mapped to U+FFFD")
        .unwrap_or_else(|| panic!("a font is named: {said}"));
    said[at..].lines().nth(1).expect("the font").to_owned()
}

/// A map this reader stopped reading, or read past an entry of, may name the code, so the report
/// says what was not read and never that the file is silent (ADR 10100). The bound is
/// `ToUnicode`'s 65 536 single mappings, met here by codes of four bytes the page does not show.
#[test]
fn a_map_not_read_whole_is_said_so_and_not_given_out_as_the_files_silence() {
    let mut map = String::from("<41> <0000>");
    for code in 0..65_536 {
        let _ =
            std::fmt::Write::write_fmt(&mut map, format_args!("\n<{:08X}> <0058>", code + 65_536));
    }
    map.push_str("\n<42> <0042>");
    let said = said_of_the_unknown(&a_type_three_font_mapped_by("C66", &[&map]));
    assert!(said.contains("max_tounicode_singles"), "{said}");
    assert!(!said.contains("states no character"), "{said}");

    let said = said_of_the_unknown(&a_type_three_font_mapped_by(
        "C66",
        &["<41> <0000>\n<42> /B"],
    ));
    assert!(said.contains("could not be read"), "{said}");
    assert!(!said.contains("states no character"), "{said}");

    let said = said_of_the_unknown(&a_type_three_font_mapped_by("C66", &["<41> <0041>"]));
    assert!(said.contains("states no character"), "{said}");
}

/// A map the font's own is based on may name the code as well, and a base this reader did not read is
/// no silence of the file's (ADR 10100). Three ways to that: a chain of `/UseCMap` past the depth this
/// reader follows, a base whose data does not decode, and a published name this program does not
/// carry.
#[test]
fn a_base_that_was_not_read_is_not_given_out_as_the_files_silence() {
    let own = "<41> <0000>";
    let filler = "<43> <0043>";
    let chain = [own, filler, filler, filler, filler, filler, "<42> <0042>"];
    let based_on = |base: &str| {
        let map = format!("1 beginbfchar\n{own}\nendbfchar\n");
        let own = stream(
            &format!("/UseCMap {base} /Length {}", map.len()),
            map.as_bytes(),
        );
        let undecodable = stream("/Filter /FlateDecode /Length 4", b"junk");
        a_type_three_font_showing("(AB) Tj", "C66", vec![own, undecodable])
    };
    for (source, why) in [
        (a_type_three_font_mapped_by("C66", &chain), "a chain of"),
        (based_on("11 0 R"), "could not be decoded"),
        (based_on("/No-Such-UCS2"), "does not carry"),
    ] {
        let said = said_of_the_unknown(&source);
        assert!(said.contains(why), "{said}");
        assert!(!said.contains("states no character"), "{said}");
    }
}

/// A `/ToUnicode` written again keeps its way to a base past the depth this reader follows, because
/// what that base states is the file's (ADR 10174). A base named and published by nobody is no part of
/// an archive (ISO 32000-2 §9.10.3, ISO 19005-2 section 5.1), and the report says that it went.
#[test]
fn a_map_written_again_keeps_the_way_to_a_base_nobody_read() {
    let map = "1 beginbfchar\n<41> <D800>\nendbfchar\n";
    let own = stream(
        &format!("/UseCMap /No-Such-UCS2 /Length {}", map.len()),
        map.as_bytes(),
    );
    let source = a_type_three_font_showing("(A) Tj", "C66", vec![own]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::FontMapsAsRead);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    let said = conversion(&report).render();
    assert!(said.contains("names it no more"), "{said}");
    assert!(said.contains("does not carry"), "{said}");

    let filler = "<44> <0044>";
    let chain = [
        "<41> <0041>",
        "<43> <0000>",
        filler,
        filler,
        filler,
        filler,
        "<42> <0042>",
    ];
    let source = a_type_three_font_mapped_by("C66", &chain);
    let four = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, four, Authorisations::default());
    let output = written(&report, output);
    assert_eq!(holds(&output, four).verdict(), Verdict::Conforms);
    // Read by this reader, whose depth the map on top no longer spends: the character is met.
    let character = |text: &str| Some(text.to_owned());
    assert_eq!(
        mapped(&output, &[0x41, 0x42, 0x43]),
        [character("A"), character("B"), None]
    );
    keeps_what_the_file_states(&source, Target::Two(Level::U), &[0x41, 0x42], &["A", "B"]);
}

/// A map written again for its placeholder alone, every code shown having its character, holds
/// nothing of a base this reader did not read, and that base may speak of codes no page shows. The
/// report says so (ADR 10224); of a map whose base was read it says nothing.
#[test]
fn a_map_written_again_for_a_placeholder_says_that_its_unread_base_went() {
    let on = |base: &str| {
        let map = "2 beginbfchar\n<41> <0000>\n<42> <0042>\nendbfchar\n";
        let own = stream(
            &format!("/UseCMap {base} /Length {}", map.len()),
            map.as_bytes(),
        );
        let mut maps = vec![own];
        maps.extend(to_unicode_chain("<00> <FF>", &["<43> <0043>"], 11));
        a_type_three_font_showing("(AB) Tj", "C66", maps)
    };
    for (base, went) in [("/No-Such-UCS2", true), ("11 0 R", false)] {
        let (report, output) = convert(&on(base), Target::Two(Level::U), Authorisations::default());
        let output = written(&report, output);
        let character = |text: &str| Some(text.to_owned());
        assert_eq!(
            mapped(&output, &[0x41, 0x42]),
            [character("A"), character("B")]
        );
        let said = conversion(&report).render();
        assert_eq!(
            said.contains("without the map it was based on"),
            went,
            "{said}"
        );
    }
}

/// A map whose own data did not decode is based on nothing, so what the archive is without is the
/// rest of that map, and the report does not speak of a base (ADR 10280). `B.sc` is no name of the
/// standard Latin set, so section 6.2.11.7.2 asks a map of the font.
#[test]
fn a_map_whose_own_data_did_not_decode_is_not_said_to_have_lost_a_base() {
    let undecodable = stream("/Filter /FlateDecode /Length 4", b"junk");
    let source = a_type_three_font_showing("(AB) Tj", "B.sc", vec![undecodable]);
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::DamagedDataAsDecoded);
    let (report, output) = convert(&source, Target::Two(Level::U), authorised);
    let output = written(&report, output);
    let character = |text: &str| Some(text.to_owned());
    assert_eq!(
        mapped(&output, &[0x41, 0x42]),
        [character("A"), character("B")]
    );
    let said = conversion(&report).render();
    assert!(said.contains("without what was not read of it"), "{said}");
    assert!(said.contains("could not be decoded"), "{said}");
    assert!(!said.contains("the map it was based on"), "{said}");
}

/// Adobe's published tables hold U+FFFD for a CID of no character (`Adobe-CNS1-UCS2`, 0x7C) and
/// `Adobe-KR-UCS2` U+0000 (0x2DB8), so a collection's answer is asked what every source's is (ADR
/// 10098). Where the program names the glyph, its character is written; where nothing does, the code
/// is the loss `unknown-character`, and part 4, which only recommends the mapping, leaves it out.
#[test]
fn a_collections_table_that_names_no_character_states_none() {
    let four = Target::Four(Flavour::Plain);
    let font = |ordering: &str, code: u16, glyph: u16, width: u16| {
        let map = format!("<{code:04X}> <0000>");
        let maps = to_unicode_chain("<0000> <FFFF>", &[&map], 10);
        a_font_of_a_collection(ordering, (code, glyph), width, maps)
    };
    for (ordering, code) in [("CNS1", 0x007C_u16), ("KR", 0x2DB8)] {
        for target in [Target::Two(Level::U), four] {
            let source = font(ordering, code, 36, 667);
            keeps_what_the_file_states(&source, target, &[u32::from(code)], &["A"]);
        }
        // Glyph 1 of Liberation Sans, whose program says nothing of it.
        let source = font(ordering, code, 1, 0);
        let map = unknown_only_where_accepted(&source, "fonts/to-unicode-values-are-usable");
        assert!(map.contains(&format!("<{code:04X}> <FFFD>")), "{map}");
        let (report, output) = convert(&source, four, Authorisations::default());
        let output = written(&report, output);
        assert_eq!(mapped(&output, &[u32::from(code)]), [None], "{ordering}");
    }
}

/// ISO 32000-2 Table 118: a map with a `/UseCMap` "shall specify only the character mappings that
/// differ from the referenced `CMap`", so the child's mapping of a code stands in the base's place, a
/// placeholder's as any other. Taking the placeholder out does not bring the base's character back:
/// the code reads as unknown before the conversion and after it, at each target (ADR 10099).
#[test]
fn a_character_the_map_on_top_replaced_does_not_come_back() {
    let four = Target::Four(Flavour::Plain);
    let source = a_type_three_font_mapped_by("C66", &["<41> <0041>\n<42> <0000>", "<42> <0058>"]);
    let (report, output) = convert(&source, four, Authorisations::default());
    let output = written(&report, output);
    assert_eq!(holds(&output, four).verdict(), Verdict::Conforms);
    let character = Some("A".to_owned());
    assert_eq!(mapped(&output, &[0x41, 0x42]), [character, None]);
    let map = unknown_only_where_accepted(&source, "fonts/to-unicode-values-are-usable");
    assert!(
        map.contains("<41> <0041>") && map.contains("<42> <FFFD>"),
        "{map}"
    );
    // A code no page shows, where nothing is lost and the producer's map is what is restated: what
    // else the base maps is kept.
    let source = a_composite_font_mapped_by(
        36,
        667,
        &[
            "<0024> <0041>\n<0025> <0000>",
            "<0025> <0058>\n<0026> <0043>",
        ],
    );
    for target in [Target::Two(Level::U), four] {
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = written(&report, output);
        let character = |text: &str| Some(text.to_owned());
        assert_eq!(
            mapped(&output, &[0x24, 0x25, 0x26]),
            [character("A"), None, character("C")],
            "{target}"
        );
    }
}

/// `Adobe-KR-UCS2` states U+0000 for some of its CIDs. A file that names it as the base of its
/// `/ToUnicode` holds no such value, so the row on the map's values has nothing to say; a code the
/// page shows is read through it all the same, and ISO 19005-2 section 6.2.11.7.2 asks a usable value
/// of every referenced glyph (ADR 10099).
#[test]
fn a_shown_code_a_published_base_maps_to_nothing_usable_is_found_and_mended() {
    let row = "fonts/to-unicode-maps-every-shown-code";
    let target = Target::Two(Level::U);
    let font = |code: u16, glyph: u16, width: u16| {
        let map = "1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
                   1 beginbfchar\n<0024> <0041>\nendbfchar\n";
        let map = stream(
            &format!("/UseCMap /Adobe-KR-UCS2 /Length {}", map.len()),
            map.as_bytes(),
        );
        a_font_of_a_collection("Identity", (code, glyph), width, vec![map])
    };
    let failed = |source: &[u8]| -> Vec<&'static str> {
        holds(source, target)
            .failures()
            .map(|failed| failed.id)
            .filter(|id| id.starts_with("fonts/"))
            .collect()
    };
    assert_eq!(failed(&font(0x24, 0x24, 667)), [] as [&str; 0]);

    let source = font(0x2DB8, 0x24, 667);
    assert_eq!(failed(&source), [row]);
    keeps_what_the_file_states(&source, target, &[0x2DB8], &["A"]);
    let map = unknown_only_where_accepted(&font(0x2DB8, 1, 0), row);
    assert!(map.contains("<2DB8> <FFFD>"), "{map}");
}

/// ISO 32000-2 Table D.6 lists `a12` as a glyph of `ZapfDingbats`, and it is a character by that
/// table in that font alone. `dvips` calls the glyphs of its Type 3 fonts `a` and the code, which is
/// a label: the file states no character by it.
#[test]
fn a_dingbats_name_in_another_font_is_nobodys_character() {
    let source = a_type_three_font_naming("a12");
    let map = unknown_only_where_accepted(&source, "fonts/to-unicode-values-are-usable");
    assert!(map.contains("<41> <FFFD>"), "{map}");
}

/// Foxit's Dingbats, whose glyph names are those of ISO 32000-2 Table D.6.
const FOXIT_DINGBATS: &[u8] = include_bytes!("../../../data/standard-fonts/FoxitDingbats.pfb");

/// An embedded Type 1 font named `base_font`, of codes 0x41 and 0x42 under `encoding`, that states no
/// `/ToUnicode`; its page shows `shows`.
fn an_embedded_dingbats_font(base_font: &str, encoding: &str, shows: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td ({shows}) Tj ET").into_bytes(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{base_font} /FirstChar 65 /LastChar 66 \
                 /Widths [939 939] /FontDescriptor 7 0 R /Encoding << /Type /Encoding {encoding} >> \
                 >>"
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /{base_font} /Flags 4 /FontBBox [-1 -143 981 \
                 820] /ItalicAngle 0 /Ascent 820 /Descent -143 /CapHeight 700 /StemV 80 /FontFile3 \
                 8 0 R >>"
            ),
        ],
        binary_objects: vec![stream(
            &format!("/Subtype /Type1C /Length {}", FOXIT_DINGBATS.len()),
            FOXIT_DINGBATS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// Table D.6 gives `a12` the character U+261E. A font named for that table keeps its names' meaning
/// whatever base encoding stands under its `/Differences`, by the clones' names of it as well, and
/// when another of its names is nobody's (ADR 10151).
#[test]
fn a_dingbats_name_in_a_dingbats_font_is_its_tables_character() {
    let latin = "/BaseEncoding /WinAnsiEncoding /Differences [65 /a12]";
    for (base_font, encoding) in [
        ("ZapfDingbats", latin),
        ("ABCDEF+ZapfDingbats", "/Differences [65 /a12]"),
        ("D050000L", "/Differences [65 /a12]"),
    ] {
        let source = an_embedded_dingbats_font(base_font, encoding, "A");
        let target = Target::Two(Level::U);
        keeps_what_the_file_states(&source, target, &[0x41], &["\u{261E}"]);
    }
    let source = an_embedded_dingbats_font("ZapfDingbats", "/Differences [65 /a12 /g4711]", "AB");
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::UnknownCharacter);
    let (report, output) = convert(&source, Target::Two(Level::U), authorised);
    let map = derived_cmap(&written(&report, output));
    assert!(
        map.contains("<41> <261E>") && map.contains("<42> <FFFD>"),
        "{map}"
    );
}

/// A name that spells U+FFFD, `uniFFFD` by the Adobe Glyph List Specification, says that the character
/// is unknown, and the methods after it are still asked: the program's own Unicode `cmap` names the
/// glyph (ADR 10098). Two ways a map is written from names: of a font that keeps its encoding, and of a
/// TrueType one made symbolic, whose encoding goes.
#[test]
fn a_glyph_name_that_says_unknown_does_not_hide_what_the_program_states() {
    // One of the names Foxit Symbol's program holds, whose five letters are respelled in place.
    let mut symbol = include_bytes!("../../../data/standard-fonts/FoxitSymbol.pfb").to_vec();
    let at = symbol
        .windows(5)
        .position(|window| window == b"alpha")
        .expect("the program's glyph name");
    symbol.splice(at..at.saturating_add(5), b"uFFFD".iter().copied());
    let program = cff_flavoured_opentype(&symbol);
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /FoxitSymbol /FirstChar 65 /LastChar 65 \
             /Widths [631] /FontDescriptor 7 0 R /Encoding << /Type /Encoding /Differences [65 \
             /uFFFD] >> >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /FoxitSymbol /Flags 4 /FontBBox [-180 -293 1090 \
             1010] /ItalicAngle 0 /Ascent 1010 /Descent -293 /CapHeight 700 /StemV 80 /FontFile3 8 \
             0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!("/Subtype /OpenType /Length {}", program.len()),
            &program,
        )],
        ..Conforming::part_two()
    }
    .build();
    keeps_what_the_file_states(&source, Target::Two(Level::U), &[0x41], &["\u{416}"]);

    // Liberation Sans's glyph of U+0400 is given the name in its `post` table.
    let mut source = a_truetype_font(
        "32",
        "/Encoding << /Differences [65 /uniFFFD] >>",
        Some("A"),
    );
    let at = source
        .windows(8)
        .position(|window| window == b"\x07uni0400")
        .expect("the program's glyph name");
    source.splice(at..at.saturating_add(8), b"\x07uniFFFD".iter().copied());
    let (report, output) = convert(&source, Target::Two(Level::U), Authorisations::default());
    let map = derived_cmap(&written(&report, output));
    assert!(map.contains("<41> <0400>"), "{map}");
}

/// ISO 32000-2 §14.9.4 has an `/ActualText` stand in the place of what its sequence shows, so a code
/// shown nowhere else loses no character where the file names none for it: whoever searches, copies
/// or reads aloud meets the replacement. The map holds U+FFFD for it all the same, because ISO 19005-2
/// section 6.2.11.7.2 asks a value of every code. Shown once outside such a sequence, inside one whose
/// property list cannot be read, or under a tag the clause gives the entry no meaning for, the code is
/// unknown there.
#[test]
fn a_code_shown_only_under_a_replacement_text_loses_no_character() {
    let font = |shows: &str| {
        let maps = to_unicode_chain("<00> <FF>", &["<41> <0041>"], 10);
        a_type_three_font_showing(shows, "C66", maps)
    };
    let replaced = "(A) Tj /Span << /ActualText (b) >> BDC (B) Tj EMC";
    let source = font(replaced);
    let target = Target::Two(Level::U);
    let (report, output) = convert(&source, target, Authorisations::default());
    let output = written(&report, output);
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).unknown_characters, []);
    let map = derived_cmap(&output);
    assert!(
        map.contains("<41> <0041>") && map.contains("<42> <FFFD>"),
        "{map}"
    );
    let row = "fonts/to-unicode-maps-every-shown-code";
    for shows in [
        format!("{replaced} (B) Tj"),
        "(A) Tj /Span /NoSuchList BDC (B) Tj EMC".to_owned(),
        "(A) Tj /P << /ActualText (b) >> BDC (B) Tj EMC".to_owned(),
    ] {
        let map = unknown_only_where_accepted(&font(&shows), row);
        assert!(map.contains("<42> <FFFD>"), "{shows}: {map}");
    }
}

/// The loss's own text, which a person reads before accepting it, promises no more than was read
/// (ADR 10100).
#[test]
fn the_loss_of_an_unknown_character_promises_what_this_reader_read() {
    let said = Loss::UnknownCharacter.describe();
    assert!(
        said.contains("every character this reader read from the file is written"),
        "{said}"
    );
    assert!(!said.contains("the file does state"), "{said}");
}

/// A part 4 fixture under the header given, whose one composite font embeds its `TrueType`
/// program and states no `/CIDToGIDMap`.
///
/// Code `<0024>` under `Identity-H` is CID 36, which the identity mapping makes glyph 36 of
/// Liberation Sans — its `A`, whose advance of 1366 units in 2048 is the 667 `/W` states. A
/// `/ToUnicode` `CMap` names the character, so the entry under test is the one the fixture lacks.
fn an_embedded_cid_font_stating_no_map_under(header: &'static str) -> Vec<u8> {
    an_embedded_cid_font_stating_no_map(header, Descendant::OwnObject)
}

/// Where [`an_embedded_cid_font_stating_no_map`] writes its Type 0 font's descendant.
#[derive(Clone, Copy)]
enum Descendant {
    /// Object 7, which the `/DescendantFonts` array references.
    OwnObject,
    /// Directly inside the array, as ISO 32000-2 §9.7.6.1 allows; object 7 is then `null`.
    Direct,
    /// `[null]`, as `issue12823.pdf` writes it.
    Null,
}

/// The fixture above with its descendant written where `descendant` says.
fn an_embedded_cid_font_stating_no_map(header: &'static str, descendant: Descendant) -> Vec<u8> {
    an_embedded_cid_font_stating(header, descendant, "")
}

/// The fixture above, its descendant stating `entry` beside its other keys.
fn an_embedded_cid_font_stating(
    header: &'static str,
    descendant: Descendant,
    entry: &str,
) -> Vec<u8> {
    let cid_font = format!(
        "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans \
         /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
         /FontDescriptor 8 0 R {entry} /DW 1000 /W [36 [667]] >>"
    );
    let (array, object_seven) = match descendant {
        Descendant::OwnObject => ("7 0 R".to_owned(), cid_font),
        Descendant::Direct => (cid_font, "null".to_owned()),
        Descendant::Null => ("null".to_owned(), "null".to_owned()),
    };
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
                /CMapName /Test def\n/CMapType 2 def\n\
                1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
                1 beginbfchar\n<0024> <0041>\nendbfchar\n\
                endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0024> Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
                 /DescendantFonts [{array}] /ToUnicode 9 0 R >>"
            ),
            object_seven,
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 10 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
        ],
        header: Some(header),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_cid_to_gid_map_a_pdf_one_file_left_out_is_written_as_identity_at_part_four() {
    // ISO 32000-1's table gives `/CIDToGIDMap` the default `Identity`; ISO 32000-2's Table 115
    // requires the entry and gives none. ISO 32000-2 §I.2 makes a file's label the version
    // "from the PDF standard that describes the set of functionality used by the PDF file", so a
    // file labelled 1.7 said `Identity` by leaving the entry out, and relabelling it as PDF 2.0
    // for a part 4 target writes what it said (ADR 2246).
    let source = an_embedded_cid_font_stating_no_map_under("%PDF-1.7");
    let row = "fonts/cid-to-gid-map-present";
    assert!(
        holds(&source, Target::Four(Flavour::Plain))
            .failures()
            .any(|failed| failed.id == row),
        "the absent entry fails the rule before anything is converted"
    );
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::CidToGidIdentity,
                ..
            }
        ),
        "a statement of what the file said: {:?}",
        decision(&report, row)
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let descendant = held
        .resolve(
            held.get_key(&font_resource(&held), "DescendantFonts")
                .as_array()
                .and_then(|array| array.first())
                .expect("§9.7.6.2's one-element array"),
        )
        .as_dict()
        .cloned()
        .expect("the descendant CIDFont");
    assert_eq!(
        held.get_key(&descendant, "CIDToGIDMap")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Identity".to_vec()),
        "the first edition's default, now stated"
    );
}

#[test]
fn a_cid_to_gid_map_left_out_of_a_direct_descendant_is_written_into_its_type0_font() {
    // `Test-plusminus.pdf`'s shape: the `CIDFont` is written inside the Type 0 font's
    // `/DescendantFonts` array, which §9.7.6.1 allows, so the row reports it at no object
    // (ADR 2413). Where it is written changes nothing about what its absent entry said, so the
    // entry is written there, at both parts (ADR 2432).
    let source = an_embedded_cid_font_stating_no_map("%PDF-1.6", Descendant::Direct);
    let row = "fonts/cid-to-gid-map-present";
    for (target, (report, output)) in [
        (Target::Four(Flavour::Plain), to_part_four(&source)),
        (Target::Two(Level::B), to_part_two(&source)),
    ] {
        let found = holds(&source, target);
        let failed = found
            .failures()
            .find(|failed| failed.id == row)
            .expect("the absent entry fails the rule before anything is converted");
        let Outcome::Failed { places, .. } = &failed.outcome else {
            panic!("a failure");
        };
        assert!(
            places.iter().all(|finding| finding.place.object.is_none()),
            "a direct font is reported at no object"
        );
        assert!(
            matches!(
                decision(&report, row),
                Decision::Stated {
                    rewrite: Rewrite::CidToGidIdentity,
                    ..
                }
            ),
            "{target:?}: {:?}",
            decision(&report, row)
        );
        let output = output.expect("the document converts");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target:?}"
        );
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let font = font_resource(&held);
        let Some(pdf_syntax::Object::Array(kids)) = font.get("DescendantFonts") else {
            panic!("the array is still written in the Type 0 font");
        };
        let descendant = kids.first().map(|kid| held.resolve(kid));
        let Some(pdf_syntax::Object::Dictionary(descendant)) = &descendant else {
            panic!("and it names the descendant: {kids:?}");
        };
        assert_eq!(
            held.get_key(descendant, "CIDToGIDMap")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(b"Identity".to_vec()),
            "{target:?}: the first edition's default, stated in the font that lacked it"
        );
    }
}

#[test]
fn a_direct_descendant_stating_no_type_is_given_type_font_inside_its_type0_font() {
    // A `CIDFont` written inside its Type 0 font's `/DescendantFonts` array is a font by where it
    // stands, so the row reports its missing `/Type` at no object (ADR 2413), and the entry is
    // written where the font is written: inside the array its holder carries (`doc/adr/2608`).
    let stated: &[u8] = b"<< /Type /Font /Subtype /CIDFontType2";
    let mut source = an_embedded_cid_font_stating_no_map("%PDF-1.6", Descendant::Direct);
    let at = source
        .windows(stated.len())
        .position(|window| window == stated)
        .expect("the fixture's descendant");
    // The same length, so that every cross-reference offset still holds.
    source[at..at + stated.len()].copy_from_slice(b"<<             /Subtype /CIDFontType2");
    let row = "fonts/font-dictionary-states-type-font";
    for (target, (report, output)) in [
        (Target::Four(Flavour::Plain), to_part_four(&source)),
        (Target::Two(Level::B), to_part_two(&source)),
    ] {
        let found = holds(&source, target);
        let failed = found
            .failures()
            .find(|failed| failed.id == row)
            .expect("the absent entry fails the rule before anything is converted");
        let Outcome::Failed { places, .. } = &failed.outcome else {
            panic!("a failure");
        };
        assert!(
            places.iter().all(|finding| finding.place.object.is_none()),
            "a direct font is reported at no object"
        );
        assert_eq!(
            decision(&report, row),
            Decision::Mechanical(Rewrite::FontTypeStated),
            "{target:?}"
        );
        let output = output.expect("the document converts");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target:?}"
        );
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let font = font_resource(&held);
        let Some(pdf_syntax::Object::Array(kids)) = font.get("DescendantFonts") else {
            panic!("the array is still written in the Type 0 font");
        };
        let descendant = kids.first().map(|kid| held.resolve(kid));
        let Some(pdf_syntax::Object::Dictionary(descendant)) = &descendant else {
            panic!("and it names the descendant: {kids:?}");
        };
        assert_eq!(
            held.get_key(descendant, "Type")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(b"Font".to_vec()),
            "{target:?}: the one value Table 115 admits, written where the font is written"
        );
    }
}
#[test]
fn a_direct_font_in_an_object_defined_at_generation_two_is_typed_in_that_object() {
    // ISO 32000-2 §7.3.10 names an object by its number and generation together, so a holder the
    // file defines as `6 2 obj` is object 6 2: the row's walk, the holder it names to the
    // converter and the converter's read of it all have to say 6 2, or the converter reads 6 0 —
    // an object the file does not define — as null and refuses a font it can type
    // (`pdf.js/test/pdfs/freetexts.pdf`, whose object 2 2 holds `/Invalid_font` with no `/Type`).
    let stated: &[u8] = b"<< /Type /Font /Subtype /CIDFontType2";
    let mut source = an_embedded_cid_font_stating_no_map("%PDF-1.6", Descendant::Direct);
    let at = source
        .windows(stated.len())
        .position(|window| window == stated)
        .expect("the fixture's descendant");
    source[at..at + stated.len()].copy_from_slice(b"<<             /Subtype /CIDFontType2");
    // The holder, object 6, at generation 2 in its header and in every reference to it: the same
    // lengths, so every cross-reference offset still holds.
    for (from, to) in [(&b"6 0 obj"[..], &b"6 2 obj"[..]), (b"6 0 R", b"6 2 R")] {
        let mut found = 0;
        while let Some(at) = source.windows(from.len()).position(|window| window == from) {
            source[at..at + from.len()].copy_from_slice(to);
            found += 1;
        }
        assert!(
            found > 0,
            "the fixture writes {}",
            String::from_utf8_lossy(from)
        );
    }
    let row = "fonts/font-dictionary-states-type-font";
    for (target, (report, output)) in [
        (Target::Four(Flavour::Plain), to_part_four(&source)),
        (Target::Two(Level::B), to_part_two(&source)),
    ] {
        let found = holds(&source, target);
        let failed = found
            .failures()
            .find(|failed| failed.id == row)
            .expect("the direct font states no Type");
        let Outcome::Failed { places, .. } = &failed.outcome else {
            panic!("a failure");
        };
        assert!(
            places.iter().all(|finding| finding
                .place
                .name
                .as_deref()
                .is_some_and(|name| name.contains("object 6 2"))),
            "{target:?}: the holder is named as the file defines it: {places:?}"
        );
        assert_eq!(
            decision(&report, row),
            Decision::Mechanical(Rewrite::FontTypeStated),
            "{target:?}"
        );
        assert!(
            conversion(&report).settled.is_empty(),
            "{target:?}: a first-pass construction"
        );
        let output = output.expect("the document converts");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target:?}"
        );
        let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let font = font_resource(&held);
        let Some(pdf_syntax::Object::Array(kids)) = font.get("DescendantFonts") else {
            panic!("the array is still written in the Type 0 font");
        };
        let descendant = kids.first().map(|kid| held.resolve(kid));
        let Some(pdf_syntax::Object::Dictionary(descendant)) = &descendant else {
            panic!("and it names the descendant: {kids:?}");
        };
        assert_eq!(
            held.get_key(descendant, "Type")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(b"Font".to_vec()),
            "{target:?}: Table 115's one value, written into the object the file defines"
        );
    }
}

#[test]
fn a_direct_descendant_of_a_pdf_two_file_asks_for_the_map_as_read_at_part_four() {
    // The control for the test above: labelled 2.0, the same direct font is one ISO 32000-2
    // describes, whose Table 115 gives the entry no default, so writing `Identity` is this
    // reader's reading of the silence and asks for the loss that says so (ADR 7157).
    let source = an_embedded_cid_font_stating_no_map("%PDF-2.0", Descendant::Direct);
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "fonts/cid-to-gid-map-present"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CidToGidMapAsRead),
            rewrite: Rewrite::CidToGidIdentity,
        }
    );
    assert!(output.is_none(), "and nothing is written unasked");
}

#[test]
fn a_type0_font_whose_descendant_is_null_is_given_one_that_draws_nothing() {
    // `issue12823.pdf`'s `/DescendantFonts [ null ]`: §7.3.10's null is no `CIDFont`, so
    // §9.7.6.1's Table 119 is failed (ADR 2433); this reader draws nothing for the font and moves
    // past its code by Table 115's default width, and the conversion writes a `CIDFont` that does
    // the same (ADR 3109, `archive/no_descendant.rs` for the page drawn alike).
    let source = an_embedded_cid_font_stating_no_map("%PDF-1.7", Descendant::Null);
    let row = "fonts/descendant-fonts-holds-one-cidfont";
    for (target, (report, output)) in [
        (Target::Four(Flavour::Plain), to_part_four(&source)),
        (Target::Two(Level::B), to_part_two(&source)),
    ] {
        assert!(
            holds(&source, target)
                .failures()
                .any(|failed| failed.id == row),
            "{target:?}: the null descendant fails the row"
        );
        assert!(
            matches!(
                decision(&report, row),
                Decision::Stated {
                    rewrite: Rewrite::SubstituteFontProgram,
                    ..
                }
            ),
            "{target:?}: {:?}",
            decision(&report, row)
        );
        let output = written(&report, output);
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target:?}"
        );
    }
}

#[test]
fn a_cid_to_gid_map_a_pdf_two_file_left_out_asks_for_the_map_as_read_at_part_four() {
    // The control: labelled 2.0, the file is one ISO 32000-2 describes, whose Table 115 has no
    // default for the entry to restate — so writing `Identity` is not a statement of what the file
    // said but of what this reader drew, and it waits on the loss `cid-to-gid-map-as-read`
    // (ADR 7157; `archive/cid_to_gid_as_read.rs` converts it).
    let source = an_embedded_cid_font_stating_no_map_under("%PDF-2.0");
    let row = "fonts/cid-to-gid-map-present";
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::CidToGidMapAsRead),
            rewrite: Rewrite::CidToGidIdentity,
        }
    );
    assert!(output.is_none(), "and nothing is written unasked");
}

/// The `/ToUnicode` `CMap` the font in a converted output names, as text.
fn derived_cmap(output: &[u8]) -> String {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let mut fonts = Vec::new();
    for id in held.xref().object_numbers() {
        let object = held.get(ObjectId::new(id, 0));
        let Some(dict) = object.as_dict() else {
            continue;
        };
        if held
            .get_key(dict, "Type")
            .as_name()
            .map(pdf_syntax::Name::as_bytes)
            == Some(b"Font")
            && let pdf_syntax::Object::Stream(stream) = held.get_key(dict, "ToUnicode")
            && let Some(data) = held.decoded_stream_data(&stream)
        {
            fonts.push(String::from_utf8_lossy(&data).into_owned());
        }
    }
    fonts
        .pop()
        .expect("the converted font names a ToUnicode CMap")
}

#[test]
fn a_tagged_source_is_declared_level_a_and_an_untagged_one_is_refused() {
    // `doc/pdf-a-conversion-limits.md` section 5.1: the converter will not invent a structure
    // tree, **and that is not the same as refusing PDF/A-2a**. ISO 19005-2 section 6.7.2.2 asks
    // the catalog for `/MarkInfo` with `/Marked true`, and a file that already states a
    // `/StructTreeRoot` has demonstrated the conventions the flag claims — so the flag is
    // written down rather than made up. A file with no tree gets the sentence instead.
    let tagged = Conforming {
        catalog: "/StructTreeRoot 6 0 R".to_owned(),
        objects: vec!["<< /Type /StructTreeRoot /K [] >>".to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&tagged, Target::Two(Level::A), Authorisations::default());
    assert_eq!(
        decision(&report, "logical-structure/mark-info-marked").rewrite(),
        Some(Rewrite::MarkInfo),
        "the tree is there and the flag is not"
    );
    let output = output.expect("a tagged document converts to Level A");
    assert_eq!(
        holds(&output, Target::Two(Level::A)).verdict(),
        Verdict::Conforms,
        "and what was written is held to Level A again"
    );

    let untagged = Conforming::part_two().build();
    let (report, output) = convert(&untagged, Target::Two(Level::A), Authorisations::default());
    assert!(
        matches!(
            decision(&report, "logical-structure/mark-info-marked"),
            Decision::Refused(Because::TheFence(_))
        ),
        "and a file with no tree is not told the flag will arrive in a later slice"
    );
    assert!(
        output.is_none(),
        "no file wearing a claim it has not earned"
    );
}

#[test]
fn an_embedded_files_specification_gains_the_two_keys_its_own_entries_derive() {
    // ISO 19005-4 section 6.9 requires `/F`, `/UF` and `/AFRelationship` of every embedded
    // file's specification, and Annex A keeps all three for PDF/A-4f. Both rewrites write down
    // something already stated: §7.11.3's Table 43 makes `/F` and `/UF` the same file name in
    // two types, and gives `/AFRelationship` the default `Unspecified` — so a specification
    // without the entry already relates to the document in exactly the way the name records.
    let source = Conforming {
        catalog: "/Names << /EmbeddedFiles << /Names [(note.txt) 6 0 R] >> >>".to_owned(),
        objects: vec!["<< /Type /Filespec /F (note.txt) /EF << /F 7 0 R >> >>".to_owned()],
        binary_objects: vec![stream(
            "/Type /EmbeddedFile /Subtype /text#2Fplain /Length 5",
            b"hello",
        )],
        ..Conforming::default()
    }
    .build();
    let (report, output) = convert(&source, Target::Four(Flavour::F), Authorisations::default());
    assert_eq!(
        decision(&report, "embedded-files/file-and-unicode-names").rewrite(),
        Some(Rewrite::AssociatedFileNames),
        "the name is in one key and the other's value is that same name"
    );
    assert_eq!(
        decision(&report, "embedded-files/relationship-stated").rewrite(),
        Some(Rewrite::AssociatedFileRelationship),
        "and Table 43's own default is what the absent entry already meant"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::F)).verdict(),
        Verdict::Conforms,
        "and what was written is held to PDF/A-4f again"
    );
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    // The output is a fresh file, so the specification is found by what it is rather than by the
    // number the source gave it.
    let spec = held
        .xref()
        .object_numbers()
        .filter_map(|number| held.get(ObjectId::new(number, 0)).as_dict().cloned())
        .find(|dict| !held.get_key(dict, "EF").is_null())
        .expect("the file specification");
    assert_eq!(
        held.get_key(&spec, "UF").as_string().map(<[u8]>::to_vec),
        Some(b"note.txt".to_vec()),
        "the Unicode name is the one the byte string already held"
    );
    assert_eq!(
        held.get_key(&spec, "AFRelationship")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Unspecified".to_vec()),
        "and the relationship is the entry's own default rather than a guess"
    );
}

#[test]
fn a_document_with_nothing_embedded_cannot_be_told_it_will_be_pdfa_four_f_later() {
    // ISO 19005-4 Annex A.2 makes the `/EmbeddedFiles` key required, which is the one
    // requirement in either part a document can fail by holding nothing at all. Attaching a file
    // would be adding content no source states, so the answer is `NotThisTarget` — the class
    // `doc/pdf-a-conversion-limits.md` section 2.0 exists to keep apart from "not yet", because
    // a user told the second comes back tomorrow for the same answer.
    let source = Conforming::default().build();
    let (report, output) = convert(&source, Target::Four(Flavour::F), Authorisations::default());
    assert!(
        matches!(
            decision(&report, "embedded-files/pdfa-4f-carries-embedded-files"),
            Decision::Refused(Because::NotThisTarget(_))
        ),
        "the target is what is wrong, and PDF/A-4 is what this document is for"
    );
    assert!(output.is_none(), "and no file is written");
}

// --------------------------------------------------------------------------------------------
// `doc/pdf-a-mitigations.md` section 13.3 — *owed, not optional*: the refusals whose right answer
// loses nothing. Each test below asks the same three questions of one of them: was the decision
// the class `doc/adr/0948` says it is, does the output conform when it is carried out, and is
// what the file now says the sentence the standard states rather than a choice this program made.
// --------------------------------------------------------------------------------------------

/// Converts to PDF/A-2b with nothing authorised, which is where part 2's own rules are asked.
fn to_part_two(bytes: &[u8]) -> (Converted, Option<Vec<u8>>) {
    convert(bytes, Target::Two(Level::B), Authorisations::default())
}

#[test]
fn a_rendering_intent_the_base_standard_does_not_define_is_restated_as_the_one_it_names() {
    // ISO 19005-2 section 6.2.6 admits only the four intents ISO 32000-2 §8.6.5.8 defines, and
    // that subclause says what a processor does with any other name: "If a PDF processor does
    // not recognise the specified name, it shall use the RelativeColorimetric intent by
    // default." So the value written is the standard's own answer rather than a choice, which is
    // what puts the decision in `doc/adr/0948`'s `Stated` class.
    //
    // The graphics state is written *inside* the page's resource dictionary, which is the shape
    // that matters: `pdf_archive` reports a dictionary at the object it is written in, so the
    // finding names the page and the entry is two levels down inside it.
    let source = Conforming {
        resources: "/ExtGState << /GS0 << /Type /ExtGState /RI /Cheerful >> >>".to_owned(),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    assert!(matches!(
        decision(
            &report,
            "graphics/rendering-intent-entries-name-one-of-four"
        ),
        Decision::Stated {
            rewrite: Rewrite::RenderingIntent,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        written.contains("/RI /RelativeColorimetric"),
        "the entry names the intent §8.6.5.8 supplies: {written}"
    );
    assert!(!written.contains("Cheerful"), "and the old name is gone");
}

#[test]
fn an_optional_content_groups_intent_is_left_alone_by_the_rendering_intent_rewrite() {
    // §8.11.2.3 gives an optional content group an `/Intent` whose values are `View` and
    // `Design`, and §8.9.5.1's Table 87 gives an image `XObject` an `/Intent` that is a rendering
    // intent. One key, two meanings — so the rewrite is guarded by `/Subtype /Image`, which is
    // the validator's own test, and a group's entry is none of its business.
    let source = Conforming {
        catalog: "/OCProperties << /OCGs [6 0 R] /D << /Name (Default) /Order [6 0 R] >> >>"
            .to_owned(),
        resources: "/ExtGState << /GS0 << /Type /ExtGState /RI /Cheerful >> >>".to_owned(),
        objects: vec!["<< /Type /OCG /Name (Layer) /Intent /Design >>".to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let (_, output) = to_part_two(&source);
    let output = output.expect("the document converts");
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        written.contains("/Intent /Design"),
        "the group's own intent is untouched: {written}"
    );
}

#[test]
fn a_blend_mode_array_naming_nothing_the_standard_defines_becomes_normal() {
    // ISO 19005-2 section 6.2.10 and ISO 19005-4 section 6.2.9 require a defined blend mode.
    // §8.4.1's Table 57 says what a reader takes from an array: "In the latter case, the PDF
    // reader shall use the first blend mode in the array that it recognises (or Normal if it
    // recognises none of them)." So an array with nothing recognised in it already *is* Normal
    // to every conforming reader, and writing the name down composites nothing differently.
    let source = Conforming {
        resources: "/ExtGState << /GS0 << /Type /ExtGState /BM [/Sepia /Woodcut] >> >>".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "graphics/graphics-state-blend-modes-are-defined"),
        Decision::Stated {
            rewrite: Rewrite::BlendModeNormal,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(written.contains("/BM /Normal"), "{written}");
    assert!(!written.contains("Sepia"), "and the array is gone");
}

#[test]
fn a_blend_mode_written_as_a_bare_name_costs_content_as_drawn() {
    // The other half of the same requirement: §11.6.3 gives `Normal` only to an array none of
    // whose names is recognised and says nothing of a bare name, so the `Normal` this reader
    // draws it as is not the standard's, and writing it down is the loss `content-as-drawn`
    // (`doc/adr/3643`). A conversion that authorised nothing stops at it.
    let source = Conforming {
        resources: "/ExtGState << /GS0 << /Type /ExtGState /BM /Sepia >> >>".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, "graphics/graphics-state-blend-modes-are-defined"),
            Decision::Unauthorised {
                rewrite: Rewrite::BlendModeNormal,
                losses,
            } if losses.contains(Loss::ContentAsDrawn)
        ),
        "the bare name's answer is a loss nobody authorised here"
    );
    assert!(output.is_none(), "and no file is written");
}

#[test]
fn an_appearance_subdictionary_collapses_to_the_state_the_annotation_selects() {
    // ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 require an annotation that is not
    // a button widget to state its normal appearance as a stream. §12.5.2's Table 166 makes
    // `/AS` "[t]he annotation's appearance state , which selects the applicable appearance
    // stream from an appearance subdictionary", so the stream written is the one the reader was
    // drawing already.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /AS /On \
             /AP << /N << /On 7 0 R /Off 8 0 R >> >> >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "annotations/normal-appearance-shape"),
        Decision::Stated {
            rewrite: Rewrite::NormalAppearanceFromState,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_push_buttons_single_stream_becomes_a_subdictionary_its_state_selects() {
    // ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 require a button widget's normal
    // appearance to be a subdictionary, and TechNote 0010's A012 reads a push button into that
    // with even one entry. §12.5.5 draws a single stream whatever the state, so a subdictionary
    // holding that stream alone, under a state its new `/AS` selects, draws it still
    // (`doc/adr/2319`).
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (Go) /Rect [10 10 90 90] \
             /F 4 /AP << /N 7 0 R >> >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "annotations/normal-appearance-shape"),
        Decision::Stated {
            rewrite: Rewrite::NormalAppearanceFromState,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = Document::open(output).expect("the output opens");
    let widget = (1..64)
        .filter_map(|number| written.get(ObjectId::new(number, 0)).as_dict().cloned())
        .find(|dict| {
            written
                .get_key(dict, "Subtype")
                .as_name()
                .is_some_and(|subtype| subtype.as_bytes() == b"Widget")
        })
        .expect("the widget is written");
    let state = written.get_key(&widget, "AS");
    let state = state.as_name().expect("an AS is written");
    let appearance = written.get_key(&widget, "AP");
    let normal = written.get_key(appearance.as_dict().expect("an AP"), "N");
    let normal = normal.as_dict().expect("N is a subdictionary");
    assert_eq!(normal.len(), 1, "holding the one stream alone");
    let selected = normal.get_by_name(state).expect("AS selects its one entry");
    assert!(
        matches!(
            written.resolve(selected),
            pdf_syntax::object::Object::Stream(_)
        ),
        "and the entry is the stream"
    );
}

#[test]
fn an_order_array_gains_the_groups_the_producer_left_out_of_it() {
    // ISO 19005-2 section 6.9 and ISO 19005-4 section 6.10 require the array to reference every
    // optional content group the file states. §8.11.4.3's Table 99 says what the entry decides,
    // and it is a panel rather than a page: "Any groups not listed in this array shall not be
    // presented in any user interface that uses the configuration." The groups and their order
    // are both the file's own, so nothing is invented.
    let source = Conforming {
        catalog: "/OCProperties << /OCGs [6 0 R 7 0 R] \
                   /D << /Name (Default) /Order [6 0 R] >> >>"
            .to_owned(),
        objects: vec![
            "<< /Type /OCG /Name (First) >>".to_owned(),
            "<< /Type /OCG /Name (Second) >>".to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "optional-content/order-lists-every-group"),
        Decision::Mechanical(Rewrite::OptionalContentOrder),
        "nothing is lost and nothing is reinterpreted: the groups are already in the file"
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_group_the_content_uses_joins_the_groups_array_and_every_order() {
    // ISO 32000-2 §8.11.4.2's Table 98: "Every optional content group shall be included in this
    // array." Group 7 is selected by the page's content through §8.11.3.2's `/OC` property and
    // listed nowhere, so `pdf_archive::optional_content_groups` counts it and the row fails on
    // both arrays (ADR 3836). The completion appends the file's own group to both.
    let source = Conforming {
        catalog: "/OCProperties << /OCGs [6 0 R] /D << /Name (Default) /Order [6 0 R] >> >>"
            .to_owned(),
        resources: "/Properties << /oc1 7 0 R >>".to_owned(),
        contents: Some((String::new(), b"/OC /oc1 BDC EMC".to_vec())),
        objects: vec![
            "<< /Type /OCG /Name (First) >>".to_owned(),
            "<< /Type /OCG /Name (Second) >>".to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "optional-content/order-lists-every-group"),
        Decision::Mechanical(Rewrite::OptionalContentOrder),
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_page_metadata_stream_stating_no_type_states_it() {
    // ISO 32000-2 §14.3.2's Table 347 makes `/Type /Metadata` a required entry of a metadata
    // stream, and §7.7.3.3's page `/Metadata` makes the stream one by where it stands (ADR 3835).
    // The packet is well-formed and states nothing, so the type is the one thing written.
    let packet = "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
        <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
        xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
        <rdf:Description rdf:about=\"\"/></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>";
    let source = Conforming {
        page: "/Metadata 6 0 R".to_owned(),
        objects: vec![format!(
            "<< /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        )],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "metadata/metadata-streams-state-their-type"),
        Decision::Mechanical(Rewrite::MetadataStreamType),
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

/// A page holding one `FileAttachment` annotation whose `/FS` is written in place and states no
/// `/UF`, embedding a text file (ADR 3834).
fn a_file_specification_written_in_place() -> Vec<u8> {
    a_file_specification_written_in_place_over(Conforming::default())
}

/// [`a_file_specification_written_in_place`] over the fixture `base`.
fn a_file_specification_written_in_place_over(base: Conforming) -> Vec<u8> {
    Conforming {
        // Annex A.2 of ISO 19005-4 requires PDF/A-4f's `/EmbeddedFiles` key; the tree names
        // nothing, so the annotation's is the one specification in the file.
        catalog: "/Names << /EmbeddedFiles << /Names [] >> >>".to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /FileAttachment /Rect [20 30 40 60] /F 4 \
             /FS << /Type /Filespec /F (notes.txt) /EF << /F 7 0 R >> \
             /AFRelationship /Unspecified >> /AP << /N 8 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                "/Type /EmbeddedFile /Subtype /text#2Fplain \
                 /Params << /ModDate (D:20260101000000Z) >> /Length 6",
                b"notes\n",
            ),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 30] /Length 15",
                b"0 0 20 30 re f\n",
            ),
        ],
        ..base
    }
    .build()
}

#[test]
fn a_file_specification_written_in_place_is_completed_where_it_stands() {
    // ISO 19005-4 section 6.9 asks `/F` and `/UF` of every embedded file's specification, and
    // §12.5.6.15's Table 184 lets the annotation hold it directly. PDF/A-4f admits the file; the
    // completion writes the name the specification states into the key it left out, inside the
    // annotation that holds it.
    let (report, output) = convert(
        &a_file_specification_written_in_place(),
        Target::Four(Flavour::F),
        Authorisations::default(),
    );
    assert_eq!(
        decision(&report, "embedded-files/file-and-unicode-names").rewrite(),
        Some(Rewrite::AssociatedFileNames),
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::F));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn a_file_no_part_admits_under_a_specification_written_in_place_is_taken_out_where_it_stands() {
    // ISO 19005-2 section 6.8: the embedded file conforms to a part of ISO 19005, and a text file
    // does not. The specification is written inside the annotation, whose `/FS` §12.5.6.15's
    // Table 184 requires, so it stays there naming its file and its `/EF` goes; the annotation,
    // its appearance and its place are kept, and the file is the stated loss (ADR 3847).
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(
        &a_file_specification_written_in_place_over(Conforming::part_two()),
        Target::Two(Level::B),
        authorised,
    );
    assert_eq!(
        conversion(&report).removed_files,
        vec!["notes.txt".to_owned()],
        "the report names the file that went"
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open(output).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annotations = document.get_key(&page.dict, "Annots");
    let annotation = document.resolve(&annotations.as_array().expect("annotations")[0]);
    let annotation = annotation.as_dict().expect("the annotation is kept");
    let specification = document.get_key(annotation, "FS");
    let specification = specification.as_dict().expect("its /FS is kept");
    assert!(
        specification.get("EF").is_none(),
        "the embedded file is gone"
    );
    assert_eq!(
        document.get_key(specification, "F").as_string(),
        Some(&b"notes.txt"[..]),
        "the specification still names its file"
    );
    assert!(annotation.get("AP").is_some(), "the appearance is kept");
}

#[test]
fn a_file_taken_out_of_a_source_already_claiming_its_target_is_named_in_its_history() {
    // The fixture claims part 2 and fails only section 6.8's embedded-file row, so no rewrite that
    // writes the packet is asked for by a requirement; the file that went is named in the file's own
    // history as in the report (ADR 8701).
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(
        &a_file_specification_written_in_place_over(Conforming::part_two()),
        Target::Two(Level::B),
        authorised,
    );
    assert!(
        !conversion(&report).attachments.is_empty(),
        "the outcome is reported"
    );
    let output = output.expect("the document converts");
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("notes.txt"),
        "the history names the file that went\n{packet}"
    );
}

#[test]
fn a_file_no_part_admits_in_place_under_an_action_loses_its_embedded_file_where_it_stands() {
    // An embedded go-to action's `/F` (§12.6.4.4) is the action's own: the specification stays
    // there naming its file, its `/EF` goes, and the link and its action are kept (ADR 3851).
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [20 30 40 60] /F 4 /Border [0 0 0] \
             /A << /S /GoToE /T << /R /C /N (notes.txt) >> /F << /Type /Filespec \
             /F (notes.txt) /UF (notes.txt) /EF << /F 7 0 R >> >> >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            "/Type /EmbeddedFile /Subtype /text#2Fplain \
             /Params << /ModDate (D:20260101000000Z) >> /Length 6",
            b"notes\n",
        )],
        ..Conforming::part_two()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert_eq!(
        conversion(&report).removed_files,
        vec!["notes.txt".to_owned()]
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open(output).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annotations = document.get_key(&page.dict, "Annots");
    let link = document.resolve(&annotations.as_array().expect("annotations")[0]);
    let action = document.get_key(link.as_dict().expect("the link is kept"), "A");
    let action = action.as_dict().expect("its action is kept");
    let specification = document.get_key(action, "F");
    let specification = specification.as_dict().expect("the action's /F is kept");
    assert!(
        specification.get("EF").is_none(),
        "the embedded file is gone"
    );
    assert_eq!(
        document.get_key(specification, "F").as_string(),
        Some(&b"notes.txt"[..]),
        "the specification still names its file"
    );
}

#[test]
fn a_file_no_part_admits_in_place_in_a_name_tree_leaf_leaves_the_tree_with_its_name() {
    // §7.9.6 makes a leaf's `/Names` a list of key and value pairs: a specification written in
    // place in one leaves with the name beside it, as a referenced one's pair does (ADR 3851).
    let source = Conforming {
        catalog: "/Names << /EmbeddedFiles << /Names [(notes.txt) << /Type /Filespec \
                  /F (notes.txt) /UF (notes.txt) /EF << /F 6 0 R >> /AFRelationship /Data >>] \
                  >> >>"
            .to_owned(),
        binary_objects: vec![stream(
            "/Type /EmbeddedFile /Subtype /text#2Fplain \
             /Params << /ModDate (D:20260101000000Z) >> /Length 6",
            b"notes\n",
        )],
        ..Conforming::part_two()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert_eq!(
        conversion(&report).removed_files,
        vec!["notes.txt".to_owned()]
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open(output).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let files = document.get_key(
        names.as_dict().expect("the name dictionary"),
        "EmbeddedFiles",
    );
    let leaf = document.get_key(files.as_dict().expect("the tree"), "Names");
    assert_eq!(
        leaf.as_array().map(<[pdf_syntax::object::Object]>::len),
        Some(0),
        "{leaf:?}"
    );
}

#[test]
fn a_file_no_part_admits_named_by_a_kept_file_attachment_loses_its_embedded_file() {
    // §12.5.6.15's Table 184 requires a file attachment annotation's `/FS`, and the annotation is
    // kept: the specification object it names stays, naming its file, without `/EF`; the name
    // tree, which only lists it, no longer does (ADR 3851, ADR 1099).
    let source = Conforming {
        catalog: "/Names << /EmbeddedFiles << /Names [(notes.txt) 7 0 R] >> >>".to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /FileAttachment /Rect [20 30 40 60] /F 4 /FS 7 0 R \
             /AP << /N 9 0 R >> >>"
                .to_owned(),
            "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 8 0 R >> \
             /AFRelationship /Unspecified >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                "/Type /EmbeddedFile /Subtype /text#2Fplain \
                 /Params << /ModDate (D:20260101000000Z) >> /Length 6",
                b"notes\n",
            ),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 30] /Length 15",
                b"0 0 20 30 re f\n",
            ),
        ],
        ..Conforming::part_two()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert_eq!(
        conversion(&report).removed_files,
        vec!["notes.txt".to_owned()]
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open(output).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let annotations = document.get_key(&page.dict, "Annots");
    let annotation = document.resolve(&annotations.as_array().expect("annotations")[0]);
    let annotation = annotation.as_dict().expect("the annotation is kept");
    assert!(annotation.get("AP").is_some(), "the appearance is kept");
    let specification = document.get_key(annotation, "FS");
    let specification = specification.as_dict().expect("its /FS is kept");
    assert!(
        specification.get("EF").is_none(),
        "the embedded file is gone"
    );
    assert_eq!(
        document.get_key(specification, "F").as_string(),
        Some(&b"notes.txt"[..]),
        "the specification still names its file"
    );
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let files = document.get_key(
        names.as_dict().expect("the name dictionary"),
        "EmbeddedFiles",
    );
    let leaf = document.get_key(files.as_dict().expect("the tree"), "Names");
    assert_eq!(
        leaf.as_array().map(<[pdf_syntax::object::Object]>::len),
        Some(0),
        "{leaf:?}"
    );
}

#[test]
fn a_file_no_part_admits_in_place_in_an_af_array_leaves_the_array() {
    // §14.13.2 makes `/AF` the list of an object's associated files: a specification written in
    // place in it is taken out of the list, as a referenced one is, and the array with nothing
    // left goes (ADR 3847).
    let source = Conforming {
        page: "/AF [<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 6 0 R >> \
               /AFRelationship /Data >>]"
            .to_owned(),
        binary_objects: vec![stream(
            "/Type /EmbeddedFile /Subtype /text#2Fplain \
             /Params << /ModDate (D:20260101000000Z) >> /Length 6",
            b"notes\n",
        )],
        ..Conforming::part_two()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert_eq!(
        conversion(&report).removed_files,
        vec!["notes.txt".to_owned()]
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open(output).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    assert!(page.dict.get("AF").is_none(), "the emptied /AF goes");
}

#[test]
fn a_signature_widgets_missing_flags_are_answered_by_the_annotation_rule_that_states_them() {
    // ISO 19005-2 section 6.4.3 and ISO 19005-4 section 6.5.1 ask the annotation flag and
    // appearance rules again of a signature field's widget. `doc/pdf-a-mitigations.md` section 7
    // records that a document refused on this row was one the conversion would in fact have
    // fixed, because the rules it names are rows of the same table — so the answer is theirs,
    // which for a widget stating no `/F` is section 3.7's authorised loss.
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signature) \
                  /Rect [10 10 90 90] /AP << /N 7 0 R >> >>";
    let appearance =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream";
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![widget.to_owned(), appearance.to_owned()],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(
            &report,
            "signatures/signature-widgets-meet-the-annotation-rules"
        ),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        },
        "the compound row takes the most constraining of the rules it names"
    );
    assert!(output.is_none(), "unauthorised, so nothing is written");

    let authorised = Authorisations {
        annotation_printing: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert_eq!(
        decision(
            &report,
            "signatures/signature-widgets-meet-the-annotation-rules"
        ),
        Decision::Authorised {
            losses: Losses::one(Loss::AnnotationPrinting),
            rewrite: Rewrite::AnnotationFlags,
        }
    );
    let output = output.expect("authorised, so it converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

// ---------------------------------------------------------------------------------------------
// `doc/pdf-a-mitigations.md` section 13.3's *owed, not optional*, ADR 0965's four.
// ---------------------------------------------------------------------------------------------

#[test]
fn the_catalogs_needs_rendering_is_removed() {
    // ISO 19005-2 section 6.4.2 and ISO 19005-4 section 6.4.2 forbid the key. §7.7.2's Table 29
    // is why removing it loses nothing: the entry is deprecated in PDF 2.0, its subject is the
    // XFA form, and its "Default value: false" is what an absent entry states. This fixture
    // states no /XFA, which is the other half of the same subclause and is still refused — so
    // there is no form for any reader to regenerate.
    let source = Conforming {
        catalog: "/NeedsRendering true".to_owned(),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "forms/no-needs-rendering"),
        Decision::Mechanical(Rewrite::NeedsRendering)
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        !String::from_utf8_lossy(&output).contains("NeedsRendering"),
        "the key is gone from the file and not only from the verdict"
    );
}

#[test]
fn a_packet_header_loses_its_deprecated_attributes_and_every_other_byte_crosses() {
    // ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1 forbid the `bytes` and
    // `encoding` attributes of the packet's own processing instruction. Each describes the
    // packet's framing rather than anything inside it, so what has to be true afterwards is
    // both that they are gone and that the RDF the producer wrote is byte for byte what it was.
    let packet = identification(Target::Four(Flavour::Plain)).replace(
        "id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
        "id=\"W5M0MpCehiHzreSzNTczkc9d\" bytes=\"1234\" encoding=\"UTF-8\"?>",
    );
    let source = Conforming {
        metadata: Packet::Stated(packet),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "metadata/xmp-packet-header-attributes"),
        Decision::Mechanical(Rewrite::PacketHeaderAttributes)
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        !written.contains("bytes=") && !written.contains("encoding="),
        "both attributes are cut out of the processing instruction"
    );
    assert!(
        written.contains("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>"),
        "and the rest of the header is the producer's, with the white space in front of each \
         cut attribute taken with it"
    );
    assert!(
        written.contains("<pdfaid:part>4</pdfaid:part>"),
        "the RDF the header wrapped is untouched"
    );
}

/// A PDF/A-2 fixture whose one embedded TrueType font states `flags` and `encoding`, drawing
/// `text`.
///
/// The same shape as [`a_font_stating`], with the two entries the encoding rules turn on made
/// the test's: §9.8.1's Table 122 bit 3 is the symbolic flag — 4 set, 32 for non-symbolic — and
/// §9.6.5.1's `/Encoding` is the entry ISO 19005 restricts. The program is the real Liberation
/// Sans, because a substituted face is one the preparation declines to reason about.
///
/// `draws` is `None` for a font the file carries and no content stream shows anything with,
/// which is a shape both encoding rules still bind: they walk the *font objects*, and a font
/// nothing draws with is one whose encoding no mark depends on.
fn a_truetype_font(flags: &str, encoding: &str, draws: Option<&str>) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            draws.map_or_else(Vec::new, |text| {
                format!("/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td ({text}) Tj ET").into_bytes()
            }),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 0 \
                 /LastChar 255 /Widths [{}] /FontDescriptor 7 0 R {encoding} >>",
                vec!["667"; 256].join(" ")
            ),
            format!(
                "<< /Type /FontDescriptor /FontName /LiberationSans /Flags {flags} \
                 /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
                 /CapHeight 716 /StemV 80 /FontFile2 8 0 R >>"
            ),
        ],
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// One font dictionary's `/Encoding`, read out of a converted file as it is written.
fn stated_encoding(bytes: &[u8]) -> Option<String> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    held.resolve(font.get("Encoding")?)
        .as_name()
        .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

#[test]
fn a_symbolic_truetype_font_no_mark_shows_is_exempt_rather_than_rewritten() {
    // ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 forbid a symbolic TrueType
    // font from stating an `/Encoding`, and the converter can remove one (ADR 0965). **The
    // exemption answers first**: section 6.2.2's last sentence withdraws a requirement from a named
    // resource no content stream references, and `reach::exemption_narrows` keeps only section
    // 5.1 and the file-structure subclauses out of that — so a font dictionary nothing shows
    // is not judged against the font rules at all, and there is no failure for the converter
    // to decide (ADR 1021).
    //
    // What the fixture cannot be is a symbolic font that *is* shown: the same subclause requires
    // a rendered symbolic font's program to carry a `cmap` subtable of the kind the part names,
    // Liberation Sans carries the Microsoft Unicode one instead, and that rule sits behind ADR
    // 0816's fence — so such a document is refused before this row is reached. **Which leaves
    // `Rewrite::SymbolicTrueTypeEncodingRemoved` reachable by no document this suite can build**,
    // and that is a question for the owner rather than a thing to assert here:
    // `doc/questions/Q62`.
    let source = a_truetype_font("4", "/Encoding /WinAnsiEncoding", None);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        !conversion(&report)
            .decided
            .iter()
            .any(|decided| decided.requirement == "fonts/symbolic-truetype-states-no-encoding"),
        "a font no mark shows is exempt, so the row does not fail and nothing is decided"
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        stated_encoding(&output),
        Some("WinAnsiEncoding".to_owned()),
        "and the entry stays, because the conversion is the identity (ADR 1006)"
    );
}

#[test]
fn a_non_symbolic_truetype_font_is_given_a_name_the_part_admits() {
    // The same subclause's other row: a non-symbolic TrueType font's encoding shall be
    // `MacRomanEncoding` or `WinAnsiEncoding`. This one states `StandardEncoding` and draws the
    // single code 0x41, which all three encodings name `A` — so the proof passes and the first
    // of the two admitted names is written.
    let source = a_truetype_font("32", "/Encoding /StandardEncoding", Some("A"));
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(
            &report,
            "fonts/non-symbolic-truetype-uses-a-standard-encoding"
        ),
        Decision::Mechanical(Rewrite::StandardTrueTypeEncoding)
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        stated_encoding(&output).as_deref(),
        Some("WinAnsiEncoding"),
        "the name written is one of the two the part admits"
    );
}

#[test]
fn a_preserve_at_the_absent_flags_site_keeps_the_annotation_and_gives_it_print() {
    // ISO 19005-2 section 6.3.2's first sentence leaves an annotation stating no /F two futures,
    // being given Print or leaving the page. `preserve` is the word for the one that takes nothing
    // out (ADR 1942), and it needs no `--authorise`: the configuration is the operator's answer.
    // The link states an appearance stream, because without one ISO 32000-2 Table 167 ignores the
    // flag and the row decides itself before any configured answer (A2235, ADR 6198).
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /AP << /N 7 0 R >> >>".to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let plan = plan_from(
        "[site.\"annotations/flags-entry-present\"]\nremedy = \"preserve\"\n",
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        matches!(
            decision(&report, "annotations/flags-entry-present"),
            Decision::Configured {
                kind: pdf_archive_convert::RemedyKind::Preserve,
                rewrite: Rewrite::AnnotationFlags,
                ..
            }
        ),
        "the operator's answer is what the conversion does"
    );
    let output = output.expect("the preservation converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        String::from_utf8_lossy(&output).contains("/F 4"),
        "the annotation is still there, with Print and nothing else"
    );
}

#[test]
fn a_type3_glyph_named_notdef_is_renamed_and_draws_the_same_procedure() {
    // ISO 19005-2 section 6.2.11.8: no text-showing operator references .notdef. A Type 3 font
    // reaches its glyphs by name (ISO 32000-2 §9.6.4), so the procedure the encoding names
    // `.notdef` is renamed in the encoding and in CharProcs alike and draws the same marks
    // (ADR 1942).
    let procedure: &[u8] = b"1000 0 0 0 750 750 d1\n0 0 750 750 re\nf";
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (ab) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 750 750] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /square 8 0 R /.notdef 8 0 R >> \
             /Encoding 7 0 R /FirstChar 97 /LastChar 98 /Widths [1000 1000] >>"
                .to_owned(),
            "<< /Type /Encoding /Differences [97 /square /.notdef] >>".to_owned(),
        ],
        binary_objects: vec![stream(&format!("/Length {}", procedure.len()), procedure)],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(&report, "fonts/no-notdef-glyph-shown"),
        Decision::Mechanical(Rewrite::Type3NotdefRenamed)
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("/.notdef"),
        "no name in the file is .notdef any more"
    );
    assert!(
        written.contains("/notdef"),
        "the procedure is there under its new name"
    );
}

/// [`a_truetype_font`]'s non-symbolic `WinAnsiEncoding` font drawing code 0, which that encoding
/// names nothing, with a `/ToUnicode` stating U+0041 for the code where `to_unicode` is set.
///
/// No step of ISO 32000-2 §9.6.5.4 reaches a glyph for the code, so only a mapping of the reader's
/// choosing draws it — the shape ISO 19005-2 section 6.2.11.6's last paragraph forbids.
fn a_truetype_code_no_step_reaches(to_unicode: bool) -> Vec<u8> {
    let cmap: &[u8] = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
        1 begincodespacerange <00> <ff> endcodespacerange \
        1 beginbfchar <00> <0041> endbfchar endcmap CMapName currentdict /CMap defineresource pop \
        end end";
    let stated = if to_unicode { " /ToUnicode 9 0 R" } else { "" };
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (\\000) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 0 \
                 /LastChar 255 /Widths [{}] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding\
                 {stated} >>",
                vec!["667"; 256].join(" ")
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 8 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            stream(&format!("/Length {}", cmap.len()), cmap),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_truetype_code_reached_by_the_readers_choice_is_named_in_the_encoding() {
    // ISO 19005-2 section 6.2.11.6's last paragraph: a rendered TrueType font's codes reach their
    // glyphs by ISO 32000-2 §9.6.5.4's route, without a mapping the reader chooses. The file says
    // code 0 is U+0041 and the program's (3, 1) subtable maps U+0041, so naming the code `A` in the
    // encoding puts the glyph this reader drew on the route — and the program is not touched
    // (ADR 1942).
    let source = a_truetype_code_no_step_reaches(true);
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let decided = decision(
        &report,
        "fonts/truetype-codes-reach-glyphs-by-the-standard-route",
    );
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::StandardRouteNames,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = written
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    let encoding = written
        .resolve(font.get("Encoding").expect("an encoding"))
        .as_dict()
        .cloned()
        .expect("a dictionary now");
    assert_eq!(
        written
            .resolve(encoding.get("BaseEncoding").expect("the base kept"))
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"WinAnsiEncoding".to_vec())
    );
    let differences = written
        .resolve(encoding.get("Differences").expect("a Differences array"))
        .as_array()
        .map(<[pdf_syntax::Object]>::to_vec)
        .expect("an array");
    assert_eq!(differences.len(), 2, "one code, one name: {differences:?}");
    assert_eq!(
        differences.first().and_then(pdf_syntax::Object::as_integer),
        Some(0)
    );
    assert_eq!(
        differences
            .get(1)
            .and_then(pdf_syntax::Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"A".to_vec())
    );
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.2.3 and ISO 19005-4 section 6.2.3: one destination profile per array.
//
// The clause's own note says where this arises — a file conforming to ISO 19005 and to PDF/X or
// PDF/E at the same time carries one output intent per standard — and the two entries usually
// carry the same profile twice. That is the case these two tests separate: the same profile in
// two objects is one object's worth of information, and two different profiles are two
// destinations of which only one can survive.
// --------------------------------------------------------------------------------------------

/// The ICC profile this program ships, for a fixture that needs a real one.
///
/// A synthetic header is enough where a test asks only which colour family a profile is, and it
/// is not enough here: the output has to be held to every one of section 6.2.3's other rows, and
/// those read the profile's device class, its colour space, its required tags and its own
/// identifier.
const SRGB: &[u8] = include_bytes!("../../../data/icc/sRGB2014.icc");

/// A fixture whose `OutputIntents` array holds a PDF/A entry and a PDF/X one, each naming its
/// own copy of a destination profile.
///
/// §14.11.5's Table 401 shapes both entries. The profile streams are objects 8 and
/// 9, and `second` is what object 9 carries — the same bytes for the lossless case, and
/// something else for the case that is not.
fn two_output_intents(second: &[u8]) -> Vec<u8> {
    let profile = |bytes: &[u8]| stream(&format!("/N 3 /Length {}", bytes.len()), bytes);
    Conforming {
        catalog: "/OutputIntents [6 0 R 7 0 R]".to_owned(),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 8 0 R >>"
                .to_owned(),
            "<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![profile(SRGB), profile(second)],
        ..Conforming::default()
    }
    .build()
}

/// A part 4 fixture whose one PDF/A output intent states `with` beside its own entries: the
/// shape of veraPDF's `6-2-3-t04-fail-a`, an embedded profile and a `DestOutputProfileRef`.
fn an_intent_stating(with: &str) -> Vec<u8> {
    let profile = stream(&format!("/N 3 /Length {}", SRGB.len()), SRGB);
    Conforming {
        catalog: "/OutputIntents [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) {with} >>"
        )],
        binary_objects: vec![profile],
        contents: Some((String::new(), b"0.5 g 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_profile_reference_beside_an_embedded_profile_is_removed() {
    // ISO 19005-4 section 6.2.3 forbids `DestOutputProfileRef` in every output intent. Where the
    // intent embeds its `DestOutputProfile`, the profile its colours are referred to is in the
    // file and ISO 32000-2 Table 401 asks nothing of a processor about the reference, so it goes
    // as a statement (`doc/adr/2083`).
    let row = "graphics/no-destination-profile-reference";
    let source = an_intent_stating(
        "/DestOutputProfile 7 0 R /DestOutputProfileRef << /ProfileName (desc) >>",
    );
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::DestinationProfileReferenceRemoved,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(!text.contains("DestOutputProfileRef"), "{text}");
    assert!(
        text.contains("/DestOutputProfile"),
        "the embedded profile stays"
    );
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_profile_reference_that_is_the_intents_only_profile_stays_refused() {
    // Removing the reference would leave the intent naming no profile; the profile has to come
    // into the file first, which is the external-data case and not built for an output intent.
    let source = an_intent_stating("/DestOutputProfileRef << /ProfileName (desc) >>");
    let (report, output) = to_part_four(&source);
    let Decision::Refused(Because::NotBuiltYet(sentence)) =
        decision(&report, "graphics/no-destination-profile-reference")
    else {
        panic!(
            "refused: {:?}",
            decision(&report, "graphics/no-destination-profile-reference")
        );
    };
    assert!(sentence.contains("alone"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn a_profile_reference_listing_an_embedded_file_stays_refused() {
    // ISO 32000-2 Table 402 admits an embedded file specification in URLs; removing the reference
    // would leave that file named by nothing.
    let source = an_intent_stating(
        "/DestOutputProfile 7 0 R /DestOutputProfileRef << /URLs [<< /Type /Filespec /F (p.icc) \
         /EF << /F 7 0 R >> >>] >>",
    );
    let (report, output) = to_part_four(&source);
    let Decision::Refused(Because::NotBuiltYet(sentence)) =
        decision(&report, "graphics/no-destination-profile-reference")
    else {
        panic!(
            "refused: {:?}",
            decision(&report, "graphics/no-destination-profile-reference")
        );
    };
    assert!(sentence.contains("embedded file"), "{sentence}");
    assert!(output.is_none());
}

/// A part 4 page selecting from `resources` with `content`, where object 6 is the shipped press
/// profile and object 7 a PDF/A output intent naming it — listed in the catalog where `intent` —
/// and `more` are objects 8 and up: with `intent` and an `ICCBased` space over object 6, the
/// shape of veraPDF's `6-2-4-2-t03-fail-a`.
fn a_duplicated_profile(
    intent: bool,
    resources: &str,
    page: &str,
    content: &str,
    more: &[&str],
) -> Vec<u8> {
    let icc = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/GRACoL2006_Coated1v2.icc"
    ))
    .expect("the shipped profile is in the tree");
    let mut hex = String::new();
    for byte in &icc {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let mut objects = vec![
        format!(
            "<< /N 4 /Alternate /DeviceCMYK /Filter /ASCIIHexDecode /Length {} >> stream\n\
             {hex}\nendstream",
            hex.len()
        ),
        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
         /DestOutputProfile 6 0 R >>"
            .to_owned(),
    ];
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    Conforming {
        catalog: if intent {
            "/OutputIntents [7 0 R]".to_owned()
        } else {
            String::new()
        },
        page: page.to_owned(),
        resources: resources.to_owned(),
        objects,
        contents: Some((String::new(), content.as_bytes().to_vec())),
        ..Conforming::default()
    }
    .build()
}

/// The `ICCBased` space over the press profile, as a page's one colour space resource.
const DUPLICATED_SPACE: &str = "/ColorSpace << /C0 [/ICCBased 6 0 R] >>";

/// A fill in that space.
const DUPLICATED_FILL: &str = "/C0 cs 0.2 0.4 0.6 0.1 scn 10 10 50 50 re f";

/// The decision on `row`, which must have been refused as not yet built, and its sentence.
fn not_built_sentence(report: &Converted, row: &str) -> &'static str {
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(report, row) else {
        panic!("refused: {:?}", decision(report, row));
    };
    sentence
}

#[test]
fn a_space_over_the_output_intents_profile_is_named_device_cmyk() {
    // ISO 19005-4 section 6.2.4.2 forbids the duplicate; section 6.2.4.3 renders DeviceCMYK
    // through the output intent's profile, which is the one the array named, and nothing in the
    // file turns overprinting on (`doc/adr/2098`).
    let row = "graphics/no-icc-space-duplicating-the-output-intent-profile";
    let source = a_duplicated_profile(true, DUPLICATED_SPACE, "", DUPLICATED_FILL, &[]);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::DuplicateProfileWrittenDeviceCmyk,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(
        !text.contains("/ICCBased"),
        "every array naming the profile is rewritten"
    );
    assert!(text.contains("/DestOutputProfile"), "the intent keeps it");
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_separations_alternate_over_the_intents_profile_is_named_device_cmyk() {
    // ISO 19005-4 section 6.2.4.4 sends section 6.2.4.2's restriction to the alternate, and the
    // same substitution answers it there (`doc/adr/2098`).
    let row = "graphics/separation-alternate-space-does-not-duplicate-a-current-profile";
    let source = a_duplicated_profile(
        true,
        "/ColorSpace << /S0 [/Separation /Spot [/ICCBased 6 0 R] 8 0 R] >>",
        "",
        "/S0 cs 0.5 scn 10 10 50 50 re f",
        &["<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 0 0] /N 1 >>"],
    );
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::DuplicateProfileWrittenDeviceCmyk,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(!String::from_utf8_lossy(&output).contains("/ICCBased"));
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_space_over_the_blending_spaces_profile_is_named_device_cmyk_and_the_group_keeps_it() {
    // ISO 32000-2 §11.7.2 composites a DeviceCMYK mark as the nearest four-component CIE-based
    // group's space, which is the profile the array named; the group's own `CS` is the space it
    // was compared with, not a use, and stays (`doc/adr/2098`).
    let row = "graphics/no-icc-space-duplicating-the-output-intent-profile";
    let source = a_duplicated_profile(
        false,
        DUPLICATED_SPACE,
        "/Group << /S /Transparency /CS [/ICCBased 6 0 R] >>",
        DUPLICATED_FILL,
        &[],
    );
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::DuplicateProfileWrittenDeviceCmyk,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        String::from_utf8_lossy(&output)
            .matches("/ICCBased")
            .count(),
        1,
        "the group's space is the one left"
    );
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_duplicated_profile_in_a_file_that_turns_overprinting_on_stays_refused() {
    // ISO 32000-2 §11.7.2 keeps DeviceCMYK's overprinting semantics, so with overprinting on
    // anywhere the name could decide what §8.6.5.7 leaves to the processor (`doc/adr/2098`).
    let source = a_duplicated_profile(
        true,
        "/ColorSpace << /C0 [/ICCBased 6 0 R] >> /ExtGState << /G0 << /OP true >> >>",
        "",
        DUPLICATED_FILL,
        &[],
    );
    let (report, output) = to_part_four(&source);
    let sentence = not_built_sentence(
        &report,
        "graphics/no-icc-space-duplicating-the-output-intent-profile",
    );
    assert!(sentence.contains("turns overprinting on"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn a_duplicated_profile_used_in_a_group_of_another_space_stays_refused() {
    // Inside an RGB group the substitution would be converted in a way §11.7.2 leaves to the
    // implementation, where the profile had been converted through itself (`doc/adr/2098`).
    let profile = stream(&format!("/N 3 /Length {}", SRGB.len()), SRGB);
    let profile = String::from_utf8_lossy(&profile).into_owned();
    let source = a_duplicated_profile(
        true,
        DUPLICATED_SPACE,
        "/Group << /S /Transparency /CS [/ICCBased 8 0 R] >>",
        DUPLICATED_FILL,
        &[&profile],
    );
    let (report, output) = to_part_four(&source);
    let sentence = not_built_sentence(
        &report,
        "graphics/no-icc-space-duplicating-the-output-intent-profile",
    );
    assert!(sentence.contains("different profile"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn a_duplicated_profile_used_on_a_page_with_a_device_group_stays_refused() {
    // The survey records a blending profile only for an `ICCBased` group, so a use beside a group
    // in a device space is one whose blending space this conversion has not read (`doc/adr/2098`).
    let source = a_duplicated_profile(
        true,
        DUPLICATED_SPACE,
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        DUPLICATED_FILL,
        &[],
    );
    let (report, output) = to_part_four(&source);
    let sentence = not_built_sentence(
        &report,
        "graphics/no-icc-space-duplicating-the-output-intent-profile",
    );
    assert!(
        sentence.contains("transparency group colour space"),
        "{sentence}"
    );
    assert!(output.is_none());
}

#[test]
fn a_duplicated_profile_that_is_also_a_default_space_stays_refused() {
    // `DefaultCMYK` remaps DeviceCMYK itself, so writing DeviceCMYK there would name the space it
    // replaces (`doc/adr/2098`).
    let source = a_duplicated_profile(
        true,
        "/ColorSpace << /C0 [/ICCBased 6 0 R] /DefaultCMYK [/ICCBased 6 0 R] >>",
        "",
        DUPLICATED_FILL,
        &[],
    );
    let (report, output) = to_part_four(&source);
    let sentence = not_built_sentence(
        &report,
        "graphics/no-icc-space-duplicating-the-output-intent-profile",
    );
    assert!(sentence.contains("DefaultCMYK"), "{sentence}");
    assert!(output.is_none());
}

/// A part 4 page filling in an `ICCBased` space whose profile stream, object 6, carries
/// `profile` under `dict`.
fn an_icc_space_stating(dict: &str, profile: &[u8]) -> Vec<u8> {
    Conforming {
        resources: "/ColorSpace << /C0 [/ICCBased 6 0 R] >>".to_owned(),
        binary_objects: vec![stream(
            &format!("{dict} /Length {}", profile.len()),
            profile,
        )],
        contents: Some((
            String::new(),
            b"/C0 cs 0.2 0.4 0.6 scn 10 10 50 50 re f".to_vec(),
        )),
        ..Conforming::default()
    }
    .build()
}

/// Converts `source` to part 4 and holds the base-standard row to the count restatement.
fn restates_the_component_count(source: &[u8]) {
    let row = "graphics/icc-profiles-conform-to-the-base-standard";
    let (report, output) = to_part_four(source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::IccComponentCountRestated,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(String::from_utf8_lossy(&output).contains("/N 3"));
    assert_eq!(drawn(source), drawn(&output));
}

#[test]
fn an_icc_profile_stating_no_component_count_states_its_own() {
    // ISO 32000-2 §8.6.5.5's Table 66 requires `N`, matching the profile; the profile's header
    // says three, and this reader draws through the profile reading no `N` (`doc/adr/2099`).
    restates_the_component_count(&an_icc_space_stating("", SRGB));
}

#[test]
fn an_icc_profile_stating_the_wrong_component_count_states_its_own() {
    // veraPDF's `6-2-3-2-t01-fail-b` shape: an RGB profile under `/N 4` (`doc/adr/2099`).
    restates_the_component_count(&an_icc_space_stating("/N 4", SRGB));
}

#[test]
fn an_icc_profile_of_a_class_the_base_standard_does_not_admit_stays_refused() {
    // A device link profile is not one §8.6.5.5 admits for an `ICCBased` space, and no entry of
    // the stream dictionary can make it one (`doc/adr/2099`).
    let mut link = SRGB.to_vec();
    link[12..16].copy_from_slice(b"link");
    let (report, output) = to_part_four(&an_icc_space_stating("/N 3", &link));
    let sentence = not_built_sentence(
        &report,
        "graphics/icc-profiles-conform-to-the-base-standard",
    );
    assert!(sentence.contains("does not admit"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn two_entries_carrying_one_profile_are_pointed_at_one_object() {
    // ISO 19005-4 section 6.2.3 requires every entry that states a `DestOutputProfile` to state
    // the same indirect object. Where the two objects hold the same bytes, naming one of them
    // says exactly what the file said: each entry still refers its colours to the profile it
    // already referred them to, and the object that goes was a copy. That is what puts this in
    // `doc/adr/0948`'s mechanical class rather than among the choices.
    let source = two_output_intents(SRGB);
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(
            &report,
            "graphics/one-destination-profile-per-output-intents-array"
        ),
        Decision::Mechanical(Rewrite::SharedDestinationProfile)
    );
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
    let named = destination_profiles(&document);
    assert_eq!(
        named.len(),
        2,
        "both entries still state a destination profile: {named:?}"
    );
    assert_eq!(
        named.iter().collect::<BTreeSet<_>>().len(),
        1,
        "and they state one object: {named:?}"
    );
}

#[test]
fn two_entries_naming_two_different_profiles_stay_refused() {
    // The other half of the same sentence, and it is a discard rather than a restatement: the
    // two entries name two destinations, the clause admits one, and nothing in the file says
    // which of them its producer meant. `doc/pdf-a-mitigations.md` section 4.1 puts that
    // decision in a configuration an operator writes, which is why the row is refused here
    // rather than answered.
    let mut other = SRGB.to_vec();
    let last = other.len().saturating_sub(1);
    other[last] ^= 0xff;
    let source = two_output_intents(&other);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(
                &report,
                "graphics/one-destination-profile-per-output-intents-array"
            ),
            Decision::Refused(Because::TheFence(_))
        ),
        "the profiles differ, so one of the two destinations would be thrown away"
    );
    assert!(
        output.is_none(),
        "and a refusal writes no file rather than a file that does not conform"
    );
}

/// A part 4 fixture whose one page states an `OutputIntents` array of its own: a PDF/A entry
/// naming object 8 and a PDF/X entry, written `second` — an indirect object or a dictionary
/// written directly inside the array — naming object 9, which carries `bytes`.
fn a_page_with_two_output_intents(second: PageEntry, bytes: &[u8]) -> Vec<u8> {
    let profile = |data: &[u8]| stream(&format!("/N 3 /Length {}", data.len()), data);
    let pdfx = "<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (Custom) \
                /DestOutputProfile 9 0 R >>";
    let (page, objects) = match second {
        PageEntry::Object => (
            "/OutputIntents [6 0 R 7 0 R]".to_owned(),
            vec![pdfx.to_owned()],
        ),
        PageEntry::Direct => (
            format!("/OutputIntents [6 0 R {pdfx}]"),
            vec!["null".to_owned()],
        ),
    };
    let mut objects = objects;
    objects.insert(
        0,
        "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) \
         /DestOutputProfile 8 0 R >>"
            .to_owned(),
    );
    Conforming {
        page,
        objects,
        binary_objects: vec![profile(SRGB), profile(bytes)],
        ..Conforming::default()
    }
    .build()
}

/// Where [`a_page_with_two_output_intents`] writes its second entry.
#[derive(Clone, Copy)]
enum PageEntry {
    /// An output intent object of its own, object 7.
    Object,
    /// A dictionary written directly inside the page's array.
    Direct,
}

/// Every `DestOutputProfile` object the first page's own `OutputIntents` array names.
fn page_destination_profiles(document: &Document) -> Vec<ObjectId> {
    let page = pdf_model::Pages::new(document)
        .every()
        .into_iter()
        .flatten()
        .next()
        .expect("the output has a page");
    let intents = document.get_key(&page.dict, "OutputIntents");
    intents
        .as_array()
        .expect("the page's array survives")
        .iter()
        .filter_map(|entry| document.resolve(entry).as_dict().cloned())
        .filter_map(|intent| {
            intent
                .get("DestOutputProfile")
                .and_then(pdf_syntax::object::Object::as_reference)
        })
        .collect()
}

#[test]
fn a_pages_two_entries_carrying_one_profile_are_pointed_at_one_object() {
    // ISO 19005-4 section 6.2.3 holds a page's own `OutputIntents` array to the rules the
    // catalog's is held to, among them one indirect object for every entry stating a
    // `DestOutputProfile`. Where the two objects hold the same bytes, naming one says what the
    // page said, which is the catalog's proof taken at the page (`doc/adr/5573`).
    for second in [PageEntry::Object, PageEntry::Direct] {
        let source = a_page_with_two_output_intents(second, SRGB);
        let (report, output) = to_part_four(&source);
        assert_eq!(
            decision(&report, "graphics/page-output-intents-have-the-same-shape"),
            Decision::Mechanical(Rewrite::PageSharedDestinationProfile)
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, Target::Four(Flavour::Plain));
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        // For veraPDF, the second reader of every archive fixture's output.
        if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
            let name = match second {
                PageEntry::Object => "page-intents-shared.pdf",
                PageEntry::Direct => "page-intents-shared-direct.pdf",
            };
            std::fs::write(std::path::Path::new(&directory).join(name), &output)
                .expect("the artifact is written");
            std::fs::write(
                std::path::Path::new(&directory).join(format!("source-{name}")),
                &source,
            )
            .expect("the source is written");
        }
        let document =
            Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
        let named = page_destination_profiles(&document);
        assert_eq!(
            named.len(),
            2,
            "both entries still state a profile: {named:?}"
        );
        assert_eq!(
            named.iter().collect::<BTreeSet<_>>().len(),
            1,
            "and they state one object: {named:?}"
        );
        assert_eq!(drawn(&source), drawn(&output));
    }
}

#[test]
fn a_pages_two_entries_naming_two_different_profiles_stay_refused() {
    // The page's two entries name two destinations and the clause admits one per array; which
    // the page meant is nothing the file says, so the row keeps the catalog's refusal.
    let mut other = SRGB.to_vec();
    let last = other.len().saturating_sub(1);
    other[last] ^= 0xff;
    let (report, output) = to_part_four(&a_page_with_two_output_intents(PageEntry::Object, &other));
    assert!(
        matches!(
            decision(&report, "graphics/page-output-intents-have-the-same-shape"),
            Decision::Refused(Because::TheFence(_))
        ),
        "{:?}",
        decision(&report, "graphics/page-output-intents-have-the-same-shape")
    );
    assert!(output.is_none());
}

#[test]
fn a_pages_pdfa_entry_stating_no_profile_stays_refused() {
    // The same subclause asks a profile stream of every PDF/A entry, the page's included; one
    // object shared answers the array's other rule and not this one (`doc/adr/5573`).
    let source = Conforming {
        page: "/OutputIntents [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (Custom) >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let sentence = not_built_sentence(&report, "graphics/page-output-intents-have-the-same-shape");
    assert!(
        sentence.contains("no destination profile stream"),
        "{sentence}"
    );
    assert!(output.is_none());
}

/// Every `DestOutputProfile` object the catalog's `OutputIntents` array names.
fn destination_profiles(document: &Document) -> Vec<ObjectId> {
    let catalog = document.catalog().expect("the output has a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    let intents = intents.as_array().expect("the array survives").to_vec();
    intents
        .iter()
        .filter_map(|entry| document.resolve(entry).as_dict().cloned())
        .filter_map(|intent| {
            intent
                .get("DestOutputProfile")
                .and_then(pdf_syntax::object::Object::as_reference)
        })
        .collect()
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4: a spot colourant's own entry.
//
// The subclause states two rules about one array and the second decides the first. Every spot
// colour a `DeviceN` space uses needs an entry in that space's `Colorants` dictionary; and every
// `Separation` array in the file naming one colourant, the arrays written inside a `Colorants`
// dictionary expressly included, has to state the same alternate space and tint transform, as
// PDF objects. So where the file already defines the ink, the entry is not a choice.
// --------------------------------------------------------------------------------------------

/// A fixture drawing through a `DeviceN` over one spot colourant and `Black`, with no
/// `/Colorants` entry for the spot.
///
/// §8.6.6.5 shapes the `DeviceN` array and §8.6.6.4 the `Separation`; both use the same
/// `CalGray` alternate and the same §7.10.2 sampled tint transform, so nothing about the fixture
/// depends on a function this test would have to invent. `separately` decides whether the file
/// also states a `Separation` array for the spot colourant of its own, which is what makes the
/// entry derivable rather than a choice.
fn a_devicen_over(separately: bool) -> Vec<u8> {
    // A one-input, one-output sampled function over two samples: §7.10.2's `/Size`, `/Domain`,
    // `/Range` and `/BitsPerSample`, with the samples as two bytes. `stream` writes the angle
    // brackets, so the entries are given without them — a dictionary inside a dictionary is not
    // a stream dictionary, and §7.10.2's function would not be readable at all.
    let tint = "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8 \
                /Length 2";
    let gray = "[/CalGray << /WhitePoint [0.9505 1.0 1.089] >>]";
    let separation = format!("[/Separation /Spot {gray} 8 0 R]");
    let devicen = format!("[/DeviceN [/Spot /Black] {gray} 8 0 R]");
    let mut objects = vec![devicen];
    if separately {
        objects.push(separation);
    } else {
        objects.push("<< /Type /Dummy >>".to_owned());
    }
    Conforming {
        resources: "/ColorSpace << /CS0 6 0 R /CS1 7 0 R >>".to_owned(),
        // `/CS0` is the two-colourant `DeviceN`, so §8.6.8's `sc` takes two operands, not the one
        // the builder's generic selection writes.
        contents: Some((String::new(), b"/CS0 cs 0 0 sc".to_vec())),
        objects,
        binary_objects: vec![stream(tint, &[0x00, 0xff])],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_spot_colourant_the_file_already_defines_gains_the_producers_own_entry() {
    let source = a_devicen_over(true);
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(
            &report,
            "graphics/spot-colourants-appear-in-the-colorants-dictionary"
        ),
        Decision::Mechanical(Rewrite::SpotColorantEntry)
    );
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        written.contains("/Colorants"),
        "the attributes dictionary the space did not have is written: {written}"
    );
    assert!(
        written.contains("/Spot [/Separation /Spot"),
        "and the entry is the Separation array the file already stated: {written}"
    );
}

#[test]
fn a_spot_colourant_the_file_never_defines_over_a_sampled_transform_stays_refused() {
    // The fixture's sampled transform states one input under a space of two colourants, so it is
    // no function of the space's inputs and no restriction of it is the producer's; a well-formed
    // sampled transform is restricted to the row its absent inputs name (ADR 3337), a §7.10.5
    // program by its own operands (`doc/adr/2690`), in `archive/spot_separations.rs`.
    let source = a_devicen_over(false);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(
                &report,
                "graphics/spot-colourants-appear-in-the-colorants-dictionary"
            ),
            Decision::Refused(Because::NotBuiltYet(_))
        ),
        "nothing in the file states what this ink is on its own"
    );
    assert!(output.is_none(), "and a refusal writes no file");
}

// ----------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.2.8.3, ISO 19005-4 section 6.2.7.3: the two JP2 colour-box requirements.
// ----------------------------------------------------------------------------------------------

/// A JP2 box: `LBox`, `TBox`, payload. ISO/IEC 15444-1:2000 I.4, Table I-1.
fn jp2_box(kind: [u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut bytes = u32::try_from(payload.len().saturating_add(8))
        .expect("a fixture box fits in LBox")
        .to_be_bytes()
        .to_vec();
    bytes.extend_from_slice(&kind);
    bytes.extend_from_slice(payload);
    bytes
}

/// A `colr` box, I.5.3.3: `METH`, `PREC`, `APPROX`, and whatever the method puts after them.
fn jp2_colour(method: u8, approximation: u8, tail: &[u8]) -> Vec<u8> {
    let mut payload = vec![method, 0, approximation];
    payload.extend_from_slice(tail);
    jp2_box(*b"colr", &payload)
}

/// A `colr` box stating `METH` 1 and an enumerated colour space, Table I-9.
fn jp2_enumerated(approximation: u8, space: u32) -> Vec<u8> {
    jp2_colour(1, approximation, &space.to_be_bytes())
}

/// A whole JP2 file over three eight-bit components, carrying the given colour specifications.
///
/// Signature, file type, a `jp2h` holding `ihdr` and the boxes, and a codestream whose `SIZ`
/// marker segment states the same three components: I.5, I.5.3.1 and A.5.1.
fn jp2_file(colour: &[Vec<u8>]) -> Vec<u8> {
    let mut header = 1u32.to_be_bytes().to_vec();
    header.extend_from_slice(&1u32.to_be_bytes());
    header.extend_from_slice(&3u16.to_be_bytes());
    header.extend_from_slice(&[7, 7, 0, 0]);
    let mut inner = jp2_box(*b"ihdr", &header);
    for box_bytes in colour {
        inner.extend_from_slice(box_bytes);
    }

    let mut parameters = 0u16.to_be_bytes().to_vec();
    for value in [1u32, 1, 0, 0, 1, 1, 0, 0] {
        parameters.extend_from_slice(&value.to_be_bytes());
    }
    parameters.extend_from_slice(&3u16.to_be_bytes());
    for _ in 0..3 {
        parameters.extend_from_slice(&[7, 1, 1]);
    }
    let mut codestream = vec![0xFF, 0x4F, 0xFF, 0x51];
    codestream.extend_from_slice(
        &u16::try_from(parameters.len().saturating_add(2))
            .expect("a fixture SIZ segment fits")
            .to_be_bytes(),
    );
    codestream.extend_from_slice(&parameters);

    let mut bytes = jp2_box(*b"jP  ", &[0x0D, 0x0A, 0x87, 0x0A]);
    bytes.extend_from_slice(&jp2_box(*b"ftyp", b"jp2 \0\0\0\0jp2 "));
    bytes.extend_from_slice(&jp2_box(*b"jp2h", &inner));
    bytes.extend_from_slice(&jp2_box(*b"jp2c", &codestream));
    bytes
}

/// A PDF/A-4 fixture whose only offence is the colour specifications of one `JPXDecode` image.
fn a_jpx_image_with(colour: &[Vec<u8>]) -> Vec<u8> {
    let data = jp2_file(colour);
    Conforming {
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /Filter /JPXDecode /Length {}",
                data.len()
            ),
            &data,
        )],
        ..Conforming::default()
    }
    .build()
}

/// Every `colr` box the JPEG 2000 data in a converted file states, as `(METH, APPROX)`.
fn colour_specifications(bytes: &[u8]) -> Vec<(u8, u8)> {
    let document =
        Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("the output opens");
    for number in document.xref().object_numbers() {
        let pdf_syntax::object::Object::Stream(stream) = document.get(ObjectId::new(number, 0))
        else {
            continue;
        };
        if document
            .get_key(&stream.dict, "Filter")
            .as_name()
            .and_then(|name| name.as_str().map(str::to_owned))
            != Some("JPXDecode".to_owned())
        {
            continue;
        }
        let headers =
            pdf_model::jpeg2000::Headers::parse(&stream.data).expect("the data still parses");
        return headers
            .colour
            .iter()
            .map(|colour| (colour.method, colour.approximation))
            .collect();
    }
    panic!("the converted file still holds the JPXDecode image");
}

#[test]
fn a_colour_specification_the_part_ignores_is_removed_only_with_authorisation() {
    // ISO 19005-2 section 6.2.8.3 and ISO 19005-4 section 6.2.7.3 admit a METH of 0x01, 0x02 or
    // 0x03 and no other, and the sentence beside it says a conforming processor shall use only
    // the selected colour space and shall ignore all the other specifications. So the box that
    // fails here is one the part itself directs a processor to ignore, and removing it is the
    // route that writes no value of this converter's — which is what doc/pdf-a-mitigations.md
    // section 4.5 had not asked.
    //
    // Exactly one specification carries the APPROX of 0x01 both parts' NOTE 2 makes the mark of
    // the best available, so the one-best rule passes and this fixture fails the method rule
    // alone.
    let source = a_jpx_image_with(&[
        jp2_enumerated(1, 16),
        jp2_colour(4, 2, b"a vendor colour method"),
    ]);
    let target = Target::Four(Flavour::Plain);

    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "graphics/jpeg2000-colour-specification-method"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::Jpeg2000ColourFallback),
            rewrite: Rewrite::Jpeg2000ColourSpecifications,
        }
    );
    assert!(output.is_none(), "unauthorised, so nothing is written");

    let authorised = Authorisations {
        image_smoothing: false,
        metadata_property: false,
        annotation_printing: false,
        jpeg2000_colour_fallback: true,
        signature_assertion: false,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, "graphics/jpeg2000-colour-specification-method"),
        Decision::Authorised {
            losses: Losses::one(Loss::Jpeg2000ColourFallback),
            rewrite: Rewrite::Jpeg2000ColourSpecifications,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(
        colour_specifications(&output),
        vec![(1, 1)],
        "the specification the part makes the used one stays, and it alone"
    );
}

#[test]
fn a_file_marking_no_specification_best_keeps_the_one_a_jp2_reader_uses() {
    // ISO/IEC 15444-1:2000 I.5.3.3 reserves APPROX, requires it to be zero and has a conforming
    // reader ignore its value — and says in the same clause that a conforming JP2 reader ignores
    // every colour specification box after the first. So a file written to that edition marks
    // none of its specifications best available, fails ISO 19005's one-best rule for exactly
    // that reason, and the box a reader uses is nevertheless settled: the first.
    let source = a_jpx_image_with(&[
        jp2_enumerated(0, 16),
        jp2_colour(4, 0, b"a vendor colour method"),
    ]);
    let target = Target::Four(Flavour::Plain);
    let authorised = Authorisations {
        image_smoothing: false,
        metadata_property: false,
        annotation_printing: false,
        jpeg2000_colour_fallback: true,
        signature_assertion: false,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(
            &report,
            "graphics/jpeg2000-one-best-colour-space-specification"
        ),
        Decision::Authorised {
            losses: Losses::one(Loss::Jpeg2000ColourFallback),
            rewrite: Rewrite::Jpeg2000ColourSpecifications,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(
        colour_specifications(&output),
        vec![(1, 0)],
        "one specification left, so the rule whose condition is more than one no longer applies"
    );
}

#[test]
fn two_specifications_marked_best_that_this_viewer_draws_neither_of_stay_refused() {
    // The half of doc/pdf-a-mitigations.md section 4.5 that is unchanged: where the file ranks
    // its own specifications ambiguously and this viewer drew none of them, choosing between them
    // ranks two of the producer's statements on evidence the file does not carry. Neither ISO
    // 19005's APPROX sentence nor ISO/IEC 15444-1:2000 I.5.3.3's first-box rule selects one here,
    // so the refusal stands. (Where this viewer draws one, it is kept: `jpx_drawn_box`.)
    let source = a_jpx_image_with(&[
        jp2_colour(4, 1, b"a vendor colour method"),
        jp2_colour(4, 1, b"another vendor colour method"),
    ]);
    let authorised = Authorisations {
        image_smoothing: false,
        metadata_property: false,
        annotation_printing: false,
        jpeg2000_colour_fallback: true,
        signature_assertion: false,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(
        matches!(
            decision(
                &report,
                "graphics/jpeg2000-one-best-colour-space-specification"
            ),
            Decision::Refused(Because::NotBuiltYet(_))
        ),
        "two boxes marked best available, and nothing in either standard says which wins"
    );
    assert!(output.is_none(), "and a refusal writes no file");
}

#[test]
fn one_specification_with_a_method_the_part_forbids_stays_refused() {
    // The other half that is unchanged, and the sharper one: with a single colour specification
    // there is nothing to remove, and the only route left writes one of the three admitted
    // methods in its place — which states a colour space the box did not.
    let source = a_jpx_image_with(&[jp2_colour(4, 1, b"a vendor colour method")]);
    let authorised = Authorisations {
        image_smoothing: false,
        metadata_property: false,
        annotation_printing: false,
        jpeg2000_colour_fallback: true,
        signature_assertion: false,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    };
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(
        matches!(
            decision(&report, "graphics/jpeg2000-colour-specification-method"),
            Decision::Refused(Because::NotBuiltYet(_))
        ),
        "there is no other box for a processor to fall back to and none to remove"
    );
    assert!(output.is_none(), "and a refusal writes no file");
}

#[test]
fn a_programs_vertical_metrics_are_restated_and_the_dictionarys_are_not() {
    // ISO 19005-4 section 6.2.10.5's third paragraph: where a composite font is shown in
    // vertical writing mode and its program states vertical metrics, they shall agree with the
    // `/DW2` and `/W2` of the `CIDFont` dictionary. This fixture states −900 thousandths for
    // CID 1 and embeds a `vmtx` saying a whole em of a 2048-unit face, so the two disagree by
    // a tenth of an em — and the remedy is the program's number, never the file's.
    //
    // **ISO 32000-2 §9.9.1 is why that direction is not a judgement call**, and it is stronger
    // than §9.2.4's argument for the horizontal case: "The "vhea" and "vmtx" tables that specify
    // vertical metrics shall never be used by a PDF processor. The only way to specify vertical
    // metrics in PDF shall be by means of the DW2 and W2 entries in a CIDFont dictionary." A
    // conforming reader is forbidden to read the table this rewrites.
    let source = a_vertical_font_stating("-900", 2048, "0", Conforming::default());
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(&report, "fonts/vertical-metrics-agree-with-the-program");
    assert_eq!(
        decided.rewrite(),
        Some(Rewrite::RestateVerticalFontMetrics),
        "restating a program's vmtx loses nothing and moves no mark: {decided:?}"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    assert_eq!(
        stated_vertical_metrics(&output),
        stated_vertical_metrics(&source),
        "the dictionary's DW2 and W2 are untouched, which is what positions a vertical glyph"
    );
    let restated = &conversion(&report).restated;
    assert_eq!(
        restated
            .first()
            .map(|font| (font.requested.as_str(), font.glyphs, font.heights)),
        Some(("LiberationSans", 0, 1)),
        "and the report counts the two directions apart: {restated:?}"
    );
}

#[test]
fn a_vertical_font_whose_two_statements_already_agree_is_left_alone() {
    // The complement, and `doc/adr/0947`'s first rule: a font whose `vmtx` already states what
    // its `/W2` does asks for nothing, so nothing about it is rewritten. −900 thousandths of an
    // em is 1843 units of a 2048-unit em, to within the thousandth both parts allow.
    let source = a_vertical_font_stating("-900", 1843, "0", Conforming::default());
    let target = Target::Four(Flavour::Plain);
    assert_eq!(
        holds(&source, target).verdict(),
        Verdict::Conforms,
        "the fixture conforms, so the conversion has nothing to decide"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        conversion(&report).restated.is_empty(),
        "a font that already agrees was restated anyway: {:?}",
        conversion(&report).restated
    );
    assert!(output.is_some(), "and the document still converts");
}

/// One `CIDFont` dictionary's `/DW2` and `/W2`, read out of a converted file.
///
/// The vertical counterpart of [`stated_widths`], and the assertion it serves is the same one:
/// §9.7.4.3 makes these the numbers a reader positions a vertical glyph by, so a conversion that
/// changed them would move every mark on the line and the report would say nothing about it.
fn stated_vertical_metrics(bytes: &[u8]) -> Vec<String> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(7, 0))
        .as_dict()
        .cloned()
        .expect("the CIDFont object");
    ["DW", "DW2", "W", "W2"]
        .iter()
        .map(|key| format!("{key}={:?}", held.resolve(&held.get_key(&font, key))))
        .collect()
}

#[test]
fn a_part_two_target_leaves_a_disagreeing_vmtx_exactly_where_it_was() {
    // ISO 19005-2 states no vertical metrics requirement at all — the rule is part 4's section
    // 6.2.10.5 and has no part 2 counterpart — so at a PDF/A-2 target nothing asks for this
    // program to be rewritten, and `doc/adr/0947`'s first rule is that nothing else may happen.
    // The same document that has its `vmtx` restated for PDF/A-4 keeps it byte for byte here.
    let source = a_vertical_font_stating("-900", 2048, "0", Conforming::part_two());
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(
        conversion(&report).restated.is_empty(),
        "a program was restated for a requirement this target does not state: {:?}",
        conversion(&report).restated
    );
    let output = output.expect("the document converts");
    assert_eq!(
        embedded_program(&output),
        embedded_program(&source),
        "the embedded program's bytes are the producer's"
    );
}

/// The one embedded font program's decoded bytes, read out of a converted file.
fn embedded_program(bytes: &[u8]) -> Vec<u8> {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let stream = held
        .get(ObjectId::new(9, 0))
        .as_stream()
        .cloned()
        .expect("the font program object");
    held.decoded_stream_data(&stream)
        .expect("the program decodes")
        .to_vec()
}

#[test]
fn one_program_disagreeing_in_both_directions_is_restated_in_both() {
    // ISO 19005-2 section 6.2.11.5 and ISO 19005-4 section 6.2.10.5's first and third
    // paragraphs are separate requirements over one set of bytes, and a font can fail both:
    // this fixture's `/W` says 500 where the face says 0, and its `/W2` says −900 thousandths
    // where the program's `vmtx` says a whole em. **One stream is replaced, restated twice** —
    // a rewrite that kept a replacement map of its own per requirement would write one of the
    // two and drop the other in silence, which is the failure this test exists for.
    let source = a_vertical_font_stating("-900", 2048, "500", Conforming::default());
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, Authorisations::default());
    for requirement in [
        "fonts/widths-agree-with-the-program",
        "fonts/vertical-metrics-agree-with-the-program",
    ] {
        assert!(
            matches!(decision(&report, requirement), Decision::Mechanical(_)),
            "{requirement} was not answered mechanically"
        );
    }
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again, which needs both restatements"
    );
    assert_eq!(
        stated_vertical_metrics(&output),
        stated_vertical_metrics(&source),
        "and neither the widths nor the vertical displacements the dictionary states moved"
    );
    let restated = &conversion(&report).restated;
    assert_eq!(
        restated.first().map(|font| (font.glyphs, font.heights)),
        Some((1, 1)),
        "the report counts one glyph restated in each direction: {restated:?}"
    );
}

/// A form with one signed field, its widget and appearance, a lock, and a permissions dictionary
/// enforcing the signature's `DocMDP` — `doc/pdf-a-conversion-limits.md` section 3.6's case.
///
/// The signature value is not a real CMS object, and that is the point of one of the report's
/// three sentences: what verifying it over the source found is stated rather than assumed. The
/// `reference` is the `DocMDP` signature reference dictionary's body, so a part 2 test can put
/// ISO 19005-2 section 6.1.12's forbidden digest keys in it.
fn a_signed_form(base: Conforming, reference: &str) -> Vec<u8> {
    a_signed_form_carrying(base, reference, "0102")
}

/// [`a_signed_form`], its signature value the hexadecimal `contents`.
fn a_signed_form_carrying(base: Conforming, reference: &str, contents: &str) -> Vec<u8> {
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Approval) /F 4 \
                  /Rect [10 10 90 90] /AP << /N 7 0 R >> /V 8 0 R /Lock 9 0 R >>";
    let appearance =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 80 80] /Length 0 >>\nstream\n\nendstream";
    let signature = format!(
        "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
         /ByteRange [0 100 200 100] /Contents <{contents}> /Name (Test Signer) \
         /M (D:20260912120000Z) /Reason (approval) /Reference [{reference}] >>"
    );
    let lock = "<< /Type /SigFieldLock /Action /All >>";
    Conforming {
        catalog: format!(
            "{} /AcroForm << /Fields [6 0 R] /SigFlags 3 >> /Perms << /DocMDP 8 0 R >>",
            base.catalog
        ),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            widget.to_owned(),
            appearance.to_owned(),
            signature,
            lock.to_owned(),
        ],
        ..base
    }
    .build()
}

/// The `DocMDP` reference every signed fixture carries, with the changes it permits.
const DOC_MDP_REFERENCE: &str = "<< /Type /SigRef /TransformMethod /DocMDP \
                                 /TransformParams << /Type /TransformParams /P 1 /V /1.2 >> >>";

/// The signature decision the conversion reports, which every signed test reads.
fn signatures(report: &Converted) -> &pdf_archive_convert::SignatureDecision {
    conversion(report)
        .signatures
        .as_ref()
        .expect("a rewritten source carrying a signature is reported")
}

#[test]
fn a_signed_source_asks_before_it_is_rewritten_even_where_no_row_names_the_signature() {
    // ISO 19005-4 has no row about a signature's byte range and its section 6.1.11 admits
    // DocMDP, so nothing this fixture fails names the signature: what fails is the catalog's
    // Requirements key (section 6.12), a mechanical removal. The rewrite that removes it moves
    // every byte the signature covered all the same — §12.8.1 — so section 3.6's question is
    // put by the conversion itself, and the answer without authorisation is no file.
    let source = a_signed_form(
        Conforming {
            catalog: "/Requirements [<< /Type /Requirement /S /EnableJavaScripts >>]".to_owned(),
            ..Conforming::default()
        },
        DOC_MDP_REFERENCE,
    );
    let target = Target::Four(Flavour::Plain);

    let (report, output) = to_part_four(&source);
    let signed = signatures(&report);
    assert_eq!(
        signed.decision,
        Decision::Unauthorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        }
    );
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert!(
        report
            .report
            .refused
            .iter()
            .any(|declined| declined.subject.contains("signature(s)")),
        "the refusal names the signatures as its subject"
    );
    // Section 3.6's line, computed over the source before anything moved.
    assert_eq!(signed.each.len(), 1);
    let signature = &signed.each[0];
    assert_eq!(signature.at.to_string(), "Approval");
    assert_eq!(signature.name.as_deref(), Some("Test Signer"));
    assert_eq!(signature.signed_at.as_deref(), Some("D:20260912120000Z"));
    assert_eq!(signature.reason.as_deref(), Some("approval"));
    assert_eq!(
        signature.permitted.as_deref(),
        Some("no change at all"),
        "Table 257's P 1, which the permissions dictionary had every processor enforce"
    );
    assert!(
        signature.coverage.contains("stops") && signature.coverage.contains("before the end"),
        "a range the source got wrong is stated: {}",
        signature.coverage
    );
    assert!(
        signature.integrity.contains("could not be read"),
        "a value that is not a CMS object is said to be one: {}",
        signature.integrity
    );
    assert!(
        !conversion(&report).render().contains("valid"),
        "nothing this program prints about a signature uses the word"
    );

    let authorised = Authorisations {
        signature_assertion: true,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let signed = signatures(&report);
    assert_eq!(
        signed.decision,
        Decision::Authorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        }
    );
    assert_eq!(
        signed.changed, 3,
        "the field's value, the permissions entry, and the form's AppendOnly flag"
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    the_field_stays_unsigned_with_its_appearance(&output);
    assert!(
        !String::from_utf8_lossy(&output).contains("Requirements"),
        "the mechanical rewrite happened too"
    );
}

/// §12.7.5.5: the field and its widget stay, with the appearance and the lock; what goes is
/// the value. Table 263: the permissions entry that rested on it goes. Table 225: the
/// `AppendOnly` bit comes off and `SignaturesExist` stays, because the field does.
fn the_field_stays_unsigned_with_its_appearance(output: &[u8]) {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form stays");
    assert_eq!(document.get_key(form, "SigFlags").as_integer(), Some(1));
    let fields = document.get_key(form, "Fields");
    let field = document.resolve(&fields.as_array().expect("fields")[0]);
    let field = field.as_dict().expect("the field stays");
    assert!(field.get("V").is_none(), "the signature dictionary is gone");
    assert!(field.get("AP").is_some(), "the appearance stays");
    assert!(
        field.get("Lock").is_some(),
        "the lock describes the next signing and stays"
    );
    assert_eq!(
        document.get_key(field, "T").as_string(),
        Some(&b"Approval"[..])
    );
    let perms = document.get_key(&catalog, "Perms");
    let perms = perms
        .as_dict()
        .expect("an empty permissions dictionary stays");
    assert!(
        perms.is_empty(),
        "the DocMDP entry rested on the signature and is gone"
    );
    let text = String::from_utf8_lossy(output);
    assert!(
        !text.contains("ByteRange") && !text.contains("Test Signer"),
        "the signature object is reachable from nothing and is not carried"
    );
}

#[test]
fn the_digest_keys_a_certification_signature_states_go_with_the_signature() {
    // ISO 19005-2 section 6.1.12's second sentence forbids DigestMethod, DigestLocation and
    // DigestValue in a DocMDP signature's reference dictionaries. They are entries of the
    // signature dictionary the rewrite removes, so the row is answered by section 3.6's loss
    // and not by a removal of its own — and a part 2 target is what binds the row.
    let source = a_signed_form(
        Conforming::part_two(),
        "<< /Type /SigRef /TransformMethod /DocMDP /DigestMethod /MD5 \
         /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>",
    );
    let target = Target::Two(Level::B);

    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(
            &report,
            "file-structure/document-signature-states-no-digest"
        ),
        Decision::Unauthorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        }
    );
    assert!(output.is_none());
    assert_eq!(
        signatures(&report).each[0].permitted.as_deref(),
        Some("form filling and signing")
    );

    let authorised = Authorisations {
        signature_assertion: true,
        forbidden_annotation: false,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(
            &report,
            "file-structure/document-signature-states-no-digest"
        ),
        Decision::Authorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(!String::from_utf8_lossy(&output).contains("DigestMethod"));
}

/// A one-signer CMS `SignedData`, DER-encoded, whose signer is ECDSA over a self-signed P-256
/// certificate: `openssl cms -sign -binary -md sha256 -outform DER` over twelve bytes, the vector
/// `pdf_archive`'s own tests of ISO 19005-2 Annex B.1 read. A test vector rather than an oracle:
/// RFC 5652 and X.690 define what it is, and what it pins is the one departure RFC 2315 section
/// 9.4 names, which the validator reports with its tolerance.
const ECDSA_SIGNED_DATA: &str = "\
    3082034e06092a864886f70d010702a082033f3082033b020101310d300b0609\
    608648016503040201300b06092a864886f70d010701a082018e3082018a3082\
    0131a003020102021477eee907c9f93e0b5e2854922e2574b34572912c300a06\
    082a8648ce3d040302301b3119301706035504030c107064662d617263686976\
    652d74657374301e170d3236313230393233313330325a170d33363132303632\
    33313330325a301b3119301706035504030c107064662d617263686976652d74\
    6573743059301306072a8648ce3d020106082a8648ce3d030107034200044b30\
    b9219897dc23906631697bd06dec3cb5886c60268f0744b783bcc07db680bf21\
    9c05ff1837bd43b2a1f28f39740d609b4bee98a0c37a6607427ed5c9c14ba353\
    3051301d0603551d0e04160414ce78629b7da9c0df728b7d67dcfd437ec663d0\
    53301f0603551d23041830168014ce78629b7da9c0df728b7d67dcfd437ec663\
    d053300f0603551d130101ff040530030101ff300a06082a8648ce3d04030203\
    4700304402204415bc308d1e1eab8db8c1df1e88d6ca4e99890599dc1047c241\
    aa24227e1e1d02204a14fb52b62e7c7170f0bacfa68b7908b36164dc2cf97cc8\
    fb63c7e34530a08831820186308201820201013033301b311930170603550403\
    0c107064662d617263686976652d74657374021477eee907c9f93e0b5e285492\
    2e2574b34572912c300b0609608648016503040201a081e4301806092a864886\
    f70d010903310b06092a864886f70d010701301c06092a864886f70d01090531\
    0f170d3236313230393233313330325a302f06092a864886f70d010904312204\
    20d6eade346b42f707c1684aa3d3c029ab0809164b8b878fcccf56fe1d83b3dc\
    1d307906092a864886f70d01090f316c306a300b060960864801650304012a30\
    0b0609608648016503040116300b0609608648016503040102300a06082a8648\
    86f70d0307300e06082a864886f70d030202020080300d06082a864886f70d03\
    02020140300706052b0e030207300d06082a864886f70d0302020128300a0608\
    2a8648ce3d04030204483046022100c7952a52b8cfc90196cade7aa0bc505ffb\
    0a505b6cafd16e2acb30dc2967ff670221008fbc6fce0137c9896b36efe0db32\
    9cdfdd69eb8825ee09ec851f87dbbe3b1ac8";

#[test]
fn a_tolerated_finding_is_said_tolerated_and_answered_as_any_other() {
    // ISO 19005-2 Annex B.1 asks for RFC 2315's object, whose section 9.4 makes the signature an
    // encrypted DigestInfo, which an ECDSA signer does not write. The validator fails the row and
    // carries ISO 32000-2 Table 260's ECDSA row and veraPDF as the ecosystem's tolerance (ADR
    // 7509). The conversion answers the row as it answers any failure of it, removing the value
    // at the signature assertion's loss, and says the tolerance beside the decision with the same
    // evidence (ADR 7789).
    let requirement = "signatures/signature-object-conforms-to-pkcs7";
    let source =
        a_signed_form_carrying(Conforming::part_two(), DOC_MDP_REFERENCE, ECDSA_SIGNED_DATA);
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = conversion(&report)
        .decided
        .iter()
        .find(|decided| decided.requirement == requirement)
        .unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        decided.decision,
        Decision::Unauthorised {
            losses: Losses::one(Loss::SignatureAssertion),
            rewrite: Rewrite::SignatureValueRemoved,
        },
        "the tolerance changes no decision"
    );
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decided.tolerated,
        Some(pdf_archive_convert::Tolerated {
            wholly: true,
            places: 1,
            each: vec![pdf_archive::tolerance::ECDSA_SIGNER],
        })
    );
    let held = holds(&source, target);
    let judged = held
        .failures()
        .find(|judgement| judgement.id == requirement)
        .expect("the validator fails the row");
    assert_eq!(
        decided.tolerated,
        pdf_archive_convert::Tolerated::of(judged),
        "the evidence is the validator's own"
    );

    let text = conversion(&report).render();
    assert!(
        text.contains(
            "tolerated elsewhere at 1 place(s), every place (evidence about the ecosystem, not a \
             reading of the standard)"
        ) && text.contains("ISO 32000-2:2020 Table 260: ECDSA under adbe.pkcs7.detached"),
        "{text}"
    );
    // Read without its layout, which is the renderer's and not the report's.
    let json: String = conversion(&report)
        .to_json()
        .render()
        .split_whitespace()
        .collect();
    assert!(
        json.contains(
            r#""tolerated":{"is":"evidenceabouttheecosystem,notareadingofthestandard","wholly":true,"places":1,"#
        ) && json.contains(r#""argued_in":"ADR7509""#),
        "{json}"
    );

    let authorised = Authorisations {
        signature_assertion: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "the value went, as for any failure of the row"
    );
}

#[test]
fn a_permissions_key_the_standard_does_not_define_is_removed_losing_nothing() {
    // ISO 19005-2 section 6.1.12 and ISO 19005-4 section 6.1.11 admit UR3 and DocMDP and no
    // other key. §12.8.6 makes each key the name of a permission handler and Table 263 names
    // the two the standard defines, so a key naming any other is one no conforming processor
    // can consult: removing it changes what no reader could see.
    let source = Conforming {
        catalog: "/Perms << /XX (value) >>".to_owned(),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "file-structure/permissions-dictionary-keys"),
        Decision::Mechanical(Rewrite::ForeignPermissionHandlers)
    );
    assert!(
        conversion(&report).signatures.is_none(),
        "no signature is in question: the key is not one"
    );
    let output = output.expect("mechanical, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(!String::from_utf8_lossy(&output).contains("/XX"));
}

// ---------------------------------------------------------------------------------------------
// External stream data — ISO 19005-2 section 6.1.7.1, ISO 19005-4 section 6.1.6.1, and
// ISO 32000-2 §7.3.8.2's Table 5 for what the keys mean. `doc/adr/1199`.
// ---------------------------------------------------------------------------------------------

/// A document whose one form `XObject` keeps its data in another file.
///
/// Object 6 is the stream, named in the page's resources so the conversion carries it. `entries`
/// is written into its dictionary, which is how each test below states exactly which of Table 5's
/// `F`-prefixed keys the producer wrote.
fn a_document_whose_stream_points_outside_it(entries: &str, data: &[u8]) -> Vec<u8> {
    let outside = stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> {entries} \
             /Length {}",
            data.len()
        ),
        data,
    );
    Conforming {
        resources: "/XObject << /Fm0 6 0 R >>".to_owned(),
        objects: vec![String::from_utf8(outside).expect("ascii")],
        ..Conforming::default()
    }
    .build()
}

/// Converts with bytes the caller resolved for one object.
fn convert_with_external_data(
    bytes: &[u8],
    at: ObjectId,
    data: &[u8],
) -> (Converted, Option<Vec<u8>>) {
    let mut plan = plan_from("", Target::Four(Flavour::Plain));
    plan.external_data
        .insert(at, std::sync::Arc::from(data.to_vec()));
    convert_with_plan(bytes, &plan)
}

#[test]
fn a_stream_naming_a_file_is_refused_until_somebody_resolves_it() {
    // Both parts forbid the key, and nothing in the document supplies what it points at:
    // `apply` opens no path (`doc/questions/A54`), so a conversion handed nothing refuses and
    // the sentence names the switch that would resolve it.
    let source = a_document_whose_stream_points_outside_it("/F (logo.dat)", b"");
    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "the data is still outside the file");
    let Decision::Refused(because) = decision(&report, "file-structure/no-external-stream-data")
    else {
        panic!("nothing resolved, so nothing is embedded");
    };
    assert!(
        because.sentence().contains("--resolve-external-data"),
        "the refusal names what would answer it: {}",
        because.sentence()
    );
}

#[test]
fn a_resolved_file_becomes_the_streams_own_data() {
    // Table 5: "If this entry is present, the bytes between stream and endstream shall be
    // ignored" — so the external file's bytes go where the stream's own were, `/Length` is
    // restated over them, and the three keys that pointed off the file's edge are gone.
    let source = a_document_whose_stream_points_outside_it("/F (logo.dat)", b"");
    let data = b"% the file this stream pointed at\n";
    let at = ObjectId {
        number: 6,
        generation: 0,
    };
    let (report, output) = convert_with_external_data(&source, at, data);
    assert_eq!(
        decision(&report, "file-structure/no-external-stream-data"),
        Decision::Mechanical(Rewrite::ExternalDataEmbedded)
    );
    let output = output.expect("the bytes were handed over, so it converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        written.contains("% the file this stream pointed at"),
        "the resolved file's bytes are in the output"
    );
    assert!(
        !written.contains("/F (logo.dat)"),
        "the key that pointed outside the file is gone"
    );
}

#[test]
fn the_external_filter_becomes_the_streams_filter() {
    // Table 5 makes `/FFilter` and `/FDecodeParms` the filter and the parameters applied to the
    // *external file's* data, so once that data is the stream's they are what `/Filter` and
    // `/DecodeParms` have to say — and the producer's own pair described bytes a reader was
    // already ignoring.
    let source = a_document_whose_stream_points_outside_it(
        "/F (logo.dat) /FFilter /FlateDecode /FDecodeParms << /Predictor 1 >>",
        b"",
    );
    let data = pdf_syntax::serialize::flate_encode(b"% the file this stream pointed at\n", 9)
        .expect("the sample encodes");
    let at = ObjectId {
        number: 6,
        generation: 0,
    };
    let (report, output) = convert_with_external_data(&source, at, &data);
    assert_eq!(
        decision(&report, "file-structure/no-external-stream-data"),
        Decision::Mechanical(Rewrite::ExternalDataEmbedded)
    );
    let output = output.expect("the bytes were handed over, so it converts");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        written.contains("/Filter /FlateDecode") || written.contains("/Filter/FlateDecode"),
        "the external file's filter is now the stream's"
    );
    assert!(
        !written.contains("FFilter") && !written.contains("FDecodeParms"),
        "neither F-prefixed key survives"
    );
}

/// Table 5 external filter parameters survive embedding and affect the decoded data.
#[test]
fn external_nondefault_decode_parameters_reach_the_embedded_stream_decoder() {
    // One PNG Up row, one component, four bytes. The previous-row bytes are all zero, so these
    // filtered bytes reconstruct literally to the valid form content `q\nQ\n`.
    let png_up_row = [2, b'q', b'\n', b'Q', b'\n'];
    let external_bytes = pdf_syntax::serialize::flate_encode(&png_up_row, 9)
        .expect("the valid Flate payload encodes");
    let source = a_document_whose_stream_points_outside_it(
        "/F (logo.dat) /FFilter /FlateDecode \
         /FDecodeParms << /Predictor 12 /Colors 1 /BitsPerComponent 8 /Columns 4 >>",
        b"",
    );
    let parsed = Document::open(source.clone()).expect("valid source fixture");
    assert!(!parsed.was_recovered());
    assert!(!parsed.cross_reference_chain_was_cut());
    let at = ObjectId {
        number: 6,
        generation: 0,
    };
    let (report, output) = convert_with_external_data(&source, at, &external_bytes);
    assert_eq!(
        decision(&report, "file-structure/no-external-stream-data"),
        Decision::Mechanical(Rewrite::ExternalDataEmbedded)
    );
    let output = output.expect("the caller supplied the external file bytes");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let document = Document::open(output).expect("the rewritten PDF opens");
    assert!(!document.was_recovered(), "the serializer writes its xref");
    assert!(!document.cross_reference_chain_was_cut());
    let object = document.get(at);
    let stream = object
        .as_stream()
        .expect("object 6 remains the Form XObject stream");
    assert!(!document.is_external(stream), "F is removed");
    assert!(stream.dict.get("FFilter").is_none());
    assert!(stream.dict.get("FDecodeParms").is_none());
    assert!(
        matches!(stream.dict.get("Filter"), Some(pdf_syntax::Object::Name(name)) if name.as_bytes() == b"FlateDecode")
    );
    let decoded = document
        .decoded_stream_data_reported(stream)
        .expect("the rewritten filter chain and nondefault predictor decode");
    assert_eq!(&*decoded.data, b"q\nQ\n");
    assert_eq!(decoded.damage, None);
}

#[test]
fn a_filter_key_with_no_file_is_removed_and_nothing_else_changes() {
    // Table 5 gives `/FFilter` meaning only through `/F`: with no external file named, it states
    // filters for data that is not there and no conforming reader consults it. So the requirement
    // is answered out of the file's own bytes, with nothing to resolve and no switch to ask for.
    let source =
        a_document_whose_stream_points_outside_it("/FFilter /FlateDecode", b"% the producer's\n");
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "file-structure/no-external-stream-data"),
        Decision::Mechanical(Rewrite::ExternalDataEmbedded)
    );
    let output = output.expect("nothing had to be fetched");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms
    );
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(!written.contains("FFilter"), "the orphan key is gone");
    assert!(
        written.contains("% the producer's"),
        "every byte the stream held still stands"
    );
}

#[test]
fn the_third_key_is_reported_under_the_spelling_iso_32000_gives_it() {
    // ISO 19005 spells the key `FDecodeParams`, which names nothing in ISO 32000; Table 5's is
    // `FDecodeParms`. Both parts forbid the *presence* of the keys they list, so the one that
    // actually carries an external file's decode parameters is the one the sentence is about —
    // and a file stating it fails the requirement (`doc/adr/1199`).
    let source = a_document_whose_stream_points_outside_it(
        "/FDecodeParms << /Predictor 1 >>",
        b"% the producer's\n",
    );
    let report = holds(&source, Target::Four(Flavour::Plain));
    assert!(
        report
            .failures()
            .any(|judgement| judgement.id == "file-structure/no-external-stream-data"),
        "Table 5's spelling is forbidden too"
    );
}

#[test]
fn a_url_is_named_as_a_url_rather_than_as_a_file_name() {
    // §7.11.5: where a file specification dictionary's `/FS` is `URL`, its `/F` is a locator
    // rather than a file specification string. A caller reads that off the report and does not
    // apply a rule about path components to it.
    let specification =
        "<< /Type /Filespec /FS /URL /F (http://example.invalid/logo.dat) >>".to_owned();
    let outside = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> /F 7 0 R /Length 0",
        b"",
    );
    let source = Conforming {
        resources: "/XObject << /Fm0 6 0 R >>".to_owned(),
        objects: vec![String::from_utf8(outside).expect("ascii"), specification],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "nobody resolved anything");
    let named = &conversion(&report).external_data;
    assert_eq!(named.len(), 1, "one stream keeps its data elsewhere");
    assert_eq!(
        named[0].data,
        pdf_archive_convert::ExternalData::AtUrl("http://example.invalid/logo.dat".to_owned()),
        "the report says it is a URL, not a name beside the document"
    );
}

// ---------------------------------------------------------------------------------------------
// Departures — `doc/rfc/0007` section 4.7, the owner's XML-attachment case (`A60`).
//
// A PDF/A-2b document is conforming in every respect but one: it carries an XML embedded file,
// which ISO 19005-2 section 6.8 forbids because that file is not itself a part of ISO 19005. No
// target expresses *PDF/A-2's discipline plus exactly XML* — part 3 is not bought and 4f admits
// any file — so a departure is the only route, and it is what ZUGFeRD and Factur-X need.
// ---------------------------------------------------------------------------------------------

/// A PDF/A-2b document carrying one embedded file, of the media type and relationship given.
///
/// Built here from the clauses, like every fixture in this file: object 6 is §7.11.3's file
/// specification, object 7 its §7.11.4's embedded file stream. The catalog names the file both in
/// §7.11.4's `/EmbeddedFiles` tree and in §14.13's `/AF` array, so the validator's population — every
/// specification carrying an `/EF` — holds it. The stream is not a PDF, so it conforms to no part of
/// ISO 19005 and the document fails `embedded-files/embedded-file-is-itself-pdfa` and nothing else.
fn a_part_two_document_with_an_attachment(subtype: &str, relationship: &str) -> Vec<u8> {
    let data = b"<invoice/>";
    let filespec = format!(
        "<< /Type /Filespec /F (invoice.dat) /UF (invoice.dat) /AFRelationship /{relationship} \
         /EF << /F 7 0 R >> >>"
    );
    let embedded = stream(
        &format!(
            "/Type /EmbeddedFile /Subtype /{subtype} /Length {}",
            data.len()
        ),
        data,
    );
    Conforming {
        catalog: "/Names << /EmbeddedFiles << /Names [(invoice.dat) 6 0 R] >> >> /AF [6 0 R]"
            .to_owned(),
        objects: vec![filespec, String::from_utf8(embedded).expect("ascii")],
        ..Conforming::part_two()
    }
    .build()
}

/// Converts with one departure, returning the report and the output where one was written.
fn convert_with_departure(
    bytes: &[u8],
    target: Target,
    departures: Vec<pdf_archive_convert::Departure>,
    claim: bool,
) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &ArchivePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            target,
            authorised: Authorisations::default(),
            profile: None,
            press: None,
            substitute_fonts: true,
            supplied_fonts: std::collections::BTreeMap::new(),
            cjk_pack: None,
            lgc_pack: None,
            departures,
            claim_conformance: claim,
            forms: FormAnswers::default(),
            derivations: Vec::new(),
            supplies: Vec::new(),
            preservations: Vec::new(),
            annotation_flags: None,
            stopped: pdf_archive_convert::SiteAnswers::default(),
            resolutions: Vec::new(),
            tool_outputs: ToolOutputs::new(),
            external_data: std::collections::BTreeMap::new(),
            clock: pdf_archive_convert::Clock::System,
            source_modified: None,
            envelope: None,
        },
        &[&Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, output)
}

/// The XML departure the owner asked for, narrowed to XML by media type and relationship.
fn xml_departure() -> pdf_archive_convert::Departure {
    pdf_archive_convert::Departure {
        requirement: "embedded-files/embedded-file-is-itself-pdfa".to_owned(),
        media_types: vec!["application/xml".to_owned(), "text/xml".to_owned()],
        relationships: vec!["Alternative".to_owned()],
        reason: "Factur-X invoices; this archive accepts them".to_owned(),
    }
}

#[test]
fn an_xml_attachment_departs_and_the_output_does_not_claim_pdfa_by_default() {
    // Without the attachment departure the document is refused: ISO 19005-2 section 6.8 forbids a
    // non-conforming embedded file and this converter does not convert one.
    let source = a_part_two_document_with_an_attachment("application#2Fxml", "Alternative");
    let target = Target::Two(Level::B);
    let (refused, _) = convert_with_departure(&source, target, Vec::new(), false);
    assert!(
        !conversion(&refused).proceeds(),
        "with no departure the XML attachment is a refusal"
    );

    // With the departure, `A59`'s default: the file is written, does not conform on purpose, and
    // does not claim to — the identification schema is omitted, so it states no `pdfaid`.
    let (report, output) = convert_with_departure(&source, target, vec![xml_departure()], false);
    let output = output.expect("a departed file is written");
    let conversion = conversion(&report);
    assert_eq!(conversion.departures.len(), 1, "the departure is reported");
    assert!(matches!(
        conversion.departures[0].outcome,
        pdf_archive_convert::DepartureOutcome::Applied { claimed: false }
    ));

    // Re-validated independently: the output fails `embedded-file-is-itself-pdfa` (the departed
    // rule) and the identification requirements the omission costs, and nothing else.
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Fails);
    let failing: BTreeSet<&str> = held.failures().map(|judgement| judgement.id).collect();
    assert!(failing.contains("embedded-files/embedded-file-is-itself-pdfa"));
    for id in &failing {
        assert!(
            *id == "embedded-files/embedded-file-is-itself-pdfa"
                || id.starts_with("metadata/identification-"),
            "the only failures are the departure and the omitted identification, not {id}"
        );
    }
    // The packet states no pdfaid part, so the file does not claim to be PDF/A.
    let packet = document_packet(&output);
    let read = pdf_model::xmp::Xmp::parse(&packet).expect("the packet parses");
    assert_eq!(
        read.text("http://www.aiim.org/pdfa/ns/id/", "part"),
        None,
        "a departed file does not claim to be PDF/A"
    );
    // The departure is recorded in the file's own history (`doc/rfc/0007` section 4.7.3).
    assert!(
        String::from_utf8_lossy(&packet).contains("departs from ISO 19005 on purpose"),
        "the departure is in xmpMM:History"
    );
}

#[test]
fn claim_conformance_keeps_the_pdfa_identification_on_a_departed_file() {
    // `A59`: claiming conformance is a second, separate switch the departure does not imply. The
    // file then states it is PDF/A-2 while failing the embedding rule — a validator fails it either
    // way, and the only difference is that it lied before it failed, which the operator owns.
    let source = a_part_two_document_with_an_attachment("application#2Fxml", "Alternative");
    let target = Target::Two(Level::B);
    let (_report, output) = convert_with_departure(&source, target, vec![xml_departure()], true);
    let output = output.expect("a departed file is written");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Fails, "it still does not conform");
    let failing: BTreeSet<&str> = held.failures().map(|judgement| judgement.id).collect();
    assert_eq!(
        failing.iter().copied().collect::<Vec<_>>(),
        vec!["embedded-files/embedded-file-is-itself-pdfa"],
        "the only failure is the departed rule; the identification is stated"
    );
    let read = pdf_model::xmp::Xmp::parse(&document_packet(&output)).expect("it parses");
    assert_eq!(
        read.text("http://www.aiim.org/pdfa/ns/id/", "part"),
        Some("2"),
        "with --claim-conformance the file claims PDF/A-2 anyway"
    );
}

#[test]
fn the_departure_does_not_cover_a_non_xml_attachment() {
    // *Accept XML and only XML*: a document whose attachment is a text file the predicate does not
    // admit is refused as it would be with no departure at all — the difference between accepting
    // XML attachments and accepting XML and only XML is the whole reason a departure is narrower
    // than any target.
    let source = a_part_two_document_with_an_attachment("text#2Fplain", "Alternative");
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_departure(&source, target, vec![xml_departure()], false);
    assert!(
        output.is_none(),
        "a non-XML attachment is not covered, so no file is written"
    );
    let conversion = conversion(&report);
    assert!(!conversion.proceeds());
    assert!(matches!(
        conversion.departures[0].outcome,
        pdf_archive_convert::DepartureOutcome::LeftInPlace { .. }
    ));
}

// ---------------------------------------------------------------------------------------------
// `doc/rfc/0007`'s configured remedies: `derive` (the owner's `A54` and `A55`) and `supply`
// (`doc/pdf-a-mitigations.md` section 0.2). The request is data, the caller executes it, and a
// recorded result replays it with nothing spawned.
// ---------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------
// ISO 19005-2 sections 6.4.1, 6.4.2 and 6.8, ISO 19005-4 sections 6.4.1, 6.4.2 and 6.9 —
// `doc/adr/1257` and `doc/adr/1258`, the three sites `at-least-a-scan` still named at PDF/A-2b.
// ---------------------------------------------------------------------------------------------

/// A document whose form asks a reader to build its field appearances.
///
/// One widget with a `/DA` and the `/DR` §12.7.4.3 resolves its font through, and that font is
/// embedded because a constructed appearance *uses* it: what this conversion writes into the file
/// is held to the target like everything else, so a fixture naming a face the file does not carry
/// would be testing the font requirement rather than this one. The page draws in `DeviceGray` for
/// the same reason — the construction does too, and the output intent the conversion adds for the
/// page covers both.
fn a_form_asking_for_appearances(field: &str, extra: Vec<String>) -> Vec<u8> {
    let widget = format!(
        "<< /Type /Annot /Subtype /Widget /F 4 /Rect [10 10 190 40] /T (Total) \
         /DA (/F1 12 Tf 0 g) {field} >>"
    );
    let mut objects = vec![
        widget,
        // 556 is what Liberation Sans itself states for a digit — 1139 units of a 2048-unit em
        // is 0.55615 — so the widths this dictionary states are inside the thousandth ISO 19005-4
        // section 6.2.10.5 allows, and the field's value below is digits for that reason.
        "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 48 \
         /LastChar 57 /Widths [556 556 556 556 556 556 556 556 556 556] /FontDescriptor 8 0 R \
         /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        String::new(),
    ];
    // The binary object holding the program is written after every text object, so which number
    // it takes depends on how many the caller added. Computed rather than written down, because
    // a descriptor naming the wrong object is a fixture that tests something else.
    let program = 9_usize.saturating_add(extra.len());
    objects[2] = format!(
        "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
         /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
         /CapHeight 716 /StemV 80 /FontFile2 {program} 0 R >>"
    );
    objects.extend(extra);
    Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] /NeedAppearances true \
                  /DA (/F1 12 Tf 0 g) /DR << /Font << /F1 7 0 R >> >> >>"
            .to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        contents: Some((String::new(), b"0 g 10 100 20 20 re f".to_vec())),
        objects,
        binary_objects: vec![stream(
            &format!("/Length {}", LIBERATION_SANS.len()),
            LIBERATION_SANS,
        )],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn need_appearances_is_cleared_with_the_field_appearances_written_first() {
    // ISO 19005-4 section 6.4.1 requires the flag absent or false, and §12.7.3's Table 224 states
    // what an absent one claims: "A PDF writer shall include this key, with a value of true , if
    // it has not provided appearance streams for all visible widget annotations present in the
    // document." So the construction is what makes the claim true, and the decision is a
    // statement rather than a loss — `doc/adr/1257`.
    let source = a_form_asking_for_appearances("/FT /Tx /V (1234)", Vec::new());
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "forms/need-appearances-absent-or-false"),
        Decision::Stated {
            rewrite: Rewrite::NeedAppearancesCleared,
            ..
        }
    ));
    let output = output.expect("nothing is lost, so it converts with nothing authorised");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form survives");
    assert_eq!(
        form.get("NeedAppearances"),
        None,
        "the flag asking a reader to build them is gone"
    );
    let widgets = pdf_model::view::widgets_by_field_name(&document);
    let widget = widgets["Total"][0];
    let widget = document.get(widget).as_dict().cloned().expect("the widget");
    let normal = document.get_key(&widget, "AP");
    let normal = normal.as_dict().expect("an appearance dictionary");
    assert!(
        document.get_key(normal, "N").as_stream().is_some(),
        "and the widget now names the stream that makes the claim true"
    );
    assert_eq!(
        conversion(&report)
            .appearances
            .iter()
            .filter(|written| written.subtype == "Widget")
            .count(),
        1,
        "A21's condition: every appearance this program constructed is named in the report"
    );
}

#[test]
fn a_widget_whose_appearance_cannot_be_built_keeps_the_flag_and_is_named() {
    // §12.7.5.2.3 makes a check box's `/N` a subdictionary of one appearance per state, which its
    // `/V` selects among, and a file stating none says nothing about what those states look like.
    // Clearing the flag would then leave the file claiming appearances nobody provided, so the
    // requirement keeps its refusal and the report names the field.
    let source = a_form_asking_for_appearances("/FT /Btn /V /Off", Vec::new());
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "forms/need-appearances-absent-or-false"),
        Decision::Refused(Because::TheFence(_))
    ));
    assert!(output.is_none(), "so no file is written");
    assert_eq!(
        conversion(&report).unconstructed,
        vec!["Total".to_owned()],
        "and the field is named, by the name §12.7.4.2 gives it"
    );
}

#[test]
fn a_check_box_the_window_draws_nothing_for_is_written_drawing_nothing_where_the_loss_is_granted() {
    // `checkbox_no_appearance`'s shape: a check box stating its on state `/Yes` by `/AS` and
    // `/V`, no `/AP` and no `/MK` caption, which the window draws as nothing (ADR 3340). Where
    // `field-appearances` is granted — a field its producer never wrote an appearance for left
    // blank in the archive — each state the file and §12.7.5.2.3 name is written drawing nothing,
    // and the flag can go because every visible widget then has an appearance.
    let source = a_form_asking_for_appearances("/FT /Btn /V /Yes /AS /Yes", Vec::new());
    let granted = Authorisations {
        field_appearances: true,
        ..Authorisations::default()
    };
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, granted);
    assert!(matches!(
        decision(&report, "annotations/appearance-dictionary-present-from-base-standard"),
        Decision::Authorised { losses, .. } if losses.contains(Loss::FieldAppearances)
    ));
    let output = output.expect("it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let widgets = pdf_model::view::widgets_by_field_name(&document);
    let widget = document
        .get(widgets["Total"][0])
        .as_dict()
        .cloned()
        .expect("the widget");
    let appearance = document.get_key(&widget, "AP");
    let normal = document.get_key(appearance.as_dict().expect("an /AP"), "N");
    let normal = normal.as_dict().expect("a subdictionary of states");
    let mut states: Vec<Vec<u8>> = normal
        .iter()
        .map(|(name, _)| name.as_bytes().to_vec())
        .collect();
    states.sort();
    assert_eq!(
        states,
        vec![b"Off".to_vec(), b"Yes".to_vec()],
        "the file's states and no other"
    );
    for (_, state) in normal.iter() {
        let stream = document.resolve(state);
        let stream = stream.as_stream().expect("each state is a stream");
        assert!(
            document
                .decoded_stream_data(stream)
                .expect("its bytes")
                .is_empty(),
            "and each draws nothing, as the window drew it"
        );
    }
    let written = &conversion(&report).appearances;
    assert!(
        written
            .iter()
            .any(|written| written.blank_states == vec!["Yes".to_owned(), "Off".to_owned()]),
        "and the report names the states written blank: {written:?}"
    );
    // Not granted, the check box keeps its refusal, by the flag's sentence (`doc/adr/1257`).
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none());
    assert_eq!(conversion(&report).unconstructed, vec!["Total".to_owned()]);
}

#[test]
fn a_stored_appearance_without_a_value_region_keeps_its_marks_beside_the_value() {
    // Under the flag a reader lays the value out inside the stream's `/Tx` marked content
    // (§12.7.4.3), and a stream with no such region is given one after the producer's marks: the
    // archive shows what the window shows, and every mark the producer drew stays (ADR 9773).
    let appearance = "<< /Type /XObject /Subtype /Form /BBox [0 0 180 30] /Length 5 >>\n\
                      stream\n0.5 g\nendstream"
        .to_owned();
    let source =
        a_form_asking_for_appearances("/FT /Tx /V (kept) /AP << /N 9 0 R >>", vec![appearance]);
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, "forms/need-appearances-absent-or-false"),
        Decision::Stated { .. }
    ));
    let output = output.expect("it converts");
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let widgets = pdf_model::view::widgets_by_field_name(&document);
    let widget = document
        .get(widgets["Total"][0])
        .as_dict()
        .cloned()
        .expect("the widget");
    let normal = document.get_key(&widget, "AP");
    let normal = document.get_key(normal.as_dict().expect("an /AP"), "N");
    let normal = normal.as_stream().expect("the producer's stream");
    let shown = document
        .decoded_stream_data(normal)
        .expect("its bytes")
        .to_vec();
    assert!(shown.starts_with(b"0.5 g"), "the producer's marks stay");
    assert!(
        shown.windows(6).any(|window| window == b"(kept)"),
        "the value is shown"
    );
    assert_eq!(
        conversion(&report).appearances.len(),
        1,
        "and the report names the appearance written"
    );
}

#[test]
fn a_static_xfa_form_loses_its_packet_and_keeps_its_fields() {
    // ISO 19005-4 section 6.4.2 forbids the key, and ISO 32000-2 Annex K is what makes the removal
    // something other than deleting the form: "The other entries in the interactive form
    // dictionary shall be consistent with the information in the XFA resource." So the AcroForm
    // is the form, and what goes is the behaviour the template carried — `doc/adr/1257`.
    let xfa = stream(
        "/Length 39",
        b"<xdp:xdp xmlns:xdp=\"x\"></xdp:xdp>\n\n\n\n\n",
    );
    let field = "<< /FT /Tx /T (Total) /V (7) >>".to_owned();
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] /XFA 7 0 R >>".to_owned(),
        objects: vec![field, String::from_utf8(xfa).expect("ascii")],
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::XfaForm),
            rewrite: Rewrite::XfaRemoved,
        },
        "the template's calculations and validations go, so somebody has to say so"
    );
    assert!(output.is_none());

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::XfaForm);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert_eq!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Authorised {
            losses: Losses::one(Loss::XfaForm),
            rewrite: Rewrite::XfaRemoved,
        }
    );
    let output = output.expect("authorised, so it converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form is still there");
    assert_eq!(form.get("XFA"), None, "the resource is gone");
    assert!(
        document.get_key(form, "Fields").as_array().is_some(),
        "and the fields Annex K required it to agree with are not"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one end-to-end preservation fixture and its byte/association controls"
)]
fn an_xfa_resource_written_as_packets_is_kept_as_one_file_where_the_target_holds_one() {
    // `doc/pdf-a-mitigations.md` section 7's addition: the XFA resource is XML, so a target that
    // holds a file of any type can keep it as one rather than losing the form's definition
    // (`doc/adr/1270`). Annex K says what the array form is — "[a] packet is a pair of a string
    // and stream. The string contains the name of the XML element and the stream contains the
    // complete text of this XML element" — so the resource is the streams end to end, the first
    // opening the document element and the last closing it. That is the shape Annex K's own
    // EXAMPLE 1 prints, and the one this fixture is built from.
    let open = stream("/Length 32", b"<xdp:xdp xmlns:xdp=\"http://x/\">\n");
    let template = stream("/Length 30", b"<template xmlns=\"http://t/\"/>\n");
    let close = stream("/Length 11", b"</xdp:xdp>\n");
    let field = "<< /FT /Tx /T (Total) /V (7) >>".to_owned();
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] \
                  /XFA [(xdp:xdp) 7 0 R (template) 8 0 R (/xdp:xdp) 9 0 R] >>"
            .to_owned(),
        objects: vec![
            field,
            String::from_utf8(open).expect("ascii"),
            String::from_utf8(template).expect("ascii"),
            String::from_utf8(close).expect("ascii"),
        ],
        // Table 45 requires the associated file's stream to carry the document's own date.
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::E);
    let config = "[site.\"forms/no-xfa-key\"]\nremedy = \"preserve\"\nkeep-xfa = \"attach\"\n";
    let plan = plan_from(config, target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::XfaRemoved,
            warns: pdf_archive_convert::PRESERVED_AS_AN_ATTACHMENT,
        },
        "the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
    let catalog = document.catalog().expect("a catalog");
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict().expect("the form is still there");
    assert_eq!(
        form.get("XFA"),
        None,
        "the resource is out of the dictionary"
    );

    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the name dictionary");
    let tree = document.get_key(names, "EmbeddedFiles");
    let tree = tree.as_dict().expect("the EmbeddedFiles tree");
    let entries = document.get_key(tree, "Names");
    let entries = entries.as_array().expect("one Names node");
    let specification = document.resolve(entries.get(1).expect("the value"));
    let specification = specification.as_dict().expect("a file specification");
    let files = document.get_key(specification, "EF");
    let files = files.as_dict().expect("Table 43's EF");
    let embedded = document.get_key(files, "F");
    let embedded = embedded
        .as_stream()
        .expect("§7.11.4's embedded file stream");
    let bytes = document
        .decoded_stream_data(embedded)
        .expect("the attachment decodes");
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        "<xdp:xdp xmlns:xdp=\"http://x/\">\n<template xmlns=\"http://t/\"/>\n</xdp:xdp>\n",
        "the packets end to end, in the order the array states them"
    );
    assert_eq!(
        document
            .get_key(&embedded.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"application/octet-stream".to_vec()),
        "§14.13.2's own value for a media type the writer does not know"
    );

    assert_eq!(
        document
            .get_key(specification, "AFRelationship")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Source".to_vec()),
        "the original XFA resource is the source of the associated content"
    );
    let params = document.get_key(&embedded.dict, "Params");
    let params = params.as_dict().expect("Table 45's Params");
    assert_eq!(
        stated_date(&document, params, "ModDate"),
        pdf_syntax::Date::parse("D:20260101000000Z"),
        "the associated-file modification date comes from the source PDF's Info /ModDate"
    );
    let associated = document.get_key(&catalog, "AF");
    let associated = associated.as_array().expect("catalog /AF");
    assert_eq!(
        associated.len(),
        1,
        "the document has one attached XFA resource"
    );
    let associated_spec = document.resolve(associated.first().expect("the association"));
    assert_eq!(
        associated_spec.as_dict(),
        Some(specification),
        "catalog /AF names the same file specification as EmbeddedFiles"
    );

    let attached = &conversion(&report).attached;
    assert_eq!(attached.len(), 1, "one file attached: {attached:?}");
    assert_eq!(
        attached.first().expect("the attachment").site,
        "forms/no-xfa-key"
    );
}

#[test]
fn an_xfa_resource_kept_from_a_source_already_claiming_its_target_is_named_in_its_history() {
    // The fixture claims part 4's `E` flavour and fails only the XFA row, so no requirement asks
    // for the rewrite that writes the packet; the file kept as an attachment is named in the
    // file's own history as in the report (`doc/adr/1270`, ADR 8701). The attachment needs the
    // document's own modification date, and section 6.1.3 keeps `/Info` only beside a
    // `/PieceInfo`, so the catalog states one carrying the same date.
    let data = b"<xdp:xdp xmlns:xdp=\"http://x/\"/>\n";
    let xfa = stream(&format!("/Length {}", data.len()), data);
    let field = "<< /FT /Tx /T (Total) /V (7) >>".to_owned();
    let target = Target::Four(Flavour::E);
    let packet = identification(target).replace(
        "<pdfaid:rev>2020</pdfaid:rev>",
        "<pdfaid:rev>2020</pdfaid:rev>\n<pdfaid:conformance>E</pdfaid:conformance>",
    );
    let source = Conforming {
        target,
        catalog: "/AcroForm << /Fields [6 0 R] /XFA 7 0 R >> \
                  /PieceInfo << /Acme << /LastModified (D:20260101000000Z) /Private (kept) >> >>"
            .to_owned(),
        objects: vec![field, String::from_utf8(xfa).expect("ascii")],
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        metadata: Packet::Stated(packet),
        ..Conforming::default()
    }
    .build();
    let config = "[site.\"forms/no-xfa-key\"]\nremedy = \"preserve\"\nkeep-xfa = \"attach\"\n";
    let (report, output) = convert_with_plan(&source, &plan_from(config, target));
    let failing: Vec<&str> = conversion(&report)
        .decided
        .iter()
        .map(|decided| decided.requirement)
        .collect();
    assert_eq!(
        failing,
        ["forms/no-xfa-key"],
        "the source fails only the XFA row"
    );
    let attached = &conversion(&report).attached;
    assert_eq!(attached.len(), 1, "the resource is kept: {attached:?}");
    let output = output.expect("the preservation converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    let name = &attached.first().expect("the attachment").name;
    assert!(
        packet.contains(pdf_archive_convert::PRESERVED_AS_AN_ATTACHMENT)
            && packet.contains(name.as_str()),
        "the history names the file kept and where it was filed\n{packet}"
    );
}

#[test]
fn a_dynamic_xfa_form_is_refused_until_the_configuration_says_otherwise() {
    // §7.7.2's Table 29 makes `/NeedsRendering` the claim that "the document shall be regenerated
    // when the document is first opened", so the pages in the file are not what a reader of this
    // form shows and the AcroForm left behind is not the document. `dynamic = "stop"` is the
    // default and `doc/adr/1257` is the predicate.
    let xfa = stream(
        "/Length 39",
        b"<xdp:xdp xmlns:xdp=\"x\"></xdp:xdp>\n\n\n\n\n",
    );
    let field = "<< /FT /Tx /T (Total) /V (7) >>".to_owned();
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] /XFA 7 0 R >> /NeedsRendering true".to_owned(),
        objects: vec![field, String::from_utf8(xfa).expect("ascii")],
        ..Conforming::default()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::XfaForm);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(matches!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Refused(Because::Declined(_)),
    ));
    assert!(output.is_none(), "the document's own claim stops it");

    let mut plan = plan_from(
        "[site.\"forms/no-xfa-key\"]\nremedy = \"discard\"\ndynamic = \"discard\"\n",
        Target::Four(Flavour::Plain),
    );
    plan.forms.remove_dynamic_xfa = true;
    plan.authorised.authorise(Loss::XfaForm);
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Authorised {
            losses: Losses::one(Loss::XfaForm),
            rewrite: Rewrite::XfaRemoved,
        },
        "and the operator's own answer is what lets it through"
    );
    let output = output.expect("it converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn an_embedded_file_the_target_does_not_admit_is_taken_out_of_the_document() {
    // ISO 19005-4 section 6.9 requires every embedded file of a plain PDF/A-4 file to conform to a
    // part of ISO 19005, and states nowhere to put one that does not. §7.7.4's Table 31 is why
    // both entries go rather than one: "All File Specification dictionaries referenced from this
    // name tree shall contain an EF key whose value is a dictionary which contains either an F or
    // UF key whose value is an embedded file stream." `doc/adr/1258`.
    let source = a_part_four_document_with_an_attachment(Some("text#2Fcsv"));
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(
            &report,
            "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile"
        ),
        Decision::Unauthorised {
            losses: Losses::one(Loss::EmbeddedFile),
            rewrite: Rewrite::EmbeddedFileRemoved,
        }
    );
    assert!(output.is_none());

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::EmbeddedFile);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert_eq!(
        conversion(&report).removed_files,
        vec!["rows.csv".to_owned()],
        "and the report names the file that went, because nothing in the output will"
    );
    let output = output.expect("authorised, so it converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    assert_eq!(catalog.get("AF"), None, "the association goes with it");
    let names = document.get_key(&catalog, "Names");
    let tree = document.get_key(names.as_dict().expect("a name dictionary"), "EmbeddedFiles");
    let leaves = document.get_key(tree.as_dict().expect("a name tree"), "Names");
    assert_eq!(
        leaves.as_array().expect("its leaves").len(),
        0,
        "and the name tree no longer maps a name to a specification with no file under it"
    );
}

/// Applies an archive plan, answering the report and the output where one was written.
fn convert_with_plan(bytes: &[u8], plan: &ArchivePlan) -> (Converted, Option<Vec<u8>>) {
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan.clone(),
        &[&Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, output)
}

#[test]
fn a_configured_derive_asks_the_caller_for_the_tool_rather_than_running_it() {
    // `doc/questions/A54`: `apply` returns a request — the program, the args, the input, the
    // expected type and the bounds — and never spawns. So a first pass writes nothing and the
    // requirement is refused for that pass with the fifth kind of *no*.
    let scratch = ScratchDir::new("quorra-remedy-asks");
    let script = a_stand_in_converter(&scratch, b"unused");
    let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
    let target = Target::Four(Flavour::Plain);
    let plan = plan_from(&a_derive_configuration(site, &script), target);
    let source = a_part_four_document_with_an_attachment(Some("text#2Fcsv"));
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        output.is_none(),
        "nothing is written before the tool has run"
    );
    assert_eq!(
        report.report.requested.len(),
        1,
        "one attachment, one invocation"
    );
    let request = &report.report.requested[0];
    assert_eq!(request.site, site);
    assert_eq!(request.program, std::path::PathBuf::from("/bin/sh"));
    assert_eq!(request.expects, "application/pdf");
    assert_eq!(
        &*request.input, b"name,amount\ninvoice,1\n",
        "the document's bytes travel in the request, never in the arguments"
    );
    assert!(
        request
            .args
            .iter()
            .all(|argument| !argument.contains("rows.csv")),
        "nothing document-derived reaches args — doc/rfc/0007 section 4.1: {:?}",
        request.args
    );
    assert!(
        matches!(
            decision(&report, site),
            Decision::Refused(Because::AwaitingTool(_))
        ),
        "and the requirement is refused for this pass by name"
    );
}

#[test]
fn a_configured_derive_runs_end_to_end_and_the_attachment_becomes_what_the_tool_made() {
    // The whole of `doc/questions/A54` in one test: `apply` asks, the shared executor runs, the
    // second pass writes the file. `quorra-transform archive` does exactly this loop, which is why
    // the owner's "a normal user would expect it just to happen" is true of one command.
    let scratch = ScratchDir::new("quorra-remedy-end-to-end");
    let derived = Conforming::default().build();
    let script = a_stand_in_converter(&scratch, &derived);
    let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
    let target = Target::Four(Flavour::Plain);
    let mut plan = plan_from(&a_derive_configuration(site, &script), target);
    let source = a_part_four_document_with_an_attachment(Some("text#2Fcsv"));

    let (first, _) = convert_with_plan(&source, &plan);
    for request in &first.report.requested {
        let result = pdf_transform::executor::execute(request).expect("the executor runs it");
        assert_eq!(
            result.outcome,
            pdf_transform::tool::ToolOutcome::Produced,
            "the stand-in produced its result: {}",
            result.stderr
        );
        plan.tool_outputs.insert(result);
    }
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(report.report.requested.is_empty(), "nothing is left to run");
    let decided = decision(&report, site);
    let Decision::Configured {
        kind,
        rewrite,
        warns,
    } = decided
    else {
        panic!("the operator's configuration answered it: {decided:?}");
    };
    assert_eq!(kind, pdf_archive_convert::RemedyKind::Derive);
    assert_eq!(rewrite, Rewrite::DerivedEmbeddedFile);
    // `A55` asks for the sentence in those words, per document.
    assert_eq!(warns, "this is derived, not original");

    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    let conversion = &report.conversion;
    assert_eq!(conversion.derived.len(), 1);
    let row = &conversion.derived[0];
    assert_eq!(row.attachment, "rows.csv");
    assert_eq!(row.tool, "stand-in");
    assert_eq!(row.outcome, pdf_archive_convert::DerivedOutcome::Attached);
    assert_eq!(
        row.digest.len(),
        64,
        "the digest doc/rfc/0007 section 4.4 asks for"
    );
    assert!(
        conversion
            .render()
            .contains("this is derived, not original"),
        "and the rendered report says it in the owner's words"
    );

    // The attachment in the archive is the tool's bytes, and the stream says what they are.
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let embedded = held
        .xref()
        .object_numbers()
        .filter_map(|number| held.get(ObjectId::new(number, 0)).as_stream().cloned())
        .find(|stream| {
            held.get_key(&stream.dict, "Type")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"EmbeddedFile")
        })
        .expect("the embedded file stream");
    assert_eq!(
        held.get_key(&embedded.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"application/pdf".to_vec()),
        "the Subtype states what the tool promised"
    );
    assert_eq!(
        held.decoded_stream_data(&embedded)
            .map(|bytes| bytes.to_vec()),
        Some(derived.clone()),
        "and the bytes are the tool's, byte for byte"
    );
    // §7.11.4.1's Table 45 makes `/Params` `/Size` the uncompressed file's size, and the file is
    // not the one it described.
    let params = held.get_key(&embedded.dict, "Params");
    let params = params.as_dict().expect("the params dictionary");
    assert_eq!(
        held.get_key(params, "Size").as_integer(),
        Some(i64::try_from(derived.len()).expect("a size")),
    );
    // `A55`'s fourth term: the *archive* carries the fact that part of it is derived.
    let packet = the_packet_of(&held);
    assert!(
        packet.contains("this is derived, not original"),
        "the file's own xmpMM:History records it: {packet}"
    );
    assert!(packet.contains("stand-in"), "naming the tool that made it");
}

#[test]
fn a_replayed_tool_output_converts_to_the_same_bytes() {
    // **RFC 0002 section 9, narrowed as `doc/rfc/0007` section 4.4 proposed and `A54` settled.**
    // A request and its result are data, so a conversion handed a recorded tool output is a pure
    // function of its inputs — no process is created here at all. The instant ISO 19005-2 section
    // 6.6.6 asks the recorded action for is the one input that is not data, so the plan states it
    // (ADR 2306); `the_same_input_twice_produces_identical_bytes` is where the flagless claim is
    // made over a document that records nothing.
    let scratch = ScratchDir::new("quorra-remedy-replay");
    let derived = Conforming::default().build();
    let script = a_stand_in_converter(&scratch, &derived);
    let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
    let target = Target::Four(Flavour::Plain);
    let mut plan = plan_from(&a_derive_configuration(site, &script), target);
    let source = a_part_four_document_with_an_attachment(Some("text#2Fcsv"));

    // The recording, made once. Nothing below runs a program.
    let (first, _) = convert_with_plan(&source, &plan);
    let request = first.report.requested.first().expect("one request").clone();
    let recorded = pdf_transform::executor::execute(&request).expect("the recording is made");
    drop(scratch);
    plan.tool_outputs.insert(recorded);
    plan.clock = a_stated_instant();

    let (_, one) = convert_with_plan(&source, &plan);
    let (_, two) = convert_with_plan(&source, &plan);
    let one = one.expect("the replay converts with no program on the machine");
    let two = two.expect("and again");
    // §14.4's identifier digests every byte before it, the instant's included, so a replay a second
    // later differed there and in `stEvt:when` alone; with the instant stated it differs nowhere.
    assert!(
        one == two,
        "the same recorded output converts to the same bytes"
    );
    assert!(
        String::from_utf8_lossy(&one).contains(A_STATED_INSTANT_WRITTEN),
        "and the action is recorded at the instant the plan stated"
    );
}

/// An instant a test states, so that a conversion recording an action is a function of its
/// inputs alone (ADR 2306).
fn a_stated_instant() -> pdf_archive_convert::Clock {
    pdf_archive_convert::Clock::At(
        std::time::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(1_700_000_000))
            .expect("an instant in 2023 is one this machine's clock represents"),
    )
}

/// [`a_stated_instant`] as ISO 19005-2 section 6.6.6's `stEvt:when` writes it.
const A_STATED_INSTANT_WRITTEN: &str = "<stEvt:when>2023-11-14T22:13:20Z</stEvt:when>";

#[test]
fn a_conversion_is_the_same_bytes_under_two_hasher_seeds() {
    // RFC 0002 section 9's "the same inputs produce the same bytes", asked where an order could
    // leak in: std's `RandomState` draws its keys once per thread, so two conversions on two fresh
    // threads iterate any `HashMap` on their path in two orders. The fixture takes the path a
    // build-dependent cut was suspected on (ADR 2306) — more places outside their schema than the
    // validator's findings keep, so the cut walks every packet (ADR 2295) — and records the
    // removal, so the stated instant and §14.4's identifier are in the comparison too. Forty
    // metadata streams each state one of the XMP basic schema's three dates as a sentence, so the
    // removal's record names properties an order would show in.
    let packets: Vec<String> = (0..40)
        .map(|n| {
            let date = ["CreateDate", "ModifyDate", "MetadataDate"][n % 3];
            let packet = format!(
                "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
                 <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
                 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
                 <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n\
                 <xmp:{date}>the {n}th day we shipped it</xmp:{date}>\n\
                 </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
            );
            let dict = format!("/Type /Metadata /Subtype /XML /Length {}", packet.len());
            String::from_utf8_lossy(&stream(&dict, packet.as_bytes())).into_owned()
        })
        .collect();
    let source = Conforming {
        objects: packets,
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let mut plan = plan_from("", target);
    plan.authorised = Authorisations {
        metadata_property: true,
        ..Authorisations::default()
    };
    plan.clock = a_stated_instant();
    let on_a_fresh_thread = || {
        let (source, plan) = (source.clone(), plan.clone());
        std::thread::spawn(move || convert_with_plan(&source, &plan))
            .join()
            .expect("the conversion's thread ends")
    };
    let (report, one) = on_a_fresh_thread();
    let (_, two) = on_a_fresh_thread();
    assert_eq!(
        conversion(&report).removed.len(),
        40,
        "every misused property went, one in each packet"
    );
    let one = one.expect("authorised, so it converts");
    // Compared without printing either: a difference is a whole file of bytes on the terminal.
    assert!(
        two.as_ref() == Some(&one),
        "the same document converted under two seeds"
    );
    assert!(
        String::from_utf8_lossy(&one).contains(A_STATED_INSTANT_WRITTEN),
        "and the removal is recorded at the stated instant"
    );
}

/// One document's XMP packet as text, for a test reading what the conversion recorded.
fn the_packet_of(held: &Document) -> String {
    let catalog = held.catalog().expect("a catalog");
    let metadata = held.get_key(&catalog, "Metadata");
    let metadata = metadata.as_stream().expect("a metadata stream");
    let bytes = held.decoded_stream_data(metadata).expect("the packet");
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn a_supplied_media_type_is_written_on_the_operators_authority_and_said_to_be() {
    // ISO 19005-4 section 6.9, by way of §14.13.2, asks an associated file's stream for a
    // `/Subtype` that is a MIME media type, and nothing in a file specification states one — an
    // extension is a convention rather than a declaration. `doc/pdf-a-mitigations.md` section 0.2's
    // `supply` is the operator saying what their own attachments are, which outranks §14.13.2's
    // value for a type nobody stated, and section 5b.1's obligation is that the report and the
    // file both record that the value is theirs.
    let target = Target::Four(Flavour::F);
    let text = "[site.\"embedded-files/associated-file-media-type\"]\nremedy = \"supply\"\n\
                media-types = { \".csv\" = \"text/csv\" }\nunlisted = \"stop\"\n";
    let plan = plan_from(text, target);
    let source = a_part_four_document_with_an_attachment(None);
    let (report, output) = convert_with_plan(&source, &plan);
    let decided = decision(&report, "embedded-files/associated-file-media-type");
    let Decision::Configured {
        kind,
        rewrite,
        warns,
    } = decided
    else {
        panic!("the operator's configuration answered it: {decided:?}");
    };
    assert_eq!(kind, pdf_archive_convert::RemedyKind::Supply);
    assert_eq!(rewrite, Rewrite::SuppliedMediaType);
    assert_eq!(warns, "this value is the operator's, not the document's");

    let output = output.expect("the document converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let conversion = &report.conversion;
    assert_eq!(conversion.supplied.len(), 1);
    assert_eq!(conversion.supplied[0].value, "text/csv");
    assert_eq!(conversion.supplied[0].subject, "rows.csv");

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let packet = the_packet_of(&held);
    assert!(
        packet.contains("stated by the converting operator's configuration"),
        "the file records whose value it is: {packet}"
    );
}

#[test]
fn a_supplied_table_that_does_not_name_the_extension_leaves_the_requirement_refused() {
    // `unlisted = "stop"`: an attachment the operator's own table does not name is one nobody has
    // stated a fact about, and guessing its type from the extension is the act `supply` exists to
    // avoid. So the requirement keeps its refusal rather than being answered with a guess.
    let target = Target::Four(Flavour::F);
    let text = "[site.\"embedded-files/associated-file-media-type\"]\nremedy = \"supply\"\n\
                media-types = { \".xml\" = \"application/xml\" }\n";
    let plan = plan_from(text, target);
    let source = a_part_four_document_with_an_attachment(None);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    assert!(
        matches!(
            decision(&report, "embedded-files/associated-file-media-type"),
            Decision::Refused(_)
        ),
        "and the requirement keeps the sentence it carries"
    );
}

#[test]
fn an_associated_file_stating_no_media_type_states_the_one_the_clause_names_for_an_unknown_type() {
    // ISO 32000-2 §14.13.2: "If the MIME type is not known, the value " application/octet-stream "
    // shall be used." This converter does not read an attachment to learn its type, so with no
    // configuration that value answers ISO 19005-4 section 6.9, losing nothing (ADR 3357).
    let target = Target::Four(Flavour::F);
    let source = a_part_four_document_with_an_attachment(None);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "embedded-files/associated-file-media-type"),
        Decision::Mechanical(Rewrite::AssociatedFileMediaType)
    );
    let output = output.expect("the document converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = held.catalog().expect("a catalog");
    let associated = held.get_key(&catalog, "AF");
    let specification = held.resolve(&associated.as_array().expect("the AF array")[0]);
    let files = held.get_key(specification.as_dict().expect("a specification"), "EF");
    let stream = held.get_key(files.as_dict().expect("its EF"), "F");
    let stream = stream.as_stream().expect("the embedded file stream");
    assert_eq!(
        held.get_key(&stream.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"application/octet-stream".to_vec())
    );
}

#[test]
fn an_associated_file_stating_a_subtype_that_is_no_media_type_keeps_the_requirement_refused() {
    // The producer wrote something there, and §14.13.2's value is for a type nobody stated:
    // writing it over `/Subtype /csv` would decide that what the producer wrote meant nothing.
    let target = Target::Four(Flavour::F);
    let source = a_part_four_document_with_an_attachment(Some("csv"));
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "no file is written");
    assert!(
        matches!(
            decision(&report, "embedded-files/associated-file-media-type"),
            Decision::Refused(Because::NotBuiltYet(why))
                if why.contains("meant nothing")
        ),
        "{:?}",
        decision(&report, "embedded-files/associated-file-media-type")
    );
}

#[test]
fn a_tool_that_fails_leaves_the_requirement_refused_and_the_report_says_what_happened() {
    // `doc/rfc/0007` section 4.1's third exit class, and section 4.2's net: what comes back is not
    // trusted, so a program that could not be run answers nothing and the file is not written.
    let site = "embedded-files/embedded-file-is-itself-pdfa-in-the-plain-profile";
    let target = Target::Four(Flavour::Plain);
    let mut plan = plan_from(
        &a_derive_configuration(
            site,
            std::path::Path::new("/nonexistent/quorra-no-such-tool"),
        ),
        target,
    );
    let source = a_part_four_document_with_an_attachment(Some("text#2Fcsv"));
    let (first, _) = convert_with_plan(&source, &plan);
    for request in &first.report.requested {
        plan.tool_outputs
            .insert(pdf_transform::executor::execute(request).expect("it is attempted"));
    }
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    let conversion = &report.conversion;
    assert!(matches!(
        conversion.derived[0].outcome,
        pdf_archive_convert::DerivedOutcome::Failed(_)
    ));
    assert!(matches!(decision(&report, site), Decision::Refused(_)));
}

/// Every Liberation Sans advance for the codes `/WinAnsiEncoding` gives 32 to 126, in thousandths.
///
/// Read off the shipped program's own `hmtx` at its 2048-unit em and rounded to the em-thousandth
/// §9.2.4's `/Widths` is stated in, so the dictionary and the program agree inside the thousandth
/// ISO 19005-2 section 6.2.11.5 allows — which is what keeps this fixture about the one
/// requirement it is written for.
const LIBERATION_SANS_ADVANCES: &str = "278 278 355 556 556 889 667 191 333 333 389 584 278 333 \
     278 278 556 556 556 556 556 556 556 556 556 556 278 278 584 584 584 556 1015 667 667 722 722 \
     667 611 778 722 278 500 667 556 833 722 778 667 778 722 667 611 722 667 944 667 667 611 278 \
     278 278 469 556 333 556 556 500 556 556 278 556 556 222 222 500 222 833 556 556 556 556 333 \
     500 278 556 500 722 500 500 500 334 260 334 584";

/// A PDF/A-2b document whose packet states a property its own schema does not define, set in a
/// face the document embeds.
///
/// **The document that loses content today.** `xmp:CreateDate` is defined by the XMP basic schema
/// as a date and this packet states a sentence, so ISO 19005-2 section 6.6.2.3.1 rejects it and
/// `doc/pdf-a-conversion-limits.md` section 3.9's only route is removal — the sentence is gone
/// from the archive and nothing in the output says what it was.
///
/// The page paints in `DeviceGray` so that the conversion adds section 6.2.2's output intent, and
/// the font is embedded with a `/ToUnicode` covering every code `/WinAnsiEncoding` gives the
/// printable ASCII range: both are what a preserved page needs of a document and neither is
/// contrived — a file with no output intent and no usable face is refused by name.
fn a_packet_a_predefined_schema_rejects() -> Vec<u8> {
    a_packet_a_predefined_schema_rejects_with(String::new())
}

/// The packet itself: one property a predefined schema defines as a date, holding a sentence.
fn a_packet_a_predefined_schema_rejects_packet() -> String {
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
    packet.push_str("xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ");
    packet.push_str("xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n");
    packet.push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
    packet.push_str("<xmp:CreateDate>the day we shipped it</xmp:CreateDate>\n");
    packet.push_str("<pdf:Producer>Somebody's exporter</pdf:Producer>\n");
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    packet
}

/// The same, with entries of the test's own added to the catalog.
fn a_packet_a_predefined_schema_rejects_with(catalog: String) -> Vec<u8> {
    a_document_carrying(a_packet_a_predefined_schema_rejects_packet(), catalog)
}

/// A one-page document carrying `packet` as its metadata and `catalog`'s entries in its catalog.
///
/// The page is the size people print and the document embeds a face that can be addressed by
/// character, because a `preserve` by appended page needs both: the page takes the size of the
/// document's first, and `doc/adr/1014` has the text set in a typeface the document itself
/// carries.
fn a_document_carrying(packet: String, catalog: String) -> Vec<u8> {
    a_dated_document_carrying(packet, catalog, None)
}

/// [`a_document_carrying`] with `info` as its document information dictionary's entries, for a
/// fixture whose remedy reads the document's own `/ModDate`.
fn a_dated_document_carrying(packet: String, catalog: String, info: Option<String>) -> Vec<u8> {
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         1 beginbfrange\n<20> <7E> <0020>\nendbfrange\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    let built = Conforming {
        metadata: Packet::Stated(packet),
        catalog,
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"0 g BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 \
                 /LastChar 126 /Widths [{LIBERATION_SANS_ADVANCES}] /FontDescriptor 7 0 R \
                 /Encoding /WinAnsiEncoding /ToUnicode 8 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
        ],
        info,
        ..Conforming::part_two()
    }
    .build();
    on_a_page_people_print(built)
}

/// `built` with its one page of the size people print.
fn on_a_page_people_print(built: Vec<u8>) -> Vec<u8> {
    // The builder's page is 200 units square, and an appended page is the size of the document's
    // first — so this fixture states a page of the size people print, and the packet is set on
    // one page rather than five. The rectangle is the same number of bytes as the builder's, so
    // every cross-reference offset in the file still stands, and the substitution is made over
    // the bytes rather than over a string: the file holds a font program, and reading it as text
    // would replace every byte of it that is not UTF-8.
    let mut out = built;
    let was = b"/MediaBox [0 0 200 200]";
    let now = b"/MediaBox [0 0 612 792]";
    let at = out
        .windows(was.len())
        .position(|window| window == was)
        .expect("the builder states one media box");
    out.splice(at..at.saturating_add(was.len()), now.iter().copied());
    out
}

/// A configuration that preserves what the metadata rule would otherwise lose.
fn a_preserve_configuration() -> String {
    "[site.\"metadata/properties-use-known-schemas\"]\nremedy = \"preserve\"\n\
     placement = \"append\"\n"
        .to_owned()
}

/// Every page's decoded content stream, in page order.
fn page_contents(bytes: &[u8]) -> Vec<Vec<u8>> {
    let document =
        Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&document);
    (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("a page");
            let contents = document.get_key(&page.dict, "Contents");
            let stream = contents.as_stream().cloned().expect("a content stream");
            document
                .decoded_stream_data(&stream)
                .expect("the content decodes")
                .to_vec()
        })
        .collect()
}

/// The packet of [`a_packet_a_predefined_schema_rejects`], in a document whose one font states an
/// `@` for a code its program has no glyph for: code `<0000>` is glyph 0 under Identity-H, `.notdef`.
fn a_packet_whose_at_sign_has_no_glyph() -> Vec<u8> {
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
         3 beginbfrange\n<0003> <0022> <0020>\n<0024> <0061> <0041>\n<0000> <0000> <0040>\n\
         endbfrange\nendcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    let packet = a_packet_a_predefined_schema_rejects_packet().replace("shipped it", "shipped @");
    let built = Conforming {
        metadata: Packet::Stated(packet),
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"0 g BT /F1 12 Tf 10 100 Td <0024> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H \
             /DescendantFonts [7 0 R] /ToUnicode 9 0 R >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << \
                 /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /CIDToGIDMap /Identity \
                 /DW 1000 /W [3 [{LIBERATION_SANS_ADVANCES}]] /FontDescriptor 8 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 4 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 10 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
        ],
        ..Conforming::part_two()
    }
    .build();
    on_a_page_people_print(built)
}

/// ISO 19005-2 section 6.2.11.8 forbids a reference to `.notdef`, so a kept page is not set in the
/// document's own font where that font names a character of the text and has no glyph for it. A
/// subset over one of Adobe's maps names thousands of those (`issue5010.pdf`).
#[test]
fn a_kept_page_is_not_set_in_a_font_that_lacks_a_glyph_for_a_character_it_names() {
    let plan = plan_from(&a_preserve_configuration(), Target::Two(Level::B));
    let (report, output) = convert_with_plan(&a_packet_whose_at_sign_has_no_glyph(), &plan);
    let said = conversion(&report).render();
    let output = output.unwrap_or_else(|| panic!("{said}"));
    assert_eq!(page_contents(&output).len(), 2, "{said}");
    assert!(
        said.contains("in a face this document does not carry: Liberation Sans Regular"),
        "{said}"
    );
}

#[test]
fn a_metadata_property_this_target_rejects_is_kept_on_a_page_appended_to_the_document() {
    // `doc/adr/1014`, on the owner's `A58`: a page composed solely of content the document
    // already holds is on the near side of `CLAUDE.md`'s authoring exclusion. This is what that
    // permission buys — ISO 19005-2 section 6.6.2.3.1 takes the property out of the packet either
    // way, and `remedy = "preserve"` puts the packet the producer wrote where a person can still
    // read it, in a typeface the document itself embeds.
    let source = a_packet_a_predefined_schema_rejects();
    let target = Target::Two(Level::B);

    // What happens today, and why the remedy exists: the sentence is removed and the archive
    // holds nothing that says what it was.
    let authorised = Authorisations {
        metadata_property: true,
        ..Authorisations::default()
    };
    let (lost, output) = convert(&source, target, authorised);
    let output = output.expect("the authorised loss converts");
    assert_eq!(
        conversion(&lost).removed.len(),
        1,
        "one property went, and the report is all that is left of it"
    );
    assert_eq!(
        page_contents(&output).len(),
        1,
        "and the document is as long as it was"
    );

    // And what the configuration buys.
    let plan = plan_from(&a_preserve_configuration(), target);
    assert_eq!(
        plan.preservations.len(),
        1,
        "the configuration names one preservation"
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, "metadata/properties-use-known-schemas"),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::PropertyOutsideItsSchema,
            warns: pdf_archive_convert::PRESERVED_AS_A_PAGE,
        },
        "the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");

    // **Proved on the copy rather than promised** (ADR 0982's rule): the output is re-opened
    // and every page this conversion said it appended is read back off it.
    let pages = page_contents(&output);
    assert_eq!(
        pages.len(),
        2,
        "one page was appended: {} pages",
        pages.len()
    );
    let appended = String::from_utf8_lossy(pages.last().expect("the appended page"));
    let mut hex = String::new();
    for byte in "the day we shipped it".bytes() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02X}");
    }
    assert!(
        appended.contains(&hex),
        "the page carries the producer's own sentence, code for code: {appended}"
    );
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and the document that leaves the verb still conforms to the target"
    );

    // The property is gone from the packet all the same — the page is where it survives, not the
    // metadata, because the metadata is what the clause is about.
    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("<xmp:CreateDate>"),
        "the property is out of the packet"
    );

    // `doc/adr/1014` section 5's condition: the report says a page was appended, carrying this,
    // from there, placed so — and the file's own history says the same.
    let preserved = &conversion(&report).preserved;
    assert_eq!(preserved.len(), 1, "one thing preserved: {preserved:?}");
    let row = preserved.first().expect("the preserved packet");
    assert_eq!(row.site, "metadata/properties-use-known-schemas");
    assert_eq!(row.pages, vec![1], "the appended page, zero-based");
    assert!(
        row.subject.contains("XMP metadata packet"),
        "named as the document names it: {}",
        row.subject
    );
    assert!(
        written.contains("kept on a page this conversion composed"),
        "the file's own xmpMM:History carries the fact, not only the report"
    );
}

/// A packet whose XML does not parse: an element closed by another element's tag.
///
/// ISO 19005-2 section 6.6.2.1 and ISO 19005-4 section 6.7.2.1 require a metadata stream's packet
/// to be well-formed, and ISO 16684-1 section 7.1 defines that as well-formed XML. This one is
/// not, so no span in it can be trusted and nothing can be written into it by span.
fn a_packet_that_will_not_parse() -> String {
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n");
    packet.push_str("<pdf:Producer>Somebody's exporter</pdf:Producer>\n");
    packet.push_str("</rdf:Descriptionn>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    packet
}

/// A configuration answering the well-formedness site the way the shipped profiles do.
fn a_fresh_packet_configuration() -> String {
    "[site.\"metadata/xmp-packets-well-formed\"]\nremedy = \"preserve\"\n\
     original = \"page\"\nfresh-packet = true\n"
        .to_owned()
}

#[test]
fn a_packet_this_tree_cannot_read_is_replaced_only_with_authorisation() {
    // ISO 19005-2 section 6.6.2.1 requires every metadata stream's packet to be well-formed.
    // This converter writes into a producer's packet by span, so one it cannot parse has no span
    // to write into: the two routes out are repairing it, which `doc/questions/A48` closes
    // because it is deciding what a malformed packet meant, and replacing it, which throws away
    // everything the producer recorded. The second is a loss and therefore an Ask
    // (`doc/adr/1245`).
    let source = a_document_carrying(a_packet_that_will_not_parse(), String::new());
    let target = Target::Two(Level::B);

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(report.report.exit(false, false), Exit::Refused);
    assert_eq!(
        decision(&report, "metadata/xmp-packets-well-formed"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::MetadataPacket),
            rewrite: Rewrite::FreshMetadataPacket,
        }
    );

    let authorised = Authorisations {
        metadata_packet: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, "metadata/xmp-packets-well-formed"),
        Decision::Authorised {
            losses: Losses::one(Loss::MetadataPacket),
            rewrite: Rewrite::FreshMetadataPacket,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    // The condition on the loss: a replaced packet leaves nothing in the output to notice, so
    // the report names the stream and what its packet broke.
    let replaced = &conversion(&report).replaced_packets;
    assert_eq!(replaced.len(), 1, "one packet went: {replaced:?}");
    let gone = replaced.first().expect("the packet that went");
    assert!(gone.catalogs, "it is the one the catalog states");
    assert!(
        gone.because.contains("well-formed"),
        "and the report says what it broke: {}",
        gone.because
    );

    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("Somebody's exporter"),
        "the producer's packet is not in the output: it stopped being metadata"
    );
    assert!(
        written.contains("<pdfaid:part>2</pdfaid:part>"),
        "and the fresh packet carries the identification schema this target asks for"
    );
}

#[test]
fn keep_everything_keeps_an_unreadable_packet_on_a_page_at_a_part_two_target() {
    // The shipped profile's own rows rather than a test's: at PDF/A-2b the attachment its order
    // prefers is not admitted — ISO 19005-2 section 6.8 holds only PDF/A files — so the row that
    // answers is the page one, and the output has to validate (`doc/adr/1245`).
    let source = a_document_carrying(a_packet_that_will_not_parse(), String::new());
    let target = Target::Two(Level::B);
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Configured { rewrite, .. } =
        decision(&report, "metadata/xmp-packets-well-formed")
    else {
        panic!("the profile's preserve answers the site");
    };
    assert_eq!(rewrite, Rewrite::FreshMetadataPacket);
    let output = output.expect("a fresh packet is written and the original kept");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        conversion(&report)
            .preserved
            .iter()
            .any(|row| row.site == "metadata/xmp-packets-well-formed"),
        "the producer's packet went onto an appended page"
    );
}

#[test]
fn a_packet_this_tree_cannot_read_is_kept_on_a_page_when_the_configuration_asks() {
    // `doc/pdf-a-mitigations.md` section 9's third route, which nobody had written down: write a
    // fresh conforming packet and keep the original. `doc/adr/1014`'s appended page is where the
    // original goes, so what stops being metadata is still in the archive for a person to read.
    let source = a_document_carrying(a_packet_that_will_not_parse(), String::new());
    let target = Target::Two(Level::B);
    let plan = plan_from(&a_fresh_packet_configuration(), target);
    assert_eq!(
        plan.preservations.len(),
        1,
        "the configuration names one preservation"
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, "metadata/xmp-packets-well-formed"),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::FreshMetadataPacket,
            warns: pdf_archive_convert::PRESERVED_AS_A_PAGE,
        },
        "the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");

    // Proved on the copy rather than promised: the output is re-opened and the page this
    // conversion said it appended is read back off it.
    let pages = page_contents(&output);
    assert_eq!(
        pages.len(),
        2,
        "one page was appended: {} pages",
        pages.len()
    );
    let appended = String::from_utf8_lossy(pages.last().expect("the appended page"));
    let mut hex = String::new();
    for byte in "Somebody's exporter".bytes() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02X}");
    }
    assert!(
        appended.contains(&hex),
        "the page carries the producer's own packet, code for code: {appended}"
    );
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and the document that leaves the verb still conforms to the target"
    );

    let preserved = &conversion(&report).preserved;
    assert_eq!(preserved.len(), 1, "one thing preserved: {preserved:?}");
    let row = preserved.first().expect("the preserved packet");
    assert_eq!(row.site, "metadata/xmp-packets-well-formed");
    assert_eq!(row.pages, vec![1], "the appended page, zero-based");
}

/// The date a dictionary's `key` states, parsed, so that two spellings of one date compare equal.
fn stated_date(
    document: &Document,
    dict: &pdf_syntax::Dictionary,
    key: &str,
) -> Option<pdf_syntax::Date> {
    document
        .get_key(dict, key)
        .as_string()
        .and_then(|date| pdf_syntax::Date::parse(&pdf_syntax::text_string(date)))
}

#[test]
fn a_packet_this_tree_cannot_read_is_kept_as_a_file_where_the_target_holds_one() {
    // `doc/rfc/0007` section 4.6.1's other mechanism: ISO 19005-4 section 6.9 requires an
    // embedded file to conform to a part of ISO 19005 and Annex A lifts that for PDF/A-4f, so at
    // that target the producer's own packet stays in the archive as a file (`doc/adr/1270`).
    // The document states its own modification date, which Table 45 requires the associated
    // file's stream to carry (`doc/adr/2820`).
    let source = a_dated_document_carrying(
        a_packet_that_will_not_parse(),
        String::new(),
        Some("/ModDate (D:20260101000000Z)".to_owned()),
    );
    let target = Target::Four(Flavour::F);
    let config = "[site.\"metadata/xmp-packets-well-formed\"]\nremedy = \"preserve\"\n\
         original = \"attach\"\nfresh-packet = true\n";
    let plan = plan_from(config, target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, "metadata/xmp-packets-well-formed"),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::FreshMetadataPacket,
            warns: pdf_archive_convert::PRESERVED_AS_AN_ATTACHMENT,
        },
        "the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and the document that leaves the verb still conforms to the target"
    );
    assert_eq!(
        page_contents(&output).len(),
        1,
        "no page was appended: the attachment is the other mechanism, not a fallback to this one"
    );

    // Proved on the copy: the output is re-opened and the file this conversion said it attached
    // is read back out of §7.7.4's name tree.
    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the name dictionary");
    let tree = document.get_key(names, "EmbeddedFiles");
    let tree = tree.as_dict().expect("the EmbeddedFiles tree");
    let entries = document.get_key(tree, "Names");
    let entries = entries.as_array().expect("one Names node");
    assert_eq!(entries.len(), 2, "one key and one value: {entries:?}");
    let specification = document.resolve(entries.get(1).expect("the value"));
    let specification = specification.as_dict().expect("a file specification");
    // §7.11.3's Table 43, and ISO 19005-4 section 6.9's own two rows over it.
    assert!(specification.get("F").is_some(), "Table 43's F");
    assert!(specification.get("UF").is_some(), "Table 43's UF");
    assert_eq!(
        document
            .get_key(specification, "AFRelationship")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Source".to_vec()),
        "Table 43: Source is what this file specification is"
    );
    let files = document.get_key(specification, "EF");
    let files = files.as_dict().expect("Table 43's EF");
    let embedded = document.get_key(files, "F");
    let embedded = embedded
        .as_stream()
        .expect("§7.11.4's embedded file stream");
    assert_eq!(
        document
            .get_key(&embedded.dict, "Type")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"EmbeddedFile".to_vec()),
        "Table 44's Type"
    );
    let bytes = document
        .decoded_stream_data(embedded)
        .expect("the attachment decodes");
    assert_eq!(
        bytes.as_ref(),
        a_packet_that_will_not_parse().as_bytes(),
        "the producer's own packet, byte for byte"
    );
    let params = document.get_key(&embedded.dict, "Params");
    let params = params.as_dict().expect("Table 45's Params");
    assert_eq!(
        document.get_key(params, "Size").as_integer(),
        Some(i64::try_from(bytes.len()).expect("a length")),
        "Table 45's Size is the size of the uncompressed embedded file"
    );
    // Table 45's ModDate, "required in the case of an embedded file stream used as an associated
    // file", is the document's own.
    assert_eq!(
        stated_date(&document, params, "ModDate"),
        pdf_syntax::Date::parse("D:20260101000000Z"),
        "Table 45's ModDate is the source document's latest modification date"
    );
    // §14.13.2: a file associated with the document as a whole is named in the catalog's AF.
    let associated = document.get_key(&catalog, "AF");
    let associated = associated.as_array().expect("§14.13.2's AF array");
    assert_eq!(associated.len(), 1, "one associated file: {associated:?}");

    let attached = &conversion(&report).attached;
    assert_eq!(attached.len(), 1, "one file attached: {attached:?}");
    let row = attached.first().expect("the attachment");
    assert_eq!(row.site, "metadata/xmp-packets-well-formed");
    assert_eq!(row.relationship, "Source");
    assert!(
        String::from_utf8_lossy(&output).contains(&row.name),
        "and the name the report gives is the name the file is filed under"
    );
}

#[test]
fn keeping_a_packet_as_a_file_is_refused_where_the_target_will_not_hold_one() {
    // ISO 19005-2 section 6.8 requires every embedded file to itself conform to a part of ISO
    // 19005, and an XMP packet is not a PDF — so at a PDF/A-2 target the answer has nowhere to
    // put the bytes, and the configuration is refused with the targets that take it named rather
    // than quietly given the page the operator did not ask for (`doc/adr/1270`).
    let target = Target::Two(Level::B);
    let config = "[site.\"metadata/xmp-packets-well-formed\"]\nremedy = \"preserve\"\n\
         original = \"attach\"\nfresh-packet = true\n";
    let error = pdf_archive_convert::Configuration::read(config, target)
        .expect_err("a target that holds no file unchanged refuses the answer");
    let sentence = error.to_string();
    assert!(
        sentence.contains("PDF/A-4f") && sentence.contains("PDF/A-4e"),
        "and the error names the targets that do hold one: {sentence}"
    );
}

#[test]
fn a_packet_that_is_two_rdf_elements_is_replaced_and_the_other_streams_are_not() {
    // ISO 16684-1 section 7.1 serialises one packet as one `rdf:RDF` element, and ISO 19005-2
    // section 6.6.2.1 is what makes that binding here. A packet stating two parses, so the
    // failure is this row's rather than the well-formedness row's - and the replacement is the
    // same act, because a writer that inserted into one of two `rdf:RDF` elements would be
    // choosing which of them the producer meant.
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    for value in ["the first one", "the second one"] {
        packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
        packet.push_str("<rdf:Description rdf:about=\"\" ");
        packet.push_str("xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n");
        packet.push_str("<pdf:Producer>");
        packet.push_str(value);
        packet.push_str("</pdf:Producer>\n");
        packet.push_str("</rdf:Description>\n</rdf:RDF>\n");
    }
    packet.push_str("</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    let source = a_document_carrying(packet, String::new());
    let target = Target::Two(Level::B);

    let authorised = Authorisations {
        metadata_packet: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, "metadata/xmp-packets-state-one-rdf-element"),
        Decision::Authorised {
            losses: Losses::one(Loss::MetadataPacket),
            rewrite: Rewrite::FreshMetadataPacket,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("the second one"),
        "neither description crosses: the packet was replaced rather than chosen between"
    );
}

/// A packet stating one property in a schema nothing in the file describes.
fn a_packet_using_an_undescribed_schema(extra: &str) -> String {
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
    packet.push_str("xmlns:acme=\"http://acme.example/ns/1.0/\">\n");
    packet.push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
    packet.push_str("<acme:BatchNumber>4417</acme:BatchNumber>\n");
    packet.push_str(extra);
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    packet
}

#[test]
fn a_schema_the_file_describes_nowhere_gains_a_container_this_conversion_wrote() {
    // ISO 19005-2 section 6.6.2.3.2 requires every extension schema a metadata stream uses to be
    // described in that stream or in the catalog's, with section 6.6.2.3.3's container schema.
    // `doc/pdf-a-conversion-limits.md` section 4.2 makes describing them the default: the
    // alternative is deleting the producer's properties, which is worse. Three of the
    // container's required fields are nowhere in any file, so the decision is `Stated` rather
    // than `Mechanical` and the operator is told what went into them (`doc/adr/1245`).
    let source = a_document_carrying(a_packet_using_an_undescribed_schema(""), String::new());
    let target = Target::Two(Level::B);

    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(&report, "metadata/extension-schemas-embedded");
    let Decision::Stated {
        rewrite,
        reinterprets,
    } = decided
    else {
        panic!("described without anything to authorise: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::ExtensionSchemaDescribed);
    assert!(
        reinterprets.contains("no file states"),
        "and the operator is told which fields are the converter's: {reinterprets}"
    );
    let output = output.expect("nothing is lost, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let described = &conversion(&report).described_schemas;
    assert_eq!(described.len(), 1, "one schema described: {described:?}");
    let schema = described.first().expect("the schema described");
    assert_eq!(schema.namespace, "http://acme.example/ns/1.0/");
    assert_eq!(schema.prefix, "acme");
    assert_eq!(
        schema.properties,
        vec![("BatchNumber".to_owned(), "Text".to_owned())],
        "the value type is the form the packet's own serialisation shows, and nothing finer"
    );

    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<pdfaSchema:namespaceURI>http://acme.example/ns/1.0/"),
        "the namespace the container states is the packet's own"
    );
    assert!(
        written.contains("<pdfaProperty:category>external</pdfaProperty:category>"),
        "the category the file does not state is the one that is true of what happened"
    );
    assert!(
        written.contains("4417"),
        "and the producer's property is still in the packet: describing it is what keeps it"
    );
}

#[test]
fn a_schema_the_producers_own_container_leaves_out_is_described_inside_it() {
    // `JPXTestGrey`'s shape: the packet states a container a producer wrote, describing one
    // schema, and uses another it does not describe. A second container would state
    // pdfaExtension:schemas twice, which the XMP data model forbids, so the schema is described
    // by one more item of the producer's own bag (ADR 3339).
    let container = "<pdfaExtension:schemas \
         xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\n<rdf:Bag>\n\
         <rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaSchema:schema>Other</pdfaSchema:schema>\n\
         <pdfaSchema:namespaceURI>http://other.example/ns/</pdfaSchema:namespaceURI>\n\
         <pdfaSchema:prefix>other</pdfaSchema:prefix>\n\
         <pdfaSchema:property><rdf:Seq>\n<rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaProperty:name>Thing</pdfaProperty:name>\n\
         <pdfaProperty:valueType>Text</pdfaProperty:valueType>\n\
         <pdfaProperty:category>external</pdfaProperty:category>\n\
         <pdfaProperty:description>a thing</pdfaProperty:description>\n\
         </rdf:li>\n</rdf:Seq></pdfaSchema:property>\n</rdf:li>\n</rdf:Bag>\n\
         </pdfaExtension:schemas>\n";
    let source = a_document_carrying(
        a_packet_using_an_undescribed_schema(container),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(matches!(
        decision(&report, "metadata/extension-schemas-embedded"),
        Decision::Stated { .. }
    ));
    let output = output.expect("it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let written = String::from_utf8_lossy(&output);
    assert_eq!(
        written.matches("<pdfaExtension:schemas").count(),
        1,
        "one container, the producer's"
    );
    assert!(written.contains("<pdfaSchema:namespaceURI>http://acme.example/ns/1.0/"));
    assert!(
        written.contains("<pdfaSchema:namespaceURI>http://other.example/ns/"),
        "and the producer's own description stays"
    );
}

#[test]
fn a_property_its_schemas_description_leaves_out_is_listed_in_that_description() {
    // ISO 19005-2 sections 6.6.2.3.1 and 6.6.2.3.2: a property is described by its schema's
    // description, and the producer's description of `acme` lists `Grade` and not the
    // `BatchNumber` the packet states. A second description of the same namespace would list it
    // too, and the clause says nothing of how many one namespace may have; the property is
    // appended to the description already there, which is one description under every reading
    // (doc/adr/5942).
    let container = "<pdfaExtension:schemas \
         xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\n<rdf:Bag>\n\
         <rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaSchema:schema>Acme batches</pdfaSchema:schema>\n\
         <pdfaSchema:namespaceURI>http://acme.example/ns/1.0/</pdfaSchema:namespaceURI>\n\
         <pdfaSchema:prefix>acme</pdfaSchema:prefix>\n\
         <pdfaSchema:property><rdf:Seq>\n<rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaProperty:name>Grade</pdfaProperty:name>\n\
         <pdfaProperty:valueType>Text</pdfaProperty:valueType>\n\
         <pdfaProperty:category>external</pdfaProperty:category>\n\
         <pdfaProperty:description>the batch's grade</pdfaProperty:description>\n\
         </rdf:li>\n</rdf:Seq></pdfaSchema:property>\n</rdf:li>\n</rdf:Bag>\n\
         </pdfaExtension:schemas>\n";
    let source = a_document_carrying(
        a_packet_using_an_undescribed_schema(container),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let failed: Vec<&str> = holds(&source, target).failures().map(|f| f.id).collect();
    assert!(
        failed.contains(&"metadata/extension-schemas-embedded"),
        "the unlisted property fails the row: {failed:?}"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(matches!(
        decision(&report, "metadata/extension-schemas-embedded"),
        Decision::Stated { .. }
    ));
    let output = output.expect("it converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("property-merged-into-description.pdf");
        std::fs::write(path, &output).expect("the artifact is written");
    }
    let written = String::from_utf8_lossy(&output);
    assert_eq!(
        written
            .matches("<pdfaSchema:namespaceURI>http://acme.example/ns/1.0/")
            .count(),
        1,
        "one description of the namespace: {written}"
    );
    let grade = written
        .find("<pdfaProperty:name>Grade<")
        .expect("the producer's property");
    let batch = written
        .find("<pdfaProperty:name>BatchNumber<")
        .expect("the unlisted property is listed");
    let seq_ends = written[grade..]
        .find("</rdf:Seq></pdfaSchema:property>")
        .map(|at| grade + at);
    assert!(
        seq_ends.is_some_and(|ends| grade < batch && batch < ends),
        "after the producer's own item, in the same sequence: {written}"
    );
}

#[test]
fn a_property_whose_value_type_the_packet_does_not_show_stops_the_run_unless_the_operator_said() {
    // `doc/pdf-a-mitigations.md`'s undeterminable case: a structured value needs a custom value
    // type, and ISO 19005-2 section 6.6.2.3.3's Table 5 gives one type one namespace, so a
    // structure whose fields are stated in two has none the converter can name (ADR 7030). So the
    // default is to stop, and the operator's `undeterminable = "discard"` is what drops the
    // property and describes the rest.
    let structured = "<acme:Batch rdf:parseType=\"Resource\">\n\
         <acme:when>yesterday</acme:when>\n\
         <other:who xmlns:other=\"http://example.com/other/\">someone</other:who>\n\
         </acme:Batch>\n";
    let source = a_document_carrying(
        a_packet_using_an_undescribed_schema(structured),
        String::new(),
    );
    let target = Target::Two(Level::B);

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "nothing is written");
    let decided = decision(&report, "metadata/extension-schemas-embedded");
    let Decision::Refused(because) = decided else {
        panic!("refused by name rather than half-described: {decided:?}");
    };
    assert!(
        because.sentence().contains("undeterminable"),
        "and the sentence names the operator's answer: {}",
        because.sentence()
    );

    let config = "[site.\"metadata/extension-schemas-embedded\"]\nremedy = \"preserve\"\n\
         undeterminable = \"discard\"\n";
    let plan = plan_from(config, target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the operator's answer converts it");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let written = String::from_utf8_lossy(&output);
    assert!(
        !written.contains("yesterday"),
        "the structured property went, which is what `discard` says it does"
    );
    assert!(
        written.contains("4417"),
        "and the rest of the schema is described rather than dropped with it"
    );
    let described = &conversion(&report).described_schemas;
    assert_eq!(described.len(), 1, "one schema described: {described:?}");
}

/// §14.3.3's own EXAMPLE, built: the document information dictionary it prints, on a document
/// whose packet says nothing about any of it.
fn a_document_stating_information(entries: &str) -> Vec<u8> {
    Conforming {
        info: Some(entries.to_owned()),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn the_information_dictionary_moves_into_the_packet_and_the_trailer_loses_it() {
    // ISO 19005-4 section 6.1.3 admits no `/Info` unless the catalog states a `/PieceInfo`, and
    // then holds it to `/ModDate` alone. §14.3.3 deprecates the dictionary and Table 349's NOTEs
    // name the XMP counterpart of every key, so the remedy is to write each value under the
    // property its own NOTE names and drop the dictionary (`doc/adr/1269`). The entries and the
    // creation date are §14.3.3's own EXAMPLE's.
    let source = a_document_stating_information(
        "/Title (Annual report 2014) /Author (John Doe) /Subject (Turnover) \
         /Keywords (report annual) /Creator (My Word Processor v10.7) \
         /Producer (My Word Processor PDF Exporter Module v2.1) \
         /CreationDate (D:20140314124211+01'00) /ModDate (D:20140924212303+02'00) \
         /Trapped /False",
    );
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source, target, Authorisations::default());
    for requirement in [
        "file-structure/document-information-dictionary-needs-piece-info",
        "file-structure/document-information-dictionary-holds-only-a-modification-date",
    ] {
        let decided = decision(&report, requirement);
        let Decision::Stated {
            rewrite,
            reinterprets,
        } = decided
        else {
            panic!("moved without anything to authorise: {decided:?}");
        };
        assert_eq!(rewrite, Rewrite::InformationMovedIntoThePacket);
        assert!(
            reinterprets.contains("Table 349"),
            "and the operator is told where each value went: {reinterprets}"
        );
    }
    let output = output.expect("every key has a counterpart, so nothing is lost");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
    assert!(
        document.trailer().get("Info").is_none(),
        "the dictionary is gone, which is what ISO 19005-4 section 6.1.3 asks for"
    );
    let packet = document_packet(&output);
    let xmp = pdf_model::xmp::Xmp::parse(&packet).expect("the packet parses");
    // Table 349's NOTEs 1 to 10, each key beside the property its own NOTE names.
    assert_eq!(
        xmp.text(pdf_model::xmp::DC, "title"),
        Some("Annual report 2014")
    );
    assert_eq!(xmp.text(pdf_model::xmp::DC, "creator"), Some("John Doe"));
    assert_eq!(
        xmp.text(pdf_model::xmp::DC, "description"),
        Some("Turnover")
    );
    assert_eq!(
        xmp.text(pdf_model::xmp::PDF, "Keywords"),
        Some("report annual")
    );
    assert_eq!(
        xmp.text(pdf_model::xmp::XMP, "CreatorTool"),
        Some("My Word Processor v10.7")
    );
    assert_eq!(
        xmp.text(pdf_model::xmp::PDF, "Producer"),
        Some("My Word Processor PDF Exporter Module v2.1")
    );
    // §7.9.4's grammar becomes ISO 16684-1's, naming the same instant. §14.3.3's EXAMPLE prints
    // both spellings of these two dates side by side.
    assert_eq!(
        xmp.text(pdf_model::xmp::XMP, "CreateDate"),
        Some("2014-03-14T12:42:11+01:00")
    );
    assert_eq!(
        xmp.text(pdf_model::xmp::XMP, "ModifyDate"),
        Some("2014-09-24T21:23:03+02:00")
    );
    assert_eq!(xmp.text(pdf_model::xmp::PDF, "Trapped"), Some("False"));

    let moved = &conversion(&report).moved_information;
    assert_eq!(moved.len(), 9, "one row per entry: {moved:?}");
    assert!(
        moved.iter().all(|entry| entry.property.is_some()),
        "Table 349 names a counterpart for every one of its own keys: {moved:?}"
    );
}

#[test]
fn a_value_the_packet_already_states_is_left_as_its_producer_wrote_it() {
    // §14.3.4: "a PDF processor should leave the inconsistent values unchanged". So a key the
    // packet already answers keeps the packet's answer, and the dictionary's value is dropped
    // rather than written over it.
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
    packet.push_str("xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n");
    packet.push_str("<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n");
    packet.push_str("<pdf:Producer>What the packet says</pdf:Producer>\n");
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    let source = Conforming {
        metadata: Packet::Stated(packet),
        info: Some("/Producer (What the dictionary says) /Title (A title)".to_owned()),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("nothing stops the conversion");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let packet = document_packet(&output);
    let xmp = pdf_model::xmp::Xmp::parse(&packet).expect("the packet parses");
    assert_eq!(
        xmp.text(pdf_model::xmp::PDF, "Producer"),
        Some("What the packet says"),
        "the packet's own value stands"
    );
    assert_eq!(
        xmp.text(pdf_model::xmp::DC, "title"),
        Some("A title"),
        "and the key the packet said nothing about is added, which is what §14.3.4 permits"
    );
    let moved = &conversion(&report).moved_information;
    assert!(
        moved
            .iter()
            .any(|entry| entry.key == "Producer" && entry.fate.contains("already states")),
        "and the report says which value was dropped: {moved:?}"
    );
}

#[test]
fn a_key_table_349_names_nothing_for_stops_the_run_where_the_operator_said_stop() {
    // Table 349's NOTEs are what name every key's XMP counterpart, so a key the table does not
    // define has no property to go in. A row saying nothing carries it under this converter's
    // namespace (`carried_information`); `unmapped = "stop"` and `unmapped = "discard"` are the
    // operator's other answers, and `unmapped = "extension-schema"` is recognised and refused,
    // because a container describes a schema a packet uses and putting this key into one would
    // need a namespace URI no file states (`doc/adr/1269`).
    let source = a_document_stating_information("/Title (A title) /Batch (4417)");
    let target = Target::Four(Flavour::Plain);

    let stop = "[site.\"file-structure/document-information-dictionary-needs-piece-info\"]\n\
         remedy = \"preserve\"\nunmapped = \"stop\"\n\
         [site.\"file-structure/document-information-dictionary-holds-only-a-modification-date\"]\n\
         remedy = \"preserve\"\nunmapped = \"stop\"\n";
    let (report, output) = convert_with_plan(&source, &plan_from(stop, target));
    assert!(output.is_none(), "nothing is written");
    let decided = decision(
        &report,
        "file-structure/document-information-dictionary-needs-piece-info",
    );
    let Decision::Refused(because) = decided else {
        panic!("refused by name rather than half-moved: {decided:?}");
    };
    assert!(
        because.sentence().contains("unmapped"),
        "and the sentence names the operator's answer: {}",
        because.sentence()
    );

    let config = "[site.\"file-structure/document-information-dictionary-needs-piece-info\"]\n\
         remedy = \"preserve\"\nunmapped = \"discard\"\n\
         [site.\"file-structure/document-information-dictionary-holds-only-a-modification-date\"]\n\
         remedy = \"preserve\"\nunmapped = \"discard\"\n";
    let plan = plan_from(config, target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the operator's answer converts it");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        !String::from_utf8_lossy(&output).contains("4417"),
        "the value went, which is what `discard` says it does"
    );
    let moved = &conversion(&report).moved_information;
    assert!(
        moved
            .iter()
            .any(|entry| entry.key == "Batch" && entry.property.is_none()),
        "and the report names the key whose value left: {moved:?}"
    );
}

#[test]
fn a_date_written_in_utf_16_is_the_same_date() {
    // §7.9.4 makes a date "a text string value", and its NOTE 1 says the grammar is read off "the
    // text string value after appropriate processing" — so §7.9.2.2's UTF-16BE spelling of a date
    // names the same instant as its PDFDocEncoding spelling, and it moves (`doc/adr/2358`).
    let source = a_document_stating_information(
        "/CreationDate <FEFF0044003A00320030003100340030003300310034003100320034003200310031002B00300031002700300030>",
    );
    let target = Target::Four(Flavour::Plain);

    let (_, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("nothing stops the conversion");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let packet = document_packet(&output);
    let xmp = pdf_model::xmp::Xmp::parse(&packet).expect("the packet parses");
    assert_eq!(
        xmp.text(pdf_model::xmp::XMP, "CreateDate"),
        Some("2014-03-14T12:42:11+01:00")
    );
}

#[test]
fn a_date_that_is_not_one_stops_the_run_unless_the_operator_said() {
    // A value no reading of §7.9.4 makes a date has no instant for `xmp:CreateDate` to hold, and
    // guessing one is `doc/questions/A48`'s forbidden repair. `unreadable = "discard"` is the
    // operator's answer, and a configuration saying nothing stops by name (`doc/adr/2358`). The
    // values are corpus producers': a year with three digits too many, a date with no `D:`, an
    // English sentence, an empty string, and a boolean where Table 349 asks for a name. A string
    // is no name and a name no text, whichever the key asks for, and a string all of whose bytes
    // §7.9.2.2's encoding leaves undefined has no text to move (ADR 9857).
    for entries in [
        "/Title (A title) /CreationDate (D:191000712121135)",
        "/Title (A title) /CreationDate (20120219204058Z)",
        "/Title (A title) /CreationDate (Fri, Jan 20, 1995)",
        "/Title (A title) /CreationDate ()",
        "/Title (A title) /Trapped false",
        "/Title (A title) /Trapped (True)",
        "/Title (A title) /Subject /Turnover",
        "/Title (A title) /Subject <FEFFD800>",
    ] {
        let source = a_document_stating_information(entries);
        let target = Target::Four(Flavour::Plain);

        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "nothing is written for {entries}");
        let decided = decision(
            &report,
            "file-structure/document-information-dictionary-needs-piece-info",
        );
        let Decision::Refused(because) = decided else {
            panic!("refused by name for {entries}: {decided:?}");
        };
        assert!(
            because.sentence().contains("`unreadable`"),
            "and the sentence names the operator's answer: {}",
            because.sentence()
        );

        let config = "[site.\"file-structure/document-information-dictionary-needs-piece-info\"]\n\
             remedy = \"preserve\"\nunreadable = \"discard\"\n\
             [site.\"file-structure/document-information-dictionary-holds-only-a-modification-date\"]\n\
             remedy = \"preserve\"\nunreadable = \"discard\"\n";
        let plan = plan_from(config, target);
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.expect("the operator's answer converts it");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let packet = document_packet(&output);
        let xmp = pdf_model::xmp::Xmp::parse(&packet).expect("the packet parses");
        assert_eq!(xmp.text(pdf_model::xmp::DC, "title"), Some("A title"));
        assert_eq!(
            xmp.text(pdf_model::xmp::XMP, "CreateDate"),
            None,
            "no instant is invented for {entries}"
        );
        let moved = &conversion(&report).moved_information;
        assert!(
            moved.iter().any(|entry| entry.property.is_none()
                && entry.fate.contains("unreadable = \"discard\"")
                && ["CreationDate", "Trapped", "Subject"].contains(&entry.key.as_str())),
            "and the report names the key whose value left: {moved:?}"
        );
    }
}

#[test]
fn a_kept_modification_date_that_is_not_one_is_kept_as_written_unless_the_packet_names_one() {
    // Beside a `/PieceInfo` the clause keeps `/ModDate` rather than moving it, so nothing is
    // dropped and no answer is asked: the entry stays as its producer wrote it. What is owed is
    // §14.3.4's equivalence with the packet where the packet states `xmp:ModifyDate` too, and a
    // date naming no instant cannot be held to one (`doc/adr/2358`).
    let catalog = "/PieceInfo << /Acme << /LastModified (D:20140924212303+02'00) \
                   /Private (nothing) >> >>"
        .to_owned();
    let info = Some("/Title (A title) /ModDate (24/09/2014)".to_owned());
    let target = Target::Four(Flavour::Plain);
    let source = Conforming {
        catalog: catalog.clone(),
        info: info.clone(),
        ..Conforming::default()
    }
    .build();
    let (_, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("nothing stops the conversion");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("the output parses");
    let pdf_syntax::Object::Dictionary(kept) = document.get_key(document.trailer(), "Info") else {
        panic!("the dictionary the clause keeps is still there");
    };
    assert_eq!(
        document.get_key(&kept, "ModDate").as_string(),
        Some(&b"24/09/2014"[..]),
        "the kept entry is the producer's, as written"
    );

    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
    packet.push_str("xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n");
    packet.push_str("<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n");
    packet.push_str("<xmp:ModifyDate>2014-09-24T21:23:03+02:00</xmp:ModifyDate>\n");
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    let source = Conforming {
        catalog,
        info,
        metadata: Packet::Stated(packet),
        ..Conforming::default()
    }
    .build();
    let config = "[site.\"file-structure/document-information-dictionary-holds-only-a-modification-date\"]\n\
         remedy = \"preserve\"\nunreadable = \"discard\"\n";
    let plan = plan_from(config, target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "nothing is written");
    let decided = decision(
        &report,
        "file-structure/document-information-dictionary-holds-only-a-modification-date",
    );
    let Decision::Refused(because) = decided else {
        panic!("refused by name: {decided:?}");
    };
    assert!(
        because.sentence().contains("keeps this document's ModDate"),
        "{}",
        because.sentence()
    );
}

#[test]
fn an_information_dictionary_stating_nothing_goes_and_states_nothing() {
    // ISO 19005-4 section 6.1.3 forbids the trailer's key, and an empty dictionary — or one a
    // reference to a nonexistent object names, which §7.3.9 makes the null object — has nothing
    // for the packet to take, so the key is all that goes (`doc/adr/2358`).
    let empty = a_document_stating_information("");
    let dangling = {
        let at = empty
            .windows(b"/Info ".len())
            .rposition(|window| window == b"/Info ")
            .expect("the trailer names the dictionary");
        let end = at
            + empty[at..]
                .windows(b" R".len())
                .position(|window| window == b" R")
                .expect("by reference")
            + b" R".len();
        // The trailer follows the cross-reference section, so no offset moves with it.
        let mut changed = empty.clone();
        changed.splice(at..end, b"/Info 9999 0 R".iter().copied());
        changed
    };
    let target = Target::Four(Flavour::Plain);
    for source in [empty, dangling] {
        let (_, output) = convert(&source, target, Authorisations::default());
        let output = output.expect("nothing stops the conversion");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let document =
            Document::open_with_limits(output, Limits::DEFAULT).expect("the output parses");
        assert!(
            document.trailer().get("Info").is_none(),
            "the trailer states no dictionary"
        );
    }
}

#[test]
fn the_modification_date_stays_in_a_dictionary_the_clause_keeps() {
    // ISO 19005-4 section 6.1.3's own carve-out: a catalog stating a `/PieceInfo` keeps `/Info`,
    // holding `/ModDate` and nothing else. §14.5 is why — a page-piece dictionary's
    // `LastModified` is compared against exactly that date.
    let source = Conforming {
        catalog: "/PieceInfo << /Acme << /LastModified (D:20140924212303+02'00) \
                  /Private (nothing) >> >>"
            .to_owned(),
        info: Some("/Title (A title) /ModDate (D:20140924212303+02'00)".to_owned()),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source, target, Authorisations::default());
    let output = output.expect("nothing stops the conversion");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
    let pdf_syntax::Object::Dictionary(info) = document.get_key(document.trailer(), "Info") else {
        panic!("the dictionary the clause keeps is still there");
    };
    assert_eq!(
        info.iter().count(),
        1,
        "holding ModDate and nothing else: {info:?}"
    );
    assert!(info.get("ModDate").is_some());
    let packet = document_packet(&output);
    let xmp = pdf_model::xmp::Xmp::parse(&packet).expect("the packet parses");
    assert_eq!(
        xmp.text(pdf_model::xmp::DC, "title"),
        Some("A title"),
        "and the entry the clause does not keep went into the packet"
    );
    let moved = &conversion(&report).moved_information;
    assert!(
        moved
            .iter()
            .any(|entry| entry.key == "ModDate" && entry.fate.contains("kept in the dictionary")),
        "and the report says so: {moved:?}"
    );
}

#[test]
fn a_document_that_claims_tagged_conventions_with_no_tree_is_refused_by_name() {
    // §14.8.2.2.1 makes content no structure tree reaches an artifact, and the preserved packet is
    // real content. A catalog claiming `/MarkInfo` with `/Marked true` and stating no
    // `/StructTreeRoot` leaves the page nowhere to be described, and writing a structure tree this
    // document never had would be this conversion asserting a logical structure its producer did
    // not — which ISO 19005-2 section 6.7.1 advises a writer against. `doc/adr/1163`.
    let claims_it =
        a_packet_a_predefined_schema_rejects_with("/MarkInfo << /Marked true >>".to_owned());
    let target = Target::Two(Level::B);
    let plan = plan_from(&a_preserve_configuration(), target);
    let (report, output) = convert_with_plan(&claims_it, &plan);
    assert!(output.is_none(), "nothing is written");
    let decided = decision(&report, "metadata/properties-use-known-schemas");
    let Decision::Refused(because) = decided else {
        panic!("the preservation is refused rather than half-done: {decided:?}");
    };
    assert!(
        because.sentence().contains("structure"),
        "and the sentence says what it waits on: {}",
        because.sentence()
    );
}

/// The same fixture, describing its one page in a §14.7 structure tree.
///
/// Seven objects past the font's four: the tree root, the `Document` element the root's `/K`
/// names, the `P` element describing the page's one marked-content sequence, and §14.7.5.4's
/// parent tree keyed by the `/StructParents` the page states. The page's own content is bracketed
/// between `BDC` and `EMC` with an `/MCID` of zero, which is what makes the tree describe it.
fn a_packet_a_predefined_schema_rejects_in_a_tagged_document() -> Vec<u8> {
    a_packet_rejected_in_a_tagged_document_whose_root_also_states("")
}

/// [`a_packet_a_predefined_schema_rejects_in_a_tagged_document`], its structure tree root also
/// stating `entries`.
fn a_packet_rejected_in_a_tagged_document_whose_root_also_states(entries: &str) -> Vec<u8> {
    let cmap = "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CMapName /Test def\n/CMapType 2 def\n\
         1 begincodespacerange\n<00> <FF>\nendcodespacerange\n\
         1 beginbfrange\n<20> <7E> <0020>\nendbfrange\n\
         endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n";
    let built = Conforming {
        metadata: Packet::Stated(a_packet_a_predefined_schema_rejects_packet()),
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 10 0 R".to_owned(),
        page: "/StructParents 0".to_owned(),
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"/P <</MCID 0>> BDC 0 g BT /F1 12 Tf 10 100 Td (A) Tj ET EMC".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 \
                 /LastChar 126 /Widths [{LIBERATION_SANS_ADVANCES}] /FontDescriptor 7 0 R \
                 /Encoding /WinAnsiEncoding /ToUnicode 8 0 R >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /FontFile2 9 0 R >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("/Length {}", cmap.len()), cmap.as_bytes()),
            stream(
                &format!("/Length {}", LIBERATION_SANS.len()),
                LIBERATION_SANS,
            ),
            // 10: Table 354's structure tree root.
            format!(
                "<< /Type /StructTreeRoot /K [11 0 R] /ParentTree 13 0 R /ParentTreeNextKey 1 \
                 {entries}>>"
            )
            .into_bytes(),
            // 11 and 12: Table 355's elements, the second holding the page's own sequence.
            b"<< /Type /StructElem /S /Document /P 10 0 R /K [12 0 R] >>".to_vec(),
            b"<< /Type /StructElem /S /P /P 11 0 R /Pg 3 0 R /K 0 >>".to_vec(),
            // 13: §14.7.5.4's parent tree, keyed by the page's /StructParents.
            b"<< /Nums [0 [12 0 R]] >>".to_vec(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let mut out = built;
    let was = b"/MediaBox [0 0 200 200]";
    let now = b"/MediaBox [0 0 612 792]";
    let at = out
        .windows(was.len())
        .position(|window| window == was)
        .expect("the builder states one media box");
    out.splice(at..at.saturating_add(was.len()), now.iter().copied());
    out
}

#[test]
fn a_page_appended_to_a_tagged_document_is_described_in_its_structure_tree() {
    // **The entries `doc/adr/1014` section 5 named and `doc/adr/1163` builds.** §14.8.2.2.1 makes
    // content the structure tree does not reach an artifact, and the preserved packet is the
    // producer's own metadata rather than pagination, an ornament or a production aid — so the
    // page it lands on is described: a marked-content sequence per line (§14.7.5.2), a `/P`
    // element per line under one `Part` (§14.7.2), `/StructParents` on the page and an entry in
    // the parent tree (§14.7.5.4).
    let source = a_packet_a_predefined_schema_rejects_in_a_tagged_document();
    let target = Target::Two(Level::B);
    assert_eq!(
        holds(&source, target).verdict(),
        Verdict::Fails,
        "the fixture is the one the remedy exists for"
    );
    let plan = plan_from(&a_preserve_configuration(), target);
    let (_, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the preservation converts");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "and the document that leaves the verb still conforms to the target"
    );
    let pages = page_contents(&output);
    assert_eq!(pages.len(), 2, "one page was appended");

    // Read back through this tree's own structure reader, which is the accessibility tree's.
    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
    let tree = pdf_model::structure::Tree::of(&document).expect("the output carries the tree");
    let model = pdf_model::Pages::new(&document);
    let appended = model.get(1).expect("the appended page");
    let at = appended.id.expect("the appended page is an object");

    // The producer's own top-level element is a `Document`, and still the root's only child:
    // this conversion's grouping element goes inside it, its last child, so a root a standard
    // requires to hold one `Document` keeps holding one (`doc/adr/5649`).
    let tops = tree.children(&document, None);
    assert_eq!(tops.len(), 1, "the root keeps its one child: {tops:?}");
    let pdf_model::structure::Child::Element(producers) = &tops[0] else {
        panic!("the producer's child is a structure element: {:?}", tops[0]);
    };
    assert_eq!(tree.role(&document, producers).as_deref(), Some("Document"));
    let inside = tree.children(&document, Some(producers));
    let Some(pdf_model::structure::Child::Element(group)) = inside.last() else {
        panic!("the Document's last child is a structure element: {inside:?}");
    };
    assert_eq!(
        tree.role(&document, group).as_deref(),
        Some("Part"),
        "Table 365's grouping element, which encloses a grouping without a hierarchy"
    );
    for child in tree.children(&document, Some(group)) {
        let pdf_model::structure::Child::Element(line) = &child else {
            panic!("a group's children are elements: {child:?}");
        };
        assert_eq!(
            tree.role(&document, line).as_deref(),
            Some("P"),
            "Table 366's low-level division of content, one per line the producer wrote"
        );
    }

    // §14.7.5.4 read forwards: the page's own key finds the array, and the array's members are
    // this conversion's elements indexed by the identifier each sequence carries.
    let parents = pdf_model::structure::ParentTree::for_page(&document, &appended.dict);
    assert!(
        !parents.is_empty(),
        "the appended page's /StructParents names an entry in the parent tree"
    );
    assert!(
        parents.element(&document, 0).is_some(),
        "and its first marked-content sequence resolves to a structure element"
    );

    // And the whole of it, in reading order: §14.8.2.5.1's logical content order is a depth-first
    // traversal of the hierarchy, so a reader of the archive meets the producer's own packet in
    // the order the producer wrote it.
    let interpretation = pdf_model::content::interpret(&document, &appended);
    let read = tree
        .logical_text(&document, at, &interpretation)
        .expect("the tree reaches every sequence on the page");
    assert!(
        read.contains("the day we shipped it"),
        "the property the archive may not keep as metadata is on the page, in reading order: \
         {read}"
    );
    assert!(
        read.find("<pdfaid:part>2</pdfaid:part>")
            < read.find("<pdf:Producer>Somebody's exporter</pdf:Producer>"),
        "and in the packet's own order: {read}"
    );

    // **And the same conversion at Level A**, which is the level ISO 19005-2 section 6.7 binds at
    // all: the validator that passed the output above then holds it to the logical-structure rules
    // as well, so the page's own description is checked rather than merely written.
    let level_a = Target::Two(Level::A);
    let (_, written) = convert_with_plan(&source, &plan_from(&a_preserve_configuration(), level_a));
    let written = written.expect("the preservation converts at Level A");
    assert_eq!(
        holds(&written, level_a).verdict(),
        Verdict::Conforms,
        "the appended page's structure entries satisfy the level that asks for them"
    );

    // §14.7.5.4: "The ParentTreeNextKey entry in the structure tree root shall hold an integer
    // value greater than any that is currently in use as a key in the structural parent tree."
    let catalog = document.catalog().expect("the output has a catalog");
    let root = document.get_key(&catalog, "StructTreeRoot");
    let root = root.as_dict().expect("the root is a dictionary");
    let next = document
        .get_key(root, "ParentTreeNextKey")
        .as_integer()
        .expect("the root states the entry");
    let key = document
        .get_key(&appended.dict, "StructParents")
        .as_integer()
        .expect("the appended page states its key");
    assert!(
        next > key,
        "the next key is past the one this conversion used: {next} against {key}"
    );
}

#[test]
fn a_page_appended_under_a_role_map_of_standard_names_keeps_its_part_and_p() {
    // ISO 32000-2 §14.7.3: "A structure type shall always be mapped to its corresponding name in
    // the role map, if there is one, even if the original name is one of the standard types." A
    // root `/RoleMap` mapping `P` and `Part` would read the appended lines as whatever the
    // producer meant by them, so the appended elements state the PDF 1.7 namespace explicitly,
    // and §14.8.6.2 maps an element in an explicit namespace by that namespace's `/RoleMapNS`,
    // which this one states none of (review 2370 finding T10).
    let mapped = a_packet_rejected_in_a_tagged_document_whose_root_also_states(
        "/RoleMap << /P /Span /Part /Div >> ",
    );
    let target = Target::Two(Level::B);
    let plan = plan_from(&a_preserve_configuration(), target);
    let (_, output) = convert_with_plan(&mapped, &plan);
    let output = output.expect("the preservation converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let tree = pdf_model::structure::Tree::of(&document).expect("the output carries the tree");
    let tops = tree.children(&document, None);
    let [pdf_model::structure::Child::Element(producers)] = tops.as_slice() else {
        panic!("the root keeps its one child: {tops:?}");
    };
    let inside = tree.children(&document, Some(producers));
    // The producer's own `P` is still read through the producer's map.
    let Some(pdf_model::structure::Child::Element(own)) = inside.first() else {
        panic!("the Document's first child is the producer's: {inside:?}");
    };
    assert_eq!(
        tree.standard_role(&document, own),
        Some(pdf_model::structure::StandardType::Span)
    );
    let Some(pdf_model::structure::Child::Element(group)) = inside.last() else {
        panic!("the Document's last child is a structure element: {inside:?}");
    };
    assert_eq!(
        tree.standard_role(&document, group),
        Some(pdf_model::structure::StandardType::Part)
    );
    let lines = tree.children(&document, Some(group));
    assert_ne!(lines.len(), 0, "the group holds the lines");
    for child in lines {
        let pdf_model::structure::Child::Element(line) = &child else {
            panic!("a group's children are elements: {child:?}");
        };
        assert_eq!(
            tree.standard_role(&document, line),
            Some(pdf_model::structure::StandardType::Paragraph)
        );
    }
}

/// A document that describes its content, carrying an annotation ISO 19005 does not admit.
///
/// The tree is the smallest one there is — Table 354's root and the one `Document` element its
/// `/K` names — because what the refusal below turns on is that the document *has* a tree, not
/// what is in it. It states no `/ParentTree`, which Table 354 makes "[r]equired if any structure
/// element contains content items" and none of these does.
fn a_forbidden_annotation_in_a_tagged_document() -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 8 0 R".to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    marks.len()
                ),
                marks,
            ),
            b"<< /Type /StructTreeRoot /K [9 0 R] >>".to_vec(),
            b"<< /Type /StructElem /S /Document /P 8 0 R >>".to_vec(),
        ],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn marks_preserved_on_a_page_of_a_tagged_document_are_refused_by_name() {
    // **The one shape `doc/adr/1163` does not build.** An annotation's appearance is the
    // producer's real content, so §14.8.2.2.1 puts it in the structure tree — and Table 355 makes
    // a structure element's `/S` required. What the artwork *is* semantically is a fact only its
    // producer held, and ISO 19005-2 section 6.7.1 advises a writer against inventing one.
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let source = a_forbidden_annotation_in_a_tagged_document();
    let target = Target::Four(Flavour::Plain);
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "nothing is written");
    let decided = decision(&report, row);
    let Decision::Refused(because) = decided else {
        panic!("the preservation is refused rather than half-done: {decided:?}");
    };
    assert!(
        because.sentence().contains("structure type"),
        "and the sentence says what it waits on: {}",
        because.sentence()
    );
}

#[test]
fn a_preserve_that_names_no_mechanism_is_an_error_naming_the_site() {
    // `doc/rfc/0007` section 4.6.1: appending is an operator's choice rather than a fallback —
    // somebody archiving to PDF/A-4 may prefer the content visible in the document over an
    // attachment a reader has to go looking for — so neither mechanism is a default and a
    // configuration that names neither is refused rather than guessed at.
    let error = pdf_archive_convert::Configuration::read(
        "[site.\"metadata/properties-use-known-schemas\"]\nremedy = \"preserve\"\n",
        Target::Two(Level::B),
    )
    .expect_err("a preserve with no placement is an error");
    let said = error.to_string();
    assert!(
        said.contains("metadata/properties-use-known-schemas") && said.contains("placement"),
        "the error names both the site and what is missing: {said}"
    );
}

#[test]
fn a_preserve_by_attachment_at_a_target_that_cannot_hold_the_original_names_both() {
    // `doc/rfc/0007` section 4.6: a remedy the chosen target does not admit is an error naming
    // both, never a quiet fall-through to `stop`. PDF/A-2 admits an embedded file only where that
    // file itself conforms to ISO 19005-1 or -2, so keeping an attachment *as* an attachment
    // there means attaching one derived from it — and with no tool named there is nothing to
    // attach.
    let error = pdf_archive_convert::Configuration::read(
        "[site.\"embedded-files/embedded-file-is-itself-pdfa\"]\nremedy = \"preserve\"\n\
         placement = \"attach\"\n",
        Target::Two(Level::B),
    )
    .expect_err("attaching at PDF/A-2 without a tool is an error");
    let said = error.to_string();
    assert!(
        said.contains("embedded-files/embedded-file-is-itself-pdfa") && said.contains("2b"),
        "the error names the site and the target: {said}"
    );
    assert!(
        said.contains("PDF/A-4f"),
        "and says which targets hold the original unchanged: {said}"
    );
}

/// A document whose one annotation is of a subtype neither part admits, with an appearance.
///
/// `Sound` is struck by name in both ISO 19005-2 section 6.3.1 and ISO 19005-4 section 6.3.1, so
/// one fixture exercises both rows. Its `/F` states the `Print` bit and nothing else, and it
/// carries a normal appearance, so the *only* requirement it fails is the subtype one — which is
/// what makes the decision this test reads unambiguous.
fn a_sound_annotation(subtype: &str, appearance: Option<&str>) -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /Annot /Subtype /{subtype} /Rect [20 30 60 70] /F 4 {} >>",
            appearance.unwrap_or("")
        )],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                marks.len()
            ),
            marks,
        )],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn an_annotation_of_a_subtype_the_part_admits_is_not_touched() {
    // **Trap 13's calibration, at the fixture.** The tests below say the removal fires on a
    // `Sound` annotation; this says it does not fire on the same annotation wearing a subtype the
    // part admits. Without it, a removal that took every annotation off every page and a removal
    // that took the right ones would look identical from those tests alone.
    //
    // The same fixture otherwise: it paints in the colour space Table 51 makes the initial one,
    // so ISO 19005-4 section 6.2.4.2 asks for the output intent this conversion adds without
    // anyone authorising anything — which is why a conversion happens at all here.
    let source = a_sound_annotation("Square", Some("/AP << /N 7 0 R >>"));
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    assert!(
        !holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "a Square is a subtype ISO 32000-2's Table 171 defines and part 4 does not strike"
    );

    let (report, output) = to_part_four(&source);
    let output = output.expect("the colour requirement is answered without an authorisation");
    assert!(
        !conversion(&report)
            .decided
            .iter()
            .any(|decided| decided.requirement == row),
        "the subtype row was not among the requirements decided: {:?}",
        conversion(&report).decided
    );
    assert!(
        conversion(&report).removed_annotations.is_empty(),
        "and no annotation was removed"
    );
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    assert!(
        !held.get_key(&page.dict, "Annots").is_null(),
        "so the annotation the part admits is still on the page"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the authorisations are written out whole, so a new loss is a decision this test makes"
)]
fn an_annotation_of_a_forbidden_subtype_goes_only_with_authorisation() {
    // ISO 19005-2 section 6.3.1 and ISO 19005-4 section 6.3.1 forbid the subtype and offer
    // nothing to put in its place, so removal is the only rewrite that meets either — and
    // `doc/pdf-a-conversion-limits.md` section 3.2 makes it an *Ask*, because what goes with the
    // annotation is the sound it named and the marks it drew. `doc/adr/1099`.
    let source = a_sound_annotation("Sound", Some("/AP << /N 7 0 R >>"));
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";

    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        }
    );

    let authorised = Authorisations {
        image_smoothing: false,
        metadata_property: false,
        annotation_printing: false,
        jpeg2000_colour_fallback: false,
        signature_assertion: false,
        forbidden_annotation: true,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, row),
        Decision::Authorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        }
    );
    let output = output.expect("the authorised loss converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    // section 3.2's condition on the loss: the report says which page lost a mark.
    let removed = &conversion(&report).removed_annotations;
    assert_eq!(removed.len(), 1, "one annotation went: {removed:?}");
    let gone = removed.first().expect("the removed annotation");
    assert_eq!(gone.subtype, "Sound");
    assert_eq!(gone.page, 0);
    assert!(
        gone.appearance.is_some(),
        "and it had a normal appearance, so the page lost a mark"
    );

    // Proved on the copy: the array is gone because nothing is left in it, and the walk copies
    // only what the converted document reaches, so the appearance stream is gone with it.
    let held =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    assert!(
        held.get_key(&page.dict, "Annots").is_null(),
        "the page's only annotation was the one the target forbids"
    );
    assert_eq!(pages.len(), 1, "and no page was appended");
    assert!(
        !String::from_utf8_lossy(&output).contains("/Subtype /Form"),
        "the appearance nothing reaches is not in the output either"
    );
}

#[test]
fn a_forbidden_annotations_marks_are_relocated_onto_the_producer_s_own_page() {
    // `doc/adr/1123`, on `doc/adr/1120`'s amendment: the annotation cannot stay, and what it
    // *drew* is a form XObject the producer wrote. ISO 32000-2 §12.5.5 fixes where it was drawn, so
    // the marks go back onto the producer's own page under that matrix — no page appended, no mark
    // composed. The producer's own content here is empty and its one other annotation is none, so
    // neither of `doc/adr/1123`'s two refusals bites and the clean construction is taken.
    let source = a_sound_annotation("Sound", Some("/AP << /N 7 0 R >>"));
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, row),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
            warns: pdf_archive_convert::PRESERVED_MARKS_AS_A_PAGE,
        },
        "the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let tree = pdf_model::Pages::new(&held);
    assert_eq!(
        tree.len(),
        1,
        "no page was appended: the marks went back on the producer's own"
    );
    let page = tree.get(0).expect("the producer's own page");
    // §7.7.3.3's Table 31: the producer's single-stream /Contents is flattened to the array the
    // prepend and closing streams sit in, and the producer's own stream is referenced unchanged.
    let contents = held.get_key(&page.dict, "Contents");
    let contents = contents.as_array().expect("the /Contents is now an array");
    assert_eq!(
        contents.len(),
        3,
        "q-prepend, the producer's own, closing: {contents:?}"
    );
    let content = String::from_utf8_lossy(&page.content(&held)).into_owned();
    // §12.5.5's own algorithm over this fixture: a /BBox of [0 0 40 40] under the identity /Matrix
    // is its own transformed appearance box, and A maps that box's corners onto a /Rect of
    // [20 30 60 70] — a scale of 1 on each axis and a translation to the rectangle's corner.
    assert!(
        content.contains("1 0 0 1 20 30 cm"),
        "the matrix is §12.5.5's, computed from the producer's own entries: {content}"
    );
    assert!(
        content.contains("/PreservedMarks Do"),
        "and what it places is the producer's stream, invoked: {content}"
    );
    // §8.4.2: q and Q balance across the sequence of the page's content streams.
    assert_eq!(
        content.matches('q').count(),
        content.matches('Q').count(),
        "the graphics-state stack is balanced across the Contents array: {content}"
    );

    // Proved on the copy: the appearance the page's resources name is the producer's bytes.
    let marks = held.get_key(&page.resources, "XObject");
    let marks = marks.as_dict().expect("the page names one XObject");
    let marks = held.get_key(marks, "PreservedMarks");
    let marks = marks.as_stream().expect("which is a form XObject");
    assert_eq!(
        held.decoded_stream_data(marks)
            .expect("its content decodes")
            .as_ref(),
        b"0 0 40 40 re f\n",
        "the producer's marks, byte for byte"
    );

    let preserved = &conversion(&report).preserved;
    assert_eq!(preserved.len(), 1, "one thing preserved: {preserved:?}");
    let kept = preserved.first().expect("the preserved row");
    assert_eq!(kept.site, row);
    assert_eq!(
        kept.pages,
        vec![0],
        "it is on the producer's own page, not an appended one"
    );
    assert_eq!(
        kept.declined, None,
        "the clean construction was taken, so nothing was declined"
    );
    assert_eq!(
        kept.placement,
        pdf_archive_convert::PLACEMENT_ON_PAGE,
        "and the report says it was relocated onto the producer's page"
    );
}

#[test]
fn an_unbalanced_producer_sends_the_marks_to_an_appended_page() {
    // `doc/adr/1123`'s first refusal, by name. §8.4.2: "Occurrences of the q and Q operators shall
    // be balanced within a given content stream (or within the sequence of streams specified in a
    // page dictionary's Contents array)." This page's own content is a lone `Q` — it pops the
    // graphics state further than it pushes it — so a `q` prepended to it would be what that `Q`
    // restores. The marks cannot go into this page's content and take the appended page instead,
    // which is `doc/adr/1099`'s mechanism kept whole for exactly this.
    let marks = b"0 0 40 40 re f\n";
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        contents: Some((String::new(), b"Q\n".to_vec())),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                marks.len()
            ),
            marks,
        )],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    // The lone `Q` is §8.4.2's departure in its own right, which the reader repairs by ignoring
    // it; the page's content crosses byte for byte, so section 5.1 refuses the conversion by that
    // repair's name whatever the marks' placement (ADR 3542).
    assert!(
        output.is_none(),
        "an unbalanced stream is not written as conforming"
    );
    let refused: Vec<String> = conversion(&report)
        .decided
        .iter()
        .filter_map(|decided| match &decided.decision {
            Decision::Refused(because) => Some(because.sentence().to_string()),
            _ => None,
        })
        .collect();
    assert!(
        refused
            .iter()
            .any(|sentence| sentence.contains("model/restore-with-nothing-saved")),
        "refused by the repair's name: {refused:?}"
    );
}

#[test]
fn a_remaining_annotation_over_the_marks_sends_them_to_an_appended_page() {
    // `doc/adr/1123`'s second refusal, by name. §12.5.5 composites an appearance "with a backdrop
    // consisting of the page content along with any previously painted annotations", and the
    // standard states no painting order among annotations. This viewer paints them in the order the
    // page lists them, over the content — so marks moved into a page's content come to lie under
    // every annotation that stays, and one listed before them was under them on the screen (ADR
    // 9871). Here a `Square` the part admits is listed first and overlaps the `Sound`'s rectangle,
    // so the `Sound`'s marks take the appended page. The population is `doc/adr/1120` section 4's:
    // remaining, not hidden, rectangle overlapping.
    let marks = b"0 0 40 40 re f\n";
    let square = b"0 0 40 40 re S\n";
    let source = Conforming {
        page: "/Annots [7 0 R 6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 8 0 R >> >>"
                .to_owned(),
            "<< /Type /Annot /Subtype /Square /Rect [40 40 80 80] /F 4 /AP << /N 9 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    marks.len()
                ),
                marks,
            ),
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                    square.len()
                ),
                square,
            ),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the preservation converts by appending a page");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let tree = pdf_model::Pages::new(&held);
    assert_eq!(tree.len(), 2, "the marks went onto an appended page");
    // The Square the part admits is still on the producer's own page, untouched by any relocation.
    let page = tree.get(0).expect("the producer's own page");
    assert!(
        !held.get_key(&page.dict, "Annots").is_null(),
        "the remaining Square is still on the page"
    );
    assert!(
        held.get_key(&page.dict, "Contents").as_array().is_none(),
        "and the producer's own /Contents was not wrapped"
    );

    let kept = conversion(&report)
        .preserved
        .first()
        .cloned()
        .expect("the preserved row");
    assert_eq!(kept.pages, vec![1], "on the appended page");
    let declined = kept.declined.expect("the row says relocation was declined");
    assert!(
        declined.contains("remaining, unhidden annotation"),
        "and names the overlap as the reason: {declined}"
    );
}

#[test]
fn an_annotation_stating_no_subtype_and_no_appearance_is_preserved_as_the_nothing_it_drew() {
    // ISO 32000-2 Table 166 makes `/Subtype` required, so an annotation stating none belongs to
    // no Table 171 type and has no handler; Table 167's Invisible flag has a reader render such an
    // annotation "using an appearance stream specified by its appearance dictionary, if any", and
    // this one specifies none. The window drew nothing, so a `preserve` keeping what it drew keeps
    // nothing, appends no page, and both rows the annotation fails are answered (ADR 3359).
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec!["<< /Type /Annot /Rect [20 30 60 70] /F 4 /Contents (broken) >>".to_owned()],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    for answered in [
        row,
        "annotations/appearance-dictionary-present-from-base-standard",
    ] {
        assert!(
            matches!(
                decision(&report, answered),
                Decision::Configured {
                    rewrite: Rewrite::ForbiddenAnnotationRemoved,
                    ..
                }
            ),
            "{answered}: {:?}\n{}",
            decision(&report, answered),
            conversion(&report).render()
        );
    }
    let output = output.expect("the document converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(pdf_model::Pages::new(&held).len(), 1, "no page is appended");
}

#[test]
fn an_annotation_drawn_from_its_movie_refuses_a_preserve_by_name() {
    // The operator asked for what the removal would lose to be kept, and what a window shows of this
    // annotation is a picture out of the movie it plays: ISO 32000-2 Table 306, "If it is the
    // boolean value true, the poster image shall be retrieved from the movie file". No page the
    // converter writes holds it, so the document is refused, naming the annotation (ADR 9871).
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Movie /Rect [20 30 60 70] /F 4 \
             /Movie << /F (clip.avi) /Poster true >> >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        output.is_none(),
        "nothing to preserve, so nothing is written"
    );
    let Decision::Refused(Because::NotBuiltYet(because)) = decision(&report, row) else {
        panic!("the preservation is refused: {:?}", decision(&report, row));
    };
    assert!(
        because.contains("states no normal appearance stream"),
        "and the refusal says which of preserve's conditions failed: {because}"
    );

    // And the loss is still available to an operator who would rather the annotation simply went.
    let authorised = Authorisations {
        forbidden_annotation: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let output = output.expect("the authorised loss converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let removed = &conversion(&report).removed_annotations;
    assert_eq!(
        removed.first().and_then(|gone| gone.appearance),
        None,
        "and the report says it drew nothing of its own"
    );
}

/// Everything this conversion may lose, for a test whose subject is not which loss.
fn every_loss() -> Authorisations {
    Authorisations {
        image_smoothing: true,
        metadata_property: true,
        annotation_printing: true,
        jpeg2000_colour_fallback: true,
        signature_assertion: true,
        forbidden_annotation: true,
        interactive_behaviour: false,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        metadata_packet: false,
        field_appearances: false,
        xfa_form: false,
        embedded_file: false,
        transfer_function: false,
        halftone_name: false,
        halftone: false,
        overprint_mode: false,
        language_identifier: false,
        machine_face: false,
        substitute_stretch: false,
        glyphs_from_to_unicode: false,
        unknown_character: false,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: false,
        page_as_image: false,
        tagging_of_photographed_pages: false,
        optional_content_of_photographed_pages: false,
        page_not_held: false,
        page_not_held_stated: false,
        recovered_structure_stated: false,
        layout_from_this_viewer: false,
        content_as_drawn: false,
        undecodable_stream: false,
        unreadable_program: false,
        stand_in_face: false,
        actual_text_private_use: false,
        type3_width_as_drawn: false,
        ascii_data_as_decoded: false,
        tagging_of_preserved_marks: false,
        tagging_of_preserved_marks_stated: false,
        damaged_data_as_decoded: false,
        font_maps_as_read: false,
        cmyk_by_formula: false,
        grey_as_the_press_black: false,
        printed_rendition: false,
        postscript_for_print: false,
        unmapped_structure_type: false,
        unmapped_structure_type_stated: false,
        associated_file_relationship: false,
        unselected_appearance: false,
        cid_to_gid_map_as_read: false,
        unshown_codes_re_split: false,
        refused_map_as_drawn: false,
        counter_control_hint: false,
        unheld_cmap_entries: false,
        unshown_damaged_program: false,
        destination_profile_replaced: false,
        picture_incomplete: false,
        picture_incomplete_stated: false,
        program_redrawn: false,
        program_redrawn_stated: false,
        stand_in_outlines: false,
    }
}

#[test]
fn an_annotation_the_removal_takes_away_is_not_owed_an_appearance() {
    // ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 ask an appearance dictionary of the
    // annotations a *conforming file* holds, and section 6.3.1 strikes `Screen` by name in both —
    // so the annotation this document fails the appearance row at is one the conversion takes off
    // the page, and the output has no place for the row to fail at. Until `doc/adr/1105` the
    // preparation asked §12.5.6.18 for artwork it does not state and refused the whole document
    // over an annotation it was about to delete.
    //
    // No appearance could be constructed for it either way: §12.5.6.18 states no artwork for a
    // screen annotation once Errata Collection 3's Issue #42 strikes the sentence about one
    // without an `/AP`, and puts nothing in its place (ADR 2818 section 7).
    let source = a_sound_annotation("Screen", None);
    let target = Target::Four(Flavour::Plain);
    let subtype_row = "annotations/subtype-defined-in-iso-32000-2";
    let appearance_row = "annotations/appearance-dictionary-present-from-base-standard";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == appearance_row),
        "the fixture fails the appearance row, or this test asserts nothing about it"
    );

    // Authorising nothing is unchanged, which is what an *Ask* means: both rows are the removal's
    // question, and neither is answered until it is.
    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, appearance_row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        },
        "the appearance row's places are the removal's, so its question is the removal's too"
    );

    let (report, output) = convert(&source, target, every_loss());
    assert_eq!(
        decision(&report, appearance_row),
        Decision::Authorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        }
    );
    assert_eq!(
        decision(&report, subtype_row),
        Decision::Authorised {
            losses: Losses::one(Loss::ForbiddenAnnotation),
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        },
        "and it is the same answer the section 6.3.1 row gives, because it is the same act"
    );
    let output = output.expect("the authorised removal converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        conversion(&report).appearances.is_empty(),
        "nothing was constructed: {:?}",
        conversion(&report).appearances
    );
}

#[test]
fn an_annotation_the_removal_leaves_behind_still_owes_the_appearance_it_cannot_have() {
    // **Trap 13's control, and it must stop.** The test above says a document whose every
    // appearance place goes with the removal converts; without this one, a preparation that
    // simply stopped asking for appearances at all would pass it. Here a `Stamp` — a subtype
    // ISO 19005-4 section 6.3.1 admits — stands beside the `Screen`, with no appearance and none
    // derivable, so the row still fails at a place the output will hold and the document is
    // refused with every loss authorised.
    let source = Conforming {
        page: "/Annots [6 0 R 7 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Screen /Rect [20 30 60 70] /F 4 >>".to_owned(),
            "<< /Type /Annot /Subtype /Stamp /Rect [10 10 90 90] /F 4 /Name /Approved >>"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let appearance_row = "annotations/appearance-dictionary-present-from-base-standard";

    let (report, output) = convert(&source, target, every_loss());
    assert!(
        output.is_none(),
        "one annotation stays and cannot be given the appearance the clause asks for"
    );
    let Decision::Refused(Because::TheFence(because)) = decision(&report, appearance_row) else {
        panic!(
            "the appearance row is refused: {:?}",
            decision(&report, appearance_row)
        );
    };
    // §12.5.6.12 states no artwork for a stamp's legend, so nothing was drawn at all — which is a
    // different refusal from a construction that put marks down and owed an entry beside them,
    // and the sentence a person reads is the difference.
    assert!(
        because.contains("states no artwork"),
        "the refusal names the clause's silence rather than a partial rendering: {because}"
    );
}

#[test]
fn an_appearance_drawn_as_far_as_its_entries_reach_is_refused_as_partial() {
    // **The other half of that calibration.** `doc/adr/1105` split one refusal into two, and a
    // split whose second arm nothing reaches is a split that says nothing. §12.5.6.9's polyline
    // may state its shape as Table 181's `/Path`, a sequence of curves the construction draws;
    // the same table gives the subtype a `/LE`, placed on "the first and last pairs of
    // coordinates in the Vertices array", which a `/Path` replaces — so the endings are owed
    // beside marks that were drawn, which is the shape this arm is for. (A polygon's `/LE` is
    // not read at all: Table 181 makes it "meaningful only for polyline annotations", ADR 1784.)
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /PolyLine /Rect [10 10 90 90] /F 4 \
             /Path [[20 20] [80 20] [80 80]] /C [0 0 1] /LE [/OpenArrow /None] >>"
                .to_owned(),
        ],
        contents: Some(paints_in_device_rgb()),
        ..Conforming::default()
    }
    .build();
    let appearance_row = "annotations/appearance-dictionary-present-from-base-standard";

    let (report, output) = convert(&source, Target::Four(Flavour::Plain), every_loss());
    assert!(output.is_none(), "a partial rendering is not frozen in");
    let Decision::Refused(Because::TheFence(because)) = decision(&report, appearance_row) else {
        panic!(
            "the appearance row is refused: {:?}",
            decision(&report, appearance_row)
        );
    };
    assert!(
        because.contains("construct only in part"),
        "and this one is the partial rendering, not the clause's silence: {because}"
    );
}

/// The authorisation `doc/pdf-a-conversion-limits.md` section 3.3 asks for, and nothing else.
fn behaviour_authorised() -> Authorisations {
    Authorisations {
        interactive_behaviour: true,
        encryption: false,
        page_boundary: false,
        hidden_annotation: false,
        appearance_states: false,
        automatic_states: false,
        ..Authorisations::default()
    }
}

#[test]
fn a_launch_action_goes_and_the_actions_behind_it_stay() {
    // ISO 19005-2 section 6.5.1 and ISO 19005-4 section 6.6.1 forbid a `Launch` action by name.
    // §12.6.2's Table 196 makes `/Next` "[t]he next action or sequence of actions that shall be
    // performed after the action represented by this dictionary", and a `Named` action performing
    // `NextPage` is one both parts leave permitted — so what the removal may take is the `Launch`
    // and not the page turn behind it.
    let source = Conforming {
        catalog: "/OpenAction 6 0 R".to_owned(),
        objects: vec![
            "<< /Type /Action /S /Launch /F (calc.exe) /Next 7 0 R >>".to_owned(),
            "<< /Type /Action /S /Named /N /NextPage >>".to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, "actions/no-launch-multimedia-or-form-actions"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::InteractiveBehaviour),
            rewrite: Rewrite::ForbiddenActionRemoved,
        }
    );

    let (report, output) = convert(&source, target, behaviour_authorised());
    assert_eq!(
        decision(&report, "actions/no-launch-multimedia-or-form-actions"),
        Decision::Authorised {
            losses: Losses::one(Loss::InteractiveBehaviour),
            rewrite: Rewrite::ForbiddenActionRemoved,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let text = String::from_utf8_lossy(&output);
    assert!(!text.contains("/Launch"), "the forbidden action is gone");
    assert!(
        text.contains("/NextPage"),
        "and the action its /Next performed after it is not: {text}"
    );
    let removed = &conversion(&report).removed_actions;
    assert_eq!(removed.len(), 1, "one action went: {removed:?}");
    assert_eq!(removed[0].entry, "OpenAction");
    assert_eq!(removed[0].what, "a Launch action");
}

#[test]
fn a_trans_action_in_a_widgets_additional_actions_goes_at_part_four() {
    // ISO 19005-4 section 6.6.1 forbids a `Trans` action by name, and section 6.6.3 admits a
    // widget's `/AA` — so what goes is the action its `/Fo` names and nothing else. The shape is
    // veraPDF's `6-6-1-t01-fail-m`: a field merged into its widget (§12.7.4.1), reached both from
    // `/Fields` and from the page's `/Annots`, with the `/AA` written directly into it.
    let source = Conforming {
        page: "/Annots [7 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [7 0 R] >>".to_owned(),
        objects: vec![
            "<< /S /Trans /Trans << /D 3 /Dm /V /M /O /S /Split >> >>".to_owned(),
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (b) /Rect [0 0 10 10] /F 4 \
             /P 3 0 R /AA << /Fo 6 0 R >> /AP << /N << /On 8 0 R >> >> /AS /On >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\nstream\n\nendstream"
                .to_owned(),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source, target, behaviour_authorised());
    assert_eq!(
        decision(&report, "actions/no-launch-multimedia-or-form-actions"),
        Decision::Authorised {
            losses: Losses::one(Loss::InteractiveBehaviour),
            rewrite: Rewrite::ForbiddenActionRemoved,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let text = String::from_utf8_lossy(&output);
    assert!(
        !text.contains("/Trans"),
        "the forbidden action is gone: {text}"
    );
    let removed = &conversion(&report).removed_actions;
    assert_eq!(removed.len(), 1, "one action went: {removed:?}");
    assert_eq!(removed[0].entry, "AA /Fo");
    assert_eq!(removed[0].what, "a Trans action");
}

#[test]
fn a_page_additional_actions_dictionary_goes_under_part_two_and_is_pruned_under_part_four() {
    // ISO 19005-2 section 6.5.2 forbids `/AA` on a page outright. ISO 19005-4 section 6.6.3
    // admits only §12.6.3's Table 197 annotation triggers there, and Table 198's `/O` is not one
    // of them — so both parts take this entry away, by two different rules and with the same
    // effect on a page whose only trigger is `/O`.
    let page_action = "<< /Type /Action /S /Named /N /NextPage >>".to_owned();
    for (target, fixture, requirement) in [
        (
            Target::Two(Level::B),
            Conforming::part_two(),
            "actions/no-additional-actions-dictionary",
        ),
        (
            Target::Four(Flavour::Plain),
            Conforming::default(),
            "actions/additional-actions-outside-widgets-hold-only-annotation-triggers",
        ),
    ] {
        let source = Conforming {
            page: "/AA << /O 6 0 R >>".to_owned(),
            objects: vec![page_action.clone()],
            ..fixture
        }
        .build();
        let (report, output) = convert(&source, target, behaviour_authorised());
        assert_eq!(
            decision(&report, requirement),
            Decision::Authorised {
                losses: Losses::one(Loss::InteractiveBehaviour),
                rewrite: Rewrite::AdditionalActionsRemoved,
            },
            "{target}"
        );
        let output = output.expect("authorised, so it converts");
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        assert!(
            !String::from_utf8_lossy(&output).contains("/AA"),
            "{target}: an /AA left with nothing in it goes with its last entry"
        );
    }
}

#[test]
fn a_widget_loses_its_action_entry_and_keeps_everything_else() {
    // ISO 19005-2 section 6.4.1 and ISO 19005-4 section 6.4.1 forbid the `/A` entry itself on a
    // widget annotation or field dictionary, rather than an action type — so the chain behind it
    // goes with it, and the annotation's own appearance does not.
    let source = Conforming {
        page: "/Annots [7 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [7 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Action /S /Named /N /NextPage >>".to_owned(),
            "<< /Type /Annot /Subtype /Widget /FT /Btn /T (b) /Rect [0 0 10 10] /F 4 \
             /A 6 0 R /AP << /N << /Off 8 0 R >> >> /AS /Off >>"
                .to_owned(),
        ],
        ..Conforming::default()
    };
    let mut source = source;
    source.objects.push(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
    );
    let source = source.build();
    let target = Target::Four(Flavour::Plain);

    let (report, output) = convert(&source, target, behaviour_authorised());
    assert_eq!(
        decision(&report, "forms/no-action-on-widget-or-field"),
        Decision::Authorised {
            losses: Losses::one(Loss::InteractiveBehaviour),
            rewrite: Rewrite::WidgetActionEntryRemoved,
        }
    );
    let output = output.expect("authorised, so it converts");
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("/Subtype /Widget"),
        "the annotation stays; only its action goes: {text}"
    );
    assert!(
        !text.contains("/NextPage"),
        "and so does the chain behind the entry the clause forbids: {text}"
    );
    let removed = &conversion(&report).removed_actions;
    assert_eq!(removed.len(), 1, "one entry went: {removed:?}");
    assert_eq!(removed[0].entry, "A");
    assert_eq!(removed[0].holder, "a widget annotation");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one end-to-end preservation fixture and its file, relationship and association controls"
)]
fn a_widgets_action_goes_and_the_forms_values_are_kept_as_xfdf_at_four_f() {
    // ISO 19005-4 section 6.4.1: a processor that removes the actions and keeps a form's values
    // keeps them as an XFDF embedded file whose relationship is FormData. The held XFDF text has
    // a `value` element and no element for a widget's or a field's action, so the file holds the
    // values the fields state, nested as their `/Kids` nest, and the action is still removed
    // (`doc/adr/9407`). The expected text is that document's section 2: `xfdf` with
    // `xml:space="preserve"`, `fields`, one `field` per `/T`, and `value` for `/V`, escaped by its
    // *String encoding conventions* and with the newline its `value` element makes a line feed.
    let source = Conforming {
        page: "/Annots [8 0 R 9 0 R]".to_owned(),
        catalog: "/AcroForm << /Fields [7 0 R 11 0 R 13 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /Action /S /Named /N /NextPage >>".to_owned(),
            "<< /T (person) /Kids [8 0 R 9 0 R] >>".to_owned(),
            "<< /Type /Annot /Subtype /Widget /Parent 7 0 R /FT /Tx /T (name) \
             /V (A & B <c>\\r\\nline) /Rect [0 0 10 10] /F 4 /A 6 0 R /AP << /N 10 0 R >> >>"
                .to_owned(),
            "<< /Type /Annot /Subtype /Widget /Parent 7 0 R /FT /Btn /T (agreed) /V /Yes \
             /AS /Yes /Rect [0 20 10 30] /F 4 /AP << /N << /Yes 10 0 R /Off 10 0 R >> >> >>"
                .to_owned(),
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << >> /Length 0 >>\n\
             stream\n\nendstream"
                .to_owned(),
            // §7.9.3's text stream as a text field's value, and a value that is no text at all.
            "<< /FT /Tx /T (long) /V 12 0 R >>".to_owned(),
            "<< /Length 13 >>\nstream\nstreamed text\nendstream".to_owned(),
            "<< /FT /Tx /T (odd) /V 7 >>".to_owned(),
        ],
        // Table 45 requires the associated file's stream to carry the document's own date.
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::F);
    let config =
        "[site.\"forms/no-action-on-widget-or-field\"]\nremedy = \"preserve\"\nas = \"xfdf\"\n";
    let plan = plan_from(config, target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert_eq!(
        decision(&report, "forms/no-action-on-widget-or-field"),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::WidgetActionEntryRemoved,
            warns: pdf_archive_convert::PRESERVED_AS_XFDF,
        },
        "the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        !String::from_utf8_lossy(&output).contains("/NextPage"),
        "the action is out of the widget"
    );

    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the name dictionary");
    let tree = document.get_key(names, "EmbeddedFiles");
    let tree = tree.as_dict().expect("the EmbeddedFiles tree");
    let entries = document.get_key(tree, "Names");
    let entries = entries.as_array().expect("one Names node");
    assert_eq!(
        entries
            .first()
            .and_then(pdf_syntax::object::Object::as_string),
        Some(b"form-data.xfdf".as_slice())
    );
    let specification = document.resolve(entries.get(1).expect("the value"));
    let specification = specification.as_dict().expect("a file specification");
    assert_eq!(
        document
            .get_key(specification, "AFRelationship")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"FormData".to_vec()),
        "ISO 19005-4 section 6.4.1's relationship"
    );
    let files = document.get_key(specification, "EF");
    let files = files.as_dict().expect("Table 43's EF");
    let embedded = document.get_key(files, "F");
    let embedded = embedded
        .as_stream()
        .expect("§7.11.4's embedded file stream");
    let bytes = document
        .decoded_stream_data(embedded)
        .expect("the attachment decodes");
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n\
         <fields>\n\
         <field name=\"person\">\n\
         <field name=\"name\"><value>A &amp; B &lt;c&gt;&#xA;line</value></field>\n\
         <field name=\"agreed\"><value>Yes</value></field>\n\
         </field>\n\
         <field name=\"long\"><value>streamed text</value></field>\n\
         <field name=\"odd\"></field>\n\
         </fields>\n\
         </xfdf>\n",
        "the fields as their /Kids nest them, each with the value it states"
    );
    let associated = document.get_key(&catalog, "AF");
    let associated = associated.as_array().expect("catalog /AF");
    assert_eq!(
        associated
            .first()
            .map(|association| document.resolve(association)),
        Some(pdf_syntax::object::Object::Dictionary(
            specification.clone()
        )),
        "catalog /AF names the same file specification as EmbeddedFiles"
    );
    let attached = &conversion(&report).attached;
    assert_eq!(attached.len(), 1, "one file attached: {attached:?}");
    let row = attached.first().expect("the attachment");
    assert_eq!(row.site, "forms/no-action-on-widget-or-field");
    assert_eq!(row.relationship, "FormData");
    assert!(
        row.description.contains("5 fields and the 3 values")
            && row
                .description
                .contains("nor 1 value(s) that could not be read as text"),
        "the report names what moved, and the value that did not: {}",
        row.description
    );
    let removed = &conversion(&report).removed_actions;
    assert_eq!(removed.len(), 1, "and what did not: {removed:?}");
}

#[test]
fn an_ecmascript_action_part_four_permits_is_left_where_part_two_removes_it() {
    // ISO 19005-2 section 6.5.1 forbids a JavaScript action; ISO 19005-4 section 6.6.2 permits
    // one and moves the restriction onto when a processor may run it. The same document is
    // therefore converted by taking the action out for one target and by changing nothing for
    // the other, which is the catalogue's *retarget that is better than any remedy*.
    let script = "<< /Type /Action /S /JavaScript /JS (app.alert\\(1\\)) >>".to_owned();
    let two = Conforming {
        catalog: "/OpenAction 6 0 R".to_owned(),
        objects: vec![script.clone()],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&two, Target::Two(Level::B), behaviour_authorised());
    assert_eq!(
        decision(&report, "actions/no-javascript-action"),
        Decision::Authorised {
            losses: Losses::one(Loss::InteractiveBehaviour),
            rewrite: Rewrite::ForbiddenActionRemoved,
        }
    );
    let output = output.expect("authorised, so it converts");
    assert!(
        !String::from_utf8_lossy(&output).contains("/JavaScript"),
        "part 2 admits no such action anywhere in the file"
    );

    let four = Conforming {
        catalog: "/OpenAction 6 0 R".to_owned(),
        objects: vec![script],
        ..Conforming::default()
    }
    .build();
    let report = holds(&four, Target::Four(Flavour::Plain));
    assert_eq!(
        report.verdict(),
        Verdict::Conforms,
        "part 4 permits it outright:\n{}",
        report.render()
    );
}

#[test]
fn the_document_level_script_tree_goes_whole_under_part_two() {
    // §7.7.4's Table 32 makes the name dictionary's `/JavaScript` a name tree mapping strings
    // to document-level ECMAScript actions (Issue #214 strikes the second *name*), so a part 2
    // target admits no entry of it at all and the key goes rather than its leaves being edited
    // one at a time.
    let source = Conforming {
        catalog: "/Names << /JavaScript << /Names [(one) 6 0 R] >> >>".to_owned(),
        objects: vec!["<< /Type /Action /S /JavaScript /JS (app.alert\\(1\\)) >>".to_owned()],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, behaviour_authorised());
    let output = output.expect("authorised, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        !String::from_utf8_lossy(&output).contains("/JavaScript"),
        "the tree the clause names is what goes"
    );
    let removed = &conversion(&report).removed_actions;
    assert!(
        removed.iter().any(|row| row.entry == "Names /JavaScript"),
        "and the report names it: {removed:?}"
    );
}

#[test]
fn a_content_streams_odd_hexadecimal_string_gains_the_digit_the_base_standard_assumed() {
    // ISO 19005-2 section 6.1.6 and ISO 19005-4 section 6.1.5 forbid an odd number of digits, and
    // each attaches a NOTE saying the rule removes the base standard's provision for a missing
    // final one. §7.3.4.3 states that provision — "the final digit shall be assumed to be 0" —
    // and its EXAMPLE 2 spells the consequence, so `<901FA>` already *is* the three bytes 90 1F
    // A0 and writing the `0` changes nothing a reader computes. doc/adr/1176 is the argument.
    let source = Conforming {
        contents: Some((
            String::new(),
            b"/Span << /Alt <901FA> >> BDC\nEMC\n".to_vec(),
        )),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    assert!(
        holds(&source, target)
            .failures()
            .any(|judgement| judgement.id == "file-structure/hexadecimal-string-digits"),
        "the fixture fails the rule it is about"
    );

    let (report, output) = convert(&source, target, Authorisations::default());
    assert_eq!(
        decision(&report, "file-structure/hexadecimal-string-digits"),
        Decision::Mechanical(Rewrite::HexadecimalDigitCompleted),
        "nothing is lost, so nobody is asked"
    );
    let output = output.expect("a mechanical rewrite writes a file");
    let after = holds(&output, target);
    assert_eq!(after.verdict(), Verdict::Conforms, "{}", after.render());

    let converted = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&converted);
    let page = pages.get(0).expect("one page");
    let contents = converted.get_key(&page.dict, "Contents");
    let stream = contents.as_stream().expect("one content stream");
    let data = converted
        .decoded_stream_data(stream)
        .expect("it decodes again");
    assert!(
        String::from_utf8_lossy(&data).contains("<901FA0>"),
        "the digit §7.3.4.3 assumed is now written down: {}",
        String::from_utf8_lossy(&data)
    );
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4: two definitions of one ink.
//
// The `supply` `doc/pdf-a-mitigations.md` section 4.2 calls the model case, built in `doc/adr/1188`.
// ISO 32000-2 §8.6.6.4 is why it cannot be mechanical: on an additive device a `Separation` "never
// applies a process colourant directly; it always reverts to the alternate colour space", so the
// two definitions paint the tint two different colours and nothing in the file says which its
// producer meant.
// --------------------------------------------------------------------------------------------

/// A fixture defining one spot colourant twice, with two different sampled tint transforms.
///
/// `second_uses` decides how many of the file's `Separation` arrays state the *second* definition,
/// which is what separates `winner = "first"` from `winner = "most-used"`.
fn a_colourant_defined_twice(second_uses: usize) -> Vec<u8> {
    a_colourant_defined_twice_in(Conforming::default(), second_uses)
}

/// [`a_colourant_defined_twice`] in the conforming shell `base`, a part's own.
fn a_colourant_defined_twice_in(base: Conforming, second_uses: usize) -> Vec<u8> {
    let tint = "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8 \
                /Length 2";
    let gray = "[/CalGray << /WhitePoint [0.9505 1.0 1.089] >>]";
    // Objects 6 and up are `objects`, and the two function streams follow them as
    // `binary_objects` — so with one array plus `second_uses` of the other the functions sit at
    // 6 + 1 + second_uses and the one after it.
    let first_function = second_uses.saturating_add(7);
    let second_function = first_function.saturating_add(1);
    let mut objects = vec![format!("[/Separation /Spot {gray} {first_function} 0 R]")];
    let mut spaces = "/CS0 6 0 R".to_owned();
    for index in 0..second_uses {
        objects.push(format!("[/Separation /Spot {gray} {second_function} 0 R]"));
        let _ = write!(
            spaces,
            " /CS{} {} 0 R",
            index.saturating_add(1),
            index.saturating_add(7)
        );
    }
    // Every space the fixture states is drawn through, because ISO 19005-2 section 6.2.2 puts a
    // named resource nothing references outside the requirement's population altogether — a
    // fixture whose second definition nothing draws with would be testing the exemption.
    let mut content = String::new();
    for index in 0..=second_uses {
        let _ = writeln!(content, "/CS{index} cs 0 sc");
    }
    Conforming {
        resources: format!("/ColorSpace << {spaces} >>"),
        objects,
        binary_objects: vec![stream(tint, &[0x00, 0xff]), stream(tint, &[0xff, 0x00])],
        contents: Some((format!("/Length {}", content.len()), content.into_bytes())),
        ..base
    }
    .build()
}

/// The configuration answering the separation site with one of the two words.
fn a_separation_configuration(winner: &str) -> String {
    format!(
        "[site.\"graphics/separations-of-one-name-agree\"]\nremedy = \"supply\"\n\
         winner = \"{winner}\"\n"
    )
}

#[test]
fn a_colourant_defined_two_ways_is_refused_by_name_until_somebody_chooses() {
    // The default, and `doc/rfc/0007` section 1's rule: a site absent from the configuration stops.
    let (report, output) = to_part_four(&a_colourant_defined_twice(1));
    assert!(
        matches!(
            decision(&report, "graphics/separations-of-one-name-agree"),
            Decision::Refused(_)
        ),
        "nothing in the file says which definition its producer meant"
    );
    assert!(output.is_none(), "and a refusal writes no file");
}

#[test]
fn the_first_definition_wins_where_the_configuration_says_so_and_the_report_names_it() {
    let target = Target::Four(Flavour::Plain);
    let plan = plan_from(&a_separation_configuration("first"), target);
    let (report, output) = convert_with_plan(&a_colourant_defined_twice(1), &plan);
    let decided = decision(&report, "graphics/separations-of-one-name-agree");
    let Decision::Configured { kind, rewrite, .. } = decided else {
        panic!("the operator's configuration answered it: {decided:?}");
    };
    assert_eq!(kind, pdf_archive_convert::RemedyKind::Supply);
    assert_eq!(rewrite, Rewrite::SeparationAgreed);

    let output = output.expect("the document converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    // The one definition left in the file is the producer's own first one: its samples are 00 ff,
    // and the loser's ff 00 is referred to by nothing.
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(the_tint_samples(&document), vec![vec![0x00, 0xff]]);

    let conversion = &report.conversion;
    assert_eq!(conversion.supplied.len(), 1, "one colourant was decided");
    assert!(
        conversion.supplied[0].subject.contains("Spot"),
        "the report names the ink: {:?}",
        conversion.supplied[0]
    );
    assert!(
        conversion.supplied[0].value.contains("first"),
        "and which of its definitions won: {:?}",
        conversion.supplied[0]
    );
}

#[test]
fn most_used_keeps_the_definition_the_file_states_oftenest_rather_than_the_earliest() {
    // The two words have to be able to disagree, or one of them is decoration: this file states
    // the second definition twice and the first once, so `most-used` keeps what `first` would drop.
    let target = Target::Four(Flavour::Plain);
    let plan = plan_from(&a_separation_configuration("most-used"), target);
    let (report, output) = convert_with_plan(&a_colourant_defined_twice(2), &plan);
    let output = output.expect("the document converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(the_tint_samples(&document), vec![vec![0xff, 0x00]]);
    let conversion = &report.conversion;
    assert!(
        conversion.supplied[0].value.contains("most-used"),
        "{:?}",
        conversion.supplied[0]
    );
}

#[test]
fn a_supply_that_names_no_winner_leaves_the_requirement_refused() {
    // `Configuration::unbuilt`'s reading, and the same one an empty `media-types` table gets: an
    // operator who has not yet stated the fact has stated no fact, so the site keeps its refusal
    // rather than making the profile unloadable.
    let target = Target::Four(Flavour::Plain);
    let text = "[site.\"graphics/separations-of-one-name-agree\"]\nremedy = \"supply\"\n";
    let plan = plan_from(text, target);
    let (report, output) = convert_with_plan(&a_colourant_defined_twice(1), &plan);
    assert!(output.is_none(), "no file is written");
    assert!(matches!(
        decision(&report, "graphics/separations-of-one-name-agree"),
        Decision::Refused(_)
    ));
}

#[test]
fn a_colourant_defined_two_ways_is_refused_at_part_two_as_at_part_four() {
    // Both parts state section 6.2.4.4 alike, so the default is the same refusal at 2b: the two
    // tint transforms paint the tint differently and the file says nothing about which it meant.
    let twice = a_colourant_defined_twice_in(Conforming::part_two(), 1);
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&twice, &plan_from("", target));
    assert!(
        matches!(
            decision(&report, "graphics/separations-of-one-name-agree"),
            Decision::Refused(_)
        ),
        "{:?}",
        decision(&report, "graphics/separations-of-one-name-agree")
    );
    assert!(output.is_none(), "and a refusal writes no file");
}

/// Two `Separation` arrays naming one ink with the same alternate space and the same tint
/// transform, which differ only in how they are written: the first states the alternate space
/// directly and the function's samples plain, the second refers to the alternate space (object 8)
/// and hex-encodes the samples (object 10). `base` is the target's conforming shell.
fn a_colourant_written_two_ways_alike(base: Conforming) -> Vec<u8> {
    let gray = "[/CalGray << /WhitePoint [0.9505 1.0 1.089] >>]";
    let tint = "/FunctionType 0 /Domain [0 1] /Range [0 1] /Size [2] /BitsPerSample 8";
    let content = "/CS0 cs 0 sc\n/CS1 cs 1 sc\n";
    Conforming {
        resources: "/ColorSpace << /CS0 6 0 R /CS1 7 0 R >>".to_owned(),
        objects: vec![
            format!("[/Separation /Spot {gray} 9 0 R]"),
            "[/Separation /Spot 8 0 R 10 0 R]".to_owned(),
            gray.to_owned(),
        ],
        binary_objects: vec![
            stream(&format!("{tint} /Length 2"), &[0x00, 0xff]),
            stream(
                &format!("{tint} /Filter /ASCIIHexDecode /Length 5"),
                b"00FF>",
            ),
        ],
        contents: Some((
            format!("/Length {}", content.len()),
            content.as_bytes().to_vec(),
        )),
        ..base
    }
    .build()
}

#[test]
fn a_colourant_written_two_ways_alike_is_carried_at_both_parts() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.4.4 compare the PDF objects and set aside both
    // compression and whether an object is direct or indirect, so these two arrays agree: the row
    // is met, nothing is chosen, and the file is written at either part with both arrays as the
    // producer wrote them.
    for (base, target) in [
        (Conforming::part_two(), Target::Two(Level::B)),
        (Conforming::default(), Target::Four(Flavour::Plain)),
    ] {
        let (report, output) = convert_with_plan(
            &a_colourant_written_two_ways_alike(base),
            &plan_from("", target),
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{target:?}: {}",
            held.render()
        );
        assert!(
            report
                .conversion
                .supplied
                .iter()
                .all(|supplied| !supplied.subject.contains("Spot")),
            "{target:?}: no definition was chosen"
        );
    }
}

/// Every distinct sampled tint transform the document's `Separation` arrays reach.
///
/// The samples rather than the object numbers, because the conversion renumbers everything: what
/// is being asserted is *which definition* survived, and a function stream's own bytes are what
/// says which one it is.
fn the_tint_samples(document: &Document) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for number in document.xref().object_numbers() {
        let object = document.get(ObjectId::new(number, 0));
        let Some(items) = object.as_array() else {
            continue;
        };
        let is_separation = items
            .first()
            .map(|entry| document.resolve(entry))
            .and_then(|entry| entry.as_name().map(|name| name.as_bytes() == b"Separation"))
            .unwrap_or(false);
        if !is_separation {
            continue;
        }
        let Some(transform) = items.get(3).map(|entry| document.resolve(entry)) else {
            continue;
        };
        let Some(stream) = transform.as_stream() else {
            continue;
        };
        let Some(bytes) = document.decoded_stream_data(stream) else {
            continue;
        };
        let bytes = bytes.to_vec();
        if !out.contains(&bytes) {
            out.push(bytes);
        }
    }
    out
}

// ------------------------------------------------------------------------------------------
// `--font`: a program the operator names, embedded where no shipped face covers the document.
// ADR 1209.
// ------------------------------------------------------------------------------------------

/// Every glyph's origin in a page's display list, in the order the page draws them.
///
/// **What "no glyph moves" is measured on.** ISO 32000-2 §9.2.4 makes the font dictionary's own
/// widths what positions each glyph — "enables a PDF processor to determine glyph positioning
/// without having to look inside the font program" — so a conversion that changes which face
/// draws a glyph while keeping the dictionary's numbers must leave every origin where it was.
/// The outlines themselves differ, of course, because they are a different face's; what is
/// asserted is the placement.
fn glyph_origins(bytes: &[u8]) -> Vec<(i64, i64)> {
    let document =
        Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("the document opens");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("the one page");
    let mut out = Vec::new();
    let interpreted = pdf_model::interpret(&document, &page);
    collect_origins(interpreted.display_list.commands(), &mut out);
    out
}

/// One display list's fill and stroke origins, in order, rounded to a thousandth of a unit.
///
/// Rounded because two runs place a glyph with the same matrix arrived at by the same arithmetic
/// but not necessarily the same rounding; a thousandth of a text space unit is the tolerance ISO
/// 19005-2 section 6.2.11.5 itself uses for two statements of one advance.
#[expect(
    clippy::cast_possible_truncation,
    reason = "test code: a glyph origin is a page coordinate in user-space units, which a \
              thousandth of is nowhere near an i64's range; the rounding is the comparison's \
              tolerance and the cast is what makes two runs comparable at all"
)]
fn collect_origins(commands: &[pdf_render::Command], out: &mut Vec<(i64, i64)>) {
    for command in commands {
        match command {
            pdf_render::Command::Fill { transform, .. }
            | pdf_render::Command::Stroke { transform, .. } => {
                let placed = transform.apply(pdf_render::geom::Point::new(0.0, 0.0));
                out.push((
                    (f64::from(placed.x) * 1000.0).round() as i64,
                    (f64::from(placed.y) * 1000.0).round() as i64,
                ));
            }
            pdf_render::Command::Group { commands, .. } => collect_origins(commands, out),
            pdf_render::Command::Shaped { object, .. } => {
                collect_origins(std::slice::from_ref(object), out);
            }
            _ => {}
        }
    }
}

/// A plan that embeds one named program for one `/BaseFont`.
fn a_supplied_font(target: Target, base_font: &str, program: &[u8]) -> ArchivePlan {
    let mut supplied = std::collections::BTreeMap::new();
    supplied.insert(base_font.to_owned(), std::sync::Arc::from(program.to_vec()));
    ArchivePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        target,
        authorised: Authorisations::default(),
        profile: None,
        press: None,
        substitute_fonts: true,
        supplied_fonts: supplied,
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
        external_data: std::collections::BTreeMap::new(),
        clock: pdf_archive_convert::Clock::System,
        source_modified: None,
        envelope: None,
    }
}

#[test]
fn a_program_the_operator_names_is_embedded_and_reported_as_theirs() {
    // ISO 19005-2 section 6.2.11.4.1 admits only a font program that may lawfully be embedded
    // for unlimited, universal rendering, and ISO 32000-2 §9.9.1 makes that a fact about a
    // licence: "One of the conditions may be that the font program cannot be embedded, in which
    // case it should not be incorporated into a PDF file." Nothing in a document states it, so
    // naming the file is the operator's statement — and the report has to say so (ADR 1209).
    //
    // The width the fixture states is the face's own, which is section 4.9's *first* metric
    // route: nothing inside the program is touched.
    let source = a_font_stating("667", false);
    let plan = a_supplied_font(Target::Two(Level::B), "LiberationSans", LIBERATION_SANS);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "what was written is held to the target again"
    );
    let substituted = &conversion(&report).substituted;
    let font = substituted.first().expect("the one font");
    assert_eq!(
        (font.requested.as_str(), font.authority),
        (
            "LiberationSans",
            pdf_archive_convert::FaceAuthority::Operator
        ),
        "the face is the operator's and the report says whose it is: {substituted:?}"
    );
    let supplied = &conversion(&report).supplied;
    assert!(
        supplied
            .iter()
            .any(|fact| fact.site == "fonts/font-programs-embedded"),
        "doc/rfc/0007 section 5b.1: a supply is named beside the requirement it answered: \
         {supplied:?}"
    );
    assert!(
        conversion(&report)
            .recorded
            .as_ref()
            .is_some_and(|recorded| recorded.contains("operator")),
        "and the output's own xmpMM:History records whose authority the face was in"
    );
}

#[test]
fn a_supplied_program_keeps_every_advance_and_every_glyph_where_the_page_put_it() {
    // The invariant ADR 1200 section 4 names and ADR 1209 builds: the program's advances are
    // restated to the numbers the file already states, never the other way round.
    // `doc/pdf-a-conversion-limits.md` section 4.9 calls restating `/Widths` **never**, because
    // ISO 32000-2 §9.2.4 makes those numbers what positions every glyph on the line.
    //
    // The fixture states 600 where the face itself states 667, so this is section 4.9's *second*
    // route — the program is rewritten — and it is the case where a mistake would move text.
    let source = a_font_stating("600", false);
    let plan = a_supplied_font(Target::Two(Level::B), "LiberationSans", LIBERATION_SANS);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the document converts");
    assert_eq!(
        stated_widths(&output),
        stated_widths(&source),
        "the dictionary's widths are the producer's, untouched — section 4.9's route 3 is never"
    );
    assert_eq!(
        glyph_origins(&output),
        glyph_origins(&source),
        "and every glyph is drawn where the content stream put it"
    );
    let font = conversion(&report)
        .substituted
        .first()
        .expect("the one font");
    assert_eq!(
        font.route,
        pdf_archive_convert::MetricRoute::RestatedProgram,
        "the program was restated rather than the dictionary: {font:?}"
    );
}

#[test]
fn a_program_named_for_another_font_is_not_reached_and_the_shipped_face_answers() {
    no_face_of_this_machine();
    // **A supply is never a default** (`doc/questions/A55`'s rule, applied to this remedy): a
    // `--font` naming a /BaseFont this document does not state changes nothing, and the font the
    // document *does* state takes ISO 19005-2 section 6.2.11.4.1's shipped-face route exactly as
    // it would have without the flag.
    let source = a_font_stating("667", false);
    let plan = ArchivePlan {
        authorised: the_face_losses_authorised(),
        ..a_supplied_font(Target::Two(Level::B), "Garamond", LIBERATION_SANS)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_some(), "the document converts");
    let font = conversion(&report)
        .substituted
        .first()
        .expect("the one font");
    assert_eq!(
        font.authority,
        pdf_archive_convert::FaceAuthority::Shipped,
        "the face is the shipped one: {font:?}"
    );
    assert!(
        conversion(&report).supplied.is_empty(),
        "and nothing was supplied, so nothing is recorded as the operator's"
    );
}

#[test]
fn a_subset_tag_does_not_hide_the_font_an_operator_named() {
    // §9.9.2: a subset's `/BaseFont` "shall begin with a tag followed by a plus sign (+) followed
    // by the PostScript name of the font from which the subset was created", and the tag "shall
    // consist of exactly six uppercase letters; the choice of letters is arbitrary". An operator
    // cannot be expected to know which six this producer chose, so the name after the plus sign
    // is what a `--font` matches on.
    let source = a_font_stating("667", false)
        .windows(1)
        .map(|byte| byte[0])
        .collect::<Vec<u8>>();
    let tagged = String::from_utf8_lossy(&source)
        .replace("/LiberationSans", "/ABCDEF+LiberationSans")
        .into_bytes();
    let plan = a_supplied_font(Target::Two(Level::B), "LiberationSans", LIBERATION_SANS);
    let (report, _) = convert_with_plan(&tagged, &plan);
    let font = conversion(&report)
        .substituted
        .first()
        .expect("the one font");
    assert_eq!(
        font.authority,
        pdf_archive_convert::FaceAuthority::Operator,
        "the tag is passed over and the operator's program is the one embedded: {font:?}"
    );
}

// ------------------------------------------------------------------------------------------
// `tool = "resolve-external"`: the bytes a URL-named stream points at, fetched by the
// operator's own program. ADR 1209, into the seam ADR 1199 built.
// ------------------------------------------------------------------------------------------

#[test]
fn a_url_named_stream_asks_for_the_fetch_and_hands_the_program_the_specification() {
    // **`doc/questions/A54`'s shape, at this site.** `apply` opens no path and no socket, so the
    // first pass returns the invocation as data. What travels to the program is the file
    // specification the *document* wrote — on standard input, because `doc/rfc/0007` section 4.1
    // keeps everything document-derived out of `args`.
    let source = a_document_whose_stream_names_a_url(
        "http://example.invalid/logo.dat",
        Packet::Identification,
    );
    let plan = plan_from(
        &a_resolve_configuration("/bin/cat", ""),
        Target::Four(Flavour::Plain),
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "nothing has been fetched yet");
    assert_eq!(
        report.report.requested.len(),
        1,
        "one stream, one invocation"
    );
    let request = &report.report.requested[0];
    assert_eq!(request.site, "file-structure/no-external-stream-data");
    assert_eq!(
        String::from_utf8_lossy(&request.input),
        "http://example.invalid/logo.dat",
        "the specification the document wrote is what the program is handed"
    );
    assert!(
        request.args.is_empty(),
        "and nothing document-derived is in the argument vector: {:?}",
        request.args
    );
}

#[test]
fn what_the_fetch_returned_is_written_into_the_stream_and_recorded_as_fetched() {
    // The second pass, a pure function of what came back (RFC 0002 section 9). §7.3.8.2's Table 5
    // is the whole rewrite: the external file's bytes where the stream's own were, and the keys
    // that pointed off the file's edge gone.
    // The catalog names no metadata stream, so ISO 19005-4 section 6.7.3's identification is
    // being written anyway: the file's own xmpMM:History is written where the packet is, and a
    // conversion that touches no packet has nowhere to record anything.
    let source =
        a_document_whose_stream_names_a_url("http://example.invalid/logo.dat", Packet::Unnamed);
    let mut plan = plan_from(
        &a_resolve_configuration("/bin/cat", ""),
        Target::Four(Flavour::Plain),
    );
    let fetched = b"% what the locator pointed at\n";
    plan.tool_outputs.insert(pdf_transform::tool::ToolResult {
        id: "file-structure/no-external-stream-data/6/0".to_owned(),
        outcome: pdf_transform::tool::ToolOutcome::Produced,
        output: std::sync::Arc::from(fetched.to_vec()),
        stderr: String::new(),
        program: std::path::PathBuf::from("/bin/cat"),
        digest: "0".repeat(64),
    });
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the document converts once the bytes are in hand");
    assert_eq!(
        holds(&output, Target::Four(Flavour::Plain)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    let written = String::from_utf8_lossy(&output).into_owned();
    assert!(
        written.contains("% what the locator pointed at"),
        "the fetched bytes are inside the file"
    );
    assert!(!written.contains("/FS /URL"), "and the locator is gone");
    let resolved = &conversion(&report).resolved;
    assert_eq!(resolved.len(), 1, "one fetch, one row: {resolved:?}");
    assert_eq!(resolved[0].names, "http://example.invalid/logo.dat");
    assert!(
        written.contains(pdf_archive_convert::FETCHED_BY_THE_OPERATORS_TOOL),
        "and the output's own xmpMM:History says the data came from outside the document"
    );
}

#[test]
fn data_fetched_for_a_source_already_claiming_its_target_is_recorded_in_its_history() {
    // The same fetch, the catalog now naming the identification packet part 4 asks: no rewrite a
    // requirement asked for writes the packet, and the entry saying the data came from outside the
    // document is written all the same (`doc/adr/1209`, ADR 8701).
    let source = a_document_whose_stream_names_a_url(
        "http://example.invalid/logo.dat",
        Packet::Identification,
    );
    let mut plan = plan_from(
        &a_resolve_configuration("/bin/cat", ""),
        Target::Four(Flavour::Plain),
    );
    plan.tool_outputs.insert(pdf_transform::tool::ToolResult {
        id: "file-structure/no-external-stream-data/6/0".to_owned(),
        outcome: pdf_transform::tool::ToolOutcome::Produced,
        output: std::sync::Arc::from(b"% what the locator pointed at\n".to_vec()),
        stderr: String::new(),
        program: std::path::PathBuf::from("/bin/cat"),
        digest: "0".repeat(64),
    });
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the document converts once the bytes are in hand");
    assert_eq!(conversion(&report).resolved.len(), 1);
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains(pdf_archive_convert::FETCHED_BY_THE_OPERATORS_TOOL),
        "the history says the data came from outside the document\n{packet}"
    );
}

#[test]
fn a_preserve_at_the_external_data_site_with_no_tool_is_an_error_naming_what_is_missing() {
    // `doc/rfc/0007` section 3: a configuration whose remedy this converter cannot carry out is
    // an error naming both rather than a line quietly ignored. There is nothing in the document
    // to preserve the data *from*, so the tool is not optional here.
    let text = "[site.\"file-structure/no-external-stream-data\"]\nremedy = \"preserve\"\n";
    let error = pdf_archive_convert::Configuration::read(text, Target::Four(Flavour::Plain))
        .expect_err("a preserve with no tool");
    let said = error.to_string();
    assert!(
        said.contains("fetch") || said.contains("tool"),
        "the error names what is missing: {said}"
    );
}

#[test]
fn the_external_data_site_stays_in_the_enumeration_although_its_answer_is_mechanical() {
    // **The wrinkle `doc/adr/1199` recorded and `doc/adr/1209` closes.** `--remedy-sites` lists
    // the sites a configuration has something to say about, and this one's answer is
    // `Mechanical` — so it had dropped off the listing while URL-named streams went on being
    // refused and `keep-everything.toml`'s answer for it went on being counted as not carried
    // out. A `Mechanical` answer conditional on what a caller supplies is still a site.
    let sites = pdf_archive_convert::sites(Target::Four(Flavour::Plain));
    let site = sites
        .iter()
        .find(|site| site.requirement == "file-structure/no-external-stream-data")
        .expect("the site is enumerable");
    assert!(
        site.takes_a_fetched_file,
        "and the listing says a declared tool answers it"
    );
    assert_eq!(
        site.conditional,
        Some(pdf_archive_convert::Conditional::CallerSuppliesTheBytes),
        "with what the built answer waits on said in the listing"
    );
}

// ------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.1.13's page boundaries, answered by §14.11.2.1's own defaults.
// ADR 1210.
// ------------------------------------------------------------------------------------------

/// One byte string replaced by another of exactly the same length.
///
/// Equal length because a fixture's cross-reference offsets are taken when it is built: a
/// substitution of a different length would leave every object after it unreachable, and the test
/// would then be about the damage rather than about the requirement.
fn replacing(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len(), "the offsets have to stay right");
    let at = bytes
        .windows(from.len())
        .position(|window| window == from)
        .expect("the fixture states it");
    let mut out = bytes.to_vec();
    let end = at
        .checked_add(to.len())
        .expect("the fixture fits in memory");
    out[at..end].copy_from_slice(to);
    out
}

/// A PDF/A-2b document whose page states the given boundary entries.
///
/// The fixture's own media box is `[0 0 200 200]`, which is inside section 6.1.13's range of 3 to
/// 14 400, so the only failures are the ones a test writes into `boxes`.
fn a_page_stating_boundaries(boxes: &str) -> Vec<u8> {
    Conforming {
        page: boxes.to_owned(),
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_over_sized_crop_box_the_media_box_already_clipped_is_removed_losing_nothing() {
    // §14.11.2.1: "If the bounds of the crop, trim, bleed or art box extends outside of the
    // bounds of the media box, a processor shall treat the box as its intersection with the
    // media box." So a crop box of 14 402 units over a media box of 4 *is* the media box to
    // every conforming reader — and §7.7.3.3's Table 31 makes the entry optional with
    // §14.11.2.1's default "the page's media box". The two are the same rectangle, so the entry
    // carried nothing a reader used (ADR 1210).
    let source = a_page_stating_boundaries("/CropBox [0 0 14402 14402]");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(&report, "implementation-limits/page-boundary-sizes"),
        Decision::Mechanical(Rewrite::PageBoundaryRemoved),
        "removing an entry a reader was already ignoring loses nothing"
    );
    let output = output.expect("the document converts");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    assert!(
        !String::from_utf8_lossy(&output).contains("CropBox"),
        "the entry is gone and the default states the boundary"
    );
    let removed = &conversion(&report).removed_boundaries;
    assert_eq!(removed.len(), 1, "one entry, one row: {removed:?}");
    assert!(
        removed[0].costs_nothing() && removed[0].removed,
        "and the row says the rectangle did not move: {:?}",
        removed[0]
    );
}

#[test]
fn a_crop_box_too_small_for_the_limit_moves_what_a_reader_shows_and_needs_authorising() {
    // The other half of the predicate. A crop box of 2 units fails section 6.1.13's minimum of 3,
    // and §14.11.2.1's default for an absent crop box is the *media* box — so removing the entry
    // makes a reader show and clip to a different region. That is a loss, and the caller
    // authorises it by name (ADR 1210).
    let source = a_page_stating_boundaries("/CropBox [0 0 2 2]");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(&report, "implementation-limits/page-boundary-sizes"),
        Decision::Unauthorised {
            losses: Losses::one(Loss::PageBoundary),
            rewrite: Rewrite::PageBoundaryRemoved
        },
        "a reader would clip to a different region, so nobody does it silently"
    );
    assert!(
        output.is_none(),
        "and no file is written until it is asked for"
    );

    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PageBoundary);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    let output = output.expect("the document converts once the loss is authorised");
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    let removed = &conversion(&report).removed_boundaries;
    assert!(
        removed.iter().any(|row| !row.costs_nothing()),
        "and the report names the rectangle that moved: {removed:?}"
    );
}

#[test]
fn a_media_box_outside_the_limit_keeps_the_catalogues_none() {
    // §7.7.3.3's Table 31 makes `/MediaBox` **required** and §14.11.2.1 gives it no default, so
    // there is nothing to fall back to: the routes are rescaling the page, which moves every
    // mark on it, and tiling it, which composes pages nobody produced. Both are on the far side
    // of ADR 0816's fence, and the catalogue's original *none* stands for this entry alone.
    // The fixture's own `/MediaBox` is the one that has to fail, and a second entry appended
    // after it would be a duplicate key rather than a replacement — so the value is substituted
    // for one of exactly the same length, which leaves every cross-reference offset right.
    let source = Conforming::part_two().build();
    let source = replacing(
        &source,
        b"/MediaBox [0 0 200 200]",
        b"/MediaBox [0 0 2 20000]",
    );
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert!(output.is_none(), "no file is written");
    let Decision::Refused(because) = decision(&report, "implementation-limits/page-boundary-sizes")
    else {
        panic!("a failing media box is refused by name");
    };
    assert!(
        because.sentence().contains("MediaBox"),
        "and the refusal names the entry it could not remove: {because:?}"
    );
}

// ------------------------------------------------------------------------------------------
// §9.9's Table 124, the two rows a supplied program reaches that a shipped face cannot: an
// sfnt carrying a `CFF ` table under a Type1 dictionary, and a composite font's descendant.
// ADRs 1221 and 1222.
// ------------------------------------------------------------------------------------------

/// One of this program's compiled-in bare CFF faces, which is name-keyed.
const FOXIT_SERIF: &[u8] = include_bytes!("../../../data/standard-fonts/FoxitSerif.pfb");

/// A CFF-flavoured OpenType face built around a bare CFF program.
///
/// §9.9's Table 124 admits an sfnt under a `Type1` font dictionary through its `OpenType` row:
///
/// > A Type1 font dictionary or CIDFontType0 CIDFont dictionary, if the embedded font program
/// > contains a "CFF " table without CIDFont operators. In addition to the "CFF " table, the font
/// > program shall include the "cmap" table.
///
/// and adds that "not all tables are required in the font file, as described for each type of
/// font dictionary that can include this entry". So the wrapper carries the two tables the row
/// names, plus the `head`, `hhea`, `hmtx` and `maxp` an sfnt reader needs before it can state an
/// em square, a glyph count or an advance. **Every number in those four is read out of the `CFF `
/// table itself**, so the container describes the program it wraps and asserts nothing of its own
/// — which is what makes this a fixture rather than a font this file invented.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: an advance read out of a CFF is a non-negative design-unit integer \
              already, and the round-trip through f32 is the reader's own answer type"
)]
fn cff_flavoured_opentype(cff: &[u8]) -> Vec<u8> {
    let units = pdf_font::cff::units_per_em(cff).expect("a compiled-in face states its em");
    let count = u16::try_from(pdf_font::cff::glyph_count(cff).expect("it states a glyph count"))
        .expect("a compiled-in face holds fewer than 65 536 glyphs");
    let every: Vec<u16> = (0..count).collect();
    let advances = pdf_font::cff::advances(cff, &every).expect("its charstrings read");

    let mut hmtx = Vec::with_capacity(usize::from(count) * 4);
    for advance in &advances {
        let design = advance.unwrap_or(0.0).max(0.0).round() as u16;
        hmtx.extend_from_slice(&design.to_be_bytes());
        hmtx.extend_from_slice(&0i16.to_be_bytes());
    }

    // `head`, ISO/IEC 14496-22: version 1.0, the format's own magic number, and the em square.
    let mut head = vec![0u8; 54];
    head[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
    head[12..16].copy_from_slice(&0x5F0F_3CF5_u32.to_be_bytes());
    head[18..20].copy_from_slice(&(units as u16).to_be_bytes());
    // `hhea`: version 1.0, and `numberOfHMetrics` as its last field.
    let mut hhea = vec![0u8; 36];
    hhea[0..4].copy_from_slice(&0x0001_0000_u32.to_be_bytes());
    hhea[34..36].copy_from_slice(&count.to_be_bytes());
    // `maxp`: the version a CFF-flavoured font states, and the glyph count.
    let mut maxp = 0x0000_5000_u32.to_be_bytes().to_vec();
    maxp.extend_from_slice(&count.to_be_bytes());

    let mut tables = vec![
        (b"CFF ", cff.to_vec()),
        (b"cmap", unicode_cmap(cff)),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", hmtx),
        (b"maxp", maxp),
    ];
    tables.sort_by_key(|(tag, _)| **tag);
    sfnt(*b"OTTO", &tables)
}

/// A `cmap` mapping each Latin letter to the glyph the CFF's own charset gives its name.
///
/// Format 12, because its groups are a list of (first code, last code, first glyph) and need no
/// segment arithmetic; the Adobe Glyph List names a Latin letter's glyph by the letter itself, so
/// the name this looks up is the character. A glyph called `uFFFD` is mapped as the letter U+0416.
fn unicode_cmap(cff: &[u8]) -> Vec<u8> {
    let pdf_font::cff::CodeToGlyph::Named(keyed) =
        pdf_font::cff::CodeToGlyph::read(cff).expect("a compiled-in face parses")
    else {
        panic!("a compiled-in face is name-keyed");
    };
    let mut groups: Vec<(u32, u16)> = Vec::new();
    for character in ('A'..='Z').chain('a'..='z') {
        if let Some(glyph) = keyed.by_name.get(character.to_string().as_str()) {
            groups.push((u32::from(character), *glyph));
        }
    }
    groups.extend(keyed.by_name.get("uFFFD").map(|glyph| (0x0416, *glyph)));
    groups.sort_unstable();
    let mut subtable = 12_u16.to_be_bytes().to_vec();
    subtable.extend_from_slice(&0_u16.to_be_bytes());
    let length = u32::try_from(
        groups
            .len()
            .checked_mul(12)
            .and_then(|span| span.checked_add(16))
            .expect("a few dozen groups"),
    )
    .expect("a few dozen groups");
    subtable.extend_from_slice(&length.to_be_bytes());
    subtable.extend_from_slice(&0_u32.to_be_bytes());
    subtable.extend_from_slice(
        &u32::try_from(groups.len())
            .expect("a few dozen")
            .to_be_bytes(),
    );
    for (character, glyph) in groups {
        subtable.extend_from_slice(&character.to_be_bytes());
        subtable.extend_from_slice(&character.to_be_bytes());
        subtable.extend_from_slice(&u32::from(glyph).to_be_bytes());
    }
    // One encoding record, the Unicode one: platform 3, encoding 10.
    let mut out = 0_u16.to_be_bytes().to_vec();
    out.extend_from_slice(&1_u16.to_be_bytes());
    out.extend_from_slice(&3_u16.to_be_bytes());
    out.extend_from_slice(&10_u16.to_be_bytes());
    out.extend_from_slice(&12_u32.to_be_bytes());
    out.extend_from_slice(&subtable);
    out
}

/// An sfnt container holding `tables`, which must be in the ascending tag order a directory is in.
fn sfnt(version: [u8; 4], tables: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(tables.len()).expect("a fixture of a few tables");
    let selector = 15_u32
        .checked_sub(count.leading_zeros())
        .expect("at least one table");
    let search = 16_u16
        .checked_mul(
            1_u16
                .checked_shl(selector)
                .expect("a fixture of a few tables"),
        )
        .expect("a fixture of a few tables");
    let header = 12_usize
        .checked_add(16_usize.checked_mul(tables.len()).expect("a few tables"))
        .expect("a few tables");
    let mut out = version.to_vec();
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&search.to_be_bytes());
    out.extend_from_slice(&u16::try_from(selector).expect("a few tables").to_be_bytes());
    out.extend_from_slice(
        &count
            .checked_mul(16)
            .and_then(|span| span.checked_sub(search))
            .expect("a fixture of a few tables")
            .to_be_bytes(),
    );
    let mut body: Vec<u8> = Vec::new();
    for (tag, data) in tables {
        let length = u32::try_from(data.len()).expect("a fixture of small tables");
        let at = u32::try_from(header.checked_add(body.len()).expect("a fixture this size"))
            .expect("a fixture this size");
        out.extend_from_slice(*tag);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&at.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
        body.extend_from_slice(data);
        while !body.len().is_multiple_of(4) {
            body.push(0);
        }
    }
    out.extend_from_slice(&body);
    out
}

/// The `/F1` font dictionary of a converted file's one page, found through the page's resources.
///
/// **Navigated rather than numbered**: the serializer writes the objects in its own order, so an
/// object number read out of the fixture is not one to look for in what came out.
fn font_resource(held: &Document) -> pdf_syntax::object::Dictionary {
    let page = pdf_model::Pages::new(held).get(0).expect("the one page");
    let resources = held
        .get_key(&page.dict, "Resources")
        .as_dict()
        .cloned()
        .expect("the page's resources");
    let fonts = held
        .get_key(&resources, "Font")
        .as_dict()
        .cloned()
        .expect("its font resources");
    held.get_key(&fonts, "F1")
        .as_dict()
        .cloned()
        .expect("the one font")
}

/// A PDF/A-2 fixture whose one font is a `Type1` dictionary stating `widths` and no program.
///
/// §9.9's Table 124 opens three keys to a `Type1` dictionary and every one of them carries
/// Compact Font Format, which is what makes this fixture the one that tells the table's rows
/// apart: the same document takes a CFF-flavoured face and refuses a `glyf`-based one.
fn a_type1_font_stating(widths: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /FoxitSerif /FirstChar 65 \
                 /LastChar 65 /Widths [{widths}] /FontDescriptor 7 0 R \
                 /Encoding /WinAnsiEncoding >>"
            ),
            "<< /Type /FontDescriptor /FontName /FoxitSerif /Flags 34 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_sfnt_carrying_a_cff_table_goes_under_a_type1_dictionary_as_table_124_says() {
    // §9.9's Table 124, the `FontFile3` `OpenType` row: "A Type1 font dictionary or CIDFontType0
    // CIDFont dictionary, if the embedded font program contains a "CFF " table without CIDFont
    // operators. In addition to the "CFF " table, the font program shall include the "cmap"
    // table." So the descriptor names `/FontFile3` and the stream dictionary says `OpenType`,
    // which Table 125 requires of it: "The name shall be Type1C for Type 1 compact fonts,
    // CIDFontType0C for Type 0 compact CIDFonts, or OpenType for OpenType fonts."
    //
    // The fixture states a width the face does not, so the program is restated — section 4.9's
    // second metric route, and the one where a mistake would move the page's text.
    let source = a_type1_font_stating("600");
    let plan = a_supplied_font(
        Target::Two(Level::B),
        "FoxitSerif",
        &cff_flavoured_opentype(FOXIT_SERIF),
    );
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the document converts");
    let held = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    let descriptor = held
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("the font descriptor");
    let stream = held
        .get_key(&descriptor, "FontFile3")
        .as_stream()
        .cloned()
        .expect("Table 124's key for a CFF-carrying sfnt under a Type1 dictionary");
    assert!(
        held.get_key(&descriptor, "FontFile").is_null()
            && held.get_key(&descriptor, "FontFile2").is_null(),
        "and Table 124 admits at most one of the three keys"
    );
    assert_eq!(
        held.get_key(&stream.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"OpenType".to_vec()),
        "Table 125's /Subtype names the format of the program the key carries"
    );
    assert_eq!(
        stated_widths(&output),
        stated_widths(&source),
        "the dictionary's widths are the producer's, untouched — section 4.9's route 3 is never"
    );
    assert_eq!(
        glyph_origins(&output),
        glyph_origins(&source),
        "and every glyph is drawn where the content stream put it"
    );
    let font = conversion(&report)
        .substituted
        .first()
        .expect("the one font");
    assert_eq!(
        (font.authority, font.route),
        (
            pdf_archive_convert::FaceAuthority::Operator,
            pdf_archive_convert::MetricRoute::RestatedProgram
        ),
        "the face is the operator's and its program was restated: {font:?}"
    );
}

#[test]
fn a_glyf_face_is_refused_under_a_type1_dictionary_because_table_124_opens_no_key_to_it() {
    // The other half of the row above, and the one that decides what a person is told to do next.
    // Every key §9.9's Table 124 opens to a `Type1` or `MMType1` dictionary carries Compact Font
    // Format — `/FontFile` a Type 1 program, `/FontFile3` `/Type1C` a bare CFF, `/FontFile3`
    // `/OpenType` an sfnt whose "CFF " table has a Top DICT without CIDFont operators — so a
    // TrueType-flavoured face is admitted by none of them however complete it is. Naming another
    // file of the same face does not help, and the refusal has to say so.
    let source = a_type1_font_stating("600");
    let plan = a_supplied_font(Target::Two(Level::B), "FoxitSerif", LIBERATION_SANS);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("the pairing Table 124 does not state is a refusal by name");
    };
    assert!(
        because.sentence().contains("glyf table") && because.sentence().contains("CFF-flavoured"),
        "the refusal names the pairing and what resolves it: {}",
        because.sentence()
    );
}

/// A PDF/A-2 fixture whose one font is a composite one with `Identity-H` and no program.
///
/// §9.7.4.2 puts a composite font's program in the *descendant* `CIDFont`'s descriptor, so the
/// fixture states the descendant as an object of its own: object 9, with object 7 its descriptor.
/// The page shows the two-byte code 0x0024, which `Identity-H` makes CID 36 — §9.7.5.2's own
/// mapping, so which glyph is meant is the standard's answer rather than this fixture's.
fn a_composite_font_stating(encoding: &str, descendant: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0024> Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /{encoding} \
                 /DescendantFonts [8 0 R] >>"
            ),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
                 /FontDescriptor 7 0 R /DW 1000 {descendant} >>"
            ),
        ],
        // Object 9: a §9.7.4.2 CID-to-glyph map, for the test that asks what becomes of one.
        binary_objects: vec![stream("/Length 74", &[0_u8; 74])],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn a_composite_fonts_program_goes_into_its_descendants_descriptor_under_the_identity_mapping() {
    // §9.7.4.2 makes a CID an index into the glyphs of the font that defined it, so a supplied
    // program goes into the *descendant* CIDFont's descriptor and the advances to restate it
    // against are §9.7.4.3's `/W` and `/DW` rather than a `/Widths` array. Table 115 then makes
    // `/CIDToGIDMap` "(Required for Type 2 CIDFonts with embedded font programs)", and `Identity`
    // is what the CIDs of an `Identity-H` CMap were already being read as.
    let source = a_composite_font_stating("Identity-H", "");
    let plan = a_supplied_font(Target::Two(Level::B), "LiberationSans", LIBERATION_SANS);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the document converts");
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let descendant = held
        .resolve(
            held.get_key(&font_resource(&held), "DescendantFonts")
                .as_array()
                .and_then(|array| array.first())
                .expect("§9.7.6.2's one-element array"),
        )
        .as_dict()
        .cloned()
        .expect("the descendant CIDFont");
    let descriptor = held
        .get_key(&descendant, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("the descendant's descriptor");
    assert!(
        held.get_key(&descriptor, "FontFile2").as_stream().is_some(),
        "Table 124's key for a glyf program under a CIDFontType2 dictionary"
    );
    assert_eq!(
        held.get_key(&descendant, "CIDToGIDMap")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Identity".to_vec()),
        "Table 115's entry, required the moment a Type 2 CIDFont carries a program"
    );
    assert_eq!(
        held.resolve(&held.get_key(&descendant, "DW")).as_number(),
        Some(1000.0),
        "and the dictionary's own advance is untouched: §9.2.4 makes it what positions the glyph"
    );
    let font = conversion(&report)
        .substituted
        .first()
        .expect("the one font");
    assert_eq!(
        font.authority,
        pdf_archive_convert::FaceAuthority::Operator,
        "the program is the operator's, and the report says whose it is: {font:?}"
    );
}

#[test]
fn a_composite_font_whose_producer_wrote_its_own_cid_to_gid_map_is_refused_by_name() {
    // §9.7.4.2, of a Type 2 CIDFont whose program is *not* embedded: the `/CIDToGIDMap` entry
    // "shall be ignored, since it is not meaningful to refer to glyph indices in an external font
    // program". So this file's map is a table no reader has used, written for a program that was
    // never here — and embedding one would turn it on over glyphs it was not written for.
    let source = a_composite_font_stating("Identity-H", "/CIDToGIDMap 9 0 R");
    // At level A, which admits no page kept as a picture.
    let plan = a_supplied_font(Target::Two(Level::A), "LiberationSans", LIBERATION_SANS);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
        panic!("a map this converter may not honour is a refusal by name");
    };
    assert!(
        because.sentence().contains("CIDToGIDMap"),
        "the refusal names the entry it will not honour: {}",
        because.sentence()
    );
    // At level B the page, whose codes name no character, waits for the loss of its picture.
    let plan = a_supplied_font(Target::Two(Level::B), "LiberationSans", LIBERATION_SANS);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "no file is written");
    let Decision::Unauthorised { losses, .. } = decision(&report, "fonts/font-programs-embedded")
    else {
        panic!("the photograph waits for its authorisation");
    };
    assert!(losses.iter().eq([Loss::TextAsImage]), "{}", losses.words());
}

/// A page carrying one annotation with the flags and appearance dictionary a test wants.
///
/// The same shape as [`a_sound_annotation`] with a subtype every part admits, so the only
/// requirement a test's own entries make fail is the one it is about.
fn an_annotation_stating(flags: &str, appearance: &str) -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F {flags} /AP {appearance} >>"
        )],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                marks.len()
            ),
            marks,
        )],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn an_annotation_its_producer_hid_goes_only_with_authorisation() {
    // ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 require the Print flag set and
    // Hidden, Invisible, NoView and ToggleNoView clear, and offer nothing to write in place of an
    // /F that says otherwise. `doc/adr/1234`: the other future is showing the annotation, which
    // puts a mark on a page its producer kept it off, so removal is what is built.
    // §12.5.3's Table 167 makes 2 the Hidden bit, and with Print clear this /F fails both halves.
    // The annotation states a /Contents, text a reader could be given: one that gives nothing and
    // that nothing in the file can show is removed at no cost (ADR 6200,
    // `a_hidden_annotation_nothing_can_show_is_removed_without_a_profile`).
    let source = an_annotation_stating("2 /Contents (a note)", "<< /N 7 0 R >>");
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/printable-and-visible";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "the fixture fails the flag rule before anything is converted"
    );

    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::HiddenAnnotation),
            rewrite: Rewrite::HiddenAnnotationRemoved,
        }
    );

    let authorised = Authorisations {
        hidden_annotation: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, row),
        Decision::Authorised {
            losses: Losses::one(Loss::HiddenAnnotation),
            rewrite: Rewrite::HiddenAnnotationRemoved,
        }
    );
    let output = output.expect("the authorised loss converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    // What went is named, with the flags its producer wrote, because an annotation that is gone
    // leaves nothing in the output to notice.
    let removed = &conversion(&report).removed_annotations;
    assert_eq!(removed.len(), 1, "one annotation went: {removed:?}");
    let gone = removed.first().expect("the removed annotation");
    assert_eq!(gone.subtype, "Square");
    assert_eq!(gone.page, 0);
    assert_eq!(gone.flags, Some(2), "the /F its producer wrote");

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    assert!(
        held.get_key(&page.dict, "Annots").is_null(),
        "the page's only annotation was the one its producer hid"
    );
}

#[test]
fn an_annotation_whose_flags_the_parts_admit_is_not_removed() {
    // Trap 13's calibration at this fixture: the test above says the removal fires on an /F of 2,
    // and this says it does not fire on an /F of 4, which §12.5.3's Table 167 makes Print alone —
    // exactly what both parts' section 6.3.2 asks for.
    let source = an_annotation_stating("4", "<< /N 7 0 R >>");
    let target = Target::Four(Flavour::Plain);
    assert!(
        !holds(&source, target)
            .failures()
            .any(|failed| failed.id == "annotations/printable-and-visible"),
        "/F 4 sets Print and none of the four the parts forbid"
    );
    let (_, output) = to_part_four(&source);
    let output = output.expect("the colour requirement is answered without an authorisation");
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    assert!(
        !held.get_key(&page.dict, "Annots").is_null(),
        "so the annotation is still on the page"
    );
}

/// The shipped `keep-everything` profile, read as an operator installs it.
fn keep_everything() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/profiles/keep-everything.toml");
    std::fs::read_to_string(&path).expect("the shipped profile is readable")
}

/// A part 2 page carrying one annotation with the flags and appearance dictionary a test wants.
fn a_part_two_annotation_stating(flags: &str, appearance: &str) -> Vec<u8> {
    let marks = b"0 0 40 40 re f\n";
    Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![format!(
            "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F {flags} /AP {appearance} >>"
        )],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length {}",
                marks.len()
            ),
            marks,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn keep_everything_shows_an_annotation_its_producer_hid_and_the_output_validates() {
    // ISO 19005-2 section 6.3.2 requires the Print flag set and Hidden, Invisible, NoView and
    // ToggleNoView clear. `doc/pdf-a-conversion-limits.md` section 3.7's second future is showing
    // the annotation, and `preserve` at the site is how a configuration chooses it
    // (`doc/adr/1285`). §12.5.3's Table 167 makes 2 the Hidden bit, 4 Print and 64 ReadOnly, so
    // /F 66 is Hidden and ReadOnly with Print clear, and the value written keeps ReadOnly:
    // (66 | 4) with 2 cleared is 68.
    let source = a_part_two_annotation_stating("66", "<< /N 7 0 R >>");
    let target = Target::Two(Level::B);
    let row = "annotations/printable-and-visible";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "the fixture fails the flag rule before anything is converted"
    );
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!("the profile's preserve answers the site");
    };
    assert_eq!(rewrite, Rewrite::HiddenAnnotationShown);
    let output = output.expect("the annotation is shown and the file is written");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "the validator is the converter's oracle"
    );
    let shown = &conversion(&report).shown_annotations;
    assert_eq!(shown.len(), 1, "one annotation was shown: {shown:?}");
    assert_eq!((shown[0].stated, shown[0].written), (66, 68));
    assert!(
        conversion(&report).removed_annotations.is_empty(),
        "and nothing was removed"
    );

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    let annotations = held.get_key(&page.dict, "Annots");
    let annotation = annotations
        .as_array()
        .and_then(|listed| listed.first())
        .and_then(pdf_syntax::Object::as_reference)
        .expect("the annotation is still on the page");
    assert_eq!(
        held.get_key_of(annotation, "F"),
        Some(pdf_syntax::Object::Integer(68))
    );
}

#[test]
fn a_preserve_at_the_flag_site_with_a_placement_is_an_error_naming_it() {
    // `doc/adr/1285`: at this site the word is the whole answer, so a placement key would be one
    // this converter read and ignored.
    let text = "[site.\"annotations/printable-and-visible\"]\nremedy = \"preserve\"\n\
                placement = \"append\"\n";
    let error = pdf_archive_convert::Configuration::read(text, Target::Two(Level::B))
        .expect_err("a placement here is not built");
    assert!(error.to_string().contains("placement"), "{error}");
}

/// A part 2 page drawing one form `XObject` that names a page of another file through `/Ref`.
fn a_reference_xobject() -> Vec<u8> {
    let proxy = b"0 0 50 50 re f\n";
    Conforming {
        resources: "/XObject << /X 6 0 R >>".to_owned(),
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 50 50] \
                 /Ref << /F (imported.pdf) /Page 0 >> /Length {}",
                proxy.len()
            ),
            proxy,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn keep_everything_keeps_a_reference_xobjects_proxy_and_the_output_validates() {
    // ISO 19005-2 section 6.2.9.2 forbids a reference XObject; §8.10.4.1 makes the form "serve as
    // a proxy that should be processed by a PDF processor when the referenced content is not
    // available". So the entry goes, the form stays, and the report names what it pointed at.
    let source = a_reference_xobject();
    let target = Target::Two(Level::B);
    let row = "graphics/no-reference-xobjects";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "the fixture fails the rule before anything is converted"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        output.is_none(),
        "with no configuration the site is refused"
    );
    assert!(matches!(decision(&report, row), Decision::Refused(_)));

    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!("the profile's preserve answers the site");
    };
    assert_eq!(rewrite, Rewrite::ReferenceXObjectProxied);
    let output = output.expect("the proxy is kept and the file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let proxied = &conversion(&report).proxied_references;
    assert_eq!(proxied.len(), 1, "{proxied:?}");
    assert_eq!(proxied[0].file.as_deref(), Some("imported.pdf"));
    assert_eq!(proxied[0].page.as_deref(), Some("0"));

    // The form is still drawn, with the producer's own proxy bytes.
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    let resources = held.get_key(&page.dict, "Resources");
    let xobjects = resources
        .as_dict()
        .map(|dict| held.get_key(dict, "XObject"))
        .expect("the page's resources");
    let form = xobjects
        .as_dict()
        .and_then(|dict| dict.get("X"))
        .and_then(pdf_syntax::Object::as_reference)
        .expect("the form is still a resource");
    let pdf_syntax::Object::Stream(form) = held.get(form) else {
        panic!("the form is a stream");
    };
    assert!(form.dict.get("Ref").is_none(), "the pointer went");
    assert_eq!(
        held.get_key(&form.dict, "Subtype"),
        pdf_syntax::Object::Name(pdf_syntax::object::Name::new(&b"Form"[..]))
    );
}

/// A part 2 page showing text, in rendering mode 3, through a composite font naming `cmap`.
///
/// Mode 3 because ISO 19005-2 section 6.2.11.4.1's NOTE 2 exempts a font used only there from
/// being embedded, so the only requirement the fixture's font fails is the `CMap` one it is about.
/// The descendant describes Adobe-Japan1 at `supplement`.
fn a_composite_font_naming(cmap: &str, supplement: u32) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT 3 Tr /F1 12 Tf 10 100 Td <00003042> Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /Type0 /BaseFont /KozMinPr6N-Regular /Encoding /{cmap} \
                 /DescendantFonts [8 0 R] >>"
            ),
            "<< /Type /FontDescriptor /FontName /KozMinPr6N-Regular /Flags 4 \
             /FontBBox [-437 -340 1147 1317] /ItalicAngle 0 /Ascent 880 /Descent -120 \
             /CapHeight 742 /StemV 80 >>"
                .to_owned(),
            format!(
                "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /KozMinPr6N-Regular \
                 /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement {supplement} >> \
                 /FontDescriptor 7 0 R /DW 1000 >>"
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The `CMap` a converted document's one composite font names, as its output holds it.
fn encoding_of_the_font(bytes: Vec<u8>) -> pdf_syntax::Object {
    let held = Document::open_with_limits(bytes, Limits::DEFAULT).expect("the output opens");
    let font = font_resource(&held);
    held.get_key(&font, "Encoding")
}

#[test]
fn both_lower_bound_profiles_keep_a_reference_xobjects_proxy() {
    // ADR 8903: a host supplies no referenced file by default (ADR 1101), so the window and a
    // print both draw the proxy, and keeping it with the `Ref` entry gone loses nothing either
    // profile's yardstick counts.
    let source = a_reference_xobject();
    let target = Target::Two(Level::B);
    let row = "graphics/no-reference-xobjects";
    for name in ["as-shown", "at-least-a-scan"] {
        let text = pdf_archive_convert::profiles::named(name)
            .expect("a shipped profile")
            .text;
        let (report, output) = convert_with_plan(&source, &plan_from(text, target));
        let Decision::Configured { rewrite, .. } = decision(&report, row) else {
            panic!("{name}'s preserve answers the site");
        };
        assert_eq!(rewrite, Rewrite::ReferenceXObjectProxied, "{name}");
        let output = output.unwrap_or_else(|| panic!("{name} writes the file"));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{name}"
        );
        let proxied = &conversion(&report).proxied_references;
        assert_eq!(proxied.len(), 1, "{name}: {proxied:?}");
        assert_eq!(proxied[0].file.as_deref(), Some("imported.pdf"), "{name}");
    }
}

#[test]
fn keep_everything_embeds_a_published_cmap_the_file_names_and_the_output_validates() {
    // ISO 19005-2 section 6.2.11.3.3 requires a CMap off the base standard's list to be embedded.
    // `UniJIS-UTF32-H` is Adobe's, published and carried in `data/cmaps`, and builds on nothing,
    // so its program is the mapping the name meant and §9.7.5.3's stream is written from it
    // unchanged (`doc/adr/1286`).
    let source = a_composite_font_naming("UniJIS-UTF32-H", 7);
    let target = Target::Two(Level::B);
    let row = "fonts/cmap-embedded-or-predefined";
    let before: Vec<&str> = holds(&source, target)
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert_eq!(
        before,
        vec![row],
        "the fixture fails the CMap rule and nothing else"
    );

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        output.is_none(),
        "with no configuration the site is refused"
    );
    assert!(matches!(decision(&report, row), Decision::Refused(_)));

    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!(
            "the profile's preserve answers the site: {:?}",
            decision(&report, row)
        );
    };
    assert_eq!(rewrite, Rewrite::ShippedCMapEmbedded);
    let output = output.expect("the CMap is embedded and the file is written");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "the validator is the converter's oracle: {:?}",
        holds(&output, target)
            .failures()
            .map(|failed| failed.id)
            .collect::<Vec<_>>()
    );
    let embedded = &conversion(&report).embedded_cmaps;
    assert_eq!(embedded.len(), 1, "{embedded:?}");
    assert_eq!(embedded[0].name, "UniJIS-UTF32-H");

    let pdf_syntax::Object::Stream(cmap) = encoding_of_the_font(output.clone()) else {
        panic!("the font's Encoding is now a stream");
    };
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let program = held.decoded_stream_data(&cmap).expect("the stream decodes");
    assert_eq!(
        program.as_ref(),
        pdf_font::predefined::program("UniJIS-UTF32-H")
            .expect("the published program")
            .as_slice(),
        "the program is Adobe's, byte for byte, its copyright notice with it"
    );
    assert_eq!(
        held.get_key(&cmap.dict, "CMapName"),
        pdf_syntax::Object::Name(pdf_syntax::object::Name::new(&b"UniJIS-UTF32-H"[..]))
    );
}

#[test]
fn a_published_cmap_is_embedded_under_a_font_of_an_earlier_supplement() {
    // ISO 19005-2 section 6.2.11.3.1, as the PDF/A working group's agreed erratum corrects it
    // (pdf-association/pdf-issues #77, ADR 3582): the CIDFont's supplement is at most the CMap's.
    // `UniJIS-UTF32-H` states Adobe-Japan1 supplement 7, so a descendant stating 6 is the
    // producer's least supplement under a later CMap, and the program is embedded over it.
    let source = a_composite_font_naming("UniJIS-UTF32-H", 6);
    let target = Target::Two(Level::B);
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the CMap is embedded and the file is written");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{:?}",
        holds(&output, target)
            .failures()
            .map(|failed| failed.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(conversion(&report).embedded_cmaps.len(), 1);
}

#[test]
fn a_font_of_a_later_supplement_than_its_predefined_cmap_is_given_the_cmaps() {
    // The converse, over a CMap on the base standard's list: `EUC-H`'s program states Adobe-Japan1
    // supplement 1 and the descendant states 2, which the corrected clause fails. The supplement
    // is read by nothing (ISO 32000-2 Table 114), and every CID `EUC-H` reaches is in its own
    // supplement, so the descendant is given the CMap's and the encoding stays the predefined
    // name (ADR 3582).
    let source = a_composite_font_naming("EUC-H", 2);
    let target = Target::Two(Level::B);
    let row = "fonts/cid-system-info-agrees-with-the-cmap";
    let before: Vec<&str> = holds(&source, target)
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert_eq!(
        before,
        vec![row],
        "the fixture fails the supplement and nothing else"
    );
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Stated { rewrite, .. } = decision(&report, row) else {
        panic!("the row is answered: {:?}", decision(&report, row));
    };
    assert_eq!(rewrite, Rewrite::CollectionRestated);
    // The owner's answer to Q1043 (`doc/questions/A1043`, ADR 3605): the restatement answers a
    // verdict erratum #77's direction decided, so the conversion's report says so beside it, in
    // the text and in the JSON.
    let restated = conversion(&report)
        .decided
        .iter()
        .find(|decided| decided.requirement == row)
        .expect("the row is decided");
    assert_eq!(restated.noted, [pdf_archive::errata::SUPPLEMENT_DIRECTION]);
    assert!(
        conversion(&report)
            .render()
            .contains("note on erratum #77: this font's CIDFont and CMap state different"),
        "{}",
        conversion(&report).render()
    );
    assert!(
        conversion(&report)
            .to_json()
            .render()
            .contains("\"issue\": 77"),
        "{}",
        conversion(&report).to_json().render()
    );
    let output = output.expect("the file is written");
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{:?}",
        holds(&output, target)
            .failures()
            .map(|failed| failed.id)
            .collect::<Vec<_>>()
    );
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    assert_eq!(
        held.get_key(&font, "Encoding"),
        pdf_syntax::Object::Name(pdf_syntax::object::Name::new(&b"EUC-H"[..]))
    );
    let descendant = held
        .get_key(&font, "DescendantFonts")
        .as_array()
        .and_then(|fonts| fonts.first().cloned())
        .map(|first| held.resolve(&first))
        .expect("one descendant");
    let descendant = descendant.as_dict().expect("a dictionary");
    let info = held.get_key(descendant, "CIDSystemInfo");
    let info = info.as_dict().expect("a CIDSystemInfo");
    assert_eq!(held.get_key(info, "Supplement").as_integer(), Some(1));
}

#[test]
fn a_published_cmap_that_builds_on_an_unlisted_one_is_not_embedded() {
    // The clause's second sentence: a CMap references only CMaps on the list. `UniJIS-UTF32-V`'s
    // program builds on `UniJIS-UTF32-H`, which is not on it, so embedding it would write a
    // reference the clause forbids.
    let source = a_composite_font_naming("UniJIS-UTF32-V", 7);
    let target = Target::Two(Level::B);
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "nothing is written");
    let Decision::Refused(because) = decision(&report, "fonts/cmap-embedded-or-predefined") else {
        panic!("refused by name");
    };
    assert!(
        because.sentence().contains("usecmap"),
        "{}",
        because.sentence()
    );
}

#[test]
fn shipped_cmaps_at_the_chain_site_is_an_error_naming_why() {
    // `doc/adr/1286`: at `fonts/cmap-uses-only-predefined-cmaps` the embedded CMap already
    // references one off the list, and embedding that one leaves the reference in place.
    let text = "[site.\"fonts/cmap-uses-only-predefined-cmaps\"]\nremedy = \"preserve\"\n\
                source = \"shipped-cmaps\"\n";
    let error = pdf_archive_convert::Configuration::read(text, Target::Two(Level::B))
        .expect_err("the answer cannot be carried out");
    assert!(error.to_string().contains("6.2.11.3.3"), "{error}");
}

/// A part 2 page whose composite font embeds a `CMap` stating `WMode` 0 in its program and 1 in
/// its dictionary, shown in rendering mode 3 for [`a_composite_font_naming`]'s reason.
fn a_cmap_whose_two_write_modes_disagree() -> Vec<u8> {
    let program = b"/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
        /CIDSystemInfo 3 dict dup begin\n/Registry (Adobe) def\n/Ordering (Japan1) def\n\
        /Supplement 0 def\nend def\n/CMapName /Test-H def\n/CMapType 1 def\n/WMode 0 def\n\
        1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
        1 begincidrange\n<0000> <FFFF> 0\nendcidrange\nendcmap\n\
        CMapName currentdict /CMap defineresource pop\nend\nend\n";
    Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT 3 Tr /F1 12 Tf 10 100 Td <0001> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /KozMinPr6N-Regular /Encoding 9 0 R \
             /DescendantFonts [8 0 R] >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /KozMinPr6N-Regular /Flags 4 \
             /FontBBox [-437 -340 1147 1317] /ItalicAngle 0 /Ascent 880 /Descent -120 \
             /CapHeight 742 /StemV 80 >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /KozMinPr6N-Regular \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 0 >> \
             /FontDescriptor 7 0 R /DW 1000 >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Type /CMap /CMapName /Test-H /CIDSystemInfo << /Registry (Adobe) \
                 /Ordering (Japan1) /Supplement 0 >> /WMode 1 /Length {}",
                program.len()
            ),
            program,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn keep_everything_makes_a_cmaps_dictionary_state_its_programs_write_mode() {
    // ISO 19005-2 section 6.2.11.3.3: an embedded CMap's dictionary WMode is the value its program
    // states. The two disagree here and the file does not say which is the mistake, so it is the
    // operator's to state; `keep-everything` says `write-mode = "program"` (`doc/adr/1286`).
    let source = a_cmap_whose_two_write_modes_disagree();
    let target = Target::Two(Level::B);
    let row = "fonts/embedded-cmap-states-its-own-write-mode";
    let before: Vec<&str> = holds(&source, target)
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert_eq!(
        before,
        vec![row],
        "the fixture fails the write-mode rule and nothing else"
    );

    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!(
            "the profile's supply answers the site: {:?}",
            decision(&report, row)
        );
    };
    assert_eq!(rewrite, Rewrite::WriteModeAgreed);
    let output = output.expect("the file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pdf_syntax::Object::Stream(cmap) = encoding_of_the_font(output) else {
        panic!("the font still names its embedded CMap");
    };
    assert_eq!(
        cmap.dict.get("WMode"),
        Some(&pdf_syntax::Object::Integer(0))
    );
    assert!(
        conversion(&report)
            .supplied
            .iter()
            .any(|fact| fact.site == row && fact.value.contains("program's 0")),
        "the report says whose statement it was"
    );
}

#[test]
fn write_mode_stream_restates_the_programs_own_entry_and_the_output_validates() {
    // The other answer: the dictionary's 1 stands, and the program's `/WMode 0 def` becomes
    // `/WMode 1 def` — one digit of the producer's bytes, every other byte theirs.
    let source = a_cmap_whose_two_write_modes_disagree();
    let target = Target::Two(Level::B);
    let text = "[site.\"fonts/embedded-cmap-states-its-own-write-mode\"]\nremedy = \"supply\"\n\
                write-mode = \"stream\"\n";
    let plan = plan_from(text, target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let pdf_syntax::Object::Stream(cmap) = encoding_of_the_font(output.clone()) else {
        panic!("the font still names its embedded CMap");
    };
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let program = held.decoded_stream_data(&cmap).expect("it decodes");
    let program = String::from_utf8_lossy(&program);
    assert!(program.contains("/WMode 1 def"), "{program}");
    assert!(!program.contains("/WMode 0 def"));
    assert!(
        conversion(&report)
            .supplied
            .iter()
            .any(|fact| fact.value.contains("dictionary's 1"))
    );
}

/// A page whose one graphics state states `/TR` as `tr`, and paints under it.
fn a_transfer_function(tr: &str) -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![format!("<< /Type /ExtGState /TR {tr} >>")],
        contents: Some((String::new(), b"/G0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn an_identity_transfer_function_goes_where_the_file_states_no_other() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.5 forbid the key. Every /TR here is the identity,
    // so the function in force never differs from it and nothing drawn moves (`doc/adr/1952`).
    let source = a_transfer_function("/Identity");
    let row = "graphics/no-transfer-function-in-a-graphics-state";
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::IdentityTransferFunctionRemoved,
            ..
        }
    ));
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

/// A page with two graphics states, one stating `/TR /Identity` and one an inverting function.
fn a_real_transfer_function() -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R /G1 7 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /TR /Identity >>".to_owned(),
            "<< /Type /ExtGState /TR 8 0 R >>".to_owned(),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
        ],
        contents: Some((
            String::new(),
            b"/G1 gs 0 0 1 rg 10 10 50 50 re f /G0 gs".to_vec(),
        )),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_transfer_function_that_is_not_the_identity_is_a_loss_nobody_authorised() {
    // §10.5's function is drawn, so removing one moves the colours a reader saw: the caller is
    // asked, and a caller who said nothing is refused (`doc/adr/1964`).
    let (report, output) = to_part_four(&a_real_transfer_function());
    assert!(matches!(
        decision(&report, "graphics/no-transfer-function-in-a-graphics-state"),
        Decision::Unauthorised {
            losses,
            rewrite: Rewrite::TransferFunctionRemoved,
        } if losses == Losses::one(Loss::TransferFunction)
    ));
    assert!(output.is_none());
}

#[test]
fn an_authorised_transfer_function_goes_and_what_it_said_stays_in_the_history() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.5, answered by the loss: every `/TR` goes, and the
    // one that is not the identity is written into `xmpMM:History` first and named in the report
    // (`doc/adr/1964`).
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::TransferFunction);
    let (report, output) = convert(
        &a_real_transfer_function(),
        Target::Four(Flavour::Plain),
        authorised,
    );
    assert!(matches!(
        decision(&report, "graphics/no-transfer-function-in-a-graphics-state"),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::TransferFunctionRemoved,
        } if losses == Losses::one(Loss::TransferFunction)
    ));
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    let outside_the_history: String = text
        .split("<stEvt:parameters>")
        .enumerate()
        .map(|(index, part)| {
            if index == 0 {
                part
            } else {
                part.split_once("</stEvt:parameters>")
                    .map_or("", |(_, after)| after)
            }
        })
        .collect();
    assert!(
        !outside_the_history.contains("/TR"),
        "no graphics state states a transfer function"
    );
    assert!(
        text.contains(
            "graphics state 7 0 R: /TR 8 0 R, where 8 0 obj &lt;&lt; /C0 [1] /C1 [0] \
             /Domain [0 1] /FunctionType 2 /N 1 &gt;&gt;"
        ),
        "the history keeps what the function said: {}",
        text.split("<stEvt:parameters>")
            .skip(1)
            .map(|rest| rest.split("</stEvt:parameters>").next().unwrap_or(rest))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let removed = &conversion(&report).removed_transfer_functions;
    assert_eq!(
        removed.len(),
        1,
        "the identity state is removed but costs nothing"
    );
    assert_eq!(removed[0].state, ObjectId::new(7, 0));
}

/// [`a_real_transfer_function`]'s page with the document's own `/ModDate`, which ISO 32000-2
/// §7.11.4.1's Table 45 has an embedded file stream carry.
fn a_real_transfer_function_with_a_date() -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R /G1 7 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /TR /Identity >>".to_owned(),
            "<< /Type /ExtGState /TR 8 0 R >>".to_owned(),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
        ],
        contents: Some((
            String::new(),
            b"/G1 gs 0 0 1 rg 10 10 50 50 re f /G0 gs".to_vec(),
        )),
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        ..Conforming::default()
    }
    .build()
}

/// The transfer-function row answered `preserve` with `keep = "attach"` at PDF/A-4f, with `extra`
/// lines after the two.
fn the_transfer_function_kept_as_a_file(extra: &str) -> String {
    format!(
        "[site.\"graphics/no-transfer-function-in-a-graphics-state\"]\nremedy = \"preserve\"\n\
         keep = \"attach\"\n{extra}"
    )
}

#[test]
fn a_transfer_function_goes_and_is_kept_as_a_file_at_four_f() {
    // Annex B lets a PDF/A-4e file hold the same file, and the same row answers there.
    for flavour in [Flavour::F, Flavour::E] {
        a_transfer_function_is_kept_as_a_file_at(Target::Four(flavour));
    }
}

fn a_transfer_function_is_kept_as_a_file_at(target: Target) {
    // ISO 19005-4 section 6.2.5 forbids the key, and Annex A lets a PDF/A-4f file hold an embedded
    // file of any kind. No held text states a file format for a function, so the file is the
    // function in ISO 32000-2 clause 7's syntax, the statement `xmpMM:History` already keeps
    // (ADR 1964), one line per graphics state; §14.13.2's value for a type no held text names,
    // and Table 43's `Source` (ADR 9431). The function no longer applies, which the warning says.
    let plan = plan_from(&the_transfer_function_kept_as_a_file(""), target);
    let (report, output) = convert_with_plan(&a_real_transfer_function_with_a_date(), &plan);
    let row = "graphics/no-transfer-function-in-a-graphics-state";
    assert_eq!(
        decision(&report, row),
        Decision::Configured {
            kind: pdf_archive_convert::RemedyKind::Preserve,
            rewrite: Rewrite::TransferFunctionRemoved,
            warns: pdf_archive_convert::PRESERVED_TRANSFER_FUNCTION,
        },
        "at {target}, the operator's answer is what the conversion does about the requirement"
    );
    let output = output.expect("the preservation converts");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the name dictionary");
    let tree = document.get_key(names, "EmbeddedFiles");
    let tree = tree.as_dict().expect("the EmbeddedFiles tree");
    let entries = document.get_key(tree, "Names");
    let entries = entries.as_array().expect("one Names node");
    assert_eq!(
        entries
            .first()
            .and_then(pdf_syntax::object::Object::as_string),
        Some(b"transfer-functions.txt".as_slice())
    );
    let specification = document.resolve(entries.get(1).expect("the value"));
    let specification = specification.as_dict().expect("a file specification");
    assert_eq!(
        document
            .get_key(specification, "AFRelationship")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Source".to_vec()),
        "Table 43: the producer's original of what the archive no longer states"
    );
    let files = document.get_key(specification, "EF");
    let files = files.as_dict().expect("Table 43's EF");
    let embedded = document.get_key(files, "F");
    let embedded = embedded
        .as_stream()
        .expect("§7.11.4's embedded file stream");
    assert_eq!(
        document
            .get_key(&embedded.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"application/octet-stream".to_vec()),
        "§14.13.2's value where no held text names the type"
    );
    let bytes = document
        .decoded_stream_data(embedded)
        .expect("the attachment decodes");
    assert_eq!(
        String::from_utf8_lossy(&bytes),
        "graphics state 7 0 R: /TR 8 0 R, where 8 0 obj << /C0 [1] /C1 [0] /Domain [0 1] \
         /FunctionType 2 /N 1 >>\n",
        "the function the state applied, as the producer stated it; the identity costs nothing \
         and is not in it"
    );
    let attached = &conversion(&report).attached;
    assert_eq!(attached.len(), 1, "one file attached: {attached:?}");
    assert_eq!(attached[0].site, row);
    assert_eq!(attached[0].relationship, "Source");
    let removed = &conversion(&report).removed_transfer_functions;
    assert_eq!(
        removed.len(),
        1,
        "the report names the function: {removed:?}"
    );
}

#[test]
fn an_identity_transfer_function_is_still_a_statement_where_the_function_would_be_kept() {
    // Nothing to keep: every `/TR` is the identity, so the removal is the table's statement
    // whatever the row asks of a function (ADR 1952 section 3, ADR 9431).
    let target = Target::Four(Flavour::F);
    let plan = plan_from(&the_transfer_function_kept_as_a_file(""), target);
    let source = Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec!["<< /Type /ExtGState /TR /Identity >>".to_owned()],
        contents: Some((String::new(), b"/G0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        ..Conforming::default()
    }
    .build();
    let (report, _) = convert_with_plan(&source, &plan);
    assert!(matches!(
        decision(&report, "graphics/no-transfer-function-in-a-graphics-state"),
        Decision::Stated {
            rewrite: Rewrite::IdentityTransferFunctionRemoved,
            ..
        }
    ));
}

/// A page whose one graphics state states `/TR2` as `tr2`.
fn a_second_transfer_function(tr2: &str) -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![
            format!("<< /Type /ExtGState /TR2 {tr2} >>"),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
        ],
        contents: Some((String::new(), b"/G0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_second_transfer_function_naming_the_identity_is_written_default_as_a_statement() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.5 admit TR2 only as Default, which Table 57 makes
    // the function in effect at the start of the page: the identity on this reader's device, as
    // the name was (`doc/adr/1978` section 6).
    let row = "graphics/second-transfer-function-is-default";
    let (report, output) = to_part_four(&a_second_transfer_function("/Identity"));
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::IdentityTransferFunctionRemoved,
            ..
        }
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(String::from_utf8_lossy(&output).contains("/TR2 /Default"));
}

#[test]
fn a_second_transfer_function_that_is_a_function_is_the_transfer_functions_loss() {
    // §10.5's function is drawn, so writing Default in its place moves the colours it adjusted:
    // the loss ADR 1964 states, with the function kept in xmpMM:History first.
    let row = "graphics/second-transfer-function-is-default";
    let source = a_second_transfer_function("7 0 R");
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised {
            losses,
            ..
        } if losses == Losses::one(Loss::TransferFunction)
    ));
    assert!(output.is_none());
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::TransferFunction);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::TransferFunctionRemoved,
        } if losses == Losses::one(Loss::TransferFunction)
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("/TR2 /Default"));
    assert!(
        text.contains("/TR2 7 0 R, where 7 0 obj"),
        "the history keeps what the function said"
    );
    let removed = &conversion(&report).removed_transfer_functions;
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].state, ObjectId::new(6, 0));
}

/// A part 2 page whose graphics state's current halftone is object 7, stating `halftone`, with
/// `extra` objects after it, and which paints under the state.
fn a_halftone_with_a_transfer_function(halftone: &str, extra: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
        halftone.to_owned(),
    ];
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects,
        contents: Some((String::new(), b"/G0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// A type 1 halftone stating `function` as its `TransferFunction`.
fn a_screen_with(function: &str) -> String {
    format!(
        "<< /Type /Halftone /HalftoneType 1 /Frequency 60 /Angle 45 /SpotFunction /Round \
         /TransferFunction {function} >>"
    )
}

#[test]
fn a_halftones_identity_transfer_function_goes_as_a_statement_and_nothing_moves() {
    // ISO 19005-2 section 6.2.5 admits the entry only where ISO 32000-2 10.6.5.6 requires it, and
    // a current halftone that is not a type 5 one's component never needs it. Its Identity
    // overrode a /TR this file does not state, so the colour drawn is the same (`doc/adr/2007`).
    let row = "graphics/halftone-transfer-function-only-where-required";
    let source = a_halftone_with_a_transfer_function(&a_screen_with("/Identity"), &[]);
    let (report, output) = to_part_two(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::IdentityTransferFunctionRemoved,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(!String::from_utf8_lossy(&output).contains("TransferFunction"));
    // The page's DeviceRGB asks part 2 for an output intent, which the conversion adds, and its
    // shipped sRGB profile draws within a part of a 255th of what was drawn without one: that is
    // the intent's own statement (`doc/adr/0948`), not this removal's.
    assert_drawn_within(&drawn(&source), &drawn(&output), 1.0 / 255.0);
}

#[test]
fn a_halftones_transfer_function_that_is_a_function_is_the_transfer_functions_loss() {
    // §10.5's second bullet is drawn here, so removing the function moves the colour it adjusted:
    // the loss ADR 1964 states, the function kept in xmpMM:History first (`doc/adr/2007`).
    let row = "graphics/halftone-transfer-function-only-where-required";
    let source = a_halftone_with_a_transfer_function(
        &a_screen_with("8 0 R"),
        &["<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>"],
    );
    let (report, output) = to_part_two(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised {
            losses,
            ..
        } if losses == Losses::one(Loss::TransferFunction)
    ));
    assert!(output.is_none());
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::TransferFunction);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::TransferFunctionRemoved,
        } if losses == Losses::one(Loss::TransferFunction)
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("halftone 7 0 R: /TransferFunction 8 0 R, where 8 0 obj"),
        "the history keeps what the function said"
    );
    let removed = &conversion(&report).removed_transfer_functions;
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].state, ObjectId::new(7, 0));
    // The inverting function was drawn, so the page is not what it was: that is the loss.
    assert_ne!(drawn(&source), drawn(&output));
}

#[test]
fn a_type_five_component_lacking_the_function_it_needs_is_refused() {
    // §10.6.5.6 requires a TransferFunction of a component for a nonstandard colourant, and what
    // it would be is the producer's: nothing here supplies one (`doc/adr/2007`).
    let row = "graphics/halftone-transfer-function-only-where-required";
    let source = a_halftone_with_a_transfer_function(
        "<< /Type /Halftone /HalftoneType 5 /Default 8 0 R /Spot 9 0 R >>",
        &[
            "<< /Type /Halftone /HalftoneType 1 /Frequency 60 /Angle 45 /SpotFunction /Round >>",
            "<< /Type /Halftone /HalftoneType 1 /Frequency 60 /Angle 15 /SpotFunction /Round >>",
        ],
    );
    let (report, output) = to_part_two(&source);
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("refused: {:?}", decision(&report, row));
    };
    assert!(sentence.contains("nonstandard colourant"), "{sentence}");
    assert!(output.is_none());
}

/// A page whose graphics state selects `halftone`, an object of its own.
fn a_halftone(halftone: &str) -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
            halftone.to_owned(),
        ],
        contents: Some((String::new(), b"/G0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build()
}

/// The type 1 halftone Acrobat Distiller writes, naming the device's `Default`.
const DISTILLER_HALFTONE: &str = "<< /Type /Halftone /HalftoneType 1 /HalftoneName (Default) \
     /Frequency 60 /Angle 45 /SpotFunction /Round >>";

#[test]
fn a_halftone_name_is_a_loss_and_once_authorised_goes_with_its_screen_kept() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.5 forbid the key; ISO 32000-2 §10.6.5.1 makes it a
    // pointer a press may follow, so removing it costs what a press does and nothing a screen
    // shows (`doc/adr/1965`).
    let row = "graphics/no-halftone-name";
    let (report, output) = to_part_four(&a_halftone(DISTILLER_HALFTONE));
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised {
            losses,
            ..
        } if losses == Losses::one(Loss::HalftoneName)
    ));
    assert!(output.is_none());
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::HalftoneName);
    let (report, output) = convert(
        &a_halftone(DISTILLER_HALFTONE),
        Target::Four(Flavour::Plain),
        authorised,
    );
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::HalftoneNameRemoved,
        } if losses == Losses::one(Loss::HalftoneName)
    ));
    let output = output.expect("the document converts");
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(!outside_the_packet(&output).contains("HalftoneName"));
    assert!(
        text.contains("/SpotFunction /Round"),
        "the screen it defines stays"
    );
}

/// [`a_halftone`]'s page around Distiller's named halftone, with the document's own `/ModDate`,
/// which ISO 32000-2 §7.11.4.1's Table 45 has an embedded file stream carry.
fn a_named_halftone_with_a_date() -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
            DISTILLER_HALFTONE.to_owned(),
        ],
        contents: Some((String::new(), b"/G0 gs 0 0 1 rg 10 10 50 50 re f".to_vec())),
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        ..Conforming::default()
    }
    .build()
}

/// The halftone-name row answered `preserve` with `keep = "attach"`.
const THE_HALFTONE_NAMES_KEPT_AS_A_FILE: &str =
    "[site.\"graphics/no-halftone-name\"]\nremedy = \"preserve\"\nkeep = \"attach\"\n";

#[test]
fn a_halftone_name_goes_and_is_kept_as_a_file_at_four_f_and_four_e() {
    // ISO 32000-2 §10.6.5.1 defines `HalftoneName` only as an entry of a halftone dictionary, so
    // the file is that entry in clause 7's syntax beside the halftone it stood in, one line per
    // halftone, as ADR 9431 chose for a transfer function (ADR 9447). The name no longer points a
    // press at its own halftone, which the warning says.
    for target in [Target::Four(Flavour::F), Target::Four(Flavour::E)] {
        let row = "graphics/no-halftone-name";
        let plan = plan_from(THE_HALFTONE_NAMES_KEPT_AS_A_FILE, target);
        let (report, output) = convert_with_plan(&a_named_halftone_with_a_date(), &plan);
        assert_eq!(
            decision(&report, row),
            Decision::Configured {
                kind: pdf_archive_convert::RemedyKind::Preserve,
                rewrite: Rewrite::HalftoneNameRemoved,
                warns: pdf_archive_convert::PRESERVED_HALFTONE_NAME,
            },
            "at {target}, the operator's answer is what the conversion does about the requirement"
        );
        let output = output.expect("the preservation converts");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

        let document =
            Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output parses");
        let catalog = document.catalog().expect("a catalog");
        let names = document.get_key(&catalog, "Names");
        let names = names.as_dict().expect("the name dictionary");
        let tree = document.get_key(names, "EmbeddedFiles");
        let tree = tree.as_dict().expect("the EmbeddedFiles tree");
        let entries = document.get_key(tree, "Names");
        let entries = entries.as_array().expect("one Names node");
        assert_eq!(
            entries
                .first()
                .and_then(pdf_syntax::object::Object::as_string),
            Some(b"halftone-names.txt".as_slice())
        );
        let specification = document.resolve(entries.get(1).expect("the value"));
        let specification = specification.as_dict().expect("a file specification");
        assert_eq!(
            document
                .get_key(specification, "AFRelationship")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(b"Source".to_vec()),
            "Table 43: the producer's original of what the archive no longer states"
        );
        let files = document.get_key(specification, "EF");
        let files = files.as_dict().expect("Table 43's EF");
        let embedded = document.get_key(files, "F");
        let embedded = embedded
            .as_stream()
            .expect("§7.11.4's embedded file stream");
        assert_eq!(
            document
                .get_key(&embedded.dict, "Subtype")
                .as_name()
                .map(|name| name.as_bytes().to_vec()),
            Some(b"application/octet-stream".to_vec()),
            "§14.13.2's value where no held text names the type"
        );
        let bytes = document
            .decoded_stream_data(embedded)
            .expect("the attachment decodes");
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            "halftone 7 0 R: /HalftoneName <44656661756C74>\n",
            "the name the halftone stated, as the producer stated it"
        );
        let attached = &conversion(&report).attached;
        assert_eq!(attached.len(), 1, "one file attached: {attached:?}");
        assert_eq!(attached[0].site, row);
        assert_eq!(attached[0].relationship, "Source");
    }
}

#[test]
fn a_halftone_name_kept_as_a_file_is_refused_where_the_target_holds_no_file() {
    // ISO 19005-2 section 6.8 admits an embedded file only where it is itself PDF/A, so the answer
    // is refused at a part 2 target with the targets that take it named (ADR 1285, ADR 9447).
    let refused = pdf_archive_convert::Configuration::read(
        THE_HALFTONE_NAMES_KEPT_AS_A_FILE,
        Target::Two(Level::B),
    );
    assert!(
        matches!(
            refused,
            Err(pdf_archive_convert::ConfigError::NotBuiltThatWay { ref site, .. })
                if site == "graphics/no-halftone-name"
        ),
        "{refused:?}"
    );
}

/// The one file a conversion's output embeds: its §7.9.6 key, Table 43's relationship, and its
/// bytes decoded, with §14.13.2's media type checked on the way.
fn the_one_embedded_file(output: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output parses");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("the name dictionary");
    let tree = document.get_key(names, "EmbeddedFiles");
    let tree = tree.as_dict().expect("the EmbeddedFiles tree");
    let entries = document.get_key(tree, "Names");
    let entries = entries.as_array().expect("one Names node");
    assert_eq!(entries.len(), 2, "one file embedded");
    let key = entries
        .first()
        .and_then(pdf_syntax::object::Object::as_string)
        .expect("a key")
        .to_vec();
    let specification = document.resolve(entries.get(1).expect("the value"));
    let specification = specification.as_dict().expect("a file specification");
    let relationship = document
        .get_key(specification, "AFRelationship")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
        .expect("Table 43's AFRelationship");
    let files = document.get_key(specification, "EF");
    let files = files.as_dict().expect("Table 43's EF");
    let embedded = document.get_key(files, "F");
    let embedded = embedded
        .as_stream()
        .expect("§7.11.4's embedded file stream");
    assert_eq!(
        document
            .get_key(&embedded.dict, "Subtype")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"application/octet-stream".to_vec()),
        "§14.13.2's value where no held text names the type"
    );
    let bytes = document
        .decoded_stream_data(embedded)
        .expect("the attachment decodes")
        .to_vec();
    (key, relationship, bytes)
}

/// The halftone-type row answered `preserve` with `keep = "attach"`.
const THE_THRESHOLD_SCREENS_KEPT_AS_A_FILE: &str =
    "[site.\"graphics/halftone-type-is-one-or-five\"]\nremedy = \"preserve\"\nkeep = \"attach\"\n";

/// The halftone-origin row answered `preserve` with `keep = "attach"`.
const THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE: &str = "[site.\"graphics/no-halftone-origin-in-a-graphics-state\"]\nremedy = \"preserve\"\nkeep = \"attach\"\n";

#[test]
fn a_threshold_screen_goes_and_is_kept_as_a_file_at_four_f_and_four_e() {
    // ISO 32000-2 §10.6.5.3 to §10.6.5.5 define a threshold screen only as a halftone dictionary
    // or stream, so the file is the graphics state's HT entry and every object it reaches in
    // clause 7's syntax, the stream's data decoded, as ADR 9431 chose for a transfer function. The
    // state names the device's own halftone, which the warning says.
    for target in [Target::Four(Flavour::F), Target::Four(Flavour::E)] {
        let row = "graphics/halftone-type-is-one-or-five";
        let source = Conforming {
            resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
            objects: vec![
                "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
                THRESHOLD_HALFTONE.to_owned(),
            ],
            contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
            info: Some("/ModDate (D:20260101000000Z)".to_owned()),
            ..Conforming::default()
        }
        .build();
        let plan = plan_from(THE_THRESHOLD_SCREENS_KEPT_AS_A_FILE, target);
        let (report, output) = convert_with_plan(&source, &plan);
        assert_eq!(
            decision(&report, row),
            Decision::Configured {
                kind: pdf_archive_convert::RemedyKind::Preserve,
                rewrite: Rewrite::HalftoneWrittenDefault,
                warns: pdf_archive_convert::PRESERVED_THRESHOLD_SCREEN,
            },
            "at {target}, the operator's answer is what the conversion does about the requirement"
        );
        let output = output.expect("the preservation converts");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (key, relationship, bytes) = the_one_embedded_file(&output);
        assert_eq!(key, b"threshold-screens.txt");
        assert_eq!(relationship, b"Source", "Table 43: the producer's original");
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.starts_with("graphics state 6 0 R: /HT 7 0 R, where 7 0 obj <<"),
            "{text}"
        );
        assert!(text.contains("/HalftoneType 6"), "{text}");
        assert!(
            text.ends_with(" decoded data <40506070>\n"),
            "the threshold values the stream held, every byte the producer's: {text}"
        );
        assert!(
            !text.contains("/Length"),
            "the data is decoded, so no entry describes stored bytes: {text}"
        );
        assert_eq!(
            drawn(&source),
            drawn(&output),
            "nothing the window draws moves"
        );
        let attached = &conversion(&report).attached;
        assert_eq!(attached.len(), 1, "one file attached: {attached:?}");
        assert_eq!(attached[0].site, row);
    }
}

#[test]
fn a_halftone_origin_goes_and_is_kept_as_a_file_at_four_f_and_four_e() {
    // ISO 32000-2 Table 57 defines HTO only as a graphics state entry, so the file is that entry
    // in clause 7's syntax beside the graphics state it stood in (ADR 9431's choice).
    for target in [Target::Four(Flavour::F), Target::Four(Flavour::E)] {
        let row = "graphics/no-halftone-origin-in-a-graphics-state";
        let source = Conforming {
            resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
            objects: vec!["<< /Type /ExtGState /HTO [0 1] >>".to_owned()],
            contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
            info: Some("/ModDate (D:20260101000000Z)".to_owned()),
            ..Conforming::default()
        }
        .build();
        let plan = plan_from(THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE, target);
        let (report, output) = convert_with_plan(&source, &plan);
        assert_eq!(
            decision(&report, row),
            Decision::Configured {
                kind: pdf_archive_convert::RemedyKind::Preserve,
                rewrite: Rewrite::HalftoneOriginRemoved,
                warns: pdf_archive_convert::PRESERVED_HALFTONE_ORIGIN,
            },
            "at {target}"
        );
        let output = output.expect("the preservation converts");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let (key, relationship, bytes) = the_one_embedded_file(&output);
        assert_eq!(key, b"halftone-origins.txt");
        assert_eq!(relationship, b"Source");
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            "graphics state 6 0 R: /HTO [0 1]\n",
            "the origin the graphics state stated, as the producer stated it"
        );
        assert_eq!(drawn(&source), drawn(&output));
    }
}

#[test]
fn a_threshold_screen_or_origin_kept_as_a_file_is_refused_where_the_target_holds_no_file() {
    // ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9 admit an embedded file only where it is
    // itself PDF/A, so the answer is refused at a target other than 4f and 4e (ADR 1285).
    for (text, site, target) in [
        (
            THE_THRESHOLD_SCREENS_KEPT_AS_A_FILE,
            "graphics/halftone-type-is-one-or-five",
            Target::Two(Level::B),
        ),
        (
            THE_THRESHOLD_SCREENS_KEPT_AS_A_FILE,
            "graphics/halftone-type-is-one-or-five",
            Target::Four(Flavour::Plain),
        ),
        (
            THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE,
            "graphics/no-halftone-origin-in-a-graphics-state",
            Target::Four(Flavour::Plain),
        ),
    ] {
        let refused = pdf_archive_convert::Configuration::read(text, target);
        assert!(
            matches!(
                refused,
                Err(pdf_archive_convert::ConfigError::NotBuiltThatWay { site: ref named, .. })
                    if named == site
            ),
            "at {target}: {refused:?}"
        );
    }
}

/// A part 4 identification packet that also states `xmp:ModifyDate`, spelled as `date`.
fn a_packet_modified_at(date: &str) -> String {
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" ");
    packet.push_str("xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\n");
    packet.push_str("<pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n");
    let _ = writeln!(packet, "<xmp:ModifyDate>{date}</xmp:ModifyDate>");
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    packet
}

/// A halftone origin, which `THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE` keeps as a file, in a document
/// stating no document information dictionary and the packet given.
fn an_origin_beside(packet: String) -> Vec<u8> {
    Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec!["<< /Type /ExtGState /HTO [0 1] >>".to_owned()],
        contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
        metadata: Packet::Stated(packet),
        ..Conforming::default()
    }
    .build()
}

/// Table 45's `/ModDate` in the `/Params` of the one file the output embeds.
fn the_one_embedded_files_modification_date(output: &[u8]) -> Option<pdf_syntax::Date> {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output parses");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let tree = document.get_key(names.as_dict()?, "EmbeddedFiles");
    let entries = document.get_key(tree.as_dict()?, "Names");
    let specification = document.resolve(entries.as_array()?.get(1)?);
    let files = document.get_key(specification.as_dict()?, "EF");
    let embedded = document.get_key(files.as_dict()?, "F");
    let params = document.get_key(&embedded.as_stream()?.dict, "Params");
    stated_date(&document, params.as_dict()?, "ModDate")
}

#[test]
fn a_file_kept_from_a_document_whose_packet_alone_dates_it_carries_the_packets_date() {
    // ISO 32000-2 §7.11.4.1's Table 45 requires /ModDate of an associated file's stream and
    // §14.13.2 makes it "the latest modification date of the source file", here this document.
    // Table 349's NOTE 8 says where the document states that date beside /ModDate: "The
    // xmp:ModifyDate entry in the document's metadata stream can be used to represent the date and
    // time the document was most recently modified". A packet naming an instant answers it.
    for target in [Target::Four(Flavour::F), Target::Four(Flavour::E)] {
        let source = an_origin_beside(a_packet_modified_at("2020-12-20T18:07:32+03:00"));
        let plan = plan_from(THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE, target);
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.unwrap_or_else(|| {
            panic!(
                "at {target}, the packet's date answers Table 45: {:?}",
                decision(&report, "graphics/no-halftone-origin-in-a-graphics-state")
            )
        });
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_eq!(
            the_one_embedded_files_modification_date(&output),
            pdf_syntax::Date::parse("D:20201220180732+03'00'"),
            "at {target}, the instant the producer's packet states, in §7.9.4's form"
        );
    }
}

#[test]
fn a_packet_date_nobody_can_read_does_not_date_a_kept_file() {
    // No date is made up (`doc/adr/2820`): with a text that is no date in the packet, no
    // information dictionary and no file system asked, the refusal names the places looked in.
    let target = Target::Four(Flavour::F);
    let source = an_origin_beside(a_packet_modified_at("the day before"));
    let plan = plan_from(THE_HALFTONE_ORIGINS_KEPT_AS_A_FILE, target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none(), "nothing is written");
    let decided = decision(&report, "graphics/no-halftone-origin-in-a-graphics-state");
    let Decision::Refused(because) = decided else {
        panic!("refused by name: {decided:?}");
    };
    assert!(
        because.sentence().contains("xmp:ModifyDate"),
        "{}",
        because.sentence()
    );
}

/// A type 6 threshold halftone of two by two device pixels, a stream as §10.6.5.3 has it.
const THRESHOLD_HALFTONE: &str = "<< /Type /Halftone /HalftoneType 6 /Width 2 /Height 2 \
     /Length 4 >>\nstream\n@P`p\nendstream";

#[test]
fn a_threshold_halftone_is_a_loss_and_once_authorised_its_states_set_the_devices_own() {
    // ISO 19005-2 and ISO 19005-4 section 6.2.5 admit halftone types 1 and 5 alone. The graphics
    // state's HT is written Table 57's Default and the threshold screen leaves the file; nothing
    // the window draws moves, and a press screens with its own halftone (`doc/adr/2034`).
    let row = "graphics/halftone-type-is-one-or-five";
    let source = Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
            THRESHOLD_HALFTONE.to_owned(),
        ],
        contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised {
            losses,
            ..
        } if losses == Losses::one(Loss::Halftone)
    ));
    assert!(output.is_none());
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::Halftone);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::HalftoneWrittenDefault,
        } if losses == Losses::one(Loss::Halftone)
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(
        text.contains("/HT /Default"),
        "the state names the device's own"
    );
    assert!(
        !text.contains("HalftoneType"),
        "the threshold screen is gone"
    );
    assert_eq!(
        drawn(&source),
        drawn(&output),
        "nothing the window draws moves"
    );
}

#[test]
fn a_threshold_halftone_a_type_five_names_stays_refused() {
    // A colourant's screen inside a type 5 halftone is not a graphics state's HT, which is the one
    // place this rewrite writes `Default` (`doc/adr/2034`).
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::Halftone);
    let mut source = Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
            "<< /Type /Halftone /HalftoneType 5 /Default 8 0 R >>".to_owned(),
            THRESHOLD_HALFTONE.to_owned(),
        ],
        contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    };
    let (report, output) = convert(&source.build(), Target::Four(Flavour::Plain), authorised);
    let Decision::Refused(Because::NotBuiltYet(sentence)) =
        decision(&report, "graphics/halftone-type-is-one-or-five")
    else {
        panic!("refused");
    };
    assert!(sentence.contains("type 5 halftone"), "{sentence}");
    assert!(output.is_none());
    // A graphics state naming the halftone as a table entry rather than through HT is not one of
    // its halftones at all, so the file has nothing to answer (`doc/adr/2034`).
    source.resources = "/ExtGState << /G0 8 0 R >>".to_owned();
    source.objects[1] = "<< /Type /ExtGState >>".to_owned();
    source.objects[2] = "<< /Type /Halftone /HalftoneType 10 /Xsquare 5 /Ysquare 5 >>".to_owned();
    source.contents = Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec()));
    assert!(
        holds(&source.build(), Target::Four(Flavour::Plain))
            .failures()
            .all(|judgement| judgement.id != "graphics/halftone-type-is-one-or-five"),
        "a graphics state stating halftone keys is not a halftone"
    );
}

#[test]
fn a_halftone_phase_is_stated_away_at_part_two() {
    // Neither ISO 32000-1 nor ISO 32000-2 defines HTP, and Annex I.3 makes an entry the
    // specification does not describe change nothing a processor does: a statement under every
    // profile (`doc/adr/2035`).
    let row = "graphics/no-halftone-phase-in-a-graphics-state";
    let source = Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec!["<< /Type /ExtGState /HTP [0 1] >>".to_owned()],
        contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::HalftonePhaseRemoved,
            ..
        }
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(!String::from_utf8_lossy(&output).contains("HTP"));
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_halftone_origin_is_a_loss_at_part_four() {
    // ISO 32000-2 defines HTO and ISO 19005-4 section 6.2.5 forbids it: a press places its screen
    // at its own origin without it (`doc/adr/2034`).
    let row = "graphics/no-halftone-origin-in-a-graphics-state";
    let source = Conforming {
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec!["<< /Type /ExtGState /HTO [0 0] >>".to_owned()],
        contents: Some((String::new(), b"/G0 gs 0.5 g 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build();
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::Halftone);
    let (report, output) = convert(&source, Target::Four(Flavour::Plain), authorised);
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::HalftoneOriginRemoved,
        } if losses == Losses::one(Loss::Halftone)
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // Outside the packet: the history entry names what went (ADR 9278).
    assert!(!outside_the_packet(&output).contains("HTO"));
    assert_eq!(drawn(&source), drawn(&output));
}

/// A part 2 page drawing in `DeviceGray` under a catalog whose `OutputIntents` holds `entries`.
fn an_intent_without_a_profile(entries: &str, objects: &[&str]) -> Vec<u8> {
    Conforming {
        catalog: format!("/OutputIntents [{entries}]"),
        objects: objects.iter().map(|object| (*object).to_owned()).collect(),
        contents: Some((String::new(), b"0.5 g 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// The entry veraPDF's `6-2-2-t02-fail-a` states: `Custom`, its own `Info`, and no profile.
const CUSTOM_WITHOUT_A_PROFILE: &str = "<< /Type /OutputIntent /S /GTS_PDFA1 \
     /OutputConditionIdentifier (Custom) /RegistryName (http://www.color.org) /Info (CustomICC) >>";

#[test]
fn a_custom_pdfa_intent_stating_no_profile_is_given_the_one_its_construction_names() {
    // ISO 19005-2 section 6.2.3 requires the profile; the entry is this conversion's own, Custom
    // included, lacking it, and the page was drawn as though no intent were stated
    // (`doc/adr/2035`). Both an entry of its own and one written in the array.
    let row = "graphics/pdfa-output-intent-states-a-destination-profile";
    for source in [
        an_intent_without_a_profile("6 0 R", &[CUSTOM_WITHOUT_A_PROFILE]),
        an_intent_without_a_profile(CUSTOM_WITHOUT_A_PROFILE, &[]),
    ] {
        let (report, output) = to_part_two(&source);
        assert!(matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::DestinationProfileSupplied,
                ..
            }
        ));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, Target::Two(Level::B));
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        let text = String::from_utf8_lossy(&output);
        assert_eq!(text.matches("GTS_PDFA1").count(), 1, "no second entry");
        // Strings are written hexadecimal, so the producer's Info is looked for as its digits:
        // `CustomICC`.
        assert!(
            text.to_ascii_uppercase().contains("437573746F6D494343"),
            "the producer's Info stays"
        );
        assert_eq!(drawn(&source), drawn(&output));
    }
}

#[test]
fn a_pdfa_intent_naming_a_registered_condition_and_no_profile_stays_refused() {
    // A registered condition's profile is the registry's, which this program does not hold
    // (`doc/adr/2035`).
    let source = an_intent_without_a_profile(
        "6 0 R",
        &[
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (FOGRA39) \
           /RegistryName (http://www.color.org) >>",
        ],
    );
    let (report, output) = to_part_two(&source);
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(
        &report,
        "graphics/pdfa-output-intent-states-a-destination-profile",
    ) else {
        panic!("refused");
    };
    assert!(sentence.contains("other than"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn a_halftone_that_is_only_a_name_stays_refused() {
    // Without the name it would define no halftone at all (§10.6.5.1), and the default halftone
    // is a graphics state's entry rather than this removal's to write.
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::HalftoneName);
    let (report, output) = convert(
        &a_halftone("<< /Type /Halftone /HalftoneName (Default) >>"),
        Target::Four(Flavour::Plain),
        authorised,
    );
    assert!(matches!(
        decision(&report, "graphics/no-halftone-name"),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
    assert!(output.is_none());
}

/// A page painting under a graphics state that sets overprint mode 1 with overprinting on: an
/// `ICCBased` CMYK fill over the shipped press profile, then whatever `more` paints, on a page
/// stating `page` besides.
fn an_overprint_mode(more: &str, page: &str) -> Vec<u8> {
    let icc = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/GRACoL2006_Coated1v2.icc"
    ))
    .expect("the shipped profile is in the tree");
    let mut hex = String::new();
    for byte in &icc {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    Conforming {
        page: page.to_owned(),
        resources: "/ExtGState << /G0 6 0 R >> /ColorSpace << /C0 [/ICCBased 7 0 R] >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /OP true /OPM 1 >>".to_owned(),
            format!(
                "<< /N 4 /Alternate /DeviceCMYK /Filter /ASCIIHexDecode /Length {} >> stream\n\
                 {hex}\nendstream",
                hex.len()
            ),
        ],
        contents: Some((
            String::new(),
            format!("/G0 gs /C0 cs 0 0 0 1 scn 10 10 50 50 re f {more}").into_bytes(),
        )),
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_overprint_mode_governing_only_icc_marks_is_set_to_zero_as_a_statement() {
    // ISO 19005-2 section 6.2.4.2 forbids the mode here; ISO 32000-2 §8.6.7 applies it only to
    // DeviceCMYK marks, so with no such mark under the state nothing it defines moves
    // (`doc/adr/1978`).
    let row = "graphics/no-overprint-mode-one-under-icc-cmyk";
    let (report, output) = to_part_two(&an_overprint_mode("", ""));
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::OverprintModeRestated,
            ..
        }
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("/OPM 0") && !text.contains("/OPM 1"));
    assert!(text.contains("/OP true"), "overprinting itself stays on");
}

#[test]
fn an_overprint_mode_also_governing_a_device_cmyk_mark_is_a_loss_to_authorise() {
    // §8.6.7: under mode 1 a DeviceCMYK mark's zero components leave the backdrop; under mode 0
    // they paint it, which a press shows and this reader's window, blending in three components,
    // does not (`doc/adr/1978`).
    let row = "graphics/no-overprint-mode-one-under-icc-cmyk";
    let source = an_overprint_mode("0 0 0 1 k 20 20 5 5 re f", "");
    let (report, output) = to_part_two(&source);
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised {
            losses,
            ..
        } if losses == Losses::one(Loss::OverprintMode)
    ));
    assert!(output.is_none());
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::OverprintMode);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert!(matches!(
        decision(&report, row),
        Decision::Authorised {
            losses,
            rewrite: Rewrite::OverprintModeZeroed,
        } if losses == Losses::one(Loss::OverprintMode)
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
}

#[test]
fn an_overprint_mode_the_window_composites_by_stays_refused() {
    // Inside a page group blending in DeviceCMYK, §11.7.4.3's special blend mode composites the
    // DeviceCMYK mark by the mode and this reader's window draws it, so the loss is one the
    // window showed and is not offered even where authorised (`doc/adr/1978`).
    let source = an_overprint_mode(
        "0 0 0 1 k 20 20 5 5 re f",
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
    );
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::OverprintMode);
    let (report, output) = convert(&source, Target::Two(Level::B), authorised);
    assert!(matches!(
        decision(&report, "graphics/no-overprint-mode-one-under-icc-cmyk"),
        Decision::Refused(Because::NotBuiltYet(why)) if why.contains("four components")
    ));
    assert!(output.is_none());
}

/// A fixture whose optional content configurations state no `/Name`: the default written inside
/// `/OCProperties`, a second one an object of its own, and a third named by its producer with
/// the wording the template would have chosen first.
fn configurations_without_names() -> Vec<u8> {
    Conforming {
        catalog: "/OCProperties << /OCGs [6 0 R] /D << /Order [6 0 R] >> \
                   /Configs [7 0 R << /Name (Configuration 1) >>] >>"
            .to_owned(),
        objects: vec![
            "<< /Type /OCG /Name (Layer) >>".to_owned(),
            "<< /Order [6 0 R] >>".to_owned(),
        ],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_configuration_stating_no_name_stays_refused_without_a_supplied_wording() {
    // ISO 19005-2 section 6.9 and ISO 19005-4 section 6.10 require the name; nothing in the file
    // is it, and `doc/questions/A48` forbids this converter filling the absence on its own.
    let (report, output) = to_part_four(&configurations_without_names());
    assert!(matches!(
        decision(&report, "optional-content/configuration-names"),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
    assert!(output.is_none());
}

#[test]
fn the_profiles_wording_names_each_configuration_uniquely_and_the_output_validates() {
    // `as-shown`'s row: the operator's wording, numbered past the producer's own
    // "Configuration 1", so the two written are unique among all three (`doc/adr/1952`).
    let source = configurations_without_names();
    let target = Target::Four(Flavour::Plain);
    let row = "optional-content/configuration-names";
    let text = "[site.\"optional-content/configuration-names\"]\nremedy = \"supply\"\n\
                name-template = \"Configuration {n}\"\n";
    let plan = plan_from(text, target);
    let (report, output) = convert_with_plan(&source, &plan);
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!("the supply answers the site: {:?}", decision(&report, row));
    };
    assert_eq!(rewrite, Rewrite::ConfigurationNamed);
    let output = output.expect("the file is written");
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let catalog = document.catalog().expect("a catalog");
    let properties = document.get_key(&catalog, "OCProperties");
    let properties = properties.as_dict().expect("the properties are kept");
    let name_of = |configuration: &pdf_syntax::Object| {
        document.resolve(configuration).as_dict().and_then(|dict| {
            document
                .get_key(dict, "Name")
                .as_string()
                .map(<[u8]>::to_vec)
        })
    };
    let configs = document.get_key(properties, "Configs");
    let configs = configs.as_array().expect("the Configs array");
    let names: Vec<Option<Vec<u8>>> = [properties.get("D").cloned()]
        .into_iter()
        .flatten()
        .chain(configs.iter().cloned())
        .map(|configuration| name_of(&configuration))
        .collect();
    assert_eq!(
        names,
        [
            Some(b"Configuration 2".to_vec()),
            Some(b"Configuration 3".to_vec()),
            Some(b"Configuration 1".to_vec())
        ],
        "the producer's own name stands and the two written are past it"
    );
    let supplied: Vec<&str> = conversion(&report)
        .supplied
        .iter()
        .filter(|fact| fact.site == row)
        .map(|fact| fact.value.as_str())
        .collect();
    assert_eq!(supplied.len(), 2, "{supplied:?}");
}

#[test]
fn two_configurations_of_one_name_keep_their_refusal_under_a_wording() {
    // Renaming either of the producer's two labels would be rewriting text they did write.
    let source = Conforming {
        catalog: "/OCProperties << /OCGs [6 0 R] /D << /Name (Same) >> \
                   /Configs [<< /Name (Same) >>] >>"
            .to_owned(),
        objects: vec!["<< /Type /OCG /Name (Layer) >>".to_owned()],
        ..Conforming::default()
    }
    .build();
    let text = "[site.\"optional-content/configuration-names\"]\nremedy = \"supply\"\n\
                name-template = \"Configuration {n}\"\n";
    let plan = plan_from(text, Target::Four(Flavour::Plain));
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(matches!(
        decision(&report, "optional-content/configuration-names"),
        Decision::Refused(_)
    ));
    assert!(output.is_none());
}

#[test]
fn a_rollover_appearance_goes_only_with_authorisation() {
    // ISO 19005-2 section 6.3.3 and ISO 19005-4 section 6.3.3 admit /N in an appearance
    // dictionary and no other key. §12.5.5's Table 170 gives /R and /D the default "the value of
    // the N entry", so a reader draws the normal appearance where it drew the producer's — and
    // the artwork is what is lost. `doc/adr/1234`. The rollover and down appearances here draw
    // something the normal one does not; one that is the normal appearance again loses nothing
    // (`archive/states_drawn_as_normal.rs`, ADR 6103).
    let form = "/Type /XObject /Subtype /Form /BBox [0 0 40 40]";
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 4 \
             /AP << /N 7 0 R /R 8 0 R /D 8 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(form, b"0 0 40 40 re f\n"),
            stream(form, b"0 0 20 20 re f\n"),
        ],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/appearance-dictionary-holds-only-normal";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "the fixture fails the appearance-dictionary rule before anything is converted"
    );

    let (report, output) = to_part_four(&source);
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AppearanceStates),
            rewrite: Rewrite::ExtraAppearanceStatesRemoved,
        }
    );

    let authorised = Authorisations {
        appearance_states: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, row),
        Decision::Authorised {
            losses: Losses::one(Loss::AppearanceStates),
            rewrite: Rewrite::ExtraAppearanceStatesRemoved,
        }
    );
    let output = output.expect("the authorised loss converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let annotation = held.get(ObjectId::new(6, 0));
    let annotation = annotation.as_dict().expect("the annotation is still there");
    let appearance = held.get_key(annotation, "AP");
    let appearance = appearance.as_dict().expect("and still has an /AP");
    assert!(
        appearance.get("N").is_some(),
        "the normal appearance stays, which is what a reader now draws in the other two states"
    );
    assert!(
        appearance.get("R").is_none() && appearance.get("D").is_none(),
        "and the two keys the parts forbid are gone"
    );
}

#[test]
fn an_appearance_dictionary_with_nothing_to_fall_back_to_is_refused() {
    // §12.5.5's Table 170 makes the normal appearance the default of both keys the parts forbid,
    // so where the dictionary states no /N the removal falls back to nothing — and this converter
    // says so rather than leaving an appearance dictionary that describes no appearance. The
    // square's /C gives it a border §12.5.6.8 draws, so the window shows the viewer's own
    // construction rather than nothing, and the case is not one whose appearance selects nothing
    // (`archive/unselected_appearance.rs`, ADR 7093).
    let source = an_annotation_stating("4 /C [1 0 0]", "<< /D 7 0 R >>");
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/appearance-dictionary-holds-only-normal";
    let authorised = Authorisations {
        appearance_states: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert!(output.is_none(), "refused, so nothing is written");
    let Decision::Refused(because) = decision(&report, row) else {
        panic!("the refusal is the decision: {:?}", decision(&report, row));
    };
    assert!(
        because
            .sentence()
            .contains("nothing here for a reader to fall back to"),
        "the sentence says why: {}",
        because.sentence()
    );
}

/// A part 2 fixture whose one optional content configuration states the `/AS` section 6.9 forbids.
fn an_automatic_state(catalog: &str) -> Vec<u8> {
    Conforming {
        catalog: catalog.to_owned(),
        objects: vec!["<< /Type /OCG /Name (Layer) >>".to_owned()],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn an_automatic_optional_content_state_goes_only_with_authorisation() {
    // ISO 19005-2 section 6.9 forbids the entry; ISO 19005-4 section 6.10 keeps it and has a
    // conforming processor ignore it, which is why this is a part 2 target's rewrite alone.
    // §8.11.4.3 makes /AS the array a processor sets group states from external factors by, so
    // what is lost is the switching. `doc/adr/1234`.
    let source = an_automatic_state(
        "/OCProperties << /OCGs [6 0 R] /D << /Name (Default) /Order [6 0 R] \
         /AS [ << /Event /View /Category [/View] /OCGs [6 0 R] >> ] >> >>",
    );
    let target = Target::Two(Level::B);
    let row = "optional-content/no-automatic-states";
    assert!(
        holds(&source, target)
            .failures()
            .any(|failed| failed.id == row),
        "the fixture fails the /AS rule before anything is converted"
    );

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, so nothing is written");
    assert_eq!(
        decision(&report, row),
        Decision::Unauthorised {
            losses: Losses::one(Loss::AutomaticStates),
            rewrite: Rewrite::AutomaticStatesRemoved,
        }
    );

    let authorised = Authorisations {
        automatic_states: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    assert_eq!(
        decision(&report, row),
        Decision::Authorised {
            losses: Losses::one(Loss::AutomaticStates),
            rewrite: Rewrite::AutomaticStatesRemoved,
        }
    );
    let output = output.unwrap_or_else(|| {
        panic!(
            "the authorised loss converts: {:?}",
            conversion(&report).decided
        )
    });
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert!(
        !String::from_utf8_lossy(&output).contains("/Event /View"),
        "the usage application dictionary the /AS held is not in the output"
    );
}

/// A 4×1 three-component eight-bit codestream, `opj_compress`'s, from
/// `crates/pdf-archive/tests/jpx_baseline.rs`.
const THREE_COMPONENT_CODESTREAM: &[u8] = &[
    0xff, 0x4f, 0xff, 0x51, 0x00, 0x2f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x07, 0x01, 0x01, 0x07, 0x01, 0x01,
    0x07, 0x01, 0x01, 0xff, 0x52, 0x00, 0x0c, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x04, 0x04, 0x00,
    0x01, 0xff, 0x5c, 0x00, 0x04, 0x40, 0x40, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x24, 0x00, 0x01, 0xff, 0x93, 0xc7, 0xd4, 0x0a, 0x0f, 0xf8, 0xe5, 0xba, 0x7f, 0xc7, 0xd4, 0x06,
    0x0d, 0xef, 0xbf, 0xdf, 0x80, 0x28, 0x0f, 0xf2, 0xb6, 0xc8, 0xf3, 0xff, 0xd9,
];

/// A JP2 file around [`THREE_COMPONENT_CODESTREAM`] whose one colour specification is
/// enumerated YCbCr(2), code 3 — off ITU-T T.801 M.9.2.4's list, so the data is not JPX
/// baseline and nothing else about it is wrong.
fn a_jpx_off_the_baseline() -> Vec<u8> {
    fn boxed(kind: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(payload.len().saturating_add(8))
            .expect("the fixture is small")
            .to_be_bytes()
            .to_vec();
        out.extend_from_slice(&kind);
        out.extend_from_slice(payload);
        out
    }
    let mut header = boxed(*b"ihdr", &[0, 0, 0, 1, 0, 0, 0, 4, 0, 3, 7, 7, 0, 0]);
    header.extend(boxed(*b"colr", &[1, 0, 0, 0, 0, 0, 3]));
    let mut out = boxed(*b"jP  ", &[0x0d, 0x0a, 0x87, 0x0a]);
    out.extend(boxed(*b"ftyp", b"jp2 \0\0\0\0jp2 "));
    out.extend(boxed(*b"jp2h", &header));
    out.extend(boxed(*b"jp2c", THREE_COMPONENT_CODESTREAM));
    out
}

/// A part 2 page drawing one `JPXDecode` image over [`a_jpx_off_the_baseline`], its dictionary
/// stating `colour_space` where one is given.
fn a_page_with_a_jpx_image(colour_space: Option<&str>) -> Vec<u8> {
    let data = a_jpx_off_the_baseline();
    Conforming {
        resources: "/XObject << /Im 6 0 R >>".to_owned(),
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width 4 /Height 1 {} /Filter /JPXDecode \
                 /Length {}",
                colour_space.map_or(String::new(), |space| format!("/ColorSpace {space}")),
                data.len()
            ),
            &data,
        )],
        ..Conforming::part_two()
    }
    .build()
}

#[test]
fn keep_everything_transcodes_a_jpx_image_outside_the_baseline_to_flate_and_it_validates() {
    // ISO 19005-2 section 6.2.8.3 restricts JPEG 2000 data to the JPX baseline; §7.4.9 has a
    // stated ColorSpace decide what the samples mean. So a Flate copy in that space keeps them,
    // and no sentence about JPEG 2000 data binds it (ADR 1400).
    decode_in_this_process();
    let calibrated = "[/CalRGB << /WhitePoint [0.9505 1 1.089] >>]";
    let source = a_page_with_a_jpx_image(Some(calibrated));
    let target = Target::Two(Level::B);
    let row = "graphics/jpeg2000-uses-the-baseline-feature-set";
    let failed: Vec<&str> = holds(&source, target)
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert_eq!(
        failed,
        vec![row],
        "the fixture fails the baseline rule alone"
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        output.is_none(),
        "with no configuration the site is refused"
    );
    assert!(matches!(decision(&report, row), Decision::Refused(_)));

    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let answered = decision(&report, row);
    let Decision::Configured { rewrite, .. } = answered else {
        panic!("the profile's preserve answers the site: {answered:?}");
    };
    assert_eq!(rewrite, Rewrite::Jpeg2000TranscodedToFlate);
    let output = output.expect("the image is transcoded and the file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let rows = &conversion(&report).transcoded_images;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].depths, vec![8, 8, 8]);
    assert_eq!(rows[0].bits, 8);

    // The samples a reader decodes from the copy are the decoder's samples of the source, in the
    // same colour space.
    let before = Document::open_with_limits(source, Limits::DEFAULT).expect("the source opens");
    let after = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let image_of = |held: &Document| {
        let pages = pdf_model::Pages::new(held);
        let page = pages.get(0).expect("the one page");
        let resources = held.get_key(&page.dict, "Resources");
        let xobjects = resources
            .as_dict()
            .map(|dict| held.get_key(dict, "XObject"))
            .expect("the page's resources");
        let id = xobjects
            .as_dict()
            .and_then(|dict| dict.get("Im"))
            .and_then(pdf_syntax::Object::as_reference)
            .expect("the image is still a resource");
        let pdf_syntax::Object::Stream(image) = held.get(id) else {
            panic!("the image is a stream");
        };
        image
    };
    let source_image = image_of(&before);
    let decoded = pdf_model::image::jpx_samples(
        &before,
        &source_image.dict,
        &pdf_syntax::object::Dictionary::new(),
        (&source_image.data, pdf_model::image::ORDINARY_JPX_SAMPLES),
    )
    .expect("the source decodes");
    let copy = image_of(&after);
    assert_eq!(
        after.get_key(&copy.dict, "Filter"),
        pdf_syntax::Object::Name(pdf_syntax::object::Name::new(&b"FlateDecode"[..]))
    );
    assert_eq!(
        after.get_key(&copy.dict, "ColorSpace"),
        before.get_key(&source_image.dict, "ColorSpace"),
        "the colour space is the dictionary's own"
    );
    assert_eq!(
        after.decoded_stream_data(&copy).as_deref(),
        Some(decoded.colour.as_slice())
    );
}

/// An 8×8 JP2 file with one grey component of 200 and an opacity channel a `cdef` box names,
/// whose sample at row `r`, column `c` is `40 + 25c + r`: `crates/pdf-transform/tests/redact.rs`'s
/// `JPX_GREY_WITH_OPACITY`, lossless 5/3, made by
///
/// ```sh
/// python3 - <<'PY'
/// from PIL import Image
/// im = Image.new('LA', (8, 8))
/// for y in range(8):
///     for x in range(8):
///         im.putpixel((x, y), (200, 40 + x * 25 + y))
/// im.save('ga.png')
/// PY
/// opj_compress -i ga.png -o ga.jp2 -n 1
/// ```
///
/// Only its codestream and its `cdef` box are used here: [`a_grey_jpx_with_opacity_off_the_baseline`]
/// wraps them again with a colour specification off the baseline's list.
const JPX_GREY_WITH_OPACITY: &[u8] = &[
    0x00, 0x00, 0x00, 0x0c, 0x6a, 0x50, 0x20, 0x20, 0x0d, 0x0a, 0x87, 0x0a, 0x00, 0x00, 0x00, 0x14,
    0x66, 0x74, 0x79, 0x70, 0x6a, 0x70, 0x32, 0x20, 0x00, 0x00, 0x00, 0x00, 0x6a, 0x70, 0x32, 0x20,
    0x00, 0x00, 0x00, 0x43, 0x6a, 0x70, 0x32, 0x68, 0x00, 0x00, 0x00, 0x16, 0x69, 0x68, 0x64, 0x72,
    0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x02, 0x07, 0x07, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x0f, 0x63, 0x6f, 0x6c, 0x72, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00,
    0x16, 0x63, 0x64, 0x65, 0x66, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0xcc, 0x6a, 0x70, 0x32, 0x63, 0xff, 0x4f, 0xff, 0x51, 0x00,
    0x2c, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x02, 0x07, 0x01, 0x01, 0x07, 0x01, 0x01, 0xff, 0x52, 0x00, 0x0c, 0x00,
    0x00, 0x00, 0x01, 0x00, 0x00, 0x04, 0x04, 0x00, 0x01, 0xff, 0x5c, 0x00, 0x04, 0x40, 0x40, 0xff,
    0x64, 0x00, 0x25, 0x00, 0x01, 0x43, 0x72, 0x65, 0x61, 0x74, 0x65, 0x64, 0x20, 0x62, 0x79, 0x20,
    0x4f, 0x70, 0x65, 0x6e, 0x4a, 0x50, 0x45, 0x47, 0x20, 0x76, 0x65, 0x72, 0x73, 0x69, 0x6f, 0x6e,
    0x20, 0x32, 0x2e, 0x35, 0x2e, 0x34, 0xff, 0x90, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x57,
    0x00, 0x01, 0xff, 0x93, 0xcf, 0xb4, 0x48, 0x14, 0x00, 0x5c, 0xa3, 0x65, 0x5d, 0xb0, 0x00, 0x03,
    0x09, 0x08, 0xd5, 0x0a, 0x18, 0x48, 0x4b, 0xff, 0x7f, 0xcf, 0xb4, 0xc4, 0x11, 0x64, 0xe3, 0x72,
    0x5c, 0x73, 0x0a, 0x36, 0x7d, 0xf5, 0x15, 0xaf, 0x90, 0x0f, 0x1e, 0x69, 0x46, 0x5a, 0x68, 0xf8,
    0x25, 0x20, 0x3b, 0xec, 0x40, 0x15, 0x6f, 0x13, 0xbd, 0x37, 0xfd, 0x3c, 0x3d, 0xbc, 0x6e, 0x4e,
    0xf3, 0xc1, 0x1c, 0x0e, 0xed, 0xb5, 0xda, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa, 0xa7, 0xff, 0xd9,
];

/// [`JPX_GREY_WITH_OPACITY`]'s codestream and `cdef` box, wrapped again with one colour
/// specification: enumerated YCbCr(2), code 3, which ITU-T T.801 M.9.2.4's list does not hold, so
/// the data is off the JPX baseline and nothing else about it is wrong.
fn a_grey_jpx_with_opacity_off_the_baseline() -> Vec<u8> {
    fn boxed(kind: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(payload.len().saturating_add(8))
            .expect("the fixture is small")
            .to_be_bytes()
            .to_vec();
        out.extend_from_slice(&kind);
        out.extend_from_slice(payload);
        out
    }
    let find = |kind: &[u8]| {
        JPX_GREY_WITH_OPACITY
            .windows(4)
            .position(|window| window == kind)
            .expect("the fixture holds the box")
    };
    // A box's contents begin after its four-byte type, and the `cdef` box's are fourteen bytes.
    let codestream = &JPX_GREY_WITH_OPACITY[find(b"jp2c").saturating_add(4)..];
    let cdef_at = find(b"cdef").saturating_add(4);
    let cdef = &JPX_GREY_WITH_OPACITY[cdef_at..cdef_at.saturating_add(14)];
    let mut header = boxed(*b"ihdr", &[0, 0, 0, 8, 0, 0, 0, 8, 0, 2, 7, 7, 0, 0]);
    header.extend(boxed(*b"colr", &[1, 0, 0, 0, 0, 0, 3]));
    header.extend(boxed(*b"cdef", cdef));
    let mut out = boxed(*b"jP  ", &[0x0d, 0x0a, 0x87, 0x0a]);
    out.extend(boxed(*b"ftyp", b"jp2 \0\0\0\0jp2 "));
    out.extend(boxed(*b"jp2h", &header));
    out.extend(boxed(*b"jp2c", codestream));
    out
}

/// Decodes the calling test's images in this process: the route an archive conversion takes inside
/// the confined transform worker, whose `confine` sets it before any document is read.
///
/// The isolation is the process's (`pdf_sandbox::set_isolation`), `deep_jpx`'s tests set it to
/// in-process, and nothing sets it back. A test of this binary that leaves the default therefore
/// decodes through the confined image worker or in this process according to which thread ran
/// first, and the image worker is a program `cargo test` does not rebuild, which refuses a test
/// binary of another build identity once `Cargo.lock` or `pdf-sandbox` changes. Stated here, the
/// route is the same in every order and in every build, and the verdict is the transcode's
/// (ADR 2592).
fn decode_in_this_process() {
    pdf_sandbox::set_isolation(pdf_sandbox::Isolation::InProcess);
}

/// A part 2 page drawing [`a_grey_jpx_with_opacity_off_the_baseline`] under `/DeviceGray` with
/// the `/SMaskInData` code given.
fn a_page_with_a_jpx_image_carrying_opacity(code: i64) -> Vec<u8> {
    a_page_with_a_jpx_image_carrying_opacity_and(code, "")
}

/// [`a_page_with_a_jpx_image_carrying_opacity`], its image dictionary also holding `entries`.
fn a_page_with_a_jpx_image_carrying_opacity_and(code: i64, entries: &str) -> Vec<u8> {
    let data = a_grey_jpx_with_opacity_off_the_baseline();
    Conforming {
        resources: "/XObject << /Im 6 0 R >>".to_owned(),
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
                 /SMaskInData {code} {entries} /Filter /JPXDecode /Length {}",
                data.len()
            ),
            &data,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The transcoded image's own stream and the soft-mask image its `/SMask` names, from `output`.
fn transcoded_image_and_its_soft_mask(
    output: &[u8],
) -> (
    Document,
    std::sync::Arc<pdf_syntax::object::Stream>,
    std::sync::Arc<pdf_syntax::object::Stream>,
) {
    let held = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&held);
    let page = pages.get(0).expect("the one page");
    let resources = held.get_key(&page.dict, "Resources");
    let xobjects = resources
        .as_dict()
        .map(|dict| held.get_key(dict, "XObject"))
        .expect("the page's resources");
    let image = xobjects
        .as_dict()
        .map(|dict| held.get_key(dict, "Im"))
        .expect("the image is still a resource");
    let pdf_syntax::Object::Stream(image) = image else {
        panic!("the image is a stream");
    };
    let pdf_syntax::Object::Stream(mask) = held.get_key(&image.dict, "SMask") else {
        panic!("the copy names a soft-mask image: {:?}", image.dict);
    };
    (held, image, mask)
}

#[test]
fn a_jpx_image_whose_data_carries_opacity_is_transcoded_with_a_soft_mask_image() {
    // Table 87's SMaskInData 1: "A PDF processor shall create a soft-mask image from the
    // information". The Flate copy has no channel for it, so the transcode creates that image,
    // DeviceGray as Table 143 requires, and the copy names it in SMask (ADR 1412).
    decode_in_this_process();
    let source = a_page_with_a_jpx_image_carrying_opacity(1);
    let target = Target::Two(Level::B);
    let row = "graphics/jpeg2000-uses-the-baseline-feature-set";
    let failed: Vec<&str> = holds(&source, target)
        .failures()
        .map(|failed| failed.id)
        .collect();
    // Two more, and each is the fixture's shape rather than the transcode's concern: a
    // `DeviceGray` image under the part 2 fixture's RGB output intent, and the transparency
    // §11.6.4.3 gives a non-zero SMaskInData on a page with no group. The profile answers both
    // with its own rows, and the transcode writes nothing either depends on.
    assert_eq!(
        failed,
        vec![
            "graphics/device-gray-needs-a-default-or-an-output-intent",
            row,
            "graphics/a-transparent-page-has-a-blending-space",
        ],
    );

    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let answered = decision(&report, row);
    let Decision::Configured { rewrite, .. } = answered else {
        panic!("the profile's preserve answers the site: {answered:?}");
    };
    assert_eq!(rewrite, Rewrite::Jpeg2000TranscodedToFlate);
    let output = output.expect("the image is transcoded and the file is written");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let rows = &conversion(&report).transcoded_images;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].soft_mask.is_some(),
        "the row names the mask: {rows:?}"
    );

    let before = Document::open_with_limits(source, Limits::DEFAULT).expect("the source opens");
    let source_image = before
        .xref()
        .object_numbers()
        .find_map(|number| match before.get(ObjectId::new(number, 0)) {
            pdf_syntax::Object::Stream(stream)
                if before
                    .get_key(&stream.dict, "Subtype")
                    .as_name()
                    .is_some_and(|name| name.as_bytes() == b"Image") =>
            {
                Some(stream)
            }
            _ => None,
        })
        .expect("the source image");
    let decoded = pdf_model::image::jpx_samples(
        &before,
        &source_image.dict,
        &pdf_syntax::object::Dictionary::new(),
        (&source_image.data, pdf_model::image::ORDINARY_JPX_SAMPLES),
    )
    .expect("the source decodes");
    let opacity = decoded
        .opacity
        .clone()
        .expect("the codestream carries opacity");
    assert_eq!(opacity[8 * 2 + 3], 40 + 3 * 25 + 2, "row 2, column 3");

    let (after, copy, mask) = transcoded_image_and_its_soft_mask(&output);
    assert!(after.get_key(&copy.dict, "SMaskInData").is_null());
    assert_eq!(
        after.decoded_stream_data(&copy).as_deref(),
        Some(decoded.colour.as_slice()),
        "the grey samples are the decoder's"
    );
    let name = |text: &[u8]| pdf_syntax::Object::Name(pdf_syntax::object::Name::new(text));
    assert_eq!(after.get_key(&mask.dict, "ColorSpace"), name(b"DeviceGray"));
    assert_eq!(after.get_key(&mask.dict, "Subtype"), name(b"Image"));
    assert_eq!(
        after.get_key(&mask.dict, "BitsPerComponent"),
        pdf_syntax::Object::Integer(8)
    );
    assert!(
        after.get_key(&mask.dict, "Matte").is_null(),
        "code 1 is not premultiplied"
    );
    assert_eq!(
        after.decoded_stream_data(&mask).as_deref(),
        Some(opacity.as_slice()),
        "the opacity samples are the decoder's"
    );
}

#[test]
fn a_premultiplied_jpx_image_is_transcoded_with_a_matte_of_its_zero_sample() {
    // Table 87's SMaskInData 2 multiplied the samples by the opacity, which §11.6.5.2's
    // pre-blending "c' = m + alpha x (c - m)" states with the matte the value a zero sample has:
    // zero under DeviceGray's default /Decode, and one under [1 0].
    for (entries, zero_sample) in [("", 0.0), ("/Decode [1 0]", 1.0)] {
        premultiplied_matte_is(entries, zero_sample);
    }
}

/// Transcodes the premultiplied fixture with `entries` in its dictionary and checks its matte.
fn premultiplied_matte_is(entries: &str, zero_sample: f64) {
    decode_in_this_process();
    let source = a_page_with_a_jpx_image_carrying_opacity_and(2, entries);
    let target = Target::Two(Level::B);
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| {
        panic!(
            "the premultiplied image is transcoded: {:?}",
            conversion(&report).decided
        )
    });
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    let (after, _, mask) = transcoded_image_and_its_soft_mask(&output);
    let matte = after.get_key(&mask.dict, "Matte");
    let values: Vec<f64> = matte
        .as_array()
        .expect("a Matte array")
        .iter()
        .filter_map(pdf_syntax::Object::as_number)
        .collect();
    assert_eq!(
        values,
        vec![zero_sample],
        "one DeviceGray component, under {entries:?}"
    );
}

#[test]
fn a_jpx_image_stating_both_soft_masks_keeps_the_refusal() {
    // Table 87: "If this entry has a non-zero value, SMask shall not be specified."
    let data = a_grey_jpx_with_opacity_off_the_baseline();
    let source = Conforming {
        resources: "/XObject << /Im 6 0 R >>".to_owned(),
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray \
                     /SMaskInData 1 /SMask 7 0 R /Filter /JPXDecode /Length {}",
                    data.len()
                ),
                &data,
            ),
            stream(
                "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray \
                 /BitsPerComponent 8 /Length 1",
                &[255],
            ),
        ],
        ..Conforming::part_two()
    }
    .build();
    let plan = plan_from(&keep_everything(), Target::Two(Level::B));
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none());
    let Decision::Refused(because) =
        decision(&report, "graphics/jpeg2000-uses-the-baseline-feature-set")
    else {
        panic!("two soft masks keep the refusal");
    };
    assert!(
        because.sentence().contains("SMask shall not be specified"),
        "{}",
        because.sentence()
    );
}

/// [`JPX_GREY_WITH_OPACITY`]'s codestream as a bare JP2 of two channels with no `cdef` box, so
/// neither channel is declared opacity and the data has two colour channels.
fn a_two_channel_jpx() -> Vec<u8> {
    fn boxed(kind: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = u32::try_from(payload.len().saturating_add(8))
            .expect("the fixture is small")
            .to_be_bytes()
            .to_vec();
        out.extend_from_slice(&kind);
        out.extend_from_slice(payload);
        out
    }
    let at = JPX_GREY_WITH_OPACITY
        .windows(4)
        .position(|window| window == b"jp2c")
        .expect("the fixture holds its codestream");
    let codestream = &JPX_GREY_WITH_OPACITY[at.saturating_add(4)..];
    let mut header = boxed(*b"ihdr", &[0, 0, 0, 8, 0, 0, 0, 8, 0, 2, 7, 7, 0, 0]);
    header.extend(boxed(*b"colr", &[1, 0, 0, 0, 0, 0, 17]));
    let mut out = boxed(*b"jP  ", &[0x0d, 0x0a, 0x87, 0x0a]);
    out.extend(boxed(*b"ftyp", b"jp2 \0\0\0\0jp2 "));
    out.extend(boxed(*b"jp2h", &header));
    out.extend(boxed(*b"jp2c", codestream));
    out
}

#[test]
fn keep_everything_transcodes_a_jpx_image_with_two_colour_channels() {
    // ISO 19005-2 section 6.2.8.3's channel count binds JPEG 2000 data, and a Flate copy in the
    // colour space the dictionary states is not JPEG 2000 data: the baseline site's transcode
    // answers this row for the same shape (ADR 1412). Two channels, a DeviceN space of two.
    decode_in_this_process();
    let data = a_two_channel_jpx();
    let source = Conforming {
        resources: "/XObject << /Im 6 0 R >>".to_owned(),
        binary_objects: vec![
            stream(
                &format!(
                    "/Type /XObject /Subtype /Image /Width 8 /Height 8 \
                 /ColorSpace [/DeviceN [/Cyan /Magenta] /DeviceCMYK 7 0 R] \
                 /Filter /JPXDecode /Length {}",
                    data.len()
                ),
                &data,
            ),
            stream(
                "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1 0 1] /Length 16",
                b"{ 0 0 } ",
            ),
        ],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let row = "graphics/jpeg2000-channel-count";
    let failed: Vec<&str> = holds(&source, target)
        .failures()
        .map(|failed| failed.id)
        .collect();
    assert!(failed.contains(&row), "{failed:?}");
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    let answered = decision(&report, row);
    let Decision::Configured { rewrite, .. } = answered else {
        panic!("the profile's preserve answers the site: {answered:?}");
    };
    assert_eq!(rewrite, Rewrite::Jpeg2000TranscodedToFlate);
    let output = output.unwrap_or_else(|| panic!("{:?}", conversion(&report).decided));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(conversion(&report).transcoded_images.len(), 1);
}

#[test]
fn a_jpx_image_whose_colour_comes_from_its_data_keeps_the_refusal() {
    // With no ColorSpace, §7.4.9 has a reader take the colour space from the data, and a Flate
    // copy would need one this converter chose (ADR 1400).
    let source = a_page_with_a_jpx_image(None);
    let target = Target::Two(Level::B);
    let plan = plan_from(&keep_everything(), target);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(output.is_none());
    let Decision::Refused(because) =
        decision(&report, "graphics/jpeg2000-uses-the-baseline-feature-set")
    else {
        panic!("the data's own colour space keeps the refusal");
    };
    assert!(
        because
            .sentence()
            .contains("take the colour space from the JPEG 2000"),
        "{}",
        because.sentence()
    );
}

#[test]
fn the_listing_names_the_jpx_transcode() {
    let sites = pdf_archive_convert::sites(Target::Two(Level::B));
    let site = sites
        .iter()
        .find(|site| site.requirement == "graphics/jpeg2000-uses-the-baseline-feature-set")
        .expect("the baseline rule is a site");
    assert!(
        site.preserves_in_place
            .is_some_and(|sentence| sentence.contains("FlateDecode")),
        "{site:?}"
    );
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.2.4.2's tag row: a profile short of a tag its ICC edition requires,
// answered by what this reader drew through it (`doc/adr/1979`, `doc/adr/1990`).
// --------------------------------------------------------------------------------------------

/// A part 2 page filling through an `ICCBased` space whose profile is `profile`, its stream
/// dictionary stating `alternate` besides `/N 3`.
fn an_icc_space(profile: &[u8], alternate: &str) -> Vec<u8> {
    an_icc_space_on(Conforming::part_two(), profile, alternate)
}

/// [`an_icc_space`] on the fixture `base` builds, so that one page serves either part.
fn an_icc_space_on(base: Conforming, profile: &[u8], alternate: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in profile {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    Conforming {
        resources: "/ColorSpace << /C0 6 0 R >>".to_owned(),
        objects: vec![
            "[/ICCBased 7 0 R]".to_owned(),
            format!(
                "<< /N 3 {alternate} /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\n\
                 endstream",
                hex.len()
            ),
        ],
        contents: Some((
            String::new(),
            b"/C0 cs 0.2 0.4 0.6 scn 10 10 50 50 re f".to_vec(),
        )),
        ..base
    }
    .build()
}

/// The shipped sRGB profile with its `cprt` entry's signature overwritten, so that its tag table
/// names no copyright tag and every tag a transform reads is still there.
fn srgb_without_a_copyright() -> Vec<u8> {
    let mut profile = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the shipped profile is in the tree");
    rename_tag(&mut profile, *b"cprt", *b"zzzz");
    assert!(pdf_model::icc::Profile::parse(&profile).is_some());
    profile
}

/// A profile's tag table entry for `from` renamed `to`, so the table no longer names the tag.
fn rename_tag(profile: &mut [u8], from: [u8; 4], to: [u8; 4]) {
    let count = u32::from_be_bytes(profile[128..132].try_into().expect("four bytes"));
    let table = &mut profile[132..];
    let entry = table
        .as_chunks_mut::<12>()
        .0
        .iter_mut()
        .take(usize::try_from(count).expect("a count"))
        .find(|entry| entry[..4] == from)
        .expect("the profile states the tag");
    entry[..4].copy_from_slice(&to);
}

/// A display profile's header and a tag table naming one text tag: a profile, and one no reader
/// can draw through, since nothing in it is a transform.
fn a_profile_with_no_transform() -> Vec<u8> {
    let mut profile = vec![0u8; 128];
    profile[8] = 2;
    profile[12..16].copy_from_slice(b"mntr");
    profile[16..20].copy_from_slice(b"RGB ");
    profile[20..24].copy_from_slice(b"XYZ ");
    profile[36..40].copy_from_slice(b"acsp");
    profile.extend_from_slice(&1u32.to_be_bytes());
    profile.extend_from_slice(b"cprt");
    profile.extend_from_slice(&144u32.to_be_bytes());
    profile.extend_from_slice(&12u32.to_be_bytes());
    profile.extend_from_slice(b"text\0\0\0\0Mine");
    let size = u32::try_from(profile.len()).expect("small");
    profile[0..4].copy_from_slice(&size.to_be_bytes());
    assert!(pdf_model::icc::Profile::parse(&profile).is_none());
    profile
}

/// The one page's display list as text: every command, its colour and its placement, which is
/// what "draws the same" is measured on (trap 182: the page is drawn before and after).
fn drawn(bytes: &[u8]) -> String {
    let document =
        Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("the document opens");
    let pages = pdf_model::Pages::new(&document);
    let page = pages.get(0).expect("the one page");
    format!(
        "{:?}",
        pdf_model::interpret(&document, &page)
            .display_list
            .commands()
    )
}

/// The row as the shipped `as-shown` profile states it.
const PROFILE_TEXT_ROW: &str = "[site.\"graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires\"]\n\
     remedy = \"supply\"\n\
     copyright = \"This profile stated no copyright information.\"\n";

#[test]
fn a_profile_lacking_only_its_copyright_stays_refused_without_the_operators_text() {
    // ICC.1:1998-09 section 6.4.11 asks every profile for a copyrightTag, and nothing in the file
    // says what it would state, so the converter does not write one on its own.
    let row = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";
    let (report, output) = to_part_two(&an_icc_space(&srgb_without_a_copyright(), ""));
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("refused: {:?}", decision(&report, row));
    };
    assert!(sentence.contains("supply"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn a_profile_lacking_only_its_copyright_is_given_the_operators_text_and_draws_the_same() {
    let row = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";
    let target = Target::Two(Level::B);
    let source = an_icc_space(&srgb_without_a_copyright(), "");
    let (report, output) = convert_with_plan(&source, &plan_from(PROFILE_TEXT_ROW, target));
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!("the supply answers the site: {:?}", decision(&report, row));
    };
    assert_eq!(rewrite, Rewrite::ProfileTextSupplied);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let output_bytes = output.clone();
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let profiles: Vec<Vec<u8>> = document
        .xref()
        .object_numbers()
        .filter_map(|number| {
            let object = document.get(ObjectId::new(number, 0));
            let stream = object.as_stream()?;
            let data = document.decoded_stream_data(stream)?;
            (data.get(36..40) == Some(b"acsp")).then(|| data.to_vec())
        })
        .collect();
    let [profile] = profiles.as_slice() else {
        panic!("one profile in the output, found {}", profiles.len());
    };
    let read = pdf_model::icc::Identification::read(profile).expect("a profile");
    assert_eq!(
        read.copyright.as_deref(),
        Some("This profile stated no copyright information.")
    );
    // Every byte a transform reads is where it was: the parsed profile is the same transform,
    // whose only difference is the identity a profile's own bytes give it.
    let transform = |data: &[u8]| {
        let parsed = pdf_model::icc::Profile::parse(data).expect("parses");
        let shown = format!("{parsed:?}");
        shown
            .split(", identity:")
            .next()
            .map_or_default(str::to_owned)
    };
    assert_eq!(transform(&srgb_without_a_copyright()), transform(profile));
    assert_eq!(drawn(&source), drawn(&output_bytes));
    assert!(
        conversion(&report).supplied.iter().any(|fact| fact
            .value
            .contains("This profile stated no copyright information.")),
        "the report names the text"
    );
}

#[test]
fn a_profile_this_reader_cannot_draw_through_is_written_as_its_alternate() {
    // ISO 32000-2 §8.6.5.5's Table 65 makes the Alternate the space used where the profile is not
    // supported, which is what this reader drew; writing it states the page as it was shown.
    let row = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";
    let alternate = "/Alternate [/CalRGB << /WhitePoint [0.9505 1 1.089] >>]";
    let (report, output) = to_part_two(&an_icc_space(&a_profile_with_no_transform(), alternate));
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::ProfileAlternateWritten,
            ..
        }
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&output);
    assert!(!text.contains("ICCBased") && text.contains("CalRGB"));
    let source = an_icc_space(&a_profile_with_no_transform(), alternate);
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_profile_drawn_through_but_short_of_a_transform_tag_is_refused() {
    // Supplying a white point would be inventing the producer's colour (`doc/adr/1979`).
    let row = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";
    let mut profile = srgb_without_a_copyright();
    rename_tag(&mut profile, *b"wtpt", *b"zzzy");
    // A matrix profile's transform is its six matrix and curve tags, so this reader still draws
    // through it, and ICC.1:1998-09 section 6.3 still asks for the white point.
    assert!(pdf_model::icc::Profile::parse(&profile).is_some());
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(
        &an_icc_space(&profile, ""),
        &plan_from(PROFILE_TEXT_ROW, target),
    );
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("refused: {:?}", decision(&report, row));
    };
    assert!(sentence.contains("inventing"), "{sentence}");
    assert!(output.is_none());
}

#[test]
fn a_device_alternate_for_an_unreadable_profile_is_written_under_an_output_intent() {
    // Table 65's alternate is a device space here, so the output uses DeviceRGB where the input
    // used none, and ISO 19005-2 section 6.2.4.3 then asks for an RGB output intent.
    let row = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";
    let source = an_icc_space(&a_profile_with_no_transform(), "/Alternate /DeviceRGB");
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(matches!(
        decision(&report, row),
        Decision::Stated {
            rewrite: Rewrite::ProfileAlternateWritten,
            ..
        }
    ));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(String::from_utf8_lossy(&output).contains("/OutputIntents"));
    // The output intent the device space needs is the shipped sRGB profile, and DeviceRGB drawn
    // through it comes back within a part of a 255th of what it was: the intent's own statement
    // (`doc/adr/0948`), not this rewrite's, and the same for every DeviceRGB file it is added to.
    assert_drawn_within(&drawn(&source), &drawn(&output), 1.0 / 255.0);
}

// ISO 19005-4 section 6.2.4.2's tag row holds a profile to the ICC edition its own header names
// (`doc/adr/2006`), so a part 4 fixture's profile states one this tree holds: 2.2.0 is the version
// ICC.1:1998-09 is consistent with, and the shipped sRGB profile states 2.0.0, which names none.

/// The row as the shipped `as-shown` profile states it for part 4.
const PROFILE_TEXT_ROW_FOUR: &str = "[site.\"graphics/icc-profiles-carry-the-tags-their-version-requires\"]\n\
     remedy = \"supply\"\n\
     copyright = \"This profile stated no copyright information.\"\n";

/// `profile` restated as version `major`.`minor`.0, the header's bytes 8 and 9 (ICC.1 section
/// 6.1.3), with the identity a profile's own bytes give it cleared since they changed.
fn stating_version(mut profile: Vec<u8>, major: u8, minor: u8) -> Vec<u8> {
    profile[8] = major;
    profile[9] = minor << 4;
    profile[84..100].fill(0);
    profile
}

#[test]
fn under_part_four_a_profile_lacking_only_its_copyright_is_given_the_operators_text() {
    let row = "graphics/icc-profiles-carry-the-tags-their-version-requires";
    let target = Target::Four(Flavour::Plain);
    for (major, minor) in [(2, 2), (4, 0)] {
        let profile = stating_version(srgb_without_a_copyright(), major, minor);
        let source = an_icc_space_on(Conforming::default(), &profile, "");
        let (refused, nothing) = to_part_four(&source);
        assert!(
            matches!(decision(&refused, row), Decision::Refused(_)),
            "{:?}",
            decision(&refused, row)
        );
        assert!(nothing.is_none());
        let (report, output) =
            convert_with_plan(&source, &plan_from(PROFILE_TEXT_ROW_FOUR, target));
        let Decision::Configured { rewrite, .. } = decision(&report, row) else {
            panic!("the supply answers the site: {:?}", decision(&report, row));
        };
        assert_eq!(rewrite, Rewrite::ProfileTextSupplied);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert_eq!(drawn(&source), drawn(&output));
    }
}

#[test]
fn under_part_four_a_profile_this_reader_cannot_draw_through_is_written_as_its_alternate() {
    let row = "graphics/icc-profiles-carry-the-tags-their-version-requires";
    let alternate = "/Alternate [/CalRGB << /WhitePoint [0.9505 1 1.089] >>]";
    let profile = stating_version(a_profile_with_no_transform(), 2, 2);
    let source = an_icc_space_on(Conforming::default(), &profile, alternate);
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::ProfileAlternateWritten,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_profile_naming_a_version_no_held_text_is_for_is_not_this_rows_under_part_four() {
    // Part 4 holds the profile to the edition its header names, and 2.0.0 names none this tree
    // holds: the row's reading passes it over, so the conversion has nothing here to answer.
    let row = "graphics/icc-profiles-carry-the-tags-their-version-requires";
    let source = an_icc_space_on(Conforming::default(), &srgb_without_a_copyright(), "");
    assert!(
        holds(&source, Target::Four(Flavour::Plain))
            .failures()
            .all(|failed| failed.id != row)
    );
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 and ISO 19005-4 section 6.2.3's class and colour-space row: a destination profile
// this reader does not draw through, written as the one a file stating no intent gets
// (`doc/adr/2007`).
// --------------------------------------------------------------------------------------------

/// A part 2 page painting in `DeviceRGB` under a PDF/A output intent whose destination profile is
/// `profile`, its stream stating `/N n`.
fn an_output_intent_over(profile: &[u8], n: u8) -> Vec<u8> {
    let mut hex = String::new();
    for byte in profile {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    Conforming {
        catalog: "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFA1 \
                  /OutputConditionIdentifier (Producer's own) /DestOutputProfile 6 0 R >>]"
            .to_owned(),
        objects: vec![format!(
            "<< /N {n} /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
            hex.len()
        )],
        contents: Some((String::new(), b"0 0.4 0.6 rg 10 10 50 50 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// A profile header stating a colour space neither part admits for a destination profile, and
/// nothing this reader can draw through.
fn a_destination_profile_over_no_admitted_space() -> Vec<u8> {
    let mut profile = a_profile_with_no_transform();
    profile[16..20].copy_from_slice(b"YYY ");
    profile
}

#[test]
fn a_destination_profile_this_reader_cannot_draw_through_is_written_as_srgb() {
    let row = "graphics/destination-profile-class-and-colour-space";
    let source = an_output_intent_over(&a_destination_profile_over_no_admitted_space(), 3);
    let (report, output) = to_part_two(&source);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Stated {
                rewrite: Rewrite::DestinationProfileReplaced,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // The producer's identification stays, beside the profile written at the same object.
    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    let [entry] = intents.as_array().expect("an array") else {
        panic!("one entry, the producer's");
    };
    let entry = document.resolve(entry);
    let identifier = document.get_key(
        entry.as_dict().expect("a dictionary"),
        "OutputConditionIdentifier",
    );
    assert_eq!(
        identifier.as_string().map(<[u8]>::to_vec),
        Some(b"Producer's own".to_vec())
    );
    assert!(conversion(&report).profile.is_some(), "the report names it");
    // This reader drew the source as though no intent were stated, and draws the output through
    // the shipped sRGB profile: within a part of a 255th, the intent's own statement.
    assert_drawn_within(&drawn(&source), &drawn(&output), 1.0 / 255.0);
}

#[test]
fn an_unreadable_destination_profile_outside_an_rgb_slot_stays_refused() {
    let row = "graphics/destination-profile-class-and-colour-space";
    let (report, output) = to_part_two(&an_output_intent_over(
        &a_destination_profile_over_no_admitted_space(),
        4,
    ));
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("refused: {:?}", decision(&report, row));
    };
    assert!(sentence.contains("10.4.2.5"), "{sentence}");
    assert!(output.is_none());
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 and ISO 19005-4 section 6.2.3's tag and identifier rows, failed by the destination
// profile's header alone: the header restated as what the profile's bytes are (`doc/adr/2021`).
// --------------------------------------------------------------------------------------------

#[test]
fn a_version_five_header_on_a_1998_destination_profile_is_restated_and_draws_the_same() {
    // The shape of the veraPDF corpus's `6-2-3-t01-fail-d`: a version 2 matrix-and-curve display
    // profile whose header names ICC.2:2023, which builds no profile that way.
    let mut profile = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the shipped profile is in the tree");
    profile[8..12].copy_from_slice(&[5, 0, 0, 0]);
    let source = an_output_intent_over(&profile, 3);
    let failed: Vec<_> = holds(&source, Target::Two(Level::B))
        .failures()
        .map(|failed| failed.id)
        .collect();
    let rows = [
        "graphics/destination-profile-carries-the-tags-its-class-requires",
        "graphics/destination-profile-states-a-correct-profile-id",
    ];
    for row in rows {
        assert!(failed.contains(&row), "{row} fails the source: {failed:?}");
    }
    let (report, output) = to_part_two(&source);
    for row in rows {
        assert!(
            matches!(
                decision(&report, row),
                Decision::Stated {
                    rewrite: Rewrite::DestinationProfileRestated,
                    ..
                }
            ),
            "{row}: {:?}",
            decision(&report, row)
        );
    }
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // The page is drawn through the same tags before and after (trap 182).
    assert_eq!(drawn(&source), drawn(&output));
}

#[test]
fn a_destination_profile_short_of_a_tag_under_its_own_edition_stays_refused() {
    // A version 4.4 profile missing a colorant tag: supplying it would be writing the producer's
    // profile, so the tag row keeps its refusal with the sentence that says so.
    let mut profile = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/icc/sRGB2014.icc"
    ))
    .expect("the shipped profile is in the tree");
    profile[8..12].copy_from_slice(&[4, 0x40, 0, 0]);
    rename_tag(&mut profile, *b"rXYZ", *b"zzzz");
    let row = "graphics/destination-profile-carries-the-tags-its-class-requires";
    let (report, output) = to_part_two(&an_output_intent_over(&profile, 3));
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("refused: {:?}", decision(&report, row));
    };
    assert!(
        sentence.contains("writing the producer's profile"),
        "{sentence}"
    );
    assert!(output.is_none());
}

/// Two display lists alike in every word and within `tolerance` in every number.
fn assert_drawn_within(before: &str, after: &str, tolerance: f64) {
    fn split(text: &str) -> (String, Vec<f64>) {
        let mut shape = String::new();
        let mut numbers = Vec::new();
        let mut token = String::new();
        for character in text.chars() {
            let continues = !token.is_empty()
                && (character.is_ascii_digit()
                    || character == '.'
                    || character == 'e'
                    || (character == '-' && token.ends_with('e')));
            if continues || character.is_ascii_digit() || (token.is_empty() && character == '-') {
                token.push(character);
                continue;
            }
            if token == "-" {
                shape.push('-');
            } else if !token.is_empty() {
                numbers.push(token.parse().expect("a number"));
                shape.push('#');
            }
            token.clear();
            shape.push(character);
        }
        if !token.is_empty() {
            numbers.push(token.parse().expect("a number"));
            shape.push('#');
        }
        (shape, numbers)
    }
    let (before_shape, before_numbers) = split(before);
    let (after_shape, after_numbers) = split(after);
    assert_eq!(before_shape, after_shape);
    for (was, is) in before_numbers.iter().zip(&after_numbers) {
        assert!((was - is).abs() <= tolerance, "{was} became {is}");
    }
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.7.3.4: a producer's own structure type mapped to a standard one on the
// operator's word (`doc/adr/1990` section 6).
// --------------------------------------------------------------------------------------------

/// A tagged part 2 document whose one element is a `Chapter` holding a `Sidebar`, with the root's
/// `/RoleMap` stating `map`.
fn a_producers_own_types(map: &str) -> Vec<u8> {
    Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R".to_owned(),
        objects: vec![
            format!("<< /Type /StructTreeRoot /K [7 0 R] {map} >>"),
            "<< /Type /StructElem /S /Chapter /P 6 0 R /K [8 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /Sidebar /P 7 0 R /K [] >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// The operator's table for those two types.
const ROLE_MAP_ROW: &str = "[site.\"logical-structure/role-map-terminates-at-a-standard-type\"]\n\
     remedy = \"supply\"\n\
     role-map = { Chapter = \"Sect\", Sidebar = \"Note\" }\n";

#[test]
fn a_producers_own_types_are_mapped_where_the_operators_table_names_them() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let target = Target::Two(Level::A);
    let (report, output) =
        convert_with_plan(&a_producers_own_types(""), &plan_from(ROLE_MAP_ROW, target));
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!("the supply answers the site: {:?}", decision(&report, row));
    };
    assert_eq!(rewrite, Rewrite::RoleMapSupplied);
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&written, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&written);
    assert!(text.contains("/Chapter /Sect") && text.contains("/Sidebar /Note"));
    assert_eq!(
        conversion(&report).supplied.len(),
        2,
        "the report names both"
    );
}

#[test]
fn the_producers_own_role_map_entries_are_kept_and_only_the_unmapped_type_gains_one() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let target = Target::Two(Level::A);
    let source = a_producers_own_types("/RoleMap << /Chapter /Part >>");
    let (report, output) = convert_with_plan(&source, &plan_from(ROLE_MAP_ROW, target));
    assert!(matches!(
        decision(&report, row),
        Decision::Configured {
            rewrite: Rewrite::RoleMapSupplied,
            ..
        }
    ));
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let text = String::from_utf8_lossy(&written);
    assert!(
        text.contains("/Chapter /Part"),
        "the producer's entry stands"
    );
    assert!(
        !text.contains("/Chapter /Sect"),
        "and the table does not overrule it"
    );
    assert!(text.contains("/Sidebar /Note"));
}

#[test]
fn a_type_the_operators_table_does_not_name_stays_refused() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let target = Target::Two(Level::A);
    let partial = "[site.\"logical-structure/role-map-terminates-at-a-standard-type\"]\n\
                   remedy = \"supply\"\nrole-map = { Chapter = \"Sect\" }\n";
    let (report, output) =
        convert_with_plan(&a_producers_own_types(""), &plan_from(partial, target));
    let Decision::Refused(Because::NotBuiltYet(sentence)) = decision(&report, row) else {
        panic!("refused: {:?}", decision(&report, row));
    };
    assert!(sentence.contains("role-map"), "{sentence}");
    assert!(output.is_none());
}

/// ISO 19005-2 section 6.7.3.4's refusal names each type it waits on (ADR 9367).
///
/// What the operator's `role-map` has to state is a standard type for each type the producer's
/// tree ends at, and those names are in the file, not in the refusal's sentence: the report lists
/// each with the elements ending at it, leaves out a type the operator's table already answers,
/// and says of a type only PDF 2.0 defines that it is one, since the clause names ISO 32000-1's
/// list (ADR 5857).
#[test]
fn the_role_map_refusal_names_each_type_the_operators_table_has_to_answer() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let target = Target::Two(Level::A);
    let source = a_chain_of_types(&["Chapter", "Sidebar", "Sidebar", "Title"], "");
    let named = |report: &Converted| {
        conversion(report)
            .unmapped_types
            .iter()
            .map(|unmapped| {
                (
                    unmapped.name.clone(),
                    unmapped.elements,
                    unmapped.only_pdf_two,
                )
            })
            .collect::<Vec<_>>()
    };

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(matches!(
        decision(&report, row),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
    assert!(output.is_none());
    assert_eq!(
        named(&report),
        [
            ("Chapter".to_owned(), 1, false),
            ("Sidebar".to_owned(), 2, false),
            ("Title".to_owned(), 1, true),
        ]
    );
    let rendered = conversion(&report).render();
    assert!(
        rendered.contains("      Sidebar, at 2 elements"),
        "{rendered}"
    );
    assert!(
        rendered.contains("      Title, at 1 element, a type only PDF 2.0 defines"),
        "{rendered}"
    );
    let json = report.to_json().render();
    assert!(
        json.contains("\"unmapped_structure_types\"") && json.contains("\"Sidebar\""),
        "{json}"
    );

    let partial =
        format!("[site.\"{row}\"]\nremedy = \"supply\"\nrole-map = {{ Chapter = \"Sect\" }}\n");
    let (report, output) = convert_with_plan(&source, &plan_from(&partial, target));
    assert!(output.is_none());
    assert_eq!(
        named(&report),
        [
            ("Sidebar".to_owned(), 2, false),
            ("Title".to_owned(), 1, true),
        ],
        "the type the table answers is not asked again"
    );

    let whole = format!(
        "[site.\"{row}\"]\nremedy = \"supply\"\nrole-map = {{ Chapter = \"Sect\", Sidebar = \
         \"Note\", Title = \"H1\" }}\n"
    );
    let (report, output) = convert_with_plan(&source, &plan_from(&whole, target));
    assert!(output.is_some(), "{}", conversion(&report).render());
    assert!(
        named(&report).is_empty(),
        "nothing is asked of an answered row"
    );
}

/// `doc/pdf-a-conversion-limits.md` section 5.1 step 3's Ask lists, beside each unmapped type,
/// "the standard types it could map to" (ADR 9391). The offer is ISO 32000-1 section 14.8.4's whole list,
/// narrowed only where the standard narrows it: an element holding a content item directly is no
/// grouping element, by section 14.8.4.2's "Grouping elements shall be used solely to group other
/// structure elements; they are not directly associated with content items". Beside it, a standard
/// type that has the same letters in other case (`Lbody` is not `LBody`, §7.3.5) and the preset's
/// entry for a type only PDF 2.0 defines, both as facts beside the list and never as the choice.
#[test]
fn the_role_map_refusal_offers_the_standard_types_each_type_could_map_to() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let source = Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R".to_owned(),
        objects: vec![
            "<< /Type /StructTreeRoot /K [7 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /Chapter /P 6 0 R /K [8 0 R 9 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /Lbody /P 7 0 R /Pg 3 0 R /K [0] >>".to_owned(),
            "<< /Type /StructElem /S /Title /P 7 0 R /K [] >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();

    let (report, output) = convert(&source, Target::Two(Level::A), Authorisations::default());
    assert!(output.is_none());
    assert!(matches!(
        decision(&report, row),
        Decision::Refused(Because::NotBuiltYet(_))
    ));
    let offered = |name: &str| {
        conversion(&report)
            .unmapped_types
            .iter()
            .find(|unmapped| unmapped.name == name)
            .cloned()
            .unwrap_or_else(|| panic!("{name} is not listed: {}", conversion(&report).render()))
    };
    let grouping = [
        "Document",
        "Part",
        "Art",
        "Sect",
        "Div",
        "BlockQuote",
        "Caption",
        "TOC",
        "TOCI",
        "Index",
        "NonStruct",
        "Private",
    ];

    let chapter = offered("Chapter");
    assert_eq!(chapter.could_map_to.len(), 49, "{:?}", chapter.could_map_to);
    assert!(!chapter.holds_content);
    assert_eq!((chapter.same_letters, chapter.preset_maps_to), (None, None));

    let body = offered("Lbody");
    assert!(body.holds_content);
    assert_eq!(body.could_map_to.len(), 37, "{:?}", body.could_map_to);
    assert!(
        grouping
            .iter()
            .all(|standard| !body.could_map_to.contains(standard)),
        "{:?}",
        body.could_map_to
    );
    assert!(body.could_map_to.contains(&"LBody"));
    assert_eq!(body.same_letters, Some("LBody"));

    let title = offered("Title");
    assert!(title.only_pdf_two);
    assert_eq!(title.preset_maps_to, Some("H1"));
    assert!(
        !title.could_map_to.contains(&"Title"),
        "a part 2 file maps to ISO 32000-1's list"
    );

    let rendered = conversion(&report).render();
    assert!(
        rendered.contains(
            "no grouping type, since its elements hold content directly (ISO 32000-1 14.8.4.2); \
             LBody has the same letters in other case"
        ),
        "{rendered}"
    );
    assert!(
        rendered.contains("; the pdf-2.0-types preset maps it to H1"),
        "{rendered}"
    );
    let json = report.to_json().render();
    assert!(
        json.contains("\"could_map_to\"") && json.contains("\"same_letters_as\""),
        "{json}"
    );
}

/// An element stating no `/S` has no structure type, so ISO 19005-2 section 6.7.3.4 has nothing
/// of it to map: the validator passes it over, and Table 355's required `/S` is a requirement of
/// its own. The supply passes it over too, rather than refusing every entry the operator's table
/// answers for the rest of the tree (ADR 9391).
#[test]
fn an_element_stating_no_type_does_not_stop_the_role_map_the_operator_supplied() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let target = Target::Two(Level::A);
    let source = Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R".to_owned(),
        objects: vec![
            "<< /Type /StructTreeRoot /K [7 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /Chapter /P 6 0 R /K [8 0 R] >>".to_owned(),
            "<< /Type /StructElem /P 7 0 R /K [] >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let table =
        format!("[site.\"{row}\"]\nremedy = \"supply\"\nrole-map = {{ Chapter = \"Sect\" }}\n");
    let (report, _) = convert_with_plan(&source, &plan_from(&table, target));
    assert!(
        decision(&report, row).proceeds(),
        "{}",
        conversion(&report).render()
    );
}

/// A tagged part 2 document whose elements are a chain of `types`, each the parent of the next.
fn a_chain_of_types(types: &[&str], extra: &str) -> Vec<u8> {
    let mut objects = vec![format!("<< /Type /StructTreeRoot /K [7 0 R] {extra} >>")];
    for (at, kind) in types.iter().enumerate() {
        let number = at.saturating_add(7);
        let parent = if at == 0 { 6 } else { number.saturating_sub(1) };
        let kids = if at.saturating_add(1) == types.len() {
            String::new()
        } else {
            format!("{} 0 R", number.saturating_add(1))
        };
        objects.push(format!(
            "<< /Type /StructElem /S /{kind} /P {parent} 0 R /K [{kids}] >>"
        ));
    }
    Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R".to_owned(),
        objects,
        ..Conforming::part_two()
    }
    .build()
}

/// ISO 19005-2 section 6.7.3.4 for the types ISO 32000-2 Annex M lists as defined only in the PDF
/// 2.0 namespace, on the owner's answer A2218 (ADR 6199): with nobody's map the row stays the
/// refusal, and an operator who names `role-map-preset = "pdf-2.0-types"` is given the preset's
/// entries, each reported as the preset's. `Artifact` is not in the preset, so it stays refused
/// unless the operator's own `role-map` names it, which decides before the preset.
#[test]
fn the_pdf_two_preset_maps_the_types_only_pdf_two_defines_where_the_operator_names_it() {
    let row = "logical-structure/role-map-terminates-at-a-standard-type";
    let target = Target::Two(Level::A);
    let preset = |table: &str| {
        format!(
            "[site.\"{row}\"]\nremedy = \"supply\"\nrole-map-preset = \"pdf-2.0-types\"\n{table}"
        )
    };
    let source = a_chain_of_types(&["Title", "Em", "H8", "DocumentFragment"], "");

    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        matches!(
            decision(&report, row),
            Decision::Refused(Because::NotBuiltYet(_))
        ),
        "the default is the refusal: {:?}",
        decision(&report, row)
    );
    assert!(output.is_none());

    let (report, output) = convert_with_plan(&source, &plan_from(&preset(""), target));
    let Decision::Configured { rewrite, .. } = decision(&report, row) else {
        panic!("the preset answers the site: {:?}", decision(&report, row));
    };
    assert_eq!(rewrite, Rewrite::RoleMapSupplied);
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&written, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let path = std::path::Path::new(&directory).join("role-map-preset.pdf");
        std::fs::write(path, &written).expect("the artifact is written");
    }
    let mut mapped = role_map_of(&written);
    mapped.sort();
    assert_eq!(
        mapped,
        [
            ("DocumentFragment", "Div"),
            ("Em", "Span"),
            ("H8", "H6"),
            ("Title", "H1")
        ]
        .map(|(from, to)| (from.to_owned(), to.to_owned()))
    );
    let supplied = &conversion(&report).supplied;
    assert_eq!(supplied.len(), 4, "the report names each entry");
    assert!(
        supplied.iter().all(|fact| fact
            .value
            .contains("role-map-preset \"pdf-2.0-types\" the operator chose")),
        "{supplied:?}"
    );

    let artifact = a_chain_of_types(&["Title", "Artifact"], "");
    let (report, output) = convert_with_plan(&artifact, &plan_from(&preset(""), target));
    assert!(
        matches!(decision(&report, row), Decision::Refused(_)),
        "Artifact is not the preset's: {:?}",
        decision(&report, row)
    );
    assert!(output.is_none());
    let named = preset("role-map = { Artifact = \"NonStruct\", Title = \"P\" }\n");
    let (report, output) = convert_with_plan(&artifact, &plan_from(&named, target));
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let mut mapped = role_map_of(&written);
    mapped.sort();
    assert_eq!(
        mapped,
        [("Artifact", "NonStruct"), ("Title", "P")]
            .map(|(from, to)| (from.to_owned(), to.to_owned())),
        "the operator's own table decides before the preset"
    );

    let unknown = format!("[site.\"{row}\"]\nremedy = \"supply\"\nrole-map-preset = \"pdf-1.7\"\n");
    assert!(
        pdf_archive_convert::Configuration::read(&unknown, target).is_err(),
        "a preset this version does not know is a configuration error"
    );
}

/// A packet describing one extension schema whose one property is of a custom value type that
/// describes no field, and stating that property as a structure with one field in `field_ns` —
/// the shape of the veraPDF corpus's `6-6-2-3-3-t03-fail-b`.
fn a_packet_whose_structure_states_an_undescribed_field(field_ns: &str) -> String {
    let mut packet = String::new();
    packet.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    packet.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    packet.push_str("<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n");
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\">\n");
    packet.push_str("<pdfaid:part>2</pdfaid:part>\n<pdfaid:conformance>B</pdfaid:conformance>\n");
    packet.push_str("</rdf:Description>\n");
    packet.push_str(
        "<rdf:Description rdf:about=\"\" \
         xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\" \
         xmlns:pdfaType=\"http://www.aiim.org/pdfa/ns/type#\">\n\
         <pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaSchema:namespaceURI>http://acme.example/ns/1.0/</pdfaSchema:namespaceURI>\n\
         <pdfaSchema:prefix>acme</pdfaSchema:prefix>\n\
         <pdfaSchema:schema>Acme batches</pdfaSchema:schema>\n\
         <pdfaSchema:property><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaProperty:category>internal</pdfaProperty:category>\n\
         <pdfaProperty:description>The batch</pdfaProperty:description>\n\
         <pdfaProperty:name>Batch</pdfaProperty:name>\n\
         <pdfaProperty:valueType>BatchType</pdfaProperty:valueType>\n\
         </rdf:li></rdf:Seq></pdfaSchema:property>\n\
         <pdfaSchema:valueType><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\n\
         <pdfaType:description>A batch</pdfaType:description>\n\
         <pdfaType:namespaceURI>http://acme.example/batch/</pdfaType:namespaceURI>\n\
         <pdfaType:prefix>batch</pdfaType:prefix>\n\
         <pdfaType:type>BatchType</pdfaType:type>\n\
         </rdf:li></rdf:Seq></pdfaSchema:valueType>\n\
         </rdf:li></rdf:Bag></pdfaExtension:schemas>\n</rdf:Description>\n",
    );
    packet.push_str("<rdf:Description rdf:about=\"\" ");
    packet.push_str("xmlns:acme=\"http://acme.example/ns/1.0/\" ");
    packet.push_str("xmlns:batch=\"");
    packet.push_str(field_ns);
    packet.push_str("\">\n");
    packet.push_str("<acme:Batch rdf:parseType=\"Resource\">\n");
    packet.push_str("<batch:number>4417</batch:number>\n</acme:Batch>\n");
    packet.push_str("</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    packet
}

#[test]
fn a_structure_field_its_value_type_leaves_out_is_described_in_that_type() {
    // ISO 19005-2 section 6.6.2.3.1 requires a property to use the extension schema describing
    // it, and section 6.6.2.3.3's Tables 5 and 6 are the whole of what describes a value type's
    // fields. The field's namespace and name are the packet's and its value type is the form its
    // serialisation shows; Table 6's description is nowhere in the file, so the decision is
    // `Stated` for the container's reason, one level down (`doc/adr/2050`).
    let source = a_document_carrying(
        a_packet_whose_structure_states_an_undescribed_field("http://acme.example/batch/"),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let requirement = "metadata/extension-schema-structure-fields-are-described";

    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(&report, requirement);
    let Decision::Stated {
        rewrite,
        reinterprets,
    } = decided
    else {
        panic!("described without anything to authorise: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::ExtensionFieldDescribed);
    assert!(
        reinterprets.contains("one fixed sentence"),
        "{reinterprets}"
    );
    let output = output.expect("nothing is lost, so it converts");
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);

    let described = &conversion(&report).described_fields;
    assert_eq!(described.len(), 1, "one field described: {described:?}");
    let field = described.first().expect("the field described");
    assert_eq!(
        (
            field.type_name.as_str(),
            field.namespace.as_str(),
            field.name.as_str(),
            field.value_type.as_str()
        ),
        ("BatchType", "http://acme.example/batch/", "number", "Text")
    );
    let written = String::from_utf8_lossy(&output);
    assert!(
        written.contains("<pdfaField:name>number</pdfaField:name>"),
        "{written}"
    );
    assert!(
        written.contains("<batch:number>4417</batch:number>"),
        "and the producer's field is still in the packet: describing it is what keeps it"
    );
}

#[test]
fn a_structure_field_in_another_namespace_than_its_type_is_refused_by_name() {
    // Table 5 gives a value type one field namespace, so a field named in another has no
    // description it could be added to; the document is refused rather than half-described.
    let source = a_document_carrying(
        a_packet_whose_structure_states_an_undescribed_field("http://acme.example/elsewhere/"),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "nothing is written");
    let decided = decision(
        &report,
        "metadata/extension-schema-structure-fields-are-described",
    );
    let Decision::Refused(because) = decided else {
        panic!("refused by name: {decided:?}");
    };
    assert!(
        format!("{because:?}").contains("namespace other than the field namespace"),
        "{because:?}"
    );
}

/// The operator's description of their own `batch:number` field (`doc/adr/2082`).
const FIELD_DESCRIPTION_ROW: &str = "[site.\"metadata/extension-schema-structure-fields-are-described\"]\n\
     remedy = \"supply\"\n\
     field-descriptions = { \"http://acme.example/batch/number\" = \"The batch's number in the plant register\" }\n";

#[test]
fn an_operators_field_description_is_written_where_their_table_names_the_field() {
    // ISO 19005-2 section 6.6.2.3.3's Table 6 requires a field's description and the file states
    // none; the operator whose pipeline writes the field states what it means, and the report and
    // `xmpMM:History` say the sentence is theirs (`doc/adr/2082`).
    let source = a_document_carrying(
        a_packet_whose_structure_states_an_undescribed_field("http://acme.example/batch/"),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let requirement = "metadata/extension-schema-structure-fields-are-described";
    let (report, output) = convert_with_plan(&source, &plan_from(FIELD_DESCRIPTION_ROW, target));
    let Decision::Configured { rewrite, .. } = decision(&report, requirement) else {
        panic!(
            "the supply answers the site: {:?}",
            decision(&report, requirement)
        );
    };
    assert_eq!(rewrite, Rewrite::ExtensionFieldDescribed);
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&written, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = String::from_utf8_lossy(&written);
    assert!(
        text.contains(
            "<pdfaField:description>The batch's number in the plant register</pdfaField:description>"
        ),
        "{text}"
    );
    let described = &conversion(&report).described_fields;
    let field = described.first().expect("the field described");
    assert!(field.supplied && described.len() == 1, "{described:?}");
    let supplied = &conversion(&report).supplied;
    assert_eq!(
        supplied.len(),
        1,
        "the report names the one field: {supplied:?}"
    );
    assert!(
        text.contains("http://acme.example/batch/number"),
        "and the packet's history names it: {text}"
    );
}

#[test]
fn a_field_the_operators_table_does_not_name_keeps_the_converters_sentence() {
    // A table naming none of this document's fields has answered nothing, so the site keeps the
    // table's statement — naming one's own fields never stops a document over somebody else's.
    let source = a_document_carrying(
        a_packet_whose_structure_states_an_undescribed_field("http://acme.example/batch/"),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let elsewhere = FIELD_DESCRIPTION_ROW.replace("batch/number", "batch/weight");
    let (report, output) = convert_with_plan(&source, &plan_from(&elsewhere, target));
    let decided = decision(
        &report,
        "metadata/extension-schema-structure-fields-are-described",
    );
    assert!(
        matches!(decided, Decision::Stated { .. }),
        "the converter's statement: {decided:?}"
    );
    let written = output.expect("it converts");
    let text = String::from_utf8_lossy(&written);
    assert!(text.contains("described by the converter that archived it"));
    assert!(!text.contains("plant register"));
    let described = &conversion(&report).described_fields;
    assert!(
        described.iter().all(|field| !field.supplied),
        "{described:?}"
    );
}

#[test]
fn an_empty_field_description_is_refused_when_the_configuration_is_read() {
    // Table 6 makes the description required, and an empty one describes nothing.
    let target = Target::Two(Level::B);
    for text in [
        FIELD_DESCRIPTION_ROW.replace("The batch's number in the plant register", ""),
        FIELD_DESCRIPTION_ROW.replace("The batch's number in the plant register", "  "),
        FIELD_DESCRIPTION_ROW.replace("http://acme.example/batch/number", "number"),
    ] {
        let error =
            pdf_archive_convert::Configuration::read(&text, target).expect_err("refused when read");
        assert!(
            error.to_string().contains("field-descriptions"),
            "the error names the key: {error}"
        );
    }
}

#[test]
fn a_supplied_field_description_does_not_reach_a_field_in_another_namespace() {
    // The operator answered the question; whether this document can take the rewrite is still
    // the preparation's to say, and Table 5 gives a type one field namespace.
    let source = a_document_carrying(
        a_packet_whose_structure_states_an_undescribed_field("http://acme.example/elsewhere/"),
        String::new(),
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_plan(&source, &plan_from(FIELD_DESCRIPTION_ROW, target));
    assert!(output.is_none(), "nothing is written");
    let decided = decision(
        &report,
        "metadata/extension-schema-structure-fields-are-described",
    );
    let Decision::Refused(because) = decided else {
        panic!("refused by name: {decided:?}");
    };
    assert!(
        format!("{because:?}").contains("namespace other than the field namespace"),
        "{because:?}"
    );
}

#[test]
fn a_three_dimensional_annotation_outside_the_engineering_flavour_is_the_forbidden_subtype_loss() {
    // ISO 19005-4 section 6.3.1 admits `3D` only in a PDF/A-4e file, so at PDF/A-4 and PDF/A-4f
    // it is a subtype the target does not admit: the same removal, under the same authorisation,
    // as the two subtype rows (`doc/adr/2051` section 4). At PDF/A-4e the row does not bind and
    // nothing is removed.
    let row = "annotations/three-dimensional-only-in-engineering-files";
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /3D /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 15",
            b"0 0 40 40 re f\n",
        )],
        ..Conforming::default()
    }
    .build();
    // PDF/A-4f binds the row too, and also requires an embedded file this fixture does not hold.
    let target = Target::Four(Flavour::Plain);
    {
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(output.is_none(), "unauthorised, nothing is written");
        assert!(
            matches!(
                decision(&report, row),
                Decision::Unauthorised {
                    losses,
                    ..
                } if losses == Losses::one(Loss::ForbiddenAnnotation)
            ),
            "{:?}",
            decision(&report, row)
        );
        let (report, output) = convert(&source, target, every_loss());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
        assert!(!String::from_utf8_lossy(&output).contains("/3D"));
    }

    // The poster the producer drew is a form XObject, so a `preserve` puts it back on the page
    // as it does for the subtype rows (`doc/adr/1123`).
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(
        matches!(
            decision(&report, row),
            Decision::Configured {
                kind: pdf_archive_convert::RemedyKind::Preserve,
                rewrite: Rewrite::ForbiddenAnnotationRemoved,
                ..
            }
        ),
        "{:?}",
        decision(&report, row)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    // §12.5.5's matrix maps the /BBox onto the /Rect's corner, so the producer's square is drawn
    // where it was; the relocation adds a clip to the box, which `doc/adr/1123` constructs.
    let poster = "transform: Transform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 20.0, f: 30.0 }";
    assert!(drawn(&source).contains(poster));
    assert!(drawn(&output).contains(poster), "the poster is still drawn");
}

// --------------------------------------------------------------------------------------------
// ISO 19005-2 section 6.7.4: a `/Lang` that is not a language identifier, restated as the empty
// identifier for an unknown language or as the operator's tag (`doc/adr/2066`, `doc/adr/2067`).
// --------------------------------------------------------------------------------------------

/// The content stream the language fixture draws: ISO 32000-2 §14.9.2.3's EXAMPLE 1 shape, a
/// `Span` property list written into the `BDC` operator's operands, around a mark.
const SPAN_CONTENTS: &[u8] = b"q /Span <</Lang (es_MX) /ActualText (x)>> BDC 0 0 10 10 re f EMC Q";

/// A tagged part 2 document stating three malformed `/Lang` entries: the catalog's, one
/// structure element's, and one inline property list's.
fn three_malformed_languages() -> Vec<u8> {
    Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en_GB)".to_owned(),
        objects: vec![
            "<< /Type /StructTreeRoot /K [7 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /P /P 6 0 R /K [] /Lang (de/AT) >>".to_owned(),
        ],
        contents: Some((String::new(), SPAN_CONTENTS.to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

const CATALOG_LANG: &str = "logical-structure/catalog-language-identifier";
const MARKED_LANG: &str = "logical-structure/element-and-property-list-language-identifiers";

#[test]
fn a_malformed_language_identifier_states_an_unknown_language_once_the_loss_is_authorised() {
    // ISO 32000-2 §14.9.2.2: "A language identifier shall either be the empty text string, to
    // indicate that the language is unknown, or a Language-Tag as defined in BCP 47." Correcting a
    // tag is `doc/questions/A48`'s forbidden half, and removing the entry would let §14.9.2.3's
    // inheritance assert a parent's language, so the empty identifier is what is written.
    let source = three_malformed_languages();
    let target = Target::Two(Level::A);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, so nothing is written");
    for (row, rewrite) in [
        (CATALOG_LANG, Rewrite::CatalogLanguageRestated),
        (MARKED_LANG, Rewrite::MarkedLanguagesRestated),
    ] {
        assert_eq!(
            decision(&report, row),
            Decision::Unauthorised {
                losses: Losses::one(Loss::LanguageIdentifier),
                rewrite,
            }
        );
    }

    let authorised = Authorisations {
        language_identifier: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&written, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    let restated = &conversion(&report).restated_languages;
    let stated: BTreeSet<&str> = restated.iter().map(|row| row.stated.as_str()).collect();
    assert_eq!(
        stated,
        BTreeSet::from(["en_GB", "de/AT", "es_MX"]),
        "{restated:?}"
    );
    assert!(restated.iter().all(|row| row.now.is_empty()));

    // Every other byte of the producer's stream crosses as it was (`doc/adr/2067`).
    let expected = b"q /Span <</Lang () /ActualText (x)>> BDC 0 0 10 10 re f EMC Q";
    assert_eq!(decoded_contents(&written), expected.to_vec());
    let text = String::from_utf8_lossy(&written);
    assert!(!text.contains("en_GB") && !text.contains("de/AT"));
}

/// The two rows an operator who knows the archive's language writes.
const LANGUAGE_ROWS: &str = "[site.\"logical-structure/catalog-language-identifier\"]\n\
     remedy = \"supply\"\nlanguage = \"de-AT\"\n\
     [site.\"logical-structure/element-and-property-list-language-identifiers\"]\n\
     remedy = \"supply\"\nlanguage = \"de-AT\"\n";

#[test]
fn an_operators_language_is_written_where_the_file_states_a_malformed_one() {
    let target = Target::Two(Level::A);
    let (report, output) = convert_with_plan(
        &three_malformed_languages(),
        &plan_from(LANGUAGE_ROWS, target),
    );
    for (row, expected) in [
        (CATALOG_LANG, Rewrite::CatalogLanguageRestated),
        (MARKED_LANG, Rewrite::MarkedLanguagesRestated),
    ] {
        let Decision::Configured { rewrite, .. } = decision(&report, row) else {
            panic!("the supply answers {row}: {:?}", decision(&report, row));
        };
        assert_eq!(rewrite, expected);
    }
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&written, target).verdict(), Verdict::Conforms);
    let expected = b"q /Span <</Lang (de-AT) /ActualText (x)>> BDC 0 0 10 10 re f EMC Q";
    assert_eq!(decoded_contents(&written), expected.to_vec());
    let document =
        Document::open_with_limits(written.clone(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    assert_eq!(
        document.get_key(&catalog, "Lang").as_string(),
        Some(&b"de-AT"[..])
    );
    assert_eq!(
        conversion(&report).supplied.len(),
        3,
        "the report names every entry the operator's tag was written over"
    );
}

#[test]
fn a_language_the_configuration_states_is_held_to_bcp_47_and_an_empty_one_stops() {
    let target = Target::Two(Level::A);
    let malformed = LANGUAGE_ROWS.replace("de-AT", "de_AT");
    assert!(
        pdf_archive_convert::Configuration::read(&malformed, target).is_err(),
        "a supply may not write a tag the requirement it answers refuses"
    );
    let empty = LANGUAGE_ROWS.replace("de-AT", "");
    let (report, output) =
        convert_with_plan(&three_malformed_languages(), &plan_from(&empty, target));
    assert!(
        output.is_none(),
        "an operator who stated nothing has supplied nothing"
    );
    assert!(matches!(
        decision(&report, CATALOG_LANG),
        Decision::Unauthorised {
            losses,
            ..
        } if losses == Losses::one(Loss::LanguageIdentifier)
    ));
}

#[test]
fn a_well_formed_language_identifier_is_not_touched() {
    let source = Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Lang (en-GB)".to_owned(),
        objects: vec![
            "<< /Type /StructTreeRoot /K [7 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /P /P 6 0 R /K [] /Lang () >>".to_owned(),
        ],
        contents: Some((String::new(), b"/Span <</Lang (es-MX)>> BDC EMC".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::A);
    let held = holds(&source, target);
    assert!(
        held.failures()
            .all(|judgement| judgement.id != CATALOG_LANG && judgement.id != MARKED_LANG),
        "{}",
        held.render()
    );
}

#[test]
fn a_stream_the_hexadecimal_repair_also_reaches_carries_both_edits() {
    // `super::hexadecimal` writes §7.3.4.3's assumed final digit into the same stream, and the
    // respelling starts from the repaired bytes, so the one stream written carries the two.
    let source = Conforming {
        catalog: "/MarkInfo << /Marked true >> /StructTreeRoot 6 0 R".to_owned(),
        objects: vec!["<< /Type /StructTreeRoot /K [] >>".to_owned()],
        contents: Some((
            String::new(),
            b"q /Span <</Lang (es_MX) /ActualText <FEFF0041A>>> BDC 0 0 10 10 re f EMC Q".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::A);
    let authorised = Authorisations {
        language_identifier: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let written = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&written, target).verdict(), Verdict::Conforms);
    let expected = b"q /Span <</Lang () /ActualText <FEFF0041A0>>> BDC 0 0 10 10 re f EMC Q";
    assert_eq!(decoded_contents(&written), expected.to_vec());
}

// --------------------------------------------------------------------------------------------
// ISO 19005-4 section 6.3.1: a `FileAttachment` annotation outside PDF/A-4f goes in the subtype
// rows' removal, and the file its `/FS` names stays in the name tree (`doc/adr/2067` section 4).
// --------------------------------------------------------------------------------------------

/// A part 4 page holding one `FileAttachment` annotation whose specification names a text file.
fn a_file_attachment_annotation() -> Vec<u8> {
    a_file_attachment_annotation_beside(String::new())
}

/// The same, with `catalog` added to the catalog dictionary.
fn a_file_attachment_annotation_beside(catalog: String) -> Vec<u8> {
    Conforming {
        catalog,
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /FileAttachment /Rect [20 30 40 60] /F 4 /FS 7 0 R \
             /AP << /N 9 0 R >> >>"
                .to_owned(),
            "<< /Type /Filespec /F (notes.txt) /UF (notes.txt) /EF << /F 8 0 R /UF 8 0 R >> \
             /AFRelationship /Unspecified >>"
                .to_owned(),
        ],
        binary_objects: vec![
            stream(
                "/Type /EmbeddedFile /Subtype /text#2Fplain \
                 /Params << /ModDate (D:20260101000000Z) >> /Length 6",
                b"notes\n",
            ),
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 30] /Length 15",
                b"0 0 20 30 re f\n",
            ),
        ],
        ..Conforming::default()
    }
    .build()
}

#[test]
fn a_file_attachment_annotation_outside_its_flavour_goes_and_its_file_stays_in_the_name_tree() {
    let row = "annotations/file-attachment-only-in-embedded-file-files";
    let source = a_file_attachment_annotation();
    // PDF/A-4e admits any embedded file (ISO 19005-4 Annex B), so the file stays as it is; at
    // PDF/A-4 it would have to be a PDF/A file of its own, which is that row's question.
    let target = Target::Four(Flavour::E);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none(), "unauthorised, nothing is written");
    assert!(matches!(
        decision(&report, row),
        Decision::Unauthorised {
            losses,
            rewrite: Rewrite::ForbiddenAnnotationRemoved,
        } if losses == Losses::one(Loss::ForbiddenAnnotation)
    ));
    let authorised = Authorisations {
        forbidden_annotation: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());

    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let names = names.as_dict().expect("a name dictionary");
    let tree = document.get_key(names, "EmbeddedFiles");
    let tree = tree.as_dict().expect("an EmbeddedFiles tree");
    let entries = document.get_key(tree, "Names");
    let entries = entries.as_array().expect("one node");
    assert_eq!(
        entries.first().and_then(pdf_syntax::Object::as_string),
        Some(&b"notes.txt"[..])
    );
    assert!(
        document.get_key(&catalog, "AF").is_null(),
        "nothing new is associated"
    );
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    assert!(
        document
            .get_key(&page.dict, "Annots")
            .as_array()
            .is_none_or(<[_]>::is_empty),
        "the annotation is gone"
    );
    let kept = &conversion(&report).kept_attachments;
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept.first().map(|row| row.name.as_str()), Some("notes.txt"));
}

#[test]
fn a_configuration_may_not_ask_for_the_file_attachment_s_file_to_go_with_it() {
    let text = "[site.\"annotations/file-attachment-only-in-embedded-file-files\"]\n\
                remedy = \"discard\"\nkeep-attachment = false\n";
    assert!(pdf_archive_convert::Configuration::read(text, Target::Four(Flavour::Plain)).is_err());
}

#[test]
fn a_file_the_name_tree_already_files_is_not_filed_twice() {
    let source = a_file_attachment_annotation_beside(
        "/Names << /EmbeddedFiles << /Names [(notes.txt) 7 0 R] >> >>".to_owned(),
    );
    let target = Target::Four(Flavour::E);
    let authorised = Authorisations {
        forbidden_annotation: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, target, authorised);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(
        conversion(&report).kept_attachments,
        [] as [pdf_archive_convert::KeptAttachment; 0]
    );
    let document =
        Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("the output opens");
    let catalog = document.catalog().expect("a catalog");
    let names = document.get_key(&catalog, "Names");
    let tree = document.get_key(names.as_dict().expect("names"), "EmbeddedFiles");
    let entries = document.get_key(tree.as_dict().expect("a tree"), "Names");
    assert_eq!(
        entries.as_array().map(<[_]>::len),
        Some(2),
        "one key and one value"
    );
}

#[test]
fn relocated_marks_are_placed_by_the_matrix_the_annotation_was_drawn_with() {
    // ISO 32000-2 §12.5.5's AA is `Matrix × A` and §8.10.1's `Do` concatenates the stream's own
    // /Matrix, so the `cm` before the `Do` is A (`doc/adr/2091`). Neither clause rounds, so A is
    // written to the last bit the reader keeps: §7.3.3 reads a real, `pdf_syntax` holds it as an
    // `f64` and the interpreter narrows it to the `f32` it composes (`doc/adr/2090`). Over this
    // fixture the /Matrix moves the /BBox [5 5 45 45] to [0 0 40 40], both of /Rect's spans are
    // exactly 40 in `f32`, so A is a scale of 1 and a translation to /Rect's fractional lower-left
    // corner. Written as AA the marks moved by the /Matrix's (-5, -5); written to two places the
    // corner moved by up to 0.005 of a point, which on the veraPDF witness 6-3-1-t01-fail-f was 47
    // pixels at 72 dpi, at most 17 of 255.
    let marks = b"5 5 40 40 re f\n";
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Sound /Rect [20.0341 30.288 60.0341 70.288] /F 4 \
         /AP << /N 7 0 R >> >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [5 5 45 45] /Matrix [1 0 0 1 -5 -5] \
             /Length {}",
                marks.len()
            ),
            marks,
        )],
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let row = "annotations/subtype-defined-in-iso-32000-2";
    let plan = plan_from(
        &format!("[site.\"{row}\"]\nremedy = \"preserve\"\nplacement = \"append\"\n"),
        target,
    );
    let (_, output) = convert_with_plan(&source, &plan);
    let output = output.expect("the preservation converts");
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("the output opens");
    let page = pdf_model::Pages::new(&held)
        .get(0)
        .expect("the producer's own page");
    let content = String::from_utf8_lossy(&page.content(&held)).into_owned();
    let line = content
        .lines()
        .find(|line| line.ends_with(" cm"))
        .expect("the relocation concatenates §12.5.5's matrix");
    let read: Vec<f32> = line
        .split_whitespace()
        .filter_map(|operand| operand.parse::<f64>().ok())
        .map(|operand| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "the narrowing the interpreter applies to every operand it composes"
            )]
            let narrowed = operand as f32;
            narrowed
        })
        .collect();
    assert_eq!(
        read,
        vec![1.0, 0.0, 0.0, 1.0, 20.0341_f32, 30.288_f32],
        "the relocated matrix reads back as the one the annotation was drawn with: {line}"
    );
}

/// The `/DefaultRGB` a converted page's own resources state, resolved to its array.
fn default_rgb(document: &Document) -> Vec<pdf_syntax::Object> {
    let page = pdf_model::Pages::new(document).get(0).expect("one page");
    let resources = document
        .get_key(&page.dict, "Resources")
        .as_dict()
        .cloned()
        .expect("the page's own resources");
    let spaces = document
        .get_key(&resources, "ColorSpace")
        .as_dict()
        .cloned()
        .expect("a ColorSpace subdictionary");
    document
        .get_key(&spaces, "DefaultRGB")
        .as_array()
        .map(<[pdf_syntax::Object]>::to_vec)
        .expect("a DefaultRGB colour space array")
}

/// Asserts that `space` is an `ICCBased` array over a three-component profile stream.
fn is_icc_rgb(document: &Document, space: &[pdf_syntax::Object]) {
    assert_eq!(
        space
            .first()
            .and_then(|first| first.as_name())
            .map(|name| name.as_bytes().to_vec()),
        Some(b"ICCBased".to_vec())
    );
    let stream = document.resolve(space.get(1).expect("a profile stream"));
    let stream = stream.as_stream().expect("a stream");
    assert_eq!(document.get_key(&stream.dict, "N").as_integer(), Some(3));
}

#[test]
fn device_rgb_beside_the_files_own_cmyk_intent_takes_a_default_rgb() {
    // ISO 19005-4 section 6.2.4.3 licenses DeviceRGB through an RGB destination profile or a
    // device independent DefaultRGB, and section 6.2.3 lets the file state one profile — here its
    // own press's CMYK one. So the first licence is closed and the converter writes the second:
    // an ICCBased space over the ICC sRGB profile, which is what this reader drew DeviceRGB as
    // beside a CMYK intent (`doc/adr/2114`). The intent stays the producer's.
    let source = a_duplicated_profile(true, "", "", "1 0 0 rg 0 0 10 10 re f", &[]);
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(
        &report,
        "graphics/device-rgb-needs-a-default-a-blending-space-or-an-rgb-output-intent",
    );
    let Decision::Stated { rewrite, .. } = decided else {
        panic!("the default states an interpretation: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::DefaultRgb);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    is_icc_rgb(&document, &default_rgb(&document));
    let catalog = document.catalog().expect("a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    let intents = intents.as_array().expect("the producer's intents");
    assert_eq!(intents.len(), 1, "no second intent is written");
}

#[test]
fn a_group_blending_in_device_rgb_beside_a_cmyk_intent_takes_the_default_too() {
    // ISO 19005-4 section 6.2.9 holds a group's CS to section 6.2.4, and ISO 32000-2 §11.6.6's
    // Table 145 remaps a group's device space through the defaults of the current resource
    // dictionary — so the page's DefaultRGB answers the page group's DeviceRGB, which no CMYK
    // intent can. The content paints in DeviceCMYK, which the intent licenses: only the group row
    // fails, and it states no family of its own.
    let source = a_duplicated_profile(
        true,
        "",
        "/Group << /S /Transparency /CS /DeviceRGB >>",
        "0 0 0 1 k 0 0 10 10 re f",
        &[],
    );
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(
        &report,
        "graphics/transparency-group-colour-spaces-obey-the-colour-rules-of-part-four",
    );
    let Decision::Stated { rewrite, .. } = decided else {
        panic!("the default states an interpretation: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::DefaultRgb);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    is_icc_rgb(&document, &default_rgb(&document));
}

/// A fixture whose own `OutputIntents` names the shipped sRGB profile, written as objects 6 and 7.
fn with_its_own_rgb_intent(fixture: Conforming, page: &str, content: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in SRGB {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    Conforming {
        catalog: "/OutputIntents [7 0 R]".to_owned(),
        page: page.to_owned(),
        objects: vec![
            format!(
                "<< /N 3 /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
                hex.len()
            ),
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) \
             /DestOutputProfile 6 0 R >>"
                .to_owned(),
        ],
        contents: Some((String::new(), content.as_bytes().to_vec())),
        ..fixture
    }
    .build()
}

#[test]
fn a_supplied_press_profile_beside_the_files_own_rgb_intent_becomes_its_default_cmyk() {
    // The same document with the press's profile supplied: it is written as an ICCBased
    // DefaultCMYK, the producer's own RGB intent stays the only intent, and the statement is the
    // operator's — in the report and in the file's own xmpMM:History (ADR 2130).
    let source = with_its_own_rgb_intent(Conforming::default(), "", "0 0 0 1 k 0 0 10 10 re f");
    let target = Target::Four(Flavour::Plain);
    let (report, output) = convert_with_profile(&source, target, &PRESS.into());
    let decided = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent",
    );
    let Decision::Stated {
        rewrite,
        reinterprets,
    } = decided
    else {
        panic!("the default states an interpretation: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    assert!(reinterprets.contains("you supplied"), "{reinterprets}");
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let recorded = conversion(&report)
        .recorded
        .as_ref()
        .expect("the report names what was written into the history");
    assert!(recorded.contains("operator"), "{recorded}");
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(
        packet.contains("the operator of this conversion supplied"),
        "{packet}"
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let space = default_cmyk(&document);
    let stream = document.resolve(space.get(1).expect("a profile stream"));
    let stream = stream.as_stream().expect("a stream");
    assert_eq!(document.get_key(&stream.dict, "N").as_integer(), Some(4));
    assert_eq!(
        document.decoded_stream_data(stream).as_deref(),
        Some(PRESS),
        "the profile is the one supplied, byte for byte"
    );
    let catalog = document.catalog().expect("a catalog");
    let intents = document.get_key(&catalog, "OutputIntents");
    assert_eq!(
        intents.as_array().map(<[_]>::len),
        Some(1),
        "no second intent"
    );
}

#[test]
fn a_supplied_press_is_written_where_the_mode_its_marks_keep_is_set_to_zero_for_the_icc_ones() {
    // ISO 32000-2 §8.6.5.6 makes the DeviceCMYK mark an ICCBased one under the written default,
    // and ISO 19005-4 section 6.2.4.2 forbids mode 1 for it; the one graphics state that sets
    // the mode also governs the file's own ICCBased mark, which the overprint row asks
    // `overprint::zeroing` to set to 0, so the default is written behind that rewrite rather
    // than refused (`doc/adr/2541`).
    let mut srgb = String::new();
    for byte in SRGB {
        let _ = write!(srgb, "{byte:02X}");
    }
    srgb.push('>');
    let mut press = String::new();
    for byte in PRESS {
        let _ = write!(press, "{byte:02X}");
    }
    press.push('>');
    let source = Conforming {
        catalog: "/OutputIntents [7 0 R]".to_owned(),
        resources: "/ExtGState << /G0 8 0 R >> /ColorSpace << /C0 [/ICCBased 9 0 R] >>".to_owned(),
        objects: vec![
            format!(
                "<< /N 3 /Filter /ASCIIHexDecode /Length {} >> stream\n{srgb}\nendstream",
                srgb.len()
            ),
            "<< /Type /OutputIntent /S /GTS_PDFA1 /OutputConditionIdentifier (sRGB) \
             /DestOutputProfile 6 0 R >>"
                .to_owned(),
            "<< /Type /ExtGState /OP true /OPM 1 >>".to_owned(),
            format!(
                "<< /N 4 /Alternate /DeviceCMYK /Filter /ASCIIHexDecode /Length {} >> stream\n\
                 {press}\nendstream",
                press.len()
            ),
        ],
        contents: Some((
            String::new(),
            b"/G0 gs /C0 cs 0 0 0 1 scn 10 10 50 50 re f 0 0 0 1 k 20 20 5 5 re f".to_vec(),
        )),
        ..Conforming::default()
    }
    .build();
    let target = Target::Four(Flavour::Plain);
    let mut plan = plan_from("", target);
    plan.profile = Some(PRESS.into());
    plan.authorised.authorise(Loss::OverprintMode);
    let (report, output) = convert_with_plan(&source, &plan);
    assert!(matches!(
        decision(
            &report,
            "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent"
        ),
        Decision::Stated {
            rewrite: Rewrite::SuppliedDefaultCmyk,
            ..
        }
    ));
    assert!(matches!(
        decision(&report, "graphics/no-overprint-mode-one-under-icc-cmyk"),
        Decision::Authorised {
            rewrite: Rewrite::OverprintModeZeroed,
            ..
        }
    ));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let text = outside_the_packet(&output);
    assert!(text.contains("/OPM 0") && !text.contains("/OPM 1"));
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(default_cmyk(&document).len(), 2, "an ICCBased DefaultCMYK");
}

#[test]
fn a_group_blending_in_device_cmyk_beside_an_rgb_intent_takes_the_supplied_press() {
    // ISO 19005-2 section 6.2.10 holds a group's CS to section 6.2.4, §11.6.6's Table 145 remaps a
    // group's device space through the current resource dictionary's defaults and excludes a
    // DeviceN one — so at part 2 the DeviceN default cannot answer this group, and the operator's
    // press profile, written as an ICCBased DefaultCMYK, can (ADR 2130).
    let source = with_its_own_rgb_intent(
        Conforming::part_two(),
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        "1 0 0 rg 0 0 10 10 re f",
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert_with_profile(&source, target, &PRESS.into());
    let decided = decision(
        &report,
        "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
    );
    let Decision::Stated { rewrite, .. } = decided else {
        panic!("the default states an interpretation: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, target).verdict(),
        Verdict::Conforms,
        "{}",
        holds(&output, target).render()
    );
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(default_cmyk(&document).len(), 2, "an ICCBased array");
}

#[test]
fn a_group_blending_in_device_cmyk_beside_an_rgb_intent_takes_the_assumed_inks() {
    // Without a press the DeviceN DefaultCMYK still cannot remap a blending space, which Table
    // 145 says shall not be DeviceN, so at part 2 the group takes what part 4's DeviceCMYK row
    // takes: an ICCBased DefaultCMYK over the profile of this renderer's assumed inks, which
    // states what the window drew and is no loss (ADRs 2747, 2795). A first-pass construction.
    let source = Conforming {
        page: "/Group << /S /Transparency /CS /DeviceCMYK >>".to_owned(),
        contents: Some(paints_in_device_rgb()),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(
        &report,
        "graphics/transparency-group-colour-spaces-obey-the-colour-rules",
    );
    let Decision::Stated { rewrite, .. } = decided else {
        panic!("the inks' default states an interpretation: {decided:?}");
    };
    assert_eq!(rewrite, Rewrite::SuppliedDefaultCmyk);
    assert!(
        conversion(&report).settled.is_empty(),
        "a first-pass construction"
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(default_cmyk(&document).len(), 2, "an ICCBased array");
}

#[test]
fn a_device_cmyk_mark_at_part_two_takes_the_inks_beside_no_cmyk_group() {
    // A DeviceCMYK mark under an RGB intent at part 2 takes what part 4's row takes, an ICCBased
    // DefaultCMYK over the inks this renderer drew it through, whether or not a group blends in
    // DeviceCMYK: ISO 19005-2 section 6.2.4.3 NOTE 2's DeviceN default would draw it through
    // §10.4.2.5's formula instead, and is left for where the inks cannot be written (ADR 4065).
    let source = Conforming {
        page: "/Group << /S /Transparency /CS /DeviceRGB >>".to_owned(),
        contents: Some((
            String::new(),
            b"0 0 0 1 k 0 0 10 10 re f 1 0 0 rg 20 20 5 5 re f".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    let decided = decision(
        &report,
        "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent",
    );
    assert!(
        matches!(
            decided,
            Decision::Stated {
                rewrite: Rewrite::SuppliedDefaultCmyk,
                ..
            }
        ),
        "{decided:?}"
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    assert_eq!(default_cmyk(&document).len(), 2, "an ICCBased array");
}

/// A page showing `Hello` in one of §9.6.2.2's fourteen, stated by name alone as Table 109
/// permits: no `/FontDescriptor`, no `/Widths`, and the encoding entry the caller writes.
fn a_standard_font_by_name(base_font: &str, encoding: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello's) Tj ET".to_vec(),
        )),
        objects: vec![format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{base_font} {encoding} >>"
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The converted file, or a failure naming every refusal that stopped it.
fn written(report: &Converted, output: Option<Vec<u8>>) -> Vec<u8> {
    output.unwrap_or_else(|| {
        let refused: Vec<String> = conversion(report)
            .decided
            .iter()
            .filter_map(|decided| match &decided.decision {
                Decision::Refused(because) => {
                    Some(format!("{}: {}", decided.requirement, because.sentence()))
                }
                _ => None,
            })
            .collect();
        panic!("the document did not convert: {refused:#?}")
    })
}

/// The converted font dictionary, object 6, and its descriptor.
fn described_font(bytes: &[u8]) -> (Document, pdf_syntax::object::Dictionary) {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = held
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("the font object");
    (held, font)
}

/// A name-valued entry of a dictionary, as a string.
fn name_entry(document: &Document, dict: &pdf_syntax::object::Dictionary, key: &str) -> String {
    document
        .get_key(dict, key)
        .as_name()
        .map_or_default(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

#[test]
fn a_standard_font_stated_by_name_alone_is_given_its_descriptor_and_the_face_it_is_drawn_from() {
    // ISO 19005-2 section 6.2.11.4.1 takes no exemption for the standard 14 (its NOTE 5), and the
    // font states no descriptor to embed a program into. Times-Roman's shipped face is a bare CFF
    // program, which §9.9's Table 124 admits under the Type1 dictionary the file wrote.
    let source = a_standard_font_by_name("Times-Roman", "/Encoding /WinAnsiEncoding");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    let font = conversion(&report).substituted.first().expect("one font");
    assert_eq!(font.described, Some(pdf_archive_convert::Described::Type1));
    let (held, dict) = described_font(&output);
    assert_eq!(name_entry(&held, &dict, "Subtype"), "Type1");
    assert_eq!(name_entry(&held, &dict, "Encoding"), "WinAnsiEncoding");
    let descriptor = held.get_key(&dict, "FontDescriptor");
    let descriptor = descriptor.as_dict().expect("a descriptor");
    assert_eq!(name_entry(&held, descriptor, "FontName"), "Times-Roman");
    let program = held.get_key(descriptor, "FontFile3");
    let program = program.as_stream().expect("the program");
    assert_eq!(name_entry(&held, &program.dict, "Subtype"), "Type1C");
    // §9.8.1's Table 120: every entry it requires of a descriptor for a non-Type 3 font that has
    // Latin characters.
    for key in [
        "Flags",
        "FontBBox",
        "ItalicAngle",
        "Ascent",
        "Descent",
        "CapHeight",
        "StemV",
    ] {
        assert!(
            !held.get_key(descriptor, key).is_null(),
            "Table 120 requires /{key}"
        );
    }
    // The widths the page was laid out by: Times-Roman's published `H` is 722.
    let first = held
        .get_key(&dict, "FirstChar")
        .as_integer()
        .expect("FirstChar");
    let widths = held.get_key(&dict, "Widths");
    let widths = widths.as_array().expect("Widths");
    let h = usize::try_from(i64::from(b'H') - first).expect("H is in range");
    assert_eq!(
        widths
            .get(h)
            .and_then(pdf_syntax::object::Object::as_number),
        Some(722.0)
    );
}

#[test]
fn a_standard_font_written_inside_its_resource_dictionary_becomes_an_object_holding_its_descriptor()
{
    // The same font as above, written directly inside the page's `/Font` subdictionary rather
    // than as an object. A descriptor is an indirect reference by Table 109's own words, and the
    // font gains it as an object of its own: §7.3.10 makes a direct and an indirect value
    // equivalent, so the page still selects the font it selected by the name it used
    // (`doc/adr/2162`). A form drawn on the page holds the same dictionary in its own resources,
    // and is given the same object.
    let font =
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>";
    let form = format!(
        "/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << /Font << /F2 {font} >> >>"
    );
    let form_data = b"BT /F2 12 Tf 10 50 Td (Hello) Tj ET";
    let source = Conforming {
        resources: format!(
            "/Font << /F1 {font} >> /XObject << /X1 6 0 R >> /ColorSpace << /CS0 [/CalGray \
             << /WhitePoint [0.9505 1.0 1.089] >>] >>"
        ),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello's) Tj ET /X1 Do".to_vec(),
        )),
        binary_objects: vec![stream(
            &format!("{form} /Length {}", form_data.len()),
            form_data,
        )],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms,
        "and what was written is held to the target again"
    );
    assert_eq!(
        conversion(&report).substituted.len(),
        1,
        "one font, however many dictionaries hold it"
    );
    let held = Document::open_with_limits(output.clone(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&held).every();
    let page = pages.first().and_then(Option::as_ref).expect("the page");
    let fonts = held.get_key(&page.resources, "Font");
    let fonts = fonts.as_dict().expect("the font subdictionary");
    let at = fonts
        .get("F1")
        .and_then(pdf_syntax::object::Object::as_reference)
        .expect("the font is now an object of its own");
    let forms = held.get_key(&page.resources, "XObject");
    let form = held.get_key(forms.as_dict().expect("the forms"), "X1");
    let form = form.as_stream().expect("the form");
    let form_resources = held.get_key(&form.dict, "Resources");
    let form_fonts = held.get_key(form_resources.as_dict().expect("its resources"), "Font");
    assert_eq!(
        form_fonts
            .as_dict()
            .and_then(|fonts| fonts.get("F2"))
            .and_then(pdf_syntax::object::Object::as_reference),
        Some(at),
        "the form's equal dictionary is the same object"
    );
    let dict = held.get(at);
    let dict = dict.as_dict().expect("a font dictionary");
    assert_eq!(name_entry(&held, dict, "BaseFont"), "Times-Roman");
    assert_eq!(name_entry(&held, dict, "Encoding"), "WinAnsiEncoding");
    assert!(
        dict.get("FontDescriptor")
            .and_then(pdf_syntax::object::Object::as_reference)
            .is_some(),
        "Table 109: the descriptor shall be an indirect reference"
    );
    assert!(!held.get_key(dict, "Widths").is_null());
}

#[test]
fn a_direct_font_stating_no_type_and_given_a_face_states_type_font_in_its_new_object() {
    // A font written inside the page's `/Font` subdictionary without `/Type` is a font by where
    // it stands, and the substitution writes it out as an object of its own, finding where it
    // stood by its value (`doc/adr/2162`): the entry is written into that object, so the face
    // is placed and the dictionary states the one value Table 109 admits (`doc/adr/2608`).
    let font = "<< /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>";
    let source = Conforming {
        resources: format!(
            "/Font << /F1 {font} >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 \
             1.089] >>] >>"
        ),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello's) Tj ET".to_vec(),
        )),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    assert_eq!(
        decision(&report, "fonts/font-dictionary-states-type-font"),
        Decision::Mechanical(Rewrite::FontTypeStated)
    );
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(conversion(&report).substituted.len(), 1);
    let held = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&held).every();
    let page = pages.first().and_then(Option::as_ref).expect("the page");
    let fonts = held.get_key(&page.resources, "Font");
    let fonts = fonts.as_dict().expect("the font subdictionary");
    let at = fonts
        .get("F1")
        .and_then(pdf_syntax::object::Object::as_reference)
        .expect("the font is now an object of its own");
    let written_font = held.get(at);
    let written_font = written_font.as_dict().expect("a font dictionary");
    assert_eq!(
        held.get_key(written_font, "Type")
            .as_name()
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Font".to_vec())
    );
}

/// Gives the window no face of this machine's, so that a font the file does not embed reaches the
/// routes behind the machine's face (`doc/adr/10018`) whatever is installed here.
///
/// It cannot be undone. The gate runs each test in a process of its own (`cargo nextest`); where
/// `cargo test` shares one, a test that wants a face of this machine's finds none and says so.
fn no_face_of_this_machine() {
    pdf_font::substitute::no_machine_fonts();
}

#[test]
fn a_standard_font_drawn_from_a_machines_face_is_given_that_face() {
    // The encoding names a Cyrillic glyph at a code the page never shows. ADR 0270 then draws
    // the font from a face of this machine's that has it, where one is installed; that face is
    // what is embedded, with a descriptor measured from it, whether or not the loss `machine-face`
    // is accepted (`doc/adr/10018`, `doc/adr/10019`).
    let source = a_standard_font_by_name(
        "Times-Roman",
        "/FirstChar 32 /LastChar 200 /Encoding << /Type /Encoding /BaseEncoding /WinAnsiEncoding \
         /Differences [200 /afii10017] >>",
    );
    let document = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let font = document.get(ObjectId::new(6, 0));
    let font = font.as_dict().expect("the font");
    let drawn = pdf_font::LoadedFont::load(&document, font, "F1").expect("the font loads");
    let shipped =
        pdf_font::standard::shipped_face(&document, font, "F1").expect("a face is shipped");
    if drawn
        .substitute_program()
        .is_none_or(|program| program == shipped.program)
    {
        println!("skipped: this machine offers no wider Times face (ADR 0270)");
        return;
    }
    for authorised in [Authorisations::default(), the_face_losses_authorised()] {
        let (report, output) = convert(&source, Target::Two(Level::B), authorised);
        let output = written(&report, output);
        assert_eq!(
            holds(&output, Target::Two(Level::B)).verdict(),
            Verdict::Conforms
        );
        let font = &conversion(&report).substituted[0];
        assert_eq!(
            (font.authority, font.losses),
            (
                pdf_archive_convert::FaceAuthority::Machine,
                Losses::default()
            )
        );
        let (held, dict) = described_font(&output);
        let embedded = pdf_font::LoadedFont::load(&held, &dict, "F1").expect("it loads");
        assert!(!embedded.is_substituted(), "drawn from its own program");
        for code in b"Hello's" {
            let code = pdf_font::Code::single_byte(*code);
            assert!((embedded.advance(code) - drawn.advance(code)).abs() < 0.001);
            assert_eq!(
                embedded.outline(code).is_some(),
                drawn.outline(code).is_some()
            );
        }
    }
}

#[test]
fn helvetica_by_name_alone_becomes_the_truetype_font_its_face_is() {
    // The four Helvetica faces are Liberation Sans, a glyf program, and Table 124 opens no key
    // to one under a Type1 dictionary — so the dictionary is restated as §9.6.3's TrueType one,
    // and an encoding ISO 19005-2 section 6.2.11.6 already admits is carried untouched.
    let source = a_standard_font_by_name("Helvetica", "/Encoding /WinAnsiEncoding");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(
        conversion(&report)
            .substituted
            .first()
            .and_then(|font| font.described),
        Some(pdf_archive_convert::Described::TrueType)
    );
    let (held, dict) = described_font(&output);
    assert_eq!(name_entry(&held, &dict, "Subtype"), "TrueType");
    assert_eq!(name_entry(&held, &dict, "Encoding"), "WinAnsiEncoding");
    let descriptor = held.get_key(&dict, "FontDescriptor");
    let descriptor = descriptor.as_dict().expect("a descriptor");
    assert!(held.get_key(descriptor, "FontFile2").as_stream().is_some());
}

#[test]
fn helvetica_on_the_standard_encoding_has_its_names_restated_on_win_ansi() {
    // No /Encoding is StandardEncoding for a Type1 font (§9.6.5.1), which a non-symbolic TrueType
    // font may not carry under ISO 19005-2 section 6.2.11.6. The restated dictionary gives every
    // code the name it had: 0x27 is `quoteright` in StandardEncoding and `quotesingle` in
    // WinAnsiEncoding, so it is one of the differences, and the page shows it.
    let source = a_standard_font_by_name("Helvetica", "");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(
        conversion(&report)
            .substituted
            .first()
            .and_then(|font| font.described),
        Some(pdf_archive_convert::Described::TrueTypeEncodingRestated)
    );
    let (held, dict) = described_font(&output);
    let encoding = held.get_key(&dict, "Encoding");
    let encoding = encoding.as_dict().expect("an encoding dictionary");
    assert_eq!(
        name_entry(&held, encoding, "BaseEncoding"),
        "WinAnsiEncoding"
    );
    let differences = held.get_key(encoding, "Differences");
    let differences = differences.as_array().expect("differences");
    let at = differences
        .iter()
        .position(|item| item.as_integer() == Some(0x27))
        .expect("0x27 is restated");
    assert_eq!(
        differences
            .get(at + 1)
            .and_then(pdf_syntax::object::Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"quoteright".to_vec())
    );
}

#[test]
fn zapf_dingbats_by_name_alone_keeps_the_glyphs_its_own_encoding_names() {
    // ZapfDingbats has its own character set (Annex D.6) and §9.6.5.1 makes a symbolic font's
    // built-in encoding its base. The page shows `4`, which that encoding names `a20`, the check
    // mark a form's check box draws.
    let source = a_standard_font_by_name("ZapfDingbats", "");
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(
        conversion(&report)
            .substituted
            .first()
            .and_then(|font| font.described),
        Some(pdf_archive_convert::Described::Type1EncodingRestated)
    );
    // The page's codes keep Annex D.6's names: `H` (0x48) is `a35` there.
    let (held, dict) = described_font(&output);
    let encoding = held.get_key(&dict, "Encoding");
    let encoding = encoding.as_dict().expect("an encoding dictionary");
    assert!(held.get_key(encoding, "BaseEncoding").is_null());
    let differences = held.get_key(encoding, "Differences");
    let differences = differences.as_array().expect("differences");
    let at = differences
        .iter()
        .position(|item| item.as_integer() == Some(0x20))
        .expect("the run starts at the space");
    assert_eq!(
        differences
            .get(at + 1 + 0x48 - 0x20)
            .and_then(pdf_syntax::object::Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"a35".to_vec())
    );
}

#[test]
fn a_truetype_dictionary_given_a_cff_face_is_restated_as_the_type1_font_its_face_is() {
    // A producer's `TrueType` dictionary naming Times New Roman, with a descriptor and no program:
    // the face this program ships for it is Foxit's Times-metric serif, a bare CFF program, and
    // §9.9's Table 124 admits that under no key of a TrueType dictionary. §9.6.3 lets the two
    // dictionaries hold the same entries, so it is restated as Type1 (`doc/adr/2147`). The widths
    // are Times-Roman's published H, e, l and o — what the face states, so route 1.
    let mut widths = vec!["0"; 40];
    for (code, width) in [(72, "722"), (101, "444"), (108, "278"), (111, "500")] {
        widths[code - 72] = width;
    }
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
        )),
        objects: vec![
            format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /TimesNewRomanPSMT /FirstChar 72 \
                 /LastChar 111 /Widths [{}] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>",
                widths.join(" ")
            ),
            "<< /Type /FontDescriptor /FontName /TimesNewRomanPSMT /Flags 34 \
             /FontBBox [-568 -216 2046 693] /ItalicAngle 0 /Ascent 891 /Descent -216 \
             /CapHeight 662 /StemV 80 >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = written(&report, output);
    assert_eq!(
        holds(&output, Target::Two(Level::B)).verdict(),
        Verdict::Conforms
    );
    assert_eq!(
        conversion(&report)
            .substituted
            .first()
            .and_then(|font| font.described),
        Some(pdf_archive_convert::Described::RestatedAsType1)
    );
    let (held, dict) = described_font(&output);
    assert_eq!(name_entry(&held, &dict, "Subtype"), "Type1");
    assert_eq!(name_entry(&held, &dict, "Encoding"), "WinAnsiEncoding");
    let descriptor = held.get_key(&dict, "FontDescriptor");
    let descriptor = descriptor.as_dict().expect("the file's descriptor");
    assert_eq!(
        held.get_key(descriptor, "StemV").as_integer(),
        Some(80),
        "the producer's own descriptor received the face, untouched but for its key"
    );
    assert!(held.get_key(descriptor, "FontFile3").as_stream().is_some());
    assert_eq!(stated_widths(&output), stated_widths(&source));
}

/// A Helvetica stated by name alone whose one width, 721.9, is narrower than the shipped face's
/// own 722 for `H`: ADR 0358 has the viewer draw that face at the scale fitting it to the width.
fn a_fitted_helvetica(descriptor: bool) -> Vec<u8> {
    a_helvetica_fitted_to("721.9", descriptor)
}

/// [`a_fitted_helvetica`] with `H` stated at `width`.
fn a_helvetica_fitted_to(width: &str, descriptor: bool) -> Vec<u8> {
    let font = if descriptor {
        format!(
            "<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
             /FirstChar 72 /LastChar 72 /Widths [{width}] /FontDescriptor 7 0 R >>"
        )
    } else {
        format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding \
             /FirstChar 72 /LastChar 72 /Widths [{width}] >>"
        )
    };
    let mut objects = vec![font];
    if descriptor {
        objects.push(
            "<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 \
             /FontBBox [-166 -225 1000 931] /ItalicAngle 0 /Ascent 718 /Descent -207 \
             /CapHeight 718 /StemV 88 >>"
                .to_owned(),
        );
    }
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >>".to_owned(),
        contents: Some((String::new(), b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (H) Tj ET".to_vec())),
        objects,
        ..Conforming::part_two()
    }
    .build()
}

/// The control the two fitting tests rest on: the viewer really does draw the source fitted.
fn drawn_fitted(source: &[u8]) -> f32 {
    let document = Document::open(source.to_vec()).expect("the fixture opens");
    let dict = document
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("object 6 is the font");
    let stretch = pdf_font::LoadedFont::load(&document, &dict, "F1")
        .expect("the font loads")
        .stretch();
    assert!(
        stretch < 1.0,
        "the source is drawn at no stretch: {stretch}"
    );
    stretch
}

/// `H` as the font in object 6 draws it, wound one way, in ems.
fn h_outline(bytes: &[u8]) -> pdf_render::Path {
    let document = Document::open(bytes.to_vec()).expect("it opens");
    let dict = document
        .get(ObjectId::new(6, 0))
        .as_dict()
        .cloned()
        .expect("object 6 is the font");
    let path = pdf_font::LoadedFont::load(&document, &dict, "F1")
        .expect("the font loads")
        .outline(pdf_font::Code::single_byte(b'H'))
        .expect("H draws");
    let path = pdf_render::Path::clone(&path);
    if path.signed_area() < 0.0 {
        path.reversed()
    } else {
        path
    }
}

/// Whether two outlines are the same commands with every point within `within` ems.
fn drawn_alike(before: &pdf_render::Path, after: &pdf_render::Path, within: f32) -> bool {
    use pdf_render::PathCommand;
    let near = |a: pdf_render::Point, b: pdf_render::Point| {
        (a.x - b.x).abs() <= within && (a.y - b.y).abs() <= within
    };
    before.commands().len() == after.commands().len()
        && before
            .commands()
            .iter()
            .zip(after.commands())
            .all(|pair| match pair {
                (PathCommand::MoveTo(a), PathCommand::MoveTo(b))
                | (PathCommand::LineTo(a), PathCommand::LineTo(b)) => near(*a, *b),
                (PathCommand::CurveTo(a1, a2, a), PathCommand::CurveTo(b1, b2, b)) => {
                    near(*a1, *b1) && near(*a2, *b2) && near(*a, *b)
                }
                (PathCommand::Close, PathCommand::Close) => true,
                _ => false,
            })
}

/// ADR 2769, R09 (b): where the profile withholds `substitute-stretch`, the shipped face goes in
/// with the viewer's fitting written into its outlines, so the output draws what the window drew
/// and nothing is lost. ISO 19005-2 section 6.2.11.4.1 is met by the embedding; section 6.2.11.5
/// by the advances, which the scale does not touch, so the file's width stands. The expected
/// outline is the source's as this viewer draws it — ADR 0358's `x × stretch` — to within one
/// unit of Liberation Sans' 2048-unit em, the rounding of a scaled coordinate to the program's
/// integer grid. At 721.9 against the face's 722.17 the fitting is itself smaller than that unit;
/// at 650, through the file's own descriptor where the advance is restated too, the face's own
/// outline (ADR 2262's unmodified embedding) is wider than the window's by more than the unit,
/// and the written one is not.
#[test]
fn a_shipped_face_fitted_horizontally_is_embedded_with_its_fitting() {
    let within = 1.0 / 2048.0 + f32::EPSILON;
    for (width, descriptor) in [("721.9", false), ("721.9", true), ("650", true)] {
        let source = a_helvetica_fitted_to(width, descriptor);
        let stretch = drawn_fitted(&source);
        let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
        let output = written(&report, output);
        assert_eq!(
            holds(&output, Target::Two(Level::B)).verdict(),
            Verdict::Conforms
        );
        assert!(
            matches!(
                decision(&report, "fonts/font-programs-embedded"),
                Decision::Stated {
                    rewrite: Rewrite::SubstituteFontProgram,
                    ..
                }
            ),
            "{width}, descriptor {descriptor}"
        );
        let conversion = conversion(&report);
        assert!(conversion.settled.is_empty(), "a first-pass construction");
        let font = conversion
            .substituted
            .first()
            .cloned()
            .expect("the font was substituted");
        assert!(font.losses.is_empty());
        assert_eq!(font.fitting, Some(Fitting::Written(stretch)));
        // The file's own width for `H` is kept; the codes outside its range are stated at the
        // window's advances, since the descriptor written has no `/MissingWidth` (ADR 3046).
        let stated: f64 = width.parse().expect("a number");
        assert_eq!(stated_width_of(&output, b'H'), Some(stated));
        assert!(
            drawn_alike(&h_outline(&source), &h_outline(&output), within),
            "{width}, descriptor {descriptor}: the output does not draw the window's H"
        );
    }
    let source = a_helvetica_fitted_to("650", true);
    let unfitted = Authorisations {
        substitute_stretch: true,
        ..Authorisations::default()
    };
    let (report, output) = convert(&source, Target::Two(Level::B), unfitted);
    assert!(!drawn_alike(
        &h_outline(&source),
        &h_outline(&written(&report, output)),
        within
    ));
}

/// ADR 5341: the fitting written into a shipped face is `pdf_font::stretch`'s one construction,
/// which the archive and the field writer share; moving it out of this crate moved no byte of
/// what the archive writes. Each digest is SHA-256 of the output
/// [`a_shipped_face_fitted_horizontally_is_embedded_with_its_fitting`] converts, at a stated
/// instant, taken from the tree before the move.
#[test]
fn the_fitting_written_into_a_face_writes_the_bytes_it_wrote_before_it_moved() {
    use sha2::Digest as _;
    let pinned = [
        (
            "721.9",
            false,
            "31eab25761607349bca7e1cde360f1b4b088688b7a02df82c270e412336e6151",
        ),
        (
            "721.9",
            true,
            "00c622e7d4c37401e3b6f4d66fad7e3b1093927c572a71739be75ed0e3b16125",
        ),
        (
            "650",
            true,
            "63248a03bb42c9fa2462ddae55415fe1ebada8b4bd9e6f99b4e75ca2c6282912",
        ),
    ];
    let digests: Vec<(&str, bool, String)> = pinned
        .iter()
        .map(|&(width, descriptor, _)| {
            let source = a_helvetica_fitted_to(width, descriptor);
            let (report, output) = convert_at(
                &source,
                Target::Two(Level::B),
                Authorisations::default(),
                a_stated_instant(),
            );
            let output = written(&report, output);
            let hex = sha2::Sha256::digest(&output)
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");
                    hex
                });
            (width, descriptor, hex)
        })
        .collect();
    let expected: Vec<(&str, bool, String)> = pinned
        .iter()
        .map(|&(width, descriptor, digest)| (width, descriptor, digest.to_owned()))
        .collect();
    assert_eq!(digests, expected);
}

/// `doc/questions/A566`: where the profile authorises `substitute-stretch`, the shipped face goes
/// in unmodified, without the fitting, and the loss is named with the scale it removed; withheld,
/// ADR 2769's construction loses nothing, so `machine-face` alone authorises nothing it needs.
#[test]
fn a_shipped_face_fitted_horizontally_is_the_loss_substitute_stretch_where_authorised() {
    for descriptor in [false, true] {
        let source = a_fitted_helvetica(descriptor);
        let stretch = drawn_fitted(&source);
        let authorised = Authorisations {
            substitute_stretch: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, Target::Two(Level::B), authorised);
        let output = written(&report, output);
        assert_eq!(
            holds(&output, Target::Two(Level::B)).verdict(),
            Verdict::Conforms
        );
        assert_eq!(
            decision(&report, "fonts/font-programs-embedded"),
            Decision::Authorised {
                losses: Losses::one(Loss::SubstituteStretch),
                rewrite: Rewrite::SubstituteFontProgram,
            }
        );
        let font = conversion(&report)
            .substituted
            .first()
            .cloned()
            .expect("the font was substituted");
        assert_eq!(font.losses, Losses::one(Loss::SubstituteStretch));
        assert_eq!(font.fitting, Some(Fitting::Removed(stretch)));
        assert_eq!(stated_width_of(&output, b'H'), Some(721.9));
    }
}

/// §9.6.5.1 gives an absent Encoding the program's built-in table, which changes when a
/// TrueType substitute becomes an embedded CFF. Annex D.5's names must be stated first.
#[test]
fn a_symbolic_truetype_font_embedded_as_cff_keeps_its_code_to_name_table() {
    let source =
        Conforming {
            resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
                .to_owned(),
            contents: Some((
                String::new(),
                b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (en) Tj ET".to_vec(),
            )),
            objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /Symbol /FirstChar 101 /LastChar 110 \
             /Widths [439 521 411 603 329 603 549 549 576 521] /FontDescriptor 7 0 R >>".to_owned(),
            "<< /Type /FontDescriptor /FontName /Symbol /Flags 4 /FontBBox [-180 -293 1090 1010] \
             /ItalicAngle 0 /Ascent 1010 /Descent -293 /CapHeight 662 /StemV 80 >>".to_owned(),
        ],
            ..Conforming::part_two()
        }
        .build();
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, dict) = described_font(&output);
        assert_eq!(name_entry(&document, &dict, "Subtype"), "Type1");
        let loaded = pdf_font::LoadedFont::load(&document, &dict, "F1").expect("embedded font");
        for (code, name) in [(101, "epsilon"), (110, "nu")] {
            let code = pdf_font::Code::single_byte(code);
            assert_eq!(loaded.selected_glyph_name(code), Some(name));
            assert!(loaded.glyph_index(code).is_some());
            assert!(loaded.outline(code).is_some());
        }
        assert_eq!(stated_widths(&output), stated_widths(&source));
    }
}

/// One font on a page showing `H`, its dictionary object 6 and its descriptor, where one is
/// passed, object 7.
fn one_font_showing_h(font: &str, descriptor: Option<&str>) -> Vec<u8> {
    let mut objects = vec![font.to_owned()];
    objects.extend(descriptor.map(str::to_owned));
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (H) Tj ET".to_vec(),
        )),
        objects,
        ..Conforming::part_two()
    }
    .build()
}

/// The fitting the viewer draws a shipped Helvetica at is not what these tests are about.
fn the_fitting_authorised() -> Authorisations {
    Authorisations {
        substitute_stretch: true,
        glyphs_from_to_unicode: true,
        unknown_character: true,
        press_assumed: false,
        recovered_structure: false,
        text_as_image: true,
        ..Authorisations::default()
    }
}

/// ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 let a non-symbolic TrueType font
/// state a `/Differences` array only of names the Adobe Glyph List holds, and `.notdef` is not one.
/// A `Type1` dictionary may state it; once the dictionary is restated as `TrueType` for the face's
/// sake, its encoding is restated with no code named `.notdef`, and every shown code still reaches
/// the glyph it did (`doc/adr/2278`).
#[test]
fn a_differences_array_naming_notdef_is_restated_once_the_font_is_truetype() {
    let source = one_font_showing_h(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /Type /Encoding \
         /BaseEncoding /WinAnsiEncoding /Differences [0 /.notdef /.notdef 65 /B 72 /H] >> >>",
        None,
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, the_fitting_authorised());
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, dict) = described_font(&output);
        assert_eq!(name_entry(&document, &dict, "Subtype"), "TrueType");
        let encoding = document.get_key(&dict, "Encoding");
        let encoding = encoding.as_dict().expect("a restated encoding dictionary");
        let names: Vec<String> = document
            .get_key(encoding, "Differences")
            .as_array()
            .map_or_default(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_name())
                    .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
                    .collect()
            });
        assert_eq!(
            names,
            vec!["B".to_owned()],
            "the one name WinAnsi does not give its code"
        );
        let loaded = pdf_font::LoadedFont::load(&document, &dict, "F1").expect("embedded font");
        assert_eq!(
            loaded.selected_glyph_name(pdf_font::Code::single_byte(72)),
            Some("H")
        );
    }
}

/// A `Type1` Helvetica whose own descriptor is flagged Symbolic, restated as `TrueType` with a
/// `WinAnsiEncoding`: ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 give a symbolic
/// TrueType font no `/Encoding`, and §9.6.5.4 builds no code-to-name table for an encoding
/// dictionary beside a Symbolic flag, so the descriptor the face is embedded into says
/// Nonsymbolic, every other bit the file's own (`doc/adr/2278`).
#[test]
fn a_symbolic_descriptor_restated_as_truetype_is_made_nonsymbolic() {
    let source = one_font_showing_h(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 72 /LastChar 72 \
         /Widths [722] /FontDescriptor 7 0 R >>",
        Some(
            "<< /Type /FontDescriptor /FontName /Helvetica /Flags 262148 \
             /FontBBox [-166 -225 1000 931] /ItalicAngle 0 /Ascent 718 /Descent -207 \
             /CapHeight 718 /StemV 88 >>",
        ),
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, the_fitting_authorised());
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let (document, dict) = described_font(&output);
        assert_eq!(name_entry(&document, &dict, "Subtype"), "TrueType");
        let descriptor = document.get_key(&dict, "FontDescriptor");
        let descriptor = descriptor.as_dict().expect("the descriptor");
        assert_eq!(
            document.get_key(descriptor, "Flags").as_integer(),
            Some(262_176),
            "Symbolic cleared, Nonsymbolic set, ForceBold kept"
        );
        assert_eq!(stated_widths(&output), stated_widths(&source));
    }
}

/// A TrueType font whose own descriptor states no program, drawn by the viewer from a face of this
/// machine's, is given that face whether or not the loss `machine-face` is accepted
/// (`doc/adr/10018`): nothing is lost.
#[test]
fn the_unrestated_route_over_a_machines_face_embeds_that_face() {
    let source = one_font_showing_h(
        "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /Encoding /WinAnsiEncoding \
         /FirstChar 72 /LastChar 72 /Widths [722] /FontDescriptor 7 0 R >>",
        Some(
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
             /FontBBox [-543 -303 1300 980] \
             /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 >>",
        ),
    );
    let document = Document::open_with_limits(source.clone(), Limits::DEFAULT).expect("it opens");
    let font = document.get(ObjectId::new(6, 0));
    let font = font.as_dict().expect("the font");
    let drawn = pdf_font::LoadedFont::load(&document, font, "F1").expect("the font loads");
    let shipped =
        pdf_font::standard::shipped_face(&document, font, "F1").expect("a face is shipped");
    if drawn
        .substitute_program()
        .is_none_or(|program| program == shipped.program)
    {
        println!("skipped: this machine offers no Liberation Sans of its own");
        return;
    }
    for machine_face in [false, true] {
        let authorised = Authorisations {
            machine_face,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, Target::Two(Level::B), authorised);
        let output = written(&report, output);
        assert_eq!(
            holds(&output, Target::Two(Level::B)).verdict(),
            Verdict::Conforms
        );
        assert_eq!(
            conversion(&report)
                .substituted
                .first()
                .map(|font| (font.authority, font.losses)),
            Some((
                pdf_archive_convert::FaceAuthority::Machine,
                Losses::default()
            )),
            "machine-face accepted: {machine_face}"
        );
    }
}

/// Each font's proved program must survive even when the producer shared its descriptor.
#[test]
fn fonts_sharing_a_descriptor_keep_their_own_prepared_programs() {
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /F2 8 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >>".to_owned(),
        contents: Some((String::new(), b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (I) Tj /F2 12 Tf ( ) Tj ET".to_vec())),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /Tahoma-Bold /Encoding /WinAnsiEncoding /FirstChar 73 /LastChar 73 /Widths [483] /FontDescriptor 7 0 R >>".to_owned(),
            "<< /Type /FontDescriptor /FontName /Tahoma-Bold /Flags 32 /FontBBox [-100 -300 1100 1100] /ItalicAngle 0 /Ascent 1000 /Descent -300 /CapHeight 700 /StemV 80 >>".to_owned(),
            "<< /Type /Font /Subtype /TrueType /BaseFont /Tahoma-Bold /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 32 /Widths [293] /FontDescriptor 7 0 R >>".to_owned(),
        ],
        ..Conforming::part_two()
    }.build();
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let (report, output) = convert(&source, target, the_face_losses_authorised());
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(stated_widths(&output), stated_widths(&source));
    }
}

#[test]
fn two_fonts_asking_for_one_face_are_told_apart_in_the_files_own_history() {
    // ISO 19005-2 section 6.6.6's NOTE 1 names font substitution as an action `xmpMM:History`
    // records, and two unembedded fonts that both ask for `/BaseFont /Helvetica` are two
    // substitutions: the entry names each by the resource the content selected it by, as the
    // run's report does, or the history holds two sentences no later reader can tell apart.
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /Helv 7 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >>".to_owned(),
        contents: Some((String::new(), b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj /Helv 12 Tf (A) Tj ET".to_vec())),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 65 /Widths [667] /Encoding /WinAnsiEncoding >>".to_owned(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 65 /Widths [667] /Encoding /WinAnsiEncoding >>".to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), the_face_losses_authorised());
    written(&report, output);
    let recorded = conversion(&report)
        .recorded
        .clone()
        .expect("the substitution is recorded");
    for resource in ["F1", "Helv"] {
        assert!(
            recorded.contains(&format!("Helvetica (resource {resource}) was not embedded")),
            "each substitution names its resource: {recorded}"
        );
    }
}

/// A shared `CIDFont` descriptor cannot receive two differently restated supplied programs.
#[test]
fn composite_fonts_sharing_a_descriptor_refuse_incompatible_programs() {
    let source = Conforming {
        resources: "/Font << /F1 6 0 R /F2 9 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >>".to_owned(),
        contents: Some((String::new(), b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td <0024> Tj /F2 12 Tf <0024> Tj ET".to_vec())),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H /DescendantFonts [8 0 R] >>".to_owned(),
            "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /FontBBox [-543 -303 1300 980] /ItalicAngle 0 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 >>".to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /DW 1000 /W [36 [500]] >>".to_owned(),
            "<< /Type /Font /Subtype /Type0 /BaseFont /LiberationSans /Encoding /Identity-H /DescendantFonts [10 0 R] >>".to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /LiberationSans /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /DW 1000 /W [36 [700]] >>".to_owned(),
        ],
        ..Conforming::part_two()
    }.build();
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let plan = a_supplied_font(target, "LiberationSans", LIBERATION_SANS);
        let (report, output) = convert_with_plan(&source, &plan);
        assert!(output.is_none());
        let Decision::Refused(because) = decision(&report, "fonts/font-programs-embedded") else {
            panic!("incompatible shared programs must be refused before writing");
        };
        assert!(
            because.sentence().contains("share a FontDescriptor"),
            "{because:?}"
        );
    }
}

#[path = "archive/a_destination_profile_drawn_through.rs"]
mod a_destination_profile_drawn_through;
#[path = "archive/a_history_that_takes_no_entry.rs"]
mod a_history_that_takes_no_entry;
#[path = "archive/a_language_beside_undefined_bytes.rs"]
mod a_language_beside_undefined_bytes;
#[path = "archive/a_loss_is_a_warning.rs"]
mod a_loss_is_a_warning;
#[path = "archive/a_pages_own_colours_kept.rs"]
mod a_pages_own_colours_kept;
#[path = "archive/a_transfer_function_drawn_both_ways.rs"]
mod a_transfer_function_drawn_both_ways;
#[path = "archive/an_unshown_damaged_program.rs"]
mod an_unshown_damaged_program;
#[path = "archive/descriptor_sets_removed.rs"]
mod descriptor_sets_removed;
#[path = "archive/finer_remedies.rs"]
mod finer_remedies;
#[path = "archive/font_names.rs"]
mod font_names;
#[path = "archive/font_notices.rs"]
mod font_notices;
#[path = "archive/information_bytes.rs"]
mod information_bytes;
#[path = "archive/optional_content_actions_discarded.rs"]
mod optional_content_actions_discarded;

#[path = "archive/pages_kept_as_pictures.rs"]
mod pages_kept_as_pictures;
#[path = "archive/print_statements.rs"]
mod print_statements;
#[path = "archive/the_picture_is_always_had.rs"]
mod the_picture_is_always_had;

#[path = "archive/an_answer_at_its_own_site.rs"]
mod an_answer_at_its_own_site;
#[path = "archive/annotation_flags.rs"]
mod annotation_flags;
#[path = "archive/maps_written_again.rs"]
mod maps_written_again;
#[path = "archive/marks_kept_as_shown.rs"]
mod marks_kept_as_shown;

#[path = "archive/as_drawn.rs"]
mod as_drawn;
#[path = "archive/claimed_edition.rs"]
mod claimed_edition;
#[path = "archive/content_repairs_composed.rs"]
mod content_repairs_composed;
#[path = "archive/history_entries_cut.rs"]
mod history_entries_cut;
#[path = "archive/integer_reals.rs"]
mod integer_reals;
#[path = "archive/numbered.rs"]
mod numbered;
#[path = "archive/packet_taking_no_entry.rs"]
mod packet_taking_no_entry;
#[path = "archive/qualified_values.rs"]
mod qualified_values;
#[path = "archive/shared_copies.rs"]
mod shared_copies;
#[path = "archive/stand_in_face.rs"]
mod stand_in_face;
#[path = "archive/stray_character_data.rs"]
mod stray_character_data;

#[path = "archive/undecodable_streams.rs"]
mod undecodable_streams;

#[path = "archive/linked_popups.rs"]
mod linked_popups;

#[path = "archive/default_rgb_page_intent.rs"]
mod default_rgb_page_intent;

#[path = "archive/attachments_as_pages.rs"]
mod attachments_as_pages;
#[path = "archive/cjk_pack.rs"]
mod cjk_pack;
#[path = "archive/cut_program.rs"]
mod cut_program;
#[path = "archive/deep_jpx.rs"]
mod deep_jpx;
#[path = "archive/descriptor_empty_glyphs.rs"]
mod descriptor_empty_glyphs;
#[path = "archive/descriptor_extent.rs"]
mod descriptor_extent;
#[path = "archive/descriptor_flags.rs"]
mod descriptor_flags;
#[path = "archive/descriptor_inside_the_font.rs"]
mod descriptor_inside_the_font;
#[path = "archive/direct_fonts_on_pages.rs"]
mod direct_fonts_on_pages;
#[path = "archive/drawn_attachments.rs"]
mod drawn_attachments;
#[path = "archive/drew_nothing_subtypes.rs"]
mod drew_nothing_subtypes;
#[path = "archive/empty_glyphs.rs"]
mod empty_glyphs;
#[path = "archive/image_smoothing.rs"]
mod image_smoothing;
#[path = "archive/kept_codestream.rs"]
mod kept_codestream;
#[path = "archive/layout_from_this_viewer.rs"]
mod layout_from_this_viewer;
#[path = "archive/lgc_pack.rs"]
mod lgc_pack;
#[path = "archive/media_clips.rs"]
mod media_clips;
#[path = "archive/parent_tree.rs"]
mod parent_tree;
#[path = "archive/state_fonts.rs"]
mod state_fonts;
#[path = "archive/unreferenced_resources.rs"]
mod unreferenced_resources;

#[path = "archive/content_stream_photographs.rs"]
mod content_stream_photographs;
// ISO 19005-2 section 6.1.10, ISO 19005-4 section 6.1.9: an inline image's LZW data as Flate.
#[path = "archive/every_loss_stated.rs"]
mod every_loss_stated;
#[path = "archive/inline_lzw_as_flate.rs"]
mod inline_lzw_as_flate;
#[path = "archive/jpx_drawn_box.rs"]
mod jpx_drawn_box;
#[path = "archive/packet_pages.rs"]
mod packet_pages;
#[path = "archive/packet_removed.rs"]
mod packet_removed;
#[path = "archive/pdf_ua.rs"]
mod pdf_ua;
#[path = "archive/per_document_losses.rs"]
mod per_document_losses;
#[path = "archive/photographed.rs"]
mod photographed;
#[path = "archive/reader_resources.rs"]
mod reader_resources;
#[path = "archive/recovered.rs"]
mod recovered;
#[path = "archive/rekeyed.rs"]
mod rekeyed;
#[path = "archive/replaced_schemas.rs"]
mod replaced_schemas;
#[path = "archive/shown_alternate.rs"]
mod shown_alternate;
#[path = "archive/statement.rs"]
mod statement;

#[path = "archive/assumed_inks_default.rs"]
mod assumed_inks_default;
#[path = "archive/carried_information.rs"]
mod carried_information;
#[path = "archive/characters_of_a_given_encoding.rs"]
mod characters_of_a_given_encoding;
#[path = "archive/constructed_appearance_fonts.rs"]
mod constructed_appearance_fonts;
#[path = "archive/named_rewrites.rs"]
mod named_rewrites;
#[path = "archive/overprint_beside_a_default.rs"]
mod overprint_beside_a_default;
#[path = "archive/press_assumed.rs"]
mod press_assumed;
#[path = "archive/press_statements.rs"]
mod press_statements;
#[path = "archive/removed_annotation_actions.rs"]
mod removed_annotation_actions;
#[path = "archive/repaired_operators.rs"]
mod repaired_operators;
#[path = "archive/stored_field_appearances.rs"]
mod stored_field_appearances;
#[path = "archive/truetype_cmap.rs"]
mod truetype_cmap;

// --------------------------------------------------------------------------------------------
// The converter's own defects: a rewrite that did not reach what the validator then found, and
// content the conversion wrote that no earlier pass saw (`doc/adr/2534`, `doc/adr/2535`).
// --------------------------------------------------------------------------------------------

#[test]
fn an_annotation_written_directly_in_the_annots_array_is_given_the_flags_the_clause_requires() {
    // ISO 19005-2 section 6.3.2: every annotation but a popup states an `/F` entry. An annotation
    // dictionary written inside the array has no object number, so the flags are written through
    // the page that holds the array.
    let source = Conforming {
        page: "/Annots [<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] >>]".to_owned(),
        ..Conforming::part_two()
    }
    .build();
    let authorised = Authorisations {
        annotation_printing: true,
        ..Authorisations::default()
    };
    let (_, output) = convert(&source, Target::Two(Level::B), authorised);
    let output = output.expect("the flags are authorised, so the file is written");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(String::from_utf8_lossy(&output).contains("/F 4"));
}

#[test]
fn a_rendering_intent_past_the_validators_kept_places_is_restated_with_the_first() {
    // The validator keeps 32 places a requirement and counts the rest; 40 image dictionaries each
    // stating an intent no part defines are 40 places, so a rewrite gated on the kept prefix would
    // leave eight of them failing and the second verdict would refuse the file.
    let images = 40_usize;
    let names: String = (0..images)
        .map(|index| {
            [
                "/Im",
                &index.to_string(),
                " ",
                &(6 + index).to_string(),
                " 0 R ",
            ]
            .concat()
        })
        .collect();
    let source = Conforming {
        resources: format!("/XObject << {names}>>"),
        contents: Some((
            String::new(),
            (0..images)
                .map(|index| ["/Im", &index.to_string(), " Do\n"].concat())
                .collect::<String>()
                .into_bytes(),
        )),
        objects: (0..images)
            .map(|_| {
                "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceRGB \
                 /BitsPerComponent 8 /Intent /Cheerful /Length 3 >>\nstream\nabc\nendstream"
                    .to_owned()
            })
            .collect(),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let places = Some(&report.conversion).and_then(|conversion| {
        conversion
            .decided
            .iter()
            .find(|decided| {
                decided.requirement == "graphics/rendering-intent-entries-name-one-of-four"
            })
            .map(|decided| (decided.places, decided.changed))
    });
    assert_eq!(places, Some((images, images)), "every place is restated");
    let output = output.expect("nothing is lost, so nothing is authorised");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(!String::from_utf8_lossy(&output).contains("Cheerful"));
}

#[test]
fn a_push_buttons_rollover_icon_beside_more_intents_than_the_validator_keeps_is_left_as_written() {
    // ISO 32000-2 Table 192 gives a push button's `/MK` an `/RI` entry, a form XObject: it is the
    // rollover icon, not a rendering intent. Forty graphics states stating an intent no part
    // defines are more places than the validator keeps, so every object that can hold a graphics
    // state is a site; the widget is not one, and its `/RI` stays the producer's.
    let states = 40_usize;
    let names: String = (0..states)
        .map(|index| {
            [
                "/G",
                &index.to_string(),
                " ",
                &(6 + index).to_string(),
                " 0 R ",
            ]
            .concat()
        })
        .collect();
    let icon = 6 + states;
    let widget = icon + 1;
    let mut objects: Vec<String> = (0..states)
        .map(|_| "<< /Type /ExtGState /RI /Cheerful >>".to_owned())
        .collect();
    objects.push(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 3 >>\nstream\nq Q\nendstream"
            .to_owned(),
    );
    objects.push(format!(
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (b) /Rect [10 10 50 30] /F 4 \
         /MK << /RI {icon} 0 R >> /AP << /N {icon} 0 R >> >>"
    ));
    let source = Conforming {
        resources: format!("/ExtGState << {names}>>"),
        contents: Some((
            String::new(),
            (0..states)
                .map(|index| ["/G", &index.to_string(), " gs\n"].concat())
                .collect::<String>()
                .into_bytes(),
        )),
        page: format!("/Annots [{widget} 0 R]"),
        objects,
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let places = Some(&report.conversion).and_then(|conversion| {
        conversion
            .decided
            .iter()
            .find(|decided| {
                decided.requirement == "graphics/rendering-intent-entries-name-one-of-four"
            })
            .map(|decided| (decided.places, decided.changed))
    });
    assert_eq!(
        places,
        Some((states, states)),
        "only the graphics states are restated"
    );
    let output = String::from_utf8_lossy(&output.expect("nothing is lost")).into_owned();
    // The writer numbers the objects it writes afresh, so the icon is found by its shape.
    assert!(output.contains("/MK << /RI "), "{output}");
    assert_eq!(output.matches("/RelativeColorimetric").count(), states);
    assert!(!output.contains("Cheerful"));
}

#[test]
fn a_constructed_appearance_is_converted_as_the_content_it_is() {
    // A free text annotation with no appearance is given one (ISO 19005-2 section 6.3.3), and
    // that appearance names the annotation's `/Helv` and selects `DeviceGray`: a font nothing
    // embeds and a colour no default licenses, neither of which the source ever showed. The output
    // is therefore converted once more, and the report names what that second conversion decided.
    let source = Conforming {
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /FreeText /Rect [10 10 200 40] /F 4 /Contents (Hello) \
             /DA (/Helv 10 Tf 0 g) >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let output = output.expect("the second conversion embeds what the construction brought");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let conversion = report.conversion;
    assert!(
        !conversion.settled.is_empty(),
        "the requirements the second conversion answered are named"
    );
    // ISO 19005-2 section 6.6.6, NOTE 1: the face the second conversion embedded is in the file's
    // own history, as the report says.
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(packet.contains("xmpMM:History"), "{packet}");
    assert!(packet.contains("converted"), "{packet}");
}

#[test]
fn a_constructed_appearance_is_converted_beside_a_page_font_the_source_never_embedded() {
    // A text field with no appearance, whose `/DA` names an unembedded Helvetica, on a page that
    // also draws text in an unembedded Times-Roman. The source fails the font requirement at the
    // page's face, and the survey the fonts are prepared from reads the field's constructed
    // appearance as well (ADR 6629): `/DR` names the Helvetica as an object of the document, so
    // the first pass embeds both faces and its output stands, with nothing left to settle. A face
    // only a constructed stream holds is still the second conversion's, which the free-text test
    // above holds.
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] /DR << /Font << /Helv 8 0 R >> >> \
                  /DA (/Helv 0 Tf 0 g) >>"
            .to_owned(),
        resources: "/Font << /F1 7 0 R >>".to_owned(),
        contents: Some((String::new(), b"BT /F1 12 Tf 10 100 Td (Hi) Tj ET".to_vec())),
        page: "/Annots [6 0 R]".to_owned(),
        objects: vec![
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Hello World) \
             /DA (/Helv 12 Tf 0 g) /Rect [50 20 150 50] /F 4 /P 3 0 R >>"
                .to_owned(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let report_text = format!("{:?}", report.report.refused);
    let output = output.unwrap_or_else(|| panic!("the first pass embeds both: {report_text}"));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let conversion = report.conversion;
    assert_eq!(conversion.settled, [] as [&str; 0]);
}

#[test]
fn a_face_substituted_for_a_symbolic_truetype_font_is_converted_as_the_program_it_is() {
    // A symbolic TrueType font (Table 121's flag 3, bit value 4) with no program and no encoding.
    // The source meets ISO 19005-2 section 6.2.11.6's cmap paragraph, which reads only an embedded
    // program; the face substituted for it carries a cmap of (0, 3), (1, 0) and (3, 1), which that
    // paragraph refuses at part 2 (one subtable, or (3, 0) among them). That is a requirement the
    // source met and the first output fails, so the output is converted once more and its program
    // is restated by §9.6.5.4's symbolic route (ADR 2795).
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /Arial-ItalicMT /FirstChar 72 \
             /LastChar 111 /Widths [722 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 \
             556 0 0 0 0 0 0 222 0 0 556] /FontDescriptor 7 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Arial-ItalicMT /Flags 4 /FontBBox [0 0 1000 \
             1000] /ItalicAngle -12 /Ascent 905 /Descent -212 /CapHeight 716 /StemV 80 >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = to_part_two(&source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        conversion(&report)
            .settled
            .contains(&"fonts/symbolic-truetype-program-has-a-usable-cmap"),
        "{:?}",
        conversion(&report).settled
    );
}

#[test]
fn an_object_found_only_by_its_header_is_converted_as_the_content_it_is() {
    // The newest section's `/Prev` is a reference, which ISO 32000-2 Table 15 does not admit (it
    // is a byte offset), so the older section is never read; the reader finds the page tree and
    // the content stream by their own headers, and the check enumerates the table's one entry. The
    // source therefore meets ISO 19005-2 section 6.1.7.2 while its content stream is LZW-encoded,
    // and the output, whose fresh table lists every object, fails it: converted once more, the
    // stream is decoded and re-encoded as Flate (ADR 2795).
    let marks = b"0 0 10 10 re f\n";
    let encoded = lzw_literals(marks);
    let mut file: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |file: &mut Vec<u8>, body: &[u8]| {
        offsets.push(file.len());
        file.extend_from_slice(body);
    };
    object(
        &mut file,
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
    );
    object(
        &mut file,
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << >> \
          /Contents 4 0 R >>\nendobj\n",
    );
    let mut stream = format!(
        "4 0 obj\n<< /Filter /LZWDecode /Length {} >>\nstream\n",
        encoded.len()
    )
    .into_bytes();
    stream.extend_from_slice(&encoded);
    stream.extend_from_slice(b"\nendstream\nendobj\n");
    object(&mut file, &stream);
    let older = file.len();
    file.extend_from_slice(b"xref\n2 3\n");
    for at in &offsets {
        file.extend_from_slice(format!("{at:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 5 >>\n");
    let catalog = file.len();
    file.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    let newest = file.len();
    file.extend_from_slice(
        format!(
            "xref\n0 2\n0000000000 65535 f \n{catalog:010} 00000 n \ntrailer\n<< /Size 5 \
             /Root 1 0 R /Prev {older} 0 R >>\nstartxref\n{newest}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let source = Document::open_with_limits(file.clone(), Limits::DEFAULT).expect("it opens");
    assert!(
        source.cross_reference_chain_was_cut(),
        "the fixture cuts the chain"
    );
    let target = Target::Two(Level::B);
    let (report, output) = to_part_two(&file);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        conversion(&report)
            .settled
            .contains(&"file-structure/no-lzw-filter"),
        "{:?}",
        conversion(&report).settled
    );
    assert_eq!(
        decoded_contents(&output),
        marks,
        "the marks are the producer's"
    );
}

#[test]
fn a_face_embedded_for_a_font_the_file_never_carried_is_stated_in_a_packet_that_already_conformed()
{
    // ISO 19005-2 section 6.6.6, NOTE 1 names the act. The fixture's packet conforms, so nothing
    // else asks for it to be rewritten; the history entry is what does.
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"BT /F1 12 Tf 10 10 Td (Hi) Tj ET".to_vec())),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let output = output.expect("a metric-compatible face is shipped for the fourteen");
    let recorded = report
        .conversion
        .recorded
        .clone()
        .expect("the report names what was written into the history");
    let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
    assert!(packet.contains("xmpMM:History"), "{recorded}\n{packet}");
    assert!(packet.contains("converted"), "{recorded}\n{packet}");
}

#[test]
fn a_font_with_a_descriptor_and_no_widths_is_given_the_widths_the_viewer_draws_it_with() {
    // ISO 32000-2 §9.6.2.1's Table 109 makes `/FirstChar`, `/LastChar`, `/Widths` and
    // `/FontDescriptor` of the standard fourteen all present or all absent. This one states a
    // descriptor only, so the face embedded for it would be held to widths the dictionary makes
    // zero (ISO 19005-2 section 6.2.11.5); the output states the numbers the page was drawn by.
    let source = Conforming {
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"BT /F1 12 Tf 10 10 Td (Hi) Tj ET".to_vec())),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding \
             /FontDescriptor 7 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Times-Roman /Flags 32 \
             /FontBBox [-168 -218 1000 898] /ItalicAngle 0 /Ascent 683 /Descent -217 \
             /CapHeight 662 /StemV 84 >>"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = to_part_two(&source);
    let output = output.expect("a metric-compatible face is shipped for the fourteen");
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        String::from_utf8_lossy(&output).contains("/Widths"),
        "{:?}",
        report
            .conversion
            .decided
            .iter()
            .map(|decided| decided.requirement)
            .collect::<Vec<_>>()
    );
}
#[path = "archive/cff_layout_followed.rs"]
mod cff_layout_followed;
#[path = "archive/cff_notdef_glyph.rs"]
mod cff_notdef_glyph;
#[path = "archive/cid_cff_notdef_glyph.rs"]
mod cid_cff_notdef_glyph;
#[path = "archive/cid_keyed_by_map.rs"]
mod cid_keyed_by_map;
#[path = "archive/cid_notdef_glyph.rs"]
mod cid_notdef_glyph;
#[path = "archive/collection_from_program.rs"]
mod collection_from_program;
#[path = "archive/derived_converted.rs"]
mod derived_converted;
#[path = "archive/notdef_glyph.rs"]
mod notdef_glyph;
#[path = "archive/sfnt_format_followed.rs"]
mod sfnt_format_followed;
#[path = "archive/truetype_no_glyph.rs"]
mod truetype_no_glyph;
#[path = "archive/type1_format_followed.rs"]
mod type1_format_followed;
#[path = "archive/type1_notdef_glyph.rs"]
mod type1_notdef_glyph;
#[path = "archive/type1_under_cid_font.rs"]
mod type1_under_cid_font;
#[path = "archive/type1_widths.rs"]
mod type1_widths;
#[path = "archive/whole_population.rs"]
mod whole_population;

#[path = "archive/packet_characters.rs"]
mod packet_characters;

#[path = "archive/spot_separations.rs"]
mod spot_separations;

#[path = "archive/button_appearances.rs"]
mod button_appearances;
#[path = "archive/configured_press.rs"]
mod configured_press;
#[path = "archive/drawn_through_the_intent.rs"]
mod drawn_through_the_intent;
#[path = "archive/kept_modification_date.rs"]
mod kept_modification_date;
#[path = "archive/machine_cid.rs"]
mod machine_cid;
#[path = "archive/machine_face.rs"]
mod machine_face;
#[path = "archive/no_descendant.rs"]
mod no_descendant;
#[path = "archive/same_kind_substitute.rs"]
mod same_kind_substitute;
#[path = "archive/twin_codes.rs"]
mod twin_codes;
#[path = "archive/unselected_appearance.rs"]
mod unselected_appearance;

#[path = "archive/cid_to_gid_as_read.rs"]
mod cid_to_gid_as_read;

#[test]
fn a_soft_mask_group_stating_no_resources_is_given_its_own_for_the_default() {
    // A luminosity soft mask's /G (ISO 32000-2 §11.6.5.2) blends in DeviceCMYK beside the sRGB
    // intent and states no /Resources, so TechNote 0010's A028 leaves it no default and ISO
    // 19005-2 section 6.2.10 refuses its CS. §7.8.3 asks a writer to "include a Resources entry
    // in the stream's dictionary"; its content names nothing, so an empty dictionary of its own,
    // holding the default, is that entry, and no name in the form resolves differently (ADR 2804).
    let source = Conforming {
        resources: "/ExtGState << /GS0 << /Type /ExtGState /SMask << /Type /Mask /S /Luminosity \
                    /G 6 0 R >> >> >>"
            .to_owned(),
        contents: Some((String::new(), b"/GS0 gs 0 0 1 rg 0 0 10 10 re f".to_vec())),
        objects: vec![
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Group << /S /Transparency \
             /CS /DeviceCMYK >> /Length 3 >>\nstream\nq Q\nendstream"
                .to_owned(),
        ],
        ..Conforming::part_two()
    }
    .build();
    let target = Target::Two(Level::B);
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(
        conversion(&report).settled.is_empty(),
        "a first-pass construction"
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let resources = document.get_key(&page.dict, "Resources");
    let states = resources
        .as_dict()
        .map(|resources| document.get_key(resources, "ExtGState"))
        .expect("the page's resources");
    let state = states
        .as_dict()
        .map(|states| document.get_key(states, "GS0"))
        .expect("the graphics states");
    let mask = state
        .as_dict()
        .map(|state| document.get_key(state, "SMask"))
        .expect("the graphics state");
    let group = mask
        .as_dict()
        .map(|mask| document.get_key(mask, "G"))
        .expect("the soft mask");
    let group = group.as_stream().expect("a form XObject");
    let own = document.get_key(&group.dict, "Resources");
    let spaces = own
        .as_dict()
        .map(|own| document.get_key(own, "ColorSpace"))
        .expect("the form's own resources");
    assert!(
        spaces
            .as_dict()
            .is_some_and(|spaces| spaces.get("DefaultCMYK").is_some()),
        "{spaces:?}"
    );
}

#[test]
fn a_requirement_changed_where_the_check_looked_and_failed_where_it_did_not_is_converted_again() {
    // Two graphics states state /TR /Identity, which ISO 19005-2 section 6.2.5 forbids. The
    // newest section's /Prev is a reference, which ISO 32000-2 Table 15 does not admit, so the
    // older section is never read and the check enumerates the newest table: it finds object 6
    // and not object 5, which the reader finds by its header. The first pass removes the entry
    // where the check found it; the output's fresh table lists object 5 and still fails the
    // requirement that pass changed, so it is converted once more (ADR 2803).
    let mut file: Vec<u8> = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |file: &mut Vec<u8>, body: &[u8]| {
        offsets.push(file.len());
        file.extend_from_slice(body);
    };
    object(
        &mut file,
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
    );
    object(
        &mut file,
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << \
          /ExtGState << /A 5 0 R /B 6 0 R >> >> /Contents 4 0 R >>\nendobj\n",
    );
    object(
        &mut file,
        b"4 0 obj\n<< /Length 26 >>\nstream\n/A gs /B gs 0 0 10 10 re f\nendstream\nendobj\n",
    );
    object(
        &mut file,
        b"5 0 obj\n<< /Type /ExtGState /TR /Identity >>\nendobj\n",
    );
    let older = file.len();
    file.extend_from_slice(b"xref\n2 4\n");
    for at in &offsets {
        file.extend_from_slice(format!("{at:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(b"trailer\n<< /Size 7 >>\n");
    let catalog = file.len();
    file.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
    let state = file.len();
    file.extend_from_slice(b"6 0 obj\n<< /Type /ExtGState /TR /Identity /LW 2 >>\nendobj\n");
    let newest = file.len();
    file.extend_from_slice(
        format!(
            "xref\n0 2\n0000000000 65535 f \n{catalog:010} 00000 n \n6 1\n{state:010} 00000 n \n\
             trailer\n<< /Size 7 /Root 1 0 R /Prev {older} 0 R >>\nstartxref\n{newest}\n%%EOF\n"
        )
        .as_bytes(),
    );
    let source = Document::open_with_limits(file.clone(), Limits::DEFAULT).expect("it opens");
    assert!(
        source.cross_reference_chain_was_cut(),
        "the fixture cuts the chain"
    );
    let target = Target::Two(Level::B);
    let (report, output) = to_part_two(&file);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        conversion(&report)
            .settled
            .contains(&"graphics/no-transfer-function-in-a-graphics-state"),
        "{:?}",
        conversion(&report).settled
    );
}

#[path = "archive/associated_files_date_audit.rs"]
mod associated_files_date_audit;
#[path = "archive/the_date_of_a_kept_file.rs"]
mod the_date_of_a_kept_file;

#[path = "archive/action_promotion_audit.rs"]
mod action_promotion_audit;
#[path = "archive/type3_width_as_drawn.rs"]
mod type3_width_as_drawn;
// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a Type 3 code with no glyph
// description given a procedure painting nothing (ADR 2918).
#[path = "archive/type3_glyphs.rs"]
mod type3_glyphs;
// ISO 19005-2 section 6.2.11.4.1, ISO 19005-4 section 6.2.10.4.1: a CFF-flavoured OpenType
// program under a simple TrueType dictionary retyped as the Type1 font naming each code's glyph
// (ADR 3078).
#[path = "archive/truetype_over_cff.rs"]
mod truetype_over_cff;

// The preserve remedy promises the original resource atomically, including for malformed input.
// This is a repository integrity contract, not a valid-PDF conformance requirement.
#[test]
fn xfa_attachment_refuses_a_packet_array_with_a_non_stream_packet() {
    let packet = b"<xdp:xdp xmlns:xdp=\"http://x/\">\n";
    let opening = stream(&format!("/Length {}", packet.len()), packet);
    let field = "<< /FT /Tx /T (Total) /V (7) >>".to_owned();
    let source = Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] \
                  /XFA [(xdp:xdp) 7 0 R (template) (not-a-stream)] >>"
            .to_owned(),
        objects: vec![field, String::from_utf8(opening).expect("ASCII stream")],
        info: Some("/ModDate (D:20260101000000Z)".to_owned()),
        ..Conforming::default()
    }
    .build();
    let parsed = Document::open(source.clone()).expect("exact-xref malformed-packet fixture opens");
    assert!(
        !parsed.was_recovered(),
        "packet type is the intentional defect, not xref framing"
    );
    let config = "[site.\"forms/no-xfa-key\"]\nremedy = \"preserve\"\nkeep-xfa = \"attach\"\n";
    let plan = plan_from(config, Target::Four(Flavour::E));
    let (report, output) = convert_with_plan(&source, &plan);
    if let Some(bytes) = &output {
        let result = Document::open(bytes.clone()).expect("unexpected output opens");
        let catalog = result.catalog().expect("output catalog");
        let associated = result.get_key(&catalog, "AF");
        let associated = associated
            .as_array()
            .expect("unexpected attachment association");
        let spec = result.resolve(associated.first().expect("attached file specification"));
        let spec = spec.as_dict().expect("file specification dictionary");
        let ef = result.get_key(spec, "EF");
        let ef = ef.as_dict().expect("EF dictionary");
        let embedded = result.get_key(ef, "F");
        let embedded = embedded.as_stream().expect("unexpected attachment stream");
        let payload = result
            .decoded_stream_data(embedded)
            .expect("payload decodes");
        eprintln!(
            "unexpected attachment: {:?}; decision: {:?}",
            String::from_utf8_lossy(&payload),
            decision(&report, "forms/no-xfa-key")
        );
    }
    assert!(
        output.is_none(),
        "a partial XML packet must not be filed as the original resource"
    );
    assert!(matches!(
        decision(&report, "forms/no-xfa-key"),
        Decision::Refused(Because::NotBuiltYet(reason)) if reason.contains("XFA")
    ));
}

// Audit2038: screening permission does not authorize losing an active transfer function.
fn threshold_transfer_fixture(target: Target, transfer: bool) -> Vec<u8> {
    let entry = if transfer {
        "/TransferFunction 8 0 R"
    } else {
        ""
    };
    Conforming {
        target,
        resources: "/ExtGState << /G0 6 0 R >>".to_owned(),
        objects: vec![
            "<< /Type /ExtGState /HT 7 0 R >>".to_owned(),
            format!("<< /Type /Halftone /HalftoneType 6 /Width 2 /Height 2 /Length 4 {entry} >>\nstream\n@P`p\nendstream"),
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
        ],
        contents: Some((String::new(), b"/G0 gs 0.25 0.25 0.25 rg 10 10 50 50 re f".to_vec())),
        ..match target { Target::Two(_) => Conforming::part_two(), Target::Four(_) => Conforming::default() }
    }.build()
}

fn threshold_transfer_pixel(bytes: &[u8]) -> [u8; 4] {
    use pdf_render::{Rasterizer as _, TargetSpec};
    let document = Document::open(bytes.to_vec()).expect("exact-xref archive fixture");
    assert!(!document.was_recovered());
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let state = pdf_model::view::ViewState::of(&document);
    let interpreted = pdf_model::content::interpret_with(&document, &page, &state);
    assert!(interpreted.is_complete(), "{:?}", interpreted.unsupported);
    let list = interpreted.display_list;
    let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("bounded target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("CPU pixels");
    assert_eq!((raster.width, raster.height), (200, 200));
    // Pixel (30,169) is well inside the user-space rectangle, clear of antialiasing edges.
    let at = (169usize * 200 + 30) * 4;
    raster.data[at..at + 4].try_into().expect("one RGBA pixel")
}

#[test]
fn threshold_screen_authorisation_preserves_active_transfer_in_pdf_a_four() {
    let target = Target::Four(Flavour::Plain);
    let control = threshold_transfer_fixture(target, false);
    assert_eq!(threshold_transfer_pixel(&control), [64, 64, 64, 255]);
    let mut only_screen = Authorisations::default();
    only_screen.authorise(Loss::Halftone);
    let (control_report, control_output) = convert(&control, target, only_screen);
    assert!(
        matches!(decision(&control_report, "graphics/halftone-type-is-one-or-five"),
        Decision::Authorised { losses, rewrite: Rewrite::HalftoneWrittenDefault }
        if losses == Losses::one(Loss::Halftone))
    );
    let control_output = control_output.expect("TF-free threshold screen converts");
    assert_eq!(threshold_transfer_pixel(&control_output), [64, 64, 64, 255]);

    let source = threshold_transfer_fixture(target, true);
    // Type2 C0=1,C1=0,N=1 maps each literal 0.25 component to 0.75 (191/255).
    assert_eq!(threshold_transfer_pixel(&source), [191, 191, 191, 255]);
    let (report, output) = convert(&source, target, only_screen);
    // ISO 19005-4's erratum #314 removes the transfer prohibition, and does not authorise losing
    // the producer's colour mapping: writing the halftone Default under `Loss::Halftone` alone
    // would lose it, so the conversion refuses the halftone by name rather than write the
    // [64, 64, 64] the control shows (`doc/adr/2998`). Pinned, so that a converter that drops the
    // mapping fails here, and one that learns to keep it fails here too and is read again.
    assert!(
        output.is_none(),
        "the screen authorisation alone converts nothing: {}",
        conversion(&report).render()
    );
    let answer = decision(&report, "graphics/halftone-type-is-one-or-five");
    assert!(
        matches!(answer, Decision::Refused(_)),
        "the halftone is refused, not replaced: {answer:?}"
    );
    assert!(
        conversion(&report)
            .render()
            .contains("carries a transfer function"),
        "and the refusal names the transfer function it keeps"
    );
}

#[test]
fn threshold_transfer_under_pdf_a_two_requires_separate_loss_authorisation() {
    let target = Target::Two(Level::B);
    let source = threshold_transfer_fixture(target, true);
    assert_eq!(threshold_transfer_pixel(&source), [191, 191, 191, 255]);
    for transfer_authorised in [false, true] {
        let mut losses = Authorisations::default();
        losses.authorise(Loss::Halftone);
        if transfer_authorised {
            losses.authorise(Loss::TransferFunction);
        }
        let (report, output) = convert(&source, target, losses);
        let answer = decision(
            &report,
            "graphics/halftone-transfer-function-only-where-required",
        );
        if transfer_authorised {
            assert!(
                matches!(answer, Decision::Authorised { losses, rewrite: Rewrite::TransferFunctionRemoved }
                if losses == Losses::one(Loss::TransferFunction)),
                "{answer:?}"
            );
            let output = output.expect("both losses are authorized for PDF/A-2");
            assert_eq!(threshold_transfer_pixel(&output), [64, 64, 64, 255]);
        } else {
            assert!(output.is_none(), "transfer loss was not authorized");
            assert!(
                matches!(answer, Decision::Unauthorised { losses, .. }
                if losses == Losses::one(Loss::TransferFunction)),
                "{answer:?}"
            );
        }
    }
}

#[path = "archive/ascii_data_as_decoded.rs"]
mod ascii_data_as_decoded;
#[path = "archive/damaged_data_as_decoded.rs"]
mod damaged_data_as_decoded;
#[path = "archive/font_as_read.rs"]
mod font_as_read;
#[path = "archive/tagging_of_preserved_marks.rs"]
mod tagging_of_preserved_marks;
#[path = "archive/unreached_name.rs"]
mod unreached_name;

/// Review 2320's L11, the converter's half (ADR 5677): the verdict that licenses the output judges
/// no XMP serialisation, and a source whose catalog names no packet gets one this conversion wrote,
/// so the report names that packet as a writing the licence did not cover. The output intent's
/// destination profile is carried byte for byte, and is not named, though its row judged it no more
/// than the packet's.
#[test]
fn the_report_names_the_writings_its_licence_did_not_judge() {
    let source = Conforming {
        metadata: Packet::Unnamed,
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    let output = Document::open(output.expect("the document converts")).expect("it re-opens");
    let achieved = conversion(&report)
        .achieved
        .as_ref()
        .expect("the output was held to the target");
    let catalog = output.catalog().expect("a catalog");
    let packet = catalog
        .get("Metadata")
        .and_then(pdf_syntax::object::Object::as_reference)
        .expect("the output states a packet");
    assert_eq!(
        achieved
            .unjudged_writings
            .iter()
            .map(|written| (written.requirement, written.objects.clone()))
            .collect::<Vec<_>>(),
        [(
            "metadata/xmp-packets-meet-the-xmp-serialisation",
            vec![packet]
        )],
        "{}",
        conversion(&report).render()
    );
}
#[path = "archive/amendment_claims.rs"]
mod amendment_claims;
#[path = "archive/associated_files.rs"]
mod associated_files;
#[path = "archive/deep_field_trees.rs"]
mod deep_field_trees;
#[path = "archive/every_place_failed.rs"]
mod every_place_failed;
#[path = "archive/hidden_marks.rs"]
mod hidden_marks;
#[path = "archive/marks_no_page_carries.rs"]
mod marks_no_page_carries;
#[path = "archive/named_value_types.rs"]
mod named_value_types;
#[path = "archive/no_loss_no_statement.rs"]
mod no_loss_no_statement;
#[path = "archive/outright_classes.rs"]
mod outright_classes;
#[path = "archive/packet_encodings.rs"]
mod packet_encodings;
#[path = "archive/packet_header_begin.rs"]
mod packet_header_begin;
#[path = "archive/redrawn.rs"]
mod redrawn;
#[path = "archive/refusal_sentences.rs"]
mod refusal_sentences;
#[path = "archive/relocated_by_default.rs"]
mod relocated_by_default;
#[path = "archive/reset_of_no_form.rs"]
mod reset_of_no_form;
#[path = "archive/states_drawn_as_normal.rs"]
mod states_drawn_as_normal;
#[path = "archive/text_kept_before_a_photograph.rs"]
mod text_kept_before_a_photograph;
#[path = "archive/the_last_writer.rs"]
mod the_last_writer;
#[path = "archive/the_report_names.rs"]
mod the_report_names;
#[path = "archive/toggle_streams.rs"]
mod toggle_streams;
#[path = "archive/triggers_that_never_fire.rs"]
mod triggers_that_never_fire;
#[path = "archive/what_a_profile_answers.rs"]
mod what_a_profile_answers;
