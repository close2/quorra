# 8077 — A glyph without contours may end at its header

Session 2984. Status: **accepted and built** in `crates/pdf-font/src/sfnt_conformance.rs` (`glyph`,
`GLYPH_HEADER`). Context: ADRs 7429, 7679, 7909, 8045. Corrects the judge's reading that ADR 7909 and round
2980's census recorded as "glyph 0 past its `loca` range". Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4
section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `glyf` and `loca` pages of the TrueType Reference Manual's
chapter 6 and of the OpenType specification 1.9.1, read online on 2026-12-16 and paraphrased
(`doc/third-party-data.md`, ADR 7429).

## The question

Four files stop `fonts/sfnt-programs-follow-their-format` on "glyph 0 runs past the range `loca` gives it":
`bug1175962`, `issue8424`, `issue13211` (pdf.js) and `499039` (govdocs1's error set). In every one of the
seven programs concerned glyph 0 is ten bytes, all zero: `numberOfContours` 0 and a bounding box of zeros,
`loca` giving it exactly those ten. The judge read on for `instructionLength`, found it past the range and
named the glyph cut. Restating it would mean writing a glyph description (round 2980's note).

## What the texts say

- OpenType's `glyf` page, under the simple glyph description: a glyph with zero contours needs no glyph data
  beyond the header; it may carry more (instructions working on phantom points), but none is required.
- The Manual's `glyf` page, under the glyph data: a glyph with zero contours need not have any glyph data.
- Both begin every description with the ten-byte header; neither asks a field after it of a glyph with no
  contours. OpenType's `loca` page has a glyph without an outline be better stated with no range at all (a
  *should*, which this judge does not hold a program to, ADR 7429); the Manual's has glyph 0 carry an outline,
  which OpenType's does not, and a rule one text states and the other does not is not judged.

So the four programs do not depart: the judge did. It is the judge's reading that changes, under its own
principle that a value either text admits is admitted.

## Decision

A description whose `numberOfContours` is 0 and whose range is the header alone is whole. A range shorter
than the header, or one that goes on past it, is read as before: what follows the header is read whole, so a
glyph stating instructions it does not hold is cut (`a_glyph_without_contours_may_end_at_its_header`).

## Consequences

No byte is restated: each program's tables are written as the source's, under the directory ADR 7557 lays out
again where it departs. All four files convert at both parts of `as-if-printed`; veraPDF passes the eight
outputs. Every page of the three pdf.js files renders byte for byte as its source's (poppler, every part);
`499039`'s pages differ where it draws its unembedded `TimesNewRomanPSMT` and `ArialMT`, which the conversion
embeds as shipped faces, and every glyph-0 program's tables are the source's byte for byte. The validator
reads the same judge, so these programs leave its row too.
