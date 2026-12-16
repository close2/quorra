# 6934 — `quorra --licences` prints the crates' notices from beside the program

Session 2841. Status: **accepted**. Context: review 2364 finding D06 (its first test names
`quorra --licences`); ADRs 0133 and 0526 (`NOTICE` compiled in); ADR 6877 (`THIRD-PARTY-NOTICES`).

## Context

`--licences` printed `NOTICE`, compiled in with `include_str!` so that the fonts' notices cannot go
missing between the binary and the file system. ADR 6877 added `THIRD-PARTY-NOTICES`, the licence
files of every crate linked into a target's programs. `tools/third-party-notices.py` writes it per
target from `Cargo.lock` and `cargo metadata`, in CI's Package step after the build, and every
archive and the WinUI folder put it beside the programs. `--licences` did not print it.

## Decision

**`--licences` prints `NOTICE`, then the `THIRD-PARTY-NOTICES` file in the executable's own
directory, verbatim.** It exits 0 when both were printed. When the file cannot be read it has still
printed `NOTICE`; it then names the path and the reason on standard error, says how to write the
file for a build of one's own, and exits 1.

**Read at run time rather than compiled in.** Compiling it in would run the script, with `cargo
metadata` and its platform filter, inside every build of the viewer, and would make the build's
output depend on a lock-file walk. The obligation itself is met by the file in the archive (ADR
6877), which is what a person unpacking it finds. The cost is written down: a binary separated from
its archive cannot print the crates' notices. It says so and fails rather than print half of what was
asked for as all of it.

## Evidence

`crates/viewer-ui/tests/notices.rs` places the built `quorra` in a directory of its own. With a planted
file beside it, the output opens with `NOTICE` and ends with the file whole. Without the file, the
output is `NOTICE` alone, the exit is a failure, and standard error names `THIRD-PARTY-NOTICES`.
