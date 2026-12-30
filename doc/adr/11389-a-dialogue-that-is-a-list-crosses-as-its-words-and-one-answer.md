# 11389 — A dialogue that is a list crosses as its words and one answer

Status: accepted, 2026-12-30. Follows [11330](11330-a-clean-copy-is-asked-for-in-one-dialogue-and-made-in-the-worker.md) and [11332](11332-the-earlier-states-of-a-file-are-listed-and-opened-to-be-read.md) for the window behind the C interface.
Code: `viewer_ffi::window::lists`, `hosts/windows/Quorra.App/Lists.cs`.

## Decision

*Save a Clean Copy…* and *Earlier States…* are one shape in the shared code, `viewer_host::list_dialogue`, and stay one over the C interface. Each is an act of its own, so that a caller knows it has something to put up. It then reads the list
as a handle: the title, the sentences over it, the rows with their ticks, and the word on the button. It hands back one answer, and is told what to do next: ask for a place, for a clean copy, or nothing.

**The handle knows the document it was asked of.** The answer comes after a person has read; if another document took the front meanwhile, nothing is done and that is said, as in the other windows. A caller cannot forget to check it.

**An answer that is none is refused**: too few ticks, or a row past the last. A clean copy that leaves in what a person ticked away is the one mistake this dialogue may not make.

The place of the copy is asked with the call that was there, under the clean copy's own name. An earlier state opens in a tab of its own, to be read, by the shared code.

## In Windows

One `ContentDialog` for both, whose rows a screen reader reads with their name and their sentence. Two clicks on a state open it. The window has no strip of tabs yet, so the state or the signed version takes the front, its name in the title bar
says what it is and that it is read-only, and *Close Tab* or *Next Document* goes back.

## What it costs

Six functions and a handle; no structure changes.
