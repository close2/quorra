# 10759 — What the program has to say stands in one line above the page

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Follows ADRs 10900 (signatures) and 10843 (editing a signed document). Touches the notices of ADR 4140's table. Built by ADRs 11213, which puts
what was done before a warning, and 11214.

## Context

**Elsewhere.** PDF-XChange has an information bar above the page and a list of which eight messages may stand there. Papers shows a banner, *Document
has been digitally signed*, with a button. Okular can tell of embedded files, forms and signatures. Acrobat and Foxit have settings against messages
from the maker ([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** Not found as a complaint. By thought: several lines push the page down while one reads; a window asks before the page is seen;
a line is gone before it was read.

**Better in a specialised tool.** Not found.

**Ours.** Notices in a dialogue or card of their own, opened by *?* in the plain window, Qt and GTK, missing in WinUI. Much is said on the terminal
alone, which a person who clicked a file never sees.

## Decision

1. **One line, one message.** It has a picture, one sentence, up to two things to do, and *Hide It*. It never covers the page and never moves it: the
   page keeps its place on the screen.
2. **If there are several**, the one that needs an answer stands first and *2 more* opens the rest. The order: something the person must decide;
   something that may be wrong (a signature, a damaged file); what can be done here (a form, no text in this scan); what was done, with *Undo*.
3. **Nothing is lost.** Every line goes to *Notices*, which has the time and the longer words, and what the terminal says goes there too.
4. **What it never does**: ask before page one is seen, unless nothing can be shown without the answer (a password); stand still for something that is
   done (such lines go after eight seconds, or stay while the pointer is on them); say the same twice for one document.
5. **A form** shows *This document has fields. Highlight them · Next field*, once.
6. **It is read aloud** when it comes, and reachable by F6.

**Systems.** Windows: `InfoBar`. KDE: its message widget. GNOME: a banner; for things done, a toast. macOS: a row under the toolbar.

**Beneath.** `viewer-host` keeps the notices already; it needs an order and a kind for each. **Size:** 1 round.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*Small windows in a corner of the system*: for programs one does not have in front. *A dialogue for each thing*: it stops the reading.
