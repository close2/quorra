# 11718 — A link that asks for a window of its own has one over workers

Status: accepted and built. Takes the place of the sentence of ADR 11593 that `Command::Beside` is not sent to a worker. Session 3562.
Clauses: ISO 32000-2 §12.6.4.3, §12.6.4.6, Annex O.

## Context

Table 203's and Table 207's `/NewWindow` ask that the file a link names is opened in a window of its own. This program opens a tab. In one process the viewer holds both documents. Over workers each document has
a viewer in a process of its own, and the one that read the link must not read the second file: a fault the second file causes would end the first. So the link replaced the document it was in.

## Decision

**The worker of the first document says where the link leads, and another worker opens the file.** `Command::OpensElsewhere` offers the worker a name that is held by another viewer. Where the link would take it,
the worker answers `Event::ReachedElsewhere` with the link and reads nothing of the file. The seat starts a worker for the second document, tells it `Command::ReachedBy` with the link, and opens the file there, at the place the link names.

**A worker is believed about the name it was offered and about no other**, and only in the answer to that offer. The link crosses as a file name and a place. A place has at most six entries, which is what Table 149 has
at the most; anything else names no place and the file opens at its first page.

**The password of the second file is asked under its own name**, in its own tab.

## What is left

- A thread's or an embedded file's go-to in another file opens in the place of the document the link is in, and the window says so.
- A worker that ends before the file the link names was opened takes the place with it: the file opens at its first page.
