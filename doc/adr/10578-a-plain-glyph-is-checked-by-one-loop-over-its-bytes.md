# 10578 — A plain glyph is checked by one loop over its bytes, and a program's own encoding is read once

Status: accepted. Session 3407. Amends ADR 10425 in how the check is made and not in what it refuses. Principle 2, and the rule under
"On the tension between 2 and 4". Adobe Technical Notes #5177 sections 3.2 and 4, and #5176 section 12.

Code: `plainly_sound` and `OPERAND_BYTES` (`crates/pdf-font/src/embed/reach.rs`), `defect_in`, `stated_encoding` and `codes_of`
(`crates/pdf-font/src/cff.rs`).

## What it was

ADR 10425 has every drawn CFF glyph walked before the interpreter runs it, because any path operator can lack its operands. That put two
counted rows of `launch_path` over their bands, `frame_kinstructions` of `PDF20_AN001-BPC.pdf` and `Well-Tagged-PDF-WTPDF-1.0.pdf`. Counted
under callgrind on the release launch program, by function, in thousands of instructions:

| page one of `PDF20_AN001-BPC.pdf`, 130 glyphs of four fonts | before | after |
|---|---|---|
| the check: `defect_in`, the walk, what it allocates, `type2_operands_missing` | 369 | 126 |
| `CharstringType`, asked once for each program opened | 1 | 1 |
| `CodeToGlyph::read`, its own instructions | 173 | 50 |
| the row as callgrind counts it | 10,269 | 9,903 |

None of these fonts has a subroutine, so `CleanSubrs`, which now keeps only what is entered with an empty stack, costs these pages nothing.
Neither page has an OpenType face, so the question ADR 10425 asks of each of its glyphs is not in the count.

## Decision

**A glyph is asked by one loop over its bytes first.** It counts operands and stems, keeps no value, and asks the same
`type2_operands_missing` at each path operator. Where it meets a call, an escape, a reserved operator or an operator without its operands it
answers nothing, and the walk is asked, which names the defect. The walk is as it was. Masks are in the loop, because about one glyph in
three of these fonts has one, and a mask needs only the count of stems. A charstring of more bytes than the evaluator spends operations on a
glyph, a million (ADR 2572), is the walk's too, which stops there: a font may give thousands of glyphs the same long bytes.

**The loop can only be wrong by asking the walk.** Its count is the depth of the walk's stack at every operator both reach, and the walk
only stops sooner. A test holds the two equal, both ways, over generated charstrings of plain tokens. Another holds that the loop never
answers for a glyph the walk refuses, over the same with a byte lost, changed or added and over random bytes. Every glyph of the ten shipped
CFF faces is asked of both.

**A program's own encoding is read in one pass.** The check at its cheapest found here still costs more than the byte searches ADR 10425
took out, and by itself would have left the first row at its band's edge. `CodeToGlyph::read` asked the dependency for each of the 256
codes, and the dependency searches the encoding from its start for each. The table is now read once, with the same answer for a code
stated twice, a range that runs past 255 and a supplement. Tests hold it to the dependency's answer over chosen and random tables.

## What was measured and not taken

- **The walk made cheaper.** Its stack of values, its two sets and its table of clean subroutines are 14 of the 369 thousand. The rest is
  the loop itself, which holds each operand's value because a subroutine is called by one. A font whose glyphs do call subroutines is
  walked as before.
- **The rule as a table of bits for each operator.** In a program of the loop alone it took 86 thousand where the loop as built takes 101. It is a second
  form of `type2_operands_missing` for a reader to follow, and the rows do not need it.
- **What the interpreter's own pass could say.** It hands its sink points and not how many operands an operator found, as ADR 10425 says.
- **The Private DICT kept between glyphs.** `draw_unless_defect` opens the program and reads its Private DICT again for each glyph, and
  the Private DICT alone is 797 thousand instructions on this page. Kept once for each font, that would take the row far below its band's
  *lower* edge. A band is the owner's to move, and this round moves none, so it is left, and it is the largest saving known here.

## What it costs

A second loop knows Type 2's tokens, beside the walk. An encoding is read here from the dependency's own tables, where one call per code
was asked of it before.
