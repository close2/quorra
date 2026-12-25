# 10108 — A widget activated without a pointer is pressed and released

Status: accepted. Session 3301. Review 3298's C03 and C09. Clauses: ISO 32000-2 §12.5.6.19, §12.6.3 Table 197, §12.5.1.
Amends ADR 1357; the order is ADR 7936's.
Code: `crates/viewer-core/src/viewer/pointer.rs` (`activate`, `operate`, `out_of_reach`).

## Context

`Command::Activate` performed a widget's `/A` and nothing else. A click also raises Table 197's `/D`, `/Fo` and `/U`, takes the focus from the
field that had it, commits what was typed there, and raises a hybrid form's own events. A button whose work a producer put in `/U` answered
a click and did nothing for Enter.

## Decision

**A widget activated is pressed and released**: the widget left blurs and commits, then `/E`, `/D`, `/Fo`, `/A`, or `/U` where no `/A`
is stated, by Table 197's own precedence, and `/X`. `/E` and `/X` are for the pointer's way in and out, so neither runs where the pointer is over the
widget already. A hybrid form's template hears the same: enter, down, up, exit. The widget has the focus afterwards.

The commit is a step of its own for the undo, so a reset pressed by a key is taken back without the typing before it (ADR 10146).

**One that a click would not reach, hidden or read-only, does nothing, and that is said** by its field's name with the clause: a key pressed or
a C program's call would otherwise look lost. An object that is no widget is activated as before.

No position is handed on, since there is none: an activated submit button sends no coordinates.

## What shows it

`crates/viewer-host/tests/field_keys.rs`.
