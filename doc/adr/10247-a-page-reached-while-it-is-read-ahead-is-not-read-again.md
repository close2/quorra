# 10247 — A page reached while it is read ahead is not read again

Status: accepted. Session 3335. `doc/questions/A2806`: a read is not cancelled by a command that leaves its page wanted.
Builds on ADRs 2344, 8365, 10139 and 10181.

Code: `Viewer::read_ahead_arrived` and `AheadRead::arrived` (`crates/viewer-core/src/viewer/read_ahead.rs`),
`viewer_host::Ahead::take_over` (`crates/viewer-host/src/loading.rs`), `Turning::arrived`
(`crates/viewer-confined/src/worker.rs`).

## Context

A scroll faster than a page is read, or a turn pressed during the read, comes to the page before its read has ended.
Such a command wants the page more than before. Cancelling the read there and beginning the page again throws away what
has been read, and the person waits for all of it.

## Decision

**The read ahead becomes the read the screen waits for.** The core moves it from the one place to the other: from then
on no command cancels it, no settle reads its page a second time, the view moves beside it, and what it returns is taken
in by the rules a turn's read has, an edit made meanwhile among them (ADR 10181). The host keeps the thread that is
reading and begins only one that waits for it and draws.

**The page is still drawn while it is read.** A turn's read hands its list over as it is built, and a slow page is shown
as it grows (ADR 1855). So a read ahead hands its list over from the start, and a drawing begun later takes it from the
beginning. Without this a slow page reached a moment after its read began would show nothing until its end.

**An ended read is taken in before a command is carried out**, in every host, so a tick that comes just after the end
finds the page read.

**Two reads never run at once.** A read handed out for the screen cancels a read ahead of another page, and a page read
where it stands cancels one of the same page.

## What it costs

- The parts of a list handed over early are held until the read is taken in: headers of its commands, for a page past
  4 096 of them, and nothing for a shorter one.
- The read taken over tells the confined host no figure for the bar, because it began under none. The page's end is
  sooner than a new read's.
