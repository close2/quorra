# 11811 — The keyboard begins at what there is to look at

Status: accepted. Clauses: none.

## Context

*Take Out What Is Marked* had only words to read, and the keyboard was on the button that goes on. Since the new file is made before it is kept, the same
dialogue lists the pages that look different (ADR 11741), and the keyboard is on the first line of that list. The check of the Windows window still asked for the
button.

## Decision

**The window is right, and the check is changed.** The list is there to be looked at before anything is kept. A person reads or hears first what was
found, the arrows go to a page, and Enter goes on from every line of it, so nothing is further away than it was. GTK, Qt and `quorra` begin at the same
line, because `viewer_host::blackout::seen` says which it is.

The line stands from the first moment and tells how far the work is: the new file is being made, its pages are being compared, and then how many of them look
different. The button can be pressed once the new file is made. So the check waits for both before it reads either.
