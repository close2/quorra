# 11264 — What a change reaches is asked of the state, and no more is read again

Status: accepted, 2026-12-29. Code: `crates/pdf-model/src/view/drawn.rs`, `crates/viewer-core/src/open/interpretation.rs`. Test: `crates/viewer-core/src/viewer/kept_tests.rs`.

## The question

A letter typed into a form dropped every reading of every page: those on the screen, those kept beside it, the text a search had read. Each page on the screen was then read from its content stream again, on
the thread that answers the window. On a page of 40 000 marks one letter cost 603 million instructions, though it changed one box.

What may be kept is a question of correctness first: a page drawn from what was kept must be the page a fresh reading gives.

## What an interpretation reads

It has two halves. The page's content stream runs first and asks the view state for §8.11's layers and for what the output is. The annotations run last, over it, and each asks the state only about itself. So:

| what changed | what may read differently |
|---|---|
| a layer, the purpose, the device, an import's pages, the way the view is turned, the document or a file it refers to | every page, whole |
| who draws the widgets, the target paper, the read-only flags | the annotations of every page |
| a value, a script's formatting, the pointer, a mark added, moved, retyped, deleted, hidden, a clip playing | the annotations of the pages that list that one |
| nothing of these | nothing |

## Decision

1. **The state is compared, and no caller claims.** `ViewState::drawn` takes what an interpretation reads; `Drawn::moved_to` says what differs from the last time. An edit, an undo, a script and a calculation go
   the same way, so none can forget to say what it touched. `ViewState::drawn` names every field of the state and no `..`: a new field does not compile until somebody has said which half reads it.
2. **A page nothing reaches keeps its reading**, its text in the search's cache and its place among the pages kept.
3. **A page that is reached has its annotations run again over the content half kept** (`pdf_model::content::replace`, the seam of ADR 0777). That half is kept from the first change on a page, so the first letter still
   reads the page once and every later one does not. A page nobody works in costs no second copy of its list, and page one is read at launch as it was.
4. **`Document` stays immutable and `interpret` stays pure.** All of this is beside them, in what the viewer keeps.

## Where the wide answer stays

- **A page drawn in planes for a press, and a page with a tiling laid for the magnification**, have no seam, and are read whole when they are reached.
- **A page shown as an older state of the document** while a thread reads it is read again whole.
- **A layer** is every page whole. Which marks a layer holds could be known; it is not, and a switch is rare.
- **A person's added marks**: from the first that differs, every page holding one of them is run again, since the order decides what lies over what.

## How it is held

`kept_tests` makes every kind of edit, undoes it and does it again, and after each step compares all that is held of each page with a reading made from nothing: marks, text and what it reads back, what
is reported, what it costs. The match over the kinds of edit names each one, so a new kind has to join it. The same is done over the pointer, a layer, a commit, a zoom and turns of the page.

## What it buys and costs

Instructions of one letter, by `examples/gesture_cost.rs`: 603 → about 12 million on the page of 40 000 marks, 20.3 → 5.5 million on a tax form, 0.39 → 0.20 million on a small one. The cost is a second copy
of the list of a page somebody works in, for as long as it is on the screen, and a comparison of the state at each change.
