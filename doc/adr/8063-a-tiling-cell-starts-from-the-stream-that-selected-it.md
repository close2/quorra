# 8063 — A tiling cell starts from the state of the stream that selected it

Session 2982. Status: **accepted**. Context: ADR 2081 (`PatternInitial`), ADR 0430 (one cell run per
tiling), ADR 3653 (a glyph description is a pattern's parent), review 2384 finding C03. Ledger:
§8.7.3.1.

## What was wrong

A tiling cell's matrix and its starting state came from two streams. `to_page` is computed at the
`scn`, from `Interpreter::base` of the stream the `scn` runs in; the starting state was cloned at the
paint from `self.pattern_initial`, which every nested run replaces. So a pattern selected on a page
and painted inside a form, or by a Type 3 glyph that inherits the colour, started from the form's or
the glyph's beginning state — the page's line width, dash and colours at the `Do` or `Tj` — and that
state's fill is the pattern itself, so a cell that paints before it sets a colour drew itself again.

## The rule

§8.7.3.1's second step installs "the graphics state that was in effect at the beginning of the
pattern's parent content stream, with the current transformation matrix altered by the pattern
matrix as described in 8.7.2", and §8.7.2 names the parent stream for the matrix. One phrase names
one stream: the state comes from where the matrix does. `Tiling::starts_from` takes
`PatternInitial::stream` at the `scn`, beside `to_page`, and `cell_state` clones it at the paint.
§11.6.7 already names the `scn`'s stream for a shading pattern, which `PatternInitial` follows.
Tests: `tests/pattern_cell_parent_state.rs`.
