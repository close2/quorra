# 10330 — After an undo the focus stays on what a page still shows

Status: accepted, 2026-12-26. ISO 32000-2 §12.5.1, §12.6.3 (Table 197). Code: `move_cursor` in
`crates/viewer-core/src/viewer/navigation.rs`, `on_an_open_page` in `crates/viewer-core/src/viewer/editing.rs`. Tests:
`crates/viewer-core/tests/marks_on_the_page_shown.rs`.

An undo or a redo may take away the annotation the keyboard is on, and then the focus has to go. That was asked of the file's objects. An annotation
the person added is no object of the file, so it lost the focus at every undo while still on the page. A field of the file kept it after the step that took its page away.

The question is now asked of the pages open and what is on them, which is where a person sees the focus. An annotation that is still shown keeps it, and one that is gone does not,
wherever each came from.
