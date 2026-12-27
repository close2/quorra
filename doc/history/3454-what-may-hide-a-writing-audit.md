# 3454 — What may hide a writing, read by somebody else

2026-12-27, `pdf-viewer-audit3454`, `round-3454` at `9aeaa1400`. A read-only audit; no code changed.

- **Subject.** Round 3444's first half (`9aeaa1400`), which mends 3446-C01 to C04.
- **Result.** [Review 3454](../reviews/3454-what-may-hide-a-writing-audit.md), `3454-C01` to `C08`: 5 high, 1 medium, 2 low.
- **C01 to C05.** Five more ways to have a signed file with another text in it told as unchanged. All are older than the patch: a readable writing
  the document's scan stepped over, one in an object stream, a generation number spelled wrong, a comment of the object found, and a signed file
  whose own entry was off.
- **C06.** Each object off its entry walks every `obj` behind a comment.
- **C07, C08.** The ADR's wording, and parts of the scan no test holds.
- **Held.** What the scan says is a string or a comment, review 3446's four ways, and honest updates.
- **Landing.** The patch may be gated as it stands; the highs go to the next round in this crate.
- **Question.** None; Q2945 is unused.
- **Not covered.** What the review lists as not read.
- One fix group.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
