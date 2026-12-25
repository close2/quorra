# 10167 — An undo that passed no edit is said, and not made again

Status: accepted. Session 3315. Review 3318's C04 and C05. Amends ADR 9821. Clauses: none; ISO 32000-2 says nothing of undo.
Code: `crates/viewer-core/src/event.rs` (`Event::PassedNoEdit`), `viewer/navigation.rs` (`move_cursor`), `crates/viewer-host/src/kept_edits.rs`.

## Context

A confined window keeps the edits its person made, and each undo among them, to make them again in the worker that replaces a dead one. The viewer
counts steps the window does not know of: a reset button's press, and what a script did once its question was answered (ADRs 10051, 10106). Fill a
field, press the reset, undo: the field is back. The list held the field and the undo, so after a worker's death the undo took back the field, and what
the person typed was gone. The other way round, a redo that found nothing to give back would give back an edit in the new worker.

A button turned is one exchange, its value and its action together (ADR 10147). The list took any question and any refusal in it to be about the
value, so a box whose action hands over a clip was dropped where the clip was refused.

## Decision

- **The viewer says of an undo or a redo that it crossed no edit of the person's**, with `Event::PassedNoEdit`: it moved only what the document did to
  its own fields, or nothing at all. The window leaves that undo out of the list. A step that crossed both is the person's.
- **An undo or a redo is the last command of its exchange**, so that the event can only be about it.
- **Of a field's value, only the questions and refusals of the two levels it is given under count**: filling in a form, and a read-only field.
- The C interface carries the event under a number of its own. A caller whose viewer keeps its own log has nothing to do.

Counting the document's steps in the window was the other way: it would have to know every act that makes one, which is the viewer's to decide. Making
the document's steps again would perform its actions a second time (ADR 9821).

## What shows it

`crates/viewer-host/tests/edits_made_again.rs` and the tests in `crates/viewer-host/src/kept_edits.rs`.
