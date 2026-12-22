# 9665 — An associated file goes with what was removed, or is named

Status: accepted. Session 3197. Review 3201 findings T11 and T31. Clauses: ISO 32000-2 §12.5.6.23, §12.7.4.1, §14.13.
Builds on ADRs 3717 and 3725.

## Decision

- **`/AF` of a page, a form or an image the removal changed is not written.** A file's `/AFRelationship` (§7.11.3) may say
  it is the source, the data or an alternative of the content, so it can hold the whole of what was removed. It joins the
  entries a redaction drops, and the report names each file.
- **`/AF` of a structure element or a marked-content sequence the removal reached in part is kept and named.** The file is
  the producer's word on the whole, and nothing states which of it stands for the part removed. The reader decides.
- **A file still reached another way**, most often through the `/EmbeddedFiles` name tree, is named as still carried.
- **A field's value may be a stream** (§12.7.4.1), and `/RV` states the value a second time. Both are looked for wherever a
  removed value is.

Tests: `redaction_walk_state::an_associated_file_goes_with_what_was_removed_or_is_named`,
`a_structure_elements_associated_file_is_named`, `a_field_value_held_as_a_stream_is_looked_for_in_scripts`.
