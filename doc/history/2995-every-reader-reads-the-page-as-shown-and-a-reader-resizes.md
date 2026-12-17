# 2995 — Every reader of a page's annotations reads the page as shown, and a reader resizes one

2026-12-16, `pdf-viewer-lane3`, branch `round-2995` on `main` `4aec3f7bd`. ADRs 8165, 8166 (8167 to 8172
unused); no question. Lane 3, general: the readers round 2990 left on the raw `/Annots`, then `doc/todo/33` §4's resize.

- **One view** (ADR 8165): `ViewState::shown_on` is `/Annots` through `as_shown`, then what the session added;
  `seen_on` is it without inline entries. `tab_order::order` now takes the `ViewState` (§12.5.1's `R`, `C`,
  `W` sort shown rectangles; a deleted annotation is not visited); `view::link_at` walks the shown entries;
  `retrieval::shown_annotations` beside the file-only `annotations`; `structure::shown_annotation_rectangles`
  places an `/OBJR`'s element, and viewer-core withholds a deleted annotation as `withhold_hidden` does one
  §8.11 hid. `link::links` and `retrieval::annotations` stay the file's answer for callers with no session.
- **`/OBJR` on save** (ADR 8165): Table 358's `/Obj` is required and §7.3.10 reads a freed object as null, so
  `write_rearrangements` takes the reference out of the element §14.7.5.4's parent tree names under the
  annotation's `/StructParent`; an element left empty states no `/K` and stays; an indirect reference is freed.
- **Resize** (ADR 8166): `Placement { scale, by }` generalises the move's offset; `resize_annotation` maps
  the shown `/Rect` onto the new one, every `PLACED` entry with it, `/RD` scaled. The `/AP` is kept for every
  subtype: §12.5.5's Algorithm 8.1 step 2 draws it into the new rectangle, so nothing is constructed.
  `Degenerate` and `NotFinite` refused, a widget refused. `Edit::Resize { annotation, from, to }`,
  `Done::Resize`, protocol byte 13, Table 167's bit 8 asked as for a move.
- **Held by** `pdf-model` `tests/shown_annotations.rs` (eight: tab order, link, retrieval and `/OBJR` places
  after a move and a deletion; the saved tree without the reference; a square resized with `/RD` and its
  `/AP` saved and reopened; a highlight resized twice; refusals), `viewer-core` `tests/rearranging.rs` (two:
  a dragged resize saved and undone; bit 8 at on, ask, off) and `tests/headless.rs` (an element follows a
  moved note and is withheld once it is deleted — planted: with `hidden_objects` unwidened it fails).
- **Teaching**: fourteen stages re-read whole and stamped; form walk Stage 6 now names resize and the
  `/OBJR` cleanup, text walk Stage 3 the withheld deleted annotation; the other twelve stand.
- **Left**: an `/OBJR` to an annotation whose `/StructParent` is absent is not searched for (ADR 8165's
  cost); `/W` and `/BS` widths are not scaled (ADR 8166's); no host sends a move or a resize yet.
- **Ledger**: §12.5.1, §12.5.5 and §14.7.5.3 stay `implemented`, each with the new tests and a sentence.

**Gates.** `final.sh` (`-p` the 32 reverse dependencies of `pdf-model`; fuzz; the corpus walk, `raster_golden`,
`drawn_while_read` in `gates`), run twice. The first found rustdoc 101 (a private link in `Placement`'s comment,
corrected) and two `viewer-gtk` `stand_in` tests failing on "no owned Xvfb display became ready within five
seconds", which pass alone. On the final source, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(9 313 of 9 313; audit-diff failed 0, expected 0), rustdoc 0, corpus walk 0, `raster_golden` 0,
`drawn_while_read` 0, fuzz 0; conformance 100, its one failure this paragraph's placeholder. Conformance alone,
rerun on this record: 0 (559 of 559).
