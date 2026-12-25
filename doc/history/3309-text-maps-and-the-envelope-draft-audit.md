# 3309 — The draft on text maps and the envelope, audited

2026-12-25, `pdf-viewer-audit3309`, the draft of round 3300 (`2dd8baa68`, local) on `975a02a2b`. A read-only audit; no code changed.

- **Subject.** The draft that answers review 3296, with ADRs 10098 to 10101, 10103 and 10104.
- **Result.** [Review 3309](../reviews/3309-text-maps-and-the-envelope-draft-audit.md), `3309-C01` to `C07`: 1 high, 2 medium, 4 low.
- **The patch is not to be gated as it stands.** A registered collection's own placeholder counts as a character the file states:
  U+FFFD is written with no loss named, or a document is refused that converted before (C01).
- **The new gate over real files** cannot fail on two of its three conditions (C04).
- **The embedded face, its licence and the envelope** gave no finding in the code.
- **The draft's doubts.** All eight have a verdict in the review. N1, N2 and N3 are confirmed and stay the queue's; N2 should be high.
- **Question.** None.
- **Not covered.** The files the review names under *Read and not read*.
- Two fix groups, which share no file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
