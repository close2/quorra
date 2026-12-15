# 2910 — The cross-reference index reads one record a lookup

2026-12-14 to 15, `pdf-viewer-lane3`, branch `round-2910` on `main` `136f6aa2b`. ADRs 7485 and 7486 (7487 to 7492 unused);
no Q. ADR 7414 argued a lazy cross-reference index and set four steps, which this round took in order.

- **Measured** (`callgrind_open`, release with line tables, one open, inclusive instructions). On ISO 32000-2, one stream
  of 101 318 entries, the run was 59.85 M: the stream decode 24.65 M (inflate 9.39 M, predictor and copies 15.26 M),
  `read_records` and its pushes 15.61 M, and `XrefTable::fill` 14.88 M (`BTreeMap` bulk build 8.24 M, sort 3.12 M).
  Neither file has a classic table. On PDF20_AN001-BPC the run was 697.9 k: decode 101.5 k, records 94.2 k, fill 61.1 k.
  **Filing was 30.5 M against decoding's 24.65 M**, so the index was built.
- **Built** (ADR 7485). A stream section keeps its decoded records, with `/Index` as runs. `location(n)` asks the sections
  newest first, one record each, and the first that states `n` answers. `Whole` (`OnceLock`) files the chain with the old
  `fill` on the first whole-chain question. `is_empty` (the open's one such question) is answered by the newest section.
  A classic section is filed per section when read (`Indexed`). `MAX_XREF_ENTRIES` charges a kept stream by its runs and
  re-reads only a section that bound refused (`Budget`). `/Size` is applied at lookup. Past 16 sections, 64 runs or
  32 MiB of kept records, a section is filed when read. `walk_revisions` files as it reads (ADR 5806).
- **After**: ISO 32000-2 25.25 M (−57.8 %), PDF20_AN001-BPC 608.9 k (−12.8 %).
- **Tests**: `an_open_reads_only_the_records_page_one_needs` resolves page one of ISO 32000-2 and holds it to ≤ 100
  records read with the chain unfiled. `the_lazy_index_and_the_filed_table_agree` asks every number of every table in
  `doc/` and pdf.js's corpus both ways.
- **Launch walk** (ADR 7486), the pre-run on the source as it stood before the bands moved. Eight figures left their bands,
  all downward: the 1023-page row's open and frame instructions, `open_anon_mib` and `open_heap_mib`, and the open
  instructions of AN001, WTPDF (and its frame) and `xfa_filled_imm1344e`. The other 41 were unmoved. The bands moved by
  the file's rules, and the 1023-page `why` was rewritten. The walk waited about two and a half hours on `walk.lock`
  behind other lanes' corpus runs.
- **Census**: two conformance censuses needed answers. The reservation census's stale `capacity` entry was removed, and
  the `in_use` entry's bound restated. The new defaults carry `// not a repair:` notes.
- **Teaching**: page-lands Stage 1 now says the open keeps a stream's records and a lookup reads one, not that it files all.
  Form-field Stage 6 was re-read whole and is unchanged, since newest-section-first still holds. Both are stamped.
- **Left**: the decode; its predictor and copies outweigh the inflate, `doc/todo/42` item 1's next measurement.

**Gates.** The round's gate script, over pdf-syntax and every reverse dependency (42 packages): fmt 0, clippy 0, worker bins 0,
Windows lint 0, nextest 0 (12 239 passed, 93 skipped; none of `expected-failures-current.json`'s, which is empty), pdf-model's
corpus 0, raster_golden 0 and drawn_while_read 0, launch walk 0 (inside the moved bands), fuzz check 0, fuzz `document` 0
(50 000 runs) and `linearize` 0 (535 s). rustdoc 101 and conformance 100 on that run: a public doc linked the private `Whole`,
and this record still held its placeholder. Both were fixed (the link made prose, a §7.5.6 paraphrase taken out of quotation
marks), the two stages re-stamped, and fmt, pdf-syntax's clippy, rustdoc and conformance rerun on the result: see the rerun line.

Rerun on the fixed source (start and end stamps equal): fmt 0, pdf-syntax clippy 0, rustdoc 0 over the 42 packages, conformance
0; this line was written after it, and conformance alone was run once more on the record: 0.