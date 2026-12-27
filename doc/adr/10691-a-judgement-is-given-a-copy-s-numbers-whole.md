# 10691 — A judgement is given a copy's numbers whole, or not at all

Status: accepted. Findings 3434-C01 and C06. Clause: ISO 32000-2 §7.3.10. Code: `Judgement::renumbered` in `crates/pdf-archive/src/report.rs`,
`Named::left_out` and `Where::speaking_of` in `crates/pdf-archive/src/finding.rs`. Amends ADR 10388.

## Context

A source that no update can follow, one that opens with a password alone say, is written whole, and its objects have other numbers there
(ADR 10388). Where the source fails a requirement that the copy meets, the source's judgement is laid over the copy's.

A judgement names its objects three times: in the places a person reads, in the lists a repair reads (`Named`), and in the words of some
places, "the font F1, in a font written directly inside object 7 0". Only the first was given the copy's numbers. A repair then looked up a
number of the source in the copy and found another object. A file with a stream that an editor left behind under a filter nobody has, and
which nothing in the document leads to, could be converted with an empty form where the page's image was. The output conformed.

An object the copy does not hold lost its number and nothing else. A place without an object is one in a page, in the trailer or in the file, and the
readers took it for that.

## Decision

1. **`Judgement::renumbered` is the only way to give a judgement other numbers**, and it does so to the places, the lists and the words
   together. What it is built from is not public, so no caller can translate one and forget another.
2. **A place that speaks of an object holds it as data** (`Where::speaking_of`): the words are written from the number, and written again from the
   copy's. No prose is searched for numbers.
3. **A place at an object the copy does not hold is in neither list and is not counted.** The object is kept in `Named::left_out`, by the source's
   number. So a place without an object means a page, the trailer or the file, everywhere.
4. **Where nothing else is left, writing the file whole is what met the requirement.** The report says so (`Rewrite::WholeFileRewritten`) with the
   source's count, nothing is prepared for the row, and no loss is asked for or stated: nothing the document shows was in it.

## Not chosen

*An `Option` in the place that tells the two absences apart.* Each of the many readers would have to ask, and one that did not would do what
these did.

*Copying the objects nothing leads to.* The archive would carry what the document does not hold, and the breach with it.

## Consequences

Where some places are left out and others are not, the count in the report is of the others, and nothing in the report says what was left out;
`Named::left_out` has it.

A finding whose words give another number in passing has to use `speaking_of`; nothing makes it. The rows that did so are the optional content
groups an array leaves out and the fonts that are no object.

Tests: `an_object_nothing_leads_to_has_no_repair_made_to_another` (`tests/archive/numbered.rs`),
`a_judgement_of_the_source_names_the_objects_of_the_copy` (`numbered.rs`) and
`a_copy_s_numbers_reach_every_list_and_what_it_leaves_out_is_kept_apart` (`finding.rs`).
