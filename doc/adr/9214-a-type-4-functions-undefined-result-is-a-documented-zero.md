# 9214 — A Type 4 function's undefined result is a documented zero

Session 3127. Status: **accepted, built** (`pdf-colour`'s `function.rs`: the `Div`, `Idiv`, `Mod`,
`Ln`, `Log` and `Sqrt` arms of the Type 4 evaluator, and `division_by_zero_yields_a_finite_value`).
Review 2308's T06. Context: ISO 32000-2 §7.10.5 and Annex B; `CLAUDE.md` principle 5.

## The question

`1 0 div`, `1 0 idiv`, `1 0 mod`, `0 ln`, `0 log` and `-1 sqrt` evaluate to 0 here, and a test
expects it. The test's comment gave only a robustness reason, and the evaluator's arms said nothing.
Is 0 derived from the standard, or chosen?

## The decision

**Chosen, and now said to be.** §7.10.5 gives a PostScript calculator function the operators of
Annex B with PostScript semantics; under those semantics each of these operations is an error
(`undefinedresult` for division by zero, `rangecheck` for a logarithm of zero or the square root of
a negative number). The standard names the errors a Type 4 function may raise and states no value
for a result an operator cannot define. A renderer must still draw the page, so this program puts 0
on the stack and continues: the colour is then the function's value at its range's low end once
clipped, which is defined, finite and the same on every run. The comment above the arms and the
test's comment say so, cite the two clauses and this ADR.

## Consequences

- No behaviour changes, so no raster moves.
- A different choice (stopping the function and drawing the shading's background, say) would be an
  equally licensed one; reopening this is an argument about which failure a reader is better
  served by, not a correction of a misreading.
