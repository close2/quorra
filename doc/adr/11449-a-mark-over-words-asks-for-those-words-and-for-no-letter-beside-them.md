# 11449 — A mark over words asks for those words and for no letter beside them

Status: accepted, 2026-12-30. Builds on ADRs 11410 and 11362. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-core/src/redaction/places.rs`, `crates/pdf-transform/src/redact/verify.rs`,
`crates/pdf-model/src/content/report.rs`.

## The measurement

The removal takes a letter whole when its box, the font's whole reach from foot to head, overlaps the marked region at all. That is the promise of `quorra-transform redact` and it stands. A mark over words was as
tall as its line, with the same reach (ADR 11362), so the question was whether it asks for letters of the next line. Thirteen pages say it does (`crates/viewer-host/tests/what_a_mark_takes.rs`, each with one word marked
in the middle of its text):

| page | a line-high mark | the mark here |
|---|---|---|
| lines set at their size, closer, and nearly touching, at 12; at 46 for type of 48; a page that begins elsewhere | nothing written: a letter was found in the region again | the word goes, the rest stays |
| the same on its side | letters of both other lines went | the word goes, the rest stays |
| a raised figure in the line below | the figure went, and three letters with it | all stay |
| letters moved together | two neighbours went | they stay |
| lines of 5 set at 5, raised and lowered figures on the line, text under a picture, large between small | the word goes, the rest stays | the same |

So in most text set at its own size the mark either took what nobody marked or could not be carried out.

## Decision

1. **The mark gives way, and the removal does not.** An edge of a mark over words moves off every letter that was not marked, as long as the middle of each marked letter stays inside. A letter is taken whole, so
   the marked ones go entirely, whatever of their box the mark leaves out.
2. **Where no edge can move that far, the neighbour goes**: a second copy of the same letter on the same spot, or a slanted line, whose letters have upright boxes that overlap. What is marked goes for certain; that
   comes first.
3. **Over text that paints nothing the edge moves by 3 % of the letter at most** (§9.3.6's modes 3 and 7, the text layer of a scan). A picture is cleared where the region is and not letter by letter, so a mark that gave
   way there would leave the head or the foot of a word to be read in the picture. `Placed::unpainted` says which text that is.
4. **A frame drawn round a place gives way to nothing.** Whoever draws it says where, not which words.
5. **A letter that only touches the region is not something left behind.** The written file is read again, and the letters after a gap are placed anew by a number, which can bring one a rounding of an `f32` inside the
   edge it touched. That second reading now takes sixteen such steps off the region before it calls a letter left. The first reading, which decides what goes, is unchanged, so nothing that overlaps in the document
   stays. Marks of other programs that end exactly where a word ends can be carried out by this; they were refused.

## What it costs

A mark's frame is a little smaller than its line where lines are close, so a head or a foot of a marked letter stands out of the frame. It goes all the same. Another program that cuts by area and not by letter
would leave that part, which is one more reason to carry the marks out here.

## Not chosen

- **A removal that takes a letter only when most of it is covered.** It would break the command-line tool's promise for every mark somebody drew by hand.
- **Marks of a fixed smaller height.** Close lines overlap by different amounts, and a scan needs the whole height.
