# 3203 — Text is shown as the clauses say, and some of their fallbacks are not reached

2026-12-22, `pdf-viewer-audit3203`, `round-3203` off `land-O` (d836292e2). A read-only audit; no ADR.

- **Subject.** Font programs, encodings and `CMap`s as they are read, the text operators, substitution,
  and the text given back by selection, search and copy, as written since 2026-12-04, against ISO
  32000-2 clause 9, §14.8.2 and §14.9.4.
- **Result.** Review 3203: 14 findings, 7 medium, 7 low, none high. None is against the arithmetic of
  showing text, a width or a code's length.
- **Fallbacks not reached.** An empty `cmap` slot stops the `post` table being asked (F02). A Type 1
  encoding written as a literal array is dropped (F03). A CID past the last glyph never becomes the
  notdef mapping's glyph or CID 0's (F05).
- **Records that go stale.** Replacing text by `/ActualText` leaves the ranges of the sections inside it
  on the words that follow (F01). What a font drew is counted by its resource name, which a form's
  font may share (F07).
- **Text given back.** Caret lines break at every glyph in right-to-left, rotated and vertical text
  (F04). Every `/ToUnicode` range is scanned for each character (F06).
- **How it was read.** By the round itself, with no sweeps. The review lists what was read in part and
  what was not read. Each finding was checked against its clause, the earlier reviews' findings and
  the ADRs. Costs are estimates from the code; none was measured.
- **Left.** Seven fix groups that share no file, in the review's order. No question for the owner.

**Gates.** The round changes no code: it adds a review, its findings and this record. Its brief forbids
any `cargo` command. `findings.json` was read back as JSON, and the clause sentences its findings quote
were found in the standard's text by a script.
No gate ran (0 of 0).
