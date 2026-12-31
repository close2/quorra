//! `fuzz/seeds.sh`'s `x509` arm seeds every certificate this tree's fixture modules state.
//!
//! # What it guards
//!
//! `fuzz/seed_x509.py`'s third route reads the certificates the signature crate's `fixtures` modules
//! state in hexadecimal, and those are the only inputs that reach `dsa::verify` and the curve arms
//! of `ecdsa` and `eddsa` (`doc/verify.md`, under `x509`). The arm names the sources it hands the
//! seeder, so a fixture module that moves out of them seeds nothing, and the seeder's summary line
//! reports a smaller figure with nothing failing.
//!
//! The arm is run for real, from a byte copy of `fuzz/` in a temporary tree whose `crates` is a
//! link to this workspace's, so the documents the recipe also walks are absent and the run reads
//! the fixtures alone. The figure it reports is compared with the certificate constants counted
//! here, from the tree, by the naming rule `seed_x509.py`'s `FIXTURE` states.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../test-support/scratch_dir.rs"]
mod scratch_dir;
use scratch_dir::ScratchDir;

/// The workspace root, canonical, since the temporary tree links to its `crates`.
fn root() -> std::io::Result<PathBuf> {
    fs::canonicalize(conformance::workspace_root())
}

/// Every `.rs` file under `dir`, recursively.
fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            out.push(path);
        }
    }
}

/// The distinct certificates the tree's sources state as a `&str` constant of hexadecimal whose
/// name holds `CERTIFICATE`, each as its lowercase hexadecimal digits, with the file that states it.
fn fixture_certificates(root: &Path) -> BTreeSet<(String, String)> {
    let mut sources = Vec::new();
    rust_sources(&root.join("crates"), &mut sources);
    let mut found = BTreeSet::new();
    for path in sources {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut rest = text.as_str();
        while let Some(at) = rest.find("CERTIFICATE") {
            rest = &rest[at..];
            let declaration = rest.split_once(": &str = \"").filter(|(name, _)| {
                name.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            });
            let Some((_, body)) = declaration else {
                rest = &rest["CERTIFICATE".len()..];
                continue;
            };
            let Some((value, after)) = body.split_once('"') else {
                break;
            };
            // A certificate is stated in hexadecimal, split across lines by `\` continuations; a
            // value with any other character is a constant about certificates and not one, such as
            // the command-line word `--recipient-certificate` (ADR 2822).
            if !value
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c.is_ascii_whitespace() || c == '\\')
            {
                rest = after;
                continue;
            }
            let digits: String = value
                .chars()
                .filter(char::is_ascii_hexdigit)
                .map(|c| c.to_ascii_lowercase())
                .collect();
            let file = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            found.insert((digits, file));
            rest = after;
        }
    }
    found
}

/// The number before `label` in the seeder's summary line.
fn figure_before(summary: &str, label: &str) -> Option<usize> {
    let before = summary.split(label).next()?;
    before.split_whitespace().last()?.parse().ok()
}

/// A tree with nothing in it but `fuzz/`'s recipes and the crates they read, and where its `fuzz/` is.
fn a_copy_of_the_recipes(root: &Path) -> std::io::Result<(ScratchDir, PathBuf)> {
    let tree = ScratchDir::new("fuzz-seeds");
    let fuzz = tree.join("fuzz");
    fs::create_dir_all(&fuzz)?;
    for entry in fs::read_dir(root.join("fuzz"))? {
        let entry = entry?;
        let path = entry.path();
        let copied = path.extension().is_some_and(|extension| extension == "py")
            || path
                .file_name()
                .is_some_and(|name| name == "seeds.sh" || name == "Cargo.toml");
        if copied {
            fs::copy(&path, fuzz.join(entry.file_name()))?;
        }
    }
    std::os::unix::fs::symlink(root.join("crates"), tree.join("crates"))?;
    Ok((tree, fuzz))
}

/// A target named alone is seeded where the script says it seeds, and is no root of that name with
/// every target in it (ADR 11458).
#[test]
fn a_target_named_alone_is_seeded_into_the_default_root() {
    let root = root().expect("the workspace root resolves");
    let (tree, fuzz) = a_copy_of_the_recipes(&root).expect("the recipes copy");
    let output = Command::new("bash")
        .arg(fuzz.join("seeds.sh"))
        .arg("x509")
        .current_dir(&tree)
        .output()
        .expect("bash runs the copied fuzz/seeds.sh");
    assert!(output.status.success(), "{output:?}");
    let names = |directory: &Path| -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .expect("the directory is readable")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&fuzz.join("corpus")), ["x509"]);
    assert_ne!(names(&fuzz.join("corpus/x509")), Vec::<String>::new());
    assert_eq!(names(&tree), ["crates", "fuzz"], "nothing where it was run");
}

/// A seed run with no documents reaches every fixture certificate, and only by the fixture route.
#[test]
fn the_x509_arm_seeds_every_fixture_certificate() {
    let root = root().expect("the workspace root resolves");
    let expected = fixture_certificates(&root);
    let distinct: BTreeSet<&String> = expected.iter().map(|(digits, _)| digits).collect();
    assert!(
        !distinct.is_empty(),
        "no `…CERTIFICATE…: &str` constant under crates/, so this test counts nothing"
    );

    let (_scratch, fuzz) = a_copy_of_the_recipes(&root).expect("the recipes copy");
    let tree = fuzz.parent().expect("fuzz/ stands in a tree");

    let output = Command::new("bash")
        .arg(fuzz.join("seeds.sh"))
        .arg(tree.join("out"))
        .arg("x509")
        .output()
        .expect("bash runs the copied fuzz/seeds.sh");
    let seeds = fs::read_dir(tree.join("out").join("x509")).map_or(0, Iterator::count);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report = format!("{stdout}{}", String::from_utf8_lossy(&output.stderr));
    assert!(
        output.status.success(),
        "seeds.sh exited {:?}:\n{report}",
        output.status.code()
    );
    let summary = stdout
        .lines()
        .find(|line| line.contains("distinct certificate(s)"))
        .unwrap_or_else(|| panic!("no summary line from seed_x509.py:\n{report}"));
    let routes = [
        ("first seen inside a signature", 0),
        ("stated by a document", 0),
        ("out of a fixture", distinct.len()),
    ];
    for (label, wanted) in routes {
        assert_eq!(
            figure_before(summary, label),
            Some(wanted),
            "route `{label}`: the tree states {} fixture certificate(s) in {:?}\n{report}",
            distinct.len(),
            expected
                .iter()
                .map(|(_, file)| file)
                .collect::<BTreeSet<_>>()
        );
    }
    assert_eq!(
        seeds,
        distinct.len(),
        "a fixture is kept whatever its shape\n{report}"
    );
}
