# 7662 — A Type 1 font matrix with no vertical scale is drawn as stated

Session 2932. Status: **accepted**.
Context: review 2345 (T03, T06, T11); ISO 32000-2 §9.2.4, §9.6.2.1; ADR 2180; `crates/pdf-font/src/type1_matrix.rs`.

## Context

A Type 1 program whose `/FontMatrix` has a zero fourth element — a quarter turn,
`[0 0.001 -0.001 0 0 0]` — was refused whole, and the page drew a substitute. `read-fonts`
normalises a Type 1 matrix by that element and returns nothing where it is zero; its CFF reader
normalises the same matrix by the second element instead.

## The reading

§9.6.2.1 NOTE 1 leaves the program's format to the Adobe Type 1 Font Format. That document makes
the `/FontMatrix` the transformation from character space, and it names no element that must be
non-zero (paraphrased: the document is not under `doc/`, review 2345's T11, so nothing is quoted).
The tree already reads the matrix that way: outlines are carried through it, and a width is the
vector (`wx`, 0) carried through it (ADR 2685). A matrix with a zero fourth element and an inverse
is an ordinary transformation, so the program is legitimate and is drawn as stated.

## Decision

1. **Composed around a plain read.** Where `read-fonts` refuses a program, the tree reads the
   cleartext `/FontMatrix` itself (a PFB first segment, or a PFA's bytes up to `eexec`, skipping
   comment lines). If the fourth element is zero and the matrix has an inverse, the program is read
   again with the array restated as `[s 0 0 s 0 0]`, `s` the second element's magnitude as written.
   Every point is then carried through the stated matrix over `s`. The units per em reported is
   `1 / s`, so a caller's division gives the whole stated matrix, as an ordinary normalisation does.
2. **A matrix with no inverse is refused by name**, `Type1Error::SingularMatrix`. It collapses every
   glyph onto a line or a point, neither of the dependency's readers reads one, and with the format
   not under `doc/` the choice cannot be argued from a quotation. It is a choice, and T11's
   documents landing in `doc/md/` reopens it.
3. **The CID-keyed CFF writer refuses a composed program** (`Program::has_default_matrix`): the CFF
   it writes states no `FontMatrix`, so it would draw the glyphs unturned.

## Consequences

Ordinary programs take the path they took; only a program `read-fonts` refuses is read twice. The
fix belongs upstream too (normalise by the second element when the fourth is zero, as the CFF
reader does); this composition is then deleted. T06 (the rounded units per em) is not changed here.
A near-singular matrix that FreeType's heuristic rejects (`transform::is_degenerate`) with a non-zero
fourth element is still refused as `Malformed`.
