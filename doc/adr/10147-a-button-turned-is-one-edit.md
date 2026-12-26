# 10147 — A button turned is one edit: its value and what it does

Status: accepted. Session 3310. Review 3308's C04, C05 and C07; review 3318's C01, C02 and C03. Clauses: ISO 32000-2 §12.5.6.19, §12.7.5.2.3, §12.7.5.2.4.
**Amended by ADR 10319**: a click on the page is one step to undo.
Amends ADR 10109. The levels are ADR 1144's.
Code: `crates/viewer-core/src/command.rs` (`Edit::Turn`), `viewer/editing.rs`, `viewer/pointer.rs` (`operate`, `turn_granted`,
`waits_for_its_value`), `crates/viewer-host/src/form.rs` (`turned`), `crates/viewer-confined/src/protocol/edit.rs`.

## Context

A box turned from the keyboard or in a toolkit's control was two commands, a value and an activation. The reader's level for filling in a form
is asked about the value alone. At `ask` the box's action ran while the question stood on the screen, and after a "no" it had run for a box that was
never turned; at `on` it ran although the value was refused. An undo also took two presses.

## Decision

**`Edit::Turn` names the widget, its field and the value, and the core does both.** The level is asked once, for the pair. A refusal or a "no" leaves
the value and runs nothing; a "yes" gives the value and then activates the widget. One undo takes both back.

- **A click on a control placed over the box is this edit and nothing beside it.** The toolkit turns the control as the button comes up, and the
  control says so. The window tells the core neither the press nor the release, which would perform the box's `/D`, `/U` and `/A` a second time, and
  the release's before the level is asked. `/D` is then performed with the turn and not as the button goes down, and a press let go of beside the
  box performs nothing. A radio button that stays on by Table 229's `NoToggleToOff` takes no value, so its click is told as the press and the
  release it was. The edit carries where the button came up, for Table 240's `IncludeCoordinates`.
- **An assistive technology's click is this edit too**, in every window: it has no button to hold down.
- **A click on the page stays a value and a pointer's press and release**, because the press has to answer before the button comes up. Its
  release is what performs the action, so a release on a button whose value waits, or was refused, performs no `/U` and no `/A`; a "yes" performs
  them. Table 197's `/D` has run by then: it belongs to the press. Where the press puts a question up, the window tells the core the release that
  comes while the card is there, or the core would never learn what waits. Such a click is two steps to undo, its value and what its action did.
- `Command::Activate` gives a field no value. It is for push buttons and for annotations that are no fields. A host may still set a box's value and
  then activate it, as a caller of the C interface's viewer does; the activation then waits for the value's answer, as a click's release does.
- The C interface's `quorra_window_toggle_field` sends the one edit, and the header says that nothing else goes with it.
- The confined worker's protocol carries the edit as a message of its own, so its version goes up.

## What shows it

`crates/viewer-host/tests/field_keys.rs`; `viewer-ui`'s `window/headless/a_box_and_a_question.rs`; the control handlers in `viewer-gtk`'s
`host/turned_controls_tests.rs` and `confined/tests/filling.rs`, `viewer-qt`'s `host/tests/turned_controls.rs` and `viewer-ffi`'s `window/activated_tests.rs`.
