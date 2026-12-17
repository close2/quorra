# 8351 — Joining across a style change inside a word

Session 3018. Status: **accepted**. Context: ADR 8318 shaped each run of XFA text alone, so a word
whose letters a style change puts in two runs — a coloured letter, a bold syllable — was drawn
unjoined at the boundary, an isolated or final form in the middle of a word.

## What the standard states

The Unicode Standard's section 9.2 states the joining rules R1 to R7 over characters: a letter's
form follows from its neighbours' joining types, transparent ones skipped (R1). The rules name no
font and no style. XFA 3.3 states no shaping rule (ADR 8318).

## Decision

1. **The layout names the text, the host decides.** `xfa_form::layout::TextRun::neighbours` is the
   run's line on either side of it, and `TextMetrics::advance_between` measures a run with them;
   the default measures the run alone. A tab's group is a line of its own here, a tab joining
   nothing. `xfa-form` reads no joining type (A1607: it names no PDF type, and `pdf-font` holds the
   Unicode tables).
2. **`pdf-model`'s `FormFonts::glyphs` shapes the run with the nearest non-transparent character
   on each side as context** and draws only the run's own letters; the measure is the same
   function, so a line is broken by the widths it is drawn with.
3. **Across faces, the letters join too** — a choice. The forms are the characters' (R1 to R7 read
   no font), and each run draws its own forms in its own face, so a word reads as one word; a
   connecting stroke between two faces may not meet exactly, which an isolated form in the middle
   of a word would not improve.
4. **A lam-alef ligature does not form across runs**, a choice: it is one glyph, of one face and
   one colour, and the two letters belong to two runs. The pair is drawn as the joined lam and the
   final alef, which is how `pdf_font::shaping::shape` says a style without the ligature draws
   them. The neighbour stands in by its joining type alone (beh for a dual-joining one, dal for a
   right-joining one), so the context forms no ligature with the run's own letter.
