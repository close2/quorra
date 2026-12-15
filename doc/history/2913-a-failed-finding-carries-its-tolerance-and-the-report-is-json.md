# 2913 — A failed finding carries its tolerance, and the report is JSON

2026-12-14, `pdf-viewer-lane5`, `round-2913` (`main` at e945ffe4d), an archive round. ADRs 7509, 7510;
`doc/questions/A2355`'s amendment.

- **Strictness kept.** `Report::verdict` reads only `Outcome::Failed`, and a tolerance is not part of it.
  `a_wholly_tolerated_failure_still_fails` covers it, and so do the two RFC 2315 tests: the ECDSA signer
  still fails the PKCS #7 row. Nothing that failed before passes now.
- **The annotation (ADR 7509), built.** `Finding::tolerated: Option<Tolerance>` is set by the arm that
  decides a departure, through `Findings::record_tolerated`. `Judgement::tolerated()` is true only when
  every kept place carries one and the list is whole. `Evidence` is one of `Standard`,
  `AssistiveTechnology` or `Validator`. Both report forms say it is "evidence about the ecosystem, not a
  reading of the standard". Unannotated means *not argued*, not *hard breakage*.
- **Annotated**: only the PKCS #7 row's signing-algorithm arm. The evidence is ISO 32000-2 12.8.3.3.1
  (RFC 5652), Table 260 (DSA, ECDSA), ISO 32000-1 Table 257 (DSA), ISO/TS 32002 Table 2 (EdDSA), and Q2355
  (veraPDF does not check the sentence). The arm is now reported after every later member and signer, so
  it never shelters a malformation (`a_tolerated_algorithm_never_shelters_a_later_malformation`).
- **ADR 4886's `Caption`/`BlockQuote` case: evaluated, not built.** It is `pdf_model::pdfua`'s `Unmet`,
  which has no row and no report. The ADR states what carrying it needs.
- **JSON (ADR 7510).** `Report::to_json` writes schema `pdf-archive-report/1`, documented in
  `src/json.rs`. It uses an in-tree writer, following `pdf-transform`'s argument; `serde_json` is a
  dev-dependency only, used as an independent reader. `tests/json_report.rs` holds the JSON to
  `render` for every target, plus tolerance and escaping cases. `about_the_file` and `cut_site` are now
  shared by both forms. **No flag**: the validator has no command of its own.
- Teaching: `how-a-document-becomes-pdfa.md` Stage 2 (a sentence: neither the verdict nor `decide` reads
  a tolerance) and Stage 4 (`conforms` is the strict verdict) were re-read and corrected; the whole walk
  was re-read and is unchanged. All three were stamped.
- Ledger: no row touched. Owner audit files: none edited. No question filed.
- Left: the PKCS #7 row's other RFC 5652 arms (same evidence, to be argued one by one); PDF/UA's
  tolerance; a `validate` verb, or this schema inside `quorra-transform archive --report=json`.

**Gates.** `final.sh` on the final source (both stamps 32fce18142a732ec), with the `-p` set `pdf-archive`
and its 18 reverse dependencies: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (5 077 run, 5 077 passed,
51 skipped), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, the validator's corpus 0, the
converter's corpus 0, raster golden 0. Corpus 101: an sccache connection reset while compiling, before any
test ran. Drawn-while-read 101 on `bug1771477`, which round 2889 also saw fail once; `pdf-model` does not
depend on `pdf-archive`. Each was rerun once on the same stamp, and both exited 0. Conformance 100 only on
this paragraph's placeholder; it was rerun alone after the paragraph was written: 0 (540 of 540).
