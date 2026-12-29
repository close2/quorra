# 11158 — Two more curve operators are asked for their operands, and so is an end that is not written

Status: accepted. Session 3471. Findings 3426-C02 and C03. Adobe Technical Note #5177 sections 4.1 and 4.3. Extends ADR 10425.

## Context

ADR 10425 refuses a glyph that would be drawn from numbers its charstring does not state. Three cases passed the walk:

- `rlinecurve` takes pairs and then six numbers. With an odd count the interpreter loses the curve;
- `rrcurveto` takes sixes. With fewer than six it draws a curve from what an earlier operator left;
- a charstring that ends, or returns from its outermost level, without `endchar`. The interpreter then runs one over whatever is on the
  stack, and with two or three numbers takes the last two as codes of an accented character whose other numbers are not there.

## Decision

1. `type2_operands_missing` has a line for each: `rrcurveto` nothing or at least six, `rlinecurve` nothing or an even count of at least six.
   A number too many under `rrcurveto` moves nothing and stays drawn, which is ADR 10425's line.
2. Where a charstring ends without `endchar`, it is asked what an `endchar` there would be asked. The loop of ADR 10578 asks the same.
3. **Four numbers left at such an end are still drawn as the accented character.** The numbers are there, and nothing is taken from elsewhere.
   Whether the producer meant them cannot be told; the note requires the `endchar` that is missing.

Tests: the cases in `upstream_defect/tests.rs`.
