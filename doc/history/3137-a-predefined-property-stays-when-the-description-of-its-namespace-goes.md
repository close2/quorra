# 3137 — A predefined property stays when the description of its namespace goes

2026-12-21, `pdf-viewer-lane4`, `round-3137` off `round-3134` (53dba63e0), stacked. ADR 9294 (9295 to 9301
unused); Q2637 filed.

- **Q2637** asks the owner whether a font a page selects with `Tf` and never shows may lose its damaged program
  (`doc/corpora` `435321`, `498264`; ADR 9270), recommending removal at a new loss `unshown-damaged-program` under
  `as-if-printed`, `as-shown` and `state-every-loss`, named by ADR 9278's rule. Nothing built on it.
- **Ranking.** `--remedy-sites` over every shipped profile: `as-if-printed` and `only-metadata-loss` owe nothing;
  `state-every-loss`, `no-data-loss` and `keep-everything` owe `preserve`s and `supply`s. `archive_unbuilt --who`
  over pdf.js and `doc/corpora`, then the veraPDF corpus: the 4f and 4e `preserve`s of
  `graphics/no-transfer-function-in-a-graphics-state` (27 and 6) and `forms/no-action-on-widget-or-field` (24 and 6)
  each need a file format for PDF objects, Q2608's choice; next is `metadata/extension-schema-container-fields`
  (11 and 35 at 2b, 2u, 2a), whose `supply` every shipped profile states as `schemas = { }`.
- **The site.** ISO 19005-2 section 6.6.2.3.3 and its catalogue entry. The judge reads each witness right: all
  eleven pdf.js ones are TCPDF packets describing Adobe's PDF schema with no `pdfaSchema:property` (ADRs 0931,
  6389 keep that reading against veraPDF's `t05-pass-a`). The discard, though, took `pdf:Producer` and
  `pdf:Keywords` with that description, which section 6.6.2.3.1 admits through the predefined schema. Decision
  (ADR 9294): a property goes only where the packet with the descriptions gone leaves it undescribed, asked of
  `pdf_archive::undescribed_schemas`, in both of `extension_container`'s cuts. The description still goes under
  `metadata-property`; the `supply` stays unbuilt, since no shipped profile would feed it.
- **Proof.** `zerowidthline` and `alphatrans` under `as-if-printed` at 2b: before, the packet lost both values;
  after, it keeps them and drops only the description. veraPDF passes both outputs; each page renders
  byte-identical before and after.
- **Corpus** (`archive_corpus` against round 3134's final run): every line the same, every verdict and list.
- Code: `pdf-archive-convert`'s `extension_container.rs` (`left_undescribed`), `rewrite.rs` (the rewrite's
  sentence). Two tests in `tests/archive.rs`, each failing on the unfixed source. `doc/pdf-a-mitigations.md`,
  `doc/pdfa-remedies.md`, `doc/todo/66`. Ledger: no ISO 32000-2 row touched. Audit files: none. Teaching: the
  PDF/A walk's Stage 3 and The whole walk re-read whole, nothing to correct, stamped.
- Left: the owner's answer to Q2637; the container row's `supply` (`schemas`), for an operator's own schema;
  whether a description stating no property is a loss at all; the 4f `preserve`s, after Q2608.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3134` (stacked, not
brought to the moved main), both stamps `1585e20a97be9132`: fmt, clippy, bins, windows 0; nextest 0 (3 818 of
3 818, 45 skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; the validator's corpus 0;
archive_corpus 0; conformance (records left out) 0 (563 of 563); then `records` alone, after this paragraph
was written: 0.
