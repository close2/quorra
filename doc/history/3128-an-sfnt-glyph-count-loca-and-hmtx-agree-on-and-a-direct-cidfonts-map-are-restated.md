# 3128 — An sfnt glyph count `loca` and `hmtx` agree on, and a direct `CIDFont`'s map, restated

2026-12-21, `pdf-viewer-lane4`, `round-3128` off `round-3123` (060b55574, on `main` 6d0ed4587), stacked. ADRs 9222
to 9224 (9225 to 9229 unused); no question.

- **The five** `archive_corpus` refused at `fonts/sfnt-programs-follow-their-format` (3) and
  `fonts/compact-font-programs-follow-their-format` (2), each judge checked against its format first (ADR 9223): the
  judge reads all five right. Restated: `bug868745`'s `maxp` counts 77 glyphs where `loca` places 67, its last entry
  `glyf`'s length, and `hmtx` holds exactly 67 metrics; `numGlyphs` is written as 67 (ADR 9222). Refused by name:
  `issue14618` (`loca` places 1 082 of the 4 451 glyphs `hmtx` measures, 292 bytes of `glyf` past its last entry),
  `recursiveCompositGlyf` (`maxp` 0.5 under `glyf`, a composite naming itself), `bug1308536` (a Private DICT of reals
  naming no number and reserved bytes; its `FamilyName` is that reading's accident), `issue8097_reduced` (glyph 95's
  bytes are no Type 2 code in either program).
- **`cid-to-gid-map-only-on-embedded-type2`** (ADR 9224): `bug1669099`'s `CIDFontType0`, written directly in its
  Type 0 font's `/DescendantFonts`, states `/CIDToGIDMap /Identity`; ADR 5869's removal now reaches a direct
  `CIDFont` through `pdf_archive::direct_cid_fonts_stating_a_cid_to_gid_map_not_permitted`, a map stream excepted,
  the count removed held to the row's findings at no object.
- **Proof.** `count_proved` compares every table but `maxp`'s field and draws every glyph of the source's count from
  both. The converted `bug868745` renders byte-equal to its source at 150 dpi; a copy of `bug1669099` with only the
  entry removed renders equal at 150 and 300 dpi (its conversion moves colours through an output intent). veraPDF
  passes `bug868745` at 2b and 4, `bug1669099` at 2b (`interactive-behaviour` authorised), and the new fixture at 2b.
- **Corpus** (`archive_corpus` against round 3123's run): sfnt 3 → 2 and the CIDToGIDMap row 1 → 0 under every profile
  that reached them; converted +2 at 2b and +1 at 4 under `as-if-printed`, `as-shown` and `state-every-loss`
  (924→926 and 937→938, 895→897 and 908→909, 878→880 and 905→906), +1 at each part under `no-data-loss`
  (733→734, 763→764), where `bug1669099` stays refused by its actions; every other line unchanged.
- Code: `pdf-font`'s `sfnt_followed.rs` (`count_held`, `count_proved`, `NotFollowed::CountDraws`), `as_read.rs`;
  three tests in `sfnt_followed_tests.rs`. `pdf-archive`'s `table/fonts.rs` (the row's predicate shared, the holder
  list). `pdf-archive-convert`'s `sites.rs` (`CidToGidRemovals`, `direct_maps_removed`), `prepare.rs`, `rewrite.rs`,
  `rewrite/values.rs`, `sfnt_format.rs`; one test in `tests/archive/cid_keyed_by_map.rs`. `doc/pdfa-remedies.md`
  gains the three rows, `doc/todo/66` a line. Ledger: §9.9 and §9.7.4.2 implemented → implemented, four tests. Audit
  files: none. Teaching: the PDF/A walk's Stages 2 to 5 and The whole walk re-read whole, nothing to correct, stamped.
- Left: `doc/corpora`'s own sites of the two rows, not started — CFF `020747`, `178360`, `477139`; sfnt `435321`,
  `498264`; and the four refused programs, should the owner want a reading their formats do not give.

**Gates.** `final.sh` over `pdf-font`, `pdf-archive`, `pdf-archive-convert` and their 33 reverse dependencies on
`round-3123` (stacked, not brought to the moved main), both stamps `dd70462d51ded8b0`: fmt, clippy, bins, windows 0;
nextest 0 (10 447 of 10 447, 85 skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; `pdf-model`'s
corpus, raster_golden, drawn_while_read 0; the validator's corpus 0; archive_corpus 0; conformance 100, the repair
census naming three silent defaults in `count_held` and its caller. Marked `// not a repair:` after the run, then
fmt, clippy and rustdoc of `pdf-font` 0, conformance (records left out) 0 (563 of 563), and `records` alone: 0.
