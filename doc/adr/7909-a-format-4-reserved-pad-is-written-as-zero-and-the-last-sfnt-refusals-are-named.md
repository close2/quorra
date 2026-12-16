# 7909 — A format 4 `reservedPad` is written as zero, and the corpora's last sfnt refusals are named

Session 2963. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs` (`pads_cleared`,
`Sites::pads`), answered at the converter by `crates/pdf-archive-convert/src/sfnt_format.rs` under the
rewrite `sfnt-font-format-followed`. Context: ADRs 7557, 7621, 7678, 7679, 7886. Clauses: ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `cmap`, `glyf`, `loca` and `DSIG`
pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1, paraphrased
(`doc/third-party-data.md`).

## The question

After ADR 7886, `fonts/sfnt-programs-follow-their-format` refuses 4 of `doc/corpora`'s files in every
`archive_corpus` sweep, 5 in the sweeps that reach `435321` (the pdf.js 17 are ADR 7679's). Each stops on:

| file | what the program states |
|---|---|
| `F001u_3_7j` | its (3, 1) format 4 subtable's `reservedPad` is not zero |
| `UMURF-Issue04_2007` | its (0, 0) format 4 subtable's `idRangeOffset` reaches a `glyphIdArray` entry outside the subtable |
| `499039` | glyph 0's description runs past the range `loca` gives it |
| `498264` | the font directory ends at byte 126, inside its own table records |
| `435321` | the `DSIG` table's record runs past the end of the program |

## What the texts say, per file

- **`reservedPad`.** Both `cmap` pages put the field between `endCode` and `startCode` and give it zero; it
  carries no segment and no glyph, and `read-fonts` locates the arrays after it by `segCountX2` alone. It is a
  reserved value like a composite's flag bit 4 (ADR 7621), with one value the texts state.
- **`idRangeOffset` outside the subtable.** Both pages read a glyph from `glyphIdArray` at the address the
  offset gives, inside the subtable. An entry outside it is another subtable's bytes or another table's:
  which glyph the code meant is not stated, and taking any would choose it (ADR 7678's refusal).
- **A glyph past its `loca` range.** Both `glyf` pages bound each description by `loca`'s two offsets; a
  description longer than its range is cut by the program's own index, and which bytes are the glyph's is
  the producer's to say.
- **A directory cut short, a table past the program's end.** The program does not hold the records, or the
  table, it states: nothing to restate from.

## Decision

**`reservedPad` other than zero is written as zero**, every other byte of `cmap` proved the source's and a
simple font's 256 codes asked of the subtables in turn again (`NotFollowed::CmapOrderDraws` refuses a change).
The other four stay refused by name, each by its cause above, unchanged.

## Consequences

`F001u_3_7j` converts at both parts (veraPDF passes both outputs); the row lists 3 corpora files, 4 with
`435321`.
