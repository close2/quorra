# 10534 — The submissions of one chain share a bound in bytes

Status: accepted. Session 3397. Finding 3188-S3. Clauses: ISO 32000-2 §12.6.2, §12.7.6.2 (Table 240 bit 9).

## Context

A chain of actions is bounded at 256. Each may be a submit-form action that asks for the whole document as its body, and all the bodies are
held until the host has asked the person about each. A file of 20 MB asked for 5 GB with one click.

## Decision

1. Before a submission is composed, what the ones before it hold is added up, body and URL. From 64 MiB on, no further one is composed.
2. The bound is on the sum. One submission alone is never declined for its size, so a document of any length can be sent, and what is held
   at one time is under 64 MiB and one body more.
3. The first one declined says so, and that every one after it is declined too. It is said once.
4. The form's `preSubmit` and `postSubmit` events are not run for one that is not composed: it was not attempted.
5. One place composes for a click's actions, a hybrid form's own `submit` and a script's request, so the bound holds for all three.

## Not chosen

*A smaller number of submissions.* 256 small ones cost nothing, and no clause bounds them.

*Sending each before the next is composed.* The person is asked about each, and the chain's later actions do not wait for the answer.

Test: `a_chain_of_submissions_shares_one_bound_in_bytes`.
