# 7989 — An imported comment keeps its own modification date until a person changes it

Session 2973. Status: **accepted and built** (`Added::retyped` in `crates/pdf-model/src/view.rs`;
`write_additions` in `crates/pdf-model/src/view/writing.rs`; test
`a_save_keeps_an_imported_comments_own_modification_date_until_a_person_retypes_it` in
`crates/pdf-model/tests/imported_comments.rs`). Answers `doc/reviews/2379-annotation-authoring-audit`
N03.

Table 166's `/M` is "the date and time when the annotation was most recently modified". The
additions log holds what a person made and what an FDF or XFDF import carried, and `write_additions`
stamped the host's instant on both, so after one save a colleague's comments all read as modified
when this reader pressed Save, and a review thread sorted by `/M` lost its order.

Importing a comment does not modify it. `Added` now carries `retyped`, set where a person retypes an
added annotation (`set_free_text`, and `set_note_text` now that it reaches an added note, ADR 7990),
and the stamp is written on `!imported || retyped`: what a person made, and an import a person
changed. An import nobody here touched is written with the `/M` it came with, or none.
