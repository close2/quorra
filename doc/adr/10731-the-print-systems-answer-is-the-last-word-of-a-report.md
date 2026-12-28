# 10731 — The print system's answer is the last word of a report, and the broker writes it

Status: accepted, 2026-12-28. Amends ADR 10687, decision 2. Context: review 3450, C02. Code: `crates/print-windows/src/confined/policy.rs`
(`ANSWERED`, `Sent::after`, `Policy::told`), `job/carried.rs`, `bin/quorra-print/confined.rs`. Tests: `confined/tests.rs`,
`what_the_print_system_answered_is_the_last_word_of_a_report`; `tests/the_job_in_a_worker.rs`.

## The question

A worker's report was taken where the print system's sentence stood somewhere among its lines. What stood beside it was not looked at. A
worker that a document has taken over could write the true line and below it that the job was cancelled and should be printed again. The
lines that name the document and what confines its reading were the worker's as well, though the broker had told it both.

## Decision

1. **Where a job was put to the print system, the broker writes the print system's answer itself, at the end**, after a line that says that
   the lines above it are the worker's. It is taken out of the worker's lines, so it stands once.
2. **`document:` and `confinement:`, and the fields of the JSON object with those names, are the broker's.** So are `status`, `printer`,
   `stopped` where a job was sent, and `bytes.sent`.
3. **An honest report changes by the one line that marks the place.** Its last lines were those already.

The other way was to refuse a report with a line that contradicts the answer. No program can tell such a line from a loss that the
worker words honestly.

Control characters are escaped where `quorra-print` writes to a terminal (ADR 10413), so a line cannot draw another one there. In the C
report a line of the worker's with a line break in it stays above the mark.

## What it costs

What stands above the mark is the worker's word: a page left out, a loss kept back, or an advice that is false. Of a job that was **not**
sent there is no mark, because the report is then word for word the one the process gives: a worker can write a line that says
that it was printed, and the status, the stage and the reason it stopped say otherwise.
