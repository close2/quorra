# 7630 — the inherited-descriptor census reads every workspace member

Session 2928, a validator round. Status: **accepted and built**
(`crates/inherited-descriptors/tests/callers.rs`). ADRs 1945, 3361, 3378, 3502, 7597; trap 25.

## The question

`inherited-descriptors`' close is safe to call only as `main`'s first statement, and
`tests/callers.rs` states that position for every source that names the crate. Its walk read
`crates/*/src` — a directory written into the test — while the workspace's members are
`crates/*`, `tools/*` and `raster/crates/*`. Two helpers under `tools/` call the close and were never
held to it: `tools/stream-witness` (ADR 3502) and `quorra-retrieve-worker` (ADR 7597, which named
the gap).

## Decision

- **The population is the workspace's own**: the walk reads the root manifest's `members` and
  expands each `/*` pattern to the directories holding a manifest, so a member added under any of
  them is read without an edit here (trap 25: a hand-written population names what it was told).
  Paths are from the workspace's root.
- **`CALLERS` names nine helpers**, the two under `tools/` among them; both already have the form
  the test asks for — `#![forbid(unsafe_code)]`, one call, `main`'s first statement.
- **A second, independent reading catches the next gap**: every member whose manifest depends on
  `inherited-descriptors` must have a source the census names. It reads the manifests, not the walk,
  so a walk that misses a directory fails it.

## Calibration

With the walk put back to `crates/` alone, the new test names `tools/pdf-retrieve` and
`tools/stream-witness`, and the census's own test fails on the two `CALLERS` it cannot find.

## Costs

The walk reads `tools/` and `raster/crates/` too: a few hundred more files, under a second.
