# 9463 — An `/Index` pair that names no object still occupies its records

Status: accepted. Session 3158. Answers review 2326's F06. Clauses: ISO 32000-2 §7.5.8.2 (Table 17's
`/W` and `/Index`), §7.5.8.3.

## Context

Table 17 says of `/W`: "The sum of the items shall be the total length of each entry; it can be used
with the Index array to determine the starting position of each subsection." The records of a cross-
reference stream are therefore placed by arithmetic alone: subsection *k* starts after the records
every earlier pair states. A pair whose first integer is negative or past `u32` was skipped without
advancing past its records, so every later subsection was read from the skipped one's records and
each object was given another object's entry. `stream_fields` flagged only non-integers and an odd
length, so nothing was logged, and `unrepresentable_records` skipped the same way while
`in_use_records` did not.

## Decision

A pair whose first number is no object number places no run and takes its records all the same, in
`StreamRecords::of`, `unrepresentable_records` and `subsections_from` alike (the last now reads every
pair's first number from `/Index` itself, so a short stream stopping inside such a pair names no
number). `stream_fields` records the pair as `XREF_STREAM_FIELDS`, the class whose reading — "read as
far as it goes" — this is.

Test: `reader_review_2326.rs::an_index_pair_that_names_no_object_still_occupies_its_records`, which
fails on the reader before this change (object 1 read from the skipped pair's record).

## Cost

None on the path: one integer conversion per pair, moved rather than added.
