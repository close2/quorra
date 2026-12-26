# 3375 — Every difference placed or reported, read by somebody who did not write it

2026-12-26, `pdf-viewer-audit3375`, `round-3375` at `19858092e`. A read-only audit; no code changed.

- **Subject.** Round 3363 (`5415f45a3` and `19858092e`), ADRs 10378 to 10386, which answer review 3362.
- **Result.** [Review 3375](../reviews/3375-every-difference-placed-or-reported-audit.md), `3375-C01` to `C11`: 0 high, 7 medium, 4 low.
- **C01, C02.** A second seal of one signature is not counted where it has the NoView flag or leaves out `/Subtype` or `/Rect`, and it shows.
- **C03 to C06.** Honest changes refused: a lock named by reference, several items chosen in a list, a button's icon, a file attached at level 3.
- **C07.** A lock does not follow the script its field runs when pressed.
- **C08, C10.** Two sentences that are not true of what happened.
- **C09.** The table of updates asks only one direction.
- **C11.** A certification taken out by an update without `/Prev` still leaves the report.
- **Held.** The rule of ADR 10378 for what it was tried with, the trailer's own subjects, the four answers on lists, and the bounds.
- **Gating.** The patch may be gated as it stands; nothing found is newly permitted by it.
- **Question.** None; Q2872 was not used.
- **Not covered.** What the review lists as not read.
- Three fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
