# 11298 — The drive walks the errands and counts the steps

Status: accepted, 2026-12-29. Builds point 3 of ADR 11126. Clauses: none. Context: `doc/questions/A2948`. Code: `tools/drive-windows.sh` (`errands`). Amended by ADRs 11312 and 11313, which shorten what it found.

## The question

ADR 11126 has a table of errands and their longest way, and nothing counted.

## Decision

1. **The step `errands`** walks each errand in `quorra`, `quorra-gtk` and `quorra-qt`, by mouse and by key, in a window of 1380 by 900 with settings of its own. Every press, chord, drag
   and typed line goes through a function that counts it. What brings the window to the errand's start is not counted.
2. **Two things must hold**: the window's own line says the result came, and the count is no larger than the table's. Else the line is `wrong`.
3. **What cannot be done is a line too**: `not offered`, with the reason.
4. **A way that is too long stays red** until it is shorter. The table is not changed for it (11126 point 4).
5. **A note is a text box** until there is a tool that places a note.

## What it found

| errand | where | steps | table |
|---|---|---|---|
| take back what I did, by mouse | all three: no button for it in sight in the plain form | 2; GTK 3 | 1 |
| write a note at a place, by mouse | the toolkits ask for the words in a dialogue with *OK*, where `quorra` writes on the page; GTK has the tool behind the right button | Qt 4, GTK 5 | 3 |
| find a command, by mouse | in the toolkits it stands inside a menu | 3 | 2 |

By key nobody can say a page's number in two steps, and nobody can give a text box its place. Seven errands have no command yet.

## What it costs

The controls are found by measured places, since the row stands still in a window of a known size: a row laid out anew is measured anew.

## Not chosen

*Raising the table to what the windows do*: it would then measure nothing. *A test in each window instead of the drive*: it would count what the test calls, and not what a hand does.
