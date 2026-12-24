# 9993 — What waits in a window belongs to the document it was given for

Status: accepted. Session 3278. Review 3276 findings C01 and C02, and its open notes (b) and (c). Amends ADRs 9938 and 9940. Clauses:
ISO 32000-2 §12.3.5.1, §12.6.4.4, §12.11.6, §7.11.4. Code: `viewer_host::kept_edits::{Goes, Handed, take_what_waits_for_the_last_file}`,
`KeptEdits::{handed_again, opened, standing}`, `OpenFile::is_for_the_last_worker`, `NativeWindow::make_the_held_save`,
`presentation_pump::follow_the_files`.

## Context

A window holds things for later: an edit made while the worker is busy, an answer to a question, a password, a save, a file chosen in
a dialogue. None of them named the document it was given for. Whatever document stood in the window when the thing's turn came got it.
ADR 9938 closed one way to that, a list given up over a changed file. Others stayed open:

- the reader's yes to an embedded document's scripts was given, after a restart, to the document around it;
- an edit of an embedded document, waiting as the worker died, was made in the container, because giving the list up forgot that the
  document had been an embedded one;
- another document opening in a living worker received what waited;
- in the windows with no worker, a save held for the typing-language question saved whichever tab was in front at the answer, and a
  file chosen to attach went into whichever was in front when the chooser closed.

## Decision

**What waits is done to the document it was given for, or it is not done and the window says so.** In detail:

1. **At a restart, `Handed` says whether the document that opens is the same one.** Where it is, edits and saves wait on, a save behind
   the edits made again. Where it is not, everything about a document is taken out of the queue. Answers to the ended worker's
   questions are taken out in both cases: the new one has not asked, or asks again. A submission's answer and what was fetched for a
   signature are such answers.
2. **A save that waited is given up with the edits it would have saved, and is named beside them.** ADR 9938 let it stay, as a command
   that changes nothing. It would have written a file without them and called the work saved.
3. **When another document takes the place in a living worker, what waited for the last one is dropped and named.** What the new
   document's own opening caused is not.
4. **An embedded document's restart returns to the document around it**, and to the page the reader had there.
5. **The windows with no worker follow the same rule**: the queue behind a page's read, the save held for the language question, and
   the file chosen to attach. ADR 9743 had it for the file chosen to remove.

## Consequences

A person may have to do one thing again. The other error is a change, a consent or a password given to a document nobody meant.

In `quorra-confined` a key waiting behind an exchange is dropped as well when another document opens, where it was typed into a field or
means something done to the document. A key that only moves the reader stays, as the command it means does.

The C interface's `attach_chosen` takes a path and names no document. ADR 10011 adds the call that does.
