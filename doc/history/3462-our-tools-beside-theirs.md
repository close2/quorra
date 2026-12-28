# 3462 — Our tools beside theirs

Our verbs keep more of a document than the tools they were run against, and one of them, splitting, writes five times too much and takes seventy times the processor.

2026-12-28, `pdf-viewer-product3462`, reading: the makers' manuals, our code, and runs of the open command-line tools on our own test documents. No source changed.

- **Written.** [`tools-ours.md`](../products/tools-ours.md) lists every program that is not a window, with its options and lines;
  [`tools-compared.md`](../products/tools-compared.md) sets them beside theirs with what was measured; [`tools-window.md`](../products/tools-window.md) gives each task
  its place in the window; [`tools-finished.md`](../products/tools-finished.md) says what each still owes; [`tools-sources.md`](../products/tools-sources.md) has the
  pages and the versions run. ADRs 11050 to 11075 propose one answer each.
- **Found by running.** Splitting ISO 32000-2 by pages gives files of 1.5 MB, since a form dictionary without fields keeps its fonts (ADR 11059). A file cut short is
  mended by `split`, `pages` and `merge` without a word (ADR 11065). Two forms with one field name cannot be joined by ours, and four of the six others lose or
  spoil a field with status 0 (ADR 11058). Ghostscript without its definition file marks a file as PDF/A that is not; ours conformed by veraPDF.
- **Not found.** 3-Heights' and callas's product pages, pdftk's own page, a published speed with its method. What needs Windows was read and not seen.
- **Left.** The ADRs say `proposed` and wait for the owner's word on the plan (`Q2948`, which round 3463 writes). Page work in the window is 3459's, the
  combine field, the check window and the packages 3461's; the ADRs here give the command line beneath them.

**Gates.** Conformance has no complete run on this tree: the first ended with exit 101 on another round's files, since the build directory is shared, and the second,
on these, was stopped on the orchestrator's word, who runs it over the five rounds joined. Up to there 565 tests passed, `adr_status` among them, and
2 were red: `records`, which missed this paragraph and was not run again, and `teaching`'s stamps, which name source files this round did not touch. No other gate
was run: no source changed.
