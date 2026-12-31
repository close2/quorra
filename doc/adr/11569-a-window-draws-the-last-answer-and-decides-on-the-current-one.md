# 11569 — A window draws the last answer and decides on the current one

Status: accepted. Session 3542. Builds on [ADR 11566](11566-what-a-seat-says-is-what-is-known.md), [ADR 10459](10459-not-yet-is-told-apart-from-nothing.md), [ADR 11568](11568-the-seats-confined-side-waits-on-a-thread-of-its-own.md).

Code: `crates/viewer-seat/src/confined/held.rs` (`Held`, `Lately`, `kind`), `Seat::ask`, `Seat::query`, `Seat::knows`.

## Context

Between a command and the answers after it a seat over a worker holds answers of the state before. They are what the screen shows, and they are wrong to act on: Space pressed after Tab would act on the
control the focus has left.

## Decision

- **`query` gives the last answer**, for an asker that draws. The picture on the screen is of the same state.
- **`ask` gives an answer only where it was given after the last command sent**, and `NotYet` otherwise. Each command has a number, and each answer carries the number of the last one performed before it.
- **While a page is read, what comes out of a page's reading is `NotYet`**, by name of the question, and so it is once the page has come until it is answered anew. The page's number, the view and whether something is unsaved
  stay known.
- **What a window asks after every command goes down with the command**: ten questions always, and those it asked lately. Behind a move of the pointer, what was asked of the old place is asked of the new
  one. So the answers are there with the events, for one round trip. A question asked for the first time goes by itself, and the window is woken when it is answered.
- **What is held is bounded**: 256 answers that name a page, a place or a word, 32 of them pictures, the oldest going first.
- Which of these a question is stands in one match without a wildcard, so that a question added to the vocabulary does not compile until somebody has said.

## What it costs, counted

`behind_a_pipe::a_gesture_is_one_round_trip` asks fifteen questions after each act: a move of the pointer, a typed key, a scroll, a turn onto a page read before, a selection and a step of a search are one round trip
each. That is what `doc/checks/confined-path.toml` has for the exchange without a seat. **One case costs two**: a window that draws its own caret asks after each key where the caret is, at an offset
that nobody can foresee without knowing what the field accepted. Its thread does not wait for the second one either. The toolkits draw their own carets and do not ask.

## Not chosen

- *`NotYet` to an asker that draws.* The highlight would go and come at every move.
- *Foreseeing the caret.* The seat would decide where a caret stands in a value the field may have refused or cut.
