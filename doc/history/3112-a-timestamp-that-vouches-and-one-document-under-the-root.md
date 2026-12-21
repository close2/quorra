# 3112 — A timestamp the report takes must vouch, and a merge keeps one `Document` under the root

2026-12-20, `pdf-viewer-lane6`, branch `round-3112` stacked on `round-3105` (`d17050b42`, on `main`
`bc16cdb7d`), because item 1 builds on ADR 9039's `Link::vouches_for`. ADRs 9094 and 9095 (9096
proposed and held, 9097 to 9101 unused); question Q2612. Lane 6, audit queue § Q059.

- **3105's left item, fixed** (ADR 9094). `verdict::applicability::document_timestamps` filters on
  `Link::vouches_for`, the one function `establish` and `established_over` ask, so d) ii) 2) no
  longer reports a token whose imprint is another document's. The clause 9.5 tests' fixture holds a
  token minted outside the tree; their helper now sets that link's integrity to what an honest
  imprint reads, and says why. Test `a_document_timestamp_whose_imprint_is_not_its_ranges_is_no_time_over_the_signature`
  (both ways; failed on the old filter).
- **2370-T03, held on `main`, fixed** (ADR 9095). Annex L's wrapper held only PDF 2.0 `Document`s
  from two or more sources: a 2.0 `Document` beside 1.7 elements left two root children, and A, C
  wrapped with B after them read A, C, B by §14.8.2.5.1's depth-first order. `wrap_documents` now
  wraps every top-level element, in source order, wherever one is a 2.0 `Document` and two sources
  contribute; `finish` writes `/K [wrapper]` by construction; the warning counts the other sources'
  elements, and the part 1 wrapper's warning cites ISO 32000-1 14.8.4.2 instead of Annex L. Tests
  `a_pdf_2_0_document_beside_pdf_1_7_elements_is_written_with_them_inside_one` and
  `a_merge_of_a_c_and_b_between_them_reads_in_the_order_it_was_merged`, both failing first.
- **2373-P02, confirmed, fixed, held out** (Q2612, proposed ADR 9096). Planted:
  `overlapping_portions::bands_wound_against_one_another_in_one_pixel_are_both_painted` read 0 where
  0.6. Fix: `area::wound_both_ways`, each subpath's exact signed area from its segments; a mark with
  both orientations is measured as the set. `raster_golden` moved 9 first pages (193 px, all but one
  lighter); 164 of 165 read pixels sit within half a level of an 8× box mean where the integral was
  up to 57 levels dark. Callgrind +32.6% (ISO 32000-2 p.101), +19.3% (`bug1820909.1.pdf`): glyph
  counters are walked. Not regenerated on the round's say: the change is held out of the branch,
  and Q2612 states its construction, its moves and its price for the owner.
- **Ledger**: Annex L's row restates the wrapper's population and gains both merge tests;
  §12.8.5.3 gains the report test. Statuses unchanged (`implemented`).
- **Teaching**: no stamped stage rests on the files changed (the stamp check passes untouched).
- Queue: T03 FIXED r3112, Y33's left item FIXED r3112, P02 left (Q2612). `expected-failures-current.json`
  was empty and stays so.

**Gates.** `final.sh` on the final source over `pdf-signature`, `pdf-transform` and their 31 reverse
dependencies, 3415 s, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10 364 of
10 364; audit-diff failed 0, expected 0), rustdoc 0, conformance 100 without `records`, its one
failure `evidence::no_record_since_the_rule_rests_on_a_path_outside_the_tree` on this record naming
a scratch path; reworded, `evidence` alone exit 0. Then `records` alone, on this paragraph: exit 0.
