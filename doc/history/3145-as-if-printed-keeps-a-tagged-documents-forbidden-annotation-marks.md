# 3145 — `as-if-printed` keeps a tagged document's forbidden-annotation marks

2026-12-21, `pdf-viewer-lane4`, `round-3145` off `round-3137` (1c039803a), stacked. ADR 9358 (9359 to 9365
unused); Q2645 filed.

- **A2596.** `doc/profiles/as-if-printed.toml` states `tagging-of-preserved-marks = "discard"`, as `as-shown` does, so
  at PDF/A-2b and part 4 a tagged document's forbidden annotations go and their marks stand on an appended page as
  §14.8.2.2.2's generic artifact (ADR 3509), named in the report and `xmpMM:History`; Level A and U keep the refusal.
  The appended page is content the tree does not describe, so a PDF/UA claim goes, named as `preserved-as-page`:
  Q2596 option 1's stated consequence, which the owner agreed. A2596's transcribed owes and reading lines say the
  marks go and the claim stays, which is the old behaviour and not what the key does; ADR 9358 says so. ADR 8942
  carries `Amended by ADR 9358`.
- **Tests.** `as_if_printed_keeps_a_tagged_documents_marks_on_an_appended_page_outside_its_tree` (replacing the
  test of the old removal) and `a_tagged_documents_marks_kept_by_as_if_printed_take_the_claim`, each failing on the
  unchanged profile (one page, the claim kept); `tagging_of_preserved_marks.rs`'s profile census now names
  `as-if-printed` among the profiles taking the loss.
- **A2586, confirmed.** A shown `bfrange` code past its destination's last byte 255 is reported by
  `fonts/to-unicode-maps-every-shown-code` (§6.2.11.7.2, `ToUnicode::states` is false for it), not by
  `fonts/to-unicode-values-are-usable`, which judges the values a map states and has none for it; the answer's row
  name was the clause's other row. One finding for one cause. Test:
  `a_shown_code_carried_past_its_destinations_last_byte_is_mapped_to_nothing` in `pdf-archive`.
- **The site.** `--remedy-sites` over every shipped profile: nothing unbuilt at any target. Past Q2608's 4f/4e
  `preserve`s and round 3137's container row the ranking reaches
  `logical-structure/element-and-property-list-language-identifiers` at 2a (16 and 20 documents). The judge is right:
  most witnesses state `/Lang (EN-GB\000)`, and Table D.3 gives byte 0 no character, so the value is no RFC 3066 tag.
  Whether the converter may drop such bytes and keep the producer's tag instead of the empty identifier is Q2645;
  nothing built on it.
- **Corpus** (`archive_corpus` against round 3137's final run): every line the same, every verdict and list:
  nothing moved, so no corpus document reaches a tagged document's forbidden annotation with marks.
- Docs: `doc/todo/72`, `doc/pdfa-remedies.md` (the loss's `as-if-printed` column), `doc/pdf-a-mitigations.md`.
  Ledger: no ISO 32000-2 row touched. Audit files: none. Teaching: the PDF/A walk's Stage 1
  re-read whole against the changed profile, nothing to correct, stamped.
- Left: Q2645; the owner may wish A2596's transcription corrected to option 1's consequence.

**Gates.** `final.sh` over `pdf-archive`, `pdf-archive-convert` and their 17 reverse dependencies on `round-3137`
(stacked, not brought to the moved main), both stamps `f2819d16d85343fd`: fmt, clippy, bins, windows 0; nextest 0
(5 392 of 5 392, 51 skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; the validator's corpus 0;
archive_corpus 0; conformance (records left out) 0 (563 of 563); then `records` alone, after this paragraph was written: 0.
