# 7886 — A last `cmap` format 4 subtable's length past the table is cut to the table's end

Session 2960. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs`
(`pdf_font::sfnt_conformance::with_format_followed`: `lengths_cut`, `first_code_cut_otherwise`,
`NotFollowed::CmapLengthDraws`), answered at the converter by `crates/pdf-archive-convert/src/sfnt_format.rs`
under the rewrite `sfnt-font-format-followed`. Context: ADRs 7429, 7557, 7622, 7678, 7679. Clauses: ISO 19005-2
section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `cmap` pages of the
TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1, read on their sites and
paraphrased (`doc/third-party-data.md`).

## The question

`fonts/sfnt-programs-follow-their-format` was the largest row the default profile (`as-if-printed`) refuses
on in `archive_corpus`'s real-producer sweeps: 17 pdf.js files and 17 of `doc/corpora`'s, at both parts.
ADR 7679 answered the pdf.js programs. Of the corpora's, 13 stop first on a format 4 subtable "shorter than
its structure or running past the table". A probe of every format 4 subtable they embed (79 in all) finds
66 of one shape, all of them the last subtable of their `cmap`: `length` states 8 bytes past the four
arrays and every `glyphIdArray` entry an `idRangeOffset` reaches, the table holds 2 of those 8, and the
field runs 6 bytes past the table's end, into the next table. ISO 19005-2 section 6.2.11.2 holds every font
program a conforming file uses to the font specifications ISO 32000's font clauses reference, and ISO 19005-4
section 6.2.10.2 does the same of ISO 32000-2 (paraphrased; ADR 7429 has the row). Is the field restated
without choosing a glyph?

## What the texts say

- **Both `cmap` pages** count a subtable's offset in its encoding record from the beginning of the `cmap`
  table, and give format 4's `length` as the length of the subtable in bytes. A subtable is therefore
  inside the table; the bytes past the table's end are the next table's, or the directory's padding.
- **`glyphIdArray`** has no count of its own: its extent is what `length` leaves after the four arrays,
  and both pages read an entry only where a segment's `idRangeOffset` reaches it.

## Decision

**The length is cut to the table's end where the subtable is the table's last** — no record names a
subtable after it — **and its four arrays lie inside the table.** Past those conditions the table's end
is not the subtable's: another subtable follows, or the arrays the segments read are not in the program.
The field is written as the bytes the table holds from the subtable's offset; every other byte of `cmap`
is proved the source's, and every code of the 16 bits is asked of the subtable before and after through
`read-fonts`, which reads a format 4 `glyphIdArray` to the table's end and not to the field, so no glyph a
code reaches changes (`NotFollowed::CmapLengthDraws` refuses one that did). The cut states nothing the
producer did not: the 6 bytes it drops were never in the table. Whether each entry an `idRangeOffset`
reaches lies inside is then the judge's, on the table as written (ADR 7678 refuses one that does not).

Neither text says the length may run past the table, and none of the 66 needs it to: so the departure is
not "ambiguous", it is a field whose value the table's own bytes bound.

## Not done

- A subtable with another after it, and one whose arrays run past the table: refused by name, as before.
- A `length` short of the arrays inside the table: what the segments read past it is the next
  subtable's, and choosing it would choose the glyph.

## Consequences

The 13 files' programs are restated at the field and judged again; each converts or stops on its next
departure, named in round 2960's record.
