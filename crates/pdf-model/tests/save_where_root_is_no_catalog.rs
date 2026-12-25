//! A save writes no interactive form into an object that is not the document's catalog
//! (ISO 32000-2 §7.7.2's Table 29, ADR 10115).
//!
//! `issue9418.pdf`'s newest trailer names as `/Root` the document information dictionary, so its
//! page is found by scanning (ADR 1533). Were that dictionary restated with
//! an `/AcroForm`, poppler, which rebuilds the file and reads its page, would take the restated
//! object for the catalog and find no page at all.

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::view::ViewState;
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Object};

/// One page under a catalog, object 2, with an information dictionary as object 1, and a trailer
/// whose `/Root` is object `root`.
fn file_whose_root_is(root: u32) -> Vec<u8> {
    let objects = [
        "<< /Creator (a program) /CreationDate (D:20180130101459Z) >>",
        "<< /Type /Catalog /Pages 3 0 R >>",
        "<< /Type /Pages /Kids [4 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 3 0 R /MediaBox [0 0 200 100] >>",
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let xref_at = out.len();
    out.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 5 /Root {root} 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The file of [`file_whose_root_is`] with a free text saved into its page: what the update
/// appended, and the saved file's objects `root` and the page. `None` where a step fails.
fn saved_with_a_free_text(root: u32) -> Option<(String, Object, Object)> {
    let source = file_whose_root_is(root);
    let document = Document::open(source.clone()).ok()?;
    let page = Pages::new(&document).get(0)?.id?;
    let mut view = ViewState::of(&document);
    view.add_free_text(
        &document,
        page,
        [10.0, 10.0, 90.0, 50.0],
        "a note",
        [0.0; 3],
    )?;
    let written = view.save(&document).ok()?.bytes;
    let appended = String::from_utf8_lossy(written.get(source.len()..)?).into_owned();
    let saved = Document::open(written).ok()?;
    let object = |number| {
        saved.get(ObjectId {
            number,
            generation: 0,
        })
    };
    Some((appended, object(root), object(page.number)))
}

#[test]
fn an_information_dictionary_the_trailer_calls_root_is_not_given_a_form() {
    let (appended, root, page) = saved_with_a_free_text(1).unwrap();
    assert!(
        !appended.lines().any(|line| line == "1 0 obj"),
        "object 1 is not restated: {appended}"
    );
    assert!(root.as_dict().unwrap().get("AcroForm").is_none());
    let annotations = page.as_dict().unwrap().get("Annots").cloned();
    assert_eq!(
        annotations.unwrap().as_array().unwrap().len(),
        1,
        "the note is saved all the same"
    );
}

/// The control: a catalog is given the form whose `/DR` the note's `/DA` is matched against.
#[test]
fn a_catalog_is_given_the_form_the_note_needs() {
    let (appended, root, _) = saved_with_a_free_text(2).unwrap();
    assert!(appended.lines().any(|line| line == "2 0 obj"), "{appended}");
    assert!(root.as_dict().unwrap().get("AcroForm").is_some());
}
