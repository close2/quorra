# 3005 — A deleted annotation's object reference is searched for, and a resize keeps its border

2026-12-17, `pdf-viewer-lane3`, branch `round-3005` on `main` `053452a7d`. ADRs 8245 to 8247 (8248 to 8252
unused); no question. Lane 3, general: round 2995's Left, then two test faults the merges found.

- **`/OBJR` without `/StructParent`** (ADR 8245): where a deleted annotation states no key, or its key leads
  to an element whose `/K` does not name it, the save searches the tree from the root for every element
  whose `/K` holds a §14.7.5.3 reference to it — `Tree::reference_holders`, the widget search of ADR 1151
  with the budget the caller's (a page turn `MAX_OBJECT_SEARCH`, a save `MAX_ELEMENTS`), each element
  entered once, `MAX_DEPTH` deep. Each holder loses the reference as under ADR 8165, written in the same
  §7.5.6 update. Where the search spent its budget or passed over an inline element (no number to write
  it under), `Written::structure_unsearched` names the annotation and viewer-core reports it on save.
- **Border on resize** (ADR 8246): Table 168's `/W` is "in points", Table 166's `/Border` "all in default
  user space units", the unit of `/Rect`: lengths, not shares of the rectangle, so a resize keeps them —
  derived, not chosen. §12.5.4's "completely inside" holds at every width by ADR 0674's construction.
- **Two test faults** (ADR 8247): `script_requests` ran the open action under the host's 250 ms worker
  deadline, 100 ms wall and one-second sequence budget, which a loaded machine can exceed; at `on` it now
  runs `Unhurried`'s worker with both at a minute and `Command::SequenceBudget` of a minute, as
  `tests/scripts.rs` does (ADR 5014). `tree.rs:1464`'s `assert_eq!(…, [])` took its element type from
  `serde_json`'s `PartialEq<Value> for u8` under `pdf-script-worker/engine` — reproduced with
  `cargo check --tests -p viewer-accessibility -p pdf-script-worker --features pdf-script-worker/engine`
  (E0282), and fixed by stating the element type, `[0_u8; 0]`.
- **Held by** `pdf-model` `tests/shown_annotations.rs` (three: an unkeyed highlight's reference two levels
  down taken out with its sibling sequence kept; an inline element reported; `/BS /W /D` and `/Border`
  kept through a resize) and `structure/tests.rs` (the search's budget reported when it bites).
- **Ledger**: §14.7.5.3 and §12.5.4 stay `implemented`, each with the new tests and a sentence.
- **Left**: a reference held by an inline element is reported, not removed; host gestures for resize;
  ADR 4176; the Zapf Dingbats face for issue13597's ✃.

**Gates.** `final.sh` (`-p` the 32 reverse dependencies of `pdf-model`; fuzz; the corpus walk, `raster_golden`
and `drawn_while_read` in `gates`; a nextest of `viewer-accessibility`, `viewer-confined` and
`pdf-script-worker` under `pdf-script-worker/engine`), run once, stamps equal: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9 326 of 9 326; audit-diff failed 0, expected 0), rustdoc 0, corpus walk 0,
`raster_golden` 0, `drawn_while_read` 0, fuzz 0, engine nextest 0 (321 of 321); conformance 100, its one
failure this paragraph's placeholder. Conformance alone, rerun on this record: 0 (559 of 559).
