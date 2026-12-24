# 3285 — Two rounds of written fixes, read as changes

2026-12-24, `pdf-viewer-audit3285`, `round-3285` at `360a5bf10`. A read-only audit; no code changed.

- **Subject.** Round 3261 of train U: the patches written by rounds 3255 and 3259, ADRs 9910 to 9913 and 9925 to 9934.
- **Result.** [Review 3285](../reviews/3285-two-rounds-of-written-fixes-read-as-changes-audit.md), `3285-C01` and `C02`: 0 high,
  2 medium, 0 low. Nothing holds the train.
- **C01.** An import that replaces the primary of a comment group deletes the others of the group, which ADR 9912 says it does not.
- **C02.** The writer looks for `startxref` in the last 2048 bytes where the reader looks through the file, so a file that opens cannot
  be saved. The new list of refusals gives a reason the file's bytes contradict.
- **Question.** None.
- **Not covered.** The teaching documents, the ledger rows against their clauses, RFC 8011's text, and the reasons of the files listed
  as rebuilt by scanning.
- Two fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
