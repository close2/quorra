//! An untagged page's text in the order the standard defines for it (`doc/questions/A1193`, ADR
//! 3993): ISO 32000-2 §14.8.2.5.1's page content order, "defined by the sequencing of graphics
//! objects within a page's content stream", or §12.4.3's article order where a thread has beads on
//! the page.
//!
//! Each page draws `Later` near the top first and `Sooner` near the bottom second, so the content
//! stream's order and a top-to-bottom order disagree and the test can tell which one it got.

#![expect(
    clippy::panic,
    reason = "a test asserts; a failed assertion is the point"
)]

use viewer_core::{Answer, Command, DocumentId, DrawnOrder, PageStructure, Query, Tagging, Viewer};

/// The document under test.
const DOCUMENT: DocumentId = DocumentId(1);

/// Assembles a document from object bodies, with object 1 the catalog.
fn assembled(objects: &[String]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
        out.extend_from_slice(body.as_bytes());
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// One page drawing `Later` at the top and then `Sooner` at the bottom, with `catalog_extra` in the
/// catalog, `page_extra` in the page and `more` appended as objects 6 onwards.
fn page(catalog_extra: &str, page_extra: &str, more: &[&str]) -> Vec<u8> {
    let content = "BT /F1 12 Tf 20 170 Td (Later) Tj ET BT /F1 12 Tf 20 20 Td (Sooner) Tj ET";
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>"),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> {page_extra} >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    objects.extend(more.iter().map(|body| (*body).to_owned()));
    assembled(&objects)
}

/// Opens a document and asks for its one page's accessibility answer.
fn answered(bytes: Vec<u8>) -> PageStructure {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Accessibility(mut pages) = viewer.query(Query::AccessibilityTree) else {
        panic!("an open document answers the question");
    };
    assert_eq!(pages.len(), 1, "one page on the screen");
    pages.remove(0)
}

/// The lines' text, trimmed, in the order the answer gives them.
fn spoken(structure: &PageStructure) -> Vec<String> {
    let Some(drawn) = &structure.drawn else {
        panic!("an untagged page that draws text publishes it: {structure:?}");
    };
    drawn
        .lines
        .iter()
        .map(|line| line.text.trim().to_owned())
        .collect()
}

/// §14.8.2.5.1: with no structure and no thread, the text is the content stream's order — `Later`
/// first although it is higher on the page, because nothing here sorts by position.
#[test]
fn an_untagged_page_publishes_its_text_in_page_content_order() {
    let structure = answered(page("", "", &[]));
    assert_eq!(structure.tagging, Tagging::Untagged);
    assert!(structure.nodes.is_empty(), "no element is invented");
    assert_eq!(
        structure.drawn.as_ref().map(|drawn| drawn.order),
        Some(DrawnOrder::PageContent)
    );
    assert_eq!(spoken(&structure), ["Later", "Sooner"]);
}

/// §12.4.3: a thread whose one bead covers the lower line puts that line first, and the line no
/// bead covers follows in page content order rather than being left out.
#[test]
fn an_untagged_page_a_thread_covers_publishes_its_text_in_article_order() {
    let structure = answered(page(
        "/Threads [6 0 R]",
        "/B [7 0 R]",
        &[
            "<< /Type /Thread /F 7 0 R >>",
            "<< /Type /Bead /T 6 0 R /N 7 0 R /V 7 0 R /P 3 0 R /R [0 0 200 60] >>",
        ],
    ));
    assert_eq!(
        structure.drawn.as_ref().map(|drawn| drawn.order),
        Some(DrawnOrder::ArticleThreads)
    );
    assert_eq!(spoken(&structure), ["Sooner", "Later"]);
}

/// A tagged document's page its structure does not reach publishes its text in the order the page
/// draws it, as an untagged page's does (`doc/questions/A1675`, extending A1193): the document
/// states a structure, but none of it is this page's, so there is no author's order for a second
/// order to stand beside.
#[test]
fn a_tagged_documents_unreached_page_publishes_its_text_in_page_content_order() {
    for (catalog, marked) in [
        ("/StructTreeRoot 6 0 R /MarkInfo << /Marked true >>", true),
        ("/StructTreeRoot 6 0 R", false),
    ] {
        let structure = answered(page(catalog, "", &["<< /Type /StructTreeRoot >>"]));
        assert_eq!(structure.tagging, Tagging::Unreached { marked });
        assert!(structure.nodes.is_empty(), "no element is invented");
        assert_eq!(
            structure.drawn.as_ref().map(|drawn| drawn.order),
            Some(DrawnOrder::PageContent)
        );
        assert_eq!(spoken(&structure), ["Later", "Sooner"]);
    }
}

/// Vertical writing is one line down the page and not a line for every character: ISO 32000-2
/// §9.7.4.3's writing mode 1, whose glyphs each stand below the one before (ADR 9764). The document
/// sets two runs in an embedded font.
#[test]
fn vertical_writing_is_read_as_the_lines_it_is_set_in() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs/vertical.pdf");
    let Ok(bytes) = std::fs::read(path) else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    assert_eq!(spoken(&answered(bytes)), ["あいうえお", "日本語"]);
}
