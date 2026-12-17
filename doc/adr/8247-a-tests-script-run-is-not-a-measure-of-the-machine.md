# 8247 — Two tests the merges found: a script's run is not a measure of the machine, and an empty slice is typed

Session 3005. Status: **accepted and built** in `crates/viewer-confined/tests/script_requests.rs` and
`crates/viewer-accessibility/tests/tree.rs`. Context: ADR 5014 (the same three clocks in `tests/scripts.rs`).

1. **`script_requests`'s open action ran under the host's clocks.** `opening` set `viewer_host::scripting(On)`,
   whose worker kills a trigger at `pdf_script_worker::DEADLINE` (250 ms), runs the script under
   `Budget::FIELD_EVENT`'s 100 ms wall, inside the view state's one-second `MAX_SEQUENCE_TIME`. The open action
   crosses to the worker and back (`app.launchURL`, then `this.submitForm`); on a loaded machine one clock
   stopped the run before its calls were made, and `a_scripts_calls_reach_the_window_as_the_actions_requests`
   failed once in a merge and passed on retry. The test asks whether the calls reach the window, not how fast,
   so at `on` it runs `Unhurried`'s worker with the deadline and the wall at a minute and sends
   `Command::SequenceBudget` of a minute first, as `tests/scripts.rs` does. No retry was added.
2. **`tree.rs` compared a `&[u8]` with a bare `[]`.** The element type of `[]` is inferred from the
   `PartialEq` impls in scope, and with `pdf-script-worker/engine` in the build `serde_json`'s
   `impl PartialEq<Value> for u8` is one of them, so the workspace nextest with that feature failed to
   compile. The assertion now compares with `[0_u8; 0]`, which states its element type.
