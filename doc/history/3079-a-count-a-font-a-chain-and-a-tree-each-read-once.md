# 3079 — A count, a font, a chain and a tree, each read once

2026-12-19, `pdf-viewer-lane6`, branch `round-3079` on `main` `92a480453`. ADRs 8829 to 8832 (8833 to 8836
unused); no question. Lane 6, audit queue Q055: 2500-W11, W13, W15; 2501-I01, I09.

- **2501-I09** (ADR 8829): held. `quorra_trust_anchors`, `quorra_trusted_lists`, `quorra_reference_files` and
  `quorra_audience` refuse a count or a length past `isize::MAX` bytes with `QUORRA_OUT_OF_RANGE`, and grow as elements
  are read. Claimed count 2^20 with a null first element, measured by the test binary's allocator as the largest
  single request: 50 331 648 and 25 165 824 bytes before, under 2^20 after. `SIZE_MAX`: `SIGABRT` before, the status
  after (`viewer-ffi` `tests/abi_bounds.rs`).
- **2500-W15** (ADR 8830): held. The redaction's walk keeps each font's `Codes`, keyed by its object, or by
  resource scope for a font written in place. 20 000 `Tf`: 20 000 readings before, 1 after, for a Type 1 font, a Type 0
  font with an embedded `CMap` and a direct font (`redact::font_reading_tests`).
- **2500-W13** (ADR 8831): held. `Carry::value` counts nesting per object (`MAX_NESTING`) and follows references from
  a work list. A depth-first numbering pass keeps the old object numbers. A 2 000-bead ring: 129 objects and one cut
  before, 2 000 and none after; a four-object chain nesting 100 deep lost its third link before (`update::carry_tests`).
- **2500-W11** (ADR 8832): held. `NameTrees::read` flattens each tree, resolves each destination and indexes it by
  page once per split. 200 pages and 2 000 destinations: 2 000 flattenings and 400 000 resolutions before, 10 and 2 000
  after (`split::tests::the_name_trees_are_read_once_per_split`).
- **2501-I01**: no longer held. ADR 8367 (r3020) deduplicates the locations across certificates and fetches at most 16
  a request, and the rest are said. Every window and `viewer-ffi` read that list.
- **Byte identity**: a temporary digest over the 947 pdf.js files under 1 MiB. `split --each-page` and `redact`:
  every output identical before and after. Insert-pages: 945 identical, and two encrypted files whose IVs and second
  `/ID` differ between any two runs.
- **Ledger**: §7.5.6, §7.9.6 and §9.7.6.2 stay `implemented` and gain their new tests. §7.3.10, §12.3.2.4 and §9.6.4
  stay `implemented`, §12.5.6.23 `departed`. Owner audit files: none. **Left of Q055**: W11's field tree, structure
  tree and `mine`; W13's stop at incoming pages; W15's Type 3 glyph memo; I09's nine other `from_raw_parts` sites and
  text caps.

**Habit.** For a change that renumbers or reorders written objects, run the same plan over the corpus with the old
and the new code and compare digests. The first cut of W13 renumbered 412 of 947 insertions, and only the digest showed it.
**Teaching**: the text-selection walk's Stage 1 re-read whole (its redaction claim stands) and stamped.

**Gates.** `final.sh` covered pdf-transform, viewer-ffi and their 13 reverse dependencies, with no fuzz stage because no public type changed. It ran on the final source with both stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (3749 of 3749), audit-diff 0 failed of 0 expected, doc 0, and conf 100 (562 of 563, the one failure this paragraph's placeholder). Run before it: `repair_census` 0 and `linearize` 0 (19 of 19). Conformance alone was rerun on this record: exit 0 (563 of 563).
