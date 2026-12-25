//! A page that names a colour space before each of its marks, written when `turn_path` counts what
//! reading a named space costs.
//!
//! ISO 32000-2 §8.6.8's `cs` takes the name of a space §7.8.3's resource dictionary defines, so a
//! producer that sets the colour of every object — a drawing program's separations are the standing
//! case — names the same few spaces thousands of times. The four spaces here are one of each family
//! whose definition is read out of the document's objects rather than out of the name: a `Separation`
//! through a sampled tint transform (§8.6.6.4), a `DeviceN` of two colourants through a type 4 one
//! (§8.6.6.5), an `Indexed` table (§8.6.6.3) and a `Lab` space (§8.6.5.4). `ICCBased` is not one of
//! them: ADR 1813's page classes hold it.

use std::fmt::Write as _;
use std::path::PathBuf;

/// How many marks the page paints, each after a `cs` of its own.
pub(crate) const MARKS: usize = 4_000;

/// Each space's name in the page's `/ColorSpace` table and the colour set in it.
const SPACES: [(&str, &str); 4] = [
    ("Ink", "0.75"),
    ("Two", "0.5 0.25"),
    ("Few", "2"),
    ("Cie", "60 10 -20"),
];

/// Where [`write`] leaves it: Cargo's directory for integration tests' files.
pub(crate) fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("named-spaces.pdf")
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

/// The document's bytes: the catalogue, the page tree, the page, its content and the two tint
/// transforms.
fn document() -> String {
    let mut content = String::new();
    for (mark, (name, colour)) in (0..MARKS).zip(SPACES.iter().cycle()) {
        let (column, row) = (mark % 200, mark / 200);
        // Writing to a `String` cannot fail, here and below.
        let _ = writeln!(
            content,
            "/{name} cs {colour} sc {} {} 2 2 re f",
            column.saturating_mul(3),
            row.saturating_mul(3)
        );
    }
    let samples: String = (0..3_072_usize).fold(String::new(), |mut hex, sample| {
        let _ = write!(hex, "{:02x}", sample.wrapping_mul(7) % 256);
        hex
    });
    let program = "{ 2 copy add 2 div }";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources \
         << /ColorSpace << /Ink [/Separation /Ink /DeviceRGB 5 0 R] \
         /Two [/DeviceN [/Warm /Cool] /DeviceRGB 6 0 R] \
         /Few [/Indexed /DeviceRGB 3 <000000ff0000 00ff00 0000ff>] \
         /Cie [/Lab << /WhitePoint [0.9505 1 1.089] >>] >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        format!(
            "<< /FunctionType 0 /Domain [0 1] /Range [0 1 0 1 0 1] /Size [1024] /BitsPerSample 8 \
             /Filter /ASCIIHexDecode /Length {} >>\nstream\n{samples}>\nendstream",
            samples.len().saturating_add(1)
        ),
        format!(
            "<< /FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1 0 1] /Length {} >>\nstream\n\
             {program}\nendstream",
            program.len()
        ),
    ];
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
