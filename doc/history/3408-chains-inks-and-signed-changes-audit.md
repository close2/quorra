# 3408 — Chains, inks and signed changes

2026-12-27, `pdf-viewer-audit3408`, `round-3408` at `33db7658b`. A read-only audit; no code changed.

- **Subject.** Rounds 3391 (`73e881f99`), 3396 (`0c26da5d4`) and 3395 (`33db7658b`), with their ADRs.
- **Result.** [Review 3408](../reviews/3408-chains-inks-and-signed-changes-audit.md), `3408-C01` to `C06`: 0 high, 1 medium, 5 low.
- **C01.** One unread entry in a producer's map switches ADR 10514 off, and the report says nothing.
- **C02.** A last update's damaged array is passed over for an earlier update's object, and no change is reported.
- **C03, C04.** A long chain of maps is read again for each font, and an image's space is parsed again at each mark under an unread intent.
- **C05, C06.** Two sentences that are not so: object numbers in a file written whole, and which profile replaced a destination.
- **Doubts.** Each doubt of the three drafts has its verdict in the review.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Five fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
