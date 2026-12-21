# Q2670 — Does a confined window replay a person's edits after its worker dies?

Source: round 3170; review 3170's finding C06; CLAUDE.md principles 1 and 3.
Status: **open** — answered when `A2670-does-a-confined-window-replay-a-persons-edits-after-its-worker-dies.md` exists beside this file.

## What the round found

A confined window's edits — fields filled, annotations added, moved or deleted — live in the confined
worker, as the log beside the document. When the worker dies, `quorra-confined` and `quorra-gtk`'s
confined tabs start another and reopen the file from the disk. Every edit since the last save is then
gone. Only the terminal is told, and it is told the page and not the loss, while the window keeps its
unsaved mark. A hostile or damaged page can end a worker at any time, which is what the worker is for,
so this is an ordinary event and not a rare one.

## What the tree does meanwhile

Nothing changes until a fix round takes C06. Its first half needs no answer: the window says that the
edits are lost, and clears the unsaved mark. This question is about the second half.

## The ask

After a worker dies, what becomes of the edits a person made since the last save?

1. **The window keeps them and sends them again** (recommended). The host keeps the editing commands
   it sent since the last save, and sends them to the new worker once the file is open again. Where
   the worker dies a second time during the replay, the window stops, says which edits were not
   restored, and does not try again, so a page that ends every worker cannot loop. Cost: the host
   holds a copy of what the person typed and placed, under a stated memory bound; edits a document's
   own script made are not commands of the host and are named as not restored.
2. **The window says they are lost**, and no more. The least code; a person loses work to a fault in
   somebody else's file, and is told.
3. **The worker sends its log to the host after each edit**, and the host returns it to the new
   worker. It restores a script's edits too. Cost: a new message from the confined side that the host
   must hold and bound without trusting it, on every edit.
