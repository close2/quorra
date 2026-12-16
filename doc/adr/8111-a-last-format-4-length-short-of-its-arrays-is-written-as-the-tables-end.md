# 8111 — A last format 4 `length` short of its own arrays is written as the table's end

Session 2988. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs` (`lengths_cut`,
`NotFollowed::CmapLengthDraws`), answered at the converter by
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`. Amends
ADR 7886 for the other direction. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2;
ISO 32000-2 §9.9 (Table 124); the `cmap` pages of the TrueType Reference Manual's chapter 6 and of the
OpenType specification, as ADR 7886 reads them.

## The question

With its phantom record left out (ADR 8110), `issue8480.pdf` stops on its second program, object 18
(`Courier New`, `/FontFile2`): the `cmap` table's one subtable, (3, 1) format 4, is the table's last
and states `length` 74, while its `segCountX2` of 16 sizes the fixed fields and four arrays at 80
bytes, which end exactly at the table's end.

## What the texts say

Both `cmap` pages give `length` as the subtable's length in bytes and lay out format 4 as fixed fields
and four arrays of `segCountX2 / 2` entries each, so a subtable states its extent twice. ADR 7886 took
the case where `length` runs past the table, the arrays inside it: the bytes past the table are not
the subtable's. Here `length` stops inside the arrays, which the table holds whole.

## Decision

**Written as the table's end, as ADR 7886 writes it**, under the same conditions: the subtable is the
last any encoding record names, its arrays lie inside the table, and every code of its 16 bits is
asked of it through `read-fonts` before and after (`first_code_cut_otherwise`): `read-fonts` reads the
arrays from the table, not from the field, so no glyph moves, and a subtable that reads another glyph
for any code is refused by `NotFollowed::CmapLengthDraws`. A subtable with another after it, or
whose arrays run past the table, stays refused by name. Nothing is chosen: the length written is the
one the subtable's own arrays and the table's record state.

## Consequences

`a_last_format_4_length_short_of_its_arrays_is_written_as_the_tables_end` has a subtable two bytes
short of its arrays restated to the conforming program.
