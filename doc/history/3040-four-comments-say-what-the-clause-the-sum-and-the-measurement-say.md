# 3040 — Four comments say what the clause, the sum and the measurement say

2026-12-18, `pdf-viewer-lane5`, branch `round-3040` on `main` `21baa9a83`. No ADR (comments and quotations only; ADRs 8525
to 8532 unused); no Q. Lane 5, the second audit lane: Q094's comment/count half (2476-C07, 2477-D04, D06, D07), each
re-read on `main`; no code's behaviour changed.

- **2476-C07** held. `area.rs` (module comment) and `compose.rs` now quote §10.7.4's own words, "painting any pixel whose
  half-open square region intersects the shape"; `area.rs`'s `trace` quotes §8.5.3.3.1 (not §8.5.3.3, whose subsection holds
  the sentence), "\[a]ny subpaths that are open shall be implicitly closed before being filled". Both checked against
  `doc/md/ISO_32000-2_sponsored_EC3.md`.
- **2477-D04** held. `dash_bound.rs` no longer says the fallback is exact where a period is finer than a pixel: the sum is an
  upper bound, exact only where no dash's caps reach the next dash's, and counts an overlap twice otherwise. The example
  (`[0 0.9]`, round caps, width 1: 0.873 against 0.840) is worked by hand and says it was not run.
- **2477-D06** held, six sites, no number invented. `blending::resolve` now gives ADR 3702's turn (105.56 ms before the
  rectangle cut and this division, 75 to 90 after, the two together) and says its own share is unmeasured; the strip
  planner's constants cite ADR 1882's planner (231 to 351 ms serial, 43 to 48 on twenty-four threads) and say as constants
  they are unmeasured; `replay_ratio` gives its serial 470 M of 5 964 M instructions; `DisplayList`'s drop threshold, the
  `collapses` and `narrowest_rectangle` memos and `press_conversion::split` say plainly they are unmeasured.
- **2477-D07**: `mitre.rs` was already corrected (ADR 5325 cited, `long_mitre_census` named): answered. `degenerate.rs` drops
  the 974-document count and says no census counts the shortest dash entry; `transfer_channel.rs` names
  `transfer_function_census` for the count.
- **Teaching**: the page walk's Stages 3, 4, 5 and 6 and the glyph walk's Stage 5 and whole walk rest on edited files; each
  re-read whole, true as written, stamped.
- **Ledger**: no row moved (no clause's status changes). No owner audit file was edited.
- **Left**: Q094's 2475-R04 to R13 and 2476-C04 (Opus); 2477-D02, which owns the reason `degenerate.rs` once quoted a count;
  the six unmeasured sites above, each owed a `cargo bench` pair if a round wants a figure.

**Gates.** `final.sh` (`-p` over `pdf-render` and `render-cpu` and every reverse dependency, 41 packages, one run, its two stamps
equal): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 656 of 12 656, 93 skipped; audit-diff failed 0, expected 0),
rustdoc 0, fuzz 0, conformance 100: its one failure, `install_refuses_until_main_names_the_batch_then_writes_only_main_s_target`,
is the install's release build dying on `sccache rustc -vV` (exit 2), not a test of this change; conformance alone, rerun on
this record: 0 (559 of 559).
