//! What a census of the reader crates reads: which crates, which of their files, and which lines of
//! a file (ADR 9785).
//!
//! `repair_census` and `reservation_census` ask different questions of the same population, and each
//! held a copy of what the population is. The copies parted: one learnt to read on past a test
//! helper near the top of a file (ADR 6399) and the other went on stopping there, so most of the four
//! largest readers was outside it while its comment said the two read the same. One statement of it
//! cannot part from itself.
//!
//! Included by `#[path]` from `tools/conformance/tests/repair_census.rs` and
//! `reservation_census.rs`.

#![expect(
    clippy::panic,
    reason = "test code: a census that cannot read the tree it counts has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// The crates that read a file's bytes or what they state: `pdf-colour` reads shadings, functions,
/// profiles and colour spaces from the document itself (ADR 6397), and `xfa-form` holds the XFA
/// packets' readers (ADR 4277).
pub(crate) const CENSUSED: [&str; 5] = [
    "pdf-syntax",
    "pdf-model",
    "pdf-font",
    "pdf-colour",
    "xfa-form",
];

/// The writers, by path under `crates/`: ADR 3505's and review 2194's list, the code that emits a
/// file rather than reading one.
const WRITERS: [&str; 7] = [
    "pdf-syntax/src/serialize.rs",
    "pdf-syntax/src/write.rs",
    "pdf-syntax/src/linearize.rs",
    "pdf-font/src/embed.rs",
    "pdf-font/src/embed/",
    "pdf-font/src/embedding.rs",
    "pdf-model/src/view/writing.rs",
];

/// Whether `relative` (under `crates/`) is test code or a writer.
pub(crate) fn outside_the_population(relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    WRITERS.iter().any(|writer| relative.starts_with(writer))
        || relative.contains("/tests/")
        || name.ends_with("_tests.rs")
        || name.ends_with("_audit.rs")
        || name == "tests.rs"
        || name == "fixture.rs"
}

/// Every `.rs` file under `directory`, recursively, in path order.
pub(crate) fn sources(directory: &Path, into: &mut Vec<PathBuf>) {
    let listing = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{} cannot be listed: {error}", directory.display()));
    for item in listing {
        let path = item
            .unwrap_or_else(|error| panic!("{} cannot be listed: {error}", directory.display()))
            .path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            into.push(path);
        }
    }
}

/// The file's lines, each top-level `#[cfg(test)]` item blanked to its end — a test module, a
/// `mod name;` declaration, a helper — so that the code after one is read, and each line keeps its
/// number in the file (ADR 6399).
///
/// An item ends on its first line where that line ends it, else at the first later line that
/// begins in column 0 with `}`, `]` or `)` and ends in `}` or `;`: the end `rustfmt` gives every
/// top-level item, where an inner block's end is indented. A line of a test item's multi-line
/// string with that shape would end the blanking early, and the test code after it would be read
/// as code — a site there fails the census by name, so the error is loud, never a hidden site.
pub(crate) fn code_lines(source: &str) -> Vec<&str> {
    let mut kept = Vec::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if line != "#[cfg(test)]" {
            kept.push(line);
            continue;
        }
        kept.push("");
        let mut in_header = true;
        for line in lines.by_ref() {
            kept.push("");
            let code = line
                .split_once("//")
                .map_or(line, |(code, _)| code)
                .trim_end();
            if in_header {
                let trimmed = line.trim_start();
                if trimmed.is_empty() || trimmed.starts_with("#[") || trimmed.starts_with("//") {
                    continue;
                }
                in_header = false;
                let ends_here = code.ends_with(';')
                    || (code.contains('{')
                        && code.matches('{').count() == code.matches('}').count());
                if ends_here {
                    break;
                }
            } else if line.starts_with(['}', ']', ')'])
                && (code.ends_with('}') || code.ends_with(';'))
            {
                break;
            }
        }
    }
    kept
}
