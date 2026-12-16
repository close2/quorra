# 8061 — A refused `q`'s `Q` restores nothing

Session 2982. Status: **accepted**. Context: ADR 0271 (`MAX_STATE_DEPTH`), ADR 3541 (an unmatched `Q`
is logged), review 2384 finding C01. Ledger: §8.4.2.

## What was wrong

A `q` past `MAX_STATE_DEPTH` (256) was refused and reported, and nothing remembered it. Its `Q` then
popped the state the 256th `q` saved, and every later `Q` restored one level early: a clip, a `cm` or
a colour set at a level was dropped before that level's content had drawn, and the outermost `Q`s
found an empty stack and were logged as `model/restore-with-nothing-saved`, a repair the file did not
need. `0546285.pdf`, which nests 337 deep, was drawn with 81 levels mis-held.

## The rule

ISO 32000-2 §8.4.2: "The q operator shall push a copy of the entire graphics state onto the stack"
and "The Q operator shall restore the entire graphics state to its former value by popping it from
the stack." A refused `q` pushed nothing, so the `Q` that matches it has nothing of its own to pop.
`Machine::refused_saves` counts the refusals still open; a `Q` while it is non-zero decrements it and
restores nothing, so every other `Q` stays paired with its own `q`.

## The choice, and its cost

The refused `q`'s "former value" — the state at the refused `q` — is exactly what the bound exists not
to hold, and Annex C states no outcome for a nesting a processor declines. The two readings that keep
the pairing are (a) restore nothing, so the refused level's changes stay in force until the enclosing
level's `Q`, and (b) restore the top entry without popping it, which drops what the 256th level
changed between its own `q` and the refused one. (a) is taken: it changes nothing a correct reading
would not also have in force at the refused `q`'s matching `Q`, except what the refused level itself
set, and the enclosing `Q` restores the state the file's nesting names. The refusal is still reported
as `LimitReached { limit: "MAX_STATE_DEPTH" }`, so the page says it was not drawn as stated.

A divided stream never begins with a refusal open: its spine declines at the bound (`divide.rs`), so
the count lives in `Machine` alone. Test: `tests/refused_save_restore.rs`.
