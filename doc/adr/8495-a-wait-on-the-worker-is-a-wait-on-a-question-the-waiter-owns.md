# 8495 — A wait on the worker is a wait on a question the waiter owns

Session 3036. Status: **accepted and built**. Context: ADR 8397 (a press in `e`'s mode waits for the
worker's answer about its point), ADR 8429 (a press outside it waits for `Query::FreeTextAt`), ADR
7711 (one display for every test client), ADR 7885 (a count a test reads is one the test owns).
Held by `viewer-gtk` `confined::tests::arranging::a_waiting_press_is_answered_after_the_display_takes_the_pointer_away`.

## The class

The confined window asks the worker about **the pointer's point**, and the pointer is the display's:
a leave — another window opening over this one, a grab — forgets it. Anything that waits for an
answer about a point the waiter chose, while the question goes out as "wherever the pointer is",
waits forever once the display moves the pointer, and under a gate run's shared `xvfb-run` display
that is a two-minute timeout. A clerk recheck of `a_corner_dragged_resizes_through_the_worker_as_in_process`
failed so ("never answered about the note's middle"), on a tree before 3028's `hovered`.

## The decision

- **In the window: a waiting press owns its question.** `ConfinedWindow::asked_point` is the waiting
  press's point where one waits (`e`'s mode or the free text gesture), else the pointer's; each
  batch asks about it, and `free_texts_asked` asks at the waiting press too. A press is where the
  person pressed, whatever the display did after. Planted — a press while the worker is busy, then
  `left()` — the old batch never answered (120 s, "never held the note after the pointer left");
  the new one holds the note at once.
- **In the tests: a wait is on what the test sent.** A hover is told again until its own point is
  answered (`arranging::hovered`, `pointer::hover`); after a command the wait is for that command's
  exchange (`filling::settled`), never for an answer about `window.pointer`. The move test's wait
  after Delete read `window.pointer` and hung, planted, the same way; it now settles.
- **Not a longer timeout**, and not a test that avoids the display: the leave is what a person's
  hand does too, so the window is made right about it and the tests say their point again.
