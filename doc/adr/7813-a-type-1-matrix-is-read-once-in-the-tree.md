# 7813 — A Type 1 matrix is read once, in the tree

Session 2951. Status: **accepted**, in `crates/pdf-font/src/type1_matrix.rs` and `type1.rs`.
Context: review 2345 (group G2-type1-matrix, "one matrix reading in the tree"); ISO 32000-2
§9.2.4 and §9.6.2.1 NOTE 1; ADRs 7662 (the restated plain scale) and 7710 (the fractional scale);
`doc/patches/read-fonts-type1-matrix-translation.md`.

## Context

`read-fonts` 0.44.0 reads a Type 1 `/FontMatrix` in `read_font_matrix` (`src/ps/type1.rs`,
lines 1015–1062): it divides the six elements by the magnitude of the fourth, then shifts the
fifth and sixth right by sixteen bits, so the translation is kept in whole charstring units,
rounded toward negative infinity. `[0.001 0 0 0.001 0.0505 -0.0203]` becomes a shift of
(50, −21) units where the program states (50.5, −20.3), and `[0.001 0 0 0.001 0.0004 0]` becomes
the identity. Its `TransformSink` (`src/ps/cs.rs`, 1206–1248) also keeps a point carried through
a matrix other than the identity only in whole units. Three consumers in the tree took the
dependency's matrix: `Program::draw` (every Type 1 outline a page shows), `horizontal_scale` (the
width the converter compares and restates) and `has_default_matrix` (whether the CFF writer may
write the program under the default matrix). A program whose translation rounded to zero was
therefore written as a CFF with no `FontMatrix`, every glyph moved.

## The reading

§9.2.4 carries a glyph's description from glyph space to text space by the font's matrix, and
§9.6.2.1 NOTE 1 leaves an original-format program to the Adobe Type 1 Font Format, whose
`FontMatrix` is a PostScript transformation of six real numbers. Nothing in either text bounds the
translation to whole units. A width is a vector (`wx`, 0), and a vector takes no translation.

## Decision

The tree reads the matrix, all six elements as the cleartext writes them, before the dependency
does (`type1_matrix::recompose`). A plain scale `[s 0 0 s 0 0]`, `s` positive — the one matrix the
dependency reads with nothing lost — is handed to it as written. Any other matrix with an inverse
is restated as that plain scale, ADR 7662's route generalised, and the outline is carried through
the stated matrix over `s` in `f32` by `ComposedPen`. A matrix with no inverse is refused by name
before the dependency reads anything. Where the cleartext states no matrix this file reads, or
where the dependency then reads another `/FontMatrix` than the array restated, the dependency's
reading stands, since it is then the only reading there is; each is a `// not a repair:` line.

**Why not a patch to the dependency.** The tree already owns the restated-scale route, so the
change here is one condition, while a patch would carry a fork of `read-fonts` until a release
takes it, and the point rounding in `TransformSink` mirrors FreeType deliberately and is shared
with the CFF path, so a patch that changed it would move every CFF outline too. The defect is
recorded for the owner to file in `doc/patches/` as text with a suggested change; no `.patch`
is carried, because nothing in the tree depends on one.

## Consequences

Six tests in `type1_matrix.rs`: the dependency's whole-unit translation shown on its own reader;
the fractional shift drawn as stated at 1000 and at 2000 units per em; the same glyph through
`LoadedFont`'s outline in ems; 0.4 units not taken for the default matrix and refused by the CFF
writer; a translation that does not move a width. Four fail with translated plain scales left to
the dependency; the width test passes either way, since the dependency's first element was right.
Twenty tracked first pages move in `raster_golden.tsv`, every one through a matrix the
dependency kept only in whole units after carrying a point through it: eighteen embed a slanted
face stating `[0.001 0 0.000167 0.001 0 0]` (`tracemonkey.pdf` and its family, `issue7014.pdf`,
`issue7180.pdf` and others), whose `x + 0.167 y` now keeps its fraction, and `bug1539074.pdf`
and its copy state `[0.0005 0 0 0.001 0 0]`, whose half units are now kept. A program stating
any matrix but the plain scale now pays one copy of its bytes at parse, as ADR 7662's quarter
turn already did. Not changed: the same sink rounds every charstring point down to
a whole unit before any matrix, the plain scale's included (a Type 1 operand is an integer, so a
fraction reaches a point chiefly through `div`); that is the interpreter's, shared with the CFF
path, and left as found. Reopened when `read-fonts` keeps a
translation's fraction and draws through a matrix without rounding: then only the zero fourth
element needs the route.
