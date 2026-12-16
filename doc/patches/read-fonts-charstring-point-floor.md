# read-fonts: every charstring point is kept only in whole units before the matrix

For the owner to decide whether to file at <https://github.com/googlefonts/fontations/issues>,
under `read-fonts` (and `skrifa`, which shares the sink). Nothing has been filed. The tree reads
around it (ADR 7837), so no `.patch` is carried: the change below is a suggestion.

## The issue

**Title:** read-fonts 0.44.0: `TransformSink` drops the fractional part of every Type 1 and CFF
point, even unscaled

**The sentence:** `TransformSink::transform` in `src/ps/cs.rs` (lines 1206–1248) multiplies a point
by 1/64 and shifts it right ten bits before applying the matrix and scale, so an unscaled draw
(`ppem` `None`) through `Type1Font::draw`, `CffFontRef::draw` or `skrifa`'s unhinted CFF outline
places every point at a whole unit, rounded toward negative infinity. A Type 2 charstring's
operand 255 is "a signed number with 16 bits of fraction" (Adobe Technical Note #5177, section
3.2), and a Type 1 charstring reaches fractions through `div` (Adobe Type 1 Font Format, sections
3.3 and 3.4), so `100 3 div 0 rlineto` should end at x = 33.333… and ends at 33. The comment above
the steps says they match FreeType; that is a compatibility reason, which an option could keep.

## Reproducer

Any CFF whose charstring states `255 0x0021 0x5555 0 rlineto` after a move to the origin:
`CffFontRef::draw(.., None, pen)` hands the pen (33, 0). The tree's test
`type1_to_cff_tests::a_divided_operand_is_carried_as_a_fraction`
(`crates/pdf-font/src/type1_to_cff_tests.rs`) builds such a program from a Type 1 `div` and asserts
33.33333 through the tree's reader. Across `doc/`, 79 embedded programs in 47 documents draw
differently with the fraction kept (ADR 7837's census).

## A suggested change

In the unscaled case, apply the matrix to the 16.16 point directly and add the translation in
units; in the scaled case keep FreeType's steps behind an option (or a hinting flag), since a
grid-fitted outline is where matching FreeType pixel for pixel matters.
