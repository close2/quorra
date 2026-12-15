# 7710 — A Type 1 matrix keeps its fractional scale

Session 2938. Status: **accepted**, in `crates/pdf-font/src/type1.rs` and `type1_matrix.rs`.
Context: review 2345 (T06); ISO 32000-2 §9.6.2.1 NOTE 1; ADR 2180 (the CFF half, whose "found, not
fixed" this closes); ADR 7662 (the matrix route).

## Context

`Program::units_per_em` came from `read-fonts`' `upem()`, an integer: the dependency reads the
`/FontMatrix`'s fourth element `d` as `1000 d` in 16.16 fixed point, divides 1000 by it, and
rounds. A matrix of `0.0015` states 666⅔ units per em, and the integer is 667, so every outline
and every advance divided by it came out a twentieth of a percent small. ADR 7662's route reads a
matrix with a zero fourth element again at `[s 0 0 s 0 0]`, and the dependency rounds `1 / s` the
same way.

## The reading

§9.6.2.1 NOTE 1 leaves the program's format to the Adobe Type 1 Font Format, which bounds no
element of the matrix (paraphrased: the document is not under `doc/`, review 2345's T11). A
fractional reciprocal is therefore as legitimate as a rounded one, and the outline the dependency
draws is in charstring units, which reach an em only through the matrix's own `d`.

## Decision

The cleartext's `/FontMatrix` is read once at parse (`type1_matrix::stated_scale`): the magnitude
of the fourth element, or of the second where ADR 7662's route read the program at the plain
scale. `units_per_em` returns `1 / s`, narrowed once to `f32`, **wherever the dependency's integer is
that value rounded**: within a half, plus the fixed point's error `(1/s)²·2⁻¹⁷/1000`, which the
check allows twice over. Further apart, the two read different arrays, and the dependency's
integer stands. `has_default_matrix` asks the same value for exactly 1000, so a matrix of
`0.0010004`, rounded to 1000 by the dependency, is no longer written as a CFF under the default
matrix. The CFF reader already reads its scale this way (ADR 2180), so the converter's proof that
the two agree compares like with like.

## Consequences

Four tests in `type1_matrix.rs`, none of which passes without the change: 0.0015 drawn at 666⅔
units per em, the same scale through ADR 7662's quarter turn, a 500-unit advance at three
quarters of an em, and 0.0010004 not taken for the default. Two tracked first pages move in
`raster_golden.tsv`, `issue10640.pdf` and `issue7769.pdf`: their embedded Type 1 programs state
`0.000488281` and `0.00048828`, a producer's rounding of 1/2048, so they are now drawn at the
2048.0008 and 2048.0013 units per em the programs state rather than at 2048. Left upstream: `read-fonts` truncates
the matrix's translation to whole units after its normalisation.
