# 7333 — A form's run carries its host's wall, and a form calculation's test holds its runner off the clock

Session 2891, the second item of a clause round. Status: **accepted and built**
(`pdf_script_worker::form_wire::FormRun::wall`, `wire::VERSION` 4, `worker/form.rs`'s `HeldRealm`;
`crates/viewer-gtk/src/confined/tests/form_scripts.rs`; `crates/pdf-script-worker/tests/form_script.rs`).
Context: ADR 1609, which set `pdf_script_worker::DEADLINE` at 250 ms a trigger; ADR 5014, which lets
a host state the deadline and the wall "for a host whose verdicts must not be a measure of the
machine"; ADR 2525, the view state's one-second sequence budget; ADR 5501, which put a form's scripts
through the confined worker.

**Amended by ADR 7389 (session 2898): the third clock is a host's to state (`viewer_core::Command::SequenceBudget`), and both form-calculation tests state it out of the way. Amended by ADR 7390: an activation a clock ended names it.**

## The failure

Round 2887's gate run failed `viewer-gtk`'s
`a_form_s_calculations_through_the_worker_are_the_in_process_ones` after 122 s: "the confined window
never heard Total calculated from Units". It passed in that run's first attempt and three of three
alone. Its stderr held one more line: "the XFA form: the activation ended on its steps limit after 2
runs, and nothing it calculated is kept (page 380)".

## The cause

There is no race between the worker's reply and the main loop. A run was stopped by a clock. A
calculation through the confined window crosses three processes for every question it puts: the
script worker asks the window's runner, and the runner asks the viewer worker's form. Three clocks
stand over that work:

1. the run's deadline, 250 ms, which the host may state (`ScriptWorker::with_deadline`);
2. the JavaScript form realm's wall, 100 ms. ADR 5014 let a host state the wall of a field event's
   run, but a form's run carried no wall, and the worker built its form realm under `FIELD_EVENT`
   whatever the host stated. A host could not move it;
3. the view state's sequence budget, one second for the whole activation (ADR 2525), which a host
   in process may move (`ViewState::hold_sequences_to`) and no `viewer_core::Command` reaches.

The first two both end an activation as "ended on its steps limit", so round 2887's line names
either. After the stop the activation keeps nothing it calculated, nothing triggers another
calculation, and the test waited its whole two minutes. The clocks did what they are for. The
defects are a bound a host could not state, and a test whose verdict depended on all three.

## Decision

1. **A form's run carries the wall** as a field event's run does: `FormRun::wall`, whole
   milliseconds on the wire after the steps, and the protocol's `VERSION` is 4. The client sends
   its own wall. The worker builds its form realm under the first wall it is sent, holds it for the
   worker's life, and refuses a later run stating another, as `worker.rs` does for a document's
   realm. A `FormCalc` run is held to counts alone and does not read it. Every product host still
   sends `DEFAULT_WALL`, so nothing a person runs changes.
2. **The test gives both sides one runner maker**: `viewer_host::scripting`'s worker with its
   deadline and its wall stated out of the way, one minute each, as `pdf-script-worker`'s own
   count tests do. Both sides open the document with scripts off, then take `Command::Scripts`
   with that maker, then the same keystrokes, in the same order. The confined window's
   `WindowRunners::told` takes the maker as it takes any level's.
3. **The third clock stays, and is named.** Moving it through the confined worker needs a command
   that crosses its wire, in crates this round does not own. It allows four times the deadline that
   fired, for the whole activation.

Rejected: lifting `DEADLINE` or `FIELD_EVENT`'s wall (they protect a person typing into a form; the
defect was the test's and the wire's, not the bounds'); an environment variable for either (a test
cannot set one safely beside other test threads, and a product host would gain a switch for a
bound).

## Evidence

The probe: eight busy loops pinned to one processor with the test, and the script worker alone at
lower priority through a `PDF_SCRIPT_WORKER` wrapper, so that only the runs are starved. With every
process at equal priority the old test passed three of three, because the scheduler favours a woken
task. With the whole test at `nice 19` GTK itself starved past a 300 s timeout and gave no verdict.

- The old test, worker at `nice 19`: failed three of three, each with round 2887's two lines.
- Item 2 alone, worker at `nice 10`: failed, "steps limit" and no sequence line, which is the
  form realm's 100 ms. That is how the second clock was found.
- Items 1 and 2, worker at `nice 10` and at `nice 19`: stopped by the sequence budget alone, the
  third clock, which counts the worker's first start.
- `form_script.rs`'s `a_form_s_javascript_is_held_to_the_wall_its_host_states`: twenty thousand
  loop steps finish under a one-minute wall and stop under one of a millisecond. With the realm
  built under `FIELD_EVENT` it fails at 0.11 s.

The round's record has the counts under the brief's probe. `viewer-confined`'s own test of the same
name builds its runners with `viewer_host::scripting(level)`, so it keeps the first two clocks. That
crate was not this round's to edit, and the record names it as left.
