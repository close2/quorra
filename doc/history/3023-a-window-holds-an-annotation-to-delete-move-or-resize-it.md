# 3023 — A window holds an annotation to delete, move or resize it

2026-12-17, `pdf-viewer-lane3`, branch `round-3023` on `main` `d1529e743`. ADR 8389 (8390 to 8396
unused); no question. Lane 3, general: rounds 3015's and 3019's Left, host gestures.

- **What existed**: `Edit::Delete`, `Edit::Move` and `Edit::Resize` in `viewer-core`, logged,
  undone, saved by §7.5.6 and asked at the reader's level for Table 167's bit 8 (ADRs 8125, 8126,
  8166). The brief's step 2 premise — build the commands — did not hold: they were built. What was
  missing was every host's way to them: no question named the annotation under a pointer, no key
  or gesture sent one.
- **The question** (ADR 8389): `Query::Annotation(Holding::At | Holding::Object)` answers the object
  and its `/Rect` as the session shows it, in device pixels, from `pdf_model::view::arrangeable_on`
  — on the screen for a person (§8.11.3.1 NOTE 2), never a `Popup` or `Widget`. Carried across
  `viewer-confined`'s pipe and answered in `viewer-ffi` by `quorra_annotation_at` and
  `quorra_annotation_quad` (header, library and the Windows interop declarations).
- **The gesture**: `viewer_host::Annotating` gains `e`'s mode: a press holds, a drag from inside is
  `Edit::Move`, a drag from within `GRIP` of a corner is `Edit::Resize` keeping the opposite corner,
  Delete is `Edit::Delete`, Escape or `e` lets go; the outline follows a drag. `Key::E`,
  `Key::Delete`, `WindowAct::Arrange` and `WindowAct::DeleteHeld` in the shared table, every
  toolkit's translation and `viewer-ffi`'s numbering (keys 34, 35; acts 29, 30).
- **Hosts**: GTK draws the outline and four handles on its chrome layer, Qt on its overlay
  (`host_->held()`), the quorra window as a display list; each sends the edit at the release. The
  confined GTK window does not yet take the gesture.
- **Held by** `viewer-core` `tests/rearranging.rs` (under a point, beside it, after a move, after a
  delete; a hidden note not taken hold of) and `viewer-host` `tests/arranging.rs` (move by the drag,
  resize with the opposite corner kept, delete, bit 8 refused by name at `on`).
- **Ledger**: §12.5.3 and §8.11.3.1 stay `implemented`, each with a test and a sentence.
- **Left**: the confined window's gesture; the Windows host's gesture over the two entry points.

**Gates.** `final.sh` (`-p` the 32 reverse dependencies of `pdf-model`; corpus walk, `raster_golden`,
`drawn_while_read`, fuzz), run once, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(9 368 of 9 368; audit-diff failed 0, expected 0), rustdoc 0, conformance 100 (557 of 559; its two
failures were this paragraph's placeholder), corpus walk 0, `raster_golden` 0, `drawn_while_read` 0,
fuzz 0. Conformance alone was rerun on the record after this paragraph was written.
