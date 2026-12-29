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
///
/// `/F2` is a composite font whose encoding nothing defines and whose program is not there. `/M`
/// sets a soft mask whose group shows a string and selects no font. `/P` is a tiling pattern of cells 100
/// units square, each of which shows a string near its left edge and one outside its box.
fn read(entries: &str, content: &str) -> (Interpretation, Ledger) {
    let source = format!(
        "%PDF-1.7\n\
         1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [6 0 R] \
         /D << /Order [] /OFF [6 0 R] >> >> >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 5 0 R {entries} \
         /Resources << /Font << /F1 4 0 R /F2 8 0 R >> /Properties << /Away 6 0 R >> \
         /ExtGState << /M << /SMask << /S /Alpha /G 7 0 R >> >> >> \
         /Pattern << /P 10 0 R >> >> >>\nendobj\n\
         4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n\
         5 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /OCG /Name (Away) >>\nendobj\n\
         7 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Length {} \
         /Group << /S /Transparency /CS /DeviceGray >> >>\nstream\n{MASK}\nendstream\nendobj\n\
         8 0 obj\n<< /Type /Font /Subtype /Type0 /BaseFont /Gone /Encoding /Nobodys-H \
         /DescendantFonts [9 0 R] >>\nendobj\n\
         9 0 obj\n<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Gone /DW 500 /CIDSystemInfo \
         << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> >>\nendobj\n\
         10 0 obj\n<< /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 100 100] /XStep 100 \
         /YStep 100 /Resources << /Font << /F1 4 0 R >> >> /Length {} >>\nstream\n{CELL}\nendstream\n\
         endobj\n\
         trailer\n<< /Size 11 /Root 1 0 R >>\n",
        content.len(),
        MASK.len(),
        CELL.len()
    );
    let document = Document::open(source.into_bytes()).expect("a document");
    let page = pdf_model::Pages::new(&document).get(0).expect("its page");
    interpret_ledgered(&document, &page)
}

/// The content of the soft mask's group.
const MASK: &str = "0 0 200 200 re f BT 10 10 Td (masked) Tj ET";

/// The content of the pattern's cell.
const CELL: &str = "BT /F1 10 Tf 10 40 Td (near) Tj 110 0 Td (out) Tj ET";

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

/// The characters the ledger says a clip took.
fn away<'a>(read: &'a Interpretation, ledger: &Ledger) -> Vec<&'a str> {
    ledger
        .clipped_away()
        .iter()
        .filter_map(|&at| read.text_layer.get(at))
        .filter_map(|placed| read.text.get(placed.span.clone()))
        .collect()
}

/// 3436-C10: a cell is read at one site of its lattice and seen at every other (§8.7.3.1), so a word that
/// the painted area hides at that site is not away: here it is seen at the next. What the cell's own
/// `/BBox` takes is away at every site.
#[test]
fn text_in_a_cell_is_asked_of_the_cells_own_clips() {
    let (read, ledger) = read("", "/Pattern cs /P scn 60 0 110 100 re f");
    assert_eq!(away(&read, &ledger).concat(), "out", "{:?}", read.text);
}

#[test]
fn text_outside_the_shape_of_a_clip_is_away_though_it_is_inside_its_rectangle() {
    // A triangle whose rectangle is the page: its upper right half is outside it.
    let content = "q 0 0 m 200 0 l 0 200 l h W n \
                   BT /F1 10 Tf 150 150 Td (a) Tj -130 -130 Td (b) Tj 78 72 Td (c) Tj ET Q";
    let (read, ledger) = read("", content);
    let away = away(&read, &ledger);
    // The third stands on the slope at (98, 92), so some of it is seen.
    assert_eq!(away, ["a"], "{:?}", read.text);
}

/// A string whose codes this reader did not read has no entry in the text layer to be found missing by,
/// so the ledger says that there is one (ADR 10020, ADR 10172), and that its marks are not there.
#[test]
fn a_shown_string_whose_codes_were_not_read_is_told_and_no_other() {
    let drawn = "BT /F1 20 Tf 10 100 Td (ab) Tj ET";
    let of = |content: &str| {
        let (_, ledger) = read("", content);
        (ledger.text_unread(), !ledger.undrawn().is_empty())
    };
    for (why, content, expected) in [
        ("read", drawn.to_owned(), (false, false)),
        (
            "no font",
            format!("BT /Nope 20 Tf 10 50 Td (x) Tj ET {drawn}"),
            (true, true),
        ),
        (
            "codes that cannot be told apart",
            format!("{drawn} BT /F2 20 Tf (x) Tj ET"),
            (true, true),
        ),
        (
            "nothing shown with no font",
            format!("BT () Tj ET {drawn}"),
            (false, false),
        ),
        (
            "in a layer that is off",
            format!("/OC /Away BDC BT (x) Tj /F2 20 Tf (x) Tj ET EMC {drawn}"),
            (false, false),
        ),
    ] {
        assert_eq!(of(&content), expected, "{why}");
    }
}

/// Section 11.6.5.1 uses a soft mask's group for its mask values, so what it shows is no text of the
/// page: a string unread there takes nothing from the page's text, and one unread before it still does.
#[test]
fn a_string_unread_in_a_masks_group_is_none_of_the_pages() {
    let masked = "/M gs 0 0 200 200 re f";
    for group in ["", "/Group << /S /Transparency /CS /DeviceCMYK >>"] {
        let (_, ledger) = read(group, masked);
        assert!(!ledger.text_unread(), "{group}");
        let (_, ledger) = read(group, &format!("BT (x) Tj ET {masked}"));
        assert!(ledger.text_unread(), "{group}");
    }
}
