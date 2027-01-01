# 11612 — Part 4 writes an integer past 64 bits as a real

Status: accepted, 2027-01-01. Built in `integer_reals.rs` (`Bound`), `base_standard.rs` and `fenced.rs`.
Extends ADR 3533. Clauses: ISO 32000-2 §§7.3.3, 8.4.3.6 and 9.4.3; ISO 19005-4 section 5.1. Tests:
`tests/archive/integer_reals.rs`.

## The problem

ADR 3533 writes an operand past part 2's integer bound as the real of its value, a period after the last digit. The write was
asked for by part 2's row on such values. Part 4 states no bound, so nobody asked, and yet an integer no 64-bit number holds
needs a repair to be read there too, which section 5.1 does not admit. The sentence of the refusal described a write
that could not happen, and the document became a picture.

## Decision

- **Section 5.1 asks for the write itself** at a part whose own rows bound no value, for the integers that needed the repair and no
  other: 3 000 000 000 stays as it is at part 4.
- **The arrays of `d` and `TJ` take a period too**, at every part: §8.4.3.6's dash lengths and §9.4.3's adjustments are numbers and need
  not be integers.
- **Where no real may stand**, the operand of `Tr` for one, the pages that draw with the stream are pictures (ADR 11609), and not the document.

Nothing is lost, and the row's decision says what was written.
