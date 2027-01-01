# 11571 — A kept press waits until the one before it is answered

Status: accepted. Session 3542. Builds on [ADR 10734](10734-a-press-waits-for-its-page-and-the-window-does-not.md), [ADR 11569](11569-a-window-draws-the-last-answer-and-decides-on-the-current-one.md).

Code: `viewer_host::in_order` (`Due::not_yet`, `Turn::not_yet`, `next_due`, `learn`); `native_window::NativeWindow::next_command`; `quorra`'s `App::next_command`.

## Context

A press that cannot be decided is kept, and what the next press is meant for is learnt once the one before it was done. In a window's own process the answer is there as soon as the command has been
handled. Over a pipe it is not. `next_due` took "nobody has said" for "it is not there", and passed the press over with a sentence: of Tab, Space, Space pressed together the first Space was lost and the
rest with it. No window has met it, because none holds a viewer behind a pipe yet.

## Decision

**What waits has three ends and not two**: it is there, it is gone, or nobody has said yet. For the third `next_due` leaves it where it stood, at the front, and says `not_yet`. The window takes everything back into its queue
and asks again at the pace it already has for a press that could not be decided. The second after which a press is given up counts from when it was made, as before.

**A press is passed over for want of an answer only where none can come any more**: something other than the press before it was done between, so that what the screen showed when it was made is no longer to be had.

## Not chosen

- *Waiting for the answer in the drain.* It is the window's thread.
- *Asking on `hear` alone.* A window over its own process hears nothing, and the pace serves both.
