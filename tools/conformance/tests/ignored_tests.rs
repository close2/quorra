//! Every `#[ignore]`d test is run by a line of `tools/batch.sh`'s `gates()` or of the owner's CI, or
//! says beside itself why nothing runs it.
//!
//! Not a conformance question; it lives here for `sandbox_gates.rs`'s reason — this is the crate
//! whose gates read the repository's own files rather than a PDF.
//!
//! # What it guards
//!
//! A test marked `#[ignore]` is invisible to `cargo nextest run --workspace`, so a list somebody
//! wrote is the only thing that runs it, and a test in no list is run when somebody remembers. Five
//! walks were red on `main` for up to sixteen days that way (ADR 10310). `gates()` is the one list a
//! merge owes: `tools/batch.sh gates --train` chooses from it and from nothing else, so a test that
//! stands in it cannot be left out without a reason printed.
//!
//! The question is asked of each **test** rather than of each file (ADR 10312), because a file can
//! hold a walk a line runs beside one that line's filter leaves out, a module of a suite is in no
//! line under its own name, and a unit test under `src/` is reached by `--lib` alone.
//!
//! # The excuse
//!
//! A probe a person reads, a clock, or a walk over data no checkout can hold is not a gate, and says
//! so in a line beginning [`EXCUSE`] with its reason: directly above the test, or before the file's
//! first item for every test in it. A forgetting and a decision look identical from outside the
//! file, and writing the reason down is what tells them apart. An excuse on a test a line does run
//! has outlived its fact, and fails too.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot read its own repository has not found a defect, and \
              reporting that as one would be worse than stopping"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The attribute, in two pieces so that a scanner of this tree does not find it here.
const IGNORED: &str = concat!("#[", "ignore");

/// The line an ignored test nothing runs carries, with the reason after the colon.
const EXCUSE: &str = concat!("// not a gate", ":");

/// The directories a workspace member stands in.
const MEMBERS: [&str; 3] = ["crates", "raster/crates", "tools"];

fn repository_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

/// One ignored test, as its file states it.
#[derive(Debug, PartialEq, Eq)]
struct Ignored {
    /// The function's name, behind the inline modules it stands in.
    path: String,
    /// The reason after [`EXCUSE`], where the test or its file gives one.
    excuse: Option<String>,
}

/// The ignored tests a source file declares.
///
/// The attribute is matched where an attribute is, at the start of a line, with a `#[test]` between
/// it and the item before: a sentence about the attribute starts with `//`, one planted in a string
/// for a reader's own test has the string's `\n` after it, and `#[cfg_attr(miri, ignore)]`
/// ignores a test under Miri alone.
fn ignored_tests(text: &str) -> Vec<Ignored> {
    let excuse_in = |lines: &[&str]| {
        lines
            .iter()
            .find_map(|line| line.trim().strip_prefix(EXCUSE))
            .map(|reason| reason.trim().to_owned())
    };
    let lines: Vec<&str> = text.lines().collect();
    let head = lines
        .iter()
        .position(|line| {
            ["use ", "mod ", "fn ", "#![", "const "]
                .iter()
                .any(|item| line.starts_with(item))
        })
        .unwrap_or(0);
    let whole_file = excuse_in(lines.get(..head).unwrap_or_default());
    let mut found = Vec::new();
    let mut module = String::new();
    let mut item_from = 0_usize;
    for (at, line) in lines.iter().enumerate() {
        let code = line.trim();
        // One level of inline modules is what this tree writes: `mod tests {`, closed at the margin.
        if let Some(name) = line
            .trim_start_matches("pub(crate) ")
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(" {"))
        {
            module = format!("{name}::");
            item_from = at.saturating_add(1);
        } else if *line == "}" {
            module.clear();
        }
        if code == "}" {
            item_from = at.saturating_add(1);
        }
        let Some(name) = code
            .trim_start_matches("async ")
            .strip_prefix("fn ")
            .and_then(|rest| rest.split_once('('))
            .map(|(name, _)| name)
        else {
            continue;
        };
        let before = lines.get(item_from..at).unwrap_or_default();
        item_from = at.saturating_add(1);
        let carries = |attribute: &str| {
            before.iter().any(|line| {
                let line = line.trim();
                line.starts_with(attribute) && !line.contains("\\n")
            })
        };
        if carries("#[test]") && carries(IGNORED) {
            found.push(Ignored {
                path: format!("{module}{name}"),
                excuse: excuse_in(before).or_else(|| whole_file.clone()),
            });
        }
    }
    found
}

/// A line that runs ignored tests: which binary of which package, and which of its tests.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    package: String,
    /// The `--test` target, or `None` for the package's own unit tests (`--lib`).
    target: Option<String>,
    filters: Vec<String>,
    skips: Vec<String>,
}

impl Line {
    /// Whether the line's filters let the test at `path` run, as the test harness reads them.
    fn takes(&self, path: &str) -> bool {
        (self.filters.is_empty() || self.filters.iter().any(|filter| path.contains(filter)))
            && !self.skips.iter().any(|skip| path.contains(skip))
    }
}

/// The lines of a script that run ignored tests: a command continued with `\` is one line, and a
/// `for t in …; do` loop's `$t` is each of its words.
fn lines_running_ignored(text: &str) -> Vec<Line> {
    let mut found = Vec::new();
    let mut looped: Vec<String> = Vec::new();
    let joined = text.replace("\\\n", " ");
    for line in joined.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let line = if let Some(rest) = line.strip_prefix("for t in ")
            && let Some((words, body)) = rest.split_once(';')
        {
            looped = words.split_whitespace().map(str::to_owned).collect();
            body
        } else {
            line
        };
        let Some(at) = line.find("cargo test ") else {
            continue;
        };
        let words: Vec<&str> = line
            .get(at..)
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .take_while(|word| !word.starts_with('#'))
            .collect();
        let Some(split) = words.iter().position(|word| *word == "--") else {
            continue;
        };
        let (cargo, harness) = words.split_at(split);
        if !harness.contains(&"--ignored") && !harness.contains(&"--include-ignored") {
            continue;
        }
        let after = |flag: &str| {
            cargo
                .windows(2)
                .filter(move |pair| pair.first() == Some(&flag))
                .filter_map(|pair| pair.get(1))
                .map(|word| word.trim_matches('"').to_owned())
                .collect::<Vec<_>>()
        };
        let (mut filters, mut skips) = (Vec::new(), Vec::new());
        let mut rest = harness.iter().skip(1);
        while let Some(word) = rest.next() {
            match *word {
                "--skip" => skips.extend(rest.next().map(|skip| (*skip).to_owned())),
                "--test-threads" => drop(rest.next()),
                flag if flag.starts_with("--") => {}
                filter => filters.push(filter.trim_matches(['"', '\'']).to_owned()),
            }
        }
        let mut targets: Vec<Option<String>> = Vec::new();
        for target in after("--test") {
            if target == "$t" {
                targets.extend(looped.iter().cloned().map(Some));
            } else {
                targets.push(Some(target));
            }
        }
        if cargo.contains(&"--lib") {
            targets.push(None);
        }
        for package in after("-p") {
            for target in &targets {
                found.push(Line {
                    package: package.clone(),
                    target: target.clone(),
                    filters: filters.clone(),
                    skips: skips.clone(),
                });
            }
        }
    }
    found
}

/// The body of `tools/batch.sh`'s `gates()`: the merge's list, and not the tool's other commands.
fn gates_body(script: &str) -> &str {
    script
        .split_once("\ngates() {\n")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map_or("", |(body, _)| body)
}

/// The module files a test binary is built from, each with the module path its tests run under:
/// `root` itself, and every `mod name;` it reaches, a `#[path = "…"]` followed.
fn modules_of(root: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut waiting = vec![(root.to_owned(), String::new(), true)];
    while let Some((file, prefix, is_root)) = waiting.pop() {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let beside = file.parent().unwrap_or(root).to_owned();
        let stem = file.file_stem().unwrap_or_default().to_owned();
        let inside = if is_root || stem == "mod" {
            beside.clone()
        } else {
            beside.join(stem)
        };
        let mut stated: Option<String> = None;
        for line in text.lines().map(str::trim) {
            if let Some(path) = line
                .strip_prefix("#[path = \"")
                .and_then(|rest| rest.strip_suffix("\"]"))
            {
                stated = Some(path.to_owned());
                continue;
            }
            if let Some(name) = line
                .trim_start_matches("pub ")
                .strip_prefix("mod ")
                .and_then(|rest| rest.strip_suffix(';'))
            {
                let next = stated.take().map_or_else(
                    || {
                        let flat = inside.join(format!("{name}.rs"));
                        if flat.is_file() {
                            flat
                        } else {
                            inside.join(name).join("mod.rs")
                        }
                    },
                    |path| beside.join(path),
                );
                waiting.push((next, format!("{prefix}{name}::"), false));
            }
            if line.starts_with("fn ") || line.starts_with("mod ") {
                stated = None;
            }
        }
        found.push((file, prefix));
    }
    found
}

/// The module path a file under a package's `src/` has: `src/fonts/pack.rs` is `fonts::pack::`.
fn unit_test_prefix(inside_src: &str) -> String {
    let stem = inside_src.trim_end_matches(".rs");
    let stem = stem.strip_suffix("/mod").unwrap_or(stem);
    if stem == "lib" || stem == "main" {
        String::new()
    } else {
        format!("{}::", stem.replace('/', "::"))
    }
}

/// The package a source path belongs to, and its path inside it.
fn package_of(path: &str) -> Option<(&str, &str, &str)> {
    MEMBERS.iter().find_map(|members| {
        let (package, inside) = path
            .strip_prefix(members)?
            .strip_prefix('/')?
            .split_once('/')?;
        Some((*members, package, inside))
    })
}

/// Every Rust source the tree holds or is about to, relative to the repository root.
fn sources(root: &Path) -> BTreeSet<String> {
    let listed = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
        ])
        .args(["crates/*.rs", "raster/*.rs", "tools/*.rs"])
        .output()
        .expect("git is on the path wherever this workspace builds");
    assert!(
        listed.status.success(),
        "the index could not be listed, so this gate can say nothing"
    );
    String::from_utf8_lossy(&listed.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_ignored_test_is_run_by_the_merge_s_list_or_says_why_it_is_not() {
    let root = repository_root();
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
    };
    let gates = lines_running_ignored(gates_body(&read("tools/batch.sh")));
    let ci = lines_running_ignored(&read(".github/workflows/ci.yml"));
    assert!(
        gates.len() > 20 && ci.len() > 2,
        "{} line(s) of gates() and {} of ci.yml run ignored tests, so the lists were not read",
        gates.len(),
        ci.len()
    );

    // Every module a line's test binary is built from, with the path its tests run under.
    let lines: Vec<(&Line, Vec<(PathBuf, String)>)> = gates
        .iter()
        .chain(&ci)
        .map(|line| {
            let modules = line.target.as_ref().map_or_else(Vec::new, |target| {
                MEMBERS
                    .iter()
                    .map(|members| root.join(members).join(&line.package).join("tests"))
                    .flat_map(|tests| {
                        [
                            tests.join(format!("{target}.rs")),
                            tests.join(target).join("main.rs"),
                        ]
                    })
                    .find(|path| path.is_file())
                    .map_or_else(Vec::new, |path| modules_of(&path))
            });
            (line, modules)
        })
        .collect();

    let (mut population, mut run) = (0_usize, 0_usize);
    let (mut unrun, mut spent) = (Vec::new(), Vec::new());
    let mut idle: BTreeSet<usize> = (0..lines.len()).collect();
    for path in sources(root) {
        let Some((_, package, inside)) = package_of(&path) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue;
        };
        for test in ignored_tests(&text) {
            population = population.saturating_add(1);
            let mut taken = false;
            for (at, (line, modules)) in lines.iter().enumerate() {
                if line.package != package {
                    continue;
                }
                let prefix = match &line.target {
                    None => inside.strip_prefix("src/").map(unit_test_prefix),
                    Some(_) => modules
                        .iter()
                        .find(|(file, _)| *file == root.join(&path))
                        .map(|(_, prefix)| prefix.clone()),
                };
                if prefix.is_some_and(|prefix| line.takes(&format!("{prefix}{}", test.path))) {
                    taken = true;
                    idle.remove(&at);
                }
            }
            match (taken, test.excuse) {
                (true, None) => run = run.saturating_add(1),
                (true, Some(excuse)) => spent.push(format!("{path}: {}: {excuse}", test.path)),
                (false, Some(_)) => {}
                (false, None) => unrun.push(format!("{path}: {}", test.path)),
            }
        }
    }
    assert!(
        population > 50 && run > 30,
        "{population} ignored tests found and {run} of them run by a line, so this check measures \
         nothing: the listing or the attribute's match stopped working"
    );
    let idle: Vec<String> = idle
        .iter()
        .filter_map(|&at| lines.get(at))
        .map(|(line, _)| format!("-p {} {:?} {:?}", line.package, line.target, line.filters))
        .collect();
    assert!(
        idle.is_empty(),
        "these lines run no ignored test, so they are green having checked nothing: {idle:?}"
    );
    assert!(
        spent.is_empty(),
        "these tests say they are not a gate and a line runs them, so the excuse has outlived its \
         fact; delete the `{EXCUSE}` line or the gate's:\n{}",
        spent.join("\n")
    );
    assert!(
        unrun.is_empty(),
        "nothing but memory runs these ignored tests. Give each a `run` line in tools/batch.sh's \
         gates(), which `gates --train` then chooses for every merge that owes it, or a line \
         beginning `{EXCUSE}` above it with a reason a reader can check:\n{}",
        unrun.join("\n")
    );
}

/// Every line of `doc/todo/02` section 2's sequence is a line the merge runs, so that a walk a round
/// is told to run cannot be one `gates --train` has never heard of.
#[test]
fn every_line_of_the_sequence_is_in_the_merge_s_list() {
    let root = repository_root();
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
    };
    let merge: BTreeSet<(String, Option<String>)> =
        lines_running_ignored(gates_body(&read("tools/batch.sh")))
            .into_iter()
            .map(|line| (line.package, line.target))
            .collect();
    let document = read("doc/todo/02-every-round.md");
    let fenced: String = document
        .split("\n```")
        .filter_map(|block| block.strip_prefix("sh\n"))
        .collect::<Vec<_>>()
        .join("\n");
    let sequence = lines_running_ignored(&fenced);
    assert!(
        sequence.len() > 20,
        "the sequence was not read: {sequence:?}"
    );
    let missing: Vec<String> = sequence
        .into_iter()
        .filter(|line| !merge.contains(&(line.package.clone(), line.target.clone())))
        .map(|line| format!("-p {} {:?}", line.package, line.target))
        .collect();
    assert!(
        missing.is_empty(),
        "doc/todo/02 names these walks and tools/batch.sh's gates() does not run them, so no merge \
         owes them: {missing:?}"
    );
}

/// The readers' own calibration: planted defects of each shape the check above rests on.
#[test]
fn the_readers_find_what_is_planted() {
    let planted = format!(
        "//! Prose about `{IGNORED}]`.\n\nuse a::B;\n\n/// Walks.\n#[test]\n{IGNORED} = \"corpus\"]\n\
         fn walk() {{\n    one();\n}}\n\n#[test]\nfn plain() {{\n}}\n\nmod tests {{\n    {EXCUSE} a clock\n    \
         #[test]\n    {IGNORED}]\n    fn timed() {{\n    }}\n\n    #[test]\n    #[cfg_attr(miri, \
         ignore = \"slow\")]\n    fn under_miri() {{\n    }}\n}}\n"
    );
    assert_eq!(
        ignored_tests(&planted),
        [
            Ignored {
                path: "walk".to_owned(),
                excuse: None
            },
            Ignored {
                path: "tests::timed".to_owned(),
                excuse: Some("a clock".to_owned())
            },
        ]
    );
    let whole = format!("//! A file.\n{EXCUSE} streams no tree holds\n{planted}");
    assert!(
        ignored_tests(&whole)
            .iter()
            .all(|test| test.excuse.is_some()),
        "a reason before the first item is every test's in the file"
    );

    let script = "x() {\n    cargo test -p outside --test a -- --ignored\n}\ngates() {\n    # cargo test \
                  -p prose --test b -- --ignored\n    for t in c d; do\n        run \"t2-$t\" cargo test -p \
                  walks --test \"$t\" -- --ignored --nocapture; done\n    run t3-e env A=1 \\\n        cargo \
                  test -p units --lib -- --ignored fonts::pack --skip slow\n    run t2-f cargo test -p \
                  plain --test g -- --nocapture\n}\n";
    let lines = lines_running_ignored(gates_body(script));
    let named: Vec<(&str, Option<&str>)> = lines
        .iter()
        .map(|line| (line.package.as_str(), line.target.as_deref()))
        .collect();
    assert_eq!(
        named,
        [("walks", Some("c")), ("walks", Some("d")), ("units", None)]
    );
    let units = lines.last().expect("the third line was read");
    assert!(units.takes("fonts::pack::tests::a_digest"));
    assert!(
        !units.takes("fonts::pack::tests::a_slow_one"),
        "a `--skip` is obeyed"
    );
    assert!(!units.takes("fonts::face::tests::a_digest"), "and a filter");
    assert_eq!(unit_test_prefix("fonts/pack.rs"), "fonts::pack::");
    assert_eq!(unit_test_prefix("lib.rs"), "");
}
