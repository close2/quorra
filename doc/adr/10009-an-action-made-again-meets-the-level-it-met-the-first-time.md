# 10009 — An action made again meets the level it met the first time

Status: accepted. Session 3280. Draft 3278's doubt 1. Amends ADR 9825 rules 1 and 6, and ADR 9940. Clauses: ISO 32000-2 §12.5.3 Table 167,
§12.6.3 Table 197, §8.11.4.3 Table 99. Code: `kept_edits::{meanwhile, let_through, Told, Kept::placed_under}`,
`KeptEdits::the_press_was_held`, `viewer_core::A_READ_ONLY_PRESS`.

## Context

After a restart the kept edits were sent with every level of the reader's off. A markup is made again as the drag that chose its text, so
the press at its start runs again. ADR 9940 stopped what that press could do outside the document. Inside it, two levels had been asked:

- at `on` a read-only annotation answers no pointer (ADRs 3413, 4007). With the levels off it did, so a form reset the reader's level had
  withheld was done, and the values were gone;
- a script switches a locked layer only at `off` and `warn` (ADR 8103). With the levels off, the script of a commit made again switched it.

And at `ask`, a press on a read-only annotation is held whole behind the question (ADR 4177). It chooses no text, so the markup after it
marked nothing. The window did not know that, kept the markup, and the restart made one that had never been there.

## Decision

1. **What an edit is measured against is done again at the levels it was done at.** Each kept edit carries the reader's levels, the
   document's departures included, from when its selection or its page was made, which may be other levels than the edit's own.
2. **The edit itself is sent with the levels off**, as before: it was let through, or its question was answered yes, and is not asked
   about twice. The level for locked layers stays the one it had, since a script of its commit is no edit of the person's.
3. **No question is put while the list is sent.** What was done at `ask` with no question is done; what was asked about is either in the
   list by its yes or not there. Media handed over is stopped by ADR 9940 whatever its level is.
4. **A press the viewer held or passed over begins no selection** in the window's account either. The one before it stands.
5. **The edit nobody answered is judged by the reader's levels now**; only its drag goes at the levels of the drag.

## Consequences

What a yes to a held press released is not made again: it is no command of the window's (ADR 9825), and the sentence at the end says so.
