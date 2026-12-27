# 3453 — A page read beside the worker's answers, read by somebody else

2026-12-27, `pdf-viewer-audit3453`, `round-3453` at `a76cb9e0c`. A read-only audit; no code changed.

- **Subject.** Round 3416 (`a76cb9e0c`): the confined worker reads a turned page on a second thread and goes on answering, with ADRs 10619 and 10620.
- **Result.** [Review 3453](../reviews/3453-a-page-read-beside-the-answers-audit.md), `3453-C01` to `C10`: 1 high, 4 medium, 5 low. The patch
  should not be gated before C01 and C02 are mended.
- **C01.** A box or a file placed on a page still being read is kept with the view of the page before, and after a restart it is made again there.
- **C02.** Behind a second turn, a pointer's move reads the new page inside its own answer.
- **C03.** Select all on a page still being read selects nothing, unsaid.
- **C04.** What a taken-over worker answers while it says it reads waits for the window without a bound.
- **C05.** A screen reader may be told the empty page and never the page.
- **C06 to C10.** The wait of one page counted to the next, a document opened under the same id, the let-go read counted nowhere, a function
  missing off Unix and Windows, four parts no test holds.
- **What held.** Typed values, saves, undo and the note's editor in every other order tried; the locks; the plain windows' core.
- **Question.** None; Q2944 is unused.
- **Not covered.** What the review lists as not read; no worker and no toolkit was run.
- Four fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
