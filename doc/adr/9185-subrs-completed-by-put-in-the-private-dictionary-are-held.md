# 9185 — `Subrs` completed by `put` in the Private dictionary are held

Status: accepted and built. Session 3123. Corrects the reading of ADR 7237's judge. Built in
`crates/pdf-font/src/type1_conformance.rs` (`put_into_private`). Clauses: Adobe Type 1 Font Format (1990) sections
2.4, 9.2 and 10.3, cited and paraphrased; ISO 19005-2 section 6.2.11.2.

## Context

`issue18548_reduced.pdf` embeds a hybrid font (section 9.2): two `Subrs` arrays, one for low and one for high
resolution, each completed by `noaccess put` rather than `def`. The judge stored a definition only where `def` or an
abbreviation of it followed the value, so it held no `Subrs` at all and named glyph `/A`'s call of entry 5 as a call
of an entry the font does not hold (chapter 8). ADR 8023 refused the file on that sentence.

## Decision

**In the Private dictionary, a value followed by access operators and `put` (or an abbreviation of it) is a
definition.** Section 2.4 opens that dictionary with `dup /Private <size> dict dup begin`, which leaves it current and
on the operand stack, so `/Subrs <array> put` stores into it as `def` would. Section 10.3 names the operator that
completes `CharStrings` and `Encoding`, and none for `Subrs`. Elsewhere nothing changes: the operand stack is not
tracked, and only the Private dictionary is known to sit on it.

## Consequences

The program's one remaining departure is its missing `BlueValues`, which ADR 7325 gives the empty array. The
validator's row reads the same judge, so the source's standing there changes with the converter's.
