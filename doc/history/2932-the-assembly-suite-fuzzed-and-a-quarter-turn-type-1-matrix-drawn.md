# 2932 — The assembly suite fuzzed, and a Type 1 matrix with no vertical scale drawn as stated

2026-12-15, `pdf-viewer-lane5`, `round-2932` (`main` at 6e069f8c7), an audit round. ADRs 7661, 7662.

- **2366-Z08, the assembly half (ADR 7661).** `fuzz/fuzz_targets/assembly.rs` hands one input, as
  sources 0 and 1, to `pdf_transform::apply` under `Budget::default()` (`Limits::DEFAULT`). It runs
  every verb that writes a whole PDF: split three ways, merge, page edits, optimise plain and
  linearised, redaction, and four §7.5.6 updates. No verb may panic. Every file a verb writes must
  re-open, with a catalog wherever its source had one. Seeds come from `document`'s recipe (`seeds.sh`,
  `seed_page.py`), and `doc/verify.md` has the target's line. The validator's half was round 2696's
  `d5489f08d`.
- **Runs** (`-fork=3`, `-timeout=60`, 4 GiB): 900 s over a smoke set, 15 131 executions, seven
  crashes in two classes; 1 380 s over the 11 008 seeds, stopped by hand inside fork mode's initial
  pass, no crash; `final.sh`'s 600 s after the fixes, 2 571 executions, no crash, timeout or OOM.
- **Crashers, two classes, all kept** in `crates/pdf-transform/tests/fuzzed/` and tested in
  `fuzzed_assembly.rs`. (a) An update over a source whose `/Root` names no dictionary writes a file no
  less enterable than the source, so the property is qualified, not the code changed. (b) An insertion
  whose source reaches its catalog only through a repaired section entry wrote a file that re-opened
  with no catalog. `update::reads_back` now refuses such an update by name (§7.5.6, §7.7.2).
- **2345-T03 (ADR 7662).** §9.6.2.1 NOTE 1 defers to the Type 1 format, which bounds no element of
  `/FontMatrix`, so a quarter turn is legitimate. Where `read-fonts` refuses a zero fourth element,
  `type1_matrix.rs` reads the program at `[s 0 0 s 0 0]` and carries each point through the stated
  matrix over `s`. A singular matrix is refused by name (`Type1Error::SingularMatrix`), a choice while
  the format is not under `doc/`. The CID-keyed CFF writer refuses a composed program. Eight tests.
- Ledger: §9.6.2.1 gains `type1_matrix.rs`, two tests and a sentence; §7.5.6 gains the insertion
  test. Teaching: "how a glyph reaches the screen" Stage 2 and The whole walk re-read; Stage 2 now
  names the composition and `type1_matrix.rs`, and both are stamped. Owner audit files: none. No question.
- Left: the reader-side cause of (b), `XrefTable::declared_and_unread` once a newer section chains
  to an unread entry; T06 (units per em rounded); upstream normalisation by the second element.

**Gates.** `final.sh` (both stamps 0b0179169931e595), `-p` set `pdf-font` and its 32 reverse
dependencies: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (9 872 run, 9 872 passed, 85 skipped),
audit-diff 0 (failed 0, expected 0), doc 0, fuzz 0, fuzz_assembly 0, the validator's corpus 0, the
converter's corpus 0, and `pdf-model`'s corpus 0, raster golden 0 and drawn-while-read 0. Conformance
100: this paragraph's placeholder, and `repair_census` on seven `.ok()` sites in `type1_matrix.rs`.
Those sites gained `// not a repair:` comments (comments only; `repair_census` 0, Stage 2 re-read
and re-stamped); conformance rerun alone after this paragraph was written: 0 (540 of 540).
