# read-fonts: an operator with too few operands is evaluated with numbers from elsewhere

Status: **draft, not filed**. For `googlefonts/fontations` (A1264, ADR 4027, ADR 10425); review 2345 finding T09. Until a release carries
the fix, `pdf-font` refuses such a glyph and draws `.notdef` (`crates/pdf-font/src/upstream_defect.rs`).

## 1. read-fonts `ps::cs`: an empty operand stack answers a stale number

**Errata checked**: 2026-12-26 — none: `doc/errata/` holds no errata of Adobe Technical Note #5177.
**Profile / component**: `read-fonts` 0.44.0, `src/ps/cff/stack.rs` (`pop` on an empty stack answers index 0; `get_fixed` and `get_i32` do
not ask whether the index is below the top; `fixed_array` pads with zeros) and `src/ps/cs.rs` (`HhCurveTo`, `VvCurveTo`, `HvCurveTo` and
`VhCurveTo` mask the operand count with `!2`).
**What the note says**: Technical Note #5177 section 4.1 gives each path operator the operands it takes: `hmoveto` one, `rmoveto` two,
`rlineto` pairs, `hhcurveto` four for a curve and one more in front.
**What it does instead**: `clear` only resets the top, so a `pop` that finds nothing returns what an earlier operator left in the bottom
slot. `hhcurveto` with six operands passes over the first two and draws a curve from the other four.

---

**Title**: `ps::cs`: operators with missing operands read stale stack slots

**Version**: `read-fonts` 0.44.0 (`skrifa` 0.47.0), `CffFontRef::draw`, `ppem = None`.

**Reproducer**: a bare CFF whose glyph is

```
100 200 rmoveto  hmoveto  50 0 rlineto  0 50 rlineto  endchar
```

(`MOVED_BY_NOTHING` in `crates/pdf-font/src/upstream_defect/tests.rs`, asserted by
`upstream_t09_an_operand_missing_from_the_stack_is_taken_from_an_earlier_operator`.)

**Expected**: an error, since `hmoveto` has no operand.

**Actual**: a second move to (200, 200): `hmoveto` moved by the first operator's 100.

**Suggested fix**: `Stack::pop` on an empty stack, and a read at or past the top, return `Error::StackUnderflow`, which the type already
has; the curve operators refuse a count that is neither 4n nor 4n + 1. If FreeType's tolerance is wanted, a way for a caller to learn that
it was used.
