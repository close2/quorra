# 11810 — The Windows window over workers is an option

Status: accepted. Clauses: none.

## Decision

`--confined` has the Windows window's documents read by `pdf-view-worker`, which stands beside the program, and `--no-machine-fonts` keeps the fonts of
the machine from it: the two words `quorra-gtk` has. They go along to a window that is opened from this one. The default and the packages stay as they are,
and the packages do not hold the worker yet.

**The program lets the worker run in its container itself**, as it does for the print's (ADR 11759). Windows starts a program in an AppContainer
only from a file the container may read, and a folder somebody unpacked grants that to nobody. Where the grant fails the worker starts without its container, and
`quorra_window_confinement` says so.

The window gives no patience (ADR 11808), so a press never waits. Where a call answers `QUORRA_NOT_YET`:

- what is drawn is left out until the library owes it again;
- a menu is asked for again with the next look, as long as the same document is in front;
- a screen reader keeps what it was last told, and is told of the change once it is known.

A worker that is not there is said in the window, with what helps.

## Check

`tools/check-winui-window.ps1` opens a document over a worker, reads what confines it, turns a page, finds a word, opens a menu, saves a change and
closes, and no call may have failed on the way.
