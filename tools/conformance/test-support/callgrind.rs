//! What a program's own code executed, read off callgrind's profile of it: the counted rows of the
//! two perf gates.
//!
//! An instruction count does not move with a processor's clock, a neighbour, the page cache or the
//! disk, so it is the figure of principle 2's gates that a merge can judge whatever else the machine
//! is doing (ADRs 0917, 9366). Each gate starts its own child under `valgrind --tool=callgrind`,
//! because what the child does and what is collected of it are that gate's; how the profile is read is
//! one thing, and it is here.
//!
//! Included by `#[path]` from `crates/viewer-ui/tests/launch_path.rs` and
//! `crates/render-raster/tests/turn_path.rs`.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

/// What the callgrind profile at `profile` charges to the program `exe`'s own object and what it
/// charges in all, in instructions.
///
/// The object alone is the figure a band holds (ADR 2666): the dynamic loader's relocations are the
/// link editor's decision and the C library's `malloc` and `memcpy` the system's, so the whole is
/// printed and banded nowhere.
pub(crate) fn instructions(profile: &Path, exe: &Path) -> Result<(f64, f64), String> {
    let text = std::fs::read_to_string(profile)
        .map_err(|error| format!("callgrind wrote no profile: {error}"))?;
    let total: f64 = text
        .lines()
        .find_map(|line| line.strip_prefix("totals:"))
        .ok_or_else(|| "callgrind's profile states no totals".to_owned())?
        .trim()
        .parse()
        .map_err(|_| "callgrind's total is not a number".to_owned())?;
    let own = exe
        .file_name()
        .ok_or_else(|| "the counted program has no file name".to_owned())?
        .to_string_lossy();
    Ok((instructions_in_object(&text, &own)?, total))
}

/// The instructions a callgrind profile charges to the object whose file name is `own`, as the
/// sum of that object's self cost.
///
/// The profile's grammar is callgrind's own format: an `ob=` line names the object every cost
/// line after it belongs to, compressed as `(n) path` the first time a name appears and `(n)`
/// after; a `cob=` line names the object a call goes to, from the same table, and is often where
/// a name first appears; a `calls=` line is followed by one cost line that is the *inclusive*
/// cost of that call, already counted in the callee's own lines, so it is skipped; a cost line is
/// a position and then the event count, the first event being instructions. `cfn=`, `fl=`, `fi=`,
/// `fe=` and `fn=` name things the sum does not group by.
///
/// **A profile in which the object never appears is an error, not a zero** (trap 16): a child
/// that ran under another name would otherwise read as an open that executed nothing.
fn instructions_in_object(profile: &str, own: &str) -> Result<f64, String> {
    let mut names: HashMap<String, String> = HashMap::new();
    let mut in_own = false;
    let mut seen = false;
    let mut after_call = false;
    let mut sum = 0_u64;
    for line in profile.lines() {
        let (sets, rest) = match (line.strip_prefix("ob="), line.strip_prefix("cob=")) {
            (Some(rest), _) => (true, rest),
            (None, Some(rest)) => (false, rest),
            (None, None) => (false, ""),
        };
        if sets || line.starts_with("cob=") {
            let name = match rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
                Some((id, "")) => names.get(id).cloned().unwrap_or_default(),
                Some((id, path)) => {
                    let path = path.trim().to_owned();
                    names.insert(id.to_owned(), path.clone());
                    path
                }
                None => rest.trim().to_owned(),
            };
            if sets {
                in_own = Path::new(&name).file_name().is_some_and(|file| file == own);
                seen |= in_own;
            }
            continue;
        }
        if line.starts_with("calls=") {
            after_call = true;
            continue;
        }
        let Some(first) = line.chars().next() else {
            continue;
        };
        if !(first.is_ascii_digit() || matches!(first, '+' | '-' | '*')) {
            continue;
        }
        if after_call {
            after_call = false;
            continue;
        }
        if in_own {
            let cost = line
                .split_whitespace()
                .nth(1)
                .map_or(Ok(0), str::parse::<u64>)
                .map_err(|_| format!("callgrind's cost line is not a count: {line}"))?;
            sum = sum.saturating_add(cost);
        }
    }
    // An instruction count below 2^53 is exact as a double, and an open's is under 10^10.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a count under 2^53, exact in an f64"
    )]
    let counted = sum as f64;
    if seen {
        Ok(counted)
    } else {
        Err(format!("callgrind's profile names no object called {own}"))
    }
}

/// Whether callgrind is on this machine, asked once.
///
/// **Absence is printed rather than passed over.** A gate that skips a figure in silence is worse
/// than one that never had it, so the run says the figure was not measured and the summary counts
/// it; it is not a failure, because a machine without valgrind is a machine, not a regression.
pub(crate) fn is_here() -> bool {
    static HERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HERE.get_or_init(|| {
        Command::new("valgrind")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    })
}

#[cfg(test)]
mod tests {
    use super::instructions_in_object;

    /// **The counted figure is this program's object alone, named however callgrind first names it**
    /// (ADR 2666). The profile is callgrind's format in the shape the gate's own child writes: the
    /// binary first named by a call into it (`cob=`), a call's inclusive line that must not be added
    /// again, and the loader's and the C library's lines around it. Planted the other way — asked for
    /// an object the profile never names — the reading is an error rather than a zero (trap 16), so
    /// an open run under another name cannot read as an open that executed nothing.
    #[test]
    fn the_counted_open_is_the_programs_own_object_and_a_missing_one_is_no_reading() {
        let profile = "positions: line\nevents: Ir\n\
                       ob=(1) /usr/lib/ld-linux-x86-64.so.2\nfl=(1) ???\nfn=(1) _dl_start\n\
                       0 800\ncob=(2) /target/release/deps/launch_path-abc\ncfn=(2) main\n\
                       calls=1 0\n0 290\n\
                       ob=(2)\nfn=(2)\n0 40\ncob=(3) /usr/lib/libc.so.6\ncfn=(3) malloc\n\
                       calls=2 0\n0 50\n+1 200\n\
                       ob=(3)\nfn=(3)\n0 50\n\
                       ob=(2)\nfn=(4) open\n-1 50\n\
                       totals: 1190\n";
        assert_eq!(
            instructions_in_object(profile, "launch_path-abc"),
            Ok(290.0),
            "40 + 200 + 50 in the binary's own lines, and neither call's inclusive line"
        );
        assert!(instructions_in_object(profile, "launch_path-other").is_err());
    }
}
