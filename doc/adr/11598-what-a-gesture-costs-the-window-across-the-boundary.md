# 11598 — What a gesture costs the window across the boundary

Status: accepted. Session 3544. Builds on [ADR 11197](11197-what-a-window-asks-after-a-command-goes-down-with-it.md), [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md).

Code: `crates/viewer-seat/examples/gesture_cost.rs`; `crates/viewer-seat/src/confined/held.rs` (`Lately::behind`); `crates/viewer-seat/tests/behind_a_pipe.rs` (`a_gesture_is_one_round_trip`).

## Context

Before any window moves to the confined side, that side has to show that it is no slower to the hand. The measure was set beforehand: it has failed if a move of the pointer or a typed key needs more than one round trip, or if a turn costs
the window's process more counted work than today without a reason.

## Measured

Instructions in the window's process for one gesture with everything a window asks after it, counted under callgrind as the difference between twenty and none. The worker's own work is not in them. A page of words, and a form for the key:

| Gesture | Document read here | Document read by a worker | Round trips |
|---|---|---|---|
| a move of the pointer | 60 thousand | 126 thousand | 1 |
| a typed key | 2.52 million | 0.93 million | 1 |
| a scroll | 93 thousand | 121 thousand | 1 |
| a turn onto a page read before | 306 thousand | 121 thousand | 1 |

**It has not failed.** A turn and a key cost the window less, because the page is read and the field laid out elsewhere. A move and a scroll cost some thirty to sixty-five thousand instructions more, which is writing and reading the answers of some
fifteen questions: about ten microseconds of a frame's sixteen milliseconds.

## Decision

**Where the caret is after a key comes with the key.** A window that draws its own caret asks for it at the end of what was typed, which is one further on than what it last asked, so the question could not go down as it was asked before. The seat
foresees it: where the field's text grows or shrinks by so many characters, the caret is asked for as many further on or back. Where the guess is wrong, the window asks as it did and is one round trip later. That was the second trip of a key.

What *Undo* would take back goes down with the key too ([ADR 11597](11597-what-a-viewer-answers-by-a-method-goes-down-behind-a-command.md)).

The program that measures stays in the tree, for the rounds in which the windows move.
