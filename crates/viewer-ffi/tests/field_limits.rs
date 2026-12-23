//! ISO 32000-2 Table 232's `/MaxLen` as a C caller reads it: a limit of zero is a limit, and is told
//! from a field that states none (ADRs 2816, 9753).

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that does not build is a test that cannot run, said loudly"
)]

use std::fmt::Write as _;

use viewer_core::{Answer, Command, DocumentId, Query, Viewer};
use viewer_ffi::form::{FLAG_COMB, FLAG_MAX_LEN, Form};

/// A page of four text fields: `/MaxLen 0`, none, `/MaxLen 4`, and a comb of 50 000 000 positions.
fn a_form() -> Vec<u8> {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R 7 0 R] \
         /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 8 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] \
         /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>"
            .to_owned(),
    ];
    for (place, stated) in [
        "/T (zero) /MaxLen 0",
        "/T (none)",
        "/T (four) /MaxLen 4",
        "/T (comb) /MaxLen 50000000 /Ff 16777216",
    ]
    .iter()
    .enumerate()
    {
        let bottom = 350_usize.saturating_sub(place.saturating_mul(50));
        let top = bottom.saturating_add(30);
        objects.push(format!(
            "<< /Type /Annot /Subtype /Widget /P 3 0 R /FT /Tx {stated} \
             /Rect [20 {bottom} 220 {top}] >>"
        ));
    }
    objects.push(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    );

    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    let size = objects.len().saturating_add(1);
    write!(pdf, "xref\n0 {size}\n0000000000 65535 f \n").expect("write");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    pdf.into_bytes()
}

/// Table 232: "The maximum length of the field's text, in characters." The entry is optional, and
/// zero characters is a length.
#[test]
fn a_limit_of_no_characters_is_told_from_no_limit() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: a_form().into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the page has fields");
    };
    let form = Form::of(&fields);
    let read = |field: usize| {
        let (_, flags) = form.control(field).expect("a field");
        let (max_len, cells) = form.limits(field).expect("a field");
        (flags & FLAG_MAX_LEN != 0, max_len, cells)
    };
    assert_eq!(read(0), (true, 0, 0), "/MaxLen 0");
    assert_eq!(read(1), (false, 0, 0), "none stated");
    assert_eq!(read(2), (true, 4, 0), "/MaxLen 4");
    // The file's own number, which the caller bounds what it allocates against.
    assert_eq!(read(3), (true, 50_000_000, 50_000_000));
    let (_, flags) = form.control(3).expect("a field");
    assert!(flags & FLAG_COMB != 0);
}
