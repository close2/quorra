# 10730 — A worker has a minute to report a job that was sent

Status: accepted, 2026-12-28. Amends ADRs 10613 and 10687. Context: review 3450, C01. Code: `crates/print-windows/src/confined/mod.rs`
(`REPORT_WITHIN`, `by`, `ConfinedError::Silent`), `confined/policy.rs`. Tests: `confined/tests.rs`,
`a_worker_that_does_not_report_a_sent_job_is_ended` and `a_worker_that_does_not_read_an_answer_is_ended`.

## The question

Once the print system has answered a job's spool the broker knows how the job ended, and it then waited for the worker's report without
a bound. A worker that a document has taken over could send the job and say nothing more. It used no processor time, so ADR 10610 did
not end it, and closed no pipe, so ADR 10114 did not either. The paper was out, the program did not return, and the person who ended it
had read nothing and printed again.

## Decision

1. **From the print system's answer the worker has one minute for its whole report.** The minute is one for everything it still
   says, not one for each byte or message. The person's own `--wait` is part of the print system's answer, so it is not counted.
2. **A worker that passes it is ended, and the job is reported as one whose worker was lost** (ADR 10613): sent, with the print system's
   words, status 1 or the queue's own under a wait.
3. **It holds for a write as for a read.** A worker that does not read holds the broker on a full pipe.
4. **After a job was put to the print system the worker may ask nothing more of this process**: no queue, no page, no question. An honest
   one asks nothing then, and a question put after the job is sent is one whose answer does nothing.

The minute is a choice. An honest worker then writes a few lines, and for a job run in one step from C its package once more. At
the default budget of 512 MB that is a second or so.

A pipe has no deadline of its own on Windows or on Unix, so after the answer each read and write is done on a thread of its own while
the first keeps the time. Before the answer nothing changes and no thread is made.

## What it costs

A worker on a machine so loaded that it cannot write its report in a minute loses it: the job is reported as sent, and its losses are
not known. **Before the print system has answered there is still no bound**: an honest worker may read a large document for a long time
without a word, and from here it looks like a silent one. Nothing has been printed then, and a person who ends the program loses nothing.
