# 10106 — What an answer lets a document do is a step of its own

Status: accepted. Session 3301. Review 3298's C01 and C07. Clauses: ISO 32000-2 §12.7.6.3, §12.7.6.4, §12.6.4.17.
Amends ADRs 10051 and 7933.
Code: `crates/viewer-core/src/open/edits.rs` (`Doing`, `Beside`, `steps_at`; whose act an answer is: ADR 10146), `viewer.rs` (`doing`), `viewer/scripts.rs`,
`crates/pdf-model/src/view/beside_the_log.rs` (`still_entered`).

## Context

ADR 10051 keeps what a document did beside the last thing a person did. A script that puts a question, a print that holds an import and
scripts a reader allows late all do their work after a person has said yes, and by then the last thing in the log can be another field's
typing. Undoing the answer took that typing back too; and what a script did with nothing in the log before it could not be undone at all.

## Decision

**What the document does is kept with the act that set it off, and an answer is an act.**

| what set the document off | where its work is kept |
|---|---|
| a person's own act that is in the log: typing, a commit, a turned box with its action | beside that act, undone with it |
| the answer to a question that act's own script put, where the person has done nothing since | the same act |
| any other answer, scripts allowed late, an import a print held | a step of its own, each one, with what was undone still behind it |
| the opening of the document | the document as it opened, which no undo passes |

- **An undo does not stop inside a typing.** Where a script's work lands between the keys and their commit, the step goes on to the typing's
  start, as ADR 7933 has it for the keys themselves. The document's own steps inside a typing are therefore undone with it.
- A value given to another field commits the typing first, as a step before it.
- A mark-up a person made in the middle of a typing still stands as a step between its two halves. The person did both.
- Scripts allowed late, while nothing has been entered, set the document as it opened. The alternative, an undo in a document nobody has
  touched, would offer to take back something no person did.
- ISO 32000-2 says nothing of undo, so all of this is a choice.

## What shows it

`crates/viewer-core/tests/unsaved_mark.rs`.
