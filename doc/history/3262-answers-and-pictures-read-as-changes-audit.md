# 3262 — Answers and pictures, read as changes

2026-12-23, `pdf-viewer-audit3262`, `round-3262` at `38f94611f`. A read-only audit; no code changed.

- **Subject.** Round 3246, of train T: an answer belongs to its site, the picture of a page is a site's last step, and a forbidden
  annotation's marks stay where the window drew them (ADRs 9869 to 9874).
- **Result.** [Review 3262](../reviews/3262-answers-and-pictures-read-as-changes-audit.md), `3262-C01` to `C15`: 1 high, 5 medium, 9 low.
- **What holds the train.** C01. Under `as-shown`, a document with a drawn `Sound` and a `TrueType` fault elsewhere is written with that
  font's pages as pictures and their text gone, though no failing site names a picture. Without the `Sound` it is refused.
- **Also found.** Two refusals where a named step could convert (C02, C03); pages that stay pictures without need (C04, C05); a
  cost without a bound (C06); four places where a profile or the remedies table says something else than the code (C11 to C13, C15).
- **Question.** None. The owner's words decide each finding.
- **Not covered.** The diffs of three small profiles and of the ledger; the mechanical test changes were looked over only.
- Four fix groups; G4 follows G3, since both want a test in one file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
