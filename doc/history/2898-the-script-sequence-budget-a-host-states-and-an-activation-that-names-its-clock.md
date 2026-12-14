# 2898 — The script sequence budget a host states, and an activation that names its clock

2026-12-14, `pdf-viewer-lane7`, `round-2898` (`main` at cbd91eed3), a script round. ADRs 7389, 7390.

- **`Command::SequenceBudget(Duration)`** (ADR 7389) is `Command::MemoBudget`'s shape. It applies to
  every open document and every later one through `ViewState::hold_sequences_to`. The default is
  `pdf_model::view::MAX_SEQUENCE_TIME`, now public, and no product host sends it. It crosses
  `viewer-confined`'s wire as tag 69, in whole milliseconds. That protocol has no version number to
  bump: an older worker refuses the tag by name. Tests: `viewer-core`'s
  `the_sequence_budget_reaches_every_open_document_and_every_later_one`, and the round trip.
- **The worker's first start counts against the budget** (ADR 7389 item 3). The budget's reason is
  the reader's wait, and the start is part of it. Leaving the start out would mean starting the
  worker at the open, which *Nothing eager* forbids. `script_open spawn_ms` already times it.
- **Both form-calculation tests state all three clocks out of the way.** `viewer-confined`'s twin now
  takes the GTK test's `Unhurried` runner. Both sides of both tests are sent `SequenceBudget` of one
  minute and then the level, after an open with scripts off. The twin's `at_warn` test takes the
  budget too.
- **Probe** (ADR 7333's): each test pinned to one processor beside eight busy loops, and the script
  worker alone at `nice 19` through `PDF_SCRIPT_WORKER`. The twin passed 5 of 5 (23–33 s) and
  the GTK test 5 of 5 (19–41 s). The twin as it stands on `main` failed 3 of 3 under the same
  probe. Each failure printed item 2's new sentence, naming the worker's 250 ms deadline.
- **An activation a clock ended names it** (ADR 7390). The line used to say "ended on its steps
  limit" whatever stopped the run. It now quotes the stopping run's own sentence, and its typed
  answer is `Ended::Stopped`. `Ran` gains no field: the owner's
  `document_trigger_timing_residual_audit.rs` builds it by struct literal. `ThroughRunner` now
  names the sequence budget. One test per clock in `pdf-script-worker/tests/form_script.rs`: the
  deadline (new, 1 ms), the wall (1 ms, amended) and the sequence budget (amended).
- ADR 7333 carries an amendment line. Ledger: K.2 `implemented` → `implemented`, unchanged. No
  question filed. Owner audit files: none edited. Teaching: eleven stages read whole against the files
  as they stand and stamped, with nothing changed: the page walk's Stage 7; the form walk's Stages
  2–5 and whole walk; the text walk's Stage 5 and whole walk; the signature walk's Stages 3–5.
- Left: no product host offers the budget as a preference, which nothing asks for.

**Gates.** The round's gate script on the final source (stamps equal, f88af2b934ef1bad): fmt 0,
clippy 0, clippy_engine 0, bins 0, windows 0, nextest 0 (9112 run, 9112 passed, 85 skipped;
audit-diff: failed 0, expected 0), nextest_engine 0 (67 passed), doc 0, model_corpus 0,
raster_golden 0, drawn_while_read 0, model_script_corpus 0, script_corpus 0, fuzz 0. Conformance
100 on this paragraph's placeholder alone (`every_record_since_the_rule_states_its_gates`); rerun
alone on these figures, it exited 0 (540 of 540).
