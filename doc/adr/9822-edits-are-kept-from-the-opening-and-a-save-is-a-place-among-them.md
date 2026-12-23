# 9822 — Edits are kept from the opening, and a save is a place among them

Status: accepted. Session 3234. `doc/questions/A2670`. Depends on ADRs 8415, 9821.

## Context

The answer says *since the last save*. A save here writes `name.edited.pdf` beside the document and never over it, and the new
worker opens the document. Sent only what followed the save, it would show the document without the saved half, and the next save
would write a file without it.

## Decision

**1. The list begins at the opening, and a save removes nothing from it.** What the answer asks for is a part of what is sent.

**2. A save that reached the disk is remembered as a place in the list.** The new worker knows of no save and calls everything
unsaved. The window takes the mark off while nothing has been done since that place, and puts it on at the next edit, of which the
worker says nothing. A save the disk refused moves nothing.

**3. A save asked for and not answered is said and not sent again.** It would write a file nobody is waiting for.

## Consequences

The bound counts from the opening too, so a long session reaches it although it saved. The sentence then says what helps: save,
and open the saved file.

After a restart, an undo and its redo since the save leave the mark on over work that is in the saved file. The other error, no
mark over work in no file, cannot happen.
