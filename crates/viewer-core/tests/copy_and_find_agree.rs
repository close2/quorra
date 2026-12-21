//! What a person finds and what they paste are the same text: a right-to-left word a page stored in
//! display order (ADR 7824), and a word a hard hyphen divided at a line's end on a page whose
//! document makes no §14.8.1 claim (ADR 7825).
//!
//! Each fixture is built here, because what the rule is about — the order the codes were shown in,
//! the claim in the catalog — is what the test has to state exactly.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and the offsets \
              are within a fixture written in this file"
)]

use std::fmt::Write as _;

use pdf_render::Rasterizer;
use render_cpu::CpuRasterizer;
use viewer_core::{Answer, Command, DocumentId, Event, Query, Rendered, Selection, Viewer};

/// The document every test here opens.
const DOCUMENT: DocumentId = DocumentId(1);

/// A one-page document whose stream is `content`, in Helvetica with `to_unicode` as its
/// `/ToUnicode` where one is given, and whose catalog claims §14.8.1 where `tagged` is true.
fn page(content: &str, to_unicode: Option<&str>, tagged: bool) -> Vec<u8> {
    let claim = if tagged {
        "/MarkInfo << /Marked true >>"
    } else {
        ""
    };
    let (unicode_entry, unicode_object) = to_unicode.map_or_else(
        || (String::new(), String::new()),
        |cmap| {
            (
                "/ToUnicode 6 0 R".to_owned(),
                format!(
                    "6 0 obj\n<< /Length {} >>\nstream\n{cmap}\nendstream\nendobj\n",
                    cmap.len() + 1
                ),
            )
        },
    );
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {claim} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica {unicode_entry} >>\nendobj\n\
         {unicode_object}",
        content.len() + 1,
    );
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    let mut cursor = out.len();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(cursor);
        cursor += object.len();
    }
    out.push_str(&body);
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A viewer that has opened `bytes` and drawn page one, which is when its readback exists.
fn drawn(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let events: Vec<Event> = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .collect();
    let request = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request.clone()),
            _ => None,
        })
        .expect("a render was asked for");
    let raster = CpuRasterizer::new()
        .rasterize(&request.list, request.target)
        .expect("the CPU backend draws this page");
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Raster(raster),
        })
        .for_each(drop);
    viewer
}

/// How many times `needle` is found on the page `viewer` shows.
fn found(viewer: &Viewer, needle: &str) -> usize {
    match viewer.query(Query::Find(needle)) {
        Answer::Found(found) => found.len(),
        _ => 0,
    }
}

/// The page-order text a person gets who selects the whole page and presses copy.
fn copy_all(viewer: &mut Viewer) -> String {
    viewer
        .handle(Command::Select(Selection::All))
        .for_each(drop);
    viewer
        .handle(Command::Copy)
        .find_map(|event| match event {
            Event::Copied { page_order, .. } => Some(page_order),
            _ => None,
        })
        .expect("a page with text selected copies")
}

/// "سلام" shown in display order: one string whose codes name its letters from the left, so the
/// glyphs advance rightwards and the readback holds the word reversed. The search finds it as
/// typed (ADR 1465), and the copy pastes it as typed — the same spelling — rather than as stored.
#[test]
fn a_word_stored_in_display_order_is_copied_as_it_is_found() {
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
                /CMapName /Display-UCS def /CMapType 2 def \
                1 begincodespacerange <00> <FF> endcodespacerange \
                4 beginbfchar <41> <0645> <42> <0627> <43> <0644> <44> <0633> endbfchar \
                endcmap CMapName currentdict /CMap defineresource pop end end";
    let mut viewer = drawn(page(
        "BT /F1 24 Tf 40 200 Td (ABCD) Tj ET",
        Some(cmap),
        false,
    ));
    let typed = "\u{633}\u{644}\u{627}\u{645}";
    assert_eq!(
        found(&viewer, typed),
        1,
        "the search finds the word as typed"
    );
    assert_eq!(copy_all(&mut viewer), typed);
}

/// `trans-` at one line's end and `parency group` on the next, on a page whose document claims
/// nothing: the word is found by its own spelling, and the copy keeps what the page shows. Under
/// §14.8.1's claim the same hyphen is a hard one, and the word is not joined across it; nor is
/// `well-known` on one line ever joined.
#[test]
fn a_word_a_hard_hyphen_divided_at_a_line_end_is_found_on_an_untagged_page() {
    let content = "BT /F1 12 Tf 20 200 Td (trans-) Tj 0 -14 Td (parency group, well-known) Tj ET";
    let mut untagged = drawn(page(content, None, false));
    assert_eq!(found(&untagged, "transparency"), 1);
    assert_eq!(found(&untagged, "transparency group"), 1);
    assert_eq!(found(&untagged, "wellknown"), 0);
    assert_eq!(
        copy_all(&mut untagged),
        "trans-\nparency group, well-known",
        "the copy is the page's text: the division is folded by the search alone"
    );
    let tagged = drawn(page(content, None, true));
    assert_eq!(found(&tagged, "transparency"), 0);
    assert_eq!(found(&tagged, "trans-"), 1);
}

/// A ligature a `/ToUnicode` names as U+FB01, the Alphabetic Presentation Forms character
/// §9.10.2 hands through as stated: the search already reads it as `fi` (ADR 1465), and the copy
/// spells it the same way, so that what is pasted is what another program searches and
/// spell-checks as the word (ADR 9485). The readback itself keeps U+FB01.
#[test]
fn a_latin_ligature_is_copied_as_the_letters_it_is_found_as() {
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
                /CMapName /Ligature-UCS def /CMapType 2 def \
                1 begincodespacerange <00> <FF> endcodespacerange \
                3 beginbfchar <41> <FB01> <42> <006C> <43> <0065> endbfchar \
                endcmap CMapName currentdict /CMap defineresource pop end end";
    let mut viewer = drawn(page(
        "BT /F1 24 Tf 40 200 Td (ABC) Tj ET",
        Some(cmap),
        false,
    ));
    assert_eq!(
        found(&viewer, "file"),
        1,
        "the search finds the word as typed"
    );
    assert_eq!(copy_all(&mut viewer), "file");
}
