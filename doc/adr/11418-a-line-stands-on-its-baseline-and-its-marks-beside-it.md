# 11418 — A line stands on its baseline, and its marks stand beside it

Status: accepted, 2026-12-30. Session 3515. Code: `continues` in `crates/viewer-core/src/select.rs`, `Placed::baseline` in `crates/pdf-model/src/content/report.rs`. Changes the measure
of ADR 9764, whose order and directions stand.

## The fault

A screen reader moves by lines, and `continues` says which glyphs make one. It asked for the same baseline and measured the foot of the glyph's box, and the foot is as far under the
baseline as the font reaches. Two fonts reach differently and one font at two sizes does as well, so a word in italics, a name in another font or a smaller word broke the line it
stood in. When ADR 11362 gave fonts without a descriptor their true reach, their feet moved: most lines that mix such a font with another came together, and some that had met by
chance came apart.

The foot had also held some lowered marks in their lines, where a mark was lowered by about as much as its smaller font reaches less. Raised ones were almost always lines of
their own, so a formula was a line for every sign of it.

## What the standard gives

No clause says what a line of a page is. §14.8.2.5 orders the content of an element and leaves its lines alone. What the standard places is each glyph's origin: §9.2.4 puts it on the
baseline, §9.4.4's matrix carries it to the page, and §9.3.7's rise is what moves a mark off it. Table 120's `/Ascent` and `/Descent` say how far a font reaches and nothing about where a
glyph stands.

## Decision

1. The text layer states the baseline of each code, as the share of its box's height that stands under it. The share survives every matrix, and the entry grows by nothing: it
   fills a gap the entry already had.
2. Two glyphs are on one line when their baselines are within a twentieth of the height, as before.
3. Or when one of the two is a mark beside the other: set smaller, at most nine tenths of the larger box; no further off the baseline than half the larger box; and not over or
   under it. Half is the measure of the readback's own line break (ADR 9482).

What the third point needs is a choice, and so is its nine tenths. Two words of one size on two baselines stay two lines.

## What it does to the lines a screen reader is told

Held against the lines before ADR 11362, document by document over the census's population, no line of words is broken that was whole, and the text
is the same but for twelve replacements that were spoken once more than they stand: §14.9.4's `/ActualText` stands for all the codes under it, and it was said again for every line those
codes were cut into. In
`PDF32000_2008.pdf` some formulas are cut at another place and into fewer pieces: their producer drew the brackets after what stands between them, so a caret in the order they
were drawn has to go back for them. What comes together is
words in another font, formulas with their indices and exponents, footnote numbers, and the spaces a producer sets in another size. The result no longer rests on how far a font
is said to reach, but for the gap between two glyphs.

## Not chosen

*Lowering the floor and leaving the rule.* The one document that lost whole lines lost them to the foot, and the documents that gained kept other lines broken for the same reason.

*The baseline alone.* It breaks lines with lowered marks that the foot had held by chance, thousands of them in one standard full of indices.

*Comparing with the largest glyph of the line rather than the last one.* An exponent straight after an index, as in `y` with an index and a prime,
would stay in the line; it begins a new one, as it did. It needs the line to carry a state of its own.
