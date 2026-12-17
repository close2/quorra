# 3019 — An import is held and asked once, and an imported comment replaces its namesake

2026-12-17, `pdf-viewer-lane3`, branch `round-3019` on `main` `164163bbc`. ADR 8357 (8358 to 8364
unused); no question. Lane 3, general: ADR 8327's held import, then A1347's option 1.

- **The hold** (ADR 8357): `interact::read_import` reads the FDF or XFDF file and says its statuses;
  nothing is applied and no Table 248 script runs. `Viewer::import` (`viewer/outcomes.rs`) asks the
  reader's level once: `FillInForm` for the values, `Annotate` for the annotations with Table 167's
  bit 8 on all that a replacement takes away, the stricter carried out (ADR 4007). `off` applies,
  `on` refuses out loud, `warn` applies and says why, `ask` holds the file as `Held::Import` behind
  `Event::Asking`, naming each annotation it would replace, until `Command::Answer`. Both routes
  (`Command::Supply`, `Command::Respond`) go through it.
- **Hosts**: the question is the ordinary `Event::Asking`, which `viewer-host`, `viewer-gtk`,
  `viewer-ui` and `viewer-ffi` already ask; no host needed new code.
- **Option 1** (A1347; ADR 4176's refusal retired, 4176 and 8327 amended): an imported annotation
  whose `/NM` its page holds replaces that annotation, which is deleted with its popup and thread
  (`remove_annotation`) in the same §7.5.6 update. Each replacement is reported (`Imported::replaced`).
  Still refused by name: a name used earlier in the same import, a widget or popup holder, and a
  direct `/Annots` entry. `ViewState::import_replacements` answers what would go, without changing
  anything.
- **The log**: an import's annotations are now `Done::Import`, replayed by
  `ViewState::place_imported`. Before this, an undo of any later edit took the imported annotations
  away, which the §12.7.8.3.4 row stated.
- **Held by** `viewer-core` `tests/held_import.rs` (the four levels, a `no`, undo, redo and save;
  with the log entry removed, the undo test failed) and `pdf-model` `tests/forms_data.rs`
  (replaced; refused by name).
- **Ledger**: §12.7.6.4 and §12.7.8.3.4 stay `implemented`; new tests, the undo sentence corrected.
- **Teaching**: read whole and stamped: the form walk's Stages 2, 3, 5, 6 and its whole walk
  (Stage 3 and Stage 6 each gain a sentence about the import), the page walk's Stage 7, and the
  selection walk's Stages 2 to 5 and its whole walk (unchanged).
- **Left**: host gestures for resize. No host sends even a delete or a move yet, and the quorra
  window's dispatch belongs to lane 6 this batch.

**Gates.** `final.sh` (`-p` the 32 reverse dependencies of `pdf-model`; corpus walk, `raster_golden`,
`drawn_while_read`, fuzz), run once, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(9 362 of 9 362; audit-diff failed 0, expected 0), rustdoc 101, conformance 100 (its one failure this
paragraph's placeholder), corpus walk 0, `raster_golden` 0, `drawn_while_read` 0, fuzz 0. Rustdoc's
failure was one link in `interact.rs` naming the removed `import`. That doc comment was fixed after
the run, then fmt 0, `viewer-core` clippy 0 and rustdoc over the whole set 0. Conformance alone,
rerun on this record: 0 (559 of 559).
