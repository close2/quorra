# 8045 — A format 4 last segment reaching outside its subtable is written as the missing glyph's

Session 2980. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs` (`terminal_sites`,
`terminals_cleared`, `first_code_ended_otherwise`, `Sites::terminals`), answered at the converter by
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`. Context: ADRs 7557,
7678, 7886, 7909. Amends ADR 7678's refusal of an `idRangeOffset` past the subtable, for the last segment alone.
Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `cmap`
pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1, read online on
2026-12-16 and paraphrased (`doc/third-party-data.md`, ADR 7429).

## The question

`fonts/sfnt-programs-follow-their-format` lists 22 files in round 2971's final `archive_corpus` run, the
latest run on a quiet machine (this round's machine stood at a load of 77). By the departure each stops on:

| cause | files |
|---|---|
| a format 4 `idRangeOffset` landing outside the subtable | 6: `ThuluthFeatures`, `UMURF-Issue04_2007`, `bug894572`, `freeculture`, `issue16091`, `issue2931` |
| glyph 0's description running past its `loca` range | 4: `499039`, `bug1175962`, `issue13211`, `issue8424` |
| `loca` shorter than its offsets | 2: `bug868745`, `issue14618` |
| a `loca` offset past the end of `glyf` | 2: `issue1249`, `issue4398` |
| a table past the program's end (`DSIG`; a tag of control bytes) | 2: `435321`, `issue8480` |
| one file each | `498264` (directory cut), `issue19182` (flag bit 7), `issue3025` (segments out of order), `issue7544` (format 6 cut), `recursiveCompositGlyf` (`maxp` 0.5 over `glyf`) |
| not reached by the shipped profiles | `507676` (stops on the base-standard fence first) |

All six of the largest cause depart at one place: the **last** segment, `startCode` and `endCode` both 0xFFFF,
`idDelta` 1, and an `idRangeOffset` of 0xFFFF (five programs) or of 256, which lands two bytes past the
subtable's end (`ThuluthFeatures`' (1, 4) subtable). ADR 7678 refused every such offset: the glyph is not in
the subtable, and taking one would choose it.

## What the texts say

- **Both `cmap` pages** end the segments at 0xFFFF so that the search terminates, say that this last segment
  need hold no valid mapping, and give it as the segment that may map the one code 0xFFFF to the missing
  glyph; the Manual names that glyph 0, and its own example of the segment is 0xFFFF to 0xFFFF with
  `idDelta` 1.
- **Where `idRangeOffset` is 0**, both have the glyph be `idDelta` plus the code, modulo 65536: 0xFFFF + 1 is 0.
- Neither says what a reader does with an offset outside the subtable (ADR 7678).

## Decision

**The last segment's `idRangeOffset` is written as 0 where the segment is 0xFFFF to 0xFFFF, its `idDelta` is
1, and the offset lands outside the subtable.** The glyph 0xFFFF then reaches is glyph 0, which the texts give
this segment and which the producer's own `idDelta` states; this converter chooses no value. The proof asks
every code of the subtable through `read-fonts`, the reader `pdf_font`'s code tables use, before and after:
codes 0 to 0xFFFE must reach the glyph they reached, and 0xFFFF must reach glyph 0
(`NotFollowed::CmapTerminalDraws` refuses otherwise); every other byte of `cmap` is proved the source's, a
simple font's codes are asked of the subtables in turn again, and the program is judged again.

**Any other segment, or the last with another `idDelta`, stays refused by name**: there the glyph written
would be one the texts do not give the segment.

## What it costs

Code 0xFFFF — U+FFFF, a noncharacter — is asked of a subtable by this tree only through §9.6.5.4's (3, 1)
route, for a glyph name the Adobe Glyph List Specification reads as U+FFFF or a `/ToUnicode` mapping a code to
it. The source answers nothing inside the subtable there (`read-fonts` answers no glyph for an offset past
the table, and the next subtable's bytes for one inside it); the restatement answers the missing glyph. No
corpus document asks it; the difference is stated here rather than proved absent.

## Consequences

The six programs are restated (each file's next departure, if any, is its own). The rows of ADR 7679 and
ADR 7909's four stay refused by name, unchanged.
