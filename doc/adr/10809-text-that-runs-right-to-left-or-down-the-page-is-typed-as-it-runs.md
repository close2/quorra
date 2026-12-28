# 10809 — Text that runs right to left or down the page is typed as it runs

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §9.7.4.3, §9.10.3, §14.8.2.5.3, §14.9.4. Stands on 10800, 10801.

## Context

**Elsewhere.** Foxit has buttons for the direction [F-manual], PDFelement a vertical text tool [W-guide]. Acrobat's added text in Arabic comes out in
single letters in the wrong order; reports run from 2012 to 2025, and one writer says that everybody in the trade there knows it [U-rtl]. No manual
found says what happens when an *existing* Arabic line is edited.

**Better in a specialised tool.** *Not found* in a manual. The measure is the system's own text field, which is what people compare with.

**Ours.** In fields and free text it is done: order, joining and mirrored signs (`crates/pdf-font/src/shaping/bidi.rs`, `joining.rs`). On a page the
producer wrote glyphs in the order he liked: often from left to right with joined forms already chosen (§14.8.2.5.3 allows reversed strings and marks
them).

## Decision

1. **The line is read before it is opened**: the letters in reading order come from `/ToUnicode` and the places on the page, not from the string's
   order. If that reading is not certain (codes without a character, a joined form that means two), the line is shown but not opened, and the bar
   names the reason. A wrong guess here spoils a word invisibly.
2. **The caret moves in reading order**, and the bar has a direction sign, set by the line.
3. **A changed word is set anew as a word**: joining changes its neighbours' shapes, so the unit that may be replaced is the word, not the letter, in
   scripts that join. Words that were not touched keep their glyphs and places.
4. **The line keeps its right edge** when it runs from the right; *move the rest* moves to the left.
5. **Joined shapes** are taken from the embedded font only if it holds all the shapes the word needs; otherwise the whole word goes 10801's way, never
   half of it.
6. **Upright text** (§9.7.4.3): the caret lies flat, typing runs down, and *longer* means further down. Upright forms of signs come from the font's
   own vertical mode.
7. A combined glyph (a ligature) that is cut by the caret is replaced by its letters if the font has them, otherwise the caret steps over it.

**Systems.** Input methods for Chinese, Japanese and Korean go through the system on all three.

**Beneath.** The shaper is there. **Size:** 4 rounds, of which 1 is only test pages from people who read the scripts.

**Scope.** As 10800.

**Left to the owner.** Whether page text in these scripts opens in the first version or says *not yet*; free text above the page works today either
way.

## Not chosen

*Editing the string in file order*: that is the fault the reports describe. *Refusing these scripts for good*: they would again be the ones left out.
