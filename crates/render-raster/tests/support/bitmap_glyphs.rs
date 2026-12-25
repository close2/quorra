//! A page set in a bitmap font, written when `turn_path` counts what showing its glyphs costs.
//!
//! A typesetter without the outlines of a font writes it as ISO 32000-2 §9.6.4's Type 3 font, each
//! glyph description a stencil in an inline image, and a page of text shows a few dozen of them
//! some thousands of times. Three in four of the glyphs here are that. The fourth is a path under
//! `d1`, as a drawing program writes its symbols.

use std::fmt::Write as _;
use std::path::PathBuf;

/// How many glyphs the page shows, one mark each.
pub(crate) const GLYPHS: usize = 4_000;

/// How many different glyphs it shows them of: the letters of the alphabet.
const LETTERS: usize = 26;

/// How many glyphs a line holds.
const COLUMNS: usize = 80;

/// Where [`write`] leaves it: Cargo's directory for integration tests' files.
pub(crate) fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("bitmap-glyphs.pdf")
}

/// Writes the document at [`path`].
///
/// # Panics
///
/// Where the file cannot be written: a gate that cannot build its input stops rather than measuring
/// something else.
pub(crate) fn write() {
    let path = path();
    std::fs::write(&path, document())
        .unwrap_or_else(|error| panic!("{} is writable: {error}", path.display()));
}

/// The document's bytes: the catalogue, the page tree, the page, its content, the font and one
/// description for each letter.
fn document() -> String {
    let letters = || ('a'..='z').take(LETTERS);
    let mut content = String::from("BT /F 6 Tf\n");
    for line in 0..GLYPHS.div_ceil(COLUMNS) {
        let start = line.saturating_mul(COLUMNS);
        let shown: String = letters()
            .cycle()
            .skip(line % LETTERS)
            .take(COLUMNS.min(GLYPHS.saturating_sub(start)))
            .collect();
        // Writing to a `String` cannot fail, here and below.
        let _ = writeln!(
            content,
            "1 0 0 1 36 {} Tm ({shown}) Tj",
            740_usize.saturating_sub(line.saturating_mul(12))
        );
    }
    content.push_str("ET");
    let first_glyph = 6_usize;
    let mut described = String::new();
    let mut named = String::new();
    for (at, letter) in letters().enumerate() {
        let _ = write!(
            described,
            "/{letter} {} 0 R ",
            at.saturating_add(first_glyph)
        );
        let _ = write!(named, "/{letter} ");
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources \
         << /Font << /F 5 0 R >> >> >>"
            .to_owned(),
        stream(&content),
        format!(
            "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 16 16] /FontMatrix [0.0625 0 0 0.0625 0 \
             0] /CharProcs << {described}>> /Encoding << /Type /Encoding /Differences [97 {named}] \
             >> /FirstChar 97 /LastChar 122 /Widths [{}] >>",
            "16 ".repeat(LETTERS)
        ),
    ];
    objects.extend((0..LETTERS).map(|letter| stream(&description(letter))));
    let mut file = String::from("%PDF-2.0\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        let _ = write!(
            file,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        );
    }
    let table = file.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(file, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(file, "{offset:010} 00000 n ");
    }
    let _ = write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    );
    file
}

/// The glyph description of one letter: a stencil of 16 by 16 samples, or for every fourth letter a
/// path.
fn description(letter: usize) -> String {
    if letter % 4 == 3 {
        return format!(
            "16 0 0 0 16 16 d1 2 2 m 14 2 l 14 {top} l 8 14 5 14 2 {top} c h f",
            top = (letter % 8).saturating_add(6)
        );
    }
    let samples: String = (0..32_usize).fold(String::new(), |mut hex, byte| {
        let _ = write!(
            hex,
            "{:02x}",
            byte.saturating_add(letter).wrapping_mul(37) % 256
        );
        hex
    });
    format!(
        "16 0 0 0 16 16 d1\nq 16 0 0 16 0 0 cm\n\
         BI /W 16 /H 16 /IM true /BPC 1 /F /AHx ID {samples}>\nEI Q"
    )
}

/// A stream object holding `data`.
fn stream(data: &str) -> String {
    format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len())
}
