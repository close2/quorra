# 10406 — A page that ended a worker is not read ahead again

Status: accepted. Session 3368. Finding 3367-C05. Builds on ADRs 0734, 0737, 4244 and 10246.

Code: `crates/viewer-confined/src/memory.rs`, `notice.rs`, `resume.rs` (`Resuming::memory`, `Resuming::again`), `lib.rs`
(`Confined::remember_in`), `worker.rs`; `Viewer::read_nothing_ahead_of` (`crates/viewer-core/src/viewer/read_ahead.rs`).

## Context

A page may end the confined worker: it runs into the memory ceiling, or something panics. Read ahead, it does so while the person
looks at the page before it. The next worker showed that page, its frame gave the budget of restarts back, the window rested, and
the same page was read ahead again. Every scroll met a dead worker and was lost.

## Decision

**The worker says which page it is about to read**, ahead of the person or because the view came to it, as a notice inside the
exchange its host waits on. Only the worker knows: it begins a read ahead by itself during a scroll, and a scroll may come to that page.

**The host remembers, from one worker to the next.** `Resuming` holds the memory, and each worker's `Confined` is given it. A page
that was being read when its worker died is named to every later worker with the message that says the window rests, and
`Viewer::read_nothing_ahead_of` leaves it out. That holds for a page the person went to as well, which would otherwise be read
ahead of them once they are back on the page before it. It is still read whenever somebody goes to it.

**What the person did since the last frame is made again** where the worker died of a page read ahead and of nothing else: scrolls,
zooms, turns and arrangements, in order, after the view is put back, once. Where the view had come to the page being read, the
gesture may be what ended the worker, and ADR 0734's rule stands: it is not sent again.

**A worker that lies gains nothing.** What it says decides which pages are not read ahead and whether a gesture is repeated. At
most 64 gestures are kept, and one worker's end adds at most nine pages.

The confined wire's greeting moves to `PDFVCF40`: the message that says the window rests carries the pages.

## What it costs

- Each host has to give its workers the memory and send `Resuming::again`. One that does neither behaves as before.
- A worker the machine ended for reasons of its own during a read ahead leaves an innocent page out for as long as the document is
  open: that page is read when it is reached.
- The pages are remembered by number. An edit that moves pages leaves the wrong one out, at the same cost.
- A scroll, a zoom, a change of arrangement and a restored view are now carried out in the worker in two halves, before and after
  the page is named, as a turn already was.
