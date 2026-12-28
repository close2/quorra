# 10613 — A job the queue took is reported as sent, whatever becomes of its worker

> **Amended by ADR 10687**: the broker's record is the result where the worker lives too, and a spool that was refused is kept as well.
> **Amended by ADRs 10730 and 10732**: a worker that lives and says nothing counts as one that ended, and a job that failed in its
> queue is not said to print twice.

Status: accepted, 2026-12-27. Amends ADR 5254, decision 5. Closes 3200-P16. Context: review 3414, C07. Code: `crates/print-windows/src/confined/policy.rs`
(`Queued`), `job/mod.rs` (`sent_unreported`), `bin/quorra-print/confined.rs` (`unreported`).

## The question

The broker sends the job, and the worker writes the report afterwards. A worker that ended between the two was reported as a document
that could not be read, status 3, with the paper already coming out. A person who reads that prints it again.

## Decision

1. **The broker remembers what the queue answered**, and once it has taken the job a lost worker is no stop.
2. **The report says the job was sent, to which queue and under which number, why the rest is not known, and that printing it again
   prints it twice.** Its status is 1, printed with something to read. The JSON object has `"stage": "delivered"` and, beside its empty
   lists, `"incomplete"` with the reason.
3. **Under a wait the queue's own word stands**: a job that failed there is status 7, and one still waiting is status 10.

## What it costs

Losses the worker had found and not yet said are not in the report. Status 1 is a choice: a new number would tell a script more, and
every script that knows RFC 0017's eleven would read it as an error.
