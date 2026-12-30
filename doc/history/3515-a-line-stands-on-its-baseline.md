# 3515 — A line stands on its baseline

2026-12-30, `pdf-viewer-lane3`, branch `round-3515`, on `1eeceb0ae`. The merge gate was red on one figure: a screen reader was told 452 lines fewer.

- **The cause**, by A and B on one build with round 3506's font reach in and out and nothing else: ADR 11362 and nothing beside it. Nine documents moved.
- **What the new lines were.** In eight documents lines came together that a person sees as one: a name in italics or another font, a year, a contents entry with
  its number. In `icc_1_2001-12.pdf` seven lines came apart that are one: an arrow from another font, `XYZ` with its small `WPsrc`, a space of another size.
- **Why both.** The rule that says what one line is asked for the same baseline and measured the foot of the glyph's box, which is as far down as the font reaches.
- **The mend** ([ADR 11418](../adr/11418-a-line-stands-on-its-baseline-and-its-marks-beside-it.md)). The text layer states each code's baseline and the rule compares that. The baseline alone broke lines with
  indices that the foot had held by chance, so a smaller mark raised or lowered beside a word is now in its line.
- **What it does.** 32 documents of the census move, and every kind of change was looked at. No line of words is broken that was whole. A formula of
  `IOGP-373-07-02-2026-07-v74.pdf` was a line for each sign and is one line. A replacement text whose glyphs were cut into lines was spoken once for each piece:
  twelve such repeats are gone, which is what the characters' floors fell by.
- **The floors** follow, with ADR 11418 beside them. The selection and the extracted text do not read this rule: their walks hold as they were.

**Left.** A mark straight after another at another height (an index, then a prime) begins a line; so does a shift in one size, which cuts the LaTeX logotype. The
reading direction of right-to-left runs (`on_one_line`) still measures the foot. The start's counted walk was not run: the text layer's entry did not grow, and
each glyph writes one number more.

**Gates.** On `1eeceb0ae` with this round's changes: format, clippy of `pdf-model` and `viewer-core` with warnings as errors, rustdoc and the Windows lint, exit 0 each; the
tests of both crates 5458 passed. The walks over the census of the accessibility tree, the selection and the text extraction, exit 0 each, all lines of the first at slack 0.
Conformance without its `records` binary, 609 passed, after the stages of three walks were read again; `records` alone after this paragraph, exit 0.
