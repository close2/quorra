# 11130 — An errand can begin without a document, and the next one is offered with the result

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3468. Follows ADRs 10760 (the start page), 11050 (settings of a task), 11126 (what makes a window easy).

## Context

**Elsewhere.** iLovePDF's first page is thirty errands with a sentence each: one presses *Compress PDF*, gives the file, presses the button. When it is done, the next errand is offered with the result already
in it; Sejda calls that *Continue with next tool* ([`online-tools.md`](../products/online-tools.md)). This, more than any function, is what people like there.

**How it goes wrong.** Thirty tiles are a list to be searched. The result is a download with a strange name. A chain of errands is sold as a *workflow* that has to be built first.

**Ours.** One opens a document and looks for the command. For *Combine* there is no first document, and somebody who wants a smaller file does not want to read it.

## Decision

1. **Six tiles on the start page**, under *Open…* and above the last documents: *Combine Files · Make Smaller · Split · Archive · Black Out · Pictures into a PDF*; *Read a Scan* joins when 10952 is built. Each has its
   picture (11128) and one sentence. A tile appears when its errand can be done, never as a promise.
2. **A tile asks for its files** and then shows the errand's own dialogue, the same as from the menu. A file dropped on a tile is its file. *Black Out* opens the document, because one has to see it.
3. **The end is one line, not a page**: *Written: letter-small.pdf, 1.2 MB (was 14 MB).* and four words to press: *Open · Show in Folder · Send… · Next…*. *Next…* is a short menu of errands that make sense for
   this result; the chosen one starts with it. The opened file stays what it was.
4. **What was done can be kept**: after two errands in a row *Next…* also has *Keep These Steps…*, which writes them as a task of ADR 11050. Nobody builds a workflow beforehand.
5. **The same from outside**: the system's right click on a file (11072) and `quorra --errand smaller file.pdf` lead to the same dialogue without drawing a page.

**Systems.** *Send…* is the system's own: the share sheet on macOS and Windows, the mail program's command on Linux. Where there is none, the word is not there.

**Beneath.** The dialogues are those of the errands. The document is opened by the confined worker as ever. No page is drawn, so start is the window alone; the counted start with a document does not change.

**Size.** 2 rounds in stage 4: tiles and dialogues without a document 1, the line at the end and *Next…* 1. **Scope.** None.

## Not chosen

- *All commands as tiles*: that is what *Find a Command…* is for (10751).
- *A page of offers after each errand*: one line keeps the document in sight.
- *Tiles that can be moved about*: six need no arranging.
