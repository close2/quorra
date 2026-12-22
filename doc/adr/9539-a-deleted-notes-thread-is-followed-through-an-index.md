# 9539 — A deleted note's thread is followed through an index

Session 3176. Status: **accepted** and **built**. Context: ISO 32000-2 Table 172 (`/IRT`, `/Popup`), Table
186 (`/Parent`); review 3170's C15. Code: `crates/pdf-model/src/view/comments.rs` (`taken_along`). Test:
`pdf-model`'s `tests/hostile_values.rs`, `a_thread_listed_last_reply_first_is_removed_whole`.

## Context

A deletion takes the annotation's popup and every reply in its thread. The set was found by passing over
the page until a pass found nothing, each annotation compared with everything taken so far and with every
owner of a popup: on a thread listed last reply first, on the order of N^4 comparisons for N replies. Two
thousand did not end within the test's twenty seconds of processor time.

## Decision

The page is read once into an index from each annotation to those a deletion of it takes, and the index is
followed from the deleted one with a set of what is taken. Each `/IRT`, `/Parent` and `/Popup` is one step.
A thread that goes round ends where it returns, so `MAX_REMOVAL` had nothing left to bound and is gone:
a thread of more than 4096 levels is now taken whole where it was cut in silence.

The answer lists the deleted annotation first and then what follows it level by level; before, it was in
the order the passes met them. Nothing reads an order out of it.
