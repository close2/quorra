# 9310 — A hyphen the PDF breaks across a line is read from the list it stands in

Session 3139. Status: **accepted, built** (`crates/pdf-signature/src/signature.rs`,
`PadesDeparture::ContentHints`; 28 doc comments in eight crates). Context: ADR 9286,
`doc/errata-read.md`'s last section, `doc/todo/48`.

## The question

ADR 9286's sweep found 28 doc comments that quote the conversion's spelling of a compound the PDF
hyphenates (`nonisolated` for `non-isolated`, `markedcontent` for `marked-content`, and thirteen more
words), and two sites in `pdf-signature` that quote `contenthints` where the PDF breaks the word at
a hyphen and writes it nowhere else. A quotation is verbatim, so each had to take the PDF's spelling,
and for the last word the PDF has no spelling inside a line to take.

## Decision

- **The 28** take the PDF's spelling. Each word was read in the extraction of ISO 32000-2 and the
  hyphen is the compound's wherever the same word stands inside a line elsewhere in it
  (`non-isolated` in §11.4.6's own sentence before the break, `white-preserving`, `pre-blending`,
  `Encryption-related`, `self-describing`, `submit-form` and the rest); `Courier-BoldOblique` is
  decided by Issue #384, which says the hyphen is the font name's.
- **`content-hints`** is read from the list it stands in. §12.8.3.4.3 (i) names four attributes,
  `counter-signature`, `content-reference`, `content-identifier` and the last, which the PDF breaks
  after `content-`. Three of the four are hyphenated compounds, so the fourth is, and the doc comment
  says that this is a choice read from the list and not one the PDF settles. The sentences the viewer
  prints for the attribute already say `content-hints`.
- **The sweep's counts do not move**: it compares two readings of the standard, never this tree's
  comments, so what it reports about the conversion is the same after the edits.

## Reopening

A reading of the PDF that sets `contenthints` inside a line, in any edition of the clause, makes the
unhyphenated word the standard's and the comment says so.
