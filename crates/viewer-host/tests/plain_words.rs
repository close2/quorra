//! **Every sentence this program can put in a window is in a reader's words** (ADR 11304).
//!
//! What a window shows goes through [`viewer_host::plain::plain`], which leaves out the sources a
//! sentence states in brackets and puts a stand-in where a sentence has no plain words of its own.
//! So no clause, no table and no key can reach a window, and this gate holds the other half: that
//! the stand-in is not what a reader gets. It reads every string in the source of the crates that
//! make windows, as those crates write them, and fails on one whose words, its sources left out,
//! still name a clause, a table or a key of the format.
//!
//! A string no window shows is left out by name: a file of [`NO_WINDOW`], a statement of [`TRACES`],
//! or a block under a comment that begins with [`MARKER`] and says where its words stand.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    reason = "test code: places in this tree's own source, and a file that cannot be read fails loudly"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer};
use viewer_host::menu::{ENTRIES, Heading, Task};
use viewer_host::message_line::about;
use viewer_host::plain::{EXACT_WORDS_ELSEWHERE, plain};
use viewer_host::{Restrictions, print_route};

/// The crates whose strings a window can show.
const CRATES: &[&str] = &[
    "viewer-accessibility",
    "viewer-confined",
    "viewer-core",
    "viewer-device",
    "viewer-ffi",
    "viewer-gtk",
    "viewer-host",
    "viewer-qt",
    "viewer-ui",
];

/// Files whose strings are never a window's, each with where they go.
const NO_WINDOW: &[(&str, &str)] = &[
    (
        "viewer-confined/src/protocol",
        "what one process tells another it got wrong",
    ),
    (
        "viewer-device/src/stale/plan.rs",
        "why a picture was not moved, for a trace",
    ),
    ("viewer-host/src/plain.rs", "the words looked for"),
    ("viewer-host/src/spool.rs", "the file a printer is sent"),
    (
        "viewer-ui/src/bin/quorra/arguments.rs",
        "the help of a command line",
    ),
    ("viewer-ui/src/bin/quorra/timing.rs", "a trace"),
    ("viewer-ui/src/bin/quorra/trace.rs", "a trace"),
];

/// What begins a statement whose words go to a trace on the terminal.
const TRACES: &[&str] = &["trace_line!(", ".trace(", "trace.say("];

/// What begins the comment over a block whose words are exact on purpose.
const MARKER: &str = "// exact words: ";

/// One string of a source file: the line it begins on, and what it says.
struct Said {
    line: usize,
    words: String,
}

/// The strings of `source` a window could show, in order.
fn strings(source: &str) -> Vec<Said> {
    let mut found = Vec::new();
    let text = source.as_bytes();
    let mut at = 0;
    let mut line = 1;
    // The indentation of a marked block, while in one, and whether this is its last line.
    let mut left_out: Option<usize> = None;
    let mut last_line = false;
    let mut statement = String::new();
    while at < text.len() {
        let rest = &source[at..];
        let begins_a_line = at == 0 || text[at - 1] == b'\n';
        if begins_a_line {
            let words = rest.lines().next().unwrap_or_default();
            let indent = words.len() - words.trim_start().len();
            let words = words.trim();
            if last_line || (!words.is_empty() && left_out.is_some_and(|from| indent < from)) {
                left_out = None;
            }
            if words.starts_with(MARKER) {
                left_out = Some(indent);
            }
            // The one statement or argument under the comment, and not what follows it.
            last_line = left_out == Some(indent) && words.ends_with([';', ',', '}']);
        }
        if let Some((words, length)) = string(rest) {
            let before = statement.trim();
            let shown = left_out.is_none()
                && !before.ends_with("reason =")
                && !before.starts_with("#[")
                && !TRACES.iter().any(|trace| before.contains(trace));
            if shown {
                found.push(Said { line, words });
            }
            line += rest[..length].matches('\n').count();
            at += length;
            continue;
        }
        let length = passed_over(rest);
        let passed = &rest[..length];
        if !passed.starts_with("//") {
            for mark in passed.chars() {
                match mark {
                    ';' | '{' | '}' => statement.clear(),
                    '\n' if statement.trim_start().starts_with("#[")
                        && statement.trim_end().ends_with(']') =>
                    {
                        statement.clear();
                    }
                    _ => statement.push(mark),
                }
            }
        }
        line += passed.matches('\n').count();
        at += length;
    }
    found
}

/// The string literal `rest` begins with, unescaped as far as a reader sees it, and its length.
fn string(rest: &str) -> Option<(String, usize)> {
    let raw = rest.strip_prefix('r').and_then(|after| {
        let hashes = after.bytes().take_while(|byte| *byte == b'#').count();
        after[hashes..].starts_with('"').then_some(hashes)
    });
    if let Some(hashes) = raw {
        let opened = hashes + 2;
        let closed = format!("\"{}", "#".repeat(hashes));
        let end = rest[opened..].find(&closed)?;
        return Some((
            rest[opened..opened + end].to_owned(),
            opened + end + closed.len(),
        ));
    }
    let inside = rest.strip_prefix('"')?;
    let mut words = String::new();
    let mut marks = inside.char_indices();
    while let Some((at, mark)) = marks.next() {
        match mark {
            '"' => return Some((words, at + 2)),
            '\\' => match marks.next()?.1 {
                // A string continued on the next line.
                '\n' => {
                    let mut ahead = marks.clone();
                    while ahead.next().is_some_and(|(_, mark)| mark.is_whitespace()) {
                        marks.next();
                    }
                }
                'n' => words.push('\n'),
                other => words.push(other),
            },
            mark => words.push(mark),
        }
    }
    None
}

/// How much of `rest`, which begins with no string, is passed over at once: a comment, a character
/// or an identifier whole, so that a mark inside one is not taken for a string's.
fn passed_over(rest: &str) -> usize {
    if rest.starts_with("//") {
        return rest.find('\n').unwrap_or(rest.len());
    }
    if let Some(after) = rest.strip_prefix('\'') {
        let mut marks = after.char_indices();
        let first = marks.next().map(|(_, mark)| mark);
        let escaped = first == Some('\\');
        if escaped {
            return after
                .get(2..)
                .and_then(|tail| tail.find('\''))
                .map_or(1, |end| end + 4);
        }
        // `'a'` is a character and `'a` a lifetime.
        return match marks.next() {
            Some((at, '\'')) => at + 2,
            _ => 1,
        };
    }
    let word = rest
        .find(|mark: char| !(mark.is_alphanumeric() || mark == '_'))
        .unwrap_or(rest.len());
    word.max(rest.chars().next().map_or(1, char::len_utf8))
}

/// The modules `source` declares for its tests alone, each with where it is declared: a block's
/// begins there, and a file's is named.
fn test_modules(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .match_indices("#[cfg(test)]\n")
        .filter_map(|(at, _)| {
            let declared = source[at..].lines().find(|line| !line.starts_with("#["))?;
            let declared = declared.strip_prefix("pub(crate) ").unwrap_or(declared);
            Some((at, declared.strip_prefix("mod ")?))
        })
}

/// `source` up to its unit tests, which stand last.
fn before_its_tests(source: &str) -> &str {
    test_modules(source)
        .find(|(_, declared)| declared.ends_with('{'))
        .map_or(source, |(at, _)| &source[..at])
}

/// Every source file of [`CRATES`] a window's words can come from, by its path from `crates/`.
fn sources() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut waiting: Vec<PathBuf> = CRATES
        .iter()
        .map(|name| crates.join(name).join("src"))
        .collect();
    let mut found: Vec<(String, String)> = Vec::new();
    while let Some(directory) = waiting.pop() {
        for entry in std::fs::read_dir(&directory).expect("a crate's source is there") {
            let path = entry.expect("an entry").path();
            let name = path
                .strip_prefix(&crates)
                .expect("under crates/")
                .to_string_lossy()
                .into_owned();
            let of_a_test = path
                .file_stem()
                .is_some_and(|stem| stem == "tests" || stem.to_string_lossy().ends_with("_tests"));
            if of_a_test || NO_WINDOW.iter().any(|(file, _)| name.starts_with(file)) {
                continue;
            }
            if path.is_dir() {
                waiting.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path).expect("a source file is text");
                found.push((name, source));
            }
        }
    }
    found.sort();
    // A module in a file of its own that is there for the tests alone, with all it holds.
    let of_tests: Vec<String> = found
        .iter()
        .flat_map(|(name, source)| {
            let (directory, file) = name.rsplit_once('/').expect("a file is in a directory");
            let stem = file.trim_end_matches(".rs");
            let within = if ["lib", "main", "mod"].contains(&stem) || name.contains("/bin/") {
                format!("{directory}/")
            } else {
                format!("{directory}/{stem}/")
            };
            test_modules(source)
                .filter_map(|(_, declared)| declared.strip_suffix(';'))
                .flat_map(|module| {
                    [&within, &format!("{directory}/{stem}/")]
                        .map(|within| format!("{within}{module}"))
                })
                .collect::<Vec<_>>()
        })
        .collect();
    found.retain(|(name, _)| {
        !of_tests.iter().any(|module| {
            name.strip_prefix(module.as_str())
                .is_some_and(|rest| rest == ".rs" || rest.starts_with('/'))
        })
    });
    found
}

/// Whether a window would show `words` with a clause in them, or with the stand-in for one.
fn lacks_plain_words(words: &str) -> bool {
    let shown = plain(words);
    shown.contains('\u{a7}')
        || (shown.contains(EXACT_WORDS_ELSEWHERE) && words != EXACT_WORDS_ELSEWHERE)
}

#[test]
fn every_sentence_a_window_can_show_has_plain_words() {
    let mut exact = String::new();
    let mut read = 0_usize;
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for (left_out, _) in NO_WINDOW {
        assert!(crates.join(left_out).exists(), "{left_out} is no more");
    }
    for (name, source) in sources() {
        for said in strings(before_its_tests(&source)) {
            read += 1;
            if lacks_plain_words(&said.words) {
                writeln!(exact, "{name}:{}: {}", said.line, said.words).expect("a string takes it");
            }
        }
    }
    assert!(
        read > 5_000,
        "only {read} strings were read, so the reader of them is broken"
    );
    assert!(
        exact.is_empty(),
        "these name a clause, a table or a key outside brackets that state a source; say it in a \
         reader's words, and put the source in brackets of its own beside them:\n{exact}"
    );
}

/// **What a window shows as it stands** — its menus, the tips on them, the levels a person may pick,
/// the words of the print and password cards — never passes through [`plain`], so it states no
/// source at all, not even in brackets.
#[test]
fn what_a_window_shows_as_it_stands_states_no_source() {
    let mut words = vec![
        print_route::OFFER.to_owned(),
        print_route::NOT_CURRENT.to_owned(),
        print_route::panel::TITLE.to_owned(),
        print_route::panel::LISTING.to_owned(),
        print_route::panel::NOT_SENT.to_owned(),
        viewer_host::password::prompt("a name", 1, 3).question,
    ];
    words.extend(
        Heading::ALL
            .iter()
            .map(|heading| heading.title().to_owned()),
    );
    words.extend(Task::ALL.iter().map(|task| task.title().to_owned()));
    // Every word of an entry or a row is a field of it, and `Debug` prints them all.
    words.extend(ENTRIES.iter().map(|entry| format!("{entry:?}")));
    let rows = Restrictions::new(viewer_core::RestrictionPolicy::default()).rows();
    words.extend(rows.iter().map(|row| format!("{row:?}")));
    assert!(words.len() > 100, "only {} were read", words.len());
    for words in words {
        assert_eq!(plain(&words), words);
        assert!(!words.contains('\u{a7}'), "{words}");
    }
}

/// The documents the windows' tests open, and every fixture of the viewer's own.
fn documents() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = vec![
        root.join("doc/PDF20_AN001-BPC.pdf"),
        root.join("doc/PDF20_AN001-BPC.fresh-copy.pdf"),
        // Where the submodule is checked out.
        root.join("doc/pdf.js/test/pdfs/bug1815476.pdf"),
        root.join("doc/pdf.js/test/pdfs/inks.pdf"),
    ];
    let mut waiting = vec![root.join("crates/viewer-core/tests/fixtures")];
    while let Some(directory) = waiting.pop() {
        for entry in std::fs::read_dir(&directory).expect("the fixtures are there") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                waiting.push(path);
            } else if path.extension().is_some_and(|extension| extension == "pdf") {
                found.push(path);
            }
        }
    }
    found.retain(|path| path.exists());
    found.sort();
    found
}

/// What the viewer says of the document at `path`: as it opens, of its first page and in its report,
/// and the lines a window makes of its facts.
fn said_of(path: &Path) -> Vec<String> {
    const DOCUMENT: DocumentId = DocumentId(1);
    let mut viewer = Viewer::new(800, 1000, 1.0);
    let mut said = Vec::new();
    let bytes = std::fs::read(path).expect("a document reads").into();
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes,
            password: None,
            fragment: None,
        },
        Command::Resize {
            width: 800,
            height: 1000,
            scale: 1.0,
        },
        Command::Report,
    ] {
        for event in viewer.handle(command) {
            if let Event::Reported { notes, .. } | Event::Refused { notes, .. } = event {
                said.extend(notes);
            }
        }
    }
    if let Answer::Reports(pages) = viewer.query(Query::Reports) {
        said.extend(pages.iter().flat_map(|page| page.notes.iter().cloned()));
    }
    if let Some(facts) = viewer.facts(DOCUMENT) {
        for line in about::document(&facts) {
            said.extend([line.sentence, line.longer]);
        }
    }
    said
}

/// **Of the documents the windows' tests open, nothing is said that has no plain words.**
#[test]
fn what_is_said_of_a_document_has_plain_words() {
    let mut read = 0_usize;
    let mut exact = String::new();
    for path in documents() {
        for words in said_of(&path) {
            read += 1;
            if lacks_plain_words(&words) {
                writeln!(exact, "{}: {words}", path.display()).expect("a string takes it");
            }
        }
    }
    assert!(read > 50, "only {read} sentences were said");
    assert!(exact.is_empty(), "{exact}");
}

/// The gate reads what it says it reads: a string is found, and one no window shows is not.
#[test]
fn a_string_is_found_and_a_trace_is_not() {
    let source = r##"
fn one<'a>(mark: &'a str) {
    // "a comment's §1"
    say("Table 5 \
         says so");
    let quote = '"';
    trace_line!("§2 {mark}");
    say(r#"§3 "quoted" words"#);
    // exact words: said in brackets.
    match mark {
        _ => "§4",
    };
    say("§5");
}
#[expect(lint, reason = "§6")]
fn two() {
    say("§7");
}
"##;
    let found: Vec<(usize, String)> = strings(source)
        .into_iter()
        .map(|said| (said.line, said.words))
        .collect();
    assert_eq!(
        found,
        [
            (4, "Table 5 says so".to_owned()),
            (8, "§3 \"quoted\" words".to_owned()),
            (13, "§5".to_owned()),
            (17, "§7".to_owned()),
        ]
    );
    assert!(lacks_plain_words("Table 5 says so"));
    assert!(!lacks_plain_words("so it is (ISO 32000-2 Table 5)"));
}
