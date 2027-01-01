# 11667 — The three steps of an archive are rows of the dialogue there is

Status: accepted and built, the Windows window excepted. Session 3556. Carries out points 1 to 4 of ADR 11053. Amends ADRs 1966, 1985 and 2001: the chooser of a
target and a profile is gone from GTK, Qt and quorra's own window.
Code: `crates/viewer-host/src/archiving/steps.rs`, `crates/viewer-host/src/smaller/either.rs`.
Clauses: ISO 32000-2 §7.6.4.2 Table 22.

## Decision

**One dialogue, two tasks.** *Make Smaller…* is already rows that a window draws and hands presses back from (ADR 11587). The archive's state answers in the same
rows, so each window got the steps with a handful of lines. `InRows` is either of the two. New in the rows: one of several that cannot be chosen, greyed with its
reason; the words of the button that goes on; and which row has the keyboard first.

**One step is open, the other two are a row each** with what was chosen there. The button says *Next* twice and then *Choose Where…*, as for a smaller copy. Enter is always that button and the
space bar is what presses a row, in all three windows; GTK took Enter for the row it was on, which would have pressed a heading at the third step.

**The conversion starts when the third step is reached**, in the worker, into memory. What is saved is that file. While an answer runs it again the earlier result
stays in sight, and the button is grey.

**A row that only says something is reached with Tab.** Otherwise a long list of losses could not be scrolled to by the keyboard, nor read aloud, before the file is
saved.

**What nobody can answer at a target greys that target**, with the reason, for as long as the dialogue is open. A document without a description for reading aloud
greys 2a from the beginning, for that is known without converting.

**Sites that stop over the same losses are one question.**

**What was chosen is kept for the window's life**, and the answers for the file they were given for. ADR 11050's settings are not built. The launch settings are not
the place: page one needs none of it.

**The key keeps its meaning where a choice was given at launch.** With `--archive`, Shift+A converts to it at once as before, and Ctrl+Shift+A opens the steps, whose
choice is then the window's. Without it Shift+A opens the steps every time: a choice made there is where they begin and no leave to write without them.

**The reader's level is asked before the steps come up**, since they need the document's bytes, and a missing worker ends them in the question of ADR 4443.

**Through the C interface** the steps are `quorra_window_archive_steps_open` and the calls of *Make Smaller*, with `quorra_smaller_asks_where` to tell a next step from
a place. A caller that does not open them has the chooser as it was.

## What is left

The dialogue in the Windows window, the page before and after (ADR 11054), an answer kept as a profile of the person's own, and *Copy as a command*. A loss has its
pages in its row already, and a press on it does nothing yet.

## Not chosen

- *A dialogue of its own*: four drawings more, and a fifth way for the keyboard to go.
- *Converting while the first two steps are open*: work for a choice nobody made.
