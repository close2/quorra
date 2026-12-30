# 11419 — The settings cross the C interface as the list they are

Status: accepted, 2026-12-30. Follows [11346](11346-one-dialogue-holds-the-settings-and-one-the-levels-of-a-document.md) for the window behind the C interface, and [11389](11389-a-dialogue-that-is-a-list-crosses-as-its-words-and-one-answer.md) for the shape.
Code: `viewer_ffi::window::lists`, `hosts/windows/Quorra.App/Settings.cs`, `SettingsWatch.cs`.

## Decision

*Settings…* and *What This Document May Do…* are read with the handle the ticks of a clean copy are read with, and not with a second one. A dialogue is a title, rows, and what a person may do to a row; that some have one answer at the end and others
hold as they are changed is a difference in the answer, not in the list. So a row says **what it is** (a tick, one of some words, on or off, a text, a number, a folder), which page it stands on, and what it holds, and the calls that change
something are apart: one answer for the first kind, one change at a time for the second. Each kind refuses the other's call.

**Every word is the library's**: the names of the pages, the headings, each row's name, sentence and value, why a row cannot be changed, why what was written was not taken, the two buttons. A caller has words of its own for *Close* and for *On* and *Off* alone.

**After a change every row is read again**, since one setting can say something about another, and a caller that kept its own idea of them would be wrong first and nobody would see it.

**A window tells the library that the folder changed; the library does not watch.** Watching is the system's, and each toolkit has a way to do it that ends on its own thread. The library reads what is different, lets it hold, and owes `QUORRA_OWED_SETTINGS`, at which a dialogue that is up reads its rows again.

The three entries that crossed before, a name, a number and a language, stay for a caller with a small dialogue of its own.

## In Windows

- The names of the pages stand beside the rows, or in one list above them where the window is narrow or the text large. So does a control beside its words or beneath them.
- What cannot be changed is a line to be read, with its reason beneath, and not a dimmed control: the keyboard and a screen reader pass a dimmed one by, and its reason with it.
- A line is taken when it is left, with Enter, and when the dialogue closes. What is refused stays in the line with the reason beneath, which a screen reader says at once; the first *Close* after it brings the person back to the line, the second closes. Escape first gives up what is typed in the line.
- What another window changes is not written over a line somebody is typing in.
- The folder is watched from the first page on. While it is not there yet, the nearest one above it is.
- A window has room for one such dialogue. A question of the document that comes meanwhile waits until the settings are closed; before, it was answered with no.

## What it costs

Eight functions, one of which takes the place of one there was; no structure changes, and the version of the interface stays. A window without a document has no *Settings…* yet: its row there is dimmed as before.
