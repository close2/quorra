# 9624 — An appended page shows nothing its file hides

Status: accepted. Session 3191. Review 3168 finding R07. Clauses: ISO 32000-2 §8.11.3.2, §8.11.3.3, §8.11.4.3. Builds on
ADRs 2536, 2539.

## Context

A page of an attached or derived PDF is appended as a form. The form carries the optional content groups its resources
name, and not the configuration that turns them off, which only a catalog states. Content the file hides was drawn.

## Decision

**An annotation, or its appearance form, that its `/OC` hides is left off**, as §12.5.3's `Hidden` flag already did.

**A page that reaches a group its file turns off is not imported, and the refusal says why.** The row's `on-failure`
answer decides, as for any file no page can carry: the attachment is removed and named, or the conversion stops.

**Not built: importing the configuration.** It would put the file's groups into the archive's `/OCProperties`, with
their `/OFF` state, `/Order` and names, beside whatever the source states there. Cutting the hidden marks instead would
rewrite a producer's content stream. Either is a larger piece than the wrong page it replaces, and the refusal is
true until one is written.

Tests: `a_page_whose_file_hides_part_of_it_is_not_appended_with_that_part_shown`,
`an_annotation_a_file_hides_is_left_off_its_appended_page`.
