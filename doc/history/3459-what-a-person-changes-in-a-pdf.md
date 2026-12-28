# 3459 — What a person changes in a PDF, and how

2026-12-28, `pdf-viewer-product3459`, a reading round: no source was changed. ADRs 10800 to 10843, all proposed; the study is `doc/products/editing.md` and the five files it names.

- **What was read.** The manuals of Acrobat, Foxit, PDF-XChange, Nitro, PDFelement, Power PDF, FlexiPDF, Bluebeam and PDF Expert, the pages of the smaller programs, and what
  users report. Every page is in `doc/products/editing-sources.md`. No product was run.
- **What was found.** In the products a changed letter moves letters nobody touched, since they set the paragraph again. The walk that `crates/pdf-transform/src/redact/` makes to delete keeps
  every place, so an editor that moves nothing stands on code that is there.
- **What was measured.** How many letters of its alphabet a document shows in the font it embeds, for ten documents: the table is in `editing.md`, and ADR 10801 rests on it. RFC 0005 would refuse
  a missing letter; the ADR says why it no longer has to.
- **What our own code showed.** `Edit::Note`, `Edit::Reply` and `Edit::State` are sent by no window; Control with `z` means nothing on the page.
- **Left.** Eight questions for the owner, handed over outside the tree. Nothing is built from these ADRs before the owner says so.


**Gates.** No source changed, so the document checks alone were run. Conformance over this tree, whole: exit 101, 609 passed and 3 failed. One was this record, which had no
Gates paragraph yet; `--test records` was run again with it: exit 0, 3 passed. One is the teaching stamps, which the base already owed. One is this round's and stays red:
`adr_status` refuses the 44 ADRs, because `proposed` must name an owner's question and the study has none yet; the number goes into each Status line when it is asked.
An earlier run is not counted: the target directory is shared between worktrees and it had run test binaries built from another round's tree.
