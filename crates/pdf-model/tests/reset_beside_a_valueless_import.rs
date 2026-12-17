//! A reset of one field beside an import that states no value for its sibling, saved and read
//! back from the saved file.
//!
//! §12.7.4.1 makes a nonterminal field's `/V` the value of every terminal field below it that
//! states none, and §12.7.6.3 resets only "selected interactive form fields". A reset of one kid
//! removes the parent's `/V`, so the sibling the action did not select is given that value on
//! itself. An FDF field naming the sibling with no `/V` replaces only the entries it states
//! (§12.7.8.3.2; ADR 3965), so it writes no value there, and the sibling must still be given the
//! inherited one (ADR 8181).

#![expect(
    clippy::expect_used,
    reason = "a failing assertion is the purpose of this integration test"
)]

use std::fmt::Write as _;

use pdf_model::action::{Action, ResetForm, ResetTarget};
use pdf_model::forms_data::FormsData;
use pdf_model::view::ViewState;
use pdf_syntax::{Document, FileBytes, ObjectId};

/// A classic-xref file whose objects are `objects`, numbered from 1.
fn assemble(header: &str, objects: &[&str]) -> Vec<u8> {
    let mut out = format!("{header}\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = writeln!(out, "{} 0 obj\n{body}\nendobj", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}\n0000000000 65535 f ");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn open(bytes: Vec<u8>) -> Document {
    let document = Document::open(FileBytes::from(bytes)).expect("the file parses");
    assert!(!document.was_recovered(), "the cross references are exact");
    document
}

/// A nonterminal field `p` holding `/V (x)` over two terminal text fields `a` and `b`, objects 5
/// and 6, neither stating `/V` or `/DV`.
fn inherited() -> Document {
    open(assemble(
        "%PDF-1.7",
        &[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
             /DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 240 100] /Resources << >> \
             /Annots [5 0 R 6 0 R] >>",
            "<< /T (p) /FT /Tx /V (x) /Kids [5 0 R 6 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /T (a) /F 4 /Rect [10 60 210 80] >>",
            "<< /Type /Annot /Subtype /Widget /Parent 4 0 R /T (b) /F 4 /Rect [10 20 210 40] >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        ],
    ))
}

/// An FDF file naming `p.b` with Table 249's `/Ff` and no `/V`.
fn flags_only() -> FormsData {
    let fdf = open(assemble(
        "%FDF-1.2",
        &["<< /FDF << /Fields [<< /T (p) /Kids [<< /T (b) /Ff 1 >>] >>] >> >>"],
    ));
    FormsData::read(&fdf).expect("an FDF file")
}

#[test]
fn a_sibling_an_import_gave_no_value_keeps_its_inherited_value_on_save() {
    let document = inherited();
    let mut view = ViewState::of(&document);
    view.perform(
        &document,
        &Action::ResetForm(ResetForm {
            fields: Some(vec![ResetTarget::Field(ObjectId::new(5, 0))]),
            exclude: false,
        }),
    );
    view.import(&document, &flags_only());
    let shown = |view: &ViewState, document: &Document, name: &str| {
        view.field_value(document, name)
            .map_or_default(|value| value.text)
    };
    assert_eq!(
        shown(&view, &document, "p.b"),
        "x",
        "the view shows b's inherited value: the import stated none (ADR 3965)"
    );
    let saved = view.save(&document).expect("the edits are saved").bytes;
    let reopened = open(saved);
    let reopened_view = ViewState::of(&reopened);
    assert_eq!(
        shown(&reopened_view, &reopened, "p.a"),
        "",
        "§12.7.6.3: the reset field has no default, so its value is removed"
    );
    assert_eq!(
        shown(&reopened_view, &reopened, "p.b"),
        "x",
        "§12.7.4.1: the sibling keeps the value it inherited, as the view showed it"
    );
}
