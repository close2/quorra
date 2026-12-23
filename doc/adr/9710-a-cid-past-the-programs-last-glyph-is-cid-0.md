# 9710 — A CID past the program's last glyph selects CID 0

Status: accepted. Session 3214. Review 3203 finding F05. Clauses: ISO 32000-2 §9.7.6.3, §9.7.4.2.

## Context

§9.7.6.3 selects CID 0 where the CIDFont has no glyph for a CID. The identity mapping of a CID to a glyph index had no
bound, so a CID past the program's last glyph was an index nothing holds: the code drew nothing, where the clause draws
`.notdef`.

## Decision

- **`CidToGlyph` holds the program's glyph count** and answers no glyph past it, under `/Identity` and under a stream that
  names an index past it. §9.7.6.3's fallback then takes the code to CID 0, as for any other CID with no glyph.
- **The count is the larger of `maxp`'s and what `loca` has places for.** The outline reader is bounded by `loca`, so a
  glyph past a wrong `maxp` was drawn and stays drawn. For CFF it is the CharStrings INDEX, for Type 1 its `/CharStrings`.
- **A program with no readable count has no bound**, as before.

## Consequences

- A page moves where it shows such a code: `.notdef`, usually a box, appears where nothing was drawn. The count is read
  once a font, and a code costs one comparison.
- **What a validator says.** `shown::notdef_reference` answers CID 0 for such a code, so ISO 19005-2 section 6.2.11.8, ISO
  19005-4 section 6.2.10.9 and ISO 14289-1 section 7.21.8 now report it. ISO 19005-2 section 6.2.11.4.1 and its fellows
  report it as before, since the file names a glyph its program does not define
  (`LoadedFont::names_a_glyph_past_the_program`), and the width rules still ask nothing of it. A file that shows one failed
  already, so no file's whole verdict changes.
