# 10263 — A caller of the C interface is told which field's change still waits

Status: accepted. Session 3338. Review 3337's C04. Answers the last line of ADR 10192's *What it costs*.

Code: `crates/viewer-ffi/src/form.rs`, `src/window/shown.rs`, `include/quorra.h`,
`hosts/windows/Quorra.App/WaitingFields.cs`, `Controls.cs`.

## Context

The C interface's window answers with the fields' values, and a caller writes them into controls of its own. Where a
change to a field waits behind a page's read, the answer is from before it. The Windows application wrote it back
into the box somebody was typing in, took a click's value from it, and dropped a choice that went back to the option
the older value named.

## Decision

**`QUORRA_FIELD_CHANGE_WAITS` is one more bit of a field's flags**, set in what `quorra_window_fields_read` answers
while a change to that field waits. The value beside it is from before that change. A control the caller keeps for
the field shows what the person did and is not written to.

**When the last such change is made or given up, `QUORRA_OWED_CONTROLS` is owed naming no control to be made anew.**
It is the record that already says that the values are to be read, so a caller that knows nothing of the bit reads them
once more and is right again.

**The Windows application asks one small type** (`WaitingFields`) whether to write a value and what a click means. It
is free of the toolkit, so `tools/dotnet-check.sh` runs its cases.

## What it costs

A flag that is about the window and not about the document, among flags that §12.7.4.1 and its neighbours define. The
header says which it is. A caller built against the older header keeps the older behaviour.

## What was not chosen

**The new value in the answer.** A field may take less than it was sent, and only the viewer knows (ADR 10181).

**A call of its own for the waiting fields.** It would be read at another moment than the values it is about.

## What shows it

`a_field_whose_change_waits_says_so` in `in_order_tests.rs`; `drive_a_window.c`, which reads the bit through the
header; `header_and_library_agree.rs`; and the waiting-field cases of `Quorra.Chrome.Tests`. The application itself
was built and not run: this project has no Windows desktop to run it on.
