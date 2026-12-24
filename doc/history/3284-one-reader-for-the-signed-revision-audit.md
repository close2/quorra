# 3284 — One reader for the signed revision

2026-12-24, `pdf-viewer-audit3284`, `round-3284` at `edf440701`. A read-only audit; no code changed.

- **Subject.** Round 3273's patch: how a signed file's two states are compared, what a redaction leaves in the file, and by which
  routes a value reaches a signature field.
- **Result.** [Review 3284](../reviews/3284-one-reader-for-the-signed-revision-audit.md), `3284-C01` to `C11`: 5 high, 4 medium,
  2 low.
- **The first to fix.** C01 to C03: a file certified against every change is read as unchanged, though its page shows something else.
  An object's reading depends on what was read before it, a page tree without `/Kids` is judged otherwise than the page reader
  judges it, and a damaged font table is drawn from the last header in the file.
- **Redaction.** C04 and C05: an annotation on a layer that is off, and the image seen through a Type 3 glyph in `1 Tr`, stay in the
  file and nothing says so.
- **Cost.** C06 and C07: nested streams cost the square of the file, and the object streams held are not counted.
- **Locks and fields.** C08: a locked field leaves the view with its page or layer. C09: a text field of the same name writes over a
  signature.
- **Question.** None.
- **Not covered.** Image codecs and path cutting in the redaction, the ledger rows, and the policy verdicts.
- Three fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
