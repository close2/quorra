# 7837 — A charstring point is drawn as the program states it

Session 2954. Status: **accepted**, in `crates/pdf-font/src/charstring_points.rs`, `cff.rs`,
`type1.rs` and `loading/drawing.rs`.
Context: ADR 7813 (a Type 1 matrix read once in the tree), whose record left this as found;
ISO 32000-2 §9.2.4 and §9.6.2.1 NOTE 1; `doc/patches/read-fonts-charstring-point-floor.md`.

## Context

`read-fonts` 0.44.0 draws a Type 1 or CFF glyph through `TransformSink` (`src/ps/cs.rs`,
1206–1248). Its first two steps multiply each point by 1/64 and shift the result right ten bits,
which keeps the point in whole charstring units, rounded toward negative infinity; only then does it
apply the matrix and any scale. The evaluator has already composed `flex` and `seac`, so the
rounding is the last thing to touch a point. The same sink is on every route the tree drew these
programs by: `Type1Font::draw` (`src/ps/type1.rs` 303–313), `CffFontRef::draw`
(`src/ps/cff/font.rs` 377–390) and `skrifa`'s unhinted OpenType CFF outline
(`skrifa-0.47.0/src/outline/cff/mod.rs` 270–298). The tree draws all three unhinted.

## The reading

§9.2.4: "All path coordinates and metrics shall be interpreted in glyph space." §9.6.2.1 NOTE 1
leaves the program's own format to its specification, and both formats state fractional points. The
Adobe Type 1 Font Format, section 3.4: "The charstring encoding allows only integers as numeric
constants; however, non-integer values can be created as a result of arithmetic operations and
passed to the commands", with section 3.3's example "145 10 div". Adobe Technical Note #5177,
section 3.2, operand 255: "This number is interpreted as a Fixed; that is, a signed number with 16
bits of fraction." Nothing in either format, or in §9.2.4, rounds a point between the charstring
and the text matrix. The floor is FreeType's (the sink's comment says it exists "to exactly match
FreeType's application of scaling factors"); agreement with it is evidence about FreeType.

## The measurement

`cargo run --release -p pdf-font --example fractional_point_census -- doc` draws every glyph of
every embedded Type 1, bare CFF and OpenType CFF program under `doc/` twice, through the
dependency's drawing and through the tree's, and compares them point by point. A program is read
by what its bytes are, as the tree reads it: the first version keyed on `/Subtype` and missed two
OpenType fonts filed as `/CIDFontType0C`, which the raster gate then named. Over 4 469 files and
1 916 programs, 79 programs in 47 documents draw differently (49 bare CFF, 28 Type 1, 2 OpenType
CFF). In every one a point moves by under one of the program's units, so by under 0.001 em: 0.025 px at
12 pt and 150 dpi, 0.3 px for a 72 pt heading at 300 dpi. The largest per em is a Type 1 program
at 250 units per em (`bug1539074.1.pdf`), 0.004 em. Four CFF programs also change how many
points a glyph visits: a segment whose ends the floor had made one point is kept. Five
(`text_clip_cff_cid.pdf`'s and the redacted layout sample's four) move by at most 1/128 unit: their
`FontMatrix` scales, and the dependency keeps the scaled point only in 26.6 fixed point, which no
format states either.

## Decision

The tree evaluates the charstring through the dependency as before and replaces only the sink:
`charstring_points::StatedPoints` carries each point through the dependency's own `Transform`
(matrix and scale, as `font.transform(..)` returns them) in `f64`, step for step as
`TransformSink` does, without steps 1 and 2. The dependency's `NopFilterSink` stays in front of the
pen, so nothing else about the outline changes. Three routes take it: `type1::Program::draw` (with
ADR 7813's composed matrix after it), `cff::draw` and `cff::draw_unless_defect` (through
`cff::draw_stated`), and an OpenType font's `CFF ` table in `LoadedFont::build_outline`, now read by
`cff::draw_opentype` at the face's `head` units per em instead of `skrifa`'s outline. The shipped
faces' metrics (`shipped_program.rs`) read through `draw_stated` too.

Not chosen: a fork or `[patch]` of `read-fonts` (the tree depends on no patched dependency, ADR
7813's argument); rounding to nearest (still not what the program states).

## Consequences

- A page's glyph moves by under one unit per point where its program states fractions; raster
  goldens for such pages are regenerated only with that explanation.
- The proofs that compare an outline before and after a rewrite (`restate`, `stretch*`, `as_read`)
  read both sides through one reader each and are unchanged; the converter's bare-CFF proofs read
  through `cff::draw`, so they now compare stated points.
- The `doc/patches/` record suggests the change upstream; nothing is filed (the owner's call). The
  day the dependency keeps the fraction, `StatedPoints` and `TransformSink` agree and this route can
  go.
