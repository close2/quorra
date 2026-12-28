# 3420 — Nothing a redaction leaves is unsaid

2026-12-27, `pdf-viewer-audit3420`, `round-3420` at `bb1701ed9`. A reading-and-fixing round on review 3418 and finding 3406-N02, for a build
round to gate.

- **C01 and 3406-N02, held.** What keeps a stream is asked in one place, and a stream only the structure tree points at is not written
  ([ADR 10635](../adr/10635-what-keeps-a-stream-is-asked-in-one-place.md)). The report asks the writer and counts nothing. A look taken whole
  is named with the fonts, cells, shadings and icons it draws through.
- **C02, held.** More than three rectangles that gave marks their shape are named, clips and the places of pictures
  ([ADR 10636](../adr/10636-many-rectangles-are-a-drawing.md)).
- **C03, held.** A sample goes where the region covers any of it, and a picture is counted only where one did
  ([ADR 10634](../adr/10634-a-sample-goes-where-the-region-covers-any-of-it.md)). A picture placed with no area kept its samples; it is mended
  with it.
- **C04, held.** Everything before `BDC` is asked for words ([ADR 10637](../adr/10637-the-words-of-a-sequence-go-wherever-they-stand.md)). The
  walk took `true`, `false` and `null` for operators; it does not now.
- **C05, held.** Copies are compared by all they hold, inline pictures byte for byte.
- **C06 and C07, held.** The pages a line names are those that hold the marks; the words come before the shapes; a cap says what it leaves
  out ([ADR 10538](../adr/10538-what-a-redaction-keeps-is-named-unless-it-is-certain-to-be-seen.md), corrected in place).
- **C08, held.** Each condition has a test, and the table states what becomes of each row.
- **The attack** found four of its own, all mended: a bar code of one-sample pictures, a glyph description that two fonts share, a stream in a
  look that does not say it is a form, and an annotation that two redacted pages have, whose look would have been taken from a third page.
- **Left, as findings.** 3420-N01: `cm`, `Td` and `Tm` before a removed mark keep its place. 3420-N02: strings that stand before other
  operators than `BDC`, and comments, are not asked about.
- **Question.** None; Q2915 and ADRs 10638 to 10641 are unused.

**Gates.** None ran: a build round gates this draft. In the shared compile slot the sixteen test files of `pdf-transform` that redact and its
unit tests passed. Thirteen tests failed on the base first; those of rules that held already did not, nor did the one that guards a slip of
this round's own first draft.
On the tree that joins the waiting trains (round 3456): clippy over the workspace with warnings as errors exit 0, the Windows
lint exit 0, the fuzz targets exit 0; the tests of eighteen crates, 13 956 run, three red ones mended there and green, and the 226 of GTK that want a
display green under one. No walk ran there.
