# 9562 — A CFF layout is read within a budget

Status: accepted. Session 3179. Review 3167 finding F03. Clauses: ISO 32000-2 §9.9; Adobe Technical Note #5176
sections 5, 13, 15, 16, 18, 19. Builds on ADRs 5654, 5929, 6439, 7173, 7317.

## Context

The charstring judge held the Local Subr INDEX once for each Font DICT that names it and the `CharStrings` INDEX once
for each Top DICT: a program under a megabyte held 65 535 times 65 535 objects. Sharing a read by its offset
answers that program and not the next one: offsets are the file's, so each DICT may name an INDEX or a Private DICT that
begins a byte after the last, no two of them one. An `FDSelect` whose ranges do not increase wrote every
glyph again for each of 65 535 ranges.

## Decision

**An INDEX is read once for each offset**, in both judges, so a departure in it is counted once.

**The layout is read within 50 000 000 steps** (`cff::conformance::BUDGET`): one for each byte of a DICT and each glyph,
eight for each INDEX object and each charset name, which are kept. A font of 65 535 glyphs under 256 Font DICTs of a
thousand subroutines each takes some 3 200 000. Finding the charstrings has the same budget of its own.

**Past it the program is not judged whole, and neither conforms nor departs** (ADR 6439): `Judged::past_budget`,
`Reach::PastBudget`. Nothing is recorded from there on, since a structure not read is neither absent nor broken. The
restatements refuse as `Unjudged`, and the validator lists the program among those not judged.

**A writer's bound stays the program's own length** (`Misstated::Overlapping`), now for Local Subr INDEXes as it was
for Private DICTs; `digitless_reals` holds Private DICTs to it too and answers `CffError::PrivatesOverlap`, which the
validator reports as not judged. A restatement that writes each Private DICT its own copy of a shared INDEX stops at
the 64 MiB one program is given.

Tests: `hostile_cost_tests::a_local_subr_index_many_font_dicts_share_is_read_once`,
`a_charstrings_index_many_top_dicts_share_is_read_once`, `private_dicts_that_overlap_stop_every_reader_by_name`,
`local_subr_indexes_that_overlap_are_no_program_a_writer_takes_apart`,
`a_layout_past_its_budget_is_neither_conforming_nor_departing`.
