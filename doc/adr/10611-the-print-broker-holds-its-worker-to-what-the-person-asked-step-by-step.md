# 10611 — The print broker holds its worker to what the person asked, step by step

> **Amended by ADR 10687**: what the print system answered is the job's result, over what the worker reports of it.
> **Amended by ADR 10688**: a question that waits holds the job, one with a yes is not put again, and the name is held.

Status: accepted, 2026-12-27. Amends ADRs 5238 and 5254. Context: review 3414, C04, C05 and C09. Code: `crates/print-windows/src/confined/policy.rs`. Tests:
`confined/tests.rs`; `tests/the_job_in_a_worker.rs`.

## The question

Every call into the print system is the broker's, but the worker chooses which to make, and the worker reads the document. The broker's
first check compared a printer with the installed queues, so it refused one the person had just connected in the dialog; and it let a
job through after a cancel or a no, because it did not keep what the person had answered.

## Decision

1. **The table of what each step may ask is written once**, at the head of `policy.rs`, and one record of it lives as long as the job.
2. **The queue is the person's**: the dialog's choice, because it was chosen there; else the one named when the job was prepared; else
   the system's default. A queue chosen in the dialog is looked up in no list.
3. **After a cancel, after a dialog that did not open, and after a no, nothing is sent**, whatever step comes next.
4. **One question and one job**, inside the spool budget the job was prepared under, followed for as long as the person said.
5. **A chosen job goes under the dialog's `DEVMODE`**, byte for byte, and a silent one under none.

What was settled when the job was prepared stays settled: a printer, a budget or an interactive flag set afterwards does not move it,
in the worker as in the process.

## What it costs

The broker cannot read the document, so it does not hold what the worker says of it: the pages, the copies written in a silent job's
ticket, the words of the question, the losses in the report. A worker that a document has taken over can print the wrong marks on the
right queue, once.
