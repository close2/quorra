# 10530 — One writer of cross-reference streams, and an offset past four gibibytes

Status: accepted. Session 3397. Findings 3251-L05, 2363-W06. Clauses: ISO 32000-2 §7.5.4, §7.5.8.2, §7.5.8.3, §C.4, Annex F (F.4.1).

## Context

Three writers laid out §7.5.8's records, each with its own idea of a field's width, and each cut an offset past 32 bits to its low half:
a file past 4 GiB was written with entries that lead somewhere else. The tests that would have shown it needed a file that long.

## Decision

1. One module, `pdf-syntax`'s `xref_records`, holds the records of a section and states the `/W` they need. The three writers use it.
2. The second field is four bytes where every value fits and eight otherwise; the third is two to four. A file under 4 GiB keeps the
   bytes it had.
3. A linearised file's hint tables take items of at most 32 bits. A value past that is refused by name, `LinearizeError::PastAHint`, and
   the file is not written. It is never wrapped.
4. The offsets are asked of the functions that lay the records out, so the tests hold offsets past 4 GiB and no such file.

## Not chosen

*Refusing every file past 4 GiB.* §C.4 says that cross-reference streams allow files past the table's ten digits.

*A field as narrow as its largest value.* It would change every file this program writes for a few bytes.

## Consequences

A linearised file past 4 GiB is not written; the same file without `--linearize` is.

Tests: `xref_records::tests`, `a_file_past_four_gibibytes_states_its_cross_reference_stream`, and in
`linearize.rs` `a_hint_past_thirty_two_bits_is_not_cut_to_them` and `a_first_page_past_a_hint_s_reach_is_refused_and_one_within_it_is_stated`.
