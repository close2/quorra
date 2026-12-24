# 9899 — The streams of a cross-reference chain have one total

Status: accepted. Session 3251. Clauses: ISO 32000-2 §7.5.8.2, §7.5.8.4. Extends ADR 3257.

## Context

A chain may hold 1 024 sections, and the entries in use that they state share one budget. Free entries are not counted,
since they are kept as runs. But a cross-reference stream of free entries still has to be decoded. Each table of a chain
may name such a stream by `/XRefStm`, and all of them the same one. A file of 300 KB could ask for a thousand decodings
of a stream at the decoder's own limit.

## Decision

- **A stream that several tables name is read once.** §7.5.8.4 has it searched just after the table that names it, so
  the newest naming decides every number it states, and a later reading can add nothing.
- **The decoded bytes of a chain's streams share one total**, 2^30. A chain past it is refused by name, as one past the
  entry budget is; the walk over revisions stops there.

## Consequences

The total is 128 bytes for each entry the other budget admits, where an entry is usually seven, so no file is refused
that the entry budget admitted for its entries in use. The scan that rebuilds a table looked through all sections for
each stream it found; it now looks one up.
