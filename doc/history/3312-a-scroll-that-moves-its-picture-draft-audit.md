# 3312 — A scroll that moves its picture, the draft

2026-12-25, `pdf-viewer-audit3312`, `round-3312` at `c8b400fb2`. A read-only audit; no code changed.

- **Subject.** The draft of round 3307 (`c8b400fb2` on `6d02dfe7d`), with ADRs 10138 to 10142, before it is gated.
- **Result.** [Review 3312](../reviews/3312-a-scroll-that-moves-its-picture-draft-audit.md), `3312-C01` to `C08`: 3 high, 3 medium,
  2 low. The patch should not be gated as it stands.
- **C01.** The margin is drawn straight after each scrolled frame, and on a heavy page the next real frame waits for it.
- **C02.** A scroll inside the margin sends no job, so the thread takes it for rest and starts the sharp pass.
- **C03.** After a zoom, quorra shows a page with a tiling or a zoom-dependent layer from its old list while it is read again.
- **C04, C06.** A page can stay unread while the ink keeps changing, and one can be read on the window's thread behind a waiting tick.
- **C05, C08.** The margin covers the retained picture of a page coming on, and differs in smoothing from the sharp picture.
- **C07.** ADR 10139 says an edit waits; the code carries it out at once.
- **The draft's doubts.** The loosened assertion of ADR 10141 is needed. The margin's missing present test and its hold on the thread
  are real.
- **Tests.** No recorded red run for the margin's, and none of the tests covers quorra's own loop.
- **Question.** None. Q2806 stays open.
- **Not covered.** What the review lists as not read.
- Two fix groups; no file is in both.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
