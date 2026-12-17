# 2998 — Six comments say what the code and the clause do

2026-12-16, `pdf-viewer-lane5`, branch `round-2998` on `main` `b40406c12`. ADR 8189 (8190 to 8196 unused); no question.
Lane 5, the second audit lane: the comment half of Q096 (2480-F08, 2481-A08, A09) and Q095 (2478-E05, E06, E07). Each was
re-read on `main` and all six held; no code is repaired except F08's three rows.

- **2480-F08** (ADR 8189): `eval` (page 1146, which holds `Put()`), `null` (1147) and `messagebox` (1076, `$host`'s method in
  Example 25.32) have no chapter 25 heading; the rows are gone, so a script's own `func Eval` is called, and the table's
  comment says which names it holds. `upper` already stood once. `chapter_25`'s `a_user_function_may_take_a_name_no_built_in_has`.
- **2481-A08**: `AccessibilityNode::lines`' comment said the lines do not apply `/ActualText`; they carry it, one
  `Character` per section (ADR 2086), and leave out the whole-element `/Alt` and `/E`.
- **2481-A09**: `tree.rs` and `role.rs` name the commands that count (`tools/state.sh accessibility`, `element_bounds_census`).
- **2478-E05**: `MAX_PATCH_GRID_CELLS` and `SurfacePatch::steps` now say the budget's cap, applied last, breaks the whole
  number of steps per lattice cell once a patch's share is under 2 x cells^2 (32^2: a mesh of more than 128 patches).
  Left for an Opus round: rounding the cap down to a multiple of the cells and reporting the coarsening.
- **2478-E06**: the code covers exactly Table 79's and Table 80's two "nothing shall be painted" cases and the derived
  third. The comment said "the three backends"; only `render-cpu` and `print-job` ask. Left for an Opus round: `render-gpu`
  gives Vello the degenerate gradient, and whether Vello paints it is unchecked.
- **2478-E07**: `MAX_EXTENT`'s 2^24 holds every integer index in an f32; the pixel centre `index + 0.5` is exact only below
  2^23. `backend.rs` and the two cast reasons that fed a centre say so; the other cast reasons are about integers and hold.
  Left for an Opus round: lowering the bound to 2^23, or centres in f64.
- **Ledger**: no row moved. No owner audit file was edited. No teaching stage names the files.
- **Left of Q095**: E04, E08, K07, K08, K09, K12, and the code halves of E05 to E07. **Of Q096**: nothing.

**Gates.** `final.sh` (`-p` over the edited crates `pdf-formcalc`, `pdf-render`, `viewer-core`, `viewer-accessibility` and
`pdf-script-worker`, the one dependent of F08's change; the rest of `pdf-render`'s and `viewer-core`'s dependents are
untouched, their edits being comments only): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (1 409 of 1 409, 2
skipped; audit-diff failed 0, expected 0), rustdoc 0, fuzz 0 (no public type changed, run anyway); conformance 100, its two
failures this paragraph's placeholder and the four teaching stages whose files changed (page walk's Stage 2, Stage 4 and
whole walk, text walk's Stage 3), each re-read whole, found true as written, and stamped. The stamps of the run's two ends
differ by those and this record only. Conformance alone, rerun on this record: 0 (559 of 559).
