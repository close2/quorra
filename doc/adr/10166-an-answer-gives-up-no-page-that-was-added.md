# 10166 — An answer gives up no page that was added, and a box turned waits as a value does

Status: accepted. Session 3315. Clauses: ISO 32000-2 §12.7.8.3.3, §12.6.4.17, §12.7.5.2.3. Joins ADR 10082 with ADRs 10146 and 10147.
Code: `crates/viewer-core/src/open/edits.rs` (`keep_beside`, `step_between`), `crates/viewer-gtk/src/confined/filling.rs`
(`field_changed_by`), `crates/viewer-host/src/loading.rs` (`may_turn`).

## Context

ADR 10082 makes a page added from another file a step of its own that cuts off what was undone before it: its objects take numbers, and an
entry redone behind it would find its own numbers taken. ADR 10146 puts an answer's work in where the person stands and keeps what was undone.
Both were written against a tree without the other.

`Edit::Turn` (ADR 10147) carries a field's value under a new name. A window that asks "is this command a field's value" by the old one
alone lets the new one through.

## Decision

- **What decides is whether a page was added, and not who added it.** An answer sets values and takes no number, so it is put in before an
  undone page and the page is redone behind it with the field a person filled there. Where a page is among what an answer or a script's
  run brought, the step is ADR 10082's and what was undone goes.
- **The question of a field whose page was undone is still answered.** The run moves what it named in the document there is; the field that asked
  is not there, so nothing is put back in it. The redo commits the field again and its script asks again, and that answer is the commit's.
- **A box turned is a value entered wherever a window counts values.** In the confined window a tick that waits behind a batch stays on its
  control when the batch is answered, and is given up when another file takes the place of the one it was made in. Its action may show another
  page, so it is among the commands whose page is read off the window's thread.

ISO 32000-2 says nothing of undo or of a window's queue, so this is a choice.

## What shows it

`crates/viewer-core/tests/unsaved_mark.rs`; `crates/viewer-gtk/src/confined/tests/filling.rs`; the tests in `crates/viewer-host/src/loading.rs`.
