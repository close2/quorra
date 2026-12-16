# 2990 — A reader deletes and moves an annotation, and Table 167's `Locked` is theirs to set

2026-12-16, `pdf-viewer-lane3`, branch `round-2990` on `main` `3f21a7507`. ADRs 8125, 8126 (8127 to 8132
unused); no question. Lane 3, general: `doc/todo/33` §4's last two verbs, after the flag that gates them.

- **Table 167 bit 8** (ADR 8125): `Restriction::AnnotationPropertiesLocked`, asserted by
  `restriction::locked_in_place` for every annotation a deletion takes or a move translates (through an
  import's `/F` change), asked by `viewer-core` beside `asserted(Annotate)` under the reader's one level for
  annotating, so `off`, `on`, ask and warn apply. Worded in `viewer_core::notes` and `pdf_transform`; bit 10 is
  not asked of a deletion or a move, nor bit 8 of a contents edit — each row says so of the other.
- **Delete** (ADR 8125): `ViewState::remove_annotation` takes the annotation, its `/Popup` and its whole `/IRT`
  thread on the page; a popup alone, a widget and a filed attachment's annotation are refused, said before the
  log. `write_rearrangements` writes `/Annots` again where it is (inline or referenced) and frees each object
  through `incremental_update_freeing`; one added this session is dropped. `Edit::Delete` / `Done::Delete`,
  undo by replay (`clear_all_rearrangements`), protocol byte 11; Table 258 `Delete` reported to usage rights.
- **Move** (ADR 8126): a translation; `/Rect`, `/QuadPoints`, `/CL`, `/L`, `/Vertices`, `/InkList`, `/Path`
  moved, `/AP` kept (§12.5.5 maps the `/BBox` onto a same-size rectangle). `Edit::Move { annotation, from, to }`
  maps a drag's ends through the page; `Done::Move { by }`, protocol byte 12. Drawing, hit-testing and the
  popup list read the page through `ViewState::as_shown`.
- **Held by** `pdf-model` `tests/rearranging.rs` (five: a note with its window and a two-deep thread deleted,
  saved, reopened, the earlier revision holding all four, over inline and referenced `/Annots`; refusals; a
  placed-then-deleted note writes nothing; a highlight moved twice with `/QuadPoints` and the same `/AP`; bit 8
  asserted only by `locked_in_place`) and `viewer-core` `tests/rearranging.rs` (three: delete, undo, redo, save;
  bit 8 at on, ask and off, bit 10 at on deleting; a drag saved translated and an undone one writing nothing).
- **Left**: a resize (appearance regenerated); tab order, links and text retrieval read `/Annots` without the
  view state; ADR 4176's import replacing a holder; no host sends either gesture yet.
- **Ledger**: §12.5.3 and §7.5.6 stay `implemented`, each with the new tests and a sentence.

**Gates.** `final.sh` (`-p` the 32 reverse dependencies of `pdf-model`, `viewer-core`, `viewer-confined` and
`pdf-transform`; fuzz; the corpus walk, `raster_golden`, `drawn_while_read` in `gates`), on the final source, stamps
equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9 302 of 9 302; audit-diff failed 0, expected 0),
rustdoc 0, corpus walk 0, `raster_golden` 0, `drawn_while_read` 0, fuzz 0; conformance 100, its one failure this
paragraph's placeholder. Conformance alone, rerun on this record: 0 (559 of 559).
