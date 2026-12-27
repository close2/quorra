//! The page-only content-stream faults the owner's answer A1176 lets `at-least-a-scan`'s
//! picture answer at PDF/A-2b and PDF/A-4, with the refusal kept at PDF/A-2u and PDF/A-2a
//! (`doc/adr/3996`), and the `ri` operand written first as the intent ISO 32000-2 §8.6.5.8 draws
//! where `content-as-drawn` is granted (`doc/adr/3997`).
//!
//! Each fixture fails one row of ISO 19005 inside its page's content stream; each test converts
//! it, holds the output to the target again, and reads what the output's page now holds.

use super::*;
use pdf_archive_convert::profiles::named;

const INLINE_FILTERS: &str = "file-structure/inline-image-filters";
const INTENT_OPERATOR: &str = "graphics/rendering-intent-operator-names-one-of-four";
const NESTING: &str = "implementation-limits/graphics-state-nesting";
const CMAP: &str = "fonts/cmap-embedded-or-predefined";
const VALUES: &str = "implementation-limits/values-written-in-content-streams";

/// What a shipped profile contributes at `target`, as the command line and a window fold it in.
fn authorised_by(profile: &str, target: Target) -> Authorisations {
    pdf_archive_convert::Configuration::read(
        named(profile).expect("a shipped profile").text,
        target,
    )
    .expect("a shipped profile reads")
    .authorisations(target)
}

/// The plan a shipped profile makes at `target`, each answer at its own site.
fn under(profile: &str, target: Target) -> ArchivePlan {
    let text = named(profile).expect("a shipped profile").text;
    let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

/// The photograph's two losses and nothing else: no `content-as-drawn`, so that an `ri` page is
/// photographed rather than written.
fn photographs_only() -> Authorisations {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PageAsImage);
    authorised.authorise(Loss::TextAsImage);
    authorised
}

/// A page at `target` drawing `content`, with `resources` and `objects` from 6 on, painting in
/// `DeviceRGB` so that the output carries the intent its photograph needs.
fn a_page(target: Target, content: &[u8], resources: &str, objects: Vec<String>) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    let mut drawn = b"0 0 1 rg 10 10 50 50 re f ".to_vec();
    drawn.extend_from_slice(content);
    Conforming {
        target,
        resources: resources.to_owned(),
        objects,
        contents: Some((String::new(), drawn)),
        ..base
    }
    .build()
}

/// ISO 19005-2 section 6.1.10 and ISO 19005-4 section 6.1.9: an inline image under `LZWDecode`.
fn an_lzw_inline_image(target: Target) -> Vec<u8> {
    let mut content = b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /LZW ID ".to_vec();
    content.extend(lzw_literals(&[128]));
    content.extend_from_slice(b" EI Q");
    a_page(target, &content, "", Vec::new())
}

/// ISO 19005-2 section 6.2.6: an `ri` operand naming no intent Table 69 lists.
fn an_unknown_intent(target: Target) -> Vec<u8> {
    a_page(target, b"/Foo ri 1 0 0 rg 20 20 5 5 re f", "", Vec::new())
}

/// ISO 19005-2 section 6.1.13: `q` nested one deeper than the subclause's 28.
/// The marked sequence begun above the bound ends below it, so the deep part cannot be moved into a form
/// (ADR 10629).
fn nested_too_deep(target: Target) -> Vec<u8> {
    let mut content = b"/Artifact BMC ".to_vec();
    content.extend(b"q ".repeat(29));
    content.extend_from_slice(b"EMC ");
    content.extend(b"Q ".repeat(29));
    a_page(target, &content, "", Vec::new())
}

/// ISO 19005-2 section 6.1.13: a line width of 4 × 10^38, a real past the subclause's ±3.403 ×
/// 10^38, which no period answers (ISO 32000-2 §7.3.3 spells a real without an exponent).
fn a_real_past_its_bound(target: Target) -> Vec<u8> {
    let mut content = b"q 4".to_vec();
    content.extend(b"0".repeat(38));
    content.extend_from_slice(b".0 w Q");
    a_page(target, &content, "", Vec::new())
}

/// ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3: a composite font whose
/// `/Encoding` names a `CMap` neither embedded nor among §9.7.5.2's predefined ones.
fn an_unknown_cmap(target: Target) -> Vec<u8> {
    a_page(
        target,
        b"BT /F1 12 Tf 10 30 Td <0001> Tj ET",
        "/Font << /F1 6 0 R >>",
        vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /Unshipped /Encoding /Foo-H \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Unshipped /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Unshipped /Flags 4 /FontBBox [0 0 1000 1000] \
             /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>"
                .to_owned(),
        ],
    )
}

/// What `profile` accepts at `target` without the nearest number (ADR 10628), so that the picture is what is
/// left of a number past its bound.
fn keeping_numbers(profile: &str, target: Target) -> Authorisations {
    Authorisations {
        number_clamped: false,
        ..authorised_by(profile, target)
    }
}

/// Whether the source fails `row` at `target`.
fn fails(source: &[u8], target: Target, row: &str) -> bool {
    holds(source, target)
        .failures()
        .any(|judgement| judgement.id == row)
}

/// The conversion at `target` photographs the page for `row` and conforms.
fn assert_photographed(source: &[u8], target: Target, row: &str, authorised: Authorisations) {
    assert!(
        fails(source, target, row),
        "{target}: the fixture fails {row}"
    );
    let (report, output) = convert(source, target, authorised);
    let Decision::Authorised { losses, .. } = decision(&report, row) else {
        panic!("{target}: {row}: {:?}", decision(&report, row));
    };
    assert!(
        losses.contains(Loss::PageAsImage),
        "{target}: {}",
        losses.words()
    );
    let output = written(&report, output);
    let held = holds(&output, target);
    assert_eq!(
        held.verdict(),
        Verdict::Conforms,
        "{target}: {}",
        held.render()
    );
    assert_eq!(conversion(&report).photographed.len(), 1, "{target}");
}

/// The conversion at `target` keeps `row`'s refusal and writes nothing.
fn assert_refused(source: &[u8], target: Target, row: &str, authorised: Authorisations) {
    assert!(
        fails(source, target, row),
        "{target}: the fixture fails {row}"
    );
    let (report, output) = convert(source, target, authorised);
    assert!(output.is_none(), "{target}: {row}");
    assert!(
        matches!(decision(&report, row), Decision::Refused(_)),
        "{target}: {row}: {:?}",
        decision(&report, row)
    );
}

const PHOTOGRAPHED_AT: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];
const REFUSED_AT: [Target; 2] = [Target::Two(Level::U), Target::Two(Level::A)];

/// The LZW data is written as Flate inside the image (`doc/adr/8453`), which loses nothing, so the
/// page keeps its text and no picture is taken though the profile's answer ends in one (ADR 9870).
#[test]
fn an_lzw_inline_image_is_written_as_flate_at_every_target_and_its_page_stays_text() {
    for target in PHOTOGRAPHED_AT.into_iter().chain(REFUSED_AT) {
        let plan = under("at-least-a-scan", target);
        let (report, output) = convert_with_plan(&an_lzw_inline_image(target), &plan);
        assert_eq!(
            decision(&report, INLINE_FILTERS),
            Decision::Mechanical(Rewrite::InlineFlateInsteadOfLzw),
            "{target}"
        );
        assert!(conversion(&report).photographed.is_empty(), "{target}");
        // PDF/A-2a refuses the untagged fixture for its structure tree, after this row.
        if target != Target::Two(Level::A) {
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{target}"
            );
        }
    }
}

#[test]
fn an_unknown_cmap_is_photographed_and_refused_only_at_2a() {
    // At Level U the codes are unread, so what they say is unknown, which the profile accepts
    // (ADR 10021); a photograph is nothing Level A admits.
    for target in PHOTOGRAPHED_AT.into_iter().chain([Target::Two(Level::U)]) {
        assert_photographed(
            &an_unknown_cmap(target),
            target,
            CMAP,
            authorised_by("at-least-a-scan", target),
        );
    }
    let target = Target::Two(Level::A);
    assert_refused(
        &an_unknown_cmap(target),
        target,
        CMAP,
        authorised_by("at-least-a-scan", target),
    );
}

#[test]
fn a_content_stream_nested_too_deep_is_photographed_at_2b_and_2u_and_refused_at_2a() {
    // Part 4 states no implementation-limits subclause, so the document is PDF/A-4 as it stands.
    let four = Target::Four(Flavour::Plain);
    assert!(!fails(&nested_too_deep(four), four, NESTING));
    // At Level U the page's text lies under its picture, and each character states its own.
    for target in [Target::Two(Level::B), Target::Two(Level::U)] {
        assert_photographed(
            &nested_too_deep(target),
            target,
            NESTING,
            authorised_by("at-least-a-scan", target),
        );
    }
    let target = Target::Two(Level::A);
    assert_refused(
        &nested_too_deep(target),
        target,
        NESTING,
        authorised_by("at-least-a-scan", target),
    );
}

#[test]
fn a_real_past_its_bound_in_a_content_stream_is_photographed_at_2b_and_2u_and_refused_at_2a() {
    // Part 4 states no implementation-limits subclause, so the document is PDF/A-4 as it stands.
    let four = Target::Four(Flavour::Plain);
    assert!(!fails(&a_real_past_its_bound(four), four, VALUES));
    // At Level U the page's text lies under its picture, and each character states its own.
    for target in [Target::Two(Level::B), Target::Two(Level::U)] {
        assert_photographed(
            &a_real_past_its_bound(target),
            target,
            VALUES,
            keeping_numbers("at-least-a-scan", target),
        );
    }
    // At Level A no picture stands, and what is left asks for the nearest number.
    let target = Target::Two(Level::A);
    let (report, output) = convert(
        &a_real_past_its_bound(target),
        target,
        keeping_numbers("at-least-a-scan", target),
    );
    assert!(output.is_none());
    assert!(
        matches!(
            decision(&report, VALUES),
            Decision::Unauthorised { losses, .. } if losses.contains(Loss::NumberClamped)
        ),
        "{:?}",
        decision(&report, VALUES)
    );
}

#[test]
fn an_unknown_intent_is_written_as_relative_colorimetric_and_the_page_stays_text() {
    // ISO 32000-2 §8.6.5.8: "If a PDF processor does not recognise the specified name, it shall
    // use the RelativeColorimetric intent by default." Written so, the page draws what it drew and
    // keeps its text, which is why A1176 asks for it before the photograph. Section 6.2.6 binds
    // part 2 alone.
    for target in [Target::Two(Level::B), Target::Two(Level::U)] {
        let source = an_unknown_intent(target);
        assert!(fails(&source, target, INTENT_OPERATOR), "{target}");
        let mut authorised = Authorisations::default();
        authorised.authorise(Loss::ContentAsDrawn);
        let (report, output) = convert(&source, target, authorised);
        assert_eq!(
            decision(&report, INTENT_OPERATOR),
            Decision::Authorised {
                losses: Losses::one(Loss::ContentAsDrawn),
                rewrite: Rewrite::RunWrittenAsDrawn,
            },
            "{target}"
        );
        let output = written(&report, output);
        let held = holds(&output, target);
        assert_eq!(
            held.verdict(),
            Verdict::Conforms,
            "{target}: {}",
            held.render()
        );
        assert!(conversion(&report).photographed.is_empty(), "{target}");
        let contents = decoded_contents(&output);
        let text = String::from_utf8_lossy(&contents);
        assert!(
            text.contains("/RelativeColorimetric ri"),
            "{target}: {text}"
        );
        assert!(!text.contains("/Foo"), "{target}: {text}");
    }
}

#[test]
fn an_unknown_intent_is_photographed_at_2b_and_2u_without_content_as_drawn_and_refused_at_2a() {
    // At Level U the page's text lies under its picture, and each character states its own.
    for target in [Target::Two(Level::B), Target::Two(Level::U)] {
        assert_photographed(
            &an_unknown_intent(target),
            target,
            INTENT_OPERATOR,
            photographs_only(),
        );
    }
    let target = Target::Two(Level::A);
    assert_refused(
        &an_unknown_intent(target),
        target,
        INTENT_OPERATOR,
        photographs_only(),
    );
}

/// ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3: an embedded `CMap` whose
/// `/UseCMap` builds on one neither embedded nor among §9.7.5.2's predefined ones.
fn a_cmap_building_on_an_unknown_one(target: Target) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    let program = b"/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
        /CIDSystemInfo 3 dict dup begin\n/Registry (Adobe) def\n/Ordering (Identity) def\n\
        /Supplement 0 def\nend def\n/CMapName /Built-H def\n/CMapType 1 def\n/WMode 0 def\n\
        /Foo-H usecmap\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
        1 begincidrange\n<0000> <FFFF> 0\nendcidrange\nendcmap\n\
        CMapName currentdict /CMap defineresource pop\nend\nend\n";
    Conforming {
        target,
        resources: "/Font << /F1 6 0 R >>".to_owned(),
        contents: Some((
            String::new(),
            b"0 0 1 rg 10 10 50 50 re f BT /F1 12 Tf 10 30 Td <0001> Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type0 /BaseFont /Unshipped /Encoding 9 0 R \
             /DescendantFonts [7 0 R] >>"
                .to_owned(),
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Unshipped /CIDSystemInfo \
             << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 8 0 R >>"
                .to_owned(),
            "<< /Type /FontDescriptor /FontName /Unshipped /Flags 4 /FontBBox [0 0 1000 1000] \
             /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 >>"
                .to_owned(),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Type /CMap /CMapName /Built-H /CIDSystemInfo << /Registry (Adobe) \
                 /Ordering (Identity) /Supplement 0 >> /WMode 0 /UseCMap /Foo-H /Length {}",
                program.len()
            ),
            program,
        )],
        ..base
    }
    .build()
}

/// No answer at the `CMap` can be built: the shipped program leaves the reference in place
/// (`doc/adr/1286`), and rewriting the `CMap` writes the font's encoding (ADR 0816). So the profiles
/// whose answer there is `picture:page` keep the page as its picture, and the page is found through
/// the font's `/Encoding`, where the row's place is the `CMap` stream (ADR 9870). At Level U
/// the codes say nothing, which those profiles accept as unknown characters (ADR 10021); Level A
/// admits no picture, and keeps the refusal, which is the fence's.
#[test]
fn a_cmap_chain_is_pictured_everywhere_but_at_2a_where_the_fence_refuses_it() {
    const CHAIN: &str = "fonts/cmap-uses-only-predefined-cmaps";
    let refused_at = Target::Two(Level::A);
    for profile in ["state-every-loss", "at-least-a-scan"] {
        for target in PHOTOGRAPHED_AT.into_iter().chain(REFUSED_AT) {
            let source = a_cmap_building_on_an_unknown_one(target);
            assert!(
                fails(&source, target, CHAIN),
                "{target}: the fixture fails {CHAIN}"
            );
            let (report, output) = convert_with_plan(&source, &under(profile, target));
            let decided = decision(&report, CHAIN);
            if target == refused_at {
                assert!(output.is_none(), "{profile} at {target}");
                assert!(
                    matches!(decided, Decision::Refused(Because::TheFence(_))),
                    "{profile} at {target}: {decided:?}"
                );
                continue;
            }
            let Decision::Authorised { losses, .. } = decided else {
                panic!("{profile} at {target}: {decided:?}");
            };
            assert!(losses.contains(Loss::PageAsImage), "{}", losses.words());
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} at {target}"
            );
        }
    }
}
