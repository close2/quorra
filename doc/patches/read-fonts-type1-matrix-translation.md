# read-fonts: a Type 1 `/FontMatrix`'s translation is kept only in whole units

For the owner to decide whether to file at <https://github.com/googlefonts/fontations/issues>,
under `read-fonts`. Nothing has been filed. The tree reads around it (ADR 7813), so no `.patch`
is carried: the change below is a suggestion, not a fix this repository depends on.

## The issue

**Title:** read-fonts 0.44.0: `Type1Font` drops the fractional part of a `FontMatrix` translation

**The sentence:** `read_font_matrix` in `src/ps/type1.rs` (lines 1050–1053) divides the matrix by
its vertical scale and then replaces the fifth and sixth elements by `Fixed::from_bits(offset.to_bits()
>> 16)`, so a translation is kept in whole font units, rounded toward negative infinity, and stored
as that many 16.16 steps; the Adobe Type 1 Font Format's `FontMatrix` is six real numbers, and
ISO 32000-2 §9.2.4 carries a glyph through the whole matrix, so `[0.001 0 0 0.001 0.0505 -0.0203]`
should move every point by (50.5, −20.3) font units and moves it by (50, −21), and
`[0.001 0 0 0.001 0.0004 0]` reads as the identity. The comment above the shift ("offsets must be
expressed in integer font units") is the reading FreeType's Type 1 loader makes; that agreement is
evidence about FreeType, not about the format.

A second, related observation: `TransformSink::transform` (`src/ps/cs.rs`, 1206–1248) applies a
non-identity matrix to points already in whole units and keeps the result in whole units, so a
skewed or scaled-apart matrix (`[0.0005 0 0.00021 0.001 0 0]`) draws each point rounded to a unit.
That sink is shared with the CFF path and mirrors FreeType step by step, so it is reported as an
observation rather than as part of the defect.

## Reproducer

Any Type 1 program whose cleartext states `/FontMatrix [0.001 0 0 0.001 0.0505 -0.0203] readonly def`.
`Type1Font::new(&data)?.matrix()` returns `dx` and `dy` with raw bits 50 and −21. The tree's test
`type1::matrix::tests::the_dependency_keeps_a_translation_only_in_whole_units`
(`crates/pdf-font/src/type1_matrix.rs`) builds such a program and asserts exactly that; it fails
the day the dependency keeps the fraction, which is the signal to narrow ADR 7813's route.

## A suggested change

Keep the translation in 16.16 and carry it in the units the sink adds it in: in `read_font_matrix`,
leave `components[4]` and `components[5]` as divided; in `TransformSink::transform`, add the
translation after converting the transformed point back to 16.16 rather than before. That changes
nothing for a matrix with no translation, which is nearly every program.
