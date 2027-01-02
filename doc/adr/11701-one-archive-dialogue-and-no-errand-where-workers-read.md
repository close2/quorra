# 11701 — One archive dialogue, and no errand where workers read

Status: accepted and built in GTK, Qt and `quorra`'s own window; the window of Windows keeps its chooser. Session 3560. Carries out ADR 11130, point 3, and follows ADR 11658 and ADR 11695.
Clauses: none.

## Context

Three things were built beside each other: an archive made in three steps (ADR 11667), an errand that leads to the archive's dialogue from a window without a document (ADR 11658), and GTK's ordinary window with its documents read by workers. Together they gave two archive dialogues, two sentences for a file
that was written, and an errand that would have read a document in the program's own process although that program was started to keep documents out of it.

## Decision

**The three steps are the one archive dialogue** of every window on Linux. *Make an Archive…*, `--errand archive` and *Next…* open them, and a window without a document draws them as the rows it already draws for a smaller copy: `errand::desk::Stage::InRows` is either.

**A file that was written has one sentence**, `message_line::about::a_new_file`. What an archive lost and what a smaller copy left alone stand behind it, where the line is opened. An archive that was not made, and one that was stopped, say it as a copy does.

**Where workers read the documents, no errand is done in this process.** `--errand`, a tile and *Next…* are refused there, with the sentence `errand::not_over_workers`, which says to open the file and choose it in the menu there. The archive's steps do work in such a window: the conversion is a worker's in every window, and what the
first step would read of the document itself, whether it is tagged, is not read and not claimed. Without that worker the conversion is not offered in the window's own process, which ADR 4443 allows only where the document is read there anyway.

**The two former confined windows draw no chooser.** There, *Shift + A* converts to what a profile beside the document states, and where nothing is stated the line says how the command line is told.

## Not chosen

- *The errand over a worker of its own*: it needs a window without a document that starts workers, and the window over workers is not the one a person gets without asking for it.
- *The steps in the window of Windows now*: its rows come over the C interface, which has none for them yet, so its chooser goes on working.
