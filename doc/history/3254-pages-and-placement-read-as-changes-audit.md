# 3254 — Pages and placement, read as changes

2026-12-23, `pdf-viewer-audit3254`, `round-3254` at `5056fd4a0`. A read-only audit; no code changed.

- **Subject.** Two rounds of train S: 3209 (a page keeps its own geometry) and 3241 (a PDF/A conversion is not refused for where a
  thing is written).
- **Result.** [Review 3254](../reviews/3254-pages-and-placement-read-as-changes-audit.md), `3254-C01` to `C04`: 0 high, 3 medium,
  1 low. Nothing holds the train.
- **The one to fix first.** The converter numbers what a file wrote inside its parent, and then discards the numbering where the
  pass itself answered a finding: a file with no `/ID`, or with one direct font on two pages, is refused as before.
- **Also found.** A direct page whose own entry states nothing loses the inherited one in a rebuild; a page object listed twice goes
  twice when one is deleted; a bound of 64 ancestors is reached in silence.
- **Question.** None.
- **Not covered.** The teaching diffs, and parts of four content-stream modules outside their diffs; the review lists them.
- Three fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
