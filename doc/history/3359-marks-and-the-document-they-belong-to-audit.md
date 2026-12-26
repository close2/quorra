# 3359 — A mark and the document it belongs to, read as a change

2026-12-26, `pdf-viewer-audit3359`, `round-3359` at `47bdb9d36`. A read-only audit; no code changed.

- **Subject.** Round 3355's commit and its ADRs 10348 and 10349, read as a change.
- **Result.** [Review 3359](../reviews/3359-marks-and-the-document-they-belong-to-audit.md), `3359-C01` to `C09`: 0 high, 2 medium, 7 low.
- **C01.** A change of tab that waited is carried out after another act moved the window's front, and window and viewer stay on two documents.
- **C02.** A file that opened in a tab left behind is taken in as the front tab's, its panels with it.
- **C03.** Print, convert, save, undo, attach and a document's level still reach another file in the same tab.
- **C04.** A drag is ended by a document opening behind, and goes on into the next tab's selection. A smaller rule is proposed.
- **C05.** A print that waited before a change of tab prints nothing.
- **C06 to C08.** The confined window: its archive chooser, the order in which it learns of a new file, its note editor.
- **C09.** quorra leaves its cards, its file line and its typing up over an embedded file.
- **Held.** The counting of what drains hold, closes and saves, what waits twice, a gesture passed over, quorra's parked state.
- **The list of what acts later** was made after reading the round's, so the two are not independent.
- **Question.** None. Q2858 is unused.
- **Not covered.** What the review lists as not read.
- Two fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
