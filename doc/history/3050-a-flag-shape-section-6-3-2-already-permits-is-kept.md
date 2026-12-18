# 3050 — A flag shape section 6.3.2 already permits is kept

2026-12-18, `pdf-viewer-lane4`, `round-3050` (`main` at 686d71170), a normal round (lane 4). ADR 8605, Q2551.

- **Ranking** (`archive_corpus … the_shipped_profiles`, veraPDF corpus, `as-shown` and `as-if-printed`;
  identical to the census on round 3047's final source): `the-fence` leads. Of `not-built-yet`, the
  write mode (4, ADR 8487), then four groups of two. Three are argued: `role-map-terminates-at-a-standard-type`
  (ADR 6301), part 4's `cid-system-info-agrees-with-the-cmap` (ADR 8486), and `named-resources-are-defined`'s
  colour space, pattern or shading with no empty value (`doc/todo/72` §2 item 5). Taken:
  `annotations/printable-and-visible` under `as-shown` at part 4, `6-3-2-t02-fail-a` and `-e`.
- **A converter defect** in `-a`'s half. `/F 5` on a `Line` is Invisible and Print. ADR 2851 reads an
  Invisible bit on a Table 171 subtype as the bits beside it. That leaves Print alone, which section
  6.3.2 permits, but neither configured shape answers it, so the plan stopped. `partition_flags` now
  keeps a shape `flags_permitted` passes, written with the bit clear. The report's heading for kept
  annotations no longer says such a mark was hidden or kept off paper.
- **`-e` stays refused, by argument.** `/F 268` is ToggleNoView with NoView clear. This reader hides
  the line under the pointer (ADR 0177), so clearing the bit loses that and removal loses a printed
  mark. No shipped profile names either loss; Q2551 recommends a third shape answered `preserve`.
- **veraPDF 1.30:** both sources fail 6.3.2 test 2 only. `-a` under both profiles and `-e` under
  `as-if-printed` are compliant at part 4. `-a`'s `as-shown` output draws exactly as the source does.
- **Corpora.** veraPDF `as-shown` part 4: refused 35 → 34, converted 343 → 344 (`-a`). Nothing else
  moved in either census, the real producers' included.
- **Left, next:** `as-if-printed`'s site-wide removal still takes `-a`'s line, a mark that prints, for a
  bit that means nothing there; the same statement belongs on that path.
- Test: `invisible_on_a_standard_subtype_is_read_as_the_flags_beside_it` gains `/F 5` and `/F 21` at 2b
  and 4. It failed on the old source. Ledger: no row changed (ISO 19005 rows are not ledger clauses).
  Teaching: Stages 2, 3, 4 and 5 and the whole walk of `how-a-document-becomes-pdfa.md` were re-read
  whole and still hold. Each is stamped. Audit files: none.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies: fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (3709 passed), audit-diff 0 (failed 0, expected 0), doc 0, conformance 0, gates
bins 0, `archive_corpus` 0 (the counts above). The stamps are equal. This paragraph was filled in after
the run, and conformance alone was rerun on the record.
