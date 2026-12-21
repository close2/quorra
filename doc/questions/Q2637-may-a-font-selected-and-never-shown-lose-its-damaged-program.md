# Q2637 — May a font a page selects and never shows lose its damaged program?

Source: round 3137, from round 3134's record; ADRs 9270 and 9278; `doc/pdfa-remedies.md`'s row for
`fonts/sfnt-programs-follow-their-format`; `doc/pdf-a-mitigations.md`'s entry for
`conformance/adheres-to-the-base-standard`.
Status: **open** — answered when `A2637-may-a-font-selected-and-never-shown-lose-its-damaged-program.md`
exists beside this file.

## Recommendation

**Option 1 under `as-if-printed`, `as-shown` and `state-every-loss`, `stop` under every other
profile**: the program is removed from the font's descriptor at a new loss,
`unshown-damaged-program`, named in `xmpMM:History` by ADR 9278's one rule. Nothing is built until
the answer exists.

## What the rounds found

Two `doc/corpora` documents, `435321` and `498264` (both `govdocs1-error-pdfs`), stay refused at
`fonts/sfnt-programs-follow-their-format` under every profile. Each has a TrueType program
(`435321`'s object 104, `498264`'s 40 and 60) whose `FlateDecode` data stops short: what decodes is
the front of a program, and the byte the sfnt judge names is where the data stops, not the
producer's layout (ADR 9270). Each program belongs to a font a content stream selects with `Tf` and
never shows text with. So no glyph of it reaches any page, and the reader drew none.

ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask for the programs of the fonts
used for rendering; this tree's `fonts/font-programs-embedded` reads that as a font a text-showing
operator ran with outside rendering mode 3 (`SelectedFont::rendered`), and these fonts are not.
Section 6.2.11.2's format rows bind only a program that is there. So the one change the standard
admits without moving a pixel is to take the program out: the descriptor loses its `/FontFile2`,
the font dictionary and its widths stay, the content stream is not edited (ADR 0816's fence).

`damaged-data-as-decoded`, which those three profiles already grant, does not reach it: the front
it would write still breaks the sfnt format, so the row refuses again. Removing it loses bytes the
producer wrote, even though no reader could use them, so it is a loss for the owner to grant, not
a mechanical repair.

## The ask

May the converter remove the damaged program of a font no page shows text with, and if so, under
which profiles and named how?

1. **Remove it at `unshown-damaged-program`, `discard` under `as-if-printed`, `as-shown` and
   `state-every-loss`** (recommended; the three that already take `damaged-data-as-decoded`), `stop`
   under `refuse-any-loss`, `only-metadata-loss`, `no-data-loss` and `keep-everything`. The history
   entry is ADR 9278's: the rewrite, the clauses (6.2.11.2 with 6.2.11.4.1; 6.2.10.2 with
   6.2.10.4.1), the font and program objects, and the damage (the stage and where it stops).
2. **As 1, and `keep-everything` attaches the source bytes at 4f and 4e**: the damaged stream as an
   embedded file. It keeps bytes no program can read, and adds the 4f build Q2608 already weighs.
3. **Keep refusing** at every profile: the two documents stay refused, each by ADR 9270's sentence.

veraPDF's reading of a never-shown font is evidence to collect on the first converted output, not
the definition: if it asks for the program anyway, the round brings that back as a question about
section 6.2.11.4.1 rather than matching it.
