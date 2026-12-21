# 9401 — The C ABI carries an untagged page's drawn text

Status: accepted. Answers review 2388's Y03; extends ADRs 3993 and 4464.

## Context

ADR 3993 published an untagged page's text, and ADR 4464 that of a page its document's structure
does not reach, through `PageStructure::drawn` to the in-process bridges. The C ABI built its
`Structure` from the same `PageStructure` and had no accessor for `drawn`, so a C-ABI host — the
Windows host imports `quorra_structure_*` — still read "zero nodes" and nothing to say.

## Decision

Two new functions, so `QUORRA_ABI_VERSION` does not move: `quorra_structure_drawn` answers an entry's
order as a `QUORRA_DRAWN_*` (`NONE`, `PAGE_CONTENT`, `ARTICLE_THREADS`) and its line count, and
`quorra_structure_drawn_line` one line's text and code count under `quorra_structure_line`'s string
convention. The header, the .NET declarations and the agreement tests carry both.

## Consequences

`tests/unsafe_position.rs` counts two more entry points. A line's per-character boxes are not
carried; a host that needs a caret over drawn text is the trigger for a third function.
