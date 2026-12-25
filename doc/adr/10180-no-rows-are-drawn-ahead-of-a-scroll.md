# 10180 — No rows are drawn ahead of a scroll

Status: accepted. Session 3321. Review 3303's P03, its second step, and reviews 3312's C01, C02, C05 and
C08 and 3320's C04 and C05. Leaves ADR 0391's stand-in and ADR 1289's sharp pass as they are. What
ADR 0386 §3.3 records the owner declining, putting off the real frame until a gesture ends, stays declined.

Code: none. `crates/viewer-device/src/renderer/thread.rs` is where it would be.

## Context

Every step of a scroll is a whole frame of the window, though it shares nine tenths of its pixels with the
one before. Since a page stands on whole device pixels (ADR 10141) those tenths are the same pixels, moved.
So a margin was tried: after a frame that scrolled, the render thread drew half a window of rows beyond the
edge, and while they lasted a step was the frame and its margin, both moved and presented.

## Decision

**There is no margin.** A scroll is drawn a frame at a step, with a stand-in between where the page costs
more than a refresh. What was tried does not earn its place:

- **The heavy page, which it was meant for, gains nothing.** A draw handed to the device cannot be taken
  back, so a margin begun may hold up the frame the next step is waiting for. The only margin that never
  does is one that fits, with its frame, into one refresh; a page that light already scrolls a frame a step.
- **The light page gains work saved and no smoother picture**, and nothing measured the work. Principle 2
  asks for a number before the optimisation, and there is none.
- **It cost most of the renderer's reasoning.** The thread could no longer read the view from its jobs,
  because a step inside a margin sent none. So the window told it at every present where it stood and until
  when it would ask for nothing; a second kind of present, a prediction of the margin's cost and a texture
  of half a window came with it, and each review of it found further states it had not covered.

**No sharp pass begins in the middle of a scroll, and that needs no rule of its own.** With no margin, every
step whose view differs from the frame on hand asks for a frame, so a job is the word that the view moved.
The thread begins the pass only after a silence as long as the pass is predicted to take (ADR 1289), and a
job arriving in the silence is drawn instead and starts it anew. A person who pauses for longer than that and
goes on may wait behind one pass, for no longer than the pause was: that is ADR 1289's bound and not this
decision's.

## What it costs

A light page is drawn at every step of a scroll, as it always was.

## What would reopen it

- **A draw that can be interrupted, or a device with a second queue** that the program may use. Then a margin
  can be drawn for a page of any weight without holding a step up, and the heavy page gains.
- **A counted row** that plays a scroll and shows its drawing work, margins included, falling by more than
  the margins add. Then the light page's case is made.

## What shows it

`crates/render-raster/tests/a_moved_frame_is_the_frame_there.rs` holds the property a margin would rest on,
which the stand-in rests on too. The sharp pass's wait is held by the tests of ADR 1289.
