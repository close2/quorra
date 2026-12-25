# 3320 — A scroll's mends, read before they are gated

2026-12-25, `pdf-viewer-audit3320`, `round-3320` at `ae1d0695d`. A read-only audit; no code changed.

- **Subject.** Round 3313's mends of round 3307's draft, with ADRs 10139 to 10142, 10154 and 10155.
- **Result.** [Review 3320](../reviews/3320-a-scrolls-mends-audit.md), `3320-C01` to `C06`: 1 high, 4 medium, 1 low.
- **C01, high.** Of several keys typed in quorra while the third read is out, only the last is kept.
- **C02, C03, C06.** An edit that waits is lost unasked at a close; a long zoom over a tiling still shows no new picture in quorra; a
  scroll stands still behind a pointer move that waits.
- **C04, C05.** The margin's price is taken from the sharp pass, and the margin has no benchmark.
- **Review 3312's eight.** Seven are mended; C04 is mended for the reading of the page and brings 3320-C01 and C03.
- **The render thread.** No sequence was found that leaves a page unsharpened or the thread waiting for ever.
- **Advice.** Do not gate as it stands. Mend the reads that must land, leave the margin (item 5) out, keep items 1 to 4.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Two fix groups; they share no source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
