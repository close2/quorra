# 9786 — A workflow says and runs what the tree holds for each system

Status: accepted. Session 3229. Review 3213 findings E09, E10 and E11. Amends ADRs 5222, 5526 and
7735. Code: `.github/workflows/ci.yml`, `.github/workflows/snapshot.yml`,
`tools/conformance/tests/workflow_platforms.rs`, the module comment of `crates/pdf-sandbox/src/lib.rs`.

## Context

- **E10.** The `README` in the macOS and Windows archives said "This build has NO kernel confinement"
  and that the decoder had no memory ceiling. macOS has had a Seatbelt profile since ADR 4521 and
  Windows a job object, win32k refused, a restricted token and an AppContainer since ADR 5285. The same
  file said `pdf-vfs-worker` "is absent on Windows", while that archive ships it (ADR 5477). The
  snapshot's release notes repeated both.
- **E09.** The script worker's and the media worker's tests that every Windows layer is on, and that a
  script past its ceiling ends there, were named by no step. No machine had reported them.
- **E11.** The step that proves a worker imports neither `user32.dll` nor `gdi32.dll` read
  `dumpbin`'s output without its exit status. A `dumpbin` that failed printed no import, and no import
  is what the step looks for, so a failure passed.

## Decision

1. **The archive's `README` has one confinement sentence per system**, chosen by the target, in the
   words of `pdf-sandbox`'s `lockdown.rs`. A target with no sentence stops the packaging. Windows'
   sentence says the AppContainer depends on the folder and names the command that grants it, because a
   folder a person unpacked into does not grant it, and a viewer's worker then runs without it.
2. **`conformance --test workflow_platforms` holds the text.** Neither workflow may deny a confinement a
   `lockdown_<system>.rs` lays on, nor call a program absent on a system whose row of `bins` ships it;
   and each target's sentence names its own system's layers and no other's.
3. **Every integration test only Windows compiles is run by a Windows job.** The same file derives the
   tests from the tree and the commands from `ci.yml`, with the feature a file is gated on.
   The media worker's `end_to_end` joins the confined workers' step. The script worker's has a step of
   its own, because no member turns on `engine` and the other five are built as they ship. It runs
   whatever the step before it found.
4. **An import list that was not read fails the step**: a non-zero exit, or an empty list. Every
   Windows program imports at least `kernel32.dll` or an API set, so an empty list is never an answer.

## What this costs

One more build of the script worker's graph in the Windows `platforms` job: ten minutes from nothing on that
notebook, less where the steps before it built most of the graph. The job took thirty and a half minutes before this,
against a ceiling of forty-five, which is not moved.

The workflows are read as lines rather than as YAML. A job key or a step dash indented otherwise is not
seen; a Windows step written that way would be reported as missing, never as present.

A `#[cfg(windows)]` unit test inside a crate's `src` is outside this population.

## Tests

`the_reader_finds_a_denied_confinement_and_a_program_called_absent` plants both false sentences and the
true ones beside them. `the_reader_counts_only_what_a_windows_runner_runs` plants a Linux job, a macOS
step, a selector after `--` and a missing feature.

Both `end_to_end` files were run on a Windows 11 notebook, in a build directory granted as CI's step grants
it: nine of nine and twenty-two of twenty-two pass, in under two seconds each. Without the grant three
tests fail and name the missing AppContainer. Decision 4 is a PowerShell line in a Windows
step, so it was run there too: given a text file the former lines print an empty list and pass, and these
fail with `dumpbin`'s status 1107; given the script worker both read its list.
