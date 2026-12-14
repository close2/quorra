# 2870 — every filter holds the stage bound, and every action string is charged

2026-12-14, `pdf-viewer-lane7`, `round-2870` (`main` at 1f442995d), a parsers round on round 2866's two
Left items. ADRs 7165 and 7166.

- **Every filter holds its bound** (ADR 7165, after ADR 7134). The survey of `decode_reported`,
  Table 6's order: `ASCII85Decode`, `LZWDecode`, `FlateDecode` and `RunLengthDecode` already refused
  past `max_stream_len`; `ASCIIHexDecode` (a 2:1 contraction, "no file can inflate through it") and
  `Crypt` (a pass-through) checked nothing, so `ChainBudget::decode_stage` charged them without
  refusing them. Both now refuse with `FilterRefusal::TooLarge`. The four image codecs are not run
  there; they keep the sandbox's pixel and sample bounds. A predictor only removes bytes, and the
  windowed route holds no output.
- **Tests**: `pdf-syntax` `every_stage_holds_the_bound`, one per filter, each overrun on that filter
  behind a `/Crypt` stage spending exactly the raw length, each with a control at the sum; a
  document test, `[/FlateDecode /ASCIIHexDecode]` refused on its hexadecimal stage. With the two
  stages unchecked, the `ASCIIHexDecode`, `Crypt` and document tests failed and the other four passed.
- **The strings every action reads** (ADR 7166, after ADR 7133). The walk's
  `model/action-name-bytes` allowance now also charges Table 210's `/URI`, Table 209's direct
  thread title and the `/F` file specification of `GoToR`, `GoToE`, `Launch`, `Thread`,
  `ImportData` and `SubmitForm` (`FileSpec::stated_bytes`, beside the reader it measures). `Named`
  copies no byte of its `/N`, so it is charged nothing. Tests: `syntax_suite`
  `hostile_walks::a_shared_uri_*`, `a_thread_title_*`, `a_shared_file_specification_*`; with the
  charge reverted, each child aborted at its 64 MiB ceiling.
- **Left**, in order: `GoToE`'s `/T` target chain and a destination named by string, each one string
  per action, uncharged (ADR 7166).
- Ledger: §7.4.2, §7.4.3, §7.4.4.1, §7.4.4.2, §7.4.5, §7.4.10 and §12.6.2 stay `implemented`, and each
  gains this round's tests. Teaching walk `how-a-page-lands-on-the-screen.md` Stage 1 re-read whole
  and stamped; nothing in it changed, because it states no per-stage bound.

**Gates.** The round's gate script on the final source (stamps equal, 8f514725de35fa79): fmt 0, clippy 0,
bins 0, windows 0, doc 0, raster_golden 0, drawn_while_read 0, fuzz 0; nextest 101 (an sccache connection
reset failed the build before any test ran) and model_corpus 101 (two files past the 30 s bound at a load
average near 150), both rerun alone on the same stamp: nextest 0 (11297 passed, 93 skipped; audit-diff:
failed 0, expected 0), model_corpus 0; conformance 100 on this record's placeholder, then 0 rerun alone on
this record. An earlier run, before `FileSpec::stated_bytes` lost its three census-flagged defaults, was all
0 but conformance.
