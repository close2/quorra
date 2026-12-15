# 2924 — `archive-check` parses confined, and PDF/UA's grouping finding carries its tolerance

2026-12-15, `pdf-viewer-lane5`, `round-2924` (`main` at fa02d2b27), an archive round. ADRs 7597, 7598.

- **The rule reaches `quorra-retrieve` (ADR 7597).** Every other front door that parses a person's
  document whole confines it: `quorra-transform` (A02), `quorrafs` (ADR 0847), `quorra-confined`.
  Principle 3 is about the bytes, not the verb, so every question is owed it. `archive-check` is
  confined now: `quorra-retrieve-worker` closes what it inherited, applies `Profile::Interpreter`
  unchanged, then reads one question (the target, the path's text, the document's descriptor on Unix
  or its bytes elsewhere) and answers `pdf-archive-report/1` or a sentence. The program opens the
  file and checks the target word; it never opens it as a PDF. `--in-process` is the fallback, said
  as a `note` on stderr. A missing worker is an error with nothing on stdout, never a fallback.
- **Tests**: the worker greets confined; the confined report equals `--in-process`'s byte for byte;
  with `QUORRA_RETRIEVE_WORKER` naming nothing there is no verdict, so the unconfined process has no
  route to one. The fixture's temporary file now carries each test's label.
- **PDF/UA's tolerance (ADR 7598).** By `doc/crate-map.md`'s layering: `Evidence` and `Tolerance`
  move into `pdf_model::tolerance`, and `pdf_archive::tolerance` re-exports them, so every path and
  constant is unchanged. A PDF/UA report of its own would be a second `Report` and a front door
  nobody asked for. `Unmet::tolerated()` answers a tolerance only for a part 1 `Caption` or
  `BlockQuote` holding a content item (`nesting::tolerance`, beside the arm). The evidence is ISO
  32000-2 Table 372 and 14.8.4.4/Annex M, the pdf-issues#873 feedback, and veraPDF. `check` returns
  what it returned, so ADR 4886 and A2083 stand. Test:
  `a_caption_or_blockquote_holding_content_fails_and_carries_its_tolerance`.
- **Also**: `tools/batch.sh` installs `quorra-retrieve-worker`. `build.rs` hands `build_stamp.rs`
  the transport's directory, because a crate under `tools/` has no sibling `confined-transport`.
- Ledger: no row touched (no row names these files; the 14.8.4 rows are cited only as evidence).
  Owner audit files: none edited. No question filed. Teaching stamps pass untouched; `doc/crate-map.md`
  was left as it was, because its `pdf-retrieve` row says nothing that changed.
- Left: the other `quorra-retrieve` questions through the worker, with `tools/spec-md.py` and
  `tools/pdfa-text.py` building it; `inherited-descriptors`' caller census reading `tools/`;
  tolerances in the converter's `Decided`; a PDF/UA report, if one is wanted.

**Gates.** `final.sh` (both stamps 146aed61776f3b13), with the `-p` set `pdf-model` and its 32 reverse
dependencies: clippy 0, bins 0, windows 0, nextest 0 (9 177 run, 9 177 passed, 85 skipped), audit-diff 0
(failed 0, expected 0), doc 0, fuzz 0, the validator's corpus 0, the converter's corpus 0, and
`pdf-model`'s corpus 0, raster golden 0 and drawn-while-read 0. fmt 1: one signature in the worker was
left unformatted. It was formatted, a whitespace-only change, and on that source fmt 0, `pdf-retrieve`'s
clippy 0 and nextest 0 (19 of 19). Conformance 100, failing only this paragraph's placeholder; rerun
alone after the paragraph was written: 0 (540 of 540).
