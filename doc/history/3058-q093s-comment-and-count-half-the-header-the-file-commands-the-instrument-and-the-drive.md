# 3058 — Q093's comment and count half: the header, the file commands, the confined instrument and the drive

2026-12-18, `pdf-viewer-lane5`, branch `round-3058` on `main` `2bf149ddb`. ADRs 8661 to 8664; Q2558.
Lane 5, the second audit lane, Q093 from the back. Each finding was re-read on `main`; two held as stated, one in part, one needed the owner.

- **2470-V08** (ADR 8661): all four statements held. `quorra_event_bytes` is documented for all six kinds it answers (FRESH_COPY and
  POSTER were missing), `quorra_events_bytes` (no such function) is `quorra_event_bytes` in the header and in `kinds.rs`,
  `quorra_window_idle` says that only a call that hands the core a command cancels the read, and `ReaderKind`'s comment says ten of
  `ReaderWord`'s eleven (`Proxy` has no kind; whether it gets one is not decided here). Two more wrong names the new check found:
  `quorra_window_key` (is `_press`) and `quorra_status`. Test: `every_function_or_type_a_header_comment_names_is_declared` names
  those three on the old header and passes on the new.
- **2473-W04** (ADR 8662, answered): holds. `quorra` reaches none of §7.11.4's three commands and says nothing; a sentence has no gesture
  to be printed by, so the gesture is the owner's (Q2558). `menu.rs`'s module comment now states the gap.
- **2473-W10** (ADR 8663, answered): holds by the code's constants (two 200 ms waits, a second worker's start, 2 ms polls), not measured.
  Dropping the device across them changes what the figures time, so it is Q2558's second ask; the example's module comment states the hold.
- **2474-G06** (ADR 8664): partly stale (`quorra` and `quorra-confined` do say `rendering with <adapter>`; the toolkit windows say it under
  `frames`). `drive-windows.sh` now reads that line for each window and records `00-device` (works only for a `(Cpu,` adapter);
  `drive_pins.rs` flags any later line that names a device chooser or runs `env -i`. Test: `a_launch_that_restates_or_empties_the_pin_is_named`
  plants five lines, four of which the old scan passed. The drive itself was not run (it needs the four release windows and Xvfb).
- **Decisions needed**: Q2558 (a gesture for attaching in `quorra`; may the instrument re-warm a device instead of holding it).
- **Left of Q093**: nothing open; W04 and W10 wait for Q2558. No public type changed; no owner audit file was edited. Ledger: no row moved.

**Gates.** `final.sh` on the final source (the `stamp=` lines at its start and end are equal): fmt exit 0, clippy `-D warnings --all-targets` over `conformance`, the six `viewer-*` crates that depend on `viewer-host`, `viewer-ffi` and `viewer-ui` exit 0, worker bins exit 0, Windows lint exit 0, nextest `--lib --bins --tests` exit 100 with 2161 run, 2160 passed, 1 failed (`conformance::records every_record_since_the_rule_states_its_gates`, which named this record's own Gates paragraph, then a placeholder), audit-diff against the empty `expected-failures-current.json` exit 0 with that one failure the only difference, rustdoc `-D warnings --document-private-items` exit 0, conformance exit 100 for the same test alone; fuzz `cargo check --bins` was not run (no public type changed). Teaching: `how-text-is-selected-and-copied.md` Stages 3 and 5 re-read whole against `quorra.h` and stamped, unchanged. This paragraph was written after the run, so conformance alone was rerun on the record: exit 0, 563 tests passed.
