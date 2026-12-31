//! One command has one name (ADR 10753 points 4 to 6, ADR 11249): the maps of the menus in
//! `doc/products/`, and the words the windows write themselves, are held to the table every window
//! takes its names from, `viewer_host::menu::ENTRIES`.

#![expect(
    clippy::expect_used,
    reason = "a file of this repository that is not there is a failed test"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use viewer_host::menu::ENTRIES;

/// The maps: one for each system, and one for the windows that draw their own controls.
const MAPS: [&str; 5] = ["windows", "macos", "gnome", "kde", "winit"];

/// The words only this project used for a thing (ADR 10753 point 5).
const RETIRED: [&str; 7] = [
    "signed revision",
    "hold an annotation",
    "hold a thing",
    "restriction levels",
    "free text annotation",
    "pages panel",
    "fit the form's fields",
];

/// What is written like a command and is none: how large a page is on the sheet, a choice of the
/// printing dialogue.
const NO_COMMAND: [&str; 1] = ["Actual size"];

/// Where the windows are written, and what is shared between them.
const WINDOWS: [&str; 5] = [
    "hosts/windows/Quorra.App",
    "crates/viewer-gtk/src",
    "crates/viewer-qt/src",
    "crates/viewer-qt/cpp",
    "crates/viewer-ui/src",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn map(name: &str) -> String {
    let path = root().join(format!("doc/products/menu-map-{name}.md"));
    std::fs::read_to_string(path).expect("the map is in the repository")
}

/// Every name of the table: the entries' and the menus' inside menus.
fn names() -> BTreeSet<&'static str> {
    ENTRIES
        .iter()
        .flat_map(|entry| [Some(entry.label), entry.within.map(|menu| menu.label)])
        .flatten()
        .collect()
}

/// Whether `text` says `name` and not a longer name that holds it.
fn says(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at.saturating_add(name.len())..].chars().next();
        !before.is_some_and(char::is_alphanumeric)
            && !after.is_some_and(|next| next.is_alphanumeric() || next == '…')
    })
}

/// A person who looks a command up in a map finds it under the name the window has for it.
#[test]
fn every_map_has_every_command_by_its_name() {
    for system in MAPS {
        let map = map(system);
        let missing: Vec<_> = names()
            .into_iter()
            .filter(|name| !says(&map, name))
            .collect();
        assert!(missing.is_empty(), "{system}'s map has no {missing:?}");
    }
}

/// What a map says is there is in the table under that name.
#[test]
fn what_a_map_says_is_there_is_in_the_table() {
    let names = names();
    let mut seen = 0_usize;
    for system in MAPS {
        let mut state = None;
        for line in map(system).lines() {
            let cells: Vec<_> = line.split('|').map(str::trim).collect();
            if line.starts_with("| entry |") {
                // The tables of the menus; the ones beneath them are of what stands elsewhere.
                state = cells
                    .contains(&"opens")
                    .then(|| cells.iter().position(|cell| *cell == "ours today"))
                    .flatten();
            }
            let Some(said) = state.and_then(|at| cells.get(at)) else {
                continue;
            };
            if !said.starts_with("there") || said.starts_with("there elsewhere") {
                continue;
            }
            let name = cells[1].trim_end_matches(" ▸");
            assert!(names.contains(name), "{system}'s map has {name} as there");
            seen += 1;
        }
    }
    assert!(seen > 40, "control: only {seen} entries were read");
}

/// No map says of a command of the table that nothing in this program does it, or that no window offers it.
#[test]
fn no_map_says_that_a_command_of_the_table_is_nowhere() {
    let names = names();
    for system in MAPS {
        for line in map(system).lines().filter(|line| line.starts_with("| ")) {
            let mut cells = line.split('|').skip(1).map(str::trim);
            let name = cells.next().unwrap_or_default().trim_end_matches(" ▸");
            let nowhere = cells.any(|cell| {
                cell.starts_with("missing beneath") || cell.starts_with("missing in every window")
            });
            assert!(
                !(nowhere && names.contains(name)),
                "{system}'s map has {name} as in no window"
            );
        }
    }
}

/// The files under `directory` that a window is written in, tests left out.
fn sources(directory: &Path, into: &mut Vec<PathBuf>) {
    for file in std::fs::read_dir(directory).expect("the windows are in the repository") {
        let path = file.expect("a directory can be read").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            if !["tests", "headless", "bin", "obj"].contains(&&*name) {
                sources(&path, into);
            }
        } else if [".rs", ".cpp", ".h", ".cs", ".xaml"]
            .iter()
            .any(|kind| name.ends_with(kind))
            && !name.ends_with("tests.rs")
            // The table itself, whose other words for a command are for who looks for the old name.
            && !path.ends_with("menu/table.rs")
            // The sentences of what was done, which begin with a thing on the page and no command.
            && !path.ends_with("viewer-host/src/past.rs")
        {
            into.push(path);
        }
    }
}

/// `source` with a string written over several lines in one piece.
fn joined(source: &str) -> String {
    let mut parts = source.split("\\\n");
    let mut whole = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        whole.push_str(part.trim_start());
    }
    whole
}

/// The words in quotation marks on the lines of `source` that are no comment.
fn words(source: &str) -> Vec<&str> {
    source
        .lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with("//") && !line.starts_with('*'))
        .flat_map(|line| line.split('"').skip(1).step_by(2))
        .collect()
}

/// No window says one of the retired words, and none writes a command's name another way than the
/// table does. A title may leave off the "…" of the command that opened it.
#[test]
fn no_window_has_a_name_of_its_own_for_a_command() {
    let names = names();
    let mut files = Vec::new();
    for window in WINDOWS {
        sources(&root().join(window), &mut files);
    }
    sources(&root().join("crates/viewer-host/src"), &mut files);
    let mut read = 0_usize;
    let mut wrong = Vec::new();
    for file in &files {
        let source = joined(&std::fs::read_to_string(file).expect("a window's source is text"));
        for said in words(&source) {
            read += 1;
            let small = said.to_lowercase();
            let own = RETIRED.iter().any(|retired| small.contains(retired));
            let written_otherwise = said.starts_with(char::is_uppercase)
                && names.iter().any(|name| {
                    let bare = name.trim_end_matches('…');
                    small.trim_end_matches(['…', '.']) == bare.to_lowercase()
                        && said != *name
                        && said != bare
                        && !NO_COMMAND.contains(&said)
                });
            if own || written_otherwise {
                wrong.push(format!("{}: {said}", file.display()));
            }
        }
    }
    assert!(read > 5000, "control: only {read} strings were read");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
