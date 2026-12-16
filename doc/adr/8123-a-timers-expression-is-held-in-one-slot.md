# 8123 — A timer's expression is held in one slot

Session 2989. Status: **accepted**. Finding 2483-J07. Context: Adobe's JavaScript for Acrobat API
Reference, `app.setTimeOut`/`setInterval` (`cExpr` is a script); `crates/pdf-script-worker/src/client.rs`.

## What was wrong

Each script a host sends a worker is held for the worker's life, keyed by its text, on both sides,
up to 8 MiB and 8 192 scripts. A timer's expression is a script built at run time, often with a
counter in it, so a document stepping `app.setTimeOut("step(" + n + ")", 50)` used a new entry each
step. Once the tables were full, every script not yet held was refused, field scripts included,
until the document closed or lost a worker.

## Decision

A timer's expression crosses into one reserved index, `TIMER_SLOT` (`u32::MAX`, past every index
the count bound lets the host reach). The worker's `Held::hold` already replaces what an index
held, so the worker needs no change and the wire is the same. The host keeps the slot's text and
the bytes counted for it. An expression equal to the slot's runs by index; any other replaces it,
its bytes leaving the count as the new one's arrive. After a refused run, the host no longer knows
which text the slot holds, so it forgets it and the next timer's expression crosses again; running
the slot by index then could run the previous expression.

## Test

`end_to_end.rs`'s `timers_built_with_a_counter_do_not_fill_the_worker`: twenty half-mebibyte
expressions, then a field script, all in one worker. Holding each, the host declined the sixteenth.
