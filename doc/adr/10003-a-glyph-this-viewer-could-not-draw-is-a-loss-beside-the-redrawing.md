# 10003 — A glyph this viewer could not draw is a loss beside the redrawing

> **Amended by ADR 10222**: a glyph made of itself states no outline, so none is lost with the program.

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/redrawn.rs` and
`redrawn/written.rs`.
Context: ADRs 2572, 4027, 9901, 9903; review 3277, finding C03.

## The question

A redrawn font holds the outlines the window drew. Where the window refused a glyph, because its
description never ends or meets a known defect of the evaluator, it drew nothing or the program's
`.notdef`, and the redrawn font held that. The page looks as it did, but the producer's program, from
which another reader could draw the glyph, is gone. `program-redrawn` says the page's shapes stay,
so a profile that takes no loss of data took this one without being told.

## Decision

1. The refused glyphs are counted for each font (`RedrawnFont::undrawn`) and stand in the report, its
   JSON (`not_drawn`), the file's history and the statement page.
2. A font holding one takes the loss `unreadable-program` beside `program-redrawn`. That is the word
   already used where a program this viewer cannot read is replaced and its text shows nothing;
   here it is true of part of a program. Its description says so.
3. Where that loss is not granted at the font rows, the font is not redrawn and the report says why.
   By the profiles as shipped, `as-shown`, `at-least-a-scan` and `state-every-loss` take it, and
   `no-data-loss` stops.

A loss of its own word was rejected: it would ask every profile a second time what it has answered.

## What it does not see

A TrueType glyph whose `glyf` description cannot be read is reported by the font reader as a glyph
the program does not hold, in the window as here, so it is not counted (review 3279, finding L03).
