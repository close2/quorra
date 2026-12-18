# 8634 — A panicked read ahead is said to the reader; in a release build it aborts, as every panic does

Session 3053. Status: **accepted**. Finding 2470-V13. Context: `CLAUDE.md` principles 1 and 4; `Cargo.toml` `[profile.release]` (`panic = "abort"`); `crates/viewer-host/src/loading.rs`, `native_window.rs`; `crates/viewer-ui/src/bin/quorra/dispatch.rs`.

## What was wrong

`ReadingAhead::land`'s documentation said a panicked read is one "which the window says, as `quorra` says it". Neither did: both wrote it to the `Frames` trace alone. And the build a person runs aborts at a panic, so in that build the branch is unreachable and the documented behaviour held only in unwinding (test and dev) builds.

## Decision

Two halves, both written down.

- **Where a panic unwinds, the reader is told.** `viewer_host::loading::read_ahead_stopped(page)` is the sentence ("page N could not be read ahead: reading it stopped at a fault in this program, and nothing is kept of it; turning to it reads it again"); the toolkit windows say it through `NativeWindow::say`, and `quorra` prints it as a note in its terminal, keeping its page beside the thread handle to name it. The trace line stays.
- **Where it does not, the process ends, and that is the release profile's decision, not this read's.** `panic = "abort"` applies to every panic; a page whose reading panics would end the window one page later on the turn onto it, read ahead or not. Skipping read-ahead "where a page is known to panic" would need knowledge nobody has before the panic. A panic is a defect in this program, fixed where it is found; the confined viewer is where a document's bytes cannot end the window. `land`'s comment now says all of this.

## Tests

`loading::tests::a_read_ahead_that_stopped_is_said_by_its_page`. The `None` arm itself is reached only by a panic inside `viewer_core::ReadAhead::read`, which no test can provoke without a crasher in content interpretation; the call to `say` is one line in `take_the_read_ahead`.
