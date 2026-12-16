# 2987 — A gate that judged nothing, and what a piece and a script reach

An audit round, lane 6: queues Q042 and Q043 (reviews 2387 and 2388, fix verification), six findings.
Four still held on main and are fixed; two were already fixed by later rounds and are answered.

- **2387-Y24** (ADR 8101): the turn gate's NOT JUDGED was `process::exit(3)` inside one of three
  `#[ignore]`d tests, so `-- --ignored` killed its siblings unrun and folded a sibling's failure into
  the 3. `not_judged::fail` now fails the gate's own test with `<gate>: the run is NOT JUDGED — …`;
  `tools/state.sh --judged-nothing` reads a failed run as unjudged only where every failed test
  failed so, and `state.sh` and `batch.sh` keep 3 as its section's verdict. Run alone under `cargo
  test` it is red. Test `state_sections::a_gate_that_judged_nothing_is_named_not_judged_and_a_sibling_failure_is_not_hidden`.
- **2387-Y25** (ADR 8102): a banded counted figure the run could not count (no `valgrind`, no
  `script_first_run` example) leaves the launch run NOT JUDGED, named by row and figure. No band
  moved (`doc/todo/02` section 2). Only a walk without the tool reaches it: reasoned, not tested.
- **2388-Y06** answered by ADR 7293 (session 2886): `fenced::value_pages` photographs at 2b a page
  whose stream states a value `integer_reals` cannot answer. **2388-Y05** answered by ADR 6973
  (session 2846): the statement page is composed after the decisions (`stated_by_its_decision`).
- **2388-Y14** (ADR 8103): the view state carries the reader's level for `locked-layer`
  (`reach_locked_layers`, set at `adopt` and `Command::Restrict`), and a script's `OCG.state` is
  asked under it: switched at `off`, switched and said at `warn`, refused at `on`, left with its
  reason at `ask` (a script's assignment is not held for an answer). No level keeps the lock. Test
  `view::scripts::edits::tests::a_script_s_layer_switch_meets_the_reader_s_level_for_a_locked_group`.
- **2388-Y16** (ADR 8104): a split piece that leaves a field behind carries no `/XFA` and no
  `/NeedsRendering`, with one §K.1 warning (merge's reading); a piece keeping every field keeps the
  packet. Test `form_subset::a_piece_of_a_hybrid_form_carries_no_packet_holding_the_fields_it_left`.
- Ledger: K.1 and §8.11.4.5 `implemented`, unchanged; K.1 gains split's code and test.

**Gates.** `final.sh` on the final source (stamps equal at start and end), -p set pdf-model and every
reverse dependency: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9288 passed, 85 skipped;
audit-diff: failed 0, expected 0), doc 0, corpus 0, raster_golden 0, drawn_while_read 0, programs 0,
launch_path 0 (49 banded, 0 not counted), fuzz 0. turn_path 101: 3 of 27 judged clock figures outside
(issue14415 p1, issue19802 p1) at load 26 to 33, with three lanes building; its two sibling tests ran
and passed (Y24's case). conf 100: this paragraph's placeholder alone; conformance rerun on it: exit 0.

Re-read whole and stamped, unchanged: the page walk's stage 7, the form walk's 3 and 5, the
signature walk's 5.

**Left.** 2387-Y09 (`keep_inherited` in `view/writing.rs`), 2388-Y01 (import gating of
`Purpose::ImportData` against `TargetRoot`) and 2388-Y02 (the signed-revision read-only gate beyond
Edit and Save) sit in the files round 2983 is changing; each is for after it merges.
