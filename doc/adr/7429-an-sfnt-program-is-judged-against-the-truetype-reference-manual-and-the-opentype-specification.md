# 7429 — An sfnt program is judged against the TrueType Reference Manual and the OpenType specification

Session 2903. Status: **accepted**, built in `crates/pdf-font/src/sfnt_conformance.rs`
(`pdf_font::sfnt_conformance::judge`, `judge_within`, `BUDGET`, `MOST_DEPARTURES`, `Judged`, `Reach`, `Departure`,
`Fault`, `GlyphFault`, `CmapFault`) and `crates/pdf-archive/src/table/fonts.rs`
(`fonts/sfnt-programs-follow-their-format`, `programs_not_judged`). Context: ADR 6439, which asked for three validators
under a budget; ADRs 7173 and 7317 (CFF), 7237 and 7373 (Type 1); `doc/questions/A2310`, which lets OpenType 1.9.1
stand for ISO/IEC 14496-22. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.6.3
and §9.9 (Table 124). The TrueType Reference Manual's chapter 6 and the OpenType specification 1.9.1 (*OpenType font
file* and the `head`, `maxp`, `hhea`, `hmtx`, `loca`, `glyf` and `cmap` pages), read on their publishers' sites and
cited by page, paraphrased: neither grants copying (`doc/third-party-data.md`).

## The question

Table 124 holds a `/FontFile2` program to the Manual and a `/FontFile3` `OpenType` program to ISO/IEC 14496-22. ADR
6439 left the sfnt validator as the last of three. Which texts does this tree have to judge by, what does judging
take, where does the verdict go, and what bounds it?

## Decision

**The texts.** ISO/IEC 14496-22 is not held and no purchase is made (A2310's third answer); A2310's second admits
OpenType 1.9.1 as its stand-in, argued rule by rule, so no question (Q2404) was needed. Both texts were read for the
font directory and the seven tables a PDF use of the program reads.

**Where the two differ, a program either admits is admitted.** §9.6.3 has a TrueType font dictionary support both
formats, and its NOTE 1 calls OpenType an extension of TrueType; a `/FontFile2` program written to OpenType's
reading of a table is one §9.6.3's processor reads. So a rule is judged only where both texts state it: the scaler
types `0x00010000`, `true`, `typ1` and `OTTO` are all admitted, `unitsPerEm` from OpenType's 16 (the Manual's floor is
64), and a simple glyph's flag bit 6 (reserved in the Manual, the overlap flag in OpenType). The Manual's two glyphs
with an outline at glyph 0, OpenType's printable tags, its language sort key, its composite bits 13 to 15 and its
reserved `hhea` fields (which the Manual says *should* be zero) are stated by one text and not judged.

**What is judged** is the module comment's list: the directory (search fields as derived, records in tag order, every
table inside the program on a four-byte boundary with zero padding, every checksum and `checkSumAdjustment`); `head`,
`maxp` (1.0 under `glyf`, 0.5 under `CFF `), `hhea` and `hmtx` (`numberOfHMetrics` from one to the glyph count, each
without the other); `loca` ascending inside `glyf`, every glyph description read whole, components inside the font and
the composite graph acyclic; `cmap`'s records in order and each of its nine formats' structure and ordering. Not
judged: the TrueType instructions (only an instruction interpreter judges them), every other table, and values derived
from the outlines. The drawing readers and their repairs are not shared; `be16`/`be32` are.

**The row.** A new row, `fonts/sfnt-programs-follow-their-format` (both parts, `Implemented`): the umbrella cannot be
implemented while the instructions are unjudged (ADR 6439's rule), and the Type 1 and CFF rows are about other texts.
Its population is every `/FontFile2` and `/FontFile3` `OpenType` program whose bytes open with a scaler type either
text names; a collection and other bytes stay `fonts/font-programs-filed-by-their-format`'s. An `OpenType` program's
`CFF ` table is then judged as a bare CFF is (ADRs 7173, 7317): the table is a #5176 program. One finding a program,
the sfnt's first departure before the table's. The umbrella keeps naming every sfnt program, saying what was judged.

**The budget.** Every word summed, point, component, record, segment, group and range costs one; `BUDGET` is ADR
7317's 50 000 000, and past it a program is `Reach::PastBudget`, named and never refused. The work is linear in the
program's bytes; the census's most demanding program cost 961 368 (pdf.js `issue5994`, 0.005 s), so a producer's
font is not expected near it.

## What a corpus says

Evidence, not the definition. Over the 4 485 documents rounds 2879 and 2896 counted: 2 903 programs filed as sfnt,
6 of them not an sfnt or a collection; 2 897 judged, all whole in 1.3 s together; 377 conform and 2 520 depart, in
1 097 files (204 of pdf.js). By first departure: a checksum or `checkSumAdjustment` in 1 791 — most state 0 where
their words sum to something else, a producer leaving the fields unwritten; a table off its four-byte boundary in
475; search fields in 130; records out of tag order in 59; composite flag bit 4 in 37; `cmap` records out of order in
22; six others. No `CFF ` table departs. Each is a sentence both texts state; the checksum's is a field each defines as
the sum of the table's words, and a zero is not that sum.

## Consequences

- The converter has no answer for the row (`archive_unconsidered.txt` names it), so it refuses a file whose program
  departs until lane 4 answers; most departures are ones `pdf_font`'s `checksummed` and a re-laid directory restate
  without touching a glyph.
- `fuzz/fuzz_targets/sfnt_conformance.rs` holds the verdict a function of the bytes, bounded, located inside the
  program, and saying when it stopped at its budget.
- Reopened by ISO/IEC 14496-22 being held (each rule re-read against it) or a TrueType instruction interpreter.
