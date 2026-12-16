# 8062 — A coloured tiling cell painting a `d1` glyph runs its own colours

Session 2982. Status: **accepted**. Context: ADR 0173 (a soft mask's group is not under §8.6.8's
restriction), ADR 0393 (`d1`'s colour comes from the page), ADR 2081 (the cell's starting state),
review 2384 finding C02 and review 2386 finding J01. Ledger: §8.6.8, §8.7.3.2.

## What was wrong

`run_cell` set `uncoloured` for an uncoloured (`/PaintType 2`) cell and otherwise left the flags as it
found them. Inside a `d1` glyph description `uncoloured` and `shape_only_glyph` are up, so a glyph
painted with a coloured pattern the page selected ran the pattern's cell with its `rg`, `k`, `scn`,
its non-mask images and its `gs` alphas ignored, and the glyph filled in the cell's starting colour —
usually black — instead of the pattern. A bitmap Type 3 glyph (`d1` and an `/IM true` image) reached
the same cell through `stencil_through_a_pattern` and lost the pattern the same way.

## The rule

§8.6.8's restriction "occurs when defining graphical figures whose colours shall be specified
separately each time they are used", in a `d1` description "and to all other content streams invoked
from within the same glyph description". A coloured pattern's cell is not invoked by the description:
it is invoked by the colour the glyph is painted with, which Table 111 says is "determined by the
graphics state in effect each time this glyph is painted by a text-showing operator". §8.7.3.2 says
what that colour is: "the pattern's content stream explicitly sets the colour of each graphical
element it paints". So for a `/PaintType 1` cell `run_cell` clears `uncoloured` and
`shape_only_glyph` for the cell's run and restores them after, as `soft_mask.rs` does for a mask group.
An uncoloured cell still sets `uncoloured`, which is §8.6.8's second circumstance.

## What is kept

`glyph_depth` is left as it is: the cell still paints the glyph, so text inside it stays out of the
readback as a description's own text does. A `d1` operator written inside such a cell would therefore
still be honoured as a glyph's; Table 111 confines `d1` to a `/CharProcs` stream, so that is a
malformed cell, and no witness of it is known. Tests: `tests/pattern_cell_parent_state.rs`.
