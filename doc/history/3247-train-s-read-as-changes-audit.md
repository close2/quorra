# 3247 — Train S, read as changes

2026-12-23, `pdf-viewer-audit3247`, `round-3247` at `4c5c290ea`. A read-only audit; no code changed.

- **Subject.** The first two rounds of train S: 3233 (a named loss is a warning, and four answers of the converter) and 3227 (the
  panels show the document in front, and a search ends).
- **Result.** [Review 3247](../reviews/3247-train-s-read-as-changes-audit.md), `3247-C01` to `C06`: 0 high, 2 medium, 4 low.
  Nothing holds the train.
- **The one to fix first.** In the `quorra` window with a continuous layout, a word found at the top of a page turns the page back,
  and the next Enter finds the same word again.
- **Also found.** Qt and GTK show no outline on leaving full screen where the document asks for it; a files list that is stale after
  an undo; an outline that loses its place on some page turns; two edges of the converter's new losses.
- **Question.** None.
- **Not covered.** The teaching and documentation diffs, `quorra.h`, and some small test changes; the review lists them.
- Five fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
