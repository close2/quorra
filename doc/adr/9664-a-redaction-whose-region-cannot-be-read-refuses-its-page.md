# 9664 — A redaction whose region cannot be read refuses its page

Status: accepted. Session 3197. Review 3201 finding T16. Clauses: ISO 32000-2 §12.5.2, §12.5.6.23 (Table 195).

A `/Redact` annotation whose `/Rect` or `/QuadPoints` does not read was skipped by the removal and taken out of the file
with the others, so the output held the content and no sign that somebody had asked for it to go. §12.5.6.23 makes the
region what identifies the content, and a region nobody can read identifies none, so nothing can be removed for it and
nothing may be claimed.

The page is refused and the reason names the annotation's object. Under the default policy no file is written (A1188);
where a partial output was asked for, the page is written with its annotations and the report says so. An array of numbers
in which one entry is no number does not read: guessing the missing one would move the region.

Test: `redaction_walk_state::a_redaction_whose_region_cannot_be_read_refuses_its_page`.
