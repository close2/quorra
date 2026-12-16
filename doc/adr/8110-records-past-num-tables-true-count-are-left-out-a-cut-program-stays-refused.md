# 8110 — Records past `numTables`' true count are left out; a cut program stays refused

Session 2988. Status: **accepted and built** in `crates/pdf-font/src/sfnt_followed.rs`
(`records_held`, `past_held`, `tables_held`, `Sites::held`, `NotFollowed::RecordsDraw`), answered at the
converter by `crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite
`sfnt-font-format-followed`. Context: ADRs 7557, 7679, 7837, 7909, 8078. Clauses: ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The OpenType specification 1.9.1's
font file chapter, read online on 2026-12-16 and quoted inline below.

## The question

Two corpus files stop on "a table past the program's end" (ADR 7679's refusal). Restate, or refuse
by name?

- `issue8480.pdf`, object 13: an OpenType (`OTTO`) program whose `numTables` says 8 over seven
  tables. The eighth "record" sits at byte 124, where the `CFF ` table begins: its tag is the CFF
  header's bytes 0x01 0x00 0x04 0x02, its offset and length the next eight bytes of the table, so its
  range lies some two gigabytes past the program's 30 636 bytes. Every other departure the judge
  finds is one the directory's restatement already writes.
- `435321.pdf`, object 104: a `/FontFile2` whose Flate stream decodes only in part, 3 373 bytes of the
  10 276 its directory and `/Length1` describe. Every table, `head`, `glyf` and `loca` among them,
  lies past the cut; the judge names the first, `DSIG`.

## What the texts say

- The directory's `tableRecords` is "Table records array—one for each top-level table in the font",
  and "The table directory ends with the tableRecords array."
- A tag: "Each byte within the array must have a value in the range 0x20 to 0x7E."

## Decision

**`issue8480`: the records past the true count are left out.** Where every record from some index
to `numTables` names bytes past the program's end, holds a tag byte outside 0x20 to 0x7E, and stands
inside a table a record before it names, each is that table's bytes, not a record: no top-level table
it could be one for exists, and no tag names it. The directory is laid out again from the records
before them, every table's bytes copied (`same_tables` over those records), every glyph drawn alike
through this tree's reader (`sfnt_draws_alike`, ADRs 7837 and 7909: no figure moves silently), and the
program judged again. A record past the end under a tag, or one standing outside every table, is a
table the program names and does not hold, and stays refused by name
(`a_table_past_the_end_is_refused_by_name`).

**`435321`: refused, by the table it names.** What the stream holds is the front of a program: no
glyph can be drawn from it, and a restatement would have to choose every table. The converter's own
partial-decode remedy already names the stream; the photograph route answers its pages under
`as-if-printed`, and the other profiles refuse, as they should.

## Consequences

`a_record_past_num_tables_true_count_inside_a_table_is_left_out` builds the conforming program with
`numTables` one past its records and has it restated to that program.
