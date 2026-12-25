# 3329 — A document's edits and its window, read as changes

2026-12-25, `pdf-viewer-audit3329`, `round-3329` at `1c6e028a2`. A read-only audit; no code changed.

- **Subject.** Rounds 3297, 3305, 3315 and 3316 on 3289: what they do together to a document a person has open.
- **Result.** [Review 3329](../reviews/3329-a-documents-edits-and-its-window-read-as-changes-audit.md), `3329-C01` to `C07`: 0 high, 6 medium,
  1 low.
- **C01 to C04.** A page an import added is drawn, filled and saved, and is no page to the tab walk, to the page's events, to a move by
  the page's object, to the caption after an undo, or to a submission's annotations.
- **C05.** A brought page's strings named by reference are written out at each place and charged at none, so a small file can make a
  save past what memory holds.
- **C06.** The script realm is never told that a field went away with its page.
- **C07.** Usage rights that do not grant new pages are not withdrawn by a save that adds them.
- **Held.** The save that does not copy the file, the serial of a kept picture, and undo and redo over both.
- **Question.** None.
- **Not covered.** What the review lists as not read, and the subjects of the rounds that built at the same time.
- Five fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
