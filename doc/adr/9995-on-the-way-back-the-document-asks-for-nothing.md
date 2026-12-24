# 9995 — On the way back a document asks for nothing

Status: accepted. Session 3278. Review 3276 findings C04, C05 and C06. Amends ADRs 9939 and 9940. Clauses: ISO 32000-2 §12.6.4,
§12.6.3, §12.11.6. Code: `kept_edits::{ComingBack, Phase}`, `KeptEdits::withholds`, `Viewer::answer_arriving`, `Arriving::{reopened, view}`.

## Context

A document opened again in a new worker runs its open action, its opening scripts and its pages' actions once more. ADR 9940 withheld
what would leave the document only while the list of edits was sent. Two moments were outside that:

- the reopening itself, where an open action could follow a link or ask for a file the person had already answered about;
- the drag that chooses a markup's text again for an edit that was never answered. It went out behind the list, with nothing withheld.

A third thing was lost on the way: with processing at `ask`, a document whose `/Requirements` this program does not meet waits for an
answer before it is admitted. `Command::Reopened` and `Command::View` came while it waited, found no document and were dropped. Its
opening sequence then never ran, and the page was not the one the reader had.

## Decision

1. **From the reopening until the reader's view is back, no event that would take the window outside the document is passed on.** The
   way back ends when the document is open and the exchange that restores the view is answered. What a document asks for after that is
   the reader's doing again.
2. **An unanswered edit's drag goes in an exchange of its own, under the same rule**, and the edit itself after it.
3. **What is said of a document waiting for §12.11.6's answer is held beside it, and done when it is admitted.** Where the answer is
   no, it goes with the document.

## Consequences

A document that opens an address by itself at every opening does so once a sitting, not once a worker.
