# 9976 — What the removal restates is searched as what it copies is

Status: accepted. Session 3273. Review 3272 findings C14 and C15. Clauses: ISO 32000-2 §12.5.6.23, §12.7.5.4 Table 234, §14.8.5.7 Table 384.
Amends ADRs 3725 and 9385.

## Context

The search for the removed words elsewhere in the file read the objects the output copies unchanged. One the removal writes
again with an entry less was passed over: a list box that lost its `/V` keeps its `/Opt`, a field its `/TU`, a section above the removed
text its `/T`, and the catalog and the page whatever else they state.

## Decision

1. **An object the removal restates is read as it is written**, and the warning names the entry that still holds the words.
2. **`/Short` goes with `/Summary` and `/Desc`** where a removal reaches the cell it describes: Table 384 has it state "a short form of the
   content of a TH structure element's content".

## Not chosen

Taking `/Opt` out: it states what may be chosen and not what was, and a list without it offers nothing (ADR 3947).

## Consequences

The report of a redacted choice field names its `/Opt`, since the words are one of its options.
