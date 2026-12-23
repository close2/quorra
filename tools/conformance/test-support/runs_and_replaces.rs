//! Two files of which the first asks to run its script and puts the second in its own tab, for the
//! window tests of ADR 9837: a yes that was given to the first may not run the second's scripts.
//!
//! ISO 32000-2 §12.6.2's `/Next` makes both one open action, and §12.6.4.3's Table 203 with
//! `/NewWindow` false puts `b.pdf` in place of the file that names it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// What the first file's script reads, as the question about it quotes it.
pub(super) const FIRST: &str = "var first = 1;";
/// What the second file's script reads.
pub(super) const SECOND: &str = "var second = 2;";

/// The two files in `directory`, made empty first; the path of the first.
pub(super) fn written(directory: &Path) -> PathBuf {
    // A directory left by an earlier run is the one thing to clear; its absence is the usual case.
    let _ = std::fs::remove_dir_all(directory);
    std::fs::create_dir_all(directory).expect("a temporary directory");
    let first = directory.join("a.pdf");
    let goes = "/Next << /S /GoToR /F (b.pdf) /D [0 /Fit] /NewWindow false >>";
    std::fs::write(&first, file(FIRST, goes)).expect("the first file is written");
    std::fs::write(directory.join("b.pdf"), file(SECOND, "")).expect("the second file is written");
    first
}

/// One empty page, opened with `script` and `next` after it.
fn file(script: &str, next: &str) -> String {
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /JavaScript /JS ({script}) {next} >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(objects) {
        offsets.push(out.len());
        let _ = write!(out, "{number} 0 obj\n{object}\nendobj\n");
    }
    let xref = out.len();
    out.push_str("xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out
}
