# 3290 — The picture of a page, read as changes

2026-12-24, `pdf-viewer-audit3290`, `round-3290` at `2ab2b8e78`. A read-only audit; no code changed.

- **Subject.** Round 3274 (ADRs 9977 to 9984), round 3283's hunks in the redrawn fonts, and what round 3280 added to its draft
  (ADRs 10009 to 10011).
- **Result.** [Review 3290](../reviews/3290-the-picture-of-a-page-read-as-changes-audit.md), `3290-C01` to `C13`: 2 high, 9 medium,
  2 low.
- **C01.** A page kept as its picture can lack glyphs of an embedded font that this reader refused, and neither the report, the
  history nor the statement page says so.
- **C02.** A document whose pictures pass 512 MiB has them drawn again at every decision, a search ADR 9979 measured at 62 minutes.
- **C03 to C08.** The text under the picture: replacement text lost, two refusals at 2u for a reason that is not so, vertical text no
  search finds, and text off the page written in.
- **C09 to C11.** Pictures drawn again for each trial of a font; embedded PDFs that spend the document's count of decisions; a check
  box that loses the state not shown.
- **C12, C13.** One sentence after a restart that is not so, and one test that passes without its subject.
- **Question.** None.
- **Not covered.** `edits_made_again.rs` and the window tests of round 3280, the ledger rows, `doc/pdfa-remedies.md`, and ISO 19005's
  own text, which the tree does not hold.
- Six fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
