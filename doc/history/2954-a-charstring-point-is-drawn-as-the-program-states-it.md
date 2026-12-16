# 2954 — A charstring point is drawn as the program states it

2026-12-16, `pdf-viewer-lane5`, `round-2954` (`main` at 172f48e06), a code round. ADR 7837.

- **The reading.** §9.2.4 interprets "all path coordinates" in glyph space; the Adobe Type 1 Font
  Format makes non-integer points from `div` (sections 3.3, 3.4, 6.4), and Technical Note #5177's
  operand 255 is "a signed number with 16 bits of fraction". `read-fonts` 0.44.0's `TransformSink`
  (`src/ps/cs.rs` 1206–1248) keeps every point in whole units, rounded down, after `flex` and `seac`
  and before any matrix, on all three routes the tree drew by (Type 1, bare CFF, `skrifa`'s OpenType
  CFF); its scaled path then keeps 26.6 fixed point.
- **The measurement.** `fractional_point_census` (new example) draws every glyph under `doc/` through
  the dependency and through the tree: 79 of 1 916 programs in 47 documents move, each point by under
  one unit (≤ 0.001 em, 0.025 px at 12 pt/150 dpi), at most 0.004 em (a 250-unit Type 1). Its first
  version keyed on `/Subtype` and missed two OpenType fonts filed as `/CIDFontType0C`; the raster
  gate named them (trap 13).
- **The fix (ADR 7837).** `charstring_points::StatedPoints` replaces only the sink: the dependency's
  `Transform`, step for step in `f64`, without the floor; its `NopFilterSink` stays. `type1::Program::draw`,
  `cff::draw`/`draw_unless_defect` (`draw_stated`), the shipped faces' metrics, and an OpenType
  `CFF ` table in `build_outline` (`cff::draw_opentype`, at `head`'s units per em) take it. Four tests
  in `type1_to_cff_tests.rs`: the divided point through the bare reader, the OpenType reader and a
  page's `/FontFile`, and the dependency's own floor (fails the day upstream keeps the fraction).
- **Pixels.** raster_golden moved ten first pages, each explained: seven bare CFF and two OpenType CFF
  programs stating fractions (`issue10084_reduced`, `issue11713`, `issue14627` list only,
  `issue16500`, `issue19207`, `issue20513`, `pr4922`; `bug1186827`, `issue5084`), and
  `text_clip_cff_cid`, whose scaled `FontMatrix` lost ≤ 1/128 unit to 26.6. Four rendered and looked
  at; regenerated.
- **Patches.** `doc/patches/read-fonts-charstring-point-floor.md`, the second record; nothing filed.
- Ledger: §9.2.4 gains `charstring_points.rs`, two tests and a sentence (implemented before and
  after). Teaching: "how a glyph reaches the screen" Stages 1–3 and The whole walk re-read; Stage 2
  now names the OpenType CFF route and the stated points; all four stamped. Owner audit files: none.
- Left: the three slow `assembly` fuzz units (r2951 scratch), not started — the round's wall budget
  went to the census and the moved pages; the owner's call on filing the patch records.

**Gates.** `final.sh` (stamps 1007547bc879bcda at start and end, equal), `-p` set `pdf-font` and
its 32 reverse dependencies, nextest under `xvfb-run -noreset`: fmt 0, clippy 0, bins 0, windows 0,
nextest 0 (9 961 passed, 85 skipped), audit-diff 0 (failed 0, expected 0; manifest unchanged), doc 0,
conformance 100 (this record's placeholder, and `repair_census` naming two `.ok()` defaults in
`drawing.rs::opentype_cff`, since marked `// not a repair:`, comment only, stages re-stamped),
pdf-archive corpus 0, archive_corpus 0, pdf-model corpus 0, raster_golden 0 (ten pages regenerated
first), drawn_while_read 0, fuzz 0. Conformance rerun on this record and that comment: 0.
