# 10319 — A click on a box of the page is one step to undo, and the confined window's click turns the box

Status: accepted, 2026-12-26. Reviews 3318's C03, its open half, and 3298's C03 in `quorra-confined`. ISO 32000-2 §12.5.6.19, §12.6.3
(Table 197), §12.7.5.2.3. Amends ADR 10147, which had such a click as two steps, and ADR 1987.
Code: `crates/viewer-core/src/viewer/pointer.rs`, `open/edits.rs` (`turned_just_now`); `crates/viewer-ui/src/bin/quorra-confined/input.rs`.
Tests: `viewer-host/tests/field_keys.rs`, `window/headless/a_box_and_a_question.rs`, `quorra-confined/keyboard_tests.rs`.

## Context

A click on a check box drawn on the page reaches the core as a value, a press and a release, because the press has to answer before the button
comes up. The core counted the value and what the action did as two acts. One undo then left the box on and gave back the field it had
emptied: a state the form never had.

In `quorra-confined` the click was a press and a release and no value. A pointer gives a field no value, so the box's action ran and the box stayed
off. ADR 1987 says there that a check box toggles; it did not.

## Decision

- **The three commands are one act.** A press that comes in the very next command after a value given to the button under it goes on with that
  value's act, and the release goes on with the press's. An activation behind a value does the same. Any command in between, or anything logged
  since, and the click is an act of its own: a person who turned a box with a key and clicks it later has done two things.
- **`quorra-confined` asks its worker what is under the press.** For a box or a radio button it sends nothing until the button comes up over the
  same one, and then `Edit::Turn`, as a toolkit's control does. `/D` is performed with the turn, and a press let go of beside the box performs
  nothing. Every other click is the press and the release it was.
- **The release of a press the page had is the page's**, whatever card came up in between. A card takes the presses made on it.

## What an undo leaves

A field that an action hid (§12.6.4.11) stays hidden after the undo. Hiding is the state of the view and not of the document (ADR 0120), it is
in no save, and an undo is of the document's values. That holds for every action in every window and is not changed here.
