//! A font descriptor's `/Ascent` and `/Descent` left unstated, or its `/Descent` written above
//! zero, written as the font's own statement (ADR 6493, ADR 6494).
//!
//! The expected values come from ISO 32000-2 §9.8.1's Table 120, which requires both entries of
//! every font but a Type 3 one and which, as Issue #190 corrects it, has `/Descent` be a number
//! less than or equal to zero; from ISO 19005-2 and ISO 19005-4 section 5.1, which hold the file
//! to the base standard; and from the embedded program's `hhea` table, whose ascender and
//! descender Liberation Sans states as 1854 and -434 of a 2048-unit em, which §9.2.4's thousandths
//! of an em make 905.2734375 and -211.9140625.

use super::*;
use pdf_archive::repairs::BASE_STANDARD;

/// One page showing `A` in Liberation Sans, embedded, its descriptor stating `extent`.
fn a_page_whose_descriptor_states(extent: &str) -> Vec<u8> {
    a_page_drawing(extent, "/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET")
}

/// [`a_page_whose_descriptor_states`], its content the operators `drawing`.
fn a_page_drawing(extent: &str, drawing: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((String::new(), drawing.as_bytes().to_vec())),
        objects: vec![
            "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 \
             /LastChar 65 /Widths [667] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            format!(
                "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 \
                 /FontBBox [-543 -303 1300 980] /ItalicAngle 0 {extent} /CapHeight 716 \
                 /StemV 80 /FontFile2 8 0 R >>"
            ),
        ],
        binary_objects: vec![stream(
            &format!(
                "/Length {} /Length1 {}",
                LIBERATION_SANS.len(),
                LIBERATION_SANS.len()
            ),
            LIBERATION_SANS,
        )],
        ..Conforming::part_two()
    }
    .build()
}

/// The `/Ascent` and `/Descent` the descriptor of the page's font states, where each is a number.
fn extent_of(bytes: &[u8]) -> (Option<f64>, Option<f64>) {
    let held = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let font = font_resource(&held);
    let descriptor = held.get_key(&font, "FontDescriptor");
    let descriptor = descriptor.as_dict().expect("a descriptor");
    let entry = |key: &str| held.get_key(descriptor, key).as_number();
    (entry("Ascent"), entry("Descent"))
}

/// The rows `bytes` fails at part 2's level B.
fn failed(bytes: &[u8]) -> Vec<&'static str> {
    holds(bytes, Target::Two(Level::B))
        .failures()
        .map(|judgement| judgement.id)
        .collect()
}

#[test]
fn a_descriptor_stating_its_extent_conforms_and_each_departure_fails_the_base_standard() {
    // The control: the same page with Table 120's entries as Liberation Sans states them.
    assert_eq!(
        failed(&a_page_whose_descriptor_states("/Ascent 905 /Descent -212")),
        Vec::<&str>::new()
    );
    for extent in ["/Descent -212", "/Ascent 905", "/Ascent 905 /Descent 212"] {
        assert_eq!(
            failed(&a_page_whose_descriptor_states(extent)),
            vec![BASE_STANDARD],
            "{extent}"
        );
    }
}

/// Converts `extent`'s page at both parts with nothing authorised, and hands back each output.
fn converted(extent: &str, name: &str) -> Vec<(Target, Vec<u8>)> {
    let source = a_page_whose_descriptor_states(extent);
    [Target::Two(Level::B), Target::Four(Flavour::Plain)]
        .into_iter()
        .map(|target| {
            let (report, output) = convert(&source, target, Authorisations::default());
            let output = written(&report, output);
            assert_eq!(
                decision(&report, BASE_STANDARD),
                Decision::Mechanical(Rewrite::WholeFileRewritten),
                "{extent} at {target:?}: nothing is lost"
            );
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{extent} at {target:?}"
            );
            // For veraPDF, the second reader of every archive fixture's output.
            if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
                let part = match target {
                    Target::Two(_) => "2b",
                    Target::Four(_) => "4",
                };
                let path = std::path::Path::new(&directory).join(format!("{name}-{part}.pdf"));
                std::fs::write(path, &output).expect("the artifact is written");
            }
            (target, output)
        })
        .collect()
}

#[test]
fn a_descent_above_zero_is_written_as_the_depth_it_states() {
    for (target, output) in converted("/Ascent 905 /Descent 212", "descent-above-zero") {
        assert_eq!(
            extent_of(&output),
            (Some(905.0), Some(-212.0)),
            "{target:?}: the depth this reader read, Table 120's sign put back"
        );
    }
}

/// Only the entry the file leaves out is written: one the producer stated stays its own.
#[test]
fn an_unstated_extent_is_written_as_the_program_states_it() {
    let (ascender, descender) = (905.273_437_5, -211.914_062_5);
    for (extent, expected, name) in [
        ("", (ascender, descender), "extent-from-hhea"),
        ("/Descent -212", (ascender, -212.0), "ascent-from-hhea"),
        ("/Ascent 905", (905.0, descender), "descent-from-hhea"),
    ] {
        for (target, output) in converted(extent, name) {
            assert_eq!(
                extent_of(&output),
                (Some(expected.0), Some(expected.1)),
                "{extent:?} at {target:?}: the program's hhea ascender and descender"
            );
        }
    }
}

/// One page showing `A` in Helvetica, its descriptor stating `extent` and embedding no program.
fn a_page_embedding_no_program_whose_descriptor_states(extent: &str) -> Vec<u8> {
    Conforming {
        resources: "/Font << /F1 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"/CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET".to_vec(),
        )),
        objects: vec![
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /FirstChar 65 /LastChar 65 \
             /Widths [667] /FontDescriptor 7 0 R /Encoding /WinAnsiEncoding >>"
                .to_owned(),
            format!(
                "<< /Type /FontDescriptor /FontName /Helvetica /Flags 32 \
                 /FontBBox [-166 -225 1000 931] /ItalicAngle 0 {extent} /CapHeight 718 \
                 /StemV 88 >>"
            ),
        ],
        ..Conforming::part_two()
    }
    .build()
}

/// A font that embeds no program is given the substitute this viewer draws it from, Liberation
/// Sans restated as `TrueType` (ADR 2278), embedded into a copy of the file's own descriptor; the
/// entry that descriptor leaves out is written as the program now in the file states it, an entry
/// the producer stated stays its own, and a `/Descent` above zero is the depth it states (ADR
/// 6573). The copy is written so by the pass that makes it: no second conversion of the output is
/// needed to settle the base standard.
#[test]
fn an_unstated_extent_is_written_as_the_substituted_program_states_it() {
    let (ascender, descender) = (905.273_437_5, -211.914_062_5);
    for (extent, expected, name) in [
        ("", (ascender, descender), "substitute-extent-from-hhea"),
        (
            "/Descent -207",
            (ascender, -207.0),
            "substitute-ascent-from-hhea",
        ),
        (
            "/Ascent 718",
            (718.0, descender),
            "substitute-descent-from-hhea",
        ),
        (
            "/Ascent 718 /Descent 207",
            (718.0, -207.0),
            "substitute-descent-above-zero",
        ),
    ] {
        let source = a_page_embedding_no_program_whose_descriptor_states(extent);
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let (report, output) = convert(&source, target, the_face_losses_authorised());
            let output = written(&report, output);
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{extent:?} at {target:?}"
            );
            assert_eq!(
                conversion(&report).settled,
                Vec::<&str>::new(),
                "{extent:?} at {target:?}: one pass writes the copy as the base standard holds it"
            );
            assert_eq!(
                extent_of(&output),
                (Some(expected.0), Some(expected.1)),
                "{extent:?} at {target:?}: the substitute's hhea ascender and descender"
            );
            // For veraPDF, the second reader of every archive fixture's output.
            if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
                let part = match target {
                    Target::Two(_) => "2b",
                    Target::Four(_) => "4",
                };
                let path = std::path::Path::new(&directory).join(format!("{name}-{part}.pdf"));
                std::fs::write(path, &output).expect("the artifact is written");
            }
        }
    }
}

/// Two repairs of one row, each answered: a `q` left open is balanced at the loss
/// `content-as-drawn` (ADR 9511) and the descriptor's depth is written in the same output, which
/// the row's one decision names by the first (ADR 9557).
#[test]
fn a_descent_above_zero_is_written_beside_an_operator_written_as_drawn() {
    let source = a_page_drawing(
        "/Ascent 905 /Descent 212",
        "q /CS0 cs 0 sc BT /F1 12 Tf 10 100 Td (A) Tj ET",
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let granted = Authorisations {
            content_as_drawn: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, granted);
        let output = written(&report, output);
        assert!(
            matches!(
                decision(&report, BASE_STANDARD),
                Decision::Authorised { losses, .. } if losses.iter().eq([Loss::ContentAsDrawn])
            ),
            "{target}: {:?}",
            decision(&report, BASE_STANDARD)
        );
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{target}"
        );
        assert_eq!(extent_of(&output), (Some(905.0), Some(-212.0)), "{target}");
    }
}
