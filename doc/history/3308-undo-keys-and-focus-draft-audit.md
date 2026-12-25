# 3308 — Undo, keys and focus: the draft of round 3301

2026-12-25, `pdf-viewer-audit3308`, `round-3308` at `1610b5ded` with the draft on it. A read-only audit; no code changed.

- **Subject.** The draft of round 3301, which answers review 3298, with ADRs 10106 to 10112.
- **Result.** [Review 3308](../reviews/3308-undo-keys-and-focus-draft-audit.md), `3308-C01` to `C12`: 0 high, 4 medium, 8 low.
- **Verdict.** The draft is not gated as it stands: C01, C02 and C04 change it first, and C03 belongs with them.
- **C01, C02.** An answer given after an undo cuts off what there was to redo, and a second question in the queue is undone with the
  commit that put the first.
- **C03.** quorra turns a box before the press commits the field, so an undo still stops inside a typing.
- **C04.** A box's action runs while the reader is asked whether the box may be turned.
- **C05 to C12.** The steps and the contract of an activation, silent or wrong cuts in a full field, and a field on top that takes no typing.
- **The join with 3297** is right by reading. The draft's seven doubts are answered in the review.
- **Question.** None. Q2811 is unused.
- **Not covered.** What the review lists as not read.
- Four fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
