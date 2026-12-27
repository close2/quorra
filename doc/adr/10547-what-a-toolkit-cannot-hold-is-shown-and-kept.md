# 10547 — What a toolkit cannot hold is shown by something that stands for it, and kept

Status: accepted. Session 3401. Review 3174's H23. Builds on ADR 9030. ISO 32000-2 §7.9.2.2.

Code: `crates/viewer-host/src/c_text.rs` (`shown`, `typed_over`); `crates/viewer-gtk/src/controls.rs` (`Held::typed`),
`host/notes.rs`, `host/annotating.rs`, `tree.rs`; `crates/viewer-ffi/src/session/editing.rs`
(`typed_into_field`, `typed_into_note`), `window/shown.rs`, `window/annotating.rs`; `crates/viewer-qt/cpp/window.cpp`
(`typedIn`).

## Context

A UTF-16BE or UTF-8 text string carries U+0000 as a character, and a C string ends there. GTK was handed such text as it
is: a field was shown cut or empty, and the next key wrote what the control showed over the rest of the value.

ADR 9030 writes the character as U+001A where text crosses the C interface. That is half of it: a caller that hands the
text back with one letter more wrote U+001A into the document for each U+0000.

Qt holds U+0000. But `QPlainTextEdit::toPlainText` answers a no-break space as a space, so a key pressed anywhere in a
field of several lines, or in a note, turned every no-break space of the file into a space.

## Decision

**One function writes document text for a control that cannot hold U+0000**, as U+001A, one byte for one, which GTK draws
as a box with its number. The controls, their options, the notes, the free text editor and the panels' rows go through it.

**A person's change is read against the text the control was given.** What is the same at both ends of the two texts is
the document's own characters, each U+0000 among them; what lies between is as it was typed. So one key changes one
character. The control keeps the text it stands for; the C interface reads the field's or the note's own.

**Qt's editors are read with `toRawText`**, which leaves the no-break space alone.

## What an existing C caller sees

`quorra_set_field_text`, `quorra_window_set_field_text`, `quorra_set_note_text` and `quorra_window_set_free_text` write
U+0000 where the document had it and the caller handed back the U+001A it read. `quorra_set_free_text` still takes the
text as it is: no question names a free text by its number, so there is no text to read it against.

## What it costs

U+001A pasted between two changed places stays U+001A. A document's own U+001A and a substituted U+0000 look alike
on the screen, as ADR 9030 says.
