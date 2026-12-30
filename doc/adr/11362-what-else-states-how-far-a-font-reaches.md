# 11362 — What else states how far a font reaches, where no descriptor does

Status: accepted, 2026-12-30. Session 3506. Replaces the em box of ADR 0216 for every font but a Type 3 one. Code: `unstated_extent` in `crates/pdf-font/src/metrics.rs`,
`StandardFont::reach` in `crates/pdf-font/src/standard_metrics.rs`.

## The fault

A highlight, an underline, the box of a selection and what a redaction compares a region with are all as tall as the font's `/Ascent` and `/Descent`. Where a font states no
descriptor, the box was one em above the baseline and nothing below it. So a mark over words in one of the fourteen standard fonts ended at the baseline: the tails of `g` and
`p` stood out of it, and an underline ran through the letters' feet.

## What the standard gives

§9.6.2.2 lets one of the fourteen go without a descriptor because a reader has its metrics. Table 120 says what the two numbers are: the greatest height and the greatest
depth of the glyphs, accents left out of the height. Table 120 also has `/FontBBox` enclose every glyph. Nothing in it says what a reader does without all of these.

## Decision

A pair the descriptor states and that can be a measurement is used, as before. Where there is none, the reach is asked for in this order, and each answer passes the band a
stated pair has to pass:

1. the `hhea` ascender and descender of an embedded sfnt program, the pair the PDF/A converter writes into a descriptor that lacks it (ADR 6573);
2. the published metrics of one of the fourteen, by its name: the tops of its letters without accents and the bottoms of all of them, from Adobe's own character boxes;
3. the descriptor's `/FontBBox`, whose upper edge has the accents in it;
4. the `FontBBox` of an embedded Compact Font Format program;
5. for another simple font the metrics of the standard font it resembles, which its advances come from too (ADR 2898); for a CIDFont the cell of Table 115's default
   `/DW2`, 880 above the baseline and 120 below.

The order past the second is this program's choice. A selection, a mark and a redaction read one number, so they agree.

A font that stands in for one the file does not embed is not asked how far it reaches: the box would then depend on the machine.

## What it changes and what not

No mark of a page moves: the pair places nothing. What is laid over text does, and so does the look of a highlight or an underline *added* over such a font. The lines of an
XFA form keep the em box, 1 above the baseline and 0 below, because there the number sets lines and the form's own rules are written against it (`LoadedFont::stated_extent`).
A Type 3 font has Table 110's box, as before.

## Not chosen

*Measuring the outlines of the embedded program.* It reads every glyph of the font for a box, and one ornament decides it.
*`/FontBBox` first.* For the fourteen it is much taller than any letter, and two lines of marked text would overlap.
