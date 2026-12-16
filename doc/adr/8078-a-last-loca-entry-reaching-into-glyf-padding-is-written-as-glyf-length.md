# 8078 — A last `loca` entry reaching into `glyf`'s padding is written as `glyf`'s length

Session 2984. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs` (`glyf_end_site`,
`loca_ended`, `only_end_written`, `last_glyph_drawn`, `Sites::glyf_end`, `NotFollowed::GlyfEndDraws`) and
`crates/pdf-font/src/as_read.rs` (`sfnt_draws_alike_or_newly`), answered at the converter by
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`. Context: ADRs
7557, 7679, 7886, 8045, 8077. Amends ADR 7679's refusal of a `loca` offset past `glyf`, for the last entry
alone. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The
`loca` and `glyf` pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1,
and both texts' font file chapters, read online on 2026-12-16 and paraphrased (`doc/third-party-data.md`).

## The question

`issue4398` (one program) and `issue1249` (two of its three) stop on "`loca` gives glyph *n* an offset past
the end of `glyf`", where *n* is the glyph count: the entry is `loca`'s last. In all three `glyf` is the last
table, its stated length 2 short of a four-byte boundary, the last entry 2 past that length, the 2 bytes
zero and the program's last, and the last glyph's own fields end exactly at `glyf`'s length.

## What the texts say

- Both `loca` pages give the table one entry more than there are glyphs, the extra one ending the last glyph's
  data, each glyph's length the difference of two entries; the glyph data is `glyf`'s.
- Both font file chapters give a table record the table's length and lay each table out from a four-byte
  boundary padded with zeros to the next: the 2 bytes are that padding, after `glyf`, not `glyf`'s.
- So the last glyph's data ends where `glyf` ends, and the entry that should say so says 2 more: the value
  both texts give it is `glyf`'s length, derived from the table as ADR 7557's directory fields are.

## Decision

**The last entry is written as `glyf`'s length** where the judge's departure is that entry, the bytes it
reaches past `glyf` lie inside the program, are zero, are no other table's and end no later than `glyf`'s
four-byte boundary, and the format can state the length (a short `loca` an even one). Every other byte of
`loca` and every byte of `glyf` is the program's (`only_end_written`). The program is judged again, which
reads the last glyph whole inside `glyf` or refuses it. An entry reaching further, or into bytes not zero,
stays refused by name (`a_last_loca_entry_past_glyf_padding_or_unstatable_stays_refused`).

**What is proved, and the figure that moves.** `skrifa` reads no glyph whose range runs past its table, so
the source's last glyph, and every composite naming it, draws nothing in this tree's own reading. Every glyph
the program draws must draw from the restatement point for point, and every glyph it does not draw must draw
(`sfnt_draws_alike_or_newly`, `NotFollowed::GlyfEndDraws`). In `issue4398` that is the digit 8 of a page
number: this tree's renderer drew the page without it and draws the converted page with it, where poppler
draws it from both. The move is toward what the producer stated; the source's reading in `pdf_font`'s
drawing path is left as it is here, and a repair of it would be that path's own decision.

## Consequences

Both files convert at both parts of `as-if-printed`; veraPDF passes the four outputs; poppler renders every
page of each byte for byte as its source's.
