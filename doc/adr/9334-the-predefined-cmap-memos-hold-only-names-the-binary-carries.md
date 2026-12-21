# 9334 — The predefined CMap memos hold only names the binary carries

Status: accepted. Session 3142. Answers review 2317's C09. Clauses: ISO 32000-2 §9.7.5.2, §9.10.2.

## Context

`pdf_font::predefined` keeps two process-wide memos, one of parsed `CMap`s and one of §9.10.2's
UCS2 tables. Both were keyed by the name asked and inserted an entry for every name, `None` included.
The names come from documents — a Type 0 font's `/Encoding`, a `/ToUnicode` named by its published
name — so a session's memos grew with every distinct name every document stated, without a bound.

## Decision

Both lookups ask the compiled-in index (`entry`) first and return `None` for a name it does not
hold, before the memo is touched. The memos are keyed by the index's own `&'static str` names, so
each holds at most one entry per carried `CMap`: the bound is the table, not the documents.

## Consequences

A miss costs a binary search of the index each time it is asked, which is what `exists` already
costs; nothing a carried name answers changes. `predefined::tests::a_name_this_binary_does_not_carry_is_not_memoised`
fails on the earlier code and passes on this one.
