# 8797 — A TrueType glyph name the lists do not hold goes to `post` first

> **Amended by ADR 8886**: the cheaper reading named under Cost is built and tested; the cost is recovered (+3.2 % to −2.6 % against this ADR's tree).

Session 3075. Status: **accepted, built** (`pdf-font`'s `truetype.rs`, `named_glyph`). Audit 2331
finding N01; ADR 2540 (`encoding::is_listed`).

## The decision

ISO 32000-2 §9.6.5.4 maps a nonsymbolic TrueType font's glyph name "by consulting the Adobe Glyph
List and Adobe Glyph List for New Fonts", and sends a name that "cannot be mapped as specified" to
the font's `post` table. `named_glyph` asked `read_fonts::ps::agl::name_to_char`, which implements
the wider Adobe Glyph List Specification: the two lists *and* an algorithm that derives a character
from the `uniXXXX` and `uXXXX[XX]` shapes and from a name with a period. The function already argued
that the derivation is not a list entry, but applied the argument only to names containing a period,
so `uni0041` under `/Differences` reached the (3,1) subtable's U+0041 ahead of the glyph `post` names
`uni0041`.

One reading for every name: a name is a row of the lists exactly when `encoding::is_listed` says so
(it sets the derived shapes and every non-alphanumeric name aside, ADR 2540). A listed name takes the
character route first; every other name goes to `post`, then to a CFF charset, and only then to the
derivation, which is kept last as the recovery it is — a font with no `post` entry for `uni0041`
states nothing better than U+0041.

## Proof

`truetype_encoding_tests::a_derived_glyph_name_reaches_the_post_table_before_its_derived_character`:
(3,1) maps U+0041 to glyph 5, `post` names glyph 7 `uni0041`; `uni0041` answers 7 (5 before the
change, which the test failed on), `A` answers 5, and `u0041`, which `post` does not name, still
answers 5 by the derivation. The period case's test (`issue215.pdf`'s shape) passes unchanged.

## Cost

Callgrind over `interpret`, three runs an arm, alternating, `main` against this change: ISO 32000-2
pages 101 to 110, three interpretations each, median 916.8 M to 945.7 M instructions (+3.2 %), of
which 26.7 M of the 29.1 M is `named_glyph` over its 24 852 calls — the `is_listed` lookup, about 790
instructions a name, in front of the `name_to_char` lookup the listed route already paid. A TrueType
file with a `/Differences` array, `bug1873345.pdf`'s page, 40.618 M to 40.633 M (+0.035 %). The cost
is once per glyph name at font load, and the output of both arms is the same for every page compared.
A cheaper reading of the same rule exists: an alphanumeric name that is not one of the two derived
shapes can only be answered by the list, so `name_to_char` could stand in for the membership test and
the second lookup go. It is left as a follow-up because it replaces the one reading ADR 2540 states
with an equivalence that is argued here and not yet tested.
