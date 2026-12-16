# 2957 — A role map renamed, a header taken, and a page placed on its sheet

An audit round, lane 6: queue Q036, review 2370's T05, T07, T08 and review 2372's R02, R03, R05.
Four fixed, two answered with evidence.

- **R05** (ADR 7861): an empty stated `/CropBox` is read as absent where the node states it
  (`stated_crop_box`), so the ancestor's crop box applies; a repair, logged once as before.
  `crop_box_defined` reports a usable box only.
- **R03** (ADR 7863): the GTK window places each printed page through `viewer_host::printing::cell`
  and `placed`, centred, at a scaling chosen on its own tab (shrink to fit for `AppDefault`, actual
  size for `None`, held by `/Enforce`); each page's sheet is sent before it is drawn, and a page
  that overhangs the paper is said. The placement is documented as a choice: no clause places a
  page on a sheet.
- **T08** (ADR 7864, superseding ADR 0834's reading): a `/RoleMap` key two sources map differently
  is renamed for the later source, to a fixed point, and its elements' `/S` (no `/NS`) follows.
- **T07** (ADR 7865): a `/Headers` string naming no element the output holds is taken out of the
  cell's attribute object, and counted under §14.8.5.7.
- **T05** (ADR 7866, answered): the `OBJR` half was fixed by ADR 4429 and is pinned by a test; the
  parent-tree entry under the removed annotation's key is left, as a documented choice.
- **R02** (ADR 7862, answered): a page placed before the grant prints on the print pair after frames
  and a read-ahead, with no change; a rebuild probe changed nothing, so the test alone stays.
- **Item 7**: `rustfmt` on four `fuzz/` targets. The `pdf-font` clippy findings and round 2946's
  zero-area `/Rect` notes are left.

Each fix's test was run with that fix alone taken out and failed (R05, T07, T08 and R03; R02 has no fix
to take out), and the file was restored byte for byte.
Ledger: §7.7.3.4, §12.2, §12.5.6.23, §14.7.3, §14.7.5.3, §14.7.5.4, §14.8.5.7 and §14.11.2.1 were
non-`unreviewed` before and after; two §14.7.3 notes now describe the rename. No owner audit file
was edited.

**Gates.** `final.sh` on the final source (the pdf-model, pdf-transform, viewer-core and viewer-gtk crates and 32
reverse dependencies): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0, nextest 0 (9247 run, 9247
passed; `audit-diff` 0, failed 0 and expected 0), rustdoc `-D warnings` 0, `fuzz` `cargo check --bins` 0,
pdf-model's `corpus` 0, `raster_golden` 0 and `drawn_while_read` 0 under `--profile gates`. The run's Windows
lint exited 101 when the sccache server dropped its connection mid-build, and its conformance stage exited 100 on
four failures in this round's own files (ADR 7862's status, this paragraph, a ledger note naming the renamed
merge test, and the page walk's Stage 2 and whole-walk stamps, re-read and restamped after one sentence on the
empty crop box). The Windows lint was rerun alone: 0. Conformance was rerun alone on the record as it now stands:
it exited 0 (551 tests).
