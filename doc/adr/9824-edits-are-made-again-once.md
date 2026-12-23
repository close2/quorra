# 9824 — Edits are made again once

Status: accepted. Session 3234. `doc/questions/A2670`. Depends on ADRs 0734, 9821.

## Decision

**1. A worker that dies while it is being sent the list is replaced by one that is not.** The window names the edits, eight at
most and then a count, its title says the loss, and the list is empty. A worker that dies before the document opened was sent
nothing, so the list is still owed; the three starts in a row of `Resuming` bound that.

**2. The exchange the dead worker did not answer is sent as well, last.** The answer says the commands the window sent, and an
idle worker's death is only found by the next command, which is then not at fault. Where that command is what ends workers, the second
death takes every edit with it. Leaving it out would save the others in that case and lose the last edit in the other.

Neither way makes an edit twice: the worker that may have carried it out is gone, and its log with it. `viewer-host`'s
`edits_made_again` shows it for every kind of edit, by the bytes a save writes then and after two undos and two redos.

**3. It is sent under the reader's own levels**, because nobody has said yes to it (ADR 9825). An edit somebody did say yes to is in
the list.

**4. The page and the budget of a restart do not move while the list is sent**: a frame between two of its exchanges is where an
edit was made.
