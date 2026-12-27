# 10610 — A print worker has a budget of processor time that grows with its job

Status: accepted, 2026-12-27. Amends ADR 5078. Context: review 3414, C01 and C03. Code: `crates/print-windows/src/confined/time.rs`,
`confined/mod.rs` (`Confined::start`, `ConfinedError::OutOfTime`), `crates/windows-sandbox/src/windows.rs` (`Ceilings`).

## The question

A document can hold a loop that takes no memory, sends no message and starts no process, so nothing else ends its worker. A limit on
processor time does. One figure of five minutes was set where every worker of Windows' is started, so it also bound the page worker,
the decoder, a film and a mounted document, each of which lives as long as its window. And a long honest print is past five minutes.

## Decision

1. **The starter gives the limit.** `Ceilings::processor_time` is `None` for every worker but the print's. The print broker gives one,
   because a print job ends and a window's worker does not.
2. **It grows with the job.** A worker starts with 600 s, and before each page is given 30 s more and 4 s for each million pixels of the
   page's raster at the job's resolution, up to a day. The time is user time over all threads together; waiting for a person costs none.
3. **It can be set.** `quorra-print --max-cpu-time=SECONDS` states the whole budget, which then does not grow.
4. **Reaching it is said by its name**, with the figure and the option, and not as memory. It is told by the time the worker used.

## What the figures rest on

**They are choices.** No page has been measured on Windows. An A4 page at 600 dpi has 35 million pixels and adds 170 s; the margin is
meant to be wide, because ending an honest print is worse than ending a loop some minutes late. A measured page may move them.

## What it costs

The worker says when it begins a page, so one a document has taken over can ask up to the day. The time is a bound on waste and not a
layer that keeps anything from the worker. A C caller has the growing budget and no setter: none has asked for one, and the header
can take one later.
