# 10546 — An editor that stands open shows what the document says now

Status: accepted. Session 3401. Review 3174's H24. Builds on ADRs 1726, 1782, 9749, 10192 and 10348.

Code: `crates/viewer-gtk/src/host/notes.rs` (`NoteEditor::follow`, `shows_what`), `confined/filling.rs`
(`place_popups`), `confined.rs` (`note_in_the_batch`); `crates/viewer-qt/cpp/window.cpp` (`styleNote`),
`src/host/react.rs`, `src/host/notes.rs` (`note_waits`); `crates/viewer-host/src/native_window.rs`
(`WindowState::note_waits`), `loading.rs` (`note_changed_by`).

## Context

A text note is typed into over its window, in a toolkit's editor, and every change sends the whole text. The editor
was given the note's words once, when it opened. An undo from the menu, a redo, a script that writes the note or an
edit the document refused changed the note and not the editor. The person saw words no save would write, and the next
key sent all of them back over the undo.

A field's control has been written from each answer since ADR 9749. A note's editor was the exception.

## Decision

**Where the answer's text is not what the editor shows, the editor shows the answer's**, sends nothing for it, and keeps
the caret where it was or at the end of a shorter text.

**Unless something typed there is not in the answer yet.** In a confined window that is the batch that is out and what is
held behind it; in process, what waits behind a page's read. The answer then says what the note held before the typing,
and writing it would lose the typing. The next answer decides.

**The comparison is made even where the answer is the one shown before.** A letter typed and undone in one exchange
leaves the answer as it was, and the editor with the letter.

Breaks between lines count as equal however they are spelt: the editor's is a line feed, and the note has a carriage
return there (ADR 5533).

## The other windows

- Both windows that draw their own text (`quorra`, `quorra-confined`) keep a caret and no text: each key reads the value
  from the viewer and changes that. Nothing to mend.
- The Windows host shows notes and has no editor for one. Its field controls are written from each answer.
- There is no macOS host in this repository.

## What it costs

A refused edit now disappears from the editor as the refusal is said, as it does from a field's control. GTK's own undo
list of the editor ends where the document's text is put in it.
