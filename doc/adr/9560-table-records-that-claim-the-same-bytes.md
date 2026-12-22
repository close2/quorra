# 9560 — Table records that claim the same bytes

Status: accepted. Session 3179. Review 3167 findings F04, F15. Clauses: ISO 32000-2 §9.9; the TrueType Reference
Manual's chapter 6 and the OpenType specification's font file. Builds on ADRs 3569, 7429.

## Context

An sfnt record states an offset and a length, and nothing refused a thousand records that each claim the whole
program. Every writer copies a record's bytes: 64 KB wrote 49 MB. The judge of the format stops at a budget and says
so, and the restatement took what it had read by then as the whole. Three walks compared each record with all others.

## Decision

**A directory whose records claim more than four times the program's bytes is not taken apart**
(`sfnt::MOST_TIMES_OVER`): nothing of it is repaired, summed or written. A font's tables have bytes of their own and come
to once; a misstated length may claim some again, and the repairs here read such fonts, so overlap is not itself
refused. Four is a choice. The outline reader still draws such a program from the tables it asks for, and the
restatement for an archive names it (`NotFollowed::TablesOverlap`).

**A judgement its budget stopped is no judgement of the whole**: `NotFollowed::Unjudged`, on the source and on
everything restated, the `CFF ` table's charstrings and layout included.

**Which record covers a place is asked of the records sorted by where they start**, each with the furthest end reached
up to it, so a question is one binary search.

Tests: `hostile_cost_tests::records_that_overlap_are_not_copied_once_each`,
`the_records_of_a_cmap_are_not_each_compared_with_all`, `the_padding_of_a_table_is_not_asked_of_every_record`;
`sfnt_conformance::followed_tests::a_program_past_the_judges_budget_is_refused_as_unjudged`,
`a_directory_claiming_the_program_many_times_over_is_refused_by_name`.
