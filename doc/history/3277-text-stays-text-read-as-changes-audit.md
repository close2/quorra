# 3277 — Text that stays text in the archive, read as changes

2026-12-24, `pdf-viewer-audit3277`, `round-3277` at `a25077cb6`. A read-only audit; no code changed.

- **Subject.** Round 3258 of train U: a font no rewrite repairs is written from the outlines the window drew, ADRs 9901 to 9903 and
  9921 to 9924.
- **Result.** [Review 3277](../reviews/3277-text-stays-text-read-as-changes-audit.md), `3277-C01` to `C08`: 2 high, 4 medium, 2 low.
  The two high ones hold the train.
- **The first to fix.** A code nobody names is written into `/ToUnicode` as the character of its own number, and the file claims Level
  U. The check against that never acts. Files round 3258 kept show it, so part of its gain at 2u is not one.
- **The second.** A character shown only past the survey's bound on content has no glyph and no text in the archive, and nothing
  names it. The same hole stands in the older embedding routes.
- **Also found.** Glyphs the window could not draw go unnamed; a redrawn font lacks the characters of a field value the conversion lays
  out; some ways out give no reason; two bounds on work multiply.
- **Question.** None.
- **Not covered.** Whether each ledger row's status still holds, and the parts of large files the review names.
- Three fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
