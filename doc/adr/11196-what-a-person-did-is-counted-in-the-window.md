# 11196 — What a person did is counted in the window, whatever the worker says of it

Status: accepted. Session 3480. Closes 3401-N01.
Code: `crates/viewer-host/src/kept_edits/unwritten.rs`; `KeptEdits::a_change_is_unwritten` in
`crates/viewer-host/src/kept_edits.rs`; `holds_unsaved_work` in `crates/viewer-ui/src/bin/quorra-confined/exchange.rs`.

## The fault

A confined window took the worker's word for whether its document holds unsaved work (`Event::Dirty`). A worker a document has
taken over can say that nothing is unsaved, and the close then said nothing of what was lost.

## Decision

**The window counts the person's steps itself**, from the commands it sent and the saves it wrote. A close speaks where the worker
says there is unsaved work *or* the count does.

- A step is one edit, or one field's typing up to its commit, as an undo counts it (ADR 7933). Undo and redo walk back and forth over
  the steps. The state a save wrote is remembered by the number of the last step in it, and only once its bytes are on the disk.
- The count goes on where the list kept for another worker has ended (ADR 9821): it holds a number a step and no edit.
- What the worker says of an edit is believed where the person is told the same: a refusal, a question, an edit passed over.

**It says one sentence too many rather than one too few**, as ADR 10320 chose for what still waits. The worker compares states: a value typed and typed back is
clean there, and is a change here. An import counts though the document may have taken nothing from it.

## What it does not do

- The mark in the title stays the worker's word. It claims no safety, and a mark over a document whose state is the file's would be
  wrong more often than a lying worker is met.
- What a button or a script of the document changed is the worker's to tell; nothing on this side knows of it.
- The confined GTK window says its sentence from `a_change_is_out` still; it takes the new count with one word.

## Rejected

- **Marking the document unsaved after any edit until a save.** An undo back to the saved state would ask about nothing.
