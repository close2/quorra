# 10146 — An answer's work goes with the act that asked, and never takes the undone work away

Status: accepted. Session 3310. Review 3308's C01, C02, C03 and C08. Clauses: ISO 32000-2 §12.6.4.17, §12.7.6.3, §12.7.6.4.
Amends ADRs 10106 and 7933.
Code: `crates/viewer-core/src/open/edits.rs` (`Beside`, `keep_what_an_answer_did`, `step_between`, `typing_elsewhere`),
`viewer/scripts.rs` (`another_act`), `crates/pdf-model/src/view/scripts/events.rs` (`apply_next_resumed`, `runs_for`).

## Context

An answer comes when the person gives it. By then they may have undone something, filled another field or set off a second script whose
question waits behind the first. A log that knows only its last entry puts the answer's work beside that entry, whoever made it, and an
answer that arrives after an undo cut the undone entries off, as a new edit does. A person who answered a question could no longer redo.

The same confusion joined a typing nobody had left to the next field's value: one undo took back both.

## Decision

**Every act has a number.** A command is one act. The entries of the log remember the act that made them, and a script's run remembers the
act it was started by, so its outcome says whose it is however late it comes.

| where the act that asked stands | where the answer's work goes |
|---|---|
| it made the last entry the person has not undone | beside that entry, undone with it |
| it was an undo or a redo doing earlier work again | beside the last entry: the work is that entry's |
| anywhere else: later entries, undone, or it logged nothing | a step of its own, put in where the person is |

- **A step put in leaves the undone work behind it.** Only a person's new edit gives up what was undone. The answer is no new edit, and neither
  are scripts allowed late. One that adds a page is the exception, by ADR 10082's rule about numbers (ADR 10166).
- **A value given to one field ends the typing in another**, as an act before it. So the typing is committed, with its `/V` script, whichever
  way the person left it: a click, a key, an assistive technology.
- Two answers are two acts, also where a print held both.

## Alternatives

- *Put the step where the asking act stands in the log.* An undo would then stop at a place the person has long left, and every later edit
  would be replayed over a value it never saw.
- *Refuse an undo while a question is out.* The question may be a script's and stay out for minutes.

ISO 32000-2 says nothing of undo, so all of this is a choice.

## What shows it

`crates/viewer-core/tests/unsaved_mark.rs`; `window/headless/typing_and_its_field.rs` in `viewer-ui`.
