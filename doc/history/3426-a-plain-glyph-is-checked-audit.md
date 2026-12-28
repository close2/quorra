# 3426 — A plain glyph is checked by one loop, read as a change

2026-12-27, `pdf-viewer-audit3426`, `round-3426` at `c9b40883c`. A read-only audit; no code changed.

- **Subject.** Round 3407 (`c9b40883c`), with ADR 10578 and what it amends in ADR 10425.
- **Result.** [Review 3426](../reviews/3426-a-plain-glyph-is-checked-audit.md), `3426-C01` to `C04`: 0 high, 1 medium, 3 low.
- **C01.** The loop in front of the walk has no bound, so a hostile font's glyph costs its length to check. One comparison mends it, and it
  should be there before the patch lands.
- **C02, C03.** A glyph that ends without `endchar` and leaves two numbers, and `rlinecurve` or `rrcurveto` with a count they have no form for, are drawn
  wrong unsaid. Both are older than this commit.
- **C04.** The test of whose encoding is read in one pass compares nothing with nothing.
- **Held.** The loop and the walk give one answer for every byte value, and the encoding read in one pass gives the answers the search gave.
- **Question.** None; Q2921 is unused.
- **Not covered.** What the review lists as not read. The ADR's counts were not made again.
- Three fix groups; G2 follows G1, with which it shares `embed/reach.rs`.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
