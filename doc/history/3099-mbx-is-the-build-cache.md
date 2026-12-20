# 3099 — `mbx` is the build cache

2026-12-20, `pdf-viewer-lane5`, branch `round-3099` on `main` `efdbe3c4f`. ADR 8990 (8991 to 8997
unused); no question. Lane 5.

- **The decision** (the owner, 2026-12-20, "switch now", after round 3054's measurement): `mbx` 2.2.0
  replaces `sccache` as the compiler cache. Done on the machine before this round: the Cargo shim
  first on `PATH`, `build.rustc-wrapper` removed from the user's Cargo configuration, `gc.max_total_size =
  "30GiB"`. ADR 8990 records the measurement as its report states it (warm second worktree −32 % CPU,
  meaningful; cold +18 %, suggestive; wall, not meaningful under load), what changed and what it costs.
- **ADR 0344 is amended, ADR 0264 is not.** 0264 is the thirteen fuzz targets and the lesson that
  `which` answers about `PATH`; it never names `sccache`, and `doc/environment.md` had mis-cited it
  for the wrapper. 0344's measurement is `sccache`'s and stays as that record; its rule stands for
  another reason (below). The amended line sits on top of it.
- **An exported `CARGO_TARGET_DIR` no longer costs the cache anything**, measured: a probe crate built
  into one directory by `--target-dir` and into two others with the variable exported restored 2 of 2
  units each time under `mbx`. The rule stays for trap 75's reason (one exported variable names one
  directory for every tree the shell builds in), and `tools/round.sh` check 4 says that instead.
- **`doc/environment.md`**: the `sccache` entry is rewritten as what is about `mbx` (shim and `PATH`, the one
  budget, the target directory, the instruments, the linker bypass); the disk and storage entries and the
  owner's-list legend name `mbx`'s budget. The one `sccache` left is a trap's history (the slow Miri run).
- **Tools**: `tools/state.sh disk` prints `mbx: 127M in <the cache directory>, budget 30GiB` (the budget read
  from `MBX_GC_MAX_TOTAL_SIZE` or `gc.max_total_size`; with neither, no figure is invented);
  `tools/main-checkout.py` reads the same, owes the budget item within a twentieth of it and none when
  no budget is configured; `tools/round.sh` and `tools/worktree.sh` carry the new reason; the planted
  cache in `owner_section.rs` is an `mbx` cache over a budget of one kibibyte.
- **Left as written**: `tools/bounded.sh`'s comments on `sccache`'s server holding the walk lock are the
  incident they record. The agent files outside the tree are the orchestrator's, replacement lines in the report.
- **Not decided here**: the linker. Every link of a binary or test harness is a bypass while it is `clang`
  with `mold`; a quiet-window rerun adds `MBX_LINKER` as an arm (ADR 8990, "Reopening").
- **Ledger**: no row moves; no clause is touched. **Teaching**: no stamped walk rests on these files.

**Gates.** `final.sh` over `conformance`, the one crate with a Rust change (a test file; nothing
depends on it): fmt 0, clippy 0, bins 0, Windows lint 0, rustdoc 0, conformance 0 without `records`
(562 of 562). Its nextest stage exited 100 on 565 tests: `records` (this paragraph, absent then) and
`evidence`, which refused the ADR and this record for naming files outside the tree; both were
reworded while the run was under way, the conformance stage read the reworded text, and the two
stamps differ for that reason alone. Nothing in `expected-failures-current.json` names this crate, so
the audit difference is empty. Fuzz not run: no public type changed. Then `records` alone, on this
paragraph: exit 0.
