//! A document of many pages under one flat page tree, written when `turn_path` counts what finding a
//! page costs.
//!
//! ISO 32000-2 §7.7.3.1's note calls a single node over every page the "simplest structure" a page tree
//! can have, and it is the one in which finding a page can cost what comes before it: a balanced tree is
//! descended in a few steps whatever the lookup does with a node's children. Each page inherits its
//! `/MediaBox` from the node (§7.7.3.4), so the entries a lookup carries down are in it as well.

use std::fmt::Write as _;
use std::path::PathBuf;

/// How many pages it has.
pub(crate) const PAGES: usize = 4_000;

/// Where [`write`] leaves it: Cargo's directory for integration tests' files.
pub(crate) fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("flat-pages.pdf")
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

/// The document's bytes: 1 the catalogue, 2 the page tree, and the pages from 3.
fn document() -> String {
    let last = PAGES.saturating_add(2);
    let mut kids = String::new();
    for page in 3..=last {
        // Writing to a `String` cannot fail, here and below.
        let _ = write!(kids, "{page} 0 R ");
    }
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!(
            "<< /Type /Pages /Count {PAGES} /MediaBox [0 0 612 792] /Resources << >> /Kids [{kids}] >>"
        ),
    ];
    objects.resize(last, "<< /Type /Page /Parent 2 0 R >>".to_owned());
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
    let size = last.saturating_add(1);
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
