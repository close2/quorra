//! What `include/quorra.h` says in its comments, held to the code where the sentence can be read by
//! a program: the names it mentions exist, and the command-line words it lists are the ones taken.
//!
//! `header_and_library_agree.rs` holds the declarations. The comments are the only documentation a
//! C host has, and a name in one that no line defines is a line of the host that does not compile.

#![expect(
    clippy::expect_used,
    reason = "test code: a header that cannot be read must fail loudly rather than pass by doing \
              nothing"
)]

use std::collections::BTreeSet;
use std::ffi::CString;
use std::path::{Path, PathBuf};

use viewer_ffi::Status;

/// The header's text.
fn header() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("include/quorra.h"))
        .expect("this crate has a header")
}

/// The header's comments, one after the other.
fn comments(header: &str) -> String {
    header
        .split("/*")
        .skip(1)
        .filter_map(|after| after.split_once("*/"))
        .map(|(comment, _)| comment)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The runs of `text` made of `admitted` characters that begin with `prefix`, each with the
/// character after it.
fn words<'a>(
    text: &'a str,
    prefix: &'a str,
    admitted: fn(char) -> bool,
) -> impl Iterator<Item = (&'a str, Option<char>)> {
    text.match_indices(prefix).map(move |(at, _)| {
        let rest = &text[at..];
        let end = rest
            .find(|letter: char| !admitted(letter))
            .unwrap_or(rest.len());
        (&rest[..end], rest[end..].chars().next())
    })
}

/// Every constant a comment names is defined, and every `QUORRA_…_*` names a family that is.
#[test]
fn every_constant_a_comment_names_is_defined() {
    let header = header();
    let defined: BTreeSet<&str> = header
        .lines()
        .filter_map(|line| line.trim().strip_prefix("#define "))
        .filter_map(|rest| rest.split_whitespace().next())
        .collect();
    assert!(defined.contains("QUORRA_OK"), "the header is read");
    let said = comments(&header);
    let unknown: BTreeSet<&str> = words(&said, "QUORRA_", |letter| {
        letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_'
    })
    .filter(|(name, next)| {
        // `QUORRA_<something>` in prose names a family by its description.
        if *name == "QUORRA_" {
            false
        } else if *next == Some('*') {
            !defined.iter().any(|constant| constant.starts_with(name))
        } else {
            !defined.contains(name)
        }
    })
    .map(|(name, _)| name)
    .collect();
    assert_eq!(unknown, BTreeSet::new());
}

/// Every `--word` constant of `viewer-host`'s sources: the population the words a settings handle
/// takes are found in, by asking it about each.
fn candidates() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut stack: Vec<PathBuf> =
        vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("../viewer-host/src")];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path).expect("a source directory lists") {
                stack.push(entry.expect("an entry").path());
            }
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file reads");
        found.extend(
            text.split(": &str = \"--")
                .skip(1)
                .filter_map(|after| after.split_once('"'))
                .map(|(word, _)| format!("--{word}")),
        );
    }
    found
}

/// The words of the comment above `declaration`.
fn listed(header: &str, declaration: &str) -> BTreeSet<String> {
    let (before, _) = header
        .split_once(declaration)
        .expect("the header declares it");
    let (_, comment) = before.rsplit_once("/*").expect("and explains it");
    words(comment, "--", |letter| {
        letter.is_ascii_lowercase() || letter == '-' || letter == '='
    })
    .map(|(word, _)| word.to_owned())
    .collect()
}

/// A settings handle takes exactly the words its two entry points' comments list: the ones that
/// are whole in themselves under `quorra_settings_take`, the ones that want the next word under
/// `quorra_settings_take_next`.
#[test]
fn the_words_the_header_lists_are_the_words_a_settings_handle_takes() {
    let header = header();
    let mut alone = BTreeSet::new();
    let mut with_a_value = BTreeSet::new();
    for word in candidates() {
        let mut settings = std::ptr::null_mut();
        // SAFETY: `settings` is writable, and what it is given is freed below.
        let made = unsafe { viewer_ffi::abi::quorra_settings_new(&raw mut settings) };
        assert_eq!(made, Status::Ok.code());
        let given = CString::new(word.as_str()).expect("a word holds no NUL");
        let mut used = 0_usize;
        // SAFETY: `settings` is live, `given` NUL-terminated, a null `next` is the line's end, and
        // `used` is writable; the handle is freed once.
        let answered = unsafe {
            let answered = viewer_ffi::abi::quorra_settings_take_next(
                settings,
                given.as_ptr(),
                std::ptr::null(),
                &raw mut used,
            );
            viewer_ffi::abi::quorra_settings_free(settings);
            answered
        };
        if answered == Status::WrongKind.code() && !word.ends_with('=') {
            with_a_value.insert(word);
        } else if answered == Status::WrongKind.code() || used == 1 {
            alone.insert(word);
        }
    }
    assert!(alone.contains("--links="), "the words were asked about");
    assert_eq!(listed(&header, "int32_t quorra_settings_take("), alone);
    assert_eq!(
        listed(&header, "int32_t quorra_settings_take_next("),
        with_a_value
    );
}

/// How many floats an array is said to take, in the words a comment uses.
const COUNTED: [&str; 3] = ["three floats", "four floats", "eight floats"];

/// The parameters of a declaration that are one float each, written through or read, by name: a
/// pointer to anything else is to an array.
const ONE_FLOAT: [&str; 22] = [
    "side",
    "by",
    "seconds",
    "degrees",
    "scale",
    "from_x",
    "from_y",
    "to_x",
    "to_y",
    "width",
    "height",
    "origin_x",
    "origin_y",
    "magnification",
    "size",
    "x",
    "y",
    "base",
    "points",
    "left",
    "top",
    "position",
];

/// The declarations of `header`, each with the comment that stands directly above it, or an empty
/// one.
fn declared(header: &str) -> Vec<(String, String)> {
    let mut comment = String::new();
    let mut found = Vec::new();
    let mut rest = header;
    while !rest.is_empty() {
        let end;
        if rest.starts_with("/*") {
            end = rest
                .find("*/")
                .map_or(rest.len(), |at| at.saturating_add(2));
            rest[..end].clone_into(&mut comment);
        } else {
            let ends = [
                rest.find(';').map(|at| at.saturating_add(1)),
                rest.find("/*"),
            ];
            end = ends.into_iter().flatten().min().unwrap_or(rest.len());
            let code = rest[..end].trim();
            if code.ends_with(';') {
                found.push((code.to_owned(), std::mem::take(&mut comment)));
            }
        }
        rest = &rest[end..];
    }
    found
}

/// A caller's array of floats is written to its whole length, so the header says that length above
/// every function that takes one without a capacity.
#[test]
fn every_array_of_floats_without_a_capacity_has_its_length_stated() {
    let header = header();
    let mut arrays = 0_usize;
    let mut unstated = Vec::new();
    for (declaration, comment) in declared(&header) {
        let Some((_, parameters)) = declaration.split_once('(') else {
            continue;
        };
        if parameters.contains("size_t cap") || parameters.contains("size_t count") {
            continue;
        }
        let takes_an_array = parameters.split(',').any(|parameter| {
            parameter.split_once("float *").is_some_and(|(_, name)| {
                let name = name.trim_end_matches([')', ';']).trim();
                !ONE_FLOAT.contains(&name)
            })
        });
        if takes_an_array {
            arrays += 1;
            let said = comment
                .split_whitespace()
                .filter(|word| *word != "*")
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            if !COUNTED.iter().any(|counted| said.contains(counted)) {
                unstated.push(declaration);
            }
        }
    }
    assert!(arrays > 10, "the header's arrays are found: {arrays}");
    assert!(unstated.is_empty(), "{unstated:#?}");
}
