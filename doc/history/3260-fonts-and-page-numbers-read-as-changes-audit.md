# 3260 — Fonts and page numbers, read as changes

2026-12-23, `pdf-viewer-audit3260`, `round-3260` at `8b526fe3d`. A read-only audit; no code changed.

- **Subject.** Round 3214 of train T: fourteen font and page findings fixed, ADRs 9709 to 9716.
- **Result.** [Review 3260](../reviews/3260-fonts-and-page-numbers-read-as-changes-audit.md), `3260-C01` to `C06`: 0 high,
  4 medium, 2 low. Nothing holds the train.
- **The one to fix first.** Redaction does not read three entries written as reals that the reader now reads, so an alternate
  description or a pattern cell's text stays in a redacted file and nothing says so.
- **Also found.** Page assembly carries a real structure key into a renumbered tree; the converter shows an annotation hidden by
  `/F 2.0`; a font written directly in the resources is compared whole for every string shown; number trees take no real key; a
  nested `/ActualText` keeps a word break.
- **Question.** None.
- **Not covered.** The teaching diffs, some of the font tests, and most of the converter; the review lists them.
- Five fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
