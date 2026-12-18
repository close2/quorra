//! `tools/bands.sh` writes a machine's bands in the rows its own directory states.
//!
//! Not a conformance question, and it lives here for `bounded.rs`'s reason: this is the crate whose
//! gates read the repository's own tools.
//!
//! # What it guards
//!
//! A retake renders each machine file from a template directory's rows and keys, and a key the
//! template states as `none` stays `none` (`tools/bands.py`'s `render`). The template was the first
//! machine directory in the listing, so a retake on the RX 580 under Vulkan would have written its
//! `turn_ahead_ms` and `turn_back_ms` as the software adapter's `none` and dropped the bands ADR 4246
//! took. A machine that has a directory is its own template (ADR 4255); one that has none takes the
//! directory stating the fewest `none`, so it is asked for every figure some machine has a band for.

#![expect(
    clippy::expect_used,
    reason = "test code: a gate that cannot read the repository's own machine files has not found \
              a defect, and reporting that as one would be worse than stopping"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn repository_root() -> &'static Path {
    // `CARGO_MANIFEST_DIR` is `<root>/tools/conformance`, so two levels up is the root. This
    // cannot fail for a crate that is in the workspace, which is the only way this test runs.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the manifest directory of a workspace member has two ancestors")
}

fn machines() -> PathBuf {
    repository_root().join("doc/checks/machines")
}

/// The directory `tools/bands.sh template` names for a fingerprint.
fn template_for(fingerprint: &str) -> PathBuf {
    let output = Command::new("bash")
        .arg(repository_root().join("tools/bands.sh"))
        .args(["template", fingerprint])
        .output()
        .expect("bash runs");
    assert!(
        output.status.success(),
        "tools/bands.sh template failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
}

fn nones(directory: &Path) -> usize {
    std::fs::read_dir(directory)
        .expect("a machine directory reads")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "toml"))
        .map(|entry| {
            std::fs::read_to_string(entry.path())
                .expect("a machine file reads")
                .lines()
                .filter(|line| line.trim_end().ends_with("= none"))
                .count()
        })
        .sum()
}

#[test]
fn every_machine_with_a_directory_is_its_own_template() {
    let mut seen = 0;
    for entry in std::fs::read_dir(machines()).expect("the machines directory reads") {
        let directory = entry.expect("an entry reads").path();
        let Ok(fingerprint) = std::fs::read_to_string(directory.join("fingerprint")) else {
            continue;
        };
        seen += 1;
        let template = template_for(fingerprint.trim());
        assert_eq!(
            template.canonicalize().expect("the template exists"),
            directory.canonicalize().expect("the directory exists"),
            "a retake for {} would take its rows from another machine",
            directory.display()
        );
    }
    assert!(
        seen >= 2,
        "fewer than two machine directories: nothing was compared"
    );
}

#[test]
fn a_machine_without_a_directory_takes_the_one_stating_the_fewest_nones() {
    let template = template_for("processor=none; processors=0; device=nothing");
    let fewest = std::fs::read_dir(machines())
        .expect("the machines directory reads")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("fingerprint").is_file())
        .map(|path| nones(&path))
        .min()
        .expect("at least one machine directory");
    assert_eq!(
        nones(&template),
        fewest,
        "{} states more `none` than another machine directory",
        template.display()
    );
}

/// Runs `script` under `python3 -I` with `tools/bands.py` importable as `bands`, the planted
/// template at `template`, and answers its standard output.
fn bands_py(script: &str, template: &str) -> String {
    let directory = std::env::temp_dir().join(format!("bands-render-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let path = directory.join(format!("template-{}.toml", template.len()));
    std::fs::write(&path, template).expect("the planted template writes");
    let prelude = format!(
        "import sys; sys.dont_write_bytecode = True; sys.path.insert(0, {tools:?}); import bands; \
         template = {path:?}\n",
        tools = repository_root().join("tools").display().to_string(),
        path = path.display().to_string(),
    );
    let output = Command::new("python3")
        .args(["-I", "-c", &format!("{prelude}{script}")])
        .output()
        .expect("python3 runs");
    std::fs::remove_file(&path).expect("the planted template is removed");
    assert!(
        output.status.success(),
        "bands.py failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// 2474-G01: a split by the device's clock level is taken by hand (ADR 2402) and no retake run
/// prints it, so a retake keeps it as the file states it — the RX 580 under OpenGL states two —
/// rather than writing the file without it and judging every step against one band.
#[test]
fn a_retake_keeps_the_clock_level_split_its_file_states() {
    let held = std::fs::read_to_string(machines().join("epyc-7301-32-rx580-opengl/turn-path.toml"))
        .expect("the RX 580's turn file reads");
    let splits: Vec<&str> = held
        .lines()
        .filter(|line| {
            let key = line.split('=').next().unwrap_or_default().trim();
            key.ends_with("_lowest_ms") || key.ends_with("_raised_mhz")
        })
        .collect();
    assert!(
        !splits.is_empty(),
        "the RX 580 states no split: nothing was tested"
    );
    // Every band key of the file read back as two runs inside its own band, so that `render`
    // takes every figure and only the splits are the template's to keep.
    let script = r##"
import re
values, identity, header = {}, "", ""
for line in open(template):
    s = line.strip()
    if not s or s.startswith("#"):
        continue
    if s.startswith("[["):
        header, identity = s, ""
        continue
    key, _, value = (p.strip() for p in s.partition("="))
    if key in ("path", "name"):
        identity = value.strip('"'); continue
    if key == "page":
        identity = f"{identity} {value}"; continue
    m = re.fullmatch(r"([\d.]+) \.\. ([\d.]+)", value)
    if m and not key.endswith("_lowest_ms"):
        row = identity if header != "[[page]]" else identity.split("/")[-1]
        mid = (float(m.group(1)) + float(m.group(2))) / 2
        values[(row, key)] = [mid, mid]
text, missing, kept, risen = bands.render(template, values, {}, "machine")
print(text)
print("MISSING", missing)
"##;
    let written = bands_py(script, &held);
    assert!(written.contains("MISSING []"), "{written}");
    for split in splits {
        assert!(
            written.lines().any(|line| line.trim() == split.trim()),
            "a retake drops `{split}`:\n{written}"
        );
    }
}

/// 2474-G02: a retake over the machine's own file names a band whose upper bound rises, so that
/// a regression a round made cannot be absorbed by re-banding in silence (ADR 8513).
#[test]
fn a_retake_names_a_band_whose_upper_bound_rises() {
    let template = "machine = \"m\"\n\n[[page]]\npath = \"doc/a.pdf\"\npage = 3\nturn_ms = 10.0 .. \
                    14.0\nstep_ms = 4.0 .. 9.0\n";
    let script = r#"
values = {("a.pdf 3", "turn_ms"): [18.0, 20.0], ("a.pdf 3", "step_ms"): [5.0, 6.0]}
text, missing, kept, risen = bands.render(template, values, {}, "m")
print("RISEN", risen)
"#;
    let written = bands_py(script, template);
    assert!(
        written.contains("RISEN ['a.pdf 3 turn_ms upper bound rises 14.0 -> 24.0']"),
        "{written}"
    );
}
