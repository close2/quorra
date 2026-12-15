# 2920 — The validator's JSON reaches callers, and the PKCS #7 row's RFC 5652 arms are argued

2026-12-15, `pdf-viewer-lane5`, `round-2920` (on `round-2913`, 10ac1cca4), an archive round. ADRs 7565, 7566.

- **The front door (ADR 7565).** The validator has had a command since `A22`: `quorra-retrieve
  archive-check` (RFC 0006 section 10 item 8: a verdict is an answer, and RFC 0002 section 4.1 gives answers
  to `quorra-retrieve`). ADR 7510 had said it had none. `archive-check` now prints `Report::to_json`
  (`pdf-archive-report/1`), with each failed place's tolerance, and its own 150-line writer is gone. The old
  shape's facts are all in the schema. `conforms` becomes `verdict`. No caller in the tree read it.
- **Not built, and why.** `quorra-transform validate` would be a second front door across the A22 line, and
  it would need an exit status for "answered: does not conform", which RFC 0002 section 4.4 lacks.
  `quorra-transform archive --report=json` stays the conversion's report. Its `Decided` names each failed
  requirement; carrying tolerances there is a change to `pdf-archive-convert`.
- **Exit status.** `archive-check` exits 0 for any verdict, as it always did. `verdict` follows
  `Outcome::Failed` alone. `tests/archive_check.rs` runs the binary on an ECDSA-signed file: the JSON
  parses, `schema` is `pdf-archive-report/1`, `verdict` is `does-not-conform`, the PKCS #7 row is `failed`
  and `tolerated`, and its place's tolerance carries `is`, `argued_in` and the Table 260 evidence. An
  unknown target exits non-zero with nothing on stdout.
- **The arms (ADR 7566).** The evidence is ISO 32000-2 12.8.3.3.1 (RFC 5652), so an arm is tolerated only
  where the value is RFC 5652's object: it must state the version RFC 5652 sections 5.1 and 5.3 assign to
  what it holds. `Held` defers the version and every tolerated departure until the end of the reading.
  Annotated: the v2 attribute certificate (ISO 32000-1 and -2 12.8.3.3.1 both recommend the signer's
  attribute certificates), `other [3]` certificates, `other [1]` revocation information, a
  `subjectKeyIdentifier` signer under version 3, and a `SignedData` version equal to section 5.1's
  assignment. Not annotated: ACv1 (RFC 5652 says it should not be used); `eContent` for a type other than
  data (both editions' sub-filters forbid encapsulating it); any addition under RFC 2315's version 1
  (neither RFC's object); other versions.
- **Strictness kept**: every arm still fails the row, and the three new tests and the existing ones say so.
  A tolerated addition never shelters a later malformation.
- Ledger: no row touched (the PKCS #7 row is ISO 19005's; no ISO 32000-2 row names `pdf-archive`). Owner
  audit files: none edited. No question filed. The teaching stamp check passes untouched; no stage was re-read.
- Left: tolerances in the converter's report (`Decided`), PDF/UA's tolerance (ADR 7509), and
  `archive-check` running unconfined like every `quorra-retrieve` question.

**Gates.** `final.sh` on the final source (both stamps 5f41a0d8cb2b6f54), with the `-p` set `pdf-archive`
and its 18 reverse dependencies: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (5 081 run, 5 081 passed,
51 skipped), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, the validator's corpus 0, the converter's
corpus 0, and `pdf-model`'s corpus 0, raster golden 0 and drawn-while-read 0. Conformance exited 100, failing
only `every_record_since_the_rule_states_its_gates` on this paragraph's placeholder. It was rerun alone after
the paragraph was written: 0 (540 of 540).
