# 7679 — An sfnt program whose `glyf`, `loca`, `maxp` or a point's flags depart stays refused, each by name

Session 2934. Status: **accepted**; no code changes, the refusals are `pdf_font::sfnt_conformance`'s
`NotFollowed::Departs` as they stand, answered at the converter by `crates/pdf-archive-convert/src/sfnt_format.rs`.
Context: ADRs 7429, 7557, 7621, 7622, 7677 and 7678. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4
section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `glyf`, `loca`, `maxp` and `cmap` pages and the font
file chapter of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1, read on
their sites and paraphrased (`doc/third-party-data.md`).

## The question

Past ADRs 7677 and 7678, the pdf.js programs a profile still stops on name the departures below (a debug probe of
each program). Is any restated without choosing what a glyph is?

## Each, and its decision

- **A glyph running past the range `loca` gives it** (`bug1175962`, `issue13211`, `issue8424`, each glyph
  0), **a `loca` offset past the end of `glyf`** (`issue1249` glyph 67, `issue4398` glyph 27) and **`loca`
  shorter than the glyph count** (`issue14618`; `bug868745`, behind ADR 7677's bearings): refused. Both
  pages have a glyph's description be the bytes between its offset and the next; where the description
  runs on, or the range is not in `glyf`, which bytes are the glyph is a reader's choice — a cut outline, a
  description read past its range, or no glyph — and each draws something else.
- **A simple glyph's flag with bit 7 set** (`issue19182`): refused. Both pages reserve the bit and set it
  to zero, unlike composite bit 4 (ADR 7621): `read-fonts`, the reader this tree draws with, reads it as
  the cubic off-curve flag, so clearing it changes the glyph drawn.
- **A format 6 subtable shorter than its entries** (`issue7544`, (1, 0)): refused. The codes past its end
  map to glyphs the bytes do not hold.
- **A table whose record runs past the program's end** (`issue8480`, a record whose tag is not text):
  refused, as ADR 7557 refuses it. The reader here drops such a record (`sfnt::without_records_past_the_end`),
  but dropping it is not a restatement of a table the program holds.
- **`maxp` version 0.5 over `glyf` outlines** (`recursiveCompositGlyf`): refused. Version 1.0 adds thirteen
  fields, the instruction limits among them, which the outlines do not determine.
- **`head`'s `indexToLocFormat` neither 0 nor 1** (`issue2537r`, 256, once ADR 7677 lowers its count):
  refused. The field decides whether `loca` holds 16- or 32-bit offsets, so it decides every glyph's
  range; `read-fonts` reads any value but 1 as the short form, and choosing 0 or 1 chooses the glyphs.

## Consequences

- Each stays in the converter's report with its page and its place; none is a remedy the row can take.
- Reopened by a text saying which bytes a glyph whose range departs is, or by a TrueType instruction
  interpreter (which would determine `maxp`'s instruction limits).
