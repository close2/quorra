# 10612 — `--install` grants each shipped worker by name

> **Amended by ADR 10689**: `--install` goes on past a worker it cannot grant, and every Windows archive with a worker says how to grant it.

Status: accepted, 2026-12-27. Amends ADRs 5197 and 5309. Context: review 3414, C02 and C12. Code: `crates/print-windows/src/bin/quorra-print/install.rs`,
`crates/print-windows/src/confined/shipped-workers.txt`. Test: `tools/conformance/tests/workflow_platforms.rs`,
`the_workers_an_install_grants_are_those_the_windows_archive_ships`.

## The question

ADR 5197 granted the folder, so every file in it, now and later, could be opened by every container on the machine. Granting the print
worker alone opened too little: ADR 5309's containers rest on the same grant, and the viewer's workers lost theirs.

## Decision

1. **Read and execute is granted on each worker we ship that is in the folder, and on nothing else.** The print's own worker must be
   there; the others are granted where they are.
2. **The names stand in one list**, `shipped-workers.txt`. `--install` reads it, the packaging step refuses an archive without one of
   them, and a test holds it to the archive's programs and to every worker the tree builds.
3. **`quorra-transform-worker` is shipped on Windows.** ADR 5389 made it run there, and `quorra-transform` starts nothing without it,
   while the archive still left it out.

## What it costs

A file that a later unpacking replaces is a new file and has no grant, so `--install` is run again after each unpacking. The README,
`quorra`'s note, the command's help and the refusal say so.
