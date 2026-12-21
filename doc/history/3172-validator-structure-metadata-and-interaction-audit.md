# 3172 — The validator's structure, metadata and interaction rows, audited against ISO 19005

2026-12-21, `pdf-viewer-audit3172`, `round-3172` off `9a33122af` (round 3161). A read-only audit; no code changed.

- **Subject.** `pdf-archive`'s rows for file structure, metadata, interaction and the document level, and the
  converter's remedies behind them that review 3166 left unread, against ISO 19005-2, ISO 19005-4 and ISO 32000.
- **Result.** [Review 3172](../reviews/3172-validator-structure-metadata-and-interaction-audit.md), `3172-V01` to
  `V26`: 1 high, 11 medium, 14 low. The high one: a hexadecimal string longer than 64 KiB is judged on its first
  part, so a conforming signed file with much room reserved can fail.
- **Also found.** A page packet's own schema description loses to the catalog's and the converter then cuts the
  property; the trailer's values are read by no row; a signature widget on no page needs no appearance; a file
  identifier written as a reference fails.
- **The common shape.** Walks that stop at a bound and do not say so: action chains, outlines, the structure tree,
  embedded files, the last `endobj`, and five bounds the reader logs and no report prints.
- **What holds.** Every row read is asked at the editions and levels its clause binds, and the remedies read back
  what they write.
- **Not covered.** The test modules, `coverage.rs`'s sentence tables line by line, and the graphics and font rows.
- **Question.** None.
- Four fix groups with files of their own; the third shares one file with 3166's fourth.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
