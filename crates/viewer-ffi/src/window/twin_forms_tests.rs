//! Two copies of one form in a `quorra_window`: the fields and their widgets are the same names
//! and the same objects, and what a person typed into one copy stays out of the other (ISO
//! 32000-2 §12.7.4.2's name is its document's; ADR 9603).

use std::fmt::Write as _;
use std::path::PathBuf;

use viewer_core::{Answer, Query};

use super::{OwedKind, Window};

/// A one-page form whose one field is a text field with Table 231 bit 21, `FileSelect`, set.
fn form() -> String {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx /T (upload) /Ff 1048576 \
         /Rect [20 300 220 330] >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf
}

/// Whether the window owes its caller a rebuild of the controls.
fn controls_owed(window: &mut Window) -> bool {
    let owed = window.take_owed();
    (0..owed.len()).any(|index| owed.kind(index) == Some(OwedKind::Controls))
}

/// What the field holds.
fn value(window: &Window) -> Option<String> {
    let Answer::Fields(fields) = window.state.viewer.query(Query::Fields) else {
        panic!("the window answers its fields");
    };
    fields
        .into_iter()
        .find(|field| field.name.qualified == "upload")
        .and_then(|field| field.value)
        .map(|value| value.text)
        .filter(|text| !text.is_empty())
}

#[test]
fn a_second_copy_of_a_form_is_told_as_controls_of_its_own_and_takes_no_typed_path() {
    let directory: PathBuf =
        std::env::temp_dir().join(format!("quorra-ffi-two-forms-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let (first, second) = (directory.join("first.pdf"), directory.join("second.pdf"));
    let chosen = directory.join("chosen.txt");
    std::fs::write(&first, form()).expect("the first form is written");
    std::fs::write(&second, form()).expect("the second form is written");
    std::fs::write(&chosen, "typed").expect("the chosen file is written");
    let mut window =
        Window::open(&first, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let _ = window.take_owed();
    window
        .set_field_text("upload", chosen.to_string_lossy().into_owned())
        .expect("the first form's field");

    let _ = window.take_owed();
    window.open_beside(&second);
    assert!(controls_owed(&mut window), "other controls, however alike");
    window
        .commit_field("upload")
        .expect("the second form's field");
    assert_eq!(value(&window), None, "nothing was typed into this one");

    window.choose_document(0).expect("the first tab");
    assert!(controls_owed(&mut window), "and the first's again");
    window
        .commit_field("upload")
        .expect("the first form's field");
    assert_eq!(value(&window), Some(chosen.to_string_lossy().into_owned()));
    let _ = std::fs::remove_dir_all(&directory);
}
