# 2977 — A blues array's integers written as integers, and a Flex move written as its `rmoveto`

2026-12-16, `pdf-viewer-lane4`, `round-2977` (`main` at 851acfa53), a normal round (lane 4). ADRs 8021, 8022, 8023.

- **The refusal table, re-derived** from `archive_corpus` on `main`'s source (every sweep's rows merged by distinct
  file; this round's own run shared the machine with its builds and gained sandbox-worker refusals, so round 2971's
  final run of the same source is the table): the largest rows are owner-gated (`interactive-behaviour` 64, the
  operator fence 44 and 37, `image-smoothing` 43); the largest not built are `fonts/sfnt-programs-follow-their-format`
  21 and `fonts/type1-programs-follow-their-format` 18 (pdf.js 10, `doc/corpora` 8), then `embedded-file-is-itself-pdfa` 12.
- **`bug1157493`'s next row** (ADR 8023): under `no-data-loss` it stops on the fence row `conformance/adheres-to-the-base-standard`,
  `model/restore-with-nothing-saved`, beside `issue1350` and `issue6298`. §8.4.2 pairs each `Q` with a saving `q`; ADR
  3641 writes the stray `Q` out only under `content-as-drawn` (ADR 3558), which that profile withholds: refused by name.
- **ADR 8021.** `issue845r`'s `/BlueValues[-10.000 0.000 …]` and `/OtherBlues`: each element is written as its integer
  (`type1_followed.rs::with_integer_blues`), the producer's number; a real with a fraction stays refused. It then stops
  on `BlueScale` (5.6), the group's.
- **ADR 8022.** `issue2462`'s `/Euro.taboldstyle` runs `24 vmoveto` inside Flex, where section 8.3 gives each point as
  an `rmoveto`; section 6.4 makes `dy vmoveto` the move `0 dy rmoveto` makes. A glyph's `vmoveto` or `hmoveto` from
  its `1 callsubr` to its `0 callsubr` is written as that `rmoveto` (`type1_hints_restated.rs`, `flex_moves`). It
  converts at both parts; veraPDF passes both outputs.
- **The singletons** (ADR 8023's table): `issue2176` (`BlueShift` 5.1), `issue1905` (zones 0 apart), `303226` (Flex 96
  tall), `issue1453` (an unpaired `dotsection`: closing or dropping it is a reading of ours), `issue18548_reduced`
  (`Subrs` 5 not held), `issue14462_reduced` (`.notdef` never defined), `issue7769` (`lenIV -1`), `504076` (its
  encrypted portions decrypt to noise where `closefile` stands): refused by name.
- **Corpus** (against round 2971's final run, sorted): pdf.js's Type 1 row 9 where 10 (`issue2462` leaves it); converted
  +1 at each part of every profile (`as-if-printed` 905→906, 918→919; `as-shown` 877→878, 890→891; `no-data-loss`
  717→718, 745→746; `state-every-loss` 856→857, 881→882), either-part lines likewise. `doc/corpora`, the veraPDF
  corpus and the validator's sweep: no change. `issue2462`'s page 1 renders byte for byte as its source's at both parts.
- Tests: three, in `type1_followed_tests.rs`. Converter sentences (`type1_format.rs`, `rewrite.rs`) name both. Ledger:
  §9.9 note and tests, implemented → implemented. Teaching: the PDF/A walk's Stage 3 and The whole walk re-read whole
  (`rewrite.rs`'s sentence changed), nothing to correct; both stamped. Audit files: none.
- Left: the `BlueScale` group (8, refused); `fonts/sfnt-programs-follow-their-format` (21), the largest row neither
  owner-gated nor another lane's, not started: its causes want a census before an ADR.

**Gates.** `final.sh` (both stamps 832c17240c237c7d), `-p` set `pdf-font` and its 32 reverse dependencies: fmt 0,
clippy 101 and windows 101 (one lint, `assert_is_empty`, in a new test), bins 0, nextest 0 (10 003 of 10 003, 85
skipped), audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, gates bins 0, `pdf-model`'s corpus 0, raster_golden 0,
drawn_while_read 101 (`bug1771477`, the intermittent of rounds 2829 to 2951; rerun alone 0), the validator's corpus 0
and unchanged, the converter's corpus 0 with the lines above changed, conformance 100 (this placeholder alone). The
test's line written `assert_ne!`, then fmt 0, clippy of the whole set 0, windows 0, the `followed_tests` 0 (66 of 66),
and conformance rerun alone on this record: 0 (555 of 555).
