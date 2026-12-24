//! A change of language inside a structure element reaches its accessibility node (ADR 8950).
#![expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "an exact-xref fixture and loud positive controls"
)]
use std::fmt::Write as _;

use pdf_render::Rasterizer;
use viewer_core::{Answer, Command, DocumentId, Event, Query, Rendered, Viewer};

/// A one-page tagged document whose `P` holds one marked-content sequence, and inside it a `Span`
/// stating `fr-FR`: ISO 32000-2 §14.9.2.3's own case of a nested sequence's language overriding the
/// element's.
fn a_paragraph_with_a_french_word() -> Vec<u8> {
    a_paragraph_of(
        "BT /F1 12 Tf 10 50 Td /P << /MCID 0 >> BDC (good ) Tj \
        /Span << /Lang (fr-FR) >> BDC (bonjour) Tj EMC ( day) Tj EMC ET",
    )
}

/// The document around `content`: one `P` whose content item is the page's sequence 0, in a
/// catalog stating `en-GB`.
fn a_paragraph_of(content: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Lang (en-GB) \
          /StructTreeRoot 6 0 R /MarkInfo << /Marked true >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] \
          /Resources << /Font << /F1 5 0 R >> >> /StructParents 0 /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         6 0 obj\n<< /Type /StructTreeRoot /K 7 0 R /ParentTree 8 0 R >>\nendobj\n\
         7 0 obj\n<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>\nendobj\n\
         8 0 obj\n<< /Nums [0 [7 0 R]] >>\nendobj\n",
        content.len(),
    );
    let mut bytes = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(bytes.len());
        bytes.push_str(object);
    }
    let xref_at = bytes.len();
    let size = offsets.len() + 1;
    let _ = writeln!(bytes, "xref\n0 {size}");
    bytes.push_str("0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(bytes, "{offset:010} 00000 n ");
    }
    let _ = write!(
        bytes,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    bytes.into_bytes()
}

/// Opens the document, draws its page and answers the node of its `P`.
fn the_paragraph(bytes: Vec<u8>) -> viewer_core::AccessibilityNode {
    let syntax = pdf_syntax::Document::open(bytes.clone()).expect("the fixture opens");
    assert!(!syntax.was_recovered(), "the fixture's offsets are exact");

    let mut viewer = Viewer::new(800, 600, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request),
            _ => None,
        })
        .expect("the page asks to be drawn");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU draws the page");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster),
        })
        .for_each(drop);

    let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the accessibility tree");
    };
    pages
        .iter()
        .flat_map(|page| page.nodes.iter())
        .find(|node| node.role == "P")
        .expect("the paragraph is on the page")
        .clone()
}

/// The paragraph's node says where its name and its line leave its own language, and for how
/// long.
///
/// Before, `spoken` concatenated the runs `pdf_model::accessibility::speech` answered and kept the
/// element's language alone, so no node carried `fr-FR` and a voice read `bonjour` as English.
#[test]
fn a_french_word_inside_an_english_paragraph_is_carried_to_its_node() {
    let paragraph = the_paragraph(a_paragraph_with_a_french_word());
    assert_eq!(paragraph.name, "good bonjour day");
    assert_eq!(paragraph.language.as_deref(), Some("en-GB"));
    let french = paragraph
        .name
        .find("bonjour")
        .expect("the name holds the word");
    let after = french + "bonjour".len();
    assert_eq!(
        paragraph.name_languages,
        [
            (0, "en-GB".to_owned()),
            (french, "fr-FR".to_owned()),
            (after, "en-GB".to_owned()),
        ],
        "the Span's /Lang governs its own text and the element's resumes after it"
    );

    // The caret's line carries the same change, which is where a platform's text interface reads
    // a language from.
    let line = paragraph.lines.first().expect("the paragraph drew a line");
    let at = line.text.find("bonjour").expect("the line holds the word");
    let tag_at = |offset: usize| {
        line.languages
            .iter()
            .take_while(|(start, _)| *start <= offset)
            .last()
            .map(|(_, tag)| tag.as_str())
    };
    assert_eq!(tag_at(0), Some("en-GB"), "{:?}", line.languages);
    assert_eq!(tag_at(at), Some("fr-FR"), "{:?}", line.languages);
    assert_eq!(
        tag_at(line.text.len() - 1),
        Some("en-GB"),
        "{:?}",
        line.languages
    );
}

/// ISO 32000-2 §14.9.2.3 has a nested sequence's language override the one around it, and that
/// holds where the two cover the same text: a `Span` around the whole of a sequence that states
/// its own language, or a `Span` in it around the whole of its text (ADR 9758).
#[test]
fn a_nested_language_wins_where_it_covers_all_of_the_outer_one() {
    for content in [
        "BT /F1 12 Tf 10 50 Td /P << /MCID 0 /Lang (de-DE) >> BDC \
         /Span << /Lang (fr-FR) >> BDC (bonjour) Tj EMC EMC ET",
        "BT /F1 12 Tf 10 50 Td /Span << /Lang (de-DE) >> BDC \
         /P << /MCID 0 /Lang (fr-FR) >> BDC (bonjour) Tj EMC EMC ET",
        "BT /F1 12 Tf 10 50 Td /P << /MCID 0 /Lang (de-DE) >> BDC \
         /Span << /Lang (it-IT) >> BDC \
         /Span << /Lang (fr-FR) >> BDC (bonjour) Tj EMC EMC EMC ET",
    ] {
        let paragraph = the_paragraph(a_paragraph_of(content));
        let french = [(0, "fr-FR".to_owned())];
        assert_eq!(paragraph.name, "bonjour", "{content}");
        assert_eq!(paragraph.name_languages, french, "{content}");
        let line = paragraph.lines.first().expect("the paragraph drew a line");
        assert_eq!(line.languages, french, "{content}");
    }
}

/// ISO 32000-2 §14.9.4 makes the `/ActualText` value "a replacement, not a description, for the
/// content", so a language stated inside the replaced content speaks for none of the replacement
/// (ADR 9758).
#[test]
fn a_language_inside_replaced_content_does_not_reach_the_replacement() {
    let paragraph = the_paragraph(a_paragraph_of(
        "BT /F1 12 Tf 10 50 Td /P << /MCID 0 /ActualText (hello) /Lang (en-US) >> BDC \
         /Span << /Lang (fr-FR) >> BDC (bonjour) Tj EMC EMC ET",
    ));
    assert_eq!(paragraph.name, "hello");
    assert_eq!(paragraph.name_languages, [(0, "en-US".to_owned())]);
}

/// ISO 32000-2 §14.9.2.2: "all language tags shall be treated as case-insensitive." So a sequence
/// that spells its element's language in other letters leaves it nowhere, and two neighbours that
/// spell one language in two ways are one run of it.
#[test]
fn a_tag_in_other_letters_is_the_same_language() {
    let paragraph = the_paragraph(a_paragraph_of(
        "BT /F1 12 Tf 10 50 Td /P << /MCID 0 >> BDC (good ) Tj \
         /Span << /Lang (EN-gb) >> BDC (day) Tj EMC EMC ET",
    ));
    assert_eq!(paragraph.name, "good day");
    assert_eq!(paragraph.language.as_deref(), Some("en-GB"));
    assert_eq!(paragraph.name_languages, []);
    let line = paragraph.lines.first().expect("the paragraph drew a line");
    assert_eq!(line.languages, []);

    let paragraph = the_paragraph(a_paragraph_of(
        "BT /F1 12 Tf 10 50 Td /P << /MCID 0 >> BDC /Span << /Lang (fr-FR) >> BDC (bon) Tj EMC \
         /Span << /Lang (FR-fr) >> BDC (jour) Tj EMC EMC ET",
    ));
    assert_eq!(paragraph.name, "bonjour");
    assert_eq!(paragraph.name_languages, [(0, "fr-FR".to_owned())]);
}
