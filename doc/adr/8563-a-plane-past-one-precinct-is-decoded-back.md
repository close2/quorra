# 8563 — A plane past one precinct is decoded back

Session 3044. Status: **accepted**. Finding 2475-R13. Context: ISO/IEC 15444-1 B.6, B.9, B.12.1.1; `crates/pdf-jpx-write/src/codestream.rs`, `tier2.rs`, `tests/round_trip.rs`.

## What was wrong

Every round trip used one 71 × 67 grid, one precinct of 2 × 2 code-blocks, so a second precinct, the order across precincts and a wide tag tree were never decoded back.

## Decision

A test only: the code was right. `round_trip_on` takes a grid, and two planes, 32 769 × 2 at depth 1 and 2 × 32 769 at depth 12, are written and decoded through `pdf-sandbox` sample for sample.

## Tests

`a_plane_two_precincts_wide_or_tall_reads_back`; with the precinct loop planted at `step_by(PRECINCT / 2)` it fails at pixel 65 537.
