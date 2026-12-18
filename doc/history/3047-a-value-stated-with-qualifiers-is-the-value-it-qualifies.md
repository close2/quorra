# 3047 — A value stated with qualifiers is the value it qualifies

2026-12-18, `pdf-viewer-lane4`, `round-3047` (`main` at 253691598), a normal round (lane 4). ADR 8581.

- **Ranking** (`archive_corpus … the_shipped_profiles`, veraPDF corpus, `as-shown` and `as-if-printed`):
  `the-fence` leads (an annotation with no appearance whose subtype states no artwork, 6 at 2b); of
  `not-built-yet`, the write mode (4, ADR 8487), then `metadata/xmp-packets-meet-the-xmp-data-model`
  at 2b under both profiles, `6-6-2-3-1-t07-fail-j` and `-pass-j`, refused with `NO_FACE`; the rest
  are single witnesses (JPEG 2000, the collection pair ADR 8502, `BlueScale` ADRs 7325 and 8023).
- **Taken, and found a validator defect.** `-pass-j` is veraPDF's pass. Both state `xmp:Identifier`
  items as ISO 16684-1 section 7.8's `rdf:value` beside an `xmpidq:Scheme` qualifier; the data-model
  row held `rdf:value` to section 6.2 as a field in the RDF namespace, so the packet was replaced and
  its page had no face. Section 6.4: a qualifier changes nothing about the form of the value.
- **Built (ADR 8581)**, `pdf_archive`'s `table/metadata.rs`: `unqualified` reads a structure holding
  `rdf:value` as that value; the data-model row judges it, holds the qualifiers to the name rules and
  compares array items by it; the schema row's shape, scalars, structured fields, language items and
  described items read it too. `pdf_model::xmp` is unchanged.
- **Witnesses**: veraPDF says `-fail-j` fails 6.6.2.3.1 only and `-pass-j` complies; this validator now
  agrees. Both convert under both profiles at 2b (`-fail-j` removes the `rdf:Seq` `xmp:Identifier`),
  all four outputs veraPDF compliant; the fixture outputs of `qualified_values.rs` likewise.
- **Corpora**: veraPDF at 2b, each profile, refused 39→37 and 46→44, converted +1, conforming +1;
  nothing else moved. The real producers' census is unchanged.
- **Tests**: four cases in the data-model and known-schemas unit tests, and
  `tests/archive/qualified_values.rs`; each fails on the old source.
- Ledger: ISO 19005 rows are not ledger clauses; none changed. Teaching: no stamped file touched.
  Audit files: none. `doc/todo/72` §4 item 2 updated.
- Left: which character of these packets no face could set (the old `NO_FACE`) was not examined; no
  corpus file reaches a replaced packet's page now.

**Gates.** `final.sh` over `pdf-archive`, `pdf-archive-convert` and every reverse dependency (19
crates): fmt, clippy, bins, windows, nextest (5263 passed), audit-diff (failed 0, expected 0), doc,
gates bins, pdf-model's corpus, raster_golden and drawn_while_read, the archive validator corpus and
`archive_corpus`: each 0; the stamps equal. conformance 100: this paragraph pending, a path outside the
tree named in it, and an ISO 16684-1 quotation the checker cannot verify. The quotation became
paraphrase and a test's module comment was restated, both comments only; on that source fmt, clippy,
doc and nextest of the two crates and conformance were rerun: each 0.
