# 11587 — The dialogue is rows that stay where they are

Status: accepted and built in GTK, Qt and `quorra`'s own window. Session 3543.
Clauses: none.

## Context

The dialogues that are a list (ADR 11330) are asked once and answered once. This one changes while it is up: sizes come in, a share opens, a line for a size appears.

## Decision

`viewer_host::smaller::Making::shown` gives the whole dialogue at any moment: sentences, rows, what is said under them, whether there is a file and whether something is worked out. A row has a kind (bar, share, one of several, line, tick, …), a name, a value and a sentence,
and **a number of its own that stays the same while it is there**. A window draws the kinds with its own controls and hands back which row was pressed or what was typed. It counts, orders and words nothing.

**Where the same rows stand, a window changes them in place**; only where rows came or went does it make them anew, and gives the keyboard back to the row with the same number. So a size that arrives moves nobody's focus.
What is said under the rows is a status, which a screen reader reads as it changes. The bar is a picture; its rows say the same in words, each with a square in the bar's colour.

**Enter goes on** to the place, Space chooses, ticks and opens, Escape closes. `quorra`'s own window has no focus of a toolkit: there *S* stops the work, a line takes the digits only, and where there is no room the words about the keys go first and then those over the rows, never the row of the keys or a button.

*Good for the screen* and its neighbour stand with their figures under *More*, where the grey and the resolution of drawn pages are too.
