# 10842 — Save keeps the document; a clean copy forgets what was

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3459. Clauses: ISO 32000-2 §7.5.6, §7.5.8, §14.4, Annex F. Touches ADR 10158 and the notices about saving; reopens where a
save is written.
Built by ADRs 11172, 11288 to 11290, 11329, 11330, 11332; what each leaves open stands in it.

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
   file, synced, and swapped in; where a file has another name on it or cannot be replaced, the present way beside it. The first time
   the person is asked, once and not for each file: *Into this file · Beside it*, and it is a setting.
2. ***Save a copy…***, Ctrl+Shift+S: the same bytes, under a name.
3. ***Save a clean copy…***: written whole, by the batch tool's writer, without the earlier states and without what nothing leads to. Ticks: *without
   notes*, *without who and when* (10837), *without hidden layers*, *smaller pictures* (10813), *fields and notes become part of the page* (their drawn
   appearance set into the page, as ADR 1123 does it; they can then no longer be filled or answered, and it says so). It says beforehand *Signatures will not hold*, and the
   size.
4. **One sentence, where it matters**: at the first save after words, things or pages were changed or taken away: *The earlier text is still in this
   file. To send it without: Save a clean copy.* With *do not say again*.
5. ***Earlier states…*** in the Document heading (ADR 11071) lists the ends of its updates, each to be opened read-only, as signed ones are already
   (`crates/viewer-host/src/keys.rs:538`).
6. **After a stop** what was not saved is offered again: ADR 10983.

**Systems.** Swapping a file: a rename on Linux and macOS, `ReplaceFile` on Windows; a Flatpak may write only through the descriptor it was given.

**Beneath.** All writers exist. **Size:** 1 round for 1 and 2, 1 for 3 to 5; 6 is counted in ADR 10983.

**Scope.** `CLAUDE.md` asks for "§7.5.6's incremental update" for what a user does; a clean copy is the optimiser's output, in scope.

**Answered** (`doc/questions/A2948`). Yes, into the opened file, asked once for each person (item 6).

**In charge.** This ADR for saving. Recovery is ADR 10983, the list of earlier states ADR 11071, what else a file tells ADR 10956; a *damaged* file is
ADR 11065 and has nothing to do with saving.

## Not chosen

*Saving as one works*, without being asked: people find their original changed. *A clean copy as the default*: it breaks signatures and takes long.
