# 10051 — What a document did to its fields stands beside what a person did

Status: accepted. Session 3289. Review 2375's F02. Clauses: ISO 32000-2 §12.7.6.3, §12.7.6.4, §12.6.4.17.
Amends ADR 9573's last paragraph, ADR 8357 and ADR 9527.
Code: `crates/pdf-model/src/view/beside_the_log.rs`, `crates/viewer-core/src/open/edits.rs`.

## Context

An undo replays the edit log. A reset-form action, an import and a script run by anything but a commit are no entry of that log, so an undo of
one typed field took the values they had set away, or gave back what a reset had cleared. The person had undone one thing and lost several.

## Decision

**Each position in the log carries what the document did there**: the widgets a reset, an import or a script moved, and the values it left
in them. A replay puts them back at the same position. No script runs again.

- **The container that holds the values writes down what moved.** It has no way to change an entry without doing so, which is why no writer
  can be missed. What is kept is the size of what moved, not of the form.
- **Undo goes back in time.** What the document did after an edit was done to a page holding that edit, so undoing the edit undoes it
  too, and a redo brings both back. The standard says nothing of undo, so this is a choice. The other one, keeping a total calculated from
  a value that is gone, would show a page that never was.
- What the opening set (ADR 9573) is the entry before the first edit.

## What shows it

`crates/viewer-core/tests/unsaved_mark.rs`, `crates/pdf-model/tests/forms_data.rs`.
