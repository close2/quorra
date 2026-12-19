# 8886 — A TrueType glyph name's list row and its character are one lookup

Session 3086. Status: **accepted, built** (`pdf-font`'s `encoding.rs`, `listed_character`; `truetype.rs`, `named_glyph`).
Amends ADR 2540 (for §9.6.5.4's (3, 1) route only) and ADR 8797 (its Cost). Audit 2331 finding N01.

## The decision

ADR 8797 sends a nonsymbolic TrueType font's glyph name to the (3, 1) subtable only when it is a row of the
Adobe Glyph List (`encoding::is_listed`, ADR 2540), and asked `name_to_char` for the character afterwards:
two lookups where one answers both. `encoding::listed_character` answers the character for a name of a row's
shape — letters and digits, neither derived form — and `None` otherwise. For such a name `name_to_char` has
nothing to strip (no period) or derive (neither `uniXXXX` nor `uXXXX[XX]`), so its answer is the single-character
table's, and a name it answers is a row. The one difference from `is_listed` is the list's 81 rows of several
characters, which `listed_character` does not answer: such a name took the listed route before and reached no
glyph there (a subtable is keyed by one character, and no Mac OS Roman name is one of them), then `post`, then the
charset; now it goes to `post` and the charset first and the derivation, which answers nothing for it, last. The
glyph chosen is the same for every name.

`is_listed` stays the reading of ISO 19005's question (ADR 2540 section 1): `stated.rs`, `shown.rs` and
`shipped_program.rs` ask it, and they ask about membership, rows of several characters included.

## Proof

`encoding::tests::listed_character_answers_every_single_character_row_is_listed_holds_and_no_other_name` sweeps
every name of the four base encodings, the 391 CFF standard strings, Mac OS Roman's additions and the derived,
ligature and variant shapes: a name answered is listed, with `name_to_char`'s character, and a listed name not
answered has several characters (`dalethatafpatah`). ADR 8797's test and the period case pass unchanged.
`raster_golden` held its rows (the one row that moved is A2564's, ADR 8713).

## Cost

Callgrind over `interpret`, five runs an arm, alternating, `main` (`64cca30cf`) against this change: ISO 32000-2
pages 101 to 110, three interpretations each, median 947.5 M to 922.8 M instructions (−2.6 %); `named_glyph`
46.9 M to 22.6 M inclusive over its 24 852 calls (about 1 890 to 910 a name). `bug1873345.pdf`'s TrueType page
with `/Differences` 40.224 M to 40.230 M (+0.02 %, three runs an arm). The digest of each interpretation is the
same in both arms on every page compared.
