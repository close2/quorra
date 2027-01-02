# 11722 — A document that keeps asking is stopped in every native window

Status: accepted and built in the shared code of the native windows. Extends ADR 10445 and ADR 10654. Session 3562.
Clauses: none.

## Context

A document can answer each answer of a person with its next question: a script that alerts without end, or a worker that a document has taken over. Each question is a dialogue that holds the window, so no tab can be saved. ADR 10445 has the
rule for it: after three in a row the window asks first whether the document may go on. Only the two confined windows had it. The ordinary windows had none, in one process as over workers.

## Decision

**The rule stands where the dialogues are put up**, `PresentationPump`, and so in the GTK, the Qt and the C window alike. It counts for each document by itself: a second document's question is not the first one's.

- A password is not counted. It has an end of its own after three tries.
- What the window asks for itself, and what the person asked for, such as closing with unsaved work, is not counted.
- A no answers all that waits of that document with no. What a script asks stays answered no until the tab is closed. Other questions may come again after the person has done something in the document.
- Not more than sixteen wait. The next is answered no, and said.

**What counts as something the person did**: a press on the page, words typed, Enter in a field, a row of the side panel, a command chosen in a menu, and in the GTK window a key. A field that loses the keyboard to a dialogue is none
(ADR 10654), and neither is a key that is held down.

## What is left

The Qt and the C window do not count a key by itself, because they do not say there whether it is held down. A person who works by keys alone is asked once more than needed. `quorra`'s own window puts up its questions by
itself and has no such limit yet.
