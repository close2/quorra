# 10425 — How a damaged charstring, an accent and a flex are drawn

> **Amended by ADR 10578**: every glyph is still checked, and one loop over its bytes answers for most of them without the walk.

Status: accepted. Session 3376. Findings 2345-T09, T10 and T05. Extends ADR 4027 by a fifth construction. Adobe Type 1 Font Format
chapters 6 and 8; Adobe Technical Notes #5015 section 6, #5176 Table 9 and #5177 section 4.1.

Code: `Defect::Operands` and `type2_operands_missing` (`crates/pdf-font/src/upstream_defect.rs`), `Walk::ask_operands`
(`crates/pdf-font/src/upstream_defect/type1.rs`), `Reached::run` (`crates/pdf-font/src/embed/reach.rs`), `type2_charstrings` and
`CffError::CharstringType` (`crates/pdf-font/src/cff.rs`). Draft: `doc/upstream/read-fonts-missing-operands.md`.

## An operator without its operands

The interpreter this crate draws with does not refuse an operator that finds too few numbers. An empty stack answers the last number
its bottom place held, a place past the top answers what an earlier operator left there or 0, and a curve operator with two or three
numbers more than whole curves take leaves out the first two. The glyph comes out with a point or a stroke that its charstring does not state.

**Such a glyph is refused and `.notdef` drawn in its place**, as for the four constructions of ADR 4027, by the same walks and with the
same words in the page's report. In a Type 1 program the end of a flex is asked for the seven moves before it as well.

**Only what would be drawn from numbers that are not there is refused.** An operator with a number too many under it, and a line or
curve operator with none at all, draw what they do state or nothing, and stay as they were. A stem hint moves no point.

**Every glyph of a document's own program is now walked, once.** Any path operator can lack its operands, so no byte's absence rules a
glyph out, and the two byte searches ADR 4027 put in front of the walk are gone. A subroutine is known to be clean only for a caller that
leaves nothing on the stack, because what it begins with is otherwise the caller's.

## Charstrings of another type

Table 9 gives a program's `CharstringType`, 2 where it says nothing, and only Type 2 is interpreted here. **A program that states another
integer is refused by that entry**: a bare one as it is opened, so that the page has a substitute and says so, and one inside an OpenType
face at each of its glyphs. Reading Type 1 charstrings out of such a program was not built. No file that has them is known.

## An accent is placed by the two sidebearing points

The book has `adx` and `ady` lead from the origin of the base to the origin of the accent. Technical Note #5015 corrects it in its
errata: they are the offset between the two left sidebearing points. The base's sidebearing is the accented character's own, which the
book requires, and the accent's is `asb`. So the accent's origin goes to `adx − asb + sbx`, which is where the interpreter puts it. This is
the format as corrected, and not a choice.

## A flex is drawn as its two curves

The book replaces a flex by a straight line where its height comes to less than a control height on the device, in hundredths of a pixel,
and rounds its points to the device's where it does not. **Both curves are always drawn, as they are stated.** An outline is made once
for every size a page is shown at, before any size is known, and is drawn with partial coverage, so a hump of less than half a pixel
shows as the shade it covers and not as a whole pixel. The rule is there for a device that has only whole ones. Type 2's `flex` is
the same mechanism and has the same answer.

## What it costs

- A glyph with a missing number that happened to come out right is now a box.
- The walk now runs for every glyph of an embedded CFF or Type 1 program, when it is first drawn. The launch and page-turn counts say
  what that comes to.
- A walk that cannot follow a charstring (Type 2's `div` among the reasons) does not see what comes after, and the glyph is drawn as before.
- The operand stack holds 513 numbers where Type 2 allows 48 and Type 1 24. Every number on it is one the file states, so nothing is
  refused for it.
