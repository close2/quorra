# 11657 — An errand is done in the window without a document, and no page is drawn

Status: accepted and built in GTK, Qt and `quorra`'s own window. Session 3555. Carries out ADR 11130, points 1, 2 and 5.
Clauses: none.

## Context

ADR 11130 puts tiles on the page a window shows without a document. That window is a program that reads no document at all: what is chosen in it starts the program again with the file (ADR 11405). An errand needs the
document's bytes, its password and its restrictions, and the dialogue of the errand, but no page.

## Decision

**One table**, `viewer_host::errand::Errand`: the command it is, one sentence, the title of the chooser, its word after `--errand`, and whether it is done on the pages. The name and the picture are the command's own. A row more is a tile more in every window. It holds the
three errands the program can do with one file today: *Make Smaller…*, *Make an Archive Copy…*, *Black Out…*.

**The errand is done where the tile is.** `viewer_host::errand::desk::Desk` opens the document in a seat that is never given a size, so nothing is drawn, and asks what a document's window asks: the password, a restriction set to *ask*, what an archive file is for. It knows no
toolkit: it says which dialogue stands and takes the answers, and the three windows put up the dialogues they have. It is made with the first file that is given, so the window itself starts as it did.

***Black Out…* goes to the document**, by the words the program is started with again: `--errand black-out file.pdf`. The tool is taken up when page one is there.

**`--errand WORD file.pdf` begins the same errand.** A word that is none, or no file, ends with a sentence. In the confined GTK window the option is refused: its document is in another process, and an errand would need a second way to it.

**The tiles are one stop of the Tab key** in GTK and Qt, with the arrows between them, so the first of the last files is one step further than it was and not as many as there are tiles. In `quorra`, where the whole page is one list, the tiles are above the files and the keys begin
on the first file: Enter still opens what was open last.

**A file dropped on a tile is its file.** `quorra`'s own window is not told by its window library where a file falls. There a file belongs to the card that is up: dropped after a tile was pressed it is the tile's, and before, it is opened.

## Not chosen

- *Start the document's window and put the dialogue over it*: a page is read and drawn that nobody asked for, and behind a small errand stands a large window.
- *A tile for what is not there yet*: a tile is no promise.

## Cost

The dialogues of GTK and Qt are reached from two places, so each was made to stand without the document's window. The drive's count of steps to yesterday's file goes from two to three by key in those two.
