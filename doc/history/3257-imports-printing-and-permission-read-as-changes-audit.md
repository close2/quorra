# 3257 — Imports, printing and permission, read as changes

2026-12-23, `pdf-viewer-audit3257`, `round-3257` at `7e3a63e0c`. A read-only audit; no code changed.

- **Subject.** Two rounds of train S: 3244 (an import leaves typed text alone, and a reversed job prints the pages chosen) and 3230
  (what a person allowed reaches the document it was asked for).
- **Result.** [Review 3257](../reviews/3257-imports-printing-and-permission-read-as-changes-audit.md), `3257-C01` to `C05`: 0 high,
  2 medium, 3 low. Nothing holds the train.
- **The one to fix first.** An FDF field's rich text is decoded before it is charged to the file's allowance, and is charged by what
  is left of it. A text of language escapes alone is charged nothing, so sixty-five thousand fields may each decode it.
- **Also found.** Every reply to a file attachment decodes the attachment's whole text; quorra's own window loses a held list, lets a
  file that arrives stop a print, and keeps a yes past the file that asked.
- **Question.** None.
- **Not covered.** The ledger and teaching diffs, and files outside the changes and their callers; the review lists them.
- Three fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
