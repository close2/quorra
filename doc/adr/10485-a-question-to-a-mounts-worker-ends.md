# 10485 — A question to a mount's worker ends

Status: accepted. Session 3389. Review 2387 finding Y34. Extends ADR 10414.

## Context

The wire has no deadline, by decision: the host ends a worker with a `Canceller`. No mount ever did. One page that never finishes stopped the
mount, and everything asked after it waited behind it.

## Decision

1. **The limit is decided once**, in `ConfinedWorkers::answer_within`: two minutes of processor time or five minutes of the clock for one question.
   The three faces have it without saying anything. Processor time tells hard work from a busy machine, and the clock ends a worker that sleeps.
   The numbers are chosen, to be far past a page a person waits for.
2. **Past it the worker is ended**, and the operation is refused as `ETIMEDOUT`. The sentence says how long it was waited for and whether the worker
   was working.
3. **What waited behind it is asked of the next worker.** Such a question was never asked, so nothing is known against it. An operation begins
   again at most eight times.
4. **A document whose worker never gives its first answer is not tried again for as long as it was waited for**, unless it changes. Every operation would
   otherwise cost the whole limit again.

## Consequences

A question may take five minutes, and what is behind it waits that long. The Windows binding holds its listing sessions while one listing is
answered, so another listing waits with it. A person's consent is spent if the worker ends under it, and they are asked again.
