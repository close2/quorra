# 11685 — An errand in the Windows window is a document that is never given a size

Status: accepted and built in `hosts/windows`. Session 3558. It carries ADRs 11657 to 11659 into the fourth window.
Clauses: none.

## Context

GTK, Qt and `quorra` do three errands with a file and no page drawn. The C interface has them (ADR 11659), and the Windows window did not draw them.

## Decision

**The start page has the tiles**, read from `quorra_errand_*`. They stand beside each other where there is room for their words at the person's letter size, and beneath each other elsewhere. Together they are one stop of Tab, and the arrow keys go between them. Each takes a file dropped on it.

**The errand stands where a document stands, and nothing takes it for one.** Its `quorra_window` is served like any other, so its dialogues and its line come through the same code. What is about a document on the screen asks `InFront`, which has none while an errand stands.
*Open* at its end gives the written file the window: the source is closed and the file gets the size.

**What is being done is asked of the library.** `quorra_window_work` says whether an archive file or a smaller copy is being made. While one is, the start page says so with *Stop* beside it, and another errand is refused with the sentence of the other windows. Three texts came with it, `QUORRA_ERRAND_WORKS`, `_STOP` and `_ONE_AT_A_TIME`.

***Send…* is Windows' sheet for sharing** (ADR 11130), and it is not offered where Windows says that it has none. *Show in Folder* is the system's own, with the file chosen in it.

**None of it is on the way to a first page.** A document's window reads no table of errands and asks for no sheet before its first page is up.

## Cost

Windows' chooser of a file takes no title, so *Which file is to be smaller?* is not said there; the tile's name is said before it opens. An errand and a document are never in the window at once: to begin one from a document, a person opens a second window.

It is checked by steps in `tools/check-winui-window.ps1`, which needs a Windows desktop; what has run is in the history of this session.
