# 10458 — An answer is lent or owned, and pixels are always lent

Status: accepted. Session 3381. Round 1 of the way to a window that reads every file in the sandbox (`doc/questions/A1128`, `Q2871`). On ADRs 5069 and 0247.

Code: `Answer`, `PageReports`, `PageText`, `FrameView` (`crates/viewer-core/src/query.rs`), `Answering` (`crates/viewer-host/src/answering.rs`).

## Context

Five answers were plain borrows out of the `Viewer`: the pages' pixels, their sentences, their text, the trusted lists a policy names, and the
locations a revocation fetch would ask. An answer that crossed a pipe is nobody's but the asker's, so a host behind a pipe could give one of these
only by keeping it somewhere first. For four of them there is no reason to keep it: they are asked for once, when a person acts.

## Decision

**Sentences, text, trusted lists and revocation locations are a `Cow`.** `viewer-core` always answers with the borrowed one, so in this process
nothing is copied. `crates/viewer-core/tests/asking_copies_nothing.rs` counts it: each question is asked twice with both answers held, and what
is not at one address in both was copied.

**A page's pixels stay a plain borrow, because whoever answers holds them anyway.** A window paints many times from one drawing: on a pointer move, an expose, a zoom's stand-in. A host behind a pipe
that did not keep the pixels would fetch them for each. So it always has something to lend from, as the viewer has.

An owned one would also need two signatures changed: `frame_views` of Qt's host (`crates/viewer-qt/src/host/stand_in.rs`) and `frame_pixels` of
`viewer-ffi` return slices of pixels out of an answer they have consumed. No slice leaves the call that asked in either: Qt copies inside it, and
C is given a copy in its own buffer.

So the interface that stands in every window must hold its frames where the window's own thread can borrow them, and not behind a lock. They may
be *moved* there from the thread that reads the pipe, which copies nothing.

**The functions of `viewer-host` that only ask take `&dyn Answering`**, the trait ADR 5069 made for it. No second trait. Those that need the
file's identity (`Viewer::in_front`, `stands_in`), what is read and what is not (`is_unread`, `view_moves_beside_the_read`) or `&mut Viewer` still take a
`Viewer`; the list is in the round's notes and is the next round's work.

## Cost

`PageReports` and `PageText` are no longer `Copy`. `viewer-ffi`'s `page_text` and `trusted_list_references` return a `Cow`; no C signature changes.
