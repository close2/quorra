# 7939 — A file-select field's file is read when the keyboard leaves it

Session 2966. Status: **accepted and built** (`App::leave_field` in
`crates/viewer-ui/src/bin/quorra/typing/aiming.rs`, called from `App::aim_at_field` and from
`App::send` before a `Focused`, `GoTo` or `History` message; test
`a_typed_path_is_read_when_tab_leaves_the_field`). Answers
`doc/reviews/2375-form-interaction-audit` F10.

ISO 32000-2 §12.7.5.3, Table 231 bit 21: "the field's text represents the pathname of a file whose
contents shall be submitted as the field's value". quorra read the file only at Enter (ADR 1216,
ADR 3041). A Tab out of the field, a press elsewhere or a page turned moved the focus, the core
committed the pathname at the `/Bl` (ADR 1592), and no `Edit::ChooseFile` was ever sent, so a
submission carried no file for it.

The keyboard leaving a field now runs the same `commit_chosen_file` Enter runs, through
`viewer_host::commit_of` as GTK and Qt do, before the message that moves the focus, so the file is
in the log before the commit. A path that names no readable file abandons the typing, as at Enter.
A press inside the same field moves its caret and reads nothing. Still one read per leaving, never
one per keystroke (ADR 1216).
