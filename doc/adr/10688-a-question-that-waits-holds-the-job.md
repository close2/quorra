# 10688 — A question that waits holds the job, and one with a yes is not put again

Status: accepted, 2026-12-27. Amends ADR 10611, decision 4. Context: review 3433, C03. Code: `crates/print-windows/src/confined/policy.rs`. Tests:
`confined/tests.rs`, the table and `nothing_is_sent_while_the_question_the_worker_said_waits_has_no_yes`.

## The question

The broker allowed one question for each job, but did not count one that a C caller had put itself and answered through
`quorra_print_job_answer`: the worker could put a second. And after a worker had said that a question waits, the broker let the job go
without an answer to it.

## Decision

1. **After a yes, no question is put again**, whoever put the first.
2. **While a question the worker said waits has no yes, nothing is sent**, whichever step is asked for.
3. **The job goes under the name the person gave it.** The name is what the queue's window shows, so it is held as the printer is.

## What it costs

The question comes from the document's own restrictions, so only the worker knows that there is one. A worker that a document has taken
over can leave it out, and the job then prints where the reader's level is *ask*. The same holds for the lines of the report. The
broker holds what it can know without the document.
