# 8109 — A last `loca` entry reaching into `glyf`'s padding is read as `glyf`'s length, a repair

Session 2988. Status: **proposed**, held for `doc/questions/Q2489` — the round landed without it, and
the change (`repaired_loca_past_glyf` in `crates/pdf-font/src/sfnt.rs`, composed in
`repaired_font_program_noting`, its class `font/sfnt-loca-past-glyf` in `crates/pdf-font/src/repair.rs`
and mapped in `crates/pdf-archive/src/repairs.rs`, its test, and the moved `raster_golden` line) is the patch in
`doc/questions/Q2489`. Context: ADRs 0468, 3565, 5134, 8077, 8078. Clauses: ISO 32000-2
§9.9 (Table 124); the OpenType specification 1.9.1's `loca` page and font file chapter, read online
on 2026-12-16 and quoted inline below, the TrueType Reference Manual's `loca` page as ADR 8078 reads it.

## The question

ADR 8078 restated, at the converter, a program whose last `loca` entry stands two bytes past `glyf`'s
stated length, inside the zeros that pad `glyf` to its four-byte boundary (`issue4398.pdf`,
`issue1249.pdf`), and left this tree's own drawing of the source as it was: `skrifa` reads no glyph
whose range runs past its table, so `issue4398`'s page 1 drew without the "8" of its page number,
and nothing was reported. Is drawing that glyph reading what the program states, or a repair?

## What the texts say

- OpenType's `loca`: "The length of each glyph description is determined by the difference between
  two consecutive entries: loca[n+1] - loca[n]", with "an extra entry in the offsets array after the
  entry for the last valid glyph ID" to compute the last one.
- Its font file chapter: tables are "padded with zeros", and "The length of each table should be
  recorded in the table record with the actual length of data, not the padded length"; "table lengths
  measure a contiguous range of bytes that encompasses all of the data for a table".

So the program states the end of its glyph data twice, in `glyf`'s record and in the extra entry,
and the two disagree. Reading the glyph means choosing one: the program does not state it whole.

## Decision

**A repair, with its class.** `repaired_loca_past_glyf` writes the extra entry as `glyf`'s length
where the record is the reading the program itself confirms: every other entry ascends inside
`glyf`; the last glyph's own fields, read by `glyph_length` from `glyf` cut at its stated length,
end inside it (or it has none); the bytes the entry reached for are zero, inside the program, no
other table's and no further than `glyf`'s four-byte boundary; a short `loca` can state the length.
Anything else is read as written, and `skrifa`'s answer stands. It composes after the format and
extent repairs, whose width it reads, and before the floor and order repairs, which read every
glyph's range inside `glyf`; it is idempotent. The loader records `font/sfnt-loca-past-glyf` at the
program, as it records every `loca` repair (ADR 3565), and the archive table maps it to the
embedded-program rows as it maps its siblings.

It is the same reading the converter's restatement makes (ADR 8078), now made where the window
draws, so the source and the converted file draw alike in this tree as they do in poppler.

## Consequences

With the patch applied, `issue4398` page 1 draws its "8"; `raster_golden` moves for the pages whose last glyph this reaches,
which is why the change waits for Q2489 rather than regenerating it. The test
`the_reader_draws_a_last_glyph_whose_loca_entry_reaches_into_glyf_padding` builds the program to
both texts and the departing one, and has the repaired program draw every glyph as the conforming
one does and the departing one fail at the last glyph; past the padding, or where a short `loca`
cannot state the length, nothing is repaired.
