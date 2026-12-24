# 3295 — The signed files and the redaction, read as changes

2026-12-24, `pdf-viewer-audit3295`, `round-3295` at `d9c4ea820`. A read-only audit; no code changed.

- **Subject.** Round 3269's commit: what a changed signed file is said to be, what a redaction leaves in the file, and what a hostile
  file costs both.
- **Result.** [Review 3295](../reviews/3295-the-signed-files-and-the-redaction-read-as-changes-audit.md), `3295-C01` to `C05`: 1 high, 3 medium, 1 low.
- **The first to fix.** C01: an object stream that holds its own parameters reads two ways. An update that restates all its members is
  ranked from the reading the signer did not see, so a page with other content passes as unchanged at level 1.
- **Locks.** C02: a locked field leaves the view with the layer its appearance stream names.
- **Cost.** C03: finding how far each object reaches searches the rest of the file for each stream without a length that holds.
- **Redaction.** C04: an annotation drawn in part stays, and the part nobody drew is not named. The match on a pattern's type, joined by hand,
  is right.
- **The verdicts.** The three that turned against a file are right by the clause, read in the files' bytes. The forged time-stamp's
  rows pass without the fix; the genuine one's does not (C05).
- **Question.** None.
- **Not covered.** Image codecs and path cutting in the redaction, and the ledger rows.
- Five fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
