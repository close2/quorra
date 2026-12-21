# 9154 — "Coincides exactly" is decided on the decimals the file wrote

Status: accepted. Session 3119. Answers review 2477's D03. Amends ADR 0762 (the dashed close),
ADR 2570 (the dot at a rule's end) and ADR 2658 (a length without `hypot`). Clauses: ISO 32000-2
§7.3.3, §8.4.3.4, §8.4.3.6, §C.1.

## Context

`closing.rs` and `dash_end.rs` reduced `phase + length` by the period in `f32` and compared for
equality. The file's numbers are decimals (§7.3.3: "A real value shall be written as one or more
decimal digits"), and their binary images do not keep their coincidences: `[0 1.2] 0 d` on a rule
3.6 long ends on a dot, while `3.6_f32.rem_euclid(1.2)` is `1.1999998`; a 0.9 square under
`[0.3 0.3]` finishes a dash at its close, while its `f32` perimeter reduces to `0.5999998`. So the
decision fell back to each dasher, the cross-lane disagreement both modules exist to remove.

## Decision

1. `pdf-render`'s `decimal.rs` reads each `f32` back as the shortest decimal that rounds to it (Rust's
   `{:e}`). Any decimal of at most six significant digits is recovered exactly; more digits than
   that were lost when the number became an `f32`, which §7.3.3 permits ("[t]he range and precision
   of numbers may be limited by the internal representations"). Sums, differences and the
   reduction by the period are exact integer arithmetic at a common power of ten in `i128`.
2. A straight segment's length is its extent where it is axis-aligned, and otherwise an exact
   integer square root or provably not a decimal. An irrational segment makes the subpath's length
   irrational — square roots of distinct square-free integers are linearly independent over the
   rationals — and an irrational length never meets a pattern position, every one of which is a
   sum of decimals. That answer is the clause's, not a decline.
3. Arithmetic that would pass `i128` (numbers some twenty decimal orders apart) is read as no
   coincidence established, the same answer a cubic's arc length gets.
4. No margin is introduced: the comparison stays exact, now on the numbers the file states.

## Consequences and what is left

The extension's geometry is unchanged and stays in `f32`; only the decision moved. A path whose
coordinates are products of a transform rather than the file's own operands is decided on the
shortest decimals of its `f32`s, which is no worse than the exact `f32` comparison it replaces.
