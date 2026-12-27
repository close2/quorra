//! A document whose second page can be one whose reading never ends.
//!
//! Shared by the tests of what a window does meanwhile, here and in `viewer-gtk`. Forty levels of
//! forms, each drawing the one below it twice, whose last states a painting operator, are 2^40 readings
//! that keep nothing, so no bound but a person ends them (ADR 4077).

use std::fmt::Write as _;

/// How deep page two's forms nest, each drawing the one below it twice.
const LEVELS: usize = 40;

/// Three pages the window's size: `alpha` on the first, the second without end where `endless` and
/// with a text field on it, `omega` on the third.
pub(crate) fn three_pages(endless: bool) -> Vec<u8> {
    let text = |word: &str| stream("", &format!("BT /T 24 Tf 72 700 Td ({word}) Tj ET"));
    let page = |contents: usize, rest: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {contents} 0 R {rest} >>"
        )
    };
    let font = "/Font << /T 9 0 R >>";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [10 0 R] /DA (/T 12 Tf 0 g) \
         /DR << /Font << /T 9 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 3 /Kids [3 0 R 5 0 R 7 0 R] >>".to_owned(),
        page(4, &format!("/Resources << {font} >>")),
        text("alpha"),
        page(
            6,
            "/Annots [10 0 R] /Resources << /XObject << /F 51 0 R >> >>",
        ),
        stream("", if endless { "/F Do" } else { "0 0 9 9 re f" }),
        page(8, &format!("/Resources << {font} >>")),
        text("omega"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /P 5 0 R /Rect [50 50 250 80] >>"
            .to_owned(),
    ];
    for level in 0..=LEVELS {
        objects.push(if level == 0 {
            stream("/Type /XObject /Subtype /Form /BBox [0 0 600 800]", "f")
        } else {
            let below = level.saturating_add(10);
            stream(
                &format!(
                    "/Type /XObject /Subtype /Form /BBox [0 0 600 800] \
                     /Resources << /XObject << /F {below} 0 R >> >>"
                ),
                "/F Do /F Do",
            )
        });
    }
    let mut out = String::from("%PDF-2.0\n");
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

fn stream(entries: &str, content: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}
