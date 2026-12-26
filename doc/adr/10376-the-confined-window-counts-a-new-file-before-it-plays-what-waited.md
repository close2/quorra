# 10376 — The confined window knows of a new file before it plays what waited

Status: accepted. Session 3360. Review 3359's C06, C07 and C08. Builds on ADRs 9603 and 10348.

Code: `crates/viewer-gtk/src/confined.rs` (`exchanged`, `document_opened`), `confined/arranging.rs`
(`let_the_gestures_go`), `confined/archiving.rs`.

## Context

An exchange with the worker brings its new answers and its events together. The window took the answers first: it
played the press that waited and put up the list that was owed. Only then did it read the events, among them the
`Event::Opened` that says another file stands here. The list of attached files asked for in the old document was the
new one's.

Two more things of the old file stayed: the archive chooser, whose target converted the new file, and the editor of a
note, which lay with the old text over the new file's note of the same object number.

## Decision

**An exchange that opens a file over an open one plays nothing that waited.** The gestures go before the answers are used.

**The archive chooser keeps the file it was put up over.** Convert over another says so and converts nothing. The target
stays chosen, since it is the window's.

**A note's editor ends with its file**, where the window counts the new one.

## What was not chosen

**Reading all events before the answers.** An event reads the answers in its turn: the page it names and the print it
grants are asked of what the exchange brought.

## What shows it

`crates/viewer-gtk/src/confined/tests/identity.rs` and `archiving.rs`.
