//! Every package the document process links is named in `doc/stack.md`, either among those whose
//! source carries `unsafe` — beside the ADR that accounts for it — or among those whose source
//! carries none.
//!
//! `CLAUDE.md` principle 3 says untrusted input never reaches unsafe code, and the tree holds its
//! own crates to it with `#![forbid(unsafe_code)]`. A dependency's `unsafe` is outside that
//! attribute's reach, so the owner's answer to `doc/questions/Q1129` (option 1, `A1129`) asks for
//! written accounting instead, held to the lock: a package that `pdf-syntax` or `pdf-model` links,
//! whose source holds `unsafe`, is named in `doc/stack.md` with its ADR (ADR 4260).
//!
//! # What "links" is here
//!
//! The closure of `pdf-syntax` and `pdf-model` over each lock — `Cargo.lock` and `fuzz/Cargo.lock`,
//! because the fuzz targets link the same two crates under a resolution of their own. A member of
//! this tree is entered through the `[dependencies]` and `[target.….dependencies]` tables of its own
//! `Cargo.toml`, so a member's test and build dependencies are not counted; a registry or git
//! package is entered through everything its lock entry lists, which a lock does not divide into
//! normal, build and procedural-macro dependencies. The closure is therefore larger than what a
//! binary links: a compiler plug-in is in it, and `doc/stack.md` says of those rows that nothing a
//! document holds reaches them. The lock also lists every platform's dependencies, so a package
//! linked only on another system is in it too. Larger is the safe direction for a sweep whose
//! failure is a missing name.
//!
//! # How a package is decided to carry `unsafe`
//!
//! **By a named list, checked against the source wherever the source is on this machine.** The
//! names are the list: `doc/stack.md`'s table under "The `unsafe` the document process links" and
//! the sentence after it that names the packages with none. A list rather than a scan alone because
//! the scan needs every package's source unpacked under `$CARGO_HOME`, which a fresh checkout or a
//! CI job that built only this crate does not have, and a gate whose answer changes with what a
//! machine happened to download is a gate that says different things to different rounds. Where
//! the source *is* there — every machine that has built the workspace — the list is checked
//! against it: a package named as carrying none whose source has the word `unsafe` outside a line
//! comment fails, and so does a package in the table whose source has none. The scan reads every
//! `.rs` file of the package but those under `tests`, `benches`, `examples` and `fuzz`, and prints
//! each package's count, so the figure is the command's and is not written down.
//!
//! # Where a row says its packages run
//!
//! **A row that claims the confined worker is checked against the lock as well** (ADR 4283): a
//! package named as running "in `pdf-sandbox`'s confined worker alone" is one the two roots reach
//! only through `pdf-sandbox`, so a row that claims the worker for a package the document process
//! links some other way fails. The converse is not the lock's to say: `pdf-sandbox` may run a
//! codec in place as well as in its worker, and `zune-jpeg` is that case — reached only through
//! `pdf-sandbox` and run in this process until `doc/questions/Q1727` is answered, which its row
//! says in words.

#![expect(
    clippy::print_stdout,
    reason = "test code: the gate prints its census and its findings, so a failure and a clean \
              run are read the same way"
)]
#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: positions in a file's own text, each read through `get` or a slice whose \
              start a search just found, and line counts far below `usize`'s range"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The crates whose closure is the document process's: the two the owner's answer names.
const ROOTS: [&str; 2] = ["pdf-syntax", "pdf-model"];

/// The heading in `doc/stack.md` the lists sit under.
const SECTION: &str = "### The `unsafe` the document process links";

/// The sentence that opens the list of packages with no `unsafe`.
const NONE_LIST: &str = "**No `unsafe` in its source**";

/// The member whose worker is the confined process: what the roots reach only through it runs
/// there, or is the confinement itself.
const CONFINED_MEMBER: &str = "pdf-sandbox";

/// A row's words for "these run in the confined worker and nowhere else".
const CONFINED_ROW: &str = "in `pdf-sandbox`'s confined worker alone";

/// One `[[package]]` of a lock.
#[derive(Debug, Clone)]
struct Locked {
    name: String,
    version: String,
    /// `None` for a member of this tree.
    source: Option<String>,
    /// Each entry as the lock writes it: `name`, `name version` or `name version (source)`.
    dependencies: Vec<String>,
}

/// The packages of a lock, read by line (`fuzz_workspace.rs` says why no TOML parser).
fn packages(lock: &str) -> Vec<Locked> {
    let mut all = Vec::new();
    let mut current: Option<Locked> = None;
    let mut in_dependencies = false;
    for line in lock.lines() {
        let line = line.trim();
        if line == "[[package]]" {
            all.extend(current.take());
            current = Some(Locked {
                name: String::new(),
                version: String::new(),
                source: None,
                dependencies: Vec::new(),
            });
            in_dependencies = false;
            continue;
        }
        let Some(package) = current.as_mut() else {
            continue;
        };
        if in_dependencies {
            if line == "]" {
                in_dependencies = false;
            } else {
                package
                    .dependencies
                    .push(line.trim_end_matches(',').trim_matches('"').to_owned());
            }
            continue;
        }
        let Some((key, value)) = line.split_once(" = ") else {
            continue;
        };
        let value = value.trim_matches('"').to_owned();
        match key {
            "name" => package.name = value,
            "version" => package.version = value,
            "source" => package.source = Some(value),
            "dependencies" if value == "[" => in_dependencies = true,
            _ => {}
        }
    }
    all.extend(current);
    all
}

/// The packages under a manifest's `[dependencies]` and `[target.….dependencies]` tables, in
/// either of TOML's two spellings (`name = …` under the table, or a `[dependencies.name]` table of
/// its own).
///
/// **A renamed dependency is its package, not its key**: Cargo's `alias = { package = "real", … }`
/// (or `alias.package = "real"`, or `package = "real"` inside `[dependencies.alias]`) links `real`,
/// which is the name the lock lists — so a sweep that kept the key would skip the package and
/// everything it pulls in. A rename made in the workspace's own `[workspace.dependencies]` is not in
/// the member's manifest at all; [`closure_without`] says so as an unresolved line, because such a
/// key then names no package the lock lists for the member.
fn normal_dependency_names(manifest: &str) -> BTreeSet<String> {
    /// The value of `package = "…"` in an inline table's text, where it states one.
    fn renamed(value: &str) -> Option<&str> {
        let (_, after) = value.split_once("package")?;
        let after = after.trim_start().strip_prefix('=')?.trim_start();
        let after = after.strip_prefix('"')?;
        after.split_once('"').map(|(package, _)| package)
    }
    let mut names = BTreeSet::new();
    let mut inside = false;
    // The `[dependencies.alias]` table being read.
    let mut own_table: Option<String> = None;
    // The keys a `package` line or field renamed, which are no package's name.
    let mut aliases = BTreeSet::new();
    for line in manifest.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            let header = header.trim();
            let table = header
                .strip_prefix("target.")
                .and_then(|rest| rest.rsplit_once('.').map(|(_, table)| table))
                .unwrap_or(header);
            inside = table == "dependencies";
            own_table = header
                .strip_prefix("dependencies.")
                .map(|name| name.trim_matches('"').to_owned());
            if let Some(name) = &own_table {
                names.insert(name.clone());
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        if let Some(alias) = &own_table {
            if key == "package" {
                aliases.insert(alias.clone());
                names.insert(value.trim().trim_matches('"').to_owned());
            }
            continue;
        }
        if !inside {
            continue;
        }
        let (name, field) = key.split_once('.').unwrap_or((key, ""));
        let package = if field == "package" {
            Some(value.trim().trim_matches('"'))
        } else if value.trim_start().starts_with('{') {
            renamed(value)
        } else {
            None
        };
        if package.is_some() {
            aliases.insert(name.to_owned());
        }
        let name = package.unwrap_or(name);
        if !name.is_empty() {
            names.insert(name.to_owned());
        }
    }
    names.retain(|name| !aliases.contains(name));
    names
}

/// The package a lock entry's dependency line names.
fn resolve<'a>(entry: &str, all: &'a [Locked]) -> Option<&'a Locked> {
    let mut words = entry.split(' ');
    let name = words.next()?;
    let version = words.next();
    let mut candidates = all
        .iter()
        .filter(|p| p.name == name && version.is_none_or(|v| p.version == v));
    let first = candidates.next()?;
    // A name with two versions is written with its version, and a version with two sources with
    // its source; the lock never leaves one ambiguous, so a second candidate means the line was
    // misread, and the misreading is the failure to report rather than a guess.
    if candidates.next().is_some() && !entry.contains('(') {
        return None;
    }
    Some(first)
}

/// The non-member packages reachable from [`ROOTS`] in `lock`, as `name version`.
///
/// `manifest` returns a member's `Cargo.toml`; the second value holds each entry that could not be
/// resolved, which is a failure of the reading rather than of the tree.
fn closure(
    lock: &str,
    manifest: &dyn Fn(&str) -> Option<String>,
) -> (BTreeMap<String, Locked>, Vec<String>) {
    closure_without(lock, manifest, None)
}

/// [`closure`], with the member `skipped` not entered: what the roots reach without it.
fn closure_without(
    lock: &str,
    manifest: &dyn Fn(&str) -> Option<String>,
    skipped: Option<&str>,
) -> (BTreeMap<String, Locked>, Vec<String>) {
    let all = packages(lock);
    let mut reached: BTreeMap<String, Locked> = BTreeMap::new();
    let mut members_seen = BTreeSet::new();
    let mut unresolved = Vec::new();
    let mut queue: Vec<&Locked> = ROOTS
        .iter()
        .filter_map(|root| all.iter().find(|p| p.name == *root && p.source.is_none()))
        .collect();
    while let Some(package) = queue.pop() {
        let normal = if package.source.is_none() {
            if skipped == Some(package.name.as_str()) || !members_seen.insert(package.name.clone())
            {
                continue;
            }
            let Some(text) = manifest(&package.name) else {
                unresolved.push(format!("{}: its Cargo.toml was not found", package.name));
                continue;
            };
            let names = normal_dependency_names(&text);
            // Every package the manifest names is one the lock lists for the member: a name that
            // is not was misread — a rename this reading did not see — and the packages behind it
            // would be skipped in silence.
            for name in &names {
                if !package
                    .dependencies
                    .iter()
                    .any(|entry| entry.split(' ').next() == Some(name.as_str()))
                {
                    unresolved.push(format!(
                        "{}: `{name}` names no package the lock lists for it",
                        package.name
                    ));
                }
            }
            Some(names)
        } else {
            let key = format!("{} {}", package.name, package.version);
            if reached.contains_key(&key) {
                continue;
            }
            reached.insert(key, package.clone());
            None
        };
        for entry in &package.dependencies {
            let name = entry.split(' ').next().unwrap_or(entry);
            if normal.as_ref().is_some_and(|names| !names.contains(name)) {
                continue;
            }
            match resolve(entry, &all) {
                Some(next) => queue.push(next),
                None => unresolved.push(format!("{}: `{entry}`", package.name)),
            }
        }
    }
    (reached, unresolved)
}

/// The two lists of `doc/stack.md`: the table's names with whether their row cites an ADR, and the
/// names the sentence after it gives as carrying none.
fn stack_lists(stack: &str) -> (BTreeMap<String, bool>, BTreeSet<String>) {
    let mut with_unsafe = BTreeMap::new();
    let mut without = BTreeSet::new();
    let Some(start) = stack.find(SECTION) else {
        return (with_unsafe, without);
    };
    let section = &stack[start + SECTION.len()..];
    let end = section
        .match_indices('\n')
        .map(|(at, _)| at)
        .find(|&at| section[at + 1..].starts_with('#'));
    let section = &section[..end.unwrap_or(section.len())];
    let mut in_none_list = false;
    for line in section.lines() {
        if let Some(row) = line.strip_prefix('|') {
            let first = row.split('|').next().unwrap_or_default();
            let cites = has_adr(row);
            for name in backticked(first) {
                with_unsafe.insert(name, cites);
            }
            in_none_list = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix(NONE_LIST) {
            in_none_list = true;
            without.extend(backticked(rest));
        } else if line.trim().is_empty() {
            in_none_list = false;
        } else if in_none_list {
            without.extend(backticked(line));
        }
    }
    (with_unsafe, without)
}

/// The section's table rows: each row's package names, and its "what reaches" text.
fn table_rows(stack: &str) -> Vec<(Vec<String>, String)> {
    let Some(start) = stack.find(SECTION) else {
        return Vec::new();
    };
    stack[start + SECTION.len()..]
        .lines()
        .take_while(|line| !line.starts_with('#'))
        .filter_map(|line| line.strip_prefix('|'))
        .filter_map(|row| {
            let mut cells = row.split('|');
            let names = backticked(cells.next()?);
            let reaches = cells.next()?.to_owned();
            (!names.is_empty()).then_some((names, reaches))
        })
        .collect()
}

/// What the confined rows say about where their packages run, against what the roots reach without
/// [`CONFINED_MEMBER`]: each confined row's package reached without it.
fn placement_findings(
    rows: &[(Vec<String>, String)],
    without_confined: &BTreeMap<String, Locked>,
    linked: &BTreeSet<&str>,
) -> Vec<String> {
    let outside: BTreeSet<&str> = without_confined.values().map(|p| p.name.as_str()).collect();
    let mut found = Vec::new();
    for (names, reaches) in rows {
        if !reaches.contains(CONFINED_ROW) {
            continue;
        }
        for name in names.iter().filter(|name| linked.contains(name.as_str())) {
            if outside.contains(name.as_str()) {
                found.push(format!(
                    "`{name}`'s row says it runs {CONFINED_ROW}, and pdf-syntax or pdf-model links \
                     it without {CONFINED_MEMBER}"
                ));
            }
        }
    }
    found
}

/// [`placement_findings`] for one lock, whose whole closure is `reached`.
fn placement_in(
    lock: &str,
    manifest: &dyn Fn(&str) -> Option<String>,
    rows: &[(Vec<String>, String)],
    reached: &BTreeMap<String, Locked>,
) -> Vec<String> {
    let (outside, _) = closure_without(lock, manifest, Some(CONFINED_MEMBER));
    let linked: BTreeSet<&str> = reached.values().map(|p| p.name.as_str()).collect();
    placement_findings(rows, &outside, &linked)
}

/// Whether a row names an ADR by number.
fn has_adr(row: &str) -> bool {
    row.match_indices("ADR ").any(|(at, _)| {
        row[at + 4..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count()
            == 4
    })
}

/// The words between backticks that could be a package's name.
fn backticked(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .map(str::to_owned)
        .collect()
}

/// What the two lists say against one closure: each package named in neither, each named in both,
/// and each table row that cites no ADR.
fn findings(
    reached: &BTreeMap<String, Locked>,
    with_unsafe: &BTreeMap<String, bool>,
    without: &BTreeSet<String>,
) -> Vec<String> {
    let mut found = Vec::new();
    let names: BTreeSet<&str> = reached.values().map(|p| p.name.as_str()).collect();
    for name in names {
        match (with_unsafe.get(name), without.contains(name)) {
            (None, false) => found.push(format!(
                "`{name}` is linked by pdf-syntax or pdf-model and named in neither list"
            )),
            (Some(_), true) => found.push(format!("`{name}` is named in both lists")),
            (Some(false), false) => found.push(format!("`{name}`'s row cites no ADR")),
            _ => {}
        }
    }
    found
}

/// `$CARGO_HOME`, or the default beside the home directory.
fn cargo_home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".cargo")))
}

/// Where a locked package's source is unpacked, if it is.
fn source_directory(home: &Path, package: &Locked) -> Option<PathBuf> {
    let source = package.source.as_deref()?;
    if source.starts_with("registry+") {
        let wanted = format!("{}-{}", package.name, package.version);
        return fs::read_dir(home.join("registry/src"))
            .ok()?
            .filter_map(Result::ok)
            .map(|index| index.path().join(&wanted))
            .find(|path| path.join("Cargo.toml").is_file());
    }
    let commit = source.rsplit_once('#')?.1;
    let short = commit.get(..7)?;
    let checkouts = fs::read_dir(home.join("git/checkouts")).ok()?;
    for repository in checkouts.filter_map(Result::ok) {
        let tree = repository.path().join(short);
        if tree.is_dir()
            && let Some(found) = member_named(&tree, &package.name, 3)
        {
            return Some(found);
        }
    }
    None
}

/// The directory under `tree` whose `Cargo.toml` declares the package `name`.
fn member_named(tree: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let manifest = fs::read_to_string(tree.join("Cargo.toml")).unwrap_or_default();
    let declares = manifest
        .lines()
        .any(|line| line.replace(' ', "") == format!("name=\"{name}\""));
    if declares && manifest.contains("[package]") {
        return Some(tree.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    fs::read_dir(tree)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .find_map(|path| member_named(&path, name, depth - 1))
}

/// The lines of a package's own Rust source that hold the word `unsafe` outside a line comment.
fn unsafe_lines(directory: &Path) -> usize {
    let mut count = 0;
    let mut stack = vec![directory.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let file_name = entry.file_name();
            if path.is_dir() {
                let skipped = ["tests", "benches", "examples", "fuzz", "target"];
                if !skipped.iter().any(|s| file_name == *s) {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = fs::read_to_string(&path).unwrap_or_default();
                count += unsafe_lines_in(&text);
            }
        }
    }
    count
}

/// The lines of one file's text whose code — not a comment, not a string or character literal —
/// holds the word `unsafe`.
///
/// Comments and literals are blanked by a small scanner rather than by a line's `//`, because a
/// crate that says `#![forbid(unsafe_code, reason = "`unsafe` goes elsewhere")]`, or that says in a
/// `/*!` block that it forbids unsafe code, is the crate this sweep must not mistake for one that
/// carries it. Raw strings are read as ordinary strings, which is right for every one without a
/// `"` inside it.
fn unsafe_lines_in(text: &str) -> usize {
    code_of(text)
        .lines()
        .filter(|line| holds_unsafe(line))
        .count()
}

/// `text` with every comment and every literal's contents replaced by spaces, newlines kept.
fn code_of(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut code = String::with_capacity(text.len());
    let mut at = 0;
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    while let Some(&c) = chars.get(at) {
        let next = chars.get(at + 1).copied();
        if c == '/' && next == Some('/') {
            while let Some(&c) = chars.get(at) {
                if c == '\n' {
                    break;
                }
                code.push(' ');
                at += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0usize;
            while let Some(&c) = chars.get(at) {
                let next = chars.get(at + 1).copied();
                if c == '/' && next == Some('*') {
                    depth += 1;
                    code.push_str("  ");
                    at += 2;
                } else if c == '*' && next == Some('/') {
                    depth -= 1;
                    code.push_str("  ");
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    code.push(blank(c));
                    at += 1;
                }
            }
        } else if c == '"' {
            code.push(' ');
            at += 1;
            while let Some(&c) = chars.get(at) {
                at += 1;
                if c == '\\' {
                    code.push(' ');
                    if let Some(&escaped) = chars.get(at) {
                        code.push(blank(escaped));
                        at += 1;
                    }
                    continue;
                }
                code.push(blank(c));
                if c == '"' {
                    break;
                }
            }
        } else if c == '\'' && (chars.get(at + 2) == Some(&'\'') || next == Some('\\')) {
            // A character literal, `'x'` or `'\x…'`; a lifetime has no closing quote two along.
            code.push(' ');
            at += 1;
            while let Some(&c) = chars.get(at) {
                at += 1;
                code.push(' ');
                if c == '\\' {
                    at += 1;
                    code.push(' ');
                } else if c == '\'' {
                    break;
                }
            }
        } else {
            code.push(c);
            at += 1;
        }
    }
    code
}

/// Whether one line of code holds the word `unsafe`.
fn holds_unsafe(code: &str) -> bool {
    code.match_indices("unsafe").any(|(at, word)| {
        let before = code[..at].chars().next_back();
        let after = code[at + word.len()..].chars().next();
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !part(before) && !part(after)
    })
}

/// A member's `Cargo.toml`, found under `crates/` or `tools/` by its declared name.
fn member_manifest(root: &Path, name: &str) -> Option<String> {
    ["crates", "tools"].iter().find_map(|parent| {
        let text = fs::read_to_string(root.join(parent).join(name).join("Cargo.toml")).ok()?;
        text.contains(&format!("name = \"{name}\"")).then_some(text)
    })
}

#[test]
fn every_package_the_document_process_links_is_named_in_the_stack_with_its_unsafe() {
    let root = conformance::workspace_root();
    let stack = fs::read_to_string(root.join("doc/stack.md")).unwrap_or_default();
    let (with_unsafe, without) = stack_lists(&stack);
    let manifest = |name: &str| member_manifest(&root, name);
    let rows = table_rows(&stack);
    let mut found = Vec::new();
    let mut union: BTreeMap<String, Locked> = BTreeMap::new();
    for lock_path in ["Cargo.lock", "fuzz/Cargo.lock"] {
        let lock = fs::read_to_string(root.join(lock_path)).unwrap_or_default();
        let (reached, unresolved) = closure(&lock, &manifest);
        let placed = placement_in(&lock, &manifest, &rows, &reached);
        found.extend(placed.into_iter().map(|f| format!("{lock_path}: {f}")));
        println!(
            "{lock_path}: {} package(s) reached from {}",
            reached.len(),
            ROOTS.join(" and ")
        );
        assert!(
            reached.len() > 20,
            "{lock_path}: the closure read {} package(s) — a clean answer over an empty population \
             is a sentence about the sweep",
            reached.len()
        );
        found.extend(
            unresolved
                .into_iter()
                .map(|u| format!("{lock_path}: unresolved {u}")),
        );
        found.extend(
            findings(&reached, &with_unsafe, &without)
                .into_iter()
                .map(|f| format!("{lock_path}: {f}")),
        );
        union.extend(reached);
    }

    let linked: BTreeSet<&str> = union.values().map(|p| p.name.as_str()).collect();
    for name in with_unsafe.keys().chain(&without) {
        if !linked.contains(name.as_str()) {
            found.push(format!(
                "`{name}` is named in doc/stack.md's lists and linked by neither root in either lock"
            ));
        }
    }

    let mut unchecked = Vec::new();
    if let Some(home) = cargo_home() {
        for package in union.values() {
            let Some(directory) = source_directory(&home, package) else {
                unchecked.push(format!("{} {}", package.name, package.version));
                continue;
            };
            let lines = unsafe_lines(&directory);
            let listed_with = with_unsafe.contains_key(&package.name);
            println!(
                "  {:>5}  {} {}{}",
                lines,
                package.name,
                package.version,
                if listed_with {
                    ""
                } else {
                    "  (named as carrying none)"
                }
            );
            if lines > 0 && !listed_with && without.contains(&package.name) {
                found.push(format!(
                    "`{}` {} is named as carrying no `unsafe` and its source has {lines} line(s) of it",
                    package.name, package.version
                ));
            }
            if lines == 0 && listed_with && !other_version_has_unsafe(&home, &union, package) {
                found.push(format!(
                    "`{}` {} is in the table and its source has no `unsafe`: move it to the list of \
                     those with none",
                    package.name, package.version
                ));
            }
        }
    }
    println!(
        "{} package(s) linked, {} named with `unsafe`, {} named without; source not on this \
         machine, so checked by name only: {}",
        union.len(),
        with_unsafe.len(),
        without.len(),
        if unchecked.is_empty() {
            "none".to_owned()
        } else {
            unchecked.join(", ")
        }
    );
    assert!(
        found.is_empty(),
        "doc/stack.md's accounting of the document process's `unsafe` disagrees with the lock \
         (ADR 4260; doc/questions/A1129):\n  {}",
        found.join("\n  ")
    );
}

/// Whether another locked version of the same package carries `unsafe`: a name in the table stands
/// for every version linked, so one clean version beside one that is not is no finding.
fn other_version_has_unsafe(
    home: &Path,
    union: &BTreeMap<String, Locked>,
    package: &Locked,
) -> bool {
    union.values().any(|other| {
        other.name == package.name
            && other.version != package.version
            && source_directory(home, other).is_some_and(|dir| unsafe_lines(&dir) > 0)
    })
}

/// A lock and a stack planted with one package each list misses, one named in both, one row
/// without an ADR, and a member's test dependency that must not count (trap 13).
/// A row that claims the confinement for a package the document process links is named, against
/// the real lock and stack (trap 13): `flate2`, which `pdf-syntax` links, planted in the confined
/// row, beside the confined row's own packages, which are not named.
#[test]
fn a_row_on_the_wrong_side_of_the_confinement_is_named() {
    let root = conformance::workspace_root();
    let stack = fs::read_to_string(root.join("doc/stack.md")).unwrap_or_default();
    let lock = fs::read_to_string(root.join("Cargo.lock")).unwrap_or_default();
    let manifest = |name: &str| member_manifest(&root, name);
    let (reached, _) = closure(&lock, &manifest);
    let (outside, _) = closure_without(&lock, &manifest, Some(CONFINED_MEMBER));
    let linked: BTreeSet<&str> = reached.values().map(|p| p.name.as_str()).collect();
    let rows = table_rows(&stack);
    assert!(
        placement_findings(&rows, &outside, &linked).is_empty(),
        "the real stack is clean, or the plants below prove nothing"
    );
    let confined: Vec<String> = rows
        .iter()
        .filter(|(_, reaches)| reaches.contains(CONFINED_ROW))
        .flat_map(|(names, _)| names.clone())
        .filter(|name| linked.contains(name.as_str()))
        .collect();
    assert!(!confined.is_empty(), "the stack has a confined row");

    let mut planted = rows.clone();
    planted.push((
        vec!["flate2".to_owned()],
        format!("a plant, {CONFINED_ROW}"),
    ));
    let found = placement_findings(&planted, &outside, &linked);
    assert_eq!(
        found,
        [format!(
            "`flate2`'s row says it runs {CONFINED_ROW}, and pdf-syntax or pdf-model links it \
             without {CONFINED_MEMBER}"
        )],
        "the plant alone is named"
    );
}

#[test]
fn the_sweep_names_each_planted_omission() {
    let lock = "version = 4\n\n\
        [[package]]\nname = \"pdf-syntax\"\nversion = \"0.1.0\"\ndependencies = [\n \"flate2\",\n \"proptest\",\n]\n\n\
        [[package]]\nname = \"pdf-model\"\nversion = \"0.1.0\"\ndependencies = [\n \"pdf-syntax\",\n \"rayon\",\n]\n\n\
        [[package]]\nname = \"flate2\"\nversion = \"1.1.9\"\nsource = \"registry+x\"\ndependencies = [\n \"zlib-rs\",\n \"miniz_oxide\",\n]\n\n\
        [[package]]\nname = \"zlib-rs\"\nversion = \"0.6.9\"\nsource = \"registry+x\"\n\n\
        [[package]]\nname = \"miniz_oxide\"\nversion = \"0.8.9\"\nsource = \"registry+x\"\n\n\
        [[package]]\nname = \"rayon\"\nversion = \"1.12.0\"\nsource = \"registry+x\"\n\n\
        [[package]]\nname = \"proptest\"\nversion = \"1.0.0\"\nsource = \"registry+x\"\n";
    let manifest = |name: &str| match name {
        "pdf-syntax" => Some(
            "[package]\nname = \"pdf-syntax\"\n\n[dependencies]\nflate2.workspace = true\n\n\
             [dev-dependencies]\nproptest = \"1\"\n"
                .to_owned(),
        ),
        "pdf-model" => Some(
            "[dependencies]\npdf-syntax.workspace = true\n\n\
             [target.'cfg(unix)'.dependencies]\nrayon = { workspace = true }\n"
                .to_owned(),
        ),
        _ => None,
    };
    let (reached, unresolved) = closure(lock, &manifest);
    assert!(unresolved.is_empty(), "{unresolved:?}");
    let names: Vec<&str> = reached.values().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        ["flate2", "miniz_oxide", "rayon", "zlib-rs"],
        "a member's dev-dependency is not linked; a target table's dependency is"
    );
    let stack = format!(
        "{SECTION}\n\n| package | what reaches it | ADR |\n|---|---|---|\n\
         | `flate2`, `zlib-rs` | every Flate stream | ADR 4260 |\n| `rayon` | nothing | none |\n\n\
         {NONE_LIST}: `flate2`.\n\n## Next\n\n| `miniz_oxide` | outside the section | ADR 0001 |\n"
    );
    let (with_unsafe, without) = stack_lists(&stack);
    assert_eq!(
        findings(&reached, &with_unsafe, &without),
        [
            "`flate2` is named in both lists",
            "`miniz_oxide` is linked by pdf-syntax or pdf-model and named in neither list",
            "`rayon`'s row cites no ADR",
        ]
    );
}

/// **A renamed dependency is entered by its package** (review 2474-G08): the lock lists `real`,
/// which the manifest names as `alias` in each of Cargo's three spellings, and `real`'s own
/// dependency is reached through it. A key the lock lists no package for — the shape a rename in
/// the workspace's own table leaves in a member — is said as unresolved rather than skipped.
#[test]
fn a_renamed_dependency_is_entered_by_its_package() {
    let lock = "version = 4\n\n\
        [[package]]\nname = \"pdf-syntax\"\nversion = \"0.1.0\"\ndependencies = [\n \"real\",\n]\n\n\
        [[package]]\nname = \"pdf-model\"\nversion = \"0.1.0\"\ndependencies = [\n \"pdf-syntax\",\n \"other\",\n \"third\",\n]\n\n\
        [[package]]\nname = \"real\"\nversion = \"1.0.0\"\nsource = \"registry+x\"\ndependencies = [\n \"beneath\",\n]\n\n\
        [[package]]\nname = \"beneath\"\nversion = \"0.1.0\"\nsource = \"registry+x\"\n\n\
        [[package]]\nname = \"other\"\nversion = \"2.0.0\"\nsource = \"registry+x\"\n\n\
        [[package]]\nname = \"third\"\nversion = \"3.0.0\"\nsource = \"registry+x\"\n";
    for spelling in [
        "[dependencies]\nalias = { package = \"real\", version = \"1\" }\n",
        "[dependencies]\nalias.package = \"real\"\nalias.version = \"1\"\n",
        "[dependencies.alias]\npackage = \"real\"\nversion = \"1\"\n",
    ] {
        let manifest = |name: &str| match name {
            "pdf-syntax" => Some(spelling.to_owned()),
            "pdf-model" => Some(
                "[dependencies]\npdf-syntax.workspace = true\nother = \"2\"\n\
                 [dependencies.third]\nversion = \"3\"\n"
                    .to_owned(),
            ),
            _ => None,
        };
        let (reached, unresolved) = closure(lock, &manifest);
        assert!(unresolved.is_empty(), "{spelling}: {unresolved:?}");
        let names: Vec<&str> = reached.values().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["beneath", "other", "real", "third"], "{spelling}");
    }
    let manifest = |name: &str| match name {
        "pdf-syntax" => Some("[dependencies]\nalias.workspace = true\n".to_owned()),
        "pdf-model" => Some("[dependencies]\npdf-syntax.workspace = true\n".to_owned()),
        _ => None,
    };
    let (_, unresolved) = closure(lock, &manifest);
    assert_eq!(
        unresolved,
        ["pdf-syntax: `alias` names no package the lock lists for it"]
    );
}

#[test]
fn the_scan_reads_code_and_not_comments_or_literals() {
    let text = "pub unsafe fn f() {}\n\
        #![forbid(unsafe_code)]\n\
        #![forbid(unsafe_code, reason = \"`unsafe` goes in `cmov`\")]\n\
        // unsafe { here }\n\
        /// nothing unsafe\n\
        /*! The library forbids\n unsafe code. /* nested */ unsafe */\n\
        let quote = '\"'; let tick = '\\''; fn f<'a>(x: &'a u8) {}\n\
        #![deny(unsafe_op_in_unsafe_fn)]\n\
        (Keyword(\"unsafe\"), SetState(&BLOCK)),\n\
            unsafe { ptr.read() }\n";
    assert_eq!(
        unsafe_lines_in(text),
        2,
        "the first line and the last are code; every other `unsafe` is a comment, a literal or \
         part of a longer word:\n{}",
        code_of(text)
    );
}
