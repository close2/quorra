# 3057 — A row an earlier cut ended takes that cut's decision

2026-12-18, `pdf-viewer-lane4`, `round-3057` (`main` at 301dca40f), a normal round (lane 4). ADR 8653.

- **The route.** veraPDF's `6-6-2-3-3-t02-fail-c` (2b) has one container whose one property
  description states no `pdfaProperty:name`. Section 6.6.2.3.3's row and section 6.6.2.3.2's both fail,
  and both shipped profiles answer the first with its `discard`. `extension_container::discarded`
  takes the container and `fs:property1`, the one property in a namespace it described. The describing
  editor (`prepare_schema_descriptions`) then reads the packet that discard left, finds nothing
  undescribed, and returned `NOT_ASKED_FOR`. That placeholder's own comment says it is never reported,
  but it was, under both profiles. The configured `DESCRIBABLE` route in `config.rs` was not the cause;
  it is unchanged.
- **The fix.** Each describing editor (schemas, and structure fields, which had the same shape) records
  the streams it was asked about whose need an earlier edit ended (`EndedBy`). It finds that edit by
  asking the packet as each earlier editor left it. `met_by_an_earlier_edit` then gives the row that
  edit's own decision, as `met_by_the_replacement` does for a replaced packet. Where the row failed and
  nothing was described, replaced or ended, the editor now names the disagreement in a sentence of its
  own, so neither editor returns `NOT_ASKED_FOR` any more.
- **Witness.** `-c` at 2b under `as-shown` and `as-if-printed`: written, exit 0. The container and
  `fs:property1` are removed, named in the report and in `xmpMM:History`, and the output conforms to
  our validator. veraPDF 1.30.3 finds both outputs compliant and the source non-compliant.
- **Test.** `a_property_its_container_does_not_name_goes_with_the_discarded_container`, at 2b, with no
  authorisation and with `metadata-property` authorised. Run on the old source, it failed:
  `NOT_ASKED_FOR`'s refusal where the discard's question was expected.
- **Next group.** Every not-built-yet refusal left under the shipped profiles is a shape its catalogue
  entry keeps refused (ADR 3357, the JPEG 2000 rows, a reference XObject, the destination profile, a CID
  past 65535) or the owner's (Q2551). `doc/todo/72` §4 item 2 has no open defect. None was built here.
- **Corpora.** veraPDF census against round 3052's final source, at 2b: `as-if-printed` 586 converted
  (585), 36 refused (37); `as-shown` 579 (578), 43 (44); the supplied press 584 (583), 38 (39). Every
  other target is line for line the same.
- Ledger: no row changed (ISO 19005 rows are not ledger clauses). Teaching: the whole walk and Stages
  1–5 of `how-a-document-becomes-pdfa.md` were re-read whole. Stage 2 names the new pass in its list,
  its chart and its note. All six are stamped. Audit files: none.

**Gates.** `final.sh` ran over `pdf-archive-convert` and its 14 reverse dependencies. Exit statuses: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (3716 passed), audit-diff 0 (failed 0, expected 0), doc 0,
conformance 100, gates bins 0, `archive_corpus` 0 (8 passed, the counts above), fuzz 0. Conformance
failed one test: the records gate read this paragraph's placeholder. The start and end stamps are
equal. This paragraph was filled in after the run, and conformance alone was then rerun on the
record: 0.
