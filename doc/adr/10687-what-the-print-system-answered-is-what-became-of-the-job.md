# 10687 — What the print system answered is what became of the job

> **Amended by ADRs 10730, 10731 and 10733**: the worker has a minute for its report, the print system's answer is written after its
> lines by the broker, and a delivered job keeps its report when a step is asked of it out of order.

Status: accepted, 2026-12-27. Amends ADRs 10613, 10611 and 5254. Context: review 3433, C01, C02 and C04. Code: `crates/print-windows/src/confined/policy.rs`
(`Sent`, `Policy::settled`), `job/carried.rs`, `job/report.rs`, `bin/quorra-print/confined.rs`. Tests: `confined/tests.rs`;
`tests/the_job_in_a_worker.rs`; `tests/confined_worker.rs`.

## The question

ADR 10613 made the broker remember that the queue took a job, and used it only where the worker was lost. A worker that lived was
believed: it could report a job the queue took as a document that does not open, and the person prints it twice; or report as printed
a job nobody sent. A spool the print system refused was not remembered at all, so with a worker that then ended the person read about
the worker and not about the printer.

## Decision

1. **The broker keeps what the print system answered to the job's spool, a refusal as well as a job.** That is the job's result: the
   status, the stage, the printer, the queue's number and the bytes sent are the broker's.
2. **The worker adds to it and does not overrule it.** The pages, the losses and the words about the document are the worker's. A
   report that states another result is not taken: the broker says that the worker's report is not what became of the job, and gives
   its own.
3. **A spool that failed is status 7 in the print system's own words**, also where the worker ended before it said so.
4. **A report of a job that was not sent is status 3, and says that nothing was printed.**
5. **A stepped job that is delivered or stopped is finished.** The broker keeps the order of the steps itself and asks the worker
   nothing more, so no later state can change what a C caller was told.

## What it costs

The broker cannot tell status 0 from status 1: whether something was lost on the page is the worker's word, and a worker that a
document has taken over can keep it back. It can also print less than the document and call it whole.
