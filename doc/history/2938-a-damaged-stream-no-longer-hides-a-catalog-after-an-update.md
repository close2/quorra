# 2938 — A damaged stream no longer hides a catalog after an update

2026-12-15, `pdf-viewer-lane5`, `round-2938` (`main` at e41166898), an audit round. ADRs 7709–7711.

- **The fuzzed insertion's cause (ADR 7709).** Not `XrefTable::declared_and_unread`: it still holds
  for the catalog in the written file. The header scan lost the catalog. The source's object 11
  states a `/Length` no `endstream` confirms and has none after it, so the scan stepped over
  nothing. The update appends objects that end in `endstream`, and the searched extent then ran
  across the source's own section and over the catalog's header. §7.5.6 ends each revision in its
  own section, so the scan is handed the chain's section offsets (`XrefTable::section_offsets`),
  and an extent containing one steps over nothing. `update::reads_back` stays as the guard. The
  insertion now writes a file entered through its catalog, with two pages (`fuzzed_assembly.rs`).
  `cross_references.rs` tests the chain with and without an appended stream. Neither passes
  without the change.
- **2345-T06 (ADR 7710).** `Program::units_per_em` is `1 / s` from the cleartext `/FontMatrix`
  (`type1_matrix::stated_scale`), kept wherever `read-fonts`' integer is that value rounded.
  `has_default_matrix` asks the same value. Four tests, none passing without it: 0.0015 at 666⅔,
  the quarter turn at the same scale, a 500-unit advance at 0.75 em, 0.0010004 not the default.
- **The flake (ADR 7711)** is the display, not the test: Xvfb resets when its last client leaves,
  and a client connecting during the reset fails `gtk_init_check`. Eight pinned busy loops beside
  each run: `xdpyinfo` failed 116 of 5 009 connections, 0 of 31 743 with `-noreset`. The named test
  beside short clients failed GTK init in 1 of 358 runs, 0 of 319 with `-noreset`. CI's two GTK
  suites, this round's `final.sh` and `doc/environment.md` pass `-noreset`.
- Ledger: §7.5.6 and §9.6.2.1 gain a test pair and a sentence each. Teaching: "how a page lands"
  Stage 1 (names ADR 7709), "how a form field is filled" Stage 6 (unchanged), "how a glyph
  reaches the screen" Stage 2 (fraction kept) and The whole walk re-read and stamped.
  Owner audit files: none. No question.
- Left: the final template's `xvfb-run` lacks `-noreset`, and nothing gates a new step without it;
  `confined::tests::pressing::a_press_on_a_control_runs_the_widget_s_down_action_through_the_worker`
  failed once in three loaded runs (`held` not empty after `settled`); `read-fonts` truncates a
  Type 1 matrix's translation.

**Gates.** `final.sh` (stamps 9a8bc36b6b1afd30, equal), `-p` set `pdf-syntax` and its 36 reverse
dependencies, nextest under `xvfb-run -noreset`: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (11 604
run, 11 604 passed, 93 skipped), audit-diff 0 (failed 0, expected 0), fuzz 0, fuzz_assembly 0 (300 s),
both archive corpora 0, `pdf-model`'s corpus 0 and drawn-while-read 0; doc 101 (a private intra-doc
link), conformance 100 (this placeholder, a `repair_census` site, a `names` path), raster golden 101
(the two pages ADR 7710 moves, regenerated). After comment-only fixes, `final2.sh` on the final source
(stamps a24e0b4de9d6d817, equal): fmt 0, clippy 0, doc 0, raster golden 0, fuzz 0, conformance 100
(this placeholder alone, 539 of 540). Conformance rerun alone after this paragraph was written: 0 (540 of 540).
