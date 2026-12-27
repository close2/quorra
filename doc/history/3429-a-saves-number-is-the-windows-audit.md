# 3429 — A save's number is the window's own, read by somebody else

2026-12-27, `pdf-viewer-audit3429`, `round-3429` at `5915f1250`. A read-only audit; no code changed.

- **Subject.** Round 3416's item 0 (`0d411d1e0`), which mends review 3419, with ADRs 10618 and 10619, and its join with round 3405.
- **Result.** [Review 3429](../reviews/3429-a-saves-number-is-the-windows-audit.md), `3429-C01` to `C05`: 0 high, 1 medium, 4 low. The patch may be
  gated as it stands.
- **C01.** After a restart a note opened by a click loses its editor, and a field that is not on the answer's page loses its control. The
  text is kept; the letters typed next go to the page.
- **C02, C03.** Separators are still written over in the Windows window's fields of several lines and in Qt's free text editor.
- **C04.** Qt and C compare what is typed with the last answer, which is old while a change waits.
- **C05.** What a worker says in the answer to `anticipate` is not heard by the runners of scripts.
- **What held.** The save's number in every case of the brief, the number on the wire, the mask's name, the order of the join.
- **Question.** None; Q2924 is unused.
- **Not covered.** What the review lists as not read.
- Three fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
