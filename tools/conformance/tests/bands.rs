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
//!
//! The daily clock run walks on some of the machine's processors, and its bands are a set of their
//! own beside the machine's, taken from its own runs on several days (ADR 10074). What a set may be
//! taken from is planted here; which set a walk finds is `test-support/machine_bands.rs`'s to test.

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

const WHOLE: &str = "processor=P; processors=32; device=D (DiscreteGpu, Vulkan)";
const SOME: &str = "processor=P; processors=0-15 of 32; device=D (DiscreteGpu, Vulkan)";

/// A tree with the two tools, one machine's bands of one figure a gate, and the logs of daily runs.
struct Days {
    directory: PathBuf,
}

impl Days {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("bands-days-{}-{name}", std::process::id()));
        let days = Self { directory };
        for tool in ["bands.sh", "bands.py", "bounded.sh", "places.sh"] {
            let text = std::fs::read(repository_root().join("tools").join(tool))
                .expect("the tool is in the tree");
            days.write(
                &format!("tree/tools/{tool}"),
                &String::from_utf8_lossy(&text),
            );
        }
        // `tools/bands.sh` runs it, and a file written here is not executable.
        assert!(
            Command::new("chmod")
                .arg("+x")
                .arg(days.directory.join("tree/tools/bounded.sh"))
                .status()
                .expect("chmod runs")
                .success()
        );
        for (file, text) in [
            ("fingerprint", format!("{WHOLE}\n")),
            (
                "launch-path.toml",
                "machine = \"m\"\nbring_up_ms = 1.0 .. 2.0\n".to_owned(),
            ),
            (
                "turn-path.toml",
                "[[page]]\npath = \"doc/a.pdf\"\npage = 3\nturn_ms = 1.0 .. 2.0\n\
                 turn_lowest_ms = 1.0 .. 2.0\nturn_raised_mhz = 1300\n"
                    .to_owned(),
            ),
            (
                "toolkit-launch.toml",
                "[[window]]\nname = \"quorra-qt\"\ndevice_up_ms = 1.0 .. 2.0\n".to_owned(),
            ),
            (
                "window-stages.toml",
                "panel_lists_ms = 1.0 .. 2.0\n".to_owned(),
            ),
        ] {
            days.write(&format!("tree/doc/checks/machines/whole/{file}"), &text);
        }
        days
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.directory.join(name);
        std::fs::create_dir_all(path.parent().expect("a file is in a directory"))
            .expect("a temporary directory");
        std::fs::write(path, text).expect("a planted file writes");
    }

    /// One daily run on the processors `print` names, whose every figure read `value`; its turn onto
    /// the page was declined for the load where `loaded`.
    fn run(&self, day: &str, print: &str, value: f64, loaded: bool) {
        let turn = if loaded {
            "not judged (load 9.00 against 4)"
        } else {
            "not judged (why)"
        };
        for (log, text) in [
            (
                "launch_path.log",
                format!(
                    "launch-path: clock bands from nowhere\nbands: fingerprint {print}\n\
                     ratchet: the graphics device (bring_up_ms): {value}, band 0.000 .. 1000000.000, x\n"
                ),
            ),
            (
                "turn_path.log",
                format!(
                    "turn path: clock bands from nowhere\nbands: fingerprint {print}\n  \
                     a.pdf p3 turn {value} ms, band 0.00 .. 1000000.00, the clock unread: {turn}\n"
                ),
            ),
            (
                "toolkit_launch_qt.log",
                format!(
                    "toolkit launch: quorra-qt (it), a on b\nbands: fingerprint {print}\n\
                     toolkit launch: load 1.00 before and 1.00 after, against 4, judged\n\
                     toolkit launch: device_up_ms {value}, of {value}\n"
                ),
            ),
            ("toolkit_launch_gtk.log", String::new()),
            (
                "window_stages.log",
                format!(
                    "window stages: clock bands from nowhere\nbands: fingerprint {print}\n\
                     window stages: load 1.00 before and 1.00 after, against 4, judged\n\
                     window stages: panel_lists_ms {value}, of {value}\n"
                ),
            ),
            ("commit", format!("commit-of-{day}\n")),
        ] {
            self.write(&format!("days/{day}/{log}"), &text);
        }
    }

    /// `tools/bands.sh` of the planted tree: whether it succeeded, and all it said.
    fn bands(&self, arguments: &[&str]) -> (bool, String) {
        let output = Command::new("bash")
            .arg(self.directory.join("tree/tools/bands.sh"))
            .args(arguments)
            .env("DAILY_CLOCKS_LOGS", self.directory.join("days"))
            .env("HOME", self.directory.join("home"))
            .output()
            .expect("bash runs");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.success(), said)
    }

    /// The machine directories of the planted tree beside the whole machine's.
    fn sets(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.directory.join("tree/doc/checks/machines"))
            .expect("the planted machines read")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| !path.ends_with("whole"))
            .collect()
    }
}

impl Drop for Days {
    fn drop(&mut self) {
        // What is left behind is in the temporary directory, under this process's own name.
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// **The set for some of the processors is ADR 1969's rule over one reading of each of three days**,
/// written beside the whole machine's, which it leaves as it was. The split by the device's clock
/// level is the whole machine's figure and does not come with it.
#[test]
fn a_set_for_some_processors_is_taken_from_the_daily_runs() {
    let days = Days::new("taken");
    days.run("2026-01-01", SOME, 10.0, false);
    days.run("2026-01-02-0930", SOME, 20.0, false);
    days.run("2026-01-03", SOME, 12.0, false);
    let (taken, said) = days.bands(&[
        "retake",
        "--days",
        "2026-01-01",
        "2026-01-02-0930",
        "2026-01-03",
    ]);
    assert!(taken, "{said}");
    let sets = days.sets();
    let [set] = sets.as_slice() else {
        panic!("one set is written: {sets:?}\n{said}");
    };
    let read = |file: &str| std::fs::read_to_string(set.join(file)).expect("the set's file reads");
    assert_eq!(read("fingerprint").trim(), SOME);
    assert_eq!(
        read("runs"),
        "2026-01-01 commit-of-2026-01-01\n2026-01-02-0930 commit-of-2026-01-02-0930\n\
         2026-01-03 commit-of-2026-01-03\n"
    );
    // 10 x 0.85 to 20 x 1.20.
    for (file, band) in [
        ("launch-path.toml", "bring_up_ms = 8.50 .. 24.0"),
        ("turn-path.toml", "turn_ms = 8.50 .. 24.0"),
        ("toolkit-launch.toml", "device_up_ms = 8.50 .. 24.0"),
        ("window-stages.toml", "panel_lists_ms = 8.50 .. 24.0"),
    ] {
        let text = read(file);
        assert!(text.lines().any(|line| line == band), "{band}:\n{text}");
    }
    let turn = read("turn-path.toml");
    assert!(!turn.contains("turn_lowest_ms"), "{turn}");
    assert!(!turn.contains("turn_raised_mhz"), "{turn}");
    let whole = days.directory.join("tree/doc/checks/machines/whole");
    assert_eq!(nones(&whole), 0);
    assert!(
        !whole.join("runs").exists(),
        "the machine's own set changed"
    );
}

/// **Nothing is written from fewer days than a set takes**, however the three are missing: two runs,
/// two runs of one day, a figure one day declined, a run whose tree moved. A set is not written from
/// one hour's runs either, nor a whole machine's bands from daily ones.
#[test]
fn a_set_is_not_taken_from_fewer_days_than_it_needs() {
    let days = Days::new("refused");
    days.run("2026-01-01", SOME, 10.0, false);
    days.run("2026-01-01-0930", SOME, 10.0, false);
    days.run("2026-01-02", SOME, 10.0, false);
    days.run("2026-01-03", SOME, 10.0, true);
    days.run("2026-01-04", SOME, 10.0, false);
    days.run("2026-01-05", WHOLE, 10.0, false);
    days.run("2026-01-06", WHOLE, 10.0, false);
    days.run("2026-01-07", WHOLE, 10.0, false);
    std::fs::remove_file(days.directory.join("days/2026-01-04/commit"))
        .expect("the planted commit is removed");
    for (named, why) in [
        (&["2026-01-01", "2026-01-02"][..], "2 run(s) of 2 day(s)"),
        (
            &["2026-01-01", "2026-01-01-0930", "2026-01-02"],
            "3 run(s) of 2 day(s)",
        ),
        (
            &["2026-01-01", "2026-01-02", "2026-01-03"],
            "turn-path: a.pdf 3: turn_ms (2 of 3)",
        ),
        (
            &["2026-01-01", "2026-01-02", "2026-01-04"],
            "2026-01-04 has no `commit`",
        ),
        (
            &["2026-01-05", "2026-01-06", "2026-01-07"],
            "walked on the whole machine",
        ),
        (
            &["2026-01-01", "2026-01-02", "2026-01-07"],
            "do not name one machine",
        ),
    ] {
        let mut arguments = vec!["retake", "--days"];
        arguments.extend(named);
        let (taken, said) = days.bands(&arguments);
        assert!(!taken, "{named:?} is written: {said}");
        assert!(said.contains(why), "{named:?}: {said}");
    }
    days.write("hour/launch-1.log", &format!("bands: fingerprint {SOME}\n"));
    let hour = days.directory.join("hour");
    let (taken, said) = days.bands(&["write", &hour.display().to_string()]);
    assert!(!taken && said.contains("taken from daily runs"), "{said}");
    assert!(days.sets().is_empty(), "a set was written");
}

/// The script that writes a set and the harness that asks whether it is full count the same runs.
#[test]
fn the_script_and_the_harness_agree_how_many_runs_make_a_set() {
    let read = |path: &str| {
        std::fs::read_to_string(repository_root().join(path)).expect("the file is in the tree")
    };
    let count = |text: &str, before: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(before))
            .map(|rest| rest.trim_end_matches(';').to_owned())
    };
    let script = count(&read("tools/bands.sh"), "run_days=");
    assert!(script.is_some(), "tools/bands.sh states no count");
    assert_eq!(
        script,
        count(
            &read("tools/conformance/test-support/machine_bands.rs"),
            "const RUNS_IN_A_SET: usize = "
        )
    );
}
