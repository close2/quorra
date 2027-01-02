# 11659 — Errands through the C interface are a window never given a size

Status: accepted and built in `viewer-ffi`. Session 3555. The Windows window is the next round's.
Clauses: none.

## Context

The Windows window has a page without a document of its own, opens what is chosen in place, and draws the dialogues the library owes it. The other windows do an errand with `viewer_host::errand::desk` (ADR 11657).

## Decision

**No second machine.** A `quorra_window` that is opened and never given a size draws no page. `quorra_window_begin(window, errand)` begins an errand in it, and its dialogues are owed by the records a window with a document has: the list, the smaller copy, the archive file. An errand on the
pages waits for the first page and then takes its tool up, so the same call serves *Black Out…* in an ordinary window.

**The table is read**, by `quorra_errand_count`, `quorra_errand_read` and `quorra_errand_text`: the row of the menus whose name and picture it has, the sentence, the title of the chooser and the word after `--errand`.

**The caller says what it can do with a written file**, by `quorra_window_hands`: show it, send it, begin an errand with it. Nothing until it says so, so a program built against the library before sees no button it has no arm for. What is pressed is owed as `SHOW_FILE`, `SEND_FILE` and
`BEGIN_ERRAND`; *Next…* is a list like the others.

The calls and the three kinds are added at the end, and the version of the interface stays what it is.

## Cost

*Open* at the end of an errand opens the file in the window the errand was done in, which then needs a size. That is the caller's to give, as with every window.
