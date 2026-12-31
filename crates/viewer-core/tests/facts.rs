//! What a window has to say of a document in one line, as facts (ADR 11213): each found in a file that
//! states it, foreseen from what opening the file read, and absent from a plain document.
#![expect(
    clippy::expect_used,
    reason = "test code: a document that did not open is a failure"
)]

use std::fmt::Write as _;

use viewer_core::{Command, Damage, DocumentId, Facts, Outcome, Viewer};

const DOCUMENT: DocumentId = DocumentId(1);
const PAGES: &str = "<< /Type /Pages /Kids [3 0 R] /Count 1 >>";
const PAGE: &str = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>";

/// A file of `objects`, numbered from 1, whose first is the catalog.
fn written(objects: &[&str]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let (xref, size) = (out.len(), objects.len().saturating_add(1));
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Whether something was foreseen of `bytes`, and what there is.
fn known(bytes: Vec<u8>) -> (bool, Facts) {
    let mut viewer = Viewer::new(100, 100, 1.0);
    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .count();
    let facts = viewer.facts(DOCUMENT).expect("the document is open");
    (viewer.may_have_something_to_say(DOCUMENT), facts)
}

/// A document whose form holds the one field `field`.
fn with_field(field: &str) -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        PAGES,
        PAGE,
        field,
    ])
}

#[test]
fn a_plain_document_has_nothing_to_say_and_nothing_is_foreseen() {
    let (foreseen, facts) = known(written(&["<< /Type /Catalog /Pages 2 0 R >>", PAGES, PAGE]));
    assert!(!foreseen);
    assert_eq!(facts.damage, Damage::None);
    assert!(!facts.to_fill_in && !facts.asks_for_more && !facts.builds_its_own_pages);
    assert!(facts.withheld.is_empty() && facts.files_inside == 0);
    assert_eq!(
        facts.signatures, None,
        "whether it is signed is not known before the report is made"
    );
}

/// Annex C.4's rebuild: the byte offset after `startxref` leads nowhere.
#[test]
fn a_file_read_by_scanning_is_mended() {
    let mut bytes = written(&["<< /Type /Catalog /Pages 2 0 R >>", PAGES, PAGE]);
    let at = bytes
        .windows(9)
        .rposition(|window| window == b"startxref")
        .expect("the file has one");
    bytes.truncate(at);
    bytes.extend_from_slice(b"startxref\n999999\n%%EOF\n");
    let (foreseen, facts) = known(bytes);
    assert!(foreseen);
    assert_eq!(facts.damage, Damage::Mended);
}

/// Table 227's `ReadOnly` and Table 229's `Pushbutton` leave a person nothing to fill in, and `/FT` is
/// inherited (Table 226).
#[test]
fn a_form_is_to_be_filled_in_where_a_field_takes_an_entry() {
    let to_fill = |field| known(with_field(field)).1.to_fill_in;
    assert!(to_fill("<< /FT /Tx /T (name) >>"));
    assert!(to_fill("<< /FT /Tx /T (group) /Kids [<< /T (name) >>] >>"));
    assert!(to_fill("<< /FT /Btn /T (tick) >>"));
    assert!(!to_fill("<< /FT /Tx /T (name) /Ff 1 >>"));
    assert!(!to_fill("<< /FT /Btn /T (push) /Ff 65536 >>"));
    assert!(!to_fill("<< /FT /Sig /T (signature) >>"));
    assert!(known(with_field("<< /FT /Tx /T (name) >>")).0, "foreseen");
}

/// A field that is its own child ends.
#[test]
fn a_ring_of_fields_ends() {
    assert!(
        !known(with_field("<< /FT /Tx /T (ring) /Kids [4 0 R] >>"))
            .1
            .to_fill_in
    );
}

/// The report of the signatures tells how each stands, once the window asked for it.
#[test]
fn a_signature_stands_once_the_report_is_made() {
    let mut viewer = Viewer::new(100, 100, 1.0);
    let bytes: &[u8] = include_bytes!("fixtures/current_crl_report/current.pdf");
    let _ = viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        })
        .count();
    assert!(
        viewer.holds_a_signature(DOCUMENT),
        "known before any signature is checked"
    );
    let _ = viewer.handle(Command::Report).count();
    let signed = viewer
        .facts(DOCUMENT)
        .and_then(|facts| facts.signatures)
        .expect("the report is made");
    assert_eq!(signed.len(), 1, "{signed:?}");
    assert_ne!(signed[0].outcome(), Outcome::DoNotRely, "{signed:?}");
}
