# 9032 — The compose watcher hears the drawing's end from a drop guard

Session 3104. Status: **accepted, built** (`viewer-device`'s `compose.rs`: `Ended`, `Drawing`,
`watched_drawing`; test `compose::tests::a_drawing_that_panics_ends_the_watch_and_carries_the_panic`).
Review 2317's C05. Context: ADR 1831; `viewer-host`'s `loading.rs`, whose `Ended` guard is the same
construction.

## The question

`compose_pages_watched` draws on a scoped thread and watches it from the calling one. The watcher's
loop ended on a `None` the drawing thread sent after `compose_pages_showing` returned, or on the
channel disconnecting. Neither could happen after a panic: the closure borrowed the `None`'s sender
from the frame, and the looks' sender lives in the sink, so both outlived the panic, and the loop
timed out every `looks.every` for ever without reaching the join that carries the panic on. Release
builds abort on panic; dev, test and fuzz builds unwind, so there a failing draw became a hang.

## The decision

- **The end is sent from a drop guard the drawing thread owns.** `Ended` holds a sender and sends
  `None` in `Drop`, and the thread's closure moves it in, so the end is sent on return and on unwind
  alike. The loop then reaches `drawing.join()`, whose `Err` is `resume_unwind`'s as before.
- **The drawing is a parameter of an inner function** (`watched_drawing`, over the `Drawing` function
  type), `compose_pages_showing` in the product, so the test can hand it a drawing that panics. The
  public `compose_pages_watched` is unchanged.
- The test's looks are an hour apart; before the change it waited its thirty-second guard out and
  failed, after it the panic arrives at once.

## Cost

One small type and one indirection through a function pointer per watched arrangement.
