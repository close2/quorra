//! A clock gate that judged none of its figures ends as a failed test with a line of its own
//! (ADR 3958, ADR 8101).
//!
//! Principle 2 says a regression fails the gate, and a gate can only fail on a figure it judged. A
//! run whose every clock figure was declined — the load, the device busy, the calibration probe —
//! has measured the machine and nothing else, and before ADR 3958 it exited 0: the turn gate's
//! train of 2026-11-27 read "33 figures banded, 0 judged, 0 outside" and was green (review 2346,
//! Q03). Such a run is neither a pass nor a failure of the program.
//!
//! It ends in a panic whose message is [`MARK`], not in an exit of the process: an exit from inside
//! one test ends the whole test binary, so the binary's other tests that `-- --ignored` had
//! selected were killed unrun, and one that had already failed was folded into the exit's status
//! (review 2387, Y24). A panic fails this one test and lets the harness run every other one and
//! count them all. `tools/state.sh --judged-nothing` then reads the run: a failed run whose every
//! failed test failed with [`MARK`] is `NOT JUDGED`, and `tools/state.sh` and `tools/batch.sh` end
//! its section in 3; one with any other failed test beside it is a failure. Run alone under
//! `cargo test`, a run that judged nothing is red, never green.
//!
//! Included by `#[path]` from `crates/viewer-ui/tests/launch_path.rs`,
//! `crates/render-raster/tests/turn_path.rs`, and, for the windows' own launches,
//! `crates/viewer-host/tests/toolkit_launch/mod.rs` and `crates/viewer-ui/tests/window_stages.rs`.

/// The words between a gate's name and its reason in the message of a run that judged nothing,
/// which `tools/state.sh --judged-nothing` counts. Not the bare `NOT JUDGED` a single figure's
/// line prints, so a run's verdict is never read off one figure's.
pub(crate) const MARK: &str = "the run is NOT JUDGED";

/// Fails the calling test with `<prefix>: the run is NOT JUDGED — <why>`.
///
/// Called only after every assertion of the run has passed, so a figure that failed fails the run
/// as an ordinary failure, which `tools/state.sh` never reads as unjudged.
#[expect(
    clippy::panic,
    reason = "failing the calling test is the verdict: a panic fails that test alone (ADR 8101)"
)]
pub(crate) fn fail(prefix: &str, why: &str) -> ! {
    panic!("{prefix}: {MARK} — {why}")
}
