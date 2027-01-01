//! ADR 10227: what a person has open is asked for its pages one way, `ViewState::pages_of`, which
//! `Open::pages` is in this crate.
//!
//! `Pages::new` answers for a file, and to it a page an import added (ISO 32000-2 §12.7.8.3.3) is
//! no page. Nothing in its type says so, which is why the places that ask it are written down
//! here, each with why the file is what it means. A new one fails this test until it is either
//! asked the other way or added with its reason.
#![expect(
    clippy::expect_used,
    reason = "test code: a source that cannot be read is a failure"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where a page of what is open may be wanted: each directory from `crates/`.
const ASKED: [&str; 3] = ["viewer-core/src", "viewer-host/src", "pdf-model/src/view"];

/// The files that ask the page tree of a file, how often, and why the file is meant.
const OF_THE_FILE: [(&str, usize, &str); 14] = [
    (
        "viewer-core/src/open.rs",
        2,
        "a file as it opens, before anything can have been added, and its tree placed on another \
         thread for `Open::page_indices`",
    ),
    (
        "viewer-core/src/open/deferred.rs",
        2,
        "the outline is the file's own, and its tree is placed once: `Open::index_of` asks for \
         the added pages after it",
    ),
    (
        "viewer-core/src/interact.rs",
        4,
        "files that are not the one open: one that replaces it, one inside it, one that arrived",
    ),
    (
        "viewer-core/src/facts.rs",
        1,
        "what is said of the file: whether the order of its own pages was a guess",
    ),
    (
        "viewer-core/src/notes.rs",
        1,
        "what is said of the file: whether its page tree could be read",
    ),
    (
        "viewer-core/src/viewer/answers.rs",
        1,
        "the preview of a file attached to this one",
    ),
    (
        "pdf-model/src/view/field_tree.rs",
        1,
        "the fields `/Fields` omits, found on the file's pages: an added page's are listed by the \
         form that came with it",
    ),
    (
        "pdf-model/src/view/pages.rs",
        4,
        "the templates of this file and of a second one, which are read before a page is added",
    ),
    (
        "pdf-model/src/view/script_bookmarks.rs",
        1,
        "the outline is the file's own",
    ),
    (
        "pdf-model/src/view/writing.rs",
        2,
        "the page tree a save writes the added pages into, and whether it leads to a page at all",
    ),
    (
        "pdf-model/src/view/writing/found_pages.rs",
        1,
        "the pages found where the file's tree leads to none, which a copy gets a tree over; the \
         added pages join it after",
    ),
    (
        "pdf-model/src/view/page_deeds.rs",
        2,
        "where the file's own outline leads, before what is open is asked where that stands",
    ),
    (
        "pdf-model/src/view/writing/page_order.rs",
        2,
        "the pages and the outline the file has, which a save changes into what is open",
    ),
    (
        "viewer-core/src/viewer/earlier_states.rs",
        1,
        "the pages of the file as it was before a save, which no import of this session is in",
    ),
];

/// Every Rust source under `directory` that is not a module of tests.
fn sources(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("a source directory") {
        let path = entry.expect("an entry").path();
        let named_tests = path.file_stem().is_some_and(|stem| stem == "tests");
        if named_tests {
            continue;
        }
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// How often `source`, up to its own module of tests, constructs the pages of a file.
fn asks(source: &str) -> usize {
    let code = source
        .split_once("#[cfg(test)]\nmod tests {")
        .map_or(source, |(code, _)| code);
    code.match_indices("Pages::new(")
        .filter(|(at, _)| {
            // `NamesOnPages::new(` is another type's.
            !code
                .get(..*at)
                .and_then(|before| before.chars().next_back())
                .is_some_and(|before| before.is_alphanumeric() || before == '_')
        })
        .count()
}

#[test]
fn a_page_of_what_is_open_is_asked_for_one_way() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate stands beside the others");
    let mut asked = BTreeMap::new();
    for directory in ASKED {
        let mut found = Vec::new();
        sources(&crates.join(directory), &mut found);
        assert!(!found.is_empty(), "{directory} holds no source");
        for path in found {
            let count = asks(&std::fs::read_to_string(&path).expect("a source file"));
            if count > 0 {
                let name = path
                    .strip_prefix(crates)
                    .expect("a path under it")
                    .to_string_lossy()
                    .replace('\\', "/");
                asked.insert(name, count);
            }
        }
    }
    let written: BTreeMap<String, usize> = OF_THE_FILE
        .iter()
        .map(|(name, count, _)| ((*name).to_owned(), *count))
        .collect();
    assert_eq!(
        asked, written,
        "`Pages::new` answers for the file alone, without the pages an import added: ask \
         `Open::pages` or `ViewState::pages_of`, or write down here why the file is meant"
    );
}
