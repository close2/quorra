//! No window says a reader's `warn` level's sentence where a document can hide it.
//!
//! `CLAUDE.md`'s `warn` level lets an act go ahead and tells the reader so. A window's `say` puts
//! a sentence on the status line, which Table 147's `/HideWindowUI` and full screen hide; its
//! `tell`, `warn` and `speak` put the line back first (ADR 3981). Review 2388 finding Y19 found
//! six places where a warning still went through `say` — each written before or beside the
//! decision that made `tell` the rule — so a document could turn the reader's `warn` into `off`.
//!
//! **The type is the first guard** (ADR 4062): a level's warning is a `viewer_host::Warning` and a
//! sentence built around one a `viewer_host::Said`, and neither is a `&str`. **This sweep is the
//! second**: it reads every arm a window matches on a value that can carry a warning, and fails
//! where the arm's body calls `say` — the shape every one of the six had.
//!
//! **The population is derived rather than written down** (trap 25): every source file of every
//! crate that names `NativeWindow`, which is the shared window and each toolkit's. A host added
//! later joins the sweep by existing. The terminal hosts of `viewer-ui` are not windows of this
//! kind — they print every sentence to the terminal, which no document can hide, and say so when
//! a document asks (`report_unobeyable_chrome`) — and name no `NativeWindow`.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a source tree that cannot be read must fail loudly rather than pass by \
              doing nothing, naming the path it could not read"
)]

use std::path::{Path, PathBuf};

/// The patterns whose bindings can carry a warning: the four policies' `warn` answers, a launched
/// document's hand-over, and a server's answer, whose note carries the submission's warning.
const CARRIERS: [&str; 8] = [
    "Sending::Warn",
    "Unpacking::Warn",
    "Remote::Supply",
    "Handing::Hand",
    "Launched::Hand",
    "Reply::Import",
    "Reply::Document",
    "Reply::Say",
];

/// Every `.rs` file under `directory` that is not a test's.
///
/// A directory or a file that cannot be read fails the test rather than leaving the walk: a
/// source the walk dropped is a carrier nobody judged, and the pass would say it was (ADR 8117).
fn sources(directory: &Path, into: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("{} cannot be listed: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("an entry of {}: {error}", directory.display()))
            .path();
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let rust = path
            .extension()
            .is_some_and(|kind| kind.eq_ignore_ascii_case("rs"));
        let directory_here = std::fs::metadata(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
            .is_dir();
        if directory_here {
            if name != "tests" {
                sources(&path, into);
            }
        } else if rust && name != "tests.rs" && !name.ends_with("_tests.rs") {
            into.push(path);
        }
    }
}

/// Every source file of every crate whose sources name `NativeWindow`.
fn window_sources() -> Vec<PathBuf> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("this crate sits in crates/")
        .to_owned();
    let mut windows = Vec::new();
    for entry in std::fs::read_dir(&crates).expect("the workspace has a crates/ directory") {
        let entry = entry.unwrap_or_else(|error| panic!("an entry of crates/: {error}"));
        let kind = entry
            .file_type()
            .unwrap_or_else(|error| panic!("{}: {error}", entry.path().display()));
        // A file beside the crates is not one; every directory is, and has a `src`.
        if !kind.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        sources(&entry.path().join("src"), &mut files);
        let names_it = files.iter().any(|file| {
            std::fs::read_to_string(file)
                .unwrap_or_else(|error| panic!("{} cannot be read: {error}", file.display()))
                .contains("NativeWindow")
        });
        if names_it {
            windows.extend(files);
        }
    }
    windows
}

/// The byte after the bracket that closes the one at `open`, skipping string literals.
fn closing(text: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut quoted = false;
    let mut index = open;
    while let Some(&byte) = text.get(index) {
        if quoted {
            match byte {
                b'\\' => index = index.saturating_add(1),
                b'"' => quoted = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'(' | b'{' | b'[' => depth = depth.saturating_add(1),
                b')' | b'}' | b']' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(index.saturating_add(1));
                    }
                }
                _ => {}
            }
        }
        index = index.saturating_add(1);
    }
    None
}

/// The body of the match arm whose pattern ends at `from`, where the pattern is one: the text
/// after its `=>`, a block whole or an expression up to the comma that ends it.
fn arm_body(text: &[u8], from: usize) -> Option<&[u8]> {
    // A pattern is followed, within its own arm head, by `=>`: past a guard, an or-pattern's other
    // patterns and the brackets that enclose it, and never past a `let`'s `=`.
    let mut index = from;
    loop {
        let byte = *text.get(index)?;
        let next = text.get(index.saturating_add(1)).copied();
        let before = index.checked_sub(1).and_then(|at| text.get(at)).copied();
        match byte {
            b'=' if next == Some(b'>') => break,
            b'=' if next == Some(b'=') => index = index.saturating_add(1),
            b'=' if !matches!(before, Some(b'!' | b'<' | b'>' | b'=')) => return None,
            // A construction, not a pattern: a value ends at a `,` between arms, or at the `}`
            // closing the block it is the last expression of.
            b';' | b',' | b'}' => return None,
            b'"' => {
                index = index.saturating_add(1);
                while let Some(&inside) = text.get(index) {
                    match inside {
                        b'\\' => index = index.saturating_add(1),
                        b'"' => break,
                        _ => {}
                    }
                    index = index.saturating_add(1);
                }
            }
            b'(' | b'{' | b'[' => index = closing(text, index)?.saturating_sub(1),
            _ => {}
        }
        index = index.saturating_add(1);
    }
    let mut start = index.saturating_add(2);
    while text.get(start).is_some_and(u8::is_ascii_whitespace) {
        start = start.saturating_add(1);
    }
    if text.get(start) == Some(&b'{') {
        return text.get(start..closing(text, start)?);
    }
    let mut depth = 0_usize;
    let mut quoted = false;
    let mut index = start;
    while let Some(&byte) = text.get(index) {
        if quoted {
            match byte {
                b'\\' => index = index.saturating_add(1),
                b'"' => quoted = false,
                _ => {}
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'(' | b'{' | b'[' => depth = depth.saturating_add(1),
                b')' | b'}' | b']' | b',' if depth == 0 => break,
                b')' | b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        index = index.saturating_add(1);
    }
    text.get(start..index)
}

/// Each arm of `text` that matches a [`CARRIERS`] pattern and calls `say`, as its line.
fn says_a_carrier(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    for carrier in CARRIERS {
        for (at, _) in text.match_indices(carrier) {
            // The pattern's own brackets close before its arm head is read.
            let mut after = at.saturating_add(carrier.len());
            if bytes.get(after).is_some_and(u8::is_ascii_alphanumeric) {
                continue;
            }
            while bytes.get(after) == Some(&b' ') {
                after = after.saturating_add(1);
            }
            let end = if matches!(bytes.get(after), Some(b'(' | b'{')) {
                closing(bytes, after)
            } else {
                Some(after)
            };
            let Some(body) = end.and_then(|end| arm_body(bytes, end)) else {
                continue;
            };
            if body.windows(5).any(|window| window == b".say(") {
                found.push(text.get(..at).map_or(0, |before| before.lines().count()));
            }
        }
    }
    found
}

/// No window's arm on a warning's carrier says it.
///
/// Calibrated against the tree review 2388 read: there it names `native_window/requests.rs`'s
/// `Unpacking::Warn` and `Remote::Supply` arms and `native_window.rs`'s three `Reply` arms (trap
/// 13).
#[test]
fn no_window_says_a_warning_where_a_document_can_hide_it() {
    let files = window_sources();
    assert!(
        files.iter().any(|file| file.ends_with("native_window.rs")),
        "the shared window is among the sources read"
    );
    let mut said = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("a source file reads");
        for line in says_a_carrier(&text) {
            said.push(format!("{}:{line}", file.display()));
        }
    }
    assert!(
        said.is_empty(),
        "these arms say a sentence that can carry a reader's warning through `say`, which a \
         document's /HideWindowUI hides; use `warn` or `speak` (ADR 4062): {said:#?}"
    );
}

/// The sweep reads an arm the way a window writes one: a block, an expression, a guard, an
/// or-pattern and a pattern inside `Some`, each found, and a construction never taken for an arm.
#[test]
fn the_sweep_finds_the_arm_shapes_a_window_writes() {
    let block = "match x { crate::Unpacking::Warn(note) => {\n window.say(&note);\n } }";
    assert_eq!(says_a_carrier(block), vec![1]);
    let expression = "match r { crate::submit::Reply::Say(note) => self.say(&note), }";
    assert_eq!(says_a_carrier(expression), vec![1]);
    let inside = "match l { Some(crate::Launched::Hand { warning }) => self.say(\"x\"), }";
    assert_eq!(says_a_carrier(inside), vec![1]);
    let either = "match r { Reply::Say(n) | Reply::Import { note: n, .. } => self.say(&n), }";
    assert_eq!(says_a_carrier(either).len(), 2);
    let guarded = "match r { Reply::Say(n) if n.warns() => self.say(&n), }";
    assert_eq!(says_a_carrier(guarded), vec![1]);
    let told = "match x { crate::Unpacking::Warn(note) => window.warn(&note), }";
    assert_eq!(says_a_carrier(told), Vec::<usize>::new());
    let built = "return Reply::Say(note);\n self.say(\"after\");";
    assert_eq!(says_a_carrier(built), Vec::<usize>::new());
    let valued = "match a { Err(e) => Reply::Say(e), Ok(o) => { self.say(&o); } }";
    assert_eq!(says_a_carrier(valued), Vec::<usize>::new());
    let last = "match a { Err(e) => { Reply::Say(e) }\n Ok(o) => self.say(&o), }";
    assert_eq!(says_a_carrier(last), Vec::<usize>::new());
    let bound = "let Reply::Say(note) = reply else { self.say(\"no\"); return; };";
    assert_eq!(says_a_carrier(bound), Vec::<usize>::new());
}
