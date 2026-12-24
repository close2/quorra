# 9933 — A walk queues before it holds the gate

Status: accepted, 2026-12-24; built in `tools/bounded.sh` (`lock_take`), with a case of its self-test.
Context: ADRs 1684, 1790, 1869.

## The question

A clock run waits for the first lane by looking for it under the gate, which it takes exclusively for
that look. A walk looks under the gate held shared. ADR 1790 then gave every look a second lock, the
queue's, and a walk waited for it while it already held the gate.

One walk at a time has the queue's lock, so with some twenty walks waiting the shared holds of the gate
overlapped without a break. `flock` gives a waiting exclusive holder no priority. The clock run never
looked, and since the first lane was owed to it, nobody else was granted that lane either: on
2026-12-23 nothing ran on it for an hour and a half, with the lane free.

## Decision

1. **A walk takes the queue's lock first and the gate second**, and gives them back in the other order.
   One walk at a time then holds the gate, for the milliseconds of its own look.
2. **The clock turn and the first lane's claim are tested in the same turn.** They are tested shared as
   the gate is, and a crowd of testers keeps an exclusive waiter out of them in the same way.
3. **A process that ended between being found and being read is not an error to print.** Its standard
   error is turned away before its file is opened.

## What was not chosen

A fourth file on which the clock run announces itself and before which walks stand back. The walks
would have to test it, shared, and thirty of them testing it keep the announcement itself waiting. The
queue's lock is an order that exists already.

Letting the clock run take the queue's lock too. It would compete with every walk for one lock, and be
let in by chance.

## Consequences

A clock run asked behind thirty waiting walks has both lanes about a second after the first is free;
the self-test holds a minute. A wrapper from a tree before this change still holds the gate while it
queues, so the cure is whole once no such tree runs a walk.
