# 10534 — The submissions of a document that have not ended share a bound in bytes

Status: accepted. Session 3397. Finding 3188-S3. Clauses: ISO 32000-2 §12.6.2, §12.7.6.2 (Table 240 bit 9).

## Context

A chain of actions is bounded at 256. Each may be a submit-form action that asks for the whole document as its body, and all the bodies are
held until the host has asked the person about each. A file of 20 MB asked for 5 GB with one click. A script the reader allowed needs no
click: the interval it sets may ask for `submitForm` on every tick, and each request waits behind the question on the screen.

## Decision

1. A document keeps what each of its submissions holds from its composition to its end. Before one is composed, those are added up. From
   64 MiB on, no further one is composed.
2. The end is what the host already says: `Command::Respond` with a server's answer, or `Command::Unanswered` for a submission that was
   declined, failed or brought no form data. Neither names which submission ended, so the smallest is let go of: the sum is then never
   less than what is held.
3. The bound is on the sum. One submission alone is never declined for its size, so a document of any length can be sent, and what waits is
   under 64 MiB and one body more, over any number of clicks and ticks.
4. The first one declined says so, and that every one after it is declined until one has ended. It is said once until then.
5. The form's `preSubmit` and `postSubmit` events are not run for one that is not composed: it was not attempted.
6. One place composes for a click's actions, a hybrid form's own `submit` and a script's request, so the bound holds for all three.

## Not chosen

*A sum for each command.* A timer's ticks are commands without end, and each would start from nothing.

*A smaller number of submissions.* 256 small ones cost little, and no clause bounds them. The size counted includes the request's own
record, so small ones do not wait without end either.

*Sending each before the next is composed.* The person is asked about each, and the chain's later actions do not wait for the answer.

## Consequences

A host that ends a submission with neither command has its document compose no more once 64 MiB stand. `Command::Unanswered` says so.

Tests: `a_chain_of_submissions_shares_one_bound_in_bytes`, `submissions_that_wait_share_one_bound_over_every_tick`.
