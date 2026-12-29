# 11184 — A form that only sets a device colour marks nothing

Status: accepted. Session 3478. Finding 3392-N01. Extends ADR 4075. Clauses: ISO 32000-2 §8.10.1, §8.6.4, §8.6.5.6, §8.6.8. Code:
`Interpreter::admits_unmarked` in `crates/pdf-model/src/content/markless.rs`.

## The question

Forty forms that each draw the next twice are 2 to the 40th readings. ADR 4075 reads such a fan-out once a form where nothing in it
marks, and left the colour operators out, because reading one can report something. A file of a few kilobytes whose last form says `0 g`
therefore kept a window busy until the person stopped it, which ADR 1809 leaves to them.

## Decision

**`g`, `G`, `rg`, `RG`, `k` and `K` with their numbers are admitted where the form's resources name no colour space.** The only report
they can make is of a default colour space (§8.6.5.6) that is damaged, and there is none. In an uncoloured cell or glyph they are
ignored, which leaves nothing either.

## What is left

The same fan-out with `cs`, `gs` or marked content in it is still read at every placement, and ends when the person stops it; a reader
nobody watches has its allowance (ADR 10507). One that paints ends at the bound on the list's memory. No count was added.

The tests that ask the allowance used `0 g` as the form that is read, and use `cs` now.

Test: `a_fan_out_of_forms_that_only_set_a_colour_is_decided_once_per_form`.
