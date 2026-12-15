# 7765 — A test reads what one action told, not a queue the shared display also fills

Session 2945. Status: **accepted**, in `viewer-gtk`'s `confined::tests::pressing`.
Context: ADR 5165 (a press on a control told to the worker), ADR 7711 (the display not reset), ADRs
4998 and 5070 (a test's claim read through something it does not claim).

## Context

`a_press_on_a_control_runs_the_widget_s_down_action_through_the_worker` presses beside the field's
control and asserted `window.held.is_empty()`, meaning "this press was not told to the worker". It
failed once in three loaded runs of the confined tests (round 2938's record).

## The cause

Every test window of a nextest run is on one Xvfb display with one pointer, at the centre of the
screen, and with no window manager each window maps at the origin, under that pointer. Another
test's window mapping or unmapping is a crossing for this one, which the window's motion controller
tells the worker as `Pointer { action: Moved }`, as it should: the pointer is over the page. Told
while a batch is out, the move waits in `held`. So `held` holds whatever the display did between
`settled` and the press, at any turn of the loop. Measured with every dispatch logged: four copies of
the test at once beside eight pinned busy loops dispatched 77 moves over 80 runs, 61 of them while
the worker was busy, one after `settled` (at 640, 512, the display's pointer). A copy that took two
such moves inside the allocation turn fails as the record's did.

## Decision

The test reads what the window has told or holds — `held`'s length, whether the worker is busy, and
the pointer the window last told — immediately before and after the press, with no turn of the loop
between, and asserts the two are equal. Nothing but the press can move them there. The window is
unchanged: forwarding a crossing is what the in-process window does too.

## Consequences

Two moves at the display's pointer planted before the press fail the old assertion every time and
pass the new one; a press beside the control planted as told fails the new one, with or without the
moves. Crowded and loaded, 80 of 80 runs pass plain and 80 of 80 with the moves planted. The
confined tests' other readings of `held.is_empty()` (`settled`, `published_beside`, the killed
worker's) are conditions a loop waits for, which a crossing delays and never fails.
