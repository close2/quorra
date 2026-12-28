# 10842 — Save keeps the document; a clean copy forgets what was

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3459. Clauses: ISO 32000-2 §7.5.6, §7.5.8, §14.4, Annex F. Touches ADR 10158 and the notices about saving; reopens where a
save is written.

## Context

**Elsewhere.** *Save* writes over the file, *Save as* another. Nitro says why one grows and the other is smaller [N-save]. PDF-XChange lets one choose
to append always and keeps recovery files at an interval [X-saving]. **No manual read says that the appended file still holds the deleted words.**

**How it goes wrong.** A name is changed in a letter, the letter is sent, and any program that cuts the file at the earlier end shows the old name.
The other way: a signature is broken by a program that wrote the file anew. A program stops before the save.

**Better in a specialised tool.** Text editors and office programs that write to a side file and swap it in, and offer after a stop what was not
saved.

**Ours.** Every save appends, so nothing of the producer's is lost and signatures keep their bytes. It is written as `name.edited.pdf` beside the
first, never over it (`crates/viewer-host/src/saving.rs:430`, `:446`); a second save gives a second file. Edits live on over a worker's death
(`kept_edits.rs`), **not over the window's own**.

## Decision

1. ***Save*, Ctrl+S: into the same file, by an update.** The producer's bytes stand before it, so what was is always there. It is written to a side
   file, synced, and swapped in; where a file has another name on it or cannot be replaced, the present way beside it. The first time for each file
   the person is asked once: *Into this file · Beside it*, and it is a setting.
2. ***Save a copy…***, Ctrl+Shift+S: the same bytes, under a name.
3. ***Save a clean copy…***: written whole, by the batch tool's writer, without the earlier states and without what nothing leads to. Ticks: *without
   notes*, *without who and when* (10837), *without hidden layers*, *smaller pictures* (10813). It says beforehand *Signatures will not hold*, and the
   size.
4. **One sentence, where it matters**: at the first save after words, things or pages were changed or taken away: *The earlier text is still in this
   file. To send it without: Save a clean copy.* With *do not say again*.
5. ***Earlier states of this file*** in the Document panel lists the ends of its updates, each to be opened read-only, as signed ones are already
   (`crates/viewer-host/src/keys.rs:538`).
6. **After a stop**: the log is written to a private place a few seconds after each edit, bound to the file by its length and digest, and offered at
   the next opening. It is deleted at the save. A switch turns it off, since it holds what was typed.

**Systems.** Swapping a file: a rename on Linux and macOS, `ReplaceFile` on Windows; a Flatpak may write only through the descriptor it was given.

**Beneath.** All writers exist. **Size:** 1 round for 1 and 2, 1 for 3 to 5, 2 for 6.

**Scope.** `CLAUDE.md` asks for "§7.5.6's incremental update" for what a user does; a clean copy is the optimiser's output, in scope.

**Left to the owner.** **Writing into the original at all**: it has been a promise until now that the program never does.

## Not chosen

*Saving as one works*, without being asked: people find their original changed. *A clean copy as the default*: it breaks signatures and takes long.
