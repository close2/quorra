# 9203 — A refused glyph with nothing standing in says nothing is drawn

Session 3125. Status: **accepted, built** (`pdf-font`'s `loading/drawing.rs`: `stood_in_for`).
Review 2471's M05. Context: ADR 4027; `doc/questions/A1264`; ISO 32000-2 §9.6.5.2.

## The question

`stood_in_for` always wrote "`<defect>`; .notdef is drawn in its place", while setting
`drawn_as_notdef` false where nothing stands in: the program has no `.notdef` to draw, or the glyph
refused is `.notdef` itself. There `outline` draws nothing and the page's refusal line said `.notdef`
was drawn over a blank.

## The decision

The reason says what the page shows: `.notdef is drawn in its place` where it is, `the refused glyph
is .notdef itself, so nothing is drawn` where §9.6.5.2 sent the code to a `.notdef` whose own
charstring reaches a defect, and `the program has no .notdef to draw in its place, so nothing is
drawn` where there is none.

The review's first case — a Type 1 program whose `CharStrings` names no `.notdef` — is not reached
through `read-fonts` today: its Type 1 reader gives such a program a `.notdef` at glyph 0 of its own,
so the program the evaluator sees has one. The branch stays, worded, for the program that has none.

## What it costs

Two more sentences. Test: `upstream_defect/tests.rs`'s
`a_refused_notdef_says_nothing_is_drawn_in_its_place`.
