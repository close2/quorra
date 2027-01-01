# 11567 — The windows' waiting is tested with a viewer that has not been heard

Status: accepted. Session 3537. Builds on [ADR 10459](10459-not-yet-is-told-apart-from-nothing.md).

Code: `viewer_seat::unheard`, behind the feature of that name; the tests named below.

## Context

ADR 10459 gave each window a way to wait: a print stands until its pages are answered for. A viewer in this process always answers, so none of it had run. It was written by reading and checked by reading.

## Decision

`viewer_seat::unheard::for_the_next(n, about)` has the seats of one thread answer `NotYet` to the next `n` questions that `about` names, until the guard it returns is dropped. The module is behind a feature that the windows' crates
turn on among their dev-dependencies only, so no program has it. Each window is then held on a print of a page with a mark it cannot draw:

| window | what the test sees |
|---|---|
| GTK | the job's own loop turns with the window's other work going on; the answer brings the losses' question; Escape ends the job |
| Qt | a progress dialogue stands and the window's loop turns; the answer brings the question; Cancel ends the job, which says that nothing was printed |
| C, the window | no `PRINT` is owed, the wait is said once, the interval asks for the next tick, and the tick after the answer puts the question; a print ended meanwhile owes nothing later |
| C, the viewer | `NO_ANSWER`, the print stands, and the same call is answered next |
| `quorra` | the panel hands the route out again at each look; the answer starts the job; Escape takes the panel down |

**The first run of Qt's found a fault.** Its dialogue was to appear after 0.4 seconds and would have appeared after four: `QProgressDialog` starts the clock that `setMinimumDuration` sets with its first value, and it was given none. For those four seconds the
window would have taken no key and shown nothing to press. It is given one now.

## Not chosen

- **A second variant of `Seat` for tests.** Each method would have to answer for it, and the compiler's list of what the confined side still owes (ADR 11565) would be gone before that side comes.
- **To wait until the confined side exists.** Its first use by a window would then test the pipe, the worker and the waiting together.

## Left

A press that came to `Decided::NotYet` is still given up with a sentence when nothing else waits. Keeping it is for the round that brings the answers.
