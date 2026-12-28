//! A document whose second and third pages can be ones whose reading takes long, or never ends.
//!
//! Shared by the tests of what a window does meanwhile, here and in `viewer-gtk`. Forty levels of
//! forms, each drawing the one below it twice, whose last states a painting operator, are 2^40 readings
//! that keep nothing, so no bound but a person ends them (ADR 4077).

use std::fmt::Write as _;

/// How deep page two's forms nest, each drawing the one below it twice.
const LEVELS: usize = 40;

/// How deep the forms of a page nest that takes long: 2^17 readings, some tenths of a second and more, and an end.
const LONG: usize = 17;

/// How long a page takes to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    /// As long as a word does.
    NoTime,
    /// Many times what an answer waits for.
    Long,
    /// It never ends.
    ForEver,
}

impl Takes {
    /// The operators that take it, over the form `/F`.
    const fn drawn(self) -> &'static str {
        match self {
            Self::NoTime => "",
            Self::Long | Self::ForEver => "/F Do",
        }
    }

    /// The `/XObject` resource those operators name.
    fn form(self) -> String {
        let level = match self {
            Self::NoTime => return String::new(),
            Self::Long => LONG,
            Self::ForEver => LEVELS,
        };
        format!("/XObject << /F {} 0 R >>", level.saturating_add(11))
    }
}

/// [`pages_taking`], the second page without end where `endless`.
pub(crate) fn three_pages(endless: bool) -> Vec<u8> {
    let second = if endless {
        Takes::ForEver
    } else {
        Takes::NoTime
    };
    pages_taking(second, Takes::NoTime)
}

/// Three pages the window's size: `alpha` on the first; the second taking `second`, with `beta` and a
/// text field on it; the third taking `third`, with `omega`.
pub(crate) fn pages_taking(second: Takes, third: Takes) -> Vec<u8> {
    let text_after = |before: &str, word: &str| {
        stream(
            "",
            &format!("{before} BT /T 24 Tf 72 700 Td ({word}) Tj ET"),
        )
    };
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
        text_after("", "alpha"),
        page(
            6,
            &format!("/Annots [10 0 R] /Resources << {font} {} >>", second.form()),
        ),
        text_after(second.drawn(), "beta"),
        page(8, &format!("/Resources << {font} {} >>", third.form())),
        text_after(third.drawn(), "omega"),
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
