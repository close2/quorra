# 10760 — Without a document the window shows the last ones and *Open…*

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Follows ADR 10978 (what is remembered, and asking first). Built by ADRs 11405, 11443
and 11488, with point 4 as ADR 11130 has it, and the pictures of point 1 by [11536](11536-the-last-files-each-with-a-small-picture-of-its-first-page.md).

## Context

**Elsewhere.** A start page with recent files in Acrobat (beside storage, agreements and recommended tools), Foxit, Nitro and SumatraPDF, whose files
there can be pinned and removed from the history. Papers and Evince: neither found; a review counts it as a lack
([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** By thought, not from a page read: the list shows a confidential name while somebody looks on; a file that was moved stays in
it.

**Better in a specialised tool.** SumatraPDF: the list and nothing else.

**Ours.** Nothing: started without a file, a window has nothing to show, and nothing is remembered.

## Decision

1. **It shows when there is no document**, never before one that was asked for. Large: *Open…* and the place to drop a file. Beneath: the last
   documents with picture, name, folder and day.
2. **It obeys 10978**: remembered only after a yes; *Forget This File*, *Forget All*, and *Do not remember* beneath the list. A document opened with a
   password shows no picture.
3. **A file that is gone** is dimmed, with *Look for It…* and *Forget This File*.
4. **A few errands need no open document** and stand beneath as tiles, each with its picture and one sentence: which, and what follows them, is ADR 11130. Nothing else: no offers, no news, no account.
5. **Closing the last tab** leads here where the system keeps a window (macOS). On Windows, KDE and GNOME the window goes with its last document, as
   it does today, unless it was started without a file.
6. **The system's own list is fed too**, only with the yes of 10978. *Show in File Manager* leads to the folder of the open document; a tab dragged
   out becomes a window.

**Systems.** Windows: the list on the taskbar button. macOS: *Open Recent*, and no start page unless a window is open. GNOME and KDE: the desktop's
list of recent files.

**Beneath.** 10978's store. The pictures are drawn by the confined renderer when the document is open, never by reading files for this page. **Size:**
1 round after 10978.

**Scope.** None. Principle 2 is kept: with a document asked for, nothing of this is read.

**Left to the owner.** Nothing beyond 10978's question.

## Not chosen

*Opening the last documents again by itself*: a choice in the settings of 10978, not the rule. *A file browser of our own*: each system has one.
