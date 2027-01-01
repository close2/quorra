# 3551 — What was open, and what only said so

2027-01-01, `pdf-viewer-lane7`, `round-3551` on `8bc310c7c`. ADRs 11624 and 11625; 11626 to 11632 are unused.

- **The list judged.** 50 findings of the audit queue were marked open. 22 had been built by other rounds and never marked; 28 held. Of the
  brief's items, 3171-G05 and G07, 3188-S3, 3200-P07 and 3450-C01 and C02 were among the 22 (ADRs 10526, 10510, 10534, 10611, 10730, 10731),
  so nothing of the print broker or of the submissions was changed here.
- **3171-G06** (ADR 11624). A shading pattern's `ExtGState` is one graphics state and was read as a table of them, so a transfer function or an
  undefined blend mode in it passed the archive check.
- **3171-G13** (ADR 11624). An `ICCBased` array that names no stream passed every row. The tag row of each part fails it now.
- **3223-T12** (ADR 11625). `quorra-transform attachments` lists and saves what a page, an annotation, a form, an image, a run of marked content
  and a structure element carry, each with its page. The mounted folder shows the same, because it asks the same verb.
- **Seen of the converter.** A transfer function in a pattern is answered by a picture of the page, as elsewhere. A space with no profile is
  refused, where a file was written before; the sentence names the depth of the converter's walk, which is not the reason.
- **Not done.** No window lists the files of 3223-T12: asking the structure tree as a document opens is what the launch path may not do. The
  converter's own walk over the corpora was not run, nor were the pixel walks of `pdf-model`, where no line the interpreter runs was changed.

**Gates.** fmt, clippy with warnings as errors, rustdoc and the Windows lint exit 0 over the four crates touched. Their tests with those of
`pdf-vfs` and `pdf-archive-convert`: 3723 passed; `pdf-model`'s: 4238 passed. The veraPDF corpus walk of the validator exits 0 with nothing missed and
nothing failed that its author built to conform. Conformance: 613 of 613, after a
first run that found a quotation with no clause before it and three teaching stamps. The stamps are of
`doc/teaching/how-a-document-becomes-pdfa.md`, Stages 1 and 5 and the whole walk, read whole: only the help text of `attachments` had moved, and
no sentence needed a change. No clock was run.
