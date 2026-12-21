//! The census half of ADR 3477's closing gate (ADR 3574): every default the reader crates put in
//! place of a value is either beside a class of repair or says why it is not one.
//!
//! # The rule
//!
//! A **site** is a line of code that calls `unwrap_or…`, `.ok()` or `.clamp(` — the three shapes
//! ADR 3477 names, the ones by which a value the file stated, or failed to state, becomes one the
//! reader chose. The population is every Rust source of `pdf-syntax`, `pdf-model`, `pdf-font`,
//! `pdf-colour` (ADR 6397) and `xfa-form` (ADR 4277) but their test code (a file named `…_tests.rs`,
//! `…_audit.rs`, `tests.rs` or `fixture.rs`, a `tests/` directory, and each top-level
//! `#[cfg(test)]` item — a module, a `mod name;` declaration, a helper — to its end, the code after
//! it read again, ADR 6399) and their writers (`WRITERS`: what this program emits is not a file it
//! was given). A site is **accounted for** when, within `WINDOW` lines of it,
//!
//! - a class of repair is named — any item a `classes! { … }` block of the reader crates declares,
//!   or a call that records one (`record_repair`, `record_repairs`, `note_repair`, `noted`): the
//!   default is a repair, and it is logged; or
//! - a comment above it, or on its own line, begins `// not a repair:` and says why — the clause
//!   that makes the default the specification's own, or that the value is not the file's at all
//!   (a count, an index, a bound of this reader's).
//!
//! The window stands in for ADR 3477's "the function logs": a line count is what a census can
//! check without a parser, and twelve lines is the reach of one statement and its guard here.
//!
//! # A ratchet at zero
//!
//! Most of the sites the rule finds are on values that are no file's (an iterator's maximum, a
//! slice's bound), and each needs a reading before it may be marked — a marker written without one is the census lying
//! in the other direction, and a site read as a repair is logged with its class. The census held
//! each file's count of sites not yet read, falling with the change that read them, until none was
//! left (ADR 3777, ADR 3792). It holds none for those crates: every site is accounted for, and the
//! test fails naming each line that is not, so a new default arrives with its class or its marker.
//!
//! `pdf-colour` entered the population with its sites unread (ADR 6397), and so did the code after
//! a test item in files of the other crates (`REVEALED`), which the census had not read (ADR
//! 6399). `HELD` holds each of those files at the count of sites not yet answered — a file above
//! its count fails (a new default arrived silent), one below it fails until the count is lowered
//! with the change that answered them — and may name no other file. It is deleted when its last
//! count falls to zero, as the first table was.
//!
//! # What it cannot see
//!
//! A default written in another shape — a `match` arm, an `if let … else`, a `filter_map` — is
//! outside the rule, which is ADR 3477's own grep; review 2194's inventory read those by hand. A
//! class named within the window that is not the one this default makes is accounted for all the
//! same: the window proves proximity, not meaning.

#![expect(
    clippy::panic,
    reason = "test code: a census that cannot read the tree it counts has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The reader crates, whose `repair.rs` declares the classes: ADR 3477's three, and `pdf-colour`,
/// which reads shadings, functions and colour spaces from the document itself (ADR 6397).
const CRATES: [&str; 4] = ["pdf-syntax", "pdf-model", "pdf-font", "pdf-colour"];

/// The crates the census reads: the four, and `xfa-form`, which holds the XFA packets' readers
/// that were `pdf-model`'s (ADR 4277). It declares no class of its own — its reading notes a
/// `template::Noted`, which `pdf-model` records as its class — so a site of it is accounted for by
/// a note (`noted`) or a marker.
const CENSUSED: [&str; 5] = [
    "pdf-syntax",
    "pdf-model",
    "pdf-font",
    "pdf-colour",
    "xfa-form",
];

/// The files of the first three crates whose code after a top-level test item the census first read
/// with sites not yet answered (ADR 6399): with `pdf-colour`'s, the only files `HELD` may name.
const REVEALED: [&str; 2] = ["pdf-font/src/cff.rs", "pdf-model/src/variable_text.rs"];

/// The sites not yet answered, by path under `crates/` (ADR 6397, ADR 6399): each file is held at
/// its count until a reading round marks or classes its sites, and lowers the count with the
/// change.
const HELD: &[(&str, usize)] = &[
    ("pdf-colour/src/black_generation.rs", 8),
    ("pdf-colour/src/colour.rs", 2),
    ("pdf-colour/src/colour/cie.rs", 4),
    ("pdf-colour/src/colour/device_cmyk.rs", 1),
    ("pdf-colour/src/colour/entries.rs", 2),
    ("pdf-colour/src/colour/extended_srgb.rs", 3),
    ("pdf-colour/src/colour/grey_route.rs", 2),
    ("pdf-colour/src/colour/ink_search.rs", 12),
    ("pdf-colour/src/colour/inks_profile.rs", 5),
    ("pdf-colour/src/colour/intent_grey.rs", 1),
    ("pdf-colour/src/colour/parsing.rs", 16),
    ("pdf-colour/src/colour/press.rs", 4),
    ("pdf-colour/src/colour/profiles.rs", 1),
    ("pdf-colour/src/colour/queries.rs", 6),
    ("pdf-colour/src/colour/rgb_route.rs", 7),
    ("pdf-colour/src/colour/separation.rs", 3),
    ("pdf-colour/src/colour/spots.rs", 2),
    ("pdf-colour/src/colour/to_cmyk.rs", 1),
    ("pdf-colour/src/colour/to_rgb.rs", 4),
    ("pdf-colour/src/function.rs", 100),
    ("pdf-colour/src/function/cubic_spline.rs", 14),
    ("pdf-colour/src/icc.rs", 61),
    ("pdf-colour/src/mesh.rs", 11),
    ("pdf-colour/src/planckian.rs", 4),
    ("pdf-colour/src/print_conversion.rs", 6),
    ("pdf-colour/src/shading.rs", 10),
    ("pdf-colour/src/transfer.rs", 3),
    ("pdf-font/src/cff.rs", 81),
    ("pdf-model/src/variable_text.rs", 33),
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

/// How many lines either side of a site a class, a recording call or a marker may stand.
const WINDOW: usize = 12;

/// How many lines above a site its marker may stand: the marker's comment and the statement the
/// site ends, and no further, so that a marker over one default cannot account for a repair a
/// few lines below it.
const MARKER_REACH: usize = 6;

/// The marker that says a default is the specification's, or the value not the file's.
const MARKER: &str = "// not a repair:";

/// The calls that record a class on the channel, in every censused crate.
const RECORDERS: [&str; 4] = ["record_repair", "note_repair", "noted(", "record_repairs"];

/// `xfa-form`'s `Noted::`, the note its reading hands `pdf-model` to record as a class (ADR 4277).
/// A recorder only in `xfa-form`'s own files: elsewhere the substring is another type's — the
/// geospatial reader's `Noted::new()` records nothing — or the arm that turns a note into a class,
/// and either would account for a default beside it that no class answers.
const XFA_RECORDER: &str = "Noted::";

/// The recorders that account for a site in the file at `relative` (under `crates/`).
fn recorders_for(relative: &str) -> Vec<&'static str> {
    let mut recorders = RECORDERS.to_vec();
    if relative.starts_with("xfa-form/") {
        recorders.push(XFA_RECORDER);
    }
    recorders
}

/// Whether `relative` (under `crates/`) is test code or a writer.
fn outside_the_population(relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    WRITERS.iter().any(|writer| relative.starts_with(writer))
        || relative.contains("/tests/")
        || name.ends_with("_tests.rs")
        || name.ends_with("_audit.rs")
        || name == "tests.rs"
        || name == "fixture.rs"
}

/// Every `.rs` file under `directory`, recursively, in path order.
fn sources(directory: &Path, into: &mut Vec<PathBuf>) {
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
fn code_lines(source: &str) -> Vec<&str> {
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

/// Whether `line` is a site: code, not a comment, calling one of the three shapes.
fn is_site(line: &str) -> bool {
    let code = line.split_once("//").map_or(line, |(code, _)| code);
    code.contains("unwrap_or") || code.contains(".ok()") || code.contains(".clamp(")
}

/// The item names every `classes! { … }` block of the three crates declares.
fn class_items(root: &Path) -> BTreeSet<String> {
    let mut items = BTreeSet::new();
    for krate in CRATES {
        let path = root.join(format!("crates/{krate}/src/repair.rs"));
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
        let mut inside = false;
        for line in source.lines() {
            if line.starts_with("classes! {") {
                inside = true;
            } else if inside && line.starts_with('}') {
                break;
            } else if inside
                && let Some((item, rest)) = line.trim_start().split_once(" = \"")
                && rest.contains('/')
                && !item.is_empty()
                && item
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                items.insert(item.to_owned());
            }
        }
    }
    items
}

/// Whether `line` names a class item as a whole word.
fn names_a_class(line: &str, items: &BTreeSet<String>) -> bool {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|word| items.contains(word))
}

/// Whether the site at `at` is accounted for, by the rule this file's comment states.
fn accounted_for(lines: &[&str], at: usize, items: &BTreeSet<String>, recorders: &[&str]) -> bool {
    let from = at.saturating_sub(WINDOW);
    let to = at.saturating_add(WINDOW).saturating_add(1).min(lines.len());
    let marked = lines[at.saturating_sub(MARKER_REACH)..=at]
        .iter()
        .any(|line| {
            line.split_once(MARKER)
                .is_some_and(|(_, why)| why.trim().len() > 1)
        });
    marked
        || lines[from..to].iter().any(|line| {
            recorders.iter().any(|recorder| line.contains(recorder)) || names_a_class(line, items)
        })
}

/// The sites of one file's `source` not accounted for, as `(line, code)` with lines counted from
/// one, and how many sites it holds.
fn silent_sites<'a>(
    source: &'a str,
    items: &BTreeSet<String>,
    recorders: &[&str],
) -> (Vec<(usize, &'a str)>, usize) {
    let lines = code_lines(source);
    let mut silent = Vec::new();
    let mut population: usize = 0;
    for (at, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//") || !is_site(line) {
            continue;
        }
        population = population.saturating_add(1);
        if !accounted_for(&lines, at, items, recorders) {
            silent.push((at.saturating_add(1), line.trim()));
        }
    }
    (silent, population)
}

/// Every site not accounted for and not held, as `path:line: code` (path under `crates/`), each
/// held file whose count has fallen, and the total population.
fn census(root: &Path, items: &BTreeSet<String>) -> (Vec<String>, Vec<String>, usize) {
    let mut silent = Vec::new();
    let mut fallen = Vec::new();
    let mut population: usize = 0;
    for krate in CENSUSED {
        let mut files = Vec::new();
        sources(&root.join(format!("crates/{krate}/src")), &mut files);
        files.sort();
        for path in files {
            let relative = path
                .strip_prefix(root.join("crates"))
                .unwrap_or_else(|_| panic!("{} is under crates/", path.display()))
                .to_string_lossy()
                .replace('\\', "/");
            if outside_the_population(&relative) {
                continue;
            }
            let source = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
            let (sites, count) = silent_sites(&source, items, &recorders_for(&relative));
            population = population.saturating_add(count);
            let held = HELD
                .iter()
                .find(|(file, _)| *file == relative)
                .map_or(0, |(_, held)| *held);
            if sites.len() > held {
                silent.extend(
                    sites
                        .iter()
                        .map(|(line, code)| format!("{relative}:{line}: {code}")),
                );
            } else if sites.len() < held {
                fallen.push(format!("{relative}: {} held, {} silent", held, sites.len()));
            }
        }
    }
    (silent, fallen, population)
}

#[test]
fn every_default_is_beside_a_class_or_says_why_it_is_none() {
    let root = conformance::workspace_root();
    let items = class_items(&root);
    assert!(
        items.len() > 50,
        "only {} class items were read: the `classes! {{ … }}` grammar has changed under this test",
        items.len()
    );
    let (silent, fallen, population) = census(&root, &items);
    let held: usize = HELD.iter().map(|(_, held)| held).sum();
    println!("{population} sites in the reader crates, {held} of them held unread (ADR 6397)");
    assert!(
        silent.is_empty(),
        "ADR 3477's census: each of these sites has no class within {WINDOW} lines and no \
         `{MARKER}` above it — log the default's class, or mark it with the clause that makes it \
         the specification's own (a held file names every silent site it holds):\n  {}",
        silent.join("\n  ")
    );
    assert!(
        fallen.is_empty(),
        "ADR 6397's ratchet: these held files hold fewer silent sites than `HELD` says — lower the \
         count with the change that read them, and delete the line at zero:\n  {}",
        fallen.join("\n  ")
    );
}

/// `HELD` names only `pdf-colour`'s files and `REVEALED`'s, each a file of the tree, none at zero:
/// they are the code that entered the census unread (ADR 6397, ADR 6399), and a line at zero is a
/// line to delete.
#[test]
fn held_names_only_the_files_that_entered_unread() {
    let root = conformance::workspace_root();
    for (file, held) in HELD {
        assert!(
            file.starts_with("pdf-colour/src/") || REVEALED.contains(file),
            "{file} is neither pdf-colour's nor one `REVEALED` names"
        );
        assert!(
            root.join("crates").join(file).is_file(),
            "{file} is no file"
        );
        assert!(*held > 0, "{file} is held at zero: delete its line");
    }
}

/// Trap 13: a planted silent default is counted, a marker or a logged class beside it accounts
/// for it, and the writers and test code stay out.
#[test]
fn the_census_counts_a_planted_default_and_its_answers() {
    let items: BTreeSet<String> = ["XREF_REBUILT".to_owned()].into_iter().collect();
    let silent = ["fn f(d: &D) -> i64 {", "    d.get(\"N\").unwrap_or(0)", "}"];
    assert!(is_site(silent[1]) && !accounted_for(&silent, 1, &items, &RECORDERS));
    let marked = [
        "    // not a repair: §7.3.10, an absent entry's default.",
        "    d.get(\"N\").unwrap_or(0)",
    ];
    assert!(accounted_for(&marked, 1, &items, &RECORDERS));
    let empty_marker = ["    // not a repair:", "    d.get(\"N\").unwrap_or(0)"];
    assert!(!accounted_for(&empty_marker, 1, &items, &RECORDERS));
    let logged = [
        "    let n = d.get(\"N\").unwrap_or(0);",
        "    document.record_repair(&repair::XREF_REBUILT, site);",
    ];
    assert!(accounted_for(&logged, 0, &items, &RECORDERS));
    assert!(!is_site("    // a comment that says unwrap_or"));
    let after_a_module = "#[cfg(test)]\nmod t {\n    fn x() {\n        y.unwrap_or(0)\n    }\n}\n\
                          fn f(d: &D) -> i64 {\n    d.get(\"N\").unwrap_or(0)\n}\n";
    let (silent, population) = silent_sites(after_a_module, &items, &RECORDERS);
    assert_eq!(
        (silent, population),
        (vec![(8, "d.get(\"N\").unwrap_or(0)")], 1)
    );
    let after_a_declaration = "#[cfg(test)]\n#[path = \"t_tests.rs\"]\nmod tests;\n\
                               fn f(d: &D) -> i64 { d.get(\"N\").unwrap_or(0) }\n";
    assert_eq!(
        silent_sites(after_a_declaration, &items, &RECORDERS)
            .0
            .len(),
        1
    );
    let after_a_helper = "#[cfg(test)]\nfn helper(\n    a: u8,\n) -> u8 {\n    a.clamp(0, 1)\n}\n\
                          fn f(d: &D) -> i64 { d.get(\"N\").unwrap_or(0) }\n";
    assert_eq!(
        silent_sites(after_a_helper, &items, &RECORDERS).0,
        [(7, "fn f(d: &D) -> i64 { d.get(\"N\").unwrap_or(0) }")]
    );
    let after_an_empty_module =
        "#[cfg(test)]\nmod t {}\nfn f(d: &D) -> i64 { d.get(\"N\").unwrap_or(0) }\n";
    assert_eq!(
        silent_sites(after_an_empty_module, &items, &RECORDERS)
            .0
            .len(),
        1
    );
    // `Noted::` is `xfa-form`'s recorder and no other crate's: in `pdf-model` it is the geospatial
    // reader's own type, which records nothing, so a default beside it stays silent.
    let beside_another_noted = "fn f(d: &D) -> i64 {\n    let mut noted = Noted::new();\n    \
                                read(&mut noted);\n    d.get(\"N\").unwrap_or(0)\n}\n";
    assert_eq!(
        silent_sites(
            beside_another_noted,
            &items,
            &recorders_for("pdf-model/src/geospatial/system.rs")
        )
        .0,
        [(4, "d.get(\"N\").unwrap_or(0)")]
    );
    assert_eq!(
        silent_sites(
            beside_another_noted,
            &items,
            &recorders_for("xfa-form/src/template.rs")
        )
        .0,
        [] as [(usize, &str); 0]
    );
    assert!(outside_the_population("pdf-syntax/src/write.rs"));
    assert!(outside_the_population("pdf-font/src/embed/cff.rs"));
    assert!(outside_the_population("pdf-font/src/cff_reals_tests.rs"));
    assert!(!outside_the_population("pdf-syntax/src/xref.rs"));
}
