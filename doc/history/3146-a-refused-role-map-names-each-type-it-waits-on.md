# 3146 — A refused role map names each type it waits on

2026-12-21, `pdf-viewer-lane4`, `round-3146` off `round-3145` (d8b70efea), stacked. ADR 9367 (9368 to 9374
unused); no question filed.

- **The site.** Past the owner-held ones (Q2608's 4f and 4e `preserve`s, Q2637, Q2645) the `archive_unbuilt`
  ranking reaches `logical-structure/role-map-terminates-at-a-standard-type` at 2a: 12 pdf.js and `doc/corpora`
  documents, 18 of the veraPDF corpus. It counts as unbuilt only because `keep-everything`, `no-data-loss` and
  `state-every-loss` state `role-map = { }`, a table for the operator; the `supply` is built (ADR 1990).
- **The judge is right** on all thirty, read from each file's tree: `Article` (four documents), `Footnote`,
  `Redaction`, `Lbody` (48 elements; §7.3.5's names are case-sensitive, so not `LBody`), `Artifact`, MathML and
  PDF 2.0 types in a namespace, and the veraPDF files built to fail the row. What each type means is the
  producer's, so nothing is restated and the refusal stands.
- **What was missing.** The refusal's sentence said what a `role-map` is and never which types it must name,
  although the limits document's section 5.1 step 3 makes the step an Ask listing each unmapped type. Decision
  (ADR 9367): a conversion refused at the row reports `Conversion::unmapped_types`, read off the judge's own
  findings, each type with the elements ending at it, a type the operator's table or preset answers left out,
  a type only PDF 2.0 defines marked; rendered under the refusal and in the JSON report as
  `unmapped_structure_types`. No profile, decision or output moves.
- **Test.** `the_role_map_refusal_names_each_type_the_operators_table_has_to_answer` in `tests/archive.rs`,
  failing with the list left empty (`left: []`).
- **Corpus** (`archive_corpus` and the validator's corpus against round 3145's final run): every line the same,
  in another order only; nothing moved, as no decision did.
- Code: `pdf-archive-convert`'s `roles.rs` (`waiting_on`), `report.rs` (`UnmappedType`, the field, both
  forms), `lib.rs`. Docs: `doc/pdf-a-mitigations.md`, `doc/todo/72`. Ledger: no ISO 32000-2 row touched.
  Audit files: none. Teaching: the PDF/A walk's Stages 1 to 5 and The whole walk re-read whole against the
  changed files; Stage 5 gains the list in both forms; all stamped.
- Left: the standard types step 3 would offer beside each type; an element stating no `/S` that is not
  standard makes `roles::entries` refuse the whole supply though the validator passes it over (no witness has one).

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3145` (stacked, not
brought to the moved main), both stamps `c5906641a4297e21`: fmt, clippy, bins, windows 0; nextest 0 (3 820 of
3 820, 45 skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; the validator's corpus 0;
archive_corpus 0; conformance (records left out) 0 (563 of 563); then `records` alone, after this paragraph was written: 0.
