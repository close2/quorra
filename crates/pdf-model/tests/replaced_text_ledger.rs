//! What the ledger of a page's reading says of the text that stands for marks (ADR 10061, ADR 10066,
//! ADR 10067): ISO 32000-2 section 14.9.4's `/ActualText` is "a replacement, not a description, for
//! the content", and a caller that writes the page's text down asks where the content was, or why it
//! is nowhere.

#![expect(
    clippy::expect_used,
    reason = "test code: a malformed fixture should fail loudly"
)]

use pdf_model::content::ledger::{Marks, Replaced};
use pdf_model::content::{Interpretation, Ledger, interpret_ledgered};
use pdf_syntax::Document;

/// A page 200 units square with `entries` in its dictionary and `content` in Helvetica as `/F1`.
fn read(entries: &str, content: &str) -> (Interpretation, Ledger) {
    let source = format!(
        "%PDF-1.7\n\
         1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] \
         /D << /Order [] /OFF [6 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R {entries} \
         /Resources << /Font << /F1 4 0 R >> /Properties << /Away 6 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (Away) >>\nendobj\n\
         trailer\n<< /Size 7 /Root 1 0 R >>\n",
        content.len()
    );
    let document = Document::open(source.into_bytes()).expect("a document");
    let page = pdf_model::Pages::new(&document).get(0).expect("its page");
    interpret_ledgered(&document, &page)
}

/// The text of each replaced sequence, as the page's text holds it where the ledger says it is.
fn texts<'a>(read: &'a Interpretation, ledger: &Ledger) -> Vec<&'a str> {
    ledger
        .replaced()
        .iter()
        .map(|one| read.text.get(one.span.clone()).unwrap_or("out of the text"))
        .collect()
}

#[test]
fn a_page_run_twice_states_each_replacement_once_and_in_its_place() {
    // The gap is wide enough for a space to be supposed and narrow enough for it to be taken back at
    // the end of a run, so what is recorded of the text after it moves by one.
    let content = "BT /F1 20 Tf 10 100 Td [(ab) -100 (cd)] TJ ET \
                   /Span << /ActualText (word) >> BDC BT /F1 20 Tf 100 100 Td (x) Tj ET EMC \
                   BT /F1 20 Tf 10 50 Td (after it) Tj ET";
    // Section 11.4.7: a page group in DeviceCMYK is composited in its four components, which this
    // reader does in two runs of the content.
    for group in ["", "/Group << /S /Transparency /CS /DeviceCMYK >>"] {
        let (read, ledger) = read(group, content);
        assert!(read.text.starts_with("abcd"), "{group}: {:?}", read.text);
        assert_eq!(texts(&read, &ledger), ["word"], "{group}");
    }
}

/// The marks of the one replaced sequence of a page whose content is `content`.
fn marks(content: &str) -> Marks {
    let (read, ledger) = read("", content);
    assert_eq!(texts(&read, &ledger), ["seal"]);
    let [Replaced { marks, .. }] = ledger.replaced() else {
        unreachable!("one text is one sequence");
    };
    *marks
}

#[test]
fn a_replacement_says_why_the_marks_it_stands_for_are_not_there() {
    let of = |inside: &str| marks(&format!("/Span << /ActualText (seal) >> BDC {inside} EMC"));
    assert_eq!(
        of("10 20 30 40 re f"),
        Marks::Within([10.0, 20.0, 40.0, 60.0])
    );
    // Section 8.5.4: outside the clipping path nothing is painted.
    assert_eq!(
        of("q 100 100 50 50 re W n 10 20 30 40 re f Q"),
        Marks::ClippedAway
    );
    // An image has the unit square of section 8.9.5, drawn or not, and a clip cuts it as it cuts any.
    let unknown = "BI /W 1 /H 1 /BPC 8 /CS /G /F /Nobodys ID x EI";
    assert_eq!(
        of(&format!("q 30 0 0 40 10 20 cm {unknown} Q")),
        Marks::Refused(Some([10.0, 20.0, 40.0, 60.0]))
    );
    assert_eq!(
        of(&format!(
            "q 100 100 50 50 re W n 30 0 0 40 10 20 cm {unknown} Q"
        )),
        Marks::ClippedAway
    );
    // Section 8.11.3.1: what a layer turned off holds is not a mark the page lacks.
    assert_eq!(of("/OC /Away BDC 10 20 30 40 re f EMC"), Marks::Nothing);
    assert_eq!(of(&format!("/OC /Away BDC {unknown} EMC")), Marks::Nothing);
    assert_eq!(of(""), Marks::Nothing);
    // The marks of a sequence inside are the outer one's too.
    assert_eq!(
        of("/P BMC 10 20 30 40 re f EMC"),
        Marks::Within([10.0, 20.0, 40.0, 60.0])
    );
}

#[test]
fn text_outside_the_shape_of_a_clip_is_away_though_it_is_inside_its_rectangle() {
    // A triangle whose rectangle is the page: its upper right half is outside it.
    let content = "q 0 0 m 200 0 l 0 200 l h W n \
                   BT /F1 10 Tf 150 150 Td (a) Tj -130 -130 Td (b) Tj 78 72 Td (c) Tj ET Q";
    let (read, ledger) = read("", content);
    let away: Vec<&str> = ledger
        .clipped_away()
        .iter()
        .filter_map(|&at| read.text_layer.get(at))
        .filter_map(|placed| read.text.get(placed.span.clone()))
        .collect();
    // The third stands on the slope at (98, 92), so some of it is seen.
    assert_eq!(away, ["a"], "{:?}", read.text);
}
