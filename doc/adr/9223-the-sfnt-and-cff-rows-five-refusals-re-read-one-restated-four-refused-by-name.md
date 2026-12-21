# 9223 — The sfnt and CFF rows' five refusals re-read: one restated, four refused by name

Status: accepted. Session 3128. Context: ADRs 7277, 7557, 9186, 9222. Clauses: ISO 19005-2 section 6.2.11.2,
ISO 19005-4 section 6.2.10.2, ISO 32000-2 §9.9; the TrueType Reference Manual and the OpenType specification for
sfnt, Adobe Technical Notes #5176 and #5177 for CFF, cited by section and paraphrased.

## The question

`fonts/sfnt-programs-follow-their-format` refused three pdf.js documents and
`fonts/compact-font-programs-follow-their-format` two, under every shipped profile. Does the judge read each right,
and which does the format let this converter restate without moving a glyph?

## The five

| file | departure the judge names | judge right? | answer |
|---|---|---|---|
| `bug868745` | `loca` 272 bytes where `maxp`'s 77 glyphs take 312 | yes | restated, ADR 9222; converts |
| `issue14618` | `loca` 4 332 bytes where 4 451 glyphs take 17 808 | yes: `hmtx` holds 4 451 metrics and `glyf` 292 bytes past `loca`'s last entry | refused: the places of 3 369 glyphs are not stated |
| `recursiveCompositGlyf` | `maxp` version 0.5 (six bytes) under `glyf` outlines | yes: both `maxp` pages give 1.0 to TrueType outlines | refused: version 1.0's maxima are the producer's, and glyph 2 names itself as a component, which no `maxComponentDepth` can state and which the judge's composite check refuses on its own |
| `bug1308536` | the Private DICT holds `FamilyName` | yes, by section 4's grammar: a real whose first nibble ends it, then byte 3 | refused: the DICT's 77 bytes are reals no number reads, reserved bytes 25, 31 and 255 among the operands; the `FamilyName` is an accident of that reading, not an entry to drop |
| `issue8097_reduced` | glyph 95's `callgsubr` with no argument | yes: in both programs glyph 95's 640 and 619 bytes are no Type 2 code (`callgsubr` on the stack `rmoveto` cleared, then operator 0, which Appendix A reserves, again and again), and neither program has global subroutines | refused: what the glyph meant is not in the file |

## Consequences

One of the five converts with no loss. The four refused keep the row's sentence, each naming the departure at its
byte. `doc/pdfa-remedies.md` lists them under each row's refusals.
