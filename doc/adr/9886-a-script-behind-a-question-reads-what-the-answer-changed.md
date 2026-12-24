# 9886 — A script behind a question reads what the answer changed

Status: accepted, 2026-12-23; the built part is `crates/pdf-script-worker/src/client.rs` (`queue`, `carry`).
Context: audit finding 3174-H08; ADR 1591 (the runner's shape).

## The question

While a script waits for a person's answer, the triggers after it queue. Each took a copy of every field as
the host held it when it queued. Once the answer came the waiting script finished and wrote its fields,
and the queued one was then run over the old copy: it read values the first had replaced, and sending the
copy put them back in the realm.

## Decision

- A queued trigger carries the fields the host changed since it last told the runner, and all of them only
  where the runner was never told.
- What a finished run changed is written over the fields the triggers behind it carry, since that write is
  the later one.

A reset is not carried: what it leaves is the document's default, which this side does not hold. The host
tells of reset fields with its next trigger.

## Not chosen

Asking the host for the fields when the queued script starts: the runner has no call back into the host,
and one would make the queue's end depend on the window's thread.

## Consequences

Two scripts in one queue read as if run one after the other, which is what the document's author sees
where nothing asks a question.
