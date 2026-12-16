# 7990 — An imported comment opens, takes a press and is retyped in the session that imported it

Session 2973. Status: **accepted and built** (`Seen`, `popups`, `popup_in_view`, `retyped_by` and
`retypable` in `crates/pdf-model/src/popup.rs`; `annotation_at` in
`crates/pdf-model/src/view/annotations.rs`; `set_note_text` in `crates/pdf-model/src/view/markup.rs`;
`Open::toggle_popup` in `crates/viewer-core/src/open/edits.rs`; test
`an_imported_note_opens_takes_a_press_and_is_retyped_before_any_save` in
`crates/pdf-model/tests/imported_comments.rs`). Answers `doc/reviews/2379-annotation-authoring-audit`
N04.

An annotation an import placed was drawn (§12.5.5 through `ViewState::added_on`) but had no window
and took no press: `popups` and `annotation_at` read only the page's `/Annots`, and the import's
`/Popup`, `/Parent` and `/IRT` are references to objects the session allocated and §7.5.6's update
has not written, which `Document` resolves to nothing. After a save and a reopen the same note
opened — a difference a person cannot see the cause of.

A person's view of the document after an edit is the document plus the log beside it, and
`pdf_syntax::Document` stays immutable. So the window reading goes through `Seen`, which answers an
object by identity from the session's additions first and the file second, and follows only the
three links (every other entry of an added annotation is direct, as an import carries it).
`popups` and `annotation_at` read the page's additions after its own array, in §12.5.5's painting
order. `retyped_by` and `retypable` take the view, which changes their signatures; their two
callers are `viewer-core`'s. `set_note_text` retypes an added note in its own dictionary, as
`set_free_text` already did for an added free text annotation, and marks it retyped (ADR 7989).

A consequence, and it is the same argument: a markup a person drew this session now has the window
§12.5.6.2 gives every markup subtype, as it does after a save.
