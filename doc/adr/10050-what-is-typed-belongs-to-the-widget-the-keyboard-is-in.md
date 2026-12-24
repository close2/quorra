# 10050 — What is typed belongs to the widget the keyboard is in

Status: accepted. Session 3289. Review 2375's F01. Clauses: ISO 32000-2 §12.5.1, §12.6.3 Table 197, §12.7.5.3.
Code: `crates/viewer-ui/src/bin/quorra/typing.rs`, `typing/aiming.rs`, `keys.rs`, `obscured.rs`, `dispatch.rs` (`follow_the_focus`).

## Context

`quorra` draws the page itself, so it holds the caret and the selection of the field being typed in. It named that field by the point a
press landed on. The page then moves under the point: a scroll, a zoom, a page turn or a script that moves the focus. The next key was asked
about whatever stood there now, and what was typed went into another field or into none.

## Decision

**The window keeps the widget's object and asks for its place when it needs one.** After every command the window looks at where §12.5.1's
focus is, and the keyboard follows it: into the field a script or a Tab moved to, and out of one that is gone, hidden or read-only.
A field the core committed because its page left the window (ADR 9986) is left in the same step.

The native hosts and the C interface place a control or name a widget already, so nothing changes there.

## What shows it

`window/headless/typing_and_its_field.rs`.
