# 7389 — A host states the sequence budget, and the script worker's first start counts in it

Session 2898, a script round. Status: **accepted and built** (`viewer_core::Command::SequenceBudget`,
`pdf_model::view::MAX_SEQUENCE_TIME` made public, `ViewState::sequence_budget`; `viewer-confined`'s
command tag `SEQUENCE_BUDGET`; `viewer-confined/tests/scripts.rs` and
`viewer-gtk/src/confined/tests/form_scripts.rs`). Context: ADR 1603 (the one-second budget), ADR 3469
(`hold_sequences_to`), ADR 2525 item 6 (an XFA activation held to it), ADR 7333 (the third clock, left
named), ADR 1609 and RFC 0008 section 6.6 (the worker started on the first trigger).

## Context

ADR 7333 found three clocks between a form calculation's keystroke and its value. It gave a host the
run's deadline and the form realm's wall across both wires, and left the view state's sequence budget,
which a host in process could move (`ViewState::hold_sequences_to`) and no `viewer_core::Command`
reached. In the confined viewer the view state lives in the worker, so no window could move it, and
the probe that starved the script worker alone found the budget the clock that stopped the run.

## Decision

1. **`Command::SequenceBudget(Duration)`**, `Command::MemoBudget`'s shape for `Command::MemoBudget`'s
   reason: the value is the host's, because it is a measure of the host's machine. It applies to every
   open document and every one opened afterwards. The default is `MAX_SEQUENCE_TIME`, one second, and
   no product host sends the command, so nothing a person runs changes. A document cannot send it.
2. **It crosses `viewer-confined`'s wire** as tag 69, in whole milliseconds as a run's wall crosses
   `pdf-script-worker`'s. That protocol carries no version number: the window and its worker are one
   build, and a worker that does not know a tag refuses it by name (`ProtocolError::Unrecognised`), so
   the new tag is the protocol's change.
3. **The worker's first start counts against the budget.** The two readings the decision rests on:
   - *The budget's own reason* (ADR 1603): a person waiting on a commit reads a stop as one. What the
     person waits through includes the start, and a budget that left it out would let a sequence hold
     a window for one second plus however long a starved machine took to start a process, with no
     stop said.
   - *The principle on startup cost*: nothing eager. The worker starts on the first trigger
     (RFC 0008 section 6.6), so the only way to keep its start out of a sequence would be to start it
     before one — at the open, for a document whose scripts may never run — which the principle
     forbids. The start is already legible as itself: `ScriptWorker::open_cost` times it, and the
     timeline prints it as `script_open spawn_ms`, as the principle asks of a cost on the critical
     path. It needs no second accounting inside the budget.

   A host whose verdict must not be a measure of the machine states the budget out of the way, which
   item 1 now lets it do across both wires.
4. **Both form-calculation tests state all three clocks out of the way.** `viewer-confined`'s twin of
   the GTK test takes the same `Unhurried` runner ADR 7333 gave the GTK one (deadline and wall one
   minute), and both tests send `SequenceBudget` of one minute to both sides before the level. Both
   sides open with scripts off and take the same commands in the same order.

## Rejected

- **Subtracting the start from the clock.** The view state would need the runner to say how long its
  start took, through `ScriptRunner`, through the three runners that wrap another
  (`viewer-core`'s, `viewer-host`'s, `viewer-confined`'s relay) and across the confined relay's
  frames, to exclude a cost the reader waits through. Item 3's first reading says that is the wrong
  thing to exclude.
- **Starting the worker at the open** to keep the start out of every sequence: item 3's second
  reading.
- **An environment variable** for the budget: ADR 7333's reason; a test cannot set one safely beside
  other test threads, and a product host would gain a switch for a bound.

## Evidence

The record of session 2898 has the probe counts: each test with the script worker alone at `nice 19`
through `PDF_SCRIPT_WORKER`, as ADR 7333's probe ran.
