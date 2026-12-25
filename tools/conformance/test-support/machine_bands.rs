//! This machine's clock bands, put into a band file before the file is parsed (ADR 2662).
//!
//! A clock band is a claim about a machine and a counted figure is a claim about this program, so
//! the three clock gates' band files — `doc/checks/launch-path.toml`, `turn-path.toml` and
//! `toolkit-launch.toml` — hold the counted figures and the structure of each row, and every row
//! that is judged by a clock carries one line,
//!
//! ```toml
//! clock_bands = machine
//! ```
//!
//! where its clock bands go. The bands themselves live in `doc/checks/machines/<name>/`, one
//! directory per machine, each with a `fingerprint` file and one file per gate stating, row by row,
//! only the clock bands. Which directory is this machine's is decided by its [`fingerprint`] — the
//! processor's model, how many processors this process may run on, and the adapter the gate draws
//! on as its own bring-up names it — compared byte for byte with each directory's `fingerprint`.
//! A machine with no directory is not judged against another machine's numbers: the gate fails and
//! names `tools/bands.sh retake`, which takes the bands by ADR 1969's rule and writes a directory of
//! the machine's own, beside every other machine's (ADR 2662 says why a factor of a baseline probe
//! does not do this).
//!
//! **A walk on some of the machine's processors has bands of its own** (ADR 10074,
//! `doc/questions/A2768`). `tools/daily-clocks.sh` walks on the processors no other account reaches,
//! and a page the processors draw takes longer on half of them. Such a walk's fingerprint names
//! them, `processors=0-15 of 32`, so it finds the set taken there and never the whole machine's, and
//! a walk on every processor never finds that set. The set is filled from [`RUNS_IN_A_SET`] daily
//! runs, which its `runs` file lists; until it is there and full, [`MachineBands::unjudged`] says so
//! and every clock figure is printed for the retake to read and none is judged.
//!
//! **Why the merge is textual.** Each gate's parser already refuses a key it does not know and a row
//! that lacks one, so the machine's lines are put where the sentinel stands and the gate's own
//! parser judges the result; the merge itself checks only that every row of the machine file has a
//! row to go to and every sentinel has lines to receive.
//!
//! Included by `#[path]` from the four harnesses: `crates/viewer-ui/tests/launch_path.rs` and
//! `window_stages.rs`, `crates/render-raster/tests/turn_path.rs` and
//! `crates/viewer-host/tests/toolkit_launch/mod.rs`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::physical_cores::the_cpus_this_process_may_run_on;

/// The line in a band file whose place the machine's clock bands take.
pub(crate) const SENTINEL: &str = "clock_bands = machine";

/// Set to `1` by `tools/bands.sh retake`: the clock bands are unbounded, so that every clock figure
/// is printed and none is judged, and the gate's output is what the retake reads.
pub(crate) const RETAKE: &str = "PDFVIEWER_BANDS_RETAKE";

/// The upper edge every band is given while bands are re-taken: far past any figure a launch, a
/// turn or a window takes, in milliseconds.
const UNBOUNDED_MS: f64 = 1_000_000.0;

/// How many processors the account may run on, set by `tools/daily-clocks.sh` where it starts a walk
/// on fewer of them (ADR 9782): what the walk's own affinity mask is a part of.
const PROCESSORS: &str = "PDFVIEWER_CLOCK_MACHINE_PROCESSORS";

/// How many daily runs a set of bands for some of the machine's processors is taken from, one line
/// each in the set's `runs` file: the three runs of ADR 1969's rule, on three days (ADR 10074).
/// `tools/bands.sh` states the same count.
const RUNS_IN_A_SET: usize = 3;

/// A band file with a machine's clock bands put in, and the sentence that says whose they are.
pub(crate) struct MachineBands {
    /// The band file's text with every sentinel replaced, ready for the gate's own parser.
    pub(crate) text: String,
    /// Whose bands these are, for the gate's first lines.
    pub(crate) said: String,
    /// Why no clock figure may be judged by `text`, whose clock bands are then unbounded: this walk
    /// is on some of the machine's processors and the set for them is absent or not yet full. `None`
    /// where the bands judge.
    pub(crate) unjudged: Option<String>,
}

/// This machine's fingerprint: the processor's model, the processors this process may run on, and
/// `adapter` — the description of the adapter the gate draws on, as the gate's own bring-up names it
/// (name, type and backend).
///
/// **The adapter is the one wgpu chose, never the one the environment was meant to choose.** On the
/// server VM, `VK_ICD_FILENAMES` naming a file that is not there leaves the Vulkan loader with no
/// driver, and wgpu then draws through OpenGL on the same card; naming lavapipe's file alone still
/// draws through OpenGL on the card, because wgpu prefers it to a processor's Vulkan device. A
/// fingerprint read from `vulkaninfo` named a device the gate never drew on in both (ADR 2662).
pub(crate) fn fingerprint(adapter: &str) -> String {
    let processor = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|info| {
            info.lines()
                .find_map(|line| line.strip_prefix("model name"))
                .and_then(|rest| rest.split_once(':'))
                .map(|(_, model)| model.trim().to_owned())
        })
        .unwrap_or_else(|| std::env::consts::ARCH.to_owned());
    let allowed = the_cpus_this_process_may_run_on().unwrap_or_default();
    let processors = processors(
        std::env::var(PROCESSORS).ok().as_deref(),
        std::thread::available_parallelism().map_or(0, std::num::NonZero::get),
        &allowed,
    );
    format!("processor={processor}; processors={processors}; device={adapter}")
}

/// What a fingerprint says of the processors: `here`, the count this process may run on, or, where
/// `stated` says its account may run on more, which ones it has — `allowed` — out of how many. Which
/// and not how many, because the same count elsewhere on the machine is other cores and caches. A
/// `stated` that is no count names no machine by being ignored, so the gate then fails for want of a
/// directory rather than being judged against another's.
fn processors(stated: Option<&str>, here: usize, allowed: &[usize]) -> String {
    stated
        .and_then(|count| count.trim().parse::<usize>().ok())
        .filter(|&count| count > here && !allowed.is_empty())
        .map_or_else(
            || here.to_string(),
            |count| format!("{}{SOME_OF}{count}", list_of(allowed)),
        )
}

/// What stands between the processors a walk has and the count they are out of, in a fingerprint.
const SOME_OF: &str = " of ";

/// Whether the fingerprint `print` is of a walk on some of the machine's processors.
fn is_on_some(print: &str) -> bool {
    print
        .split("; ")
        .any(|part| part.starts_with("processors=") && part.contains(SOME_OF))
}

/// `cpus`, ascending, as the kernel spells a list of them: `0-3,8`.
fn list_of(cpus: &[usize]) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &cpu in cpus {
        match runs.last_mut() {
            Some((_, last)) if last.checked_add(1) == Some(cpu) => *last = cpu,
            _ => runs.push((cpu, cpu)),
        }
    }
    let spelled: Vec<String> = runs
        .into_iter()
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect();
    spelled.join(",")
}

/// Every machine directory under `doc/checks/machines`, in name order.
pub(crate) fn machine_dirs(root: &Path) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root.join("doc/checks/machines"))
        .map_or_default(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.join("fingerprint").is_file())
                .collect()
        });
    dirs.sort();
    dirs
}

/// The directory whose `fingerprint` is `print`, if one is.
fn dir_of(root: &Path, print: &str) -> Option<PathBuf> {
    machine_dirs(root).into_iter().find(|dir| {
        std::fs::read_to_string(dir.join("fingerprint")).is_ok_and(|stated| stated.trim() == print)
    })
}

/// The directory whose rows and keys a run under `print` with no band of its own measures: the
/// machine's own, and else the one stating the fewest `none`, so that every figure some machine has a
/// band for is printed (`tools/bands.sh template`, ADR 4255).
fn template_of(root: &Path, print: &str) -> Option<PathBuf> {
    dir_of(root, print).or_else(|| {
        machine_dirs(root).into_iter().min_by_key(|dir| {
            std::fs::read_dir(dir).map_or(0, |entries| {
                entries
                    .filter_map(Result::ok)
                    .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
                    .map(|text| text.lines().filter(|line| line.ends_with("= none")).count())
                    .sum::<usize>()
            })
        })
    })
}

/// `doc/checks/<gate>.toml` with every clock band unbounded: what a run judges nothing by.
fn unbounded_for(root: &Path, gate: &str, print: &str) -> Result<String, String> {
    let Some(template) = template_of(root, print) else {
        return Err(
            "no machine directory under doc/checks/machines to take the rows' clock keys from"
                .to_owned(),
        );
    };
    let base = read(&root.join(format!("doc/checks/{gate}.toml")))?;
    let machine = read(&template.join(format!("{gate}.toml")))?;
    merge(&base, &unbounded(&machine, print))
}

/// Why the set of bands for some of the machine's processors, in `dir` where it has one, judges
/// nothing yet, or `None` where it is full. Printed inside a Markdown table's cell and inside round
/// brackets, so it holds neither a bar nor a bracket.
fn not_yet_full(dir: Option<&Path>) -> Option<String> {
    let runs = dir
        .and_then(|dir| std::fs::read_to_string(dir.join("runs")).ok())
        .map_or(0, |runs| {
            runs.lines().filter(|line| !line.trim().is_empty()).count()
        });
    if dir.is_none() {
        Some("no bands taken on these processors yet, ADR 10074".to_owned())
    } else if runs < RUNS_IN_A_SET {
        Some(format!(
            "the bands taken on these processors are from {runs} daily runs of {RUNS_IN_A_SET}, \
             ADR 10074"
        ))
    } else {
        None
    }
}

/// `doc/checks/<gate>.toml` with the clock bands of this machine — [`fingerprint`] of `adapter` —
/// put in; or with every clock band unbounded, under [`RETAKE`] and on a walk whose processors have
/// no full set of bands ([`MachineBands::unjudged`]).
///
/// # Errors
///
/// Where a walk on the whole machine finds no directory and no retake is asked for (the sentence
/// names the fingerprint and the command), or where a file does not read or does not merge.
pub(crate) fn for_this_machine(
    root: &Path,
    gate: &str,
    adapter: &str,
) -> Result<MachineBands, String> {
    for_fingerprint(
        root,
        gate,
        &fingerprint(adapter),
        std::env::var(RETAKE).is_ok_and(|value| value == "1"),
    )
}

/// [`for_this_machine`], of the machine `print` names.
fn for_fingerprint(
    root: &Path,
    gate: &str,
    print: &str,
    retaking: bool,
) -> Result<MachineBands, String> {
    if retaking {
        return Ok(MachineBands {
            text: unbounded_for(root, gate, print)?,
            said: format!(
                "no band is judged: the bands are being re-taken (`{RETAKE}=1`, tools/bands.sh \
                 retake)\nbands: fingerprint {print}"
            ),
            unjudged: None,
        });
    }
    let dir = dir_of(root, print);
    if is_on_some(print)
        && let Some(why) = not_yet_full(dir.as_deref())
    {
        return Ok(MachineBands {
            text: unbounded_for(root, gate, print)?,
            said: format!(
                "nowhere, so NO CLOCK FIGURE IS JUDGED: {why}; `tools/bands.sh retake --days` takes \
                 them from the daily runs\nbands: fingerprint {print}"
            ),
            unjudged: Some(why),
        });
    }
    let Some(dir) = dir else {
        return Err(format!(
            "no clock bands for this machine — {print} — under doc/checks/machines; \
             `tools/bands.sh retake` takes them by ADR 1969's rule (ADR 2662)"
        ));
    };
    for_dir(root, gate, &dir).map(|text| MachineBands {
        text,
        said: format!("{}\nbands: fingerprint {print}", dir.display()),
        unjudged: None,
    })
}

/// `doc/checks/<gate>.toml` with the clock bands of the machine directory `dir` put in.
///
/// # Errors
///
/// Where a file does not read or the two do not merge.
pub(crate) fn for_dir(root: &Path, gate: &str, dir: &Path) -> Result<String, String> {
    let base = read(&root.join(format!("doc/checks/{gate}.toml")))?;
    let machine = read(&dir.join(format!("{gate}.toml")))?;
    merge(&base, &machine).map_err(|complaint| format!("{}: {complaint}", dir.display()))
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The keys whose values say which row a line belongs to.
const IDENTITY: [&str; 3] = ["path", "page", "name"];

/// A line's key, where it is a `key = value` line.
fn key_of(line: &str) -> Option<&str> {
    let line = line.trim();
    if line.starts_with('#') {
        return None;
    }
    line.split_once('=').map(|(key, _)| key.trim())
}

/// The machine file's band lines, by the row they belong to: the row's header and its identity
/// lines joined, the empty string for the lines above every header. The top section's `fingerprint`
/// is the directory's and not a band, so it is left out.
fn sections(machine: &str) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut sections: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut identity = String::new();
    for (index, line) in machine.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("[[") {
            trimmed.clone_into(&mut identity);
            continue;
        }
        let Some(key) = key_of(trimmed) else {
            return Err(format!(
                "line {} is neither a key nor a header",
                index.saturating_add(1)
            ));
        };
        if IDENTITY.contains(&key) {
            identity = format!("{identity} {trimmed}");
            continue;
        }
        if identity.is_empty() && key == "fingerprint" {
            continue;
        }
        sections
            .entry(identity.clone())
            .or_default()
            .push(trimmed.to_owned());
    }
    Ok(sections)
}

/// `base` with every sentinel replaced by the lines `machine` states for the same row.
///
/// # Errors
///
/// Where a sentinel's row has no lines in `machine`, or `machine` states lines for a row `base`
/// has no sentinel in.
pub(crate) fn merge(base: &str, machine: &str) -> Result<String, String> {
    let mut sections = sections(machine)?;
    let mut merged = String::with_capacity(base.len().saturating_add(machine.len()));
    let mut identity = String::new();
    for (index, line) in base.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("[[") {
            trimmed.clone_into(&mut identity);
        } else if key_of(trimmed).is_some_and(|key| IDENTITY.contains(&key)) {
            identity = format!("{identity} {trimmed}");
        }
        if trimmed == SENTINEL {
            let Some(lines) = sections.remove(&identity) else {
                return Err(format!(
                    "line {} of the band file asks for the clock bands of `{identity}`, and the \
                     machine's file states none",
                    index.saturating_add(1)
                ));
            };
            for band in lines {
                merged.push_str(&band);
                merged.push('\n');
            }
            continue;
        }
        merged.push_str(line);
        merged.push('\n');
    }
    if let Some(row) = sections.keys().next() {
        return Err(format!(
            "the machine's file states clock bands for `{row}`, which no row of the band file \
             asks for"
        ));
    }
    Ok(merged)
}

/// A machine file with every band unbounded, and the split by the device's clock level (ADR 2402)
/// left out, since a retake has no band at either level yet: what a retake judges against.
fn unbounded(machine: &str, print: &str) -> String {
    let mut out = String::new();
    for line in machine.lines() {
        let trimmed = line.trim();
        let Some(key) = key_of(trimmed) else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let value = trimmed
            .split_once('=')
            .map_or("", |(_, value)| value.trim());
        if key.ends_with("_lowest_ms") || key.ends_with("_raised_mhz") {
            continue;
        }
        if key == "machine" {
            // Writing to a `String` cannot fail.
            let _ = writeln!(out, "machine = \"re-taken: {print}\"");
        } else if value.contains("..") {
            let _ = writeln!(out, "{key} = 0 .. {UNBOUNDED_MS}");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{RUNS_IN_A_SET, for_fingerprint, merge, processors, unbounded};
    use std::path::{Path, PathBuf};

    const WHOLE: &str = "processor=P; processors=32; device=D";
    const SOME: &str = "processor=P; processors=0-15 of 32; device=D";

    /// **A walk's fingerprint names the processors it has where they are not all of them** (ADR
    /// 10074), and only its starter can say that they are not: its own mask is all it sees.
    #[test]
    fn a_walk_on_some_processors_names_them_and_a_walk_on_all_counts_them() {
        let half: Vec<usize> = (0..16).collect();
        let all: Vec<usize> = (0..32).collect();
        assert_eq!(processors(Some("32"), 16, &half), "0-15 of 32");
        assert_eq!(processors(Some("8"), 4, &[0, 1, 2, 5]), "0-2,5 of 8");
        assert_eq!(processors(Some("32"), 32, &all), "32");
        assert_eq!(processors(None, 32, &all), "32");
        assert_eq!(processors(None, 16, &half), "16");
        assert_eq!(processors(Some("0-15"), 16, &half), "16");
        assert_eq!(processors(Some("0"), 16, &half), "16");
    }

    /// A tree with one gate of one figure and a whole machine's bands for it, under a name of
    /// `test`'s own so that no two tests share one.
    fn planted(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "machine-bands-{}-{}-{test}",
            env!("CARGO_CRATE_NAME"),
            std::process::id()
        ));
        write(
            &root.join("doc/checks/gate.toml"),
            "clock_bands = machine\n",
        );
        machine(&root, "whole", WHOLE, "a_ms = 1.0 .. 2.0");
        root
    }

    fn machine(root: &Path, name: &str, print: &str, band: &str) {
        let dir = root.join("doc/checks/machines").join(name);
        write(&dir.join("fingerprint"), &format!("{print}\n"));
        write(&dir.join("gate.toml"), &format!("{band}\n"));
    }

    fn write(path: &Path, text: &str) {
        let made = path
            .parent()
            .map(std::fs::create_dir_all)
            .and_then(Result::ok)
            .and_then(|()| std::fs::write(path, text).ok());
        assert!(made.is_some(), "{} is not written", path.display());
    }

    /// **The whole machine's set judges a walk on the whole machine, whatever sets stand beside
    /// it**, and never one on some of the processors.
    #[test]
    fn a_walk_on_the_whole_machine_is_judged_by_its_own_set() {
        let root = planted("whole");
        machine(&root, "some", SOME, "a_ms = 3.0 .. 4.0");
        write(&root.join("doc/checks/machines/some/runs"), "a\nb\nc\n");
        let bands = for_fingerprint(&root, "gate", WHOLE, false);
        let Ok(bands) = bands else {
            panic!("{:?}", bands.err());
        };
        assert_eq!(bands.text, "a_ms = 1.0 .. 2.0\n");
        assert_eq!(bands.unjudged, None);
        let elsewhere = for_fingerprint(&root, "gate", "processor=Q", false);
        assert!(elsewhere.is_err(), "another machine is not judged by these");
        assert!(std::fs::remove_dir_all(&root).is_ok());
    }

    /// **A walk on some of the processors is judged by the set taken there and by no other**: with
    /// none, or with one of fewer daily runs than a set is taken from, it is judged by nothing and
    /// says so, and every figure still has a band no reading passes, so that it is printed.
    #[test]
    fn a_walk_on_some_processors_is_judged_by_its_own_set_once_that_is_full() {
        let root = planted("some");
        let taken = |why: &str| {
            let bands = for_fingerprint(&root, "gate", SOME, false);
            let Ok(bands) = bands else {
                panic!("{why}: {:?}", bands.err());
            };
            bands
        };
        let absent = taken("absent");
        assert!(absent.unjudged.is_some(), "{}", absent.said);
        assert!(absent.said.contains("NO CLOCK FIGURE IS JUDGED"));
        assert!(absent.said.contains(SOME), "{}", absent.said);
        assert_eq!(absent.text, "a_ms = 0 .. 1000000\n");

        machine(&root, "some", SOME, "a_ms = 3.0 .. 4.0");
        let runs = root.join("doc/checks/machines/some/runs");
        write(&runs, &"a run\n".repeat(RUNS_IN_A_SET - 1));
        let filling = taken("filling");
        assert_eq!(filling.text, "a_ms = 0 .. 1000000\n");
        let why = filling.unjudged.unwrap_or_default();
        assert!(why.contains("from 2 daily runs of 3"), "{why}");

        write(&runs, &"a run\n".repeat(RUNS_IN_A_SET));
        let full = taken("full");
        assert_eq!(full.text, "a_ms = 3.0 .. 4.0\n");
        assert_eq!(full.unjudged, None);
        assert!(std::fs::remove_dir_all(&root).is_ok());
    }

    /// A run with no band of its own asks for every figure some machine has a band for: the first
    /// directory by name states `none` for one, and is not the one its keys are taken from.
    #[test]
    fn a_run_without_bands_measures_what_the_fullest_directory_states() {
        let root = planted("template");
        machine(&root, "a-first", "processor=A", "a_ms = none");
        for (print, retaking) in [(SOME, false), ("processor=new", true)] {
            let bands = for_fingerprint(&root, "gate", print, retaking);
            let Ok(bands) = bands else {
                panic!("{:?}", bands.err());
            };
            assert_eq!(bands.text, "a_ms = 0 .. 1000000\n", "{print}");
        }
        assert!(std::fs::remove_dir_all(&root).is_ok());
    }

    /// A split by the device's clock level is no figure a run prints, so an unbounded file has none.
    #[test]
    fn an_unbounded_file_states_no_split() {
        let machine = "a_ms = 1 .. 2\na_lowest_ms = 1 .. 2\na_raised_mhz = 1300\n";
        assert_eq!(
            merge("clock_bands = machine\n", &unbounded(machine, WHOLE)),
            Ok("a_ms = 0 .. 1000000\n".to_owned())
        );
    }
}
