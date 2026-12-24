//! An inline image a rewrite can answer keeps its page's text; a photograph is taken of a page only
//! where one of its images has no such rewrite, and then nothing says that page was edited (ISO
//! 19005-2 sections 6.1.10 and 6.2.8.1, ISO 19005-4 sections 6.1.9 and 6.2.7.1; ADR 9855).
//!
//! Expected values: ISO 32000-2 §8.9.5.3 makes `/Interpolate` "only a hint", so `/I false` moves
//! no sample; §8.9.7's Table 92 admits `FlateDecode` in an inline image, so the same samples can
//! be stated under it; and §8.9.7 forbids `Crypt` there, so an image naming it has no such form.

use super::*;
use pdf_archive_convert::profiles::named;

const FILTERS: &str = "file-structure/inline-image-filters";
const SMOOTHED: &str = "graphics/inline-image-interpolation-is-off";
const OPERATORS: &str = "graphics/only-operators-the-base-standard-defines";

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];
const PROFILES: [&str; 2] = ["at-least-a-scan", "state-every-loss"];

/// The fixture's one font, which the conversion embeds a shipped face for.
const HELVETICA: &str =
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";

/// `Hello`, in the fixture's one font.
const HELLO: &[u8] = b"BT /F1 12 Tf 10 100 Td (Hello) Tj ET ";
/// An image that states `/I true`.
const HINTED: &[u8] = b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /I true ID \x80 EI Q ";
/// An image naming the filter ISO 32000-2 §8.9.7 forbids.
const CRYPT: &[u8] = b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /Crypt ID \x80 EI Q ";

/// An image under `LZWDecode`.
fn lzw() -> Vec<u8> {
    let mut content = b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /LZW ID ".to_vec();
    content.extend(lzw_literals(&[128]));
    content.extend_from_slice(b" EI Q ");
    content
}

/// What a shipped profile contributes at `target`.
fn authorised_by(profile: &str, target: Target) -> Authorisations {
    let text = named(profile).expect("a shipped profile").text;
    pdf_archive_convert::Configuration::read(text, target)
        .expect("a shipped profile reads")
        .authorisations(target)
}

/// A document of one page for each of `pages`, painting in `DeviceRGB`, each page's content as
/// given, `/F1` Helvetica and `/Fm0` the form `form` where one is.
fn pages_of(target: Target, pages: &[&[u8]], form: Option<&[u8]>) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    let painted = |content: &[u8]| [b"0 0 1 rg 10 10 50 50 re f ".as_slice(), content].concat();
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    let first = painted(pages.first().expect("a page"));
    let mut objects = vec![HELVETICA.to_owned()];
    let form = form.map_or_else(String::new, |form| {
        objects.push(text(stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Resources << >> /Length {}",
                form.len()
            ),
            form,
        )));
        "/XObject << /Fm0 7 0 R >>".to_owned()
    });
    let resources = format!("/Font << /F1 6 0 R >> {form}");
    let mut more_pages = Vec::new();
    for content in pages.iter().skip(1) {
        let content = painted(content)
            .iter()
            .fold(String::new(), |mut digits, byte| {
                let _ = write!(digits, "{byte:02X}");
                digits
            });
        let held = content.len().saturating_add(1);
        objects.push(format!(
            "<< /Filter /ASCIIHexDecode /Length {held} >>\nstream\n{content}>\nendstream"
        ));
        let contents = objects.len().saturating_add(5);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Resources << {resources} >> /Contents {contents} 0 R >>"
        ));
        more_pages.push(objects.len().saturating_add(5));
    }
    Conforming {
        target,
        resources,
        objects,
        contents: Some((String::new(), first)),
        more_pages,
        ..base
    }
    .build()
}

/// Whether the source fails `row` at `target`.
fn fails(source: &[u8], target: Target, row: &str) -> bool {
    holds(source, target)
        .failures()
        .any(|judgement| judgement.id == row)
}

/// The text each page of `output` shows.
fn texts(output: &[u8]) -> Vec<String> {
    let document =
        Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("the output opens");
    let pages = pdf_model::Pages::new(&document);
    (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("a page");
            pdf_model::interpret(&document, &page).text.clone()
        })
        .collect()
}

/// Whether `content` holds `spelled`.
fn states(content: &[u8], spelled: &[u8]) -> bool {
    content
        .windows(spelled.len())
        .any(|window| window == spelled)
}

/// The finding: a page showing `Hello` beside one image a rewrite can answer keeps `Hello`.
#[test]
fn a_page_whose_inline_image_can_be_written_keeps_its_text() {
    let lzw = lzw();
    for (row, image, spelled) in [
        (FILTERS, lzw.as_slice(), b"/F /FlateDecode".as_slice()),
        (SMOOTHED, HINTED, b"/I false"),
    ] {
        for (target, profile) in TARGETS
            .into_iter()
            .flat_map(|target| PROFILES.map(|profile| (target, profile)))
        {
            let source = pages_of(target, &[&[HELLO, image].concat()], None);
            assert!(fails(&source, target, row), "the fixture fails {row}");
            let (report, output) = convert(&source, target, authorised_by(profile, target));
            let output = written(&report, output);
            assert!(
                conversion(&report).photographed.is_empty(),
                "{profile} at {target}, {row}: no page is photographed"
            );
            assert_eq!(texts(&output), ["Hello"], "{profile} at {target}, {row}");
            assert!(
                states(&decoded_contents(&output), spelled),
                "{profile} at {target}, {row}"
            );
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} at {target}, {row}"
            );
        }
    }
}

/// One page's image has no rewrite. Its page is photographed, and the other keeps its text.
#[test]
fn only_the_page_no_rewrite_reaches_is_photographed() {
    let lzw = lzw();
    for target in TARGETS {
        let source = pages_of(
            target,
            &[&[HELLO, &lzw].concat(), &[HELLO, CRYPT].concat()],
            None,
        );
        let (report, output) = convert(&source, target, authorised_by("at-least-a-scan", target));
        let output = written(&report, output);
        let photographed: Vec<usize> = conversion(&report)
            .photographed
            .iter()
            .map(|page| page.page)
            .collect();
        assert_eq!(photographed, [2], "{target}");
        // The photographed page's lies under its picture.
        assert_eq!(texts(&output), ["Hello", "Hello"], "{target}");
        assert!(
            states(&decoded_contents(&output), b"/F /FlateDecode"),
            "{target}"
        );
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    }
}

/// A page photographed for one image is not named as edited for another it holds, in its own content
/// or in a form it draws: neither stream is in the output.
#[test]
fn a_photographed_page_is_not_named_as_edited() {
    for target in TARGETS {
        for (content, form) in [
            ([HELLO, HINTED, CRYPT].concat(), None),
            ([HELLO, CRYPT, b"/Fm0 Do "].concat(), Some(HINTED)),
        ] {
            let source = pages_of(target, &[&content], form);
            assert!(fails(&source, target, SMOOTHED), "the fixture");
            let (report, output) =
                convert(&source, target, authorised_by("at-least-a-scan", target));
            let output = written(&report, output);
            assert_eq!(conversion(&report).photographed.len(), 1, "{target}");
            let Decision::Authorised { losses, .. } = decision(&report, SMOOTHED) else {
                panic!("{target}: {:?}", decision(&report, SMOOTHED));
            };
            assert!(
                !losses.contains(Loss::ImageSmoothing),
                "{target}: {}",
                losses.words()
            );
            let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
            assert!(
                !packet.contains("/I set to false"),
                "{target}: the history names no edit of the page: {packet}"
            );
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        }
    }
}

/// A run in a content stream the operator's departure leaves in the file stays as the producer
/// wrote it when another repair writes the same stream.
#[test]
fn a_repair_of_a_departed_row_is_not_carried_by_another_repair_of_its_stream() {
    let target = Target::Two(Level::B);
    let content = [b"12pt 0 m 20 20 l S ".as_slice(), HINTED].concat();
    let source = pages_of(target, &[&content], None);
    assert!(fails(&source, target, OPERATORS), "the fixture");
    let mut plan = photographed::printing("as-shown", target);
    let (report, output) = convert_with_plan(&source, &plan);
    let output = written(&report, output);
    assert!(
        states(&decoded_contents(&output), b" 12 0 m"),
        "with no departure the run is written as drawn"
    );
    // The run is what fails section 5.1's row too, as the number this reader salvaged off it.
    plan.departures = [OPERATORS, "conformance/adheres-to-the-base-standard"]
        .map(|requirement| pdf_archive_convert::Departure {
            requirement: requirement.to_owned(),
            media_types: Vec::new(),
            relationships: Vec::new(),
            reason: "the run stays".to_owned(),
        })
        .to_vec();

    let (report, output) = convert_with_plan(&source, &plan);
    let output = written(&report, output);
    let content = decoded_contents(&output);
    assert!(states(&content, b"12pt 0 m"), "the run stays");
    assert!(states(&content, b"/I false"), "the image is written");
    assert_eq!(conversion(&report).runs_written_as_drawn.len(), 0);
    let packet = String::from_utf8(document_packet(&output)).expect("UTF-8");
    assert!(!packet.contains("content-as-drawn"), "{packet}");
}
