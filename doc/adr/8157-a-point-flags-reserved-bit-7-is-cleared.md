# 8157 — A point flag's reserved bit 7 is cleared: the reader already reads it as the text gives it

Session 2994. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs` (`Reserved`,
`reserved_bits`, `reserved_cleared`, `only_reserved_cleared`) and `crates/pdf-font/src/sfnt_conformance.rs`
(where the judge notes each point flag it finds bit 7 set in). The converter answers it through
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`. Amends
ADR 7679's bit 7 entry. Context: ADRs 7621, 7837, 7909. Clauses: ISO 19005-2 section 6.2.11.2; ISO
19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The OpenType specification 1.9.1's `glyf`
page, read online on 2026-12-16 and quoted inline below; the TrueType Reference Manual's `glyf` page
as ADR 7679 reads it.

## The question

`issue19182.pdf`'s two MingLiU programs set bit 7 of a simple glyph's point flags: object 23 in glyph
0, object 31 in 264 glyphs, every one an on-curve point (0x81, 0x93, 0x97). ADR 7679 refused them
because `read-fonts` "reads it as the cubic off-curve flag, so clearing it changes the glyph drawn".

## What the text says, and what the reader does

OpenType's simple glyph flags table gives bit 6 as `OVERLAP_SIMPLE` and bit 7 as "Reserved": "Bit 7
is reserved: set to zero." The page does not use the word "cubic". The Manual's `glyf` page reserves
bits 6 and 7. A point is on the curve by bit 0.

ADR 7679's premise does not hold for this tree. `read-fonts` 0.44 defines `SimpleGlyphFlags::CUBIC`,
but its point reader masks each flag to `ON_CURVE` unless the crate's `spec_next` feature is on, and
no crate here enables it (`cargo tree -e features -i read-fonts`). This round drew glyphs 0, 7637,
9141, 10619 and 13615 of object 31 through `skrifa` from the program and from a copy with the bit
cleared: the outlines were identical, with no cubic segment and no refusal. The four glyphs other
than 0 are the ones page 1 shows. So the reader already reads the flag as the text gives it, and
nothing in the viewer changes. A trial change that cleared the bit before drawing moved none of
`raster_golden`'s 974 lines.

## Decision

**The converter clears the bit.** The judge records each flag byte with bit 7 set in a glyph that
departs in nothing else (the repeat count after a flag with bit 3 set is not a flag, and is never
recorded). The restatement clears exactly those bits and proves `glyf` the source's byte for byte
apart from them (`only_reserved_cleared`). It then draws every glyph of both programs through
`as_read::sfnt_draws_alike`. If a later `read-fonts` gave the bit a meaning, that comparison would
refuse the program by `NotFollowed::DrawsOtherwise` rather than move a glyph.

## Consequences

`issue19182` converts at both parts of `as-if-printed` (the record states veraPDF's verdicts on the
outputs). `a_point_flags_reserved_bit_7_is_cleared` restates the conforming fixture.
`a_departure_inside_a_table_is_refused_by_name` now uses a repeat past the glyph's last point.
