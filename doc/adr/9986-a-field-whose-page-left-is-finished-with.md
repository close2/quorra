# 9986 — A field whose page left the window is finished with

Status: accepted. Session 3275. Review 3224's S03. Clauses: ISO 32000-2 §12.7.4.3, §12.7.5.3.
Code: `crates/viewer-host/src/form.rs`, `crates/viewer-host/src/native_window.rs`, the refresh of each window.

## Context

What a person types is held by the window's control and committed when the control loses the focus. A wheel turns the page without moving
the focus. The control is then taken away, and in the Qt window the typing stood uncommitted: it was in no field, and a save left it out.

## Decision

**When a window places the fields of the page now shown, it first commits every typed text whose field is no longer among them.**
`TypedPaths::commit_gone` names them and `NativeWindow::leave_the_fields_gone` sends them, so there is one rule. The GTK, Qt and C windows
call it where they refresh, and the confined GTK window, which sends its own commands, calls `commit_gone` where it places its fields.

A page still in the window keeps its typing uncommitted, as before: the person has not finished there.

## What shows it

One test in each of `viewer-host`, `viewer-ffi`, `viewer-qt` and `viewer-gtk`. All four fail with `commit_gone` answering nothing.
