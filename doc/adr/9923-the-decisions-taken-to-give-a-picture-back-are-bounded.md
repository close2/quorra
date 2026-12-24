# 9923 — The decisions taken to give a picture back are bounded, and what was not weighed is named

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/lib.rs`.
Context: ADRs 9870, 9871; finding 3262-C07.

## The question

Rows are given their pictures together, and each is then decided once more without its own, so that a
page another picture answers keeps its text (ADR 9870). Each decision prepares the document again and
draws up to 32 pages. More than seventy rows can name a picture, not the few that ADR's cost speaks
of, so a small hostile file could ask for as many conversions.

## Decision

1. At most eight rows are decided once more, those whose pictures are on the most pages: they have the
   most text to give back.
2. Rows the pictures themselves leave unanswered are given theirs in at most eight turns. Each turn
   asks for every such row at once; a row left after them is refused.
3. **The file is written all the same.** A row past the first bound keeps its pictures, and the report
   names it (`pictures_not_weighed`). Its page is a picture for a fault it does hold.

Keeping the drawn pages between decisions would make each one cheaper. It is not built: a picture is
drawn from the repaired document, so what was drawn holds only where no repair changed, and proving
that is the decision again.
