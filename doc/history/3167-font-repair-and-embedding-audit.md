# 3167 — The font repairs keep their arithmetic, and leave work and shared fonts unchecked

2026-12-21, `pdf-viewer-audit3167`, `round-3167` off `round-3161` (9a33122af). A read-only audit; no ADR.

- **Subject.** `pdf-font`'s repairs, format judges and writers, and the converter's font routes, as written
  since 2026-12-04, against ISO 32000-2 §9.6 to §9.10, ISO 19005's font clauses and the font standards held.
- **Result.** Review 3167: 18 findings, 7 high, 7 medium, 4 low. None is against the charstring, encoding,
  charset or width arithmetic.
- **Work outside a budget.** A restated `cmap` is proved by reading its arrays once per code, on the
  font-load path (F01). The Type 1 judge recurses without a bound (F02). The CFF judge holds a shared INDEX
  once per dictionary naming it (F03). Overlapping sfnt records are each copied whole (F04). The converter
  walks to the trailer's `/Size` (F05) and expands one `cmap` subtable per record (F06).
- **Fonts that share.** Two re-keyed fonts on one descriptor draw the first's character for a CID both state
  (F07). An equal direct font on a later page is never proved (F10). A widened pack subset leaves the
  earlier CIDFont's `/BaseFont` behind (F12).
- **How it was read.** The load-bearing files by the round, the rest of the converter's font files by three
  Sonnet sweeps whose leads were re-read before filing. The review lists the leads that did not hold, and
  two it did not settle. Costs are estimates from the code; none was measured.
- **Left.** Five fix groups that share no file, in the review's order. No question for the owner.

**Gates.** The round changes no code: it adds a review, its findings and this record. Its brief forbids any
`cargo` command, because the build lanes hold the machine. `findings.json` was read back as JSON.
No gate ran (0 of 0).
