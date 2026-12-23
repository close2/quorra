# ADR 9815 — A damaged font program no page shows text with is removed, a loss

Status: accepted (`doc/questions/A2637`, the owner, 2026-12-22)

## The problem

A content stream may select a font with `Tf` and show nothing in it, and a resource dictionary may name a font no
stream selects. Where the program such a font embeds sits in a stream whose data decodes only in part (ISO 32000-2
§7.4), the file holds the front of a program. That front fails the row that holds a program to its format
(`fonts/sfnt-programs-follow-their-format`, `fonts/compact-font-programs-follow-their-format`,
`fonts/type1-programs-follow-their-format`), and its damage fails `conformance/adheres-to-the-base-standard`. ADR
9270 refuses the file with a sentence naming the damage: writing the front as a whole stream would state a program
the producer never wrote, and no face replaces it, because a face is embedded for a font that draws. One font nobody
sees then costs the whole document.

## The decision

1. **The entry naming the program leaves the font descriptor**, whichever of `/FontFile`, `/FontFile2` and
   `/FontFile3` it is, at the new loss `unshown-damaged-program`. The font dictionary, its widths and encoding, the
   rest of the descriptor and every content stream stay. The stream is not written, because nothing names it.
2. **ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask for embedding for the fonts used for
   rendering.** A font that shows no string is not one, and Table 120 makes each of the three entries optional. So
   the output states less and still meets the clause.
3. **"No page shows text with it" is the survey's answer.** Any string shown, in any text rendering mode, keeps the
   program, and so does a string shown through any other font that shares it. A survey that stopped short removes
   nothing. A font no stream selects is answered as one selected and never shown: what the page shows is the same.
   **A font a field's text may be drawn in is neither.** §12.7.4.3 draws a field's value in the font its `/DA` names in
   the form's `/DR`, whenever the value changes. Every font of `/DR`, and every font a resource dictionary files under a
   name some `/DA` states, keeps its program and the answer it had.
4. **The three format rows and section 5.1's row carry the loss**, each where it failed at such a program. A file
   with other programs to restate has them restated in the same row: the loss is beside whatever else the row costs.
5. **The font's encoding needs no program either.** ISO 19005-2 section 6.2.11.6 admits two encodings for a TrueType
   font that is not symbolic, and the proof that a restated one draws the same glyphs loaded the font. A font no
   operator shows a code in selects no glyph under any encoding, so an admitted name is written with nothing to
   compare, as ADR 4854 decided for a symbolic one. The corpus's `498264` is refused without it.
6. **An entry in `xmpMM:History` records the removal**, where the packet takes one (ADR 9818). It names the clauses, the
   program, its fonts, the filter stage that reported the damage and how many bytes it handed over. The report carries
   the same, as `unshown_programs_removed`.

## What each profile answers

`discard` under `as-shown` and `at-least-a-scan`; `append-statement`, then `discard`, under `state-every-loss`. Every
other shipped profile grants no such loss, so the conversion stops and says which loss would let it through:
`refuse-any-loss`, `only-metadata-loss`, `no-data-loss` and `keep-everything` by the owner's answer. The answer gives
`state-every-loss` a `discard`; its rows all state the loss on the appended page first, and this one does as they do.

## What was weighed

- **Substituting a face** writes a font program for text nobody shows, and it would be this machine's and not the
  producer's.
- **Removing the font dictionary** would leave a `Tf` naming a resource the page does not have, which section 6.2.2
  forbids.
- **Attaching the damaged bytes** at PDF/A-4f and 4e keeps them, and no profile's owner asked for it. It is not built.

## What it costs

The bytes before the damage go. A program that adds text in the font later finds no program where it found a broken
one. The survey is walked once more for a file whose repair log names damaged data, and for no other.
