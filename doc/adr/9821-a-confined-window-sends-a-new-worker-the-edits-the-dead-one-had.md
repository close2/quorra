# 9821 — A confined window sends a new worker the edits the dead one had

Status: accepted. Session 3234. Review 3170 finding C06, second half; `doc/questions/A2670`. Clause: ISO 32000-2 §7.5.6.
Completes ADR 9568.

## Context

The edits of a confined document are a log in its worker, and a page can end a worker at any time. Both confined windows
started another, opened the file again and said the edits were lost. The owner chose that the window keeps the editing
commands it sent and sends them once to the new worker.

## Decision

**1. `viewer_host::kept_edits::KeptEdits` keeps them, for both windows.** `quorra-confined` and the GTK confined tabs hold one
for each document. Qt's window and the Windows application run their viewer in process and start no such worker, so they have
nothing to keep.

**2. What is kept is what makes the log: an edit, a commit and a cancel of a field, an undo and a redo.** They are kept in the
order sent, undo as undo, so that the redo a person still has is there too. The keyboard leaving a field commits it in the worker
with no command. Which press left it only the worker knows, so its focus is asked behind a press and a step of the keyboard, and the
list states the commit where the focus moved. A save and a print commit every field typed into, whether or not they then go ahead,
and the list states those as well. Without them an undo in the new worker would take back more than it did in the old one.

**3. Only what the worker carried out is kept.** The events of an exchange name an operation and not a command, so an edit goes
in an exchange of its own, more typing in the same field excepted. A refused edit and one declined at its question are not kept.
One allowed is kept at the place its answer gave it, although the worker died before it said so: the person has answered. What
begins a selection waits for the view it is made in, so it opens an exchange where anything but the pointer is ahead of it.

**4. A point goes with the view it was measured in.** A text box, a note, a move, a new size and an attachment on a page are
stated in the viewport's pixels, so the viewport and the view go ahead of each, and the reader's own come back at the end. A
markup is over the selection, so what selected goes ahead of it: everything on the page, or the drag.

**5. The bound is 20 000 commands or 64 MiB**, attached files counted. The list is of use only whole, because an undo counts back
through it and an annotation it made is named by the number its place gives it. So past the bound nothing is kept, which is said
at that moment. The same happens at an import of form data, which enters the worker's log and is no command of a person's, and at
a markup over a search's result, which no command states. An import ends the keeping once the worker has answered it; one the worker
died of is named, and the edits before it are made again.

**6. An exchange of the list holds at most 64 commands and 32 KiB, or one command.** The window reads no answer until it has written
the whole exchange, and a worker that waits to write its answer reads nothing, so a longer one could stop both for ever.

## Consequences

The unconfined side holds what a person typed for as long as the document is open, a password field's characters included.

Nothing is read from the dead worker. The new one is sent commands it is sent anyway, so the wire, its greeting and its
system-call set are as they were.

An edit in the GTK window no longer shares an exchange with the command behind it, which costs that command one round trip.
