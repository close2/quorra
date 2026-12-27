# 10533 — A header stating a generation no object has defines no object

Status: accepted. Session 3397. Finding 3223-T21. Clauses: ISO 32000-2 §7.3.10, §7.5.4, §7.5.7.

## Context

`7 70000 obj` was read as object 7 at generation 0. A reference with such a generation is null by §7.3.10, so the two readings of one number
disagreed, and in a rebuilt file the later of two copies won although nothing could name it.

## Decision

1. §7.5.4 puts the last generation at 65,535. A header that states one past it, or below zero, is stepped over: what stands
   under it is not an object any reference names, and a reference that finds it by a table's offset is null.
2. A rebuilt table keeps an earlier copy of the number. The passed-over object's stream is still stepped over whole, so nothing inside
   it is taken for a header.
3. **An object stream is excepted.** Table 18's type 2 entry names it by its number and has no place for a generation, so
   it is read whatever its header says.
4. The repair is recorded as before.

## Not chosen

*The generation's low 16 bits, or 65,535.* Both make up a number that the file does not state.

## Consequences

The pdf.js file `poppler-85140-0.pdf` states two such headers. It reaches no page, before this and after, and the walks hold it so.

Tests: `an_object_under_a_generation_no_object_has_is_not_generation_zero_s`, `a_rebuilt_table_passes_over_a_header_that_defines_no_object`.
