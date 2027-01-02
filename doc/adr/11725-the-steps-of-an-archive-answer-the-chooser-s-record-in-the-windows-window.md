# 11725 — The steps of an archive answer the chooser's record in the Windows window

Status: accepted and built in `hosts/windows` and `viewer-ffi`. Session 3563. Carries ADR 11667 into the fourth window.
Code: `hosts/windows/Quorra.App/Smaller.cs`, `crates/viewer-ffi/src/window/smaller.rs`, `crates/viewer-ffi/src/window/errands.rs`.
Clauses: none.

## Context

The library decides that an archive is asked for: by the menu, by a key, by an errand. Through the C interface it then owed `QUORRA_OWED_ARCHIVE`, for a chooser of a target and a profile, and the Windows window had
such a chooser. The three steps had a call of their own, which nothing told a caller to make.

## Decision

**The record stays, and a caller that has the steps answers it with `quorra_window_archive_steps_open`.** The chooser the record speaks of is then gone, and the steps come over the same document. So every way to
an archive leads to the steps with one line in the window, and a caller that has the chooser alone goes on as it did. The chooser in the Windows window is taken out.

**An errand always asks.** `--errand archive` beside `--archive` converted at once, where the other windows open the steps at that choice. It opens them through the C interface too.

**The library says which row has the keyboard first**, `quorra_smaller_first`. The window had looked for the chosen one among the first several, which is right at the first step only.

**Enter goes on from every row but one that leads to a page, and the space bar presses a row**, as in the other three windows. That holds for *Make Smaller…* too, where Enter had opened a share in this window alone.
A key held down counts once: the Enter that opened the dialogue does not go through its steps.

**A kind that cannot be chosen is Windows' own greyed choice, in a row that takes the keyboard.** Windows gives a greyed control no keyboard, and its reason would be read by nobody who does not see it. The losses are
rows of the same sort, or a long list could not be scrolled without a pointer.

## Not chosen

- *A word by which a caller says beforehand that it has the steps*: a state to keep, where the answer says it.
- *Taking the chooser out of the C interface*: a program written against it would have no way to an archive until it draws the rows.
