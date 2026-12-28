# 10732 — What is known of a worker that is gone is kept

Status: accepted, 2026-12-28. Amends ADRs 10613 and 10687. Context: review 3450, C03, C04 and C06. Code: `crates/print-windows/src/job/mod.rs`
(`PrintJob::confinement`), `confined/policy.rs` (`Sent`), `job/report.rs`. Tests: `tests/the_job_in_a_worker.rs`,
`bin/quorra-print/confined.rs`.

## The question

A job whose worker was lost, or had not started, said that its document was read in this process with nothing to hold it. One that failed
in its queue was said to print twice if it was printed again. The number of bytes sent was the worker's word, or missing where the worker
was lost, though the broker had held the package.

## Decision

1. **A job keeps the line of what confined its reading** for as long as the job lives. Where no worker started, the line says that. Only a job
   opened in this process has none, so what a C caller reads for "none" is true.
2. **The warning that a job prints twice stands where the queue has the job or printed it.** Where the queue says that the job failed or was
   cancelled there, the person is to print it again, and is not told otherwise.
3. **The bytes sent are counted by the broker**, from what it put to the print system or gave to its caller.

## What it costs

Nothing known.
