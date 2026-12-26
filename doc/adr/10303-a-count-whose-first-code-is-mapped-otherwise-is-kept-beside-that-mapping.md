# 10303 — A count whose first code is mapped otherwise is kept beside that mapping

Status: accepted, 2026-12-26. Context: ISO 32000-2 §9.10.3; ADRs 10218, 10278; review 3344, finding C04. Extends ADR 10278. Code:
`crates/pdf-archive-convert/src/to_unicode/by_code.rs`. Test:
`tests/archive/redrawn.rs::a_count_whose_first_code_is_mapped_otherwise_is_kept_beside_that_mapping`.

## The question

A count is written as a range from the last code §9.10.3 defines, and so states that code's character. Where the producer's map gives the
code another character by a `bfchar`, the range would state a second one, and the whole count was dropped. A later code with a character
of its own lost it for the sake of the first.

## Decision

**The producer's value for that code is written as a single mapping, and the range beside it.** This is what the producer's map does. This
reader asks a `bfchar` before a range, and the archive's map is read by the same rule.

The count is still dropped where neither value may be written: one is a placeholder ISO 19005 refuses, or the codespace has no room.
Such a count is a loss that is said (ADR 10302).

## Not taken

- **Beginning the range one code later.** Its first value would then be defined, and nobody defined it (ADR 10278).
