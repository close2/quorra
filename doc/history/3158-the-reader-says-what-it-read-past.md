# 3158 — The cross-reference reader says what it read past

2026-12-21, `pdf-viewer-lane6`, branch `round-3158` on `main` `81b06b9bf`. ADRs 9463 to 9469 (9470
unused); no question. Lane 6. The confined-route clock flake; review 2326's F06, F07, F09, F10, F12,
F14, F15; review 2321's W22, W32, W38, W45, W51, W53, W55. Each checked first.

- **The flake.** `quorra-transform`'s `every_verb_writes_what_the_in_process_route_writes` compared two
  `archive` runs, each reading the clock. Two runs 1.2 s apart differ in exactly two byte runs: XMP's
  `stEvt:when` and `/ID`'s second string (§14.4's digest of the bytes). The test now overwrites those
  two, at their own length, on the archive verb's output and asserts it found both; every other
  byte is compared. A clock injected through the CLI would cross the worker's wire, so it was not.
- **F06 fixed (ADR 9463).** A pair whose first number is no object number still takes its records.
- **F07 fixed (ADR 9464).** `XREF_ENTRY_DUPLICATED`, classic subsections and `/Index` alike; an
  unsorted `/Index` is `XREF_STREAM_FIELDS`. The reading — first in-use entry — is unchanged.
- **F09 fixed (ADR 9465).** A rebuild merges the trailer furthest into the file first, of either kind.
- **F10 fixed (ADR 9466).** `TRAILER_ENTRY_INHERITED`; the revision walk lays a hybrid stream's
  entries and not its dictionary, and takes a section's own keys off before laying the next.
- **F12 fixed (ADR 9467).** `walk_revisions` and `sections` take `read`'s origin, the far header
  included (`chain_origin`).
- **F14 fixed (ADR 9468).** `OBJECT_STREAM_MEMBER_A_REFERENCE`; `resolve`'s comment states §7.3.10's
  condition.
- **F15 fixed (ADR 9469).** Followed, and `XREF_STREAM_HYBRID_POINTER`; the comment is corrected.
- Each fix has its test in `reader_review_2326.rs`; all eight failed on the reader before the change.
  The four new classes are mapped in `pdf-archive`'s `repairs.rs`; the repair census is clean.
- **W22, W32, W38, W45, W51, W53, W55 stale**: each walk already says what the code does —
  `cb06817d7` (W22), `8432abe7e` (W32, W38, W45, W51), `3b12e37c2` (W53), `10601666c` (W55).
- **Teaching walks re-read whole and stamped:** `how-a-page-lands-on-the-screen` Stage 1,
  `how-a-form-field-is-filled` Stages 1 and 6; no claim rested on what changed.
- **Ledger.** Rows 7.3.10, 7.5.2, 7.5.4, 7.5.5, 7.5.6, 7.5.7, 7.5.8.2 and 7.5.8.4 stay
  `implemented` and name the new tests.

**Gates.** `final.sh` over the three crates changed and every reverse dependency of `pdf-syntax` (37
packages), on `main` `81b06b9bf`, the stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (12269 passed, 101 skipped), rustdoc 0, conformance 0 without `records`, `pdf-model`'s
corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0. Audit difference `failed 0, expected 0`; the
manifest is empty, so no edit. A first run failed conformance's quotation check on two quotations
citing Table 17 without §7.5.8.2; the clause was added, the two stages restamped, and this is the
second run. Then `records` alone: exit 0.
