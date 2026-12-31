# 11573 — A key held as the window gets the keyboard is not a key pressed

Status: accepted, 2026-12-31. For the two windows on winit, `quorra` and `quorra-confined`. Mends the cause of trap 120 in them.
Code: `crates/viewer-ui/src/winit_input.rs`.

## The question

On X11 and Windows winit reports a press of every key that is down at the moment a window gets the keyboard, and marks it `is_synthetic`. The windows took it for a press. Two things followed:

- **A key pressed elsewhere acted here.** *Enter* on a file's icon, still down as the window comes, was an *Enter* in the window.
- **One press counted twice**, where the window gets the keyboard between the key going down and the event of it arriving: the made-up press, then the true one. A presentation began and ended
  within a millisecond.

## Decision

A press winit made up does nothing, in the window, in the window that asks before a document is open, and in a clip's window. A *release* it makes up, as the window loses the keyboard, is taken:
what a key does while it is held ends then. Shift, Control and Alt are read from winit's own report of them, so a modifier held from before still counts.

## What it costs

A key held on through the change of window repeats, and winit does not mark the repeats: after the keyboard's delay, about half a second, they arrive as they do in every program.

## Not chosen

**To take the made-up press and drop the true one after it.** Which of two presses is the second of one cannot be told from two quick ones.
