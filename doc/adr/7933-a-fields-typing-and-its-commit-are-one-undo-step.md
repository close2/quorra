# 7933 — A field's typing and the commit that ended it are one undo step

Session 2966. Status: **accepted and built** (`viewer_core::open::steps_at`, `Done::typed_into`,
`Done::ends_typing`, `Viewer::move_cursor`; tests `an_undo_takes_a_committed_typing_whole` and
`a_commit_survives_the_next_edit_and_an_undo_takes_it_back` in `crates/viewer-core/tests/field_commit.rs`).
Answers `doc/reviews/2375-form-interaction-audit` finding F06. Amends ADR 1592 section 2's last
sentence.

## Context

ADR 1592 section 2 made a commit an entry of the log, and said "[a]n undo of it leaves the field
typed and uncommitted, which is what the person had before pressing the key". That holds only while
the focus is still in the field. Once the person has left it, nothing holds the field: no `/Bl` will
commit it again, it shows its raw keystrokes without its format, `ViewState`'s `is_editing` answers
true for it, and every script write to it is refused as a write over a person's typing. In quorra,
Control is consumed while a field has the keyboard, so an undo always comes after the focus has
left, which is exactly that state. The undo also took one press per keystroke.

## Decision

An undo or a redo stops only where `steps_at` allows. The cursor may not stop between a field's
`SetField`/`ChooseFile` entries and the `CommitField` or `AbandonField` of the same field that ends
them: the typing and the entry that ends it are one step. Typing that nothing has ended yet (the
focus is still in the field) keeps one step per entry, because the focus that will commit it is
still there. The log itself is unchanged; only where the cursor may stop is decided, so a replay is
still the whole of the state (ADR 1787).

The other repair the audit offered, putting the focus back on the field an undo leaves typed, was
not taken: it would move the keyboard to a widget the person had left, and a host whose own
control holds the keyboard (ADR 1592 section 1) has no way to follow it.
