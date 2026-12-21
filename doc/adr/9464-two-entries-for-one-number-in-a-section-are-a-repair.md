# 9464 — Two entries for one number in one section are a repair

Status: accepted. Session 3158. Answers review 2326's F07. Clauses: ISO 32000-2 §7.5.4, §7.5.8.2.

## Context

§7.5.4: "A given object number shall not have an entry in more than one subsection within a single
section." Table 17 says the same of `/Index` — "Subsections cannot overlap; an object number shall
have no more than one entry in a section" — and adds "The array shall be sorted in ascending order by
object number." A file breaking either was read without a word: the filing keeps the first in-use
entry in read order (a stable sort and `dedup_by_key`), and a lookup in a kept stream section answers
the first in-use run that holds the number.

## Decision

The reading stays — the first in-use entry, or free where every entry for the number is free, which is
what both the filed table and the lazy lookup already answer — and it is now said:

- a new class, `XREF_ENTRY_DUPLICATED` (§7.5.4), where two classic subsections or two `/Index` pairs
  state one number;
- an `/Index` out of ascending order is `XREF_STREAM_FIELDS`, the class for an `/Index` of the wrong
  shape.

A classic table's subsections in any order are no departure: §7.5.4 orders none.

The check is one pass over `/Index`'s pairs, or over a classic section's subsection spans (first and
last number as read, after any realignment), sorted only where they are not already in order; a
section of one subsection is asked nothing.

Test: `reader_review_2326.rs::two_entries_for_one_number_in_a_section_are_a_repair`.
