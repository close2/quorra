//! An inline image's LZW data written as one `FlateDecode` inside its own `BI` … `EI`, the decoded
//! bytes the same, at every target and with nothing authorised: ISO 19005-2 section 6.1.10 and
//! ISO 19005-4 section 6.1.9's LZW half, ADR 8453's closed exception to ADR 0816's fence.
//!
//! ISO 32000-2 §8.9.7 has the bytes after `ID` "treated the same as a stream object's data", so
//! the filter is their encoding and the samples are what it decodes to. Each test converts a
//! fixture, holds the output to the target again, and decodes every inline image of the output
//! to compare it with the source's samples.

use super::*;
use pdf_model::Pages;
use pdf_syntax::Token;

const INLINE_FILTERS: &str = "file-structure/inline-image-filters";

/// PDF/A-2a is left out: its structure tree refuses these untagged fixtures first.
const TARGETS: [Target; 3] = [
    Target::Two(Level::B),
    Target::Two(Level::U),
    Target::Four(Flavour::Plain),
];

/// A page at `target` drawing `content` beside a blue square, which makes the output carry the
/// intent a device colour needs, with `resources` and `objects` from 6 on.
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

/// `data` as §7.4.2's hexadecimal digits, ended by its `>` marker.
fn hexadecimal(data: &[u8]) -> String {
    let mut out = String::new();
    for byte in data {
        // Writing into a `String` cannot fail, so the result is discarded deliberately.
        let _ = write!(out, "{byte:02X}");
    }
    out.push('>');
    out
}

/// The decoded bytes of every inline image in the page's content and in every form its
/// resources name, in that order.
fn inline_samples(bytes: &[u8]) -> Vec<Vec<u8>> {
    let document = Document::open(bytes.to_vec()).expect("the output opens");
    let pages = Pages::new(&document);
    let mut streams = Vec::new();
    for page in pages.every().into_iter().flatten() {
        let resources = document
            .get_key(&page.dict, "Resources")
            .as_dict()
            .cloned()
            .unwrap_or_default();
        streams.push((document.get_key(&page.dict, "Contents"), resources.clone()));
        if let Some(forms) = document.get_key(&resources, "XObject").as_dict() {
            for (_, form) in forms.iter() {
                streams.push((document.resolve(form), resources.clone()));
            }
        }
    }
    let mut out = Vec::new();
    for (object, resources) in streams {
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let data = document.decoded_stream_data(stream).expect("decodes");
        let mut lexer = pdf_syntax::Lexer::new(&data);
        loop {
            lexer.skip_whitespace();
            let Some(token) = lexer.next_token() else {
                break;
            };
            if matches!(token, Token::Keyword(b"BI")) {
                let scan = pdf_model::inline_image::scan(
                    &document,
                    &data,
                    lexer.position(),
                    &resources,
                    true,
                );
                let image = scan.image.expect("the image reads");
                assert!(scan.repairs.is_empty(), "read as stated");
                out.push(
                    document
                        .decoded_stream_data(&image)
                        .expect("the image decodes")
                        .to_vec(),
                );
                lexer.seek(scan.resume);
            }
        }
    }
    out
}

/// Converts `source` at `target` with nothing authorised, and checks that the row was answered
/// by the rewrite, the output conforms, and its inline images decode to `samples`.
fn assert_written(source: &[u8], target: Target, samples: &[&[u8]]) {
    assert!(
        holds(source, target)
            .failures()
            .any(|judgement| judgement.id == INLINE_FILTERS),
        "{target}: the fixture fails the row"
    );
    assert_eq!(
        inline_samples(source),
        samples
            .iter()
            .map(|samples| samples.to_vec())
            .collect::<Vec<_>>(),
        "{target}: the source's samples"
    );
    let (report, output) = convert(source, target, Authorisations::default());
    assert_eq!(
        decision(&report, INLINE_FILTERS),
        Decision::Mechanical(Rewrite::InlineFlateInsteadOfLzw),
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
    assert_eq!(
        inline_samples(&output),
        samples
            .iter()
            .map(|samples| samples.to_vec())
            .collect::<Vec<_>>(),
        "{target}: the output's samples"
    );
}

#[test]
fn an_lzw_inline_image_is_written_as_flate_at_every_target() {
    for target in TARGETS {
        let mut content = b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /LZW ID ".to_vec();
        content.extend(lzw_literals(&[128]));
        content.extend_from_slice(b" EI Q");
        assert_written(&a_page(target, &content, "", Vec::new()), target, &[&[128]]);
    }
}

#[test]
fn early_change_and_a_predictor_are_spent_by_the_decode() {
    // Table 8's PNG `Sub` predictor: the row `1 10 10` is the samples `10 20`.
    for target in TARGETS {
        let mut content = b"q 10 0 0 10 0 0 cm BI /W 2 /H 1 /CS /G /BPC 8 /F /LZWDecode \
                            /DP << /Predictor 12 /Columns 2 /EarlyChange 0 >> ID "
            .to_vec();
        content.extend(lzw_literals(&[1, 10, 10]));
        content.extend_from_slice(b" EI Q");
        assert_written(
            &a_page(target, &content, "", Vec::new()),
            target,
            &[&[10, 20]],
        );
    }
}

#[test]
fn an_lzw_inline_image_in_a_form_is_written_there() {
    // The form's data stays text: ASCII hexadecimal in front of the LZW stage, both decoded.
    for target in TARGETS {
        let form = format!(
            "q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F [/AHx /LZW] ID {} EI Q",
            hexadecimal(&lzw_literals(&[64]))
        );
        let object = String::from_utf8(stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length {}",
                form.len()
            ),
            form.as_bytes(),
        ))
        .expect("text");
        let source = a_page(
            target,
            b"/Fm0 Do",
            "/XObject << /Fm0 6 0 R >>",
            vec![object],
        );
        assert_written(&source, target, &[&[64]]);
    }
}

#[test]
fn a_crypt_inline_image_keeps_the_fence() {
    let target = Target::Two(Level::B);
    let source = a_page(
        target,
        b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /G /BPC 8 /F /Crypt ID \x80 EI Q",
        "",
        Vec::new(),
    );
    let (report, output) = convert(&source, target, Authorisations::default());
    assert!(output.is_none());
    let Decision::Refused(because) = decision(&report, INLINE_FILTERS) else {
        panic!("{:?}", decision(&report, INLINE_FILTERS));
    };
    assert!(
        because.sentence().contains("ADR 8453"),
        "{}",
        because.sentence()
    );
}
