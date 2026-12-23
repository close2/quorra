# 3245 — The profiles round, read as changes

2026-12-23, `pdf-viewer-audit3245`, `round-3245` at `ea7ccbbac` (round 3240). A read-only audit; no code changed.

- **Subject.** Round 3240: what a profile is, `as-if-printed` renamed `at-least-a-scan`, and every shipped profile's answers.
- **Result.** [Review 3245](../reviews/3245-the-profiles-round-read-as-changes-audit.md), `3245-C01` to `C06`: 1 high, 3 medium,
  2 low. Only one low is new with round 3240; the others are older answers its definition of a profile now contradicts.
- **The high one.** At the lowest bar a page holding an LZW inline image is photographed and loses its text, though the converter
  has a rewrite that loses nothing and `as-shown` uses it. It is no reason to hold the train, which did not cause it.
- **Also found.** The lowest bar embeds other letters than the window drew; a visible annotation with `/F 256` is removed or refused;
  `state-every-loss` removes annotations it could keep; comments that say what the converter no longer does.
- **Question.** Q2746: may the lowest bar embed the face the window drew?
- **Not covered.** `statement.rs`, the overprint and supplied-press code, and most of `rewrite.rs`; the review lists it.
- Four fix groups; F1 and F3 share no file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
