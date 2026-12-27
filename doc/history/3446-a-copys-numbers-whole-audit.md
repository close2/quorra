# 3446 — A copy's numbers whole, and what is a header

2026-12-27, `pdf-viewer-audit3446`, `round-3446` at `f845e0c2a`. A read-only audit; no code changed.

- **Subject.** Round 3437 (`f845e0c2a`), which mends 3434-C01, C04 and C06.
- **Result.** [Review 3446](../reviews/3446-a-copys-numbers-whole-audit.md), `3446-C01` to `C07`: 4 high, 0 medium, 3 low.
- **C01 to C04.** A damaged newer writing of a signed object passes for text in a string, and the file is told as unchanged. The object around it is
  one this reader repaired, or is none. The code before the patch refused each of these files.
- **C05, C06.** A count of places past thirty-two, and an object reached through a link that is taken for left out.
- **C07.** Two parts of the patch have no test that fails without them.
- **Held.** Strings with escapes, streams that are objects, the lists the repairs read, and the work of the search, which is linear.
- **Landing.** The signature half may not be gated before G1 is mended, or is taken out; the converter's half may.
- **Question.** None; Q2938 is unused.
- **Not covered.** What the review lists as not read.
- Two fix groups, which share no file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
