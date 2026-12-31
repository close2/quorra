# 11536 — The last files each with a small picture of its first page, kept beside the list and never without it

Status: accepted, 2026-12-31. Builds the pictures of point 1 of ADR [10760](10760-without-a-document-the-window-shows-the-last-ones-and-open.md).
Code: `crates/viewer-host/src/remembered/pictures.rs`, `Viewer::first_page_of`, and the start page of each window.

## The question

A person knows a document by its first page sooner than by its file name. ADR 10760 asks for the picture and leaves open where it is kept, when it is made and which documents have none. Whatever it is, it
is a piece of a person's document that stands on the disk after the document was closed.

## Decision

1. **One small file for each remembered document**, in the directory `files.pictures` beside `files.txt` (ADR [11402](11402-the-last-files-are-one-small-file-written-after-a-yes.md)), which only its owner can
   read. It holds the picture's size and its colours and is named by a sum over the document's path. A picture is 54 by 72 logical pixels at most and is kept at twice that, 46 668 bytes at most: fifty
   documents hold 2.3 MB.
2. **It is there only as long as its line in the list is.** It is written under the list's own lock, for a document that is in the list at that moment. A document that is forgotten, pushed out by the
   fiftieth, or gone from its place loses its picture in the same step, the picture first; so a program that is stopped between the two leaves a line without a picture and never the other way round.
   *Forget All Files* takes all of them.
3. **With *Do Not Remember Files* there is none**, and choosing it takes away those there are. The list itself stays until it is forgotten, as before: it is names, and the pictures say more.
4. **An encrypted document has none**, whether it asks for a password or not, and one that became encrypted loses its old picture. What somebody locked is not left lying open beside it. That includes the
   documents which only carry restrictions: a person cannot tell those apart in the list, and this is the side that keeps less.
5. **It shows the first page as the file has it when it is opened**, without anything typed or changed in the window: that belongs to the document until it is saved.
6. **It is made once the page is on the screen**, a second after the document was opened, on a thread of its own, one document after another. Ten seconds is the limit for a page; past it there is no
   picture. Closing the window or switching the remembering off stops it. The launch has no part in it.
7. **The start page stands before any picture is read.** GTK, Qt and Windows then read one at a time between two drawings; the window that draws itself reads them in one go after its first
   drawing. No document is opened for it, and a picture that is broken, too large or missing leaves the plain page that stood there.
8. **A screen reader is told nothing of the picture**: the name beside it says it.

## What this leaves

A window whose document is read in a confined process remembers no files, and so has no pictures. *Open Recent* in the menu has names alone, as a menu line has no room for a page.

## Not chosen

*Drawn anew whenever the start page is shown*: it would open up to fifty documents before a person chose one, and CLAUDE.md § 2 forbids it. *The system's own store of small pictures*: other programs read it, and
forgetting a file here would not reach it. *PNG*: a decoder for a file of 47 kB that only this program writes and reads.
