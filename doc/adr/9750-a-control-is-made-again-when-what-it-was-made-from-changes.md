# 9750 — A control is made again when what it was made from changes

Session 3224. Status: **accepted**. Answers reviews 3206 (W23) and 3215 (A06). Extends ADRs 1737, 2104 and 9603.
Clauses: ISO 32000-2 §12.7.4.1 (Table 227), §12.7.5.3 (Table 232), §12.7.5.4 (Tables 233 and 234).
Code: `crates/viewer-host/src/form/built.rs`; `stale`, `build_at` and `takes_over` in
`crates/viewer-gtk/src/controls.rs`; `makeControlsAgain` in `crates/viewer-qt/cpp/window.cpp`;
`quorra_owed_control_remade` in the C library; `Rebuild` in `hosts/windows/Quorra.App/Controls.cs`.

## Context

Each window that places toolkit controls kept a control for as long as the page's fields had the same names and the same
widgets. A script that rewrites a choice field's options changes neither. The control went on listing the old options,
and a choice crosses as a position in Table 234's `/Opt`, so a person picked one word and the field took another. A flag
or a limit a script set was as stale.

## Decision

1. **`viewer-host` decides, once.** `Built` is what a control was made from: everything a toolkit is told as the control
   is made and is not told again on every frame. `remake` compares it with what the page asks for and answers nothing,
   some of the controls, or all of them. The value, the selection and the on state are not in it, because each frame
   writes them. Table 234's `/TI` is not either: it says where a list starts, and a person has scrolled it since.
2. **Only the control that changed is made again, where it stands.** A script that fills one list from another field runs
   as a person types in that other field. Making every control again would take the keyboard from them at each letter.
3. **The new control takes over what the person had in the old one:** the characters, the caret, the keyboard. The
   person did not leave the field, so nothing is committed.
4. **The C library says which.** `quorra_owed_control_remade` answers for each control of a `QUORRA_OWED_CONTROLS`
   record. A caller that rebuilds them all is still right about what they show.
5. **A choice still waiting for the confined worker is given up when its list changed,** and the window says so. Its
   position is another option in the new list.

## Rejected

- **Sending the option's text instead of its position.** Two entries may carry one label, which is why the position
  crosses (ADR 0248).
- **Changing the list inside the standing control.** Each toolkit has a call for the options. None has one for all of
  the flags and the limit, so there would be two paths to one state.

## Consequences

`QUORRA_ABI_VERSION` did not move: the function is new. The Windows window cannot tell a page whose controls were all
made again by a script from another file's page, so there the keyboard goes back to the page, as it did.
