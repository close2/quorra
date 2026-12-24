# 9942 — The confined GTK window says when page one is on the screen

Status: accepted. Session 3264. Review 3263 finding C12. Depends on ADRs 1044, 1602, 1750, 2969, 9939. Clauses: ISO 32000-2
§12.6.4.17, §12.8.3.4.5. Code: `viewer_host::report::Due`, `ConfinedWindow::ask_what_it_owes`, `Open::report`.

## Context

Every window sends `Command::Presented` and `Command::Report` after a document's first frame, but not this one. No script of a document
runs before its opening sequence has (ADR 1750), so no script ran in this window at any level, a button's included, and nothing said
what the signatures come to.

## Decision

1. **The window sends both, once a document, when a page of it is drawn.** Not over a page left on the screen while another worker
   opens the file.
2. **The reader's level decides whether the scripts run**, and it is `off` by default, as in every window.
3. **A new worker is told that the document was presented** (ADR 9939), so its opening scripts run once in it, ahead of the edits, and
   the report is not said again.
4. **A document's report is said once by the viewer itself.** `Presented` also raised it for a PAdES signature (ADR 2969), so in every
   window such a document's report was said twice. The one that comes second is now left out.

## What it uncovered in the window

Commands now go out behind page one that no gesture caused, so a gesture can wait behind one. Two answers were read as if nothing could:

- the text of a free text annotation just drawn, and the list of attached files to remove from, were asked for beside whatever went
  out first. Answered ahead of the edit, the answer was "none", and no editor or list came up. They are asked for once nothing is held;
- a command that changes the accessible tree had the tree read although nobody was listening, against ADR 8568. It now marks what was
  spoken as out of date, and the next listener has it read.
