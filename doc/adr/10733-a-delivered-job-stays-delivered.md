# 10733 — A delivered job stays delivered when a step is asked of it out of order

Status: accepted, 2026-12-28. Amends ADRs 5254 and 10687, decision 5. Context: review 3450, C05. Code: `crates/print-windows/src/job/mod.rs`
(`out_of_order`), `crates/viewer-ffi/include/quorra.h`. Tests: `tests/the_job_in_a_worker.rs`,
`a_job_delivered_from_this_process_stays_delivered` and `a_delivered_job_stays_delivered_whatever_its_worker_says_next`.

## The question

A step out of order stops a job with status 2. It did so to a job that was delivered as well: a host that asked twice for the delivery, and
then read the job, found it stopped with no bytes sent, and told the person that nothing was printed.

## Decision

**A delivered job refuses the step with status 2 and does not change**: its stage, its status, its report and the queue's number stay. The
refusal is the step's answer and is not written into the report. This holds in the process and with a worker.

Every other job is stopped by a step out of order, as before.

## What it costs

A host's mistake is no longer in the report. It is in the answer to the step that made it.
