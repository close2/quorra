# 8990 — `mbx` is the build cache, and the rule about the target directory keeps a different reason

Session 3099. Status: **accepted, applied on the machine and in the tools** (2026-12-20). The owner's
decision, "switch now", relayed after reading round 3054's measurement
(its report, kept with the orchestration's files). Amends ADR 0344 (the cache key it measured is sccache's; its
rule about the target directory stands for another reason). Touches ADR 1463 and ADR 1500 only where
they name `sccache`'s ceiling: the section of `tools/state.sh` and the line of
`tools/main-checkout.py` they added now read `mbx`'s. Code: `tools/state.sh` (`section_disk`),
`tools/main-checkout.py` (`disk`), `tools/round.sh` (check 4), `tools/worktree.sh` (a comment),
`tools/conformance/tests/owner_section.rs` (the planted cache). Prose: `doc/environment.md`.

## The question

`sccache` had been the `rustc-wrapper` since August. Round 3054 measured `mbx` 2.2.0
(`jdx/mr-boxington`) against it on this workspace, under load, in three pairs: should the build
cache change?

## What round 3054 measured, as its report states it

- **Warm second worktree, CPU time: meaningful.** `mbx` used 7 236 to 7 258 CPU-seconds in all three
  pairs against `sccache`'s 10 557 to 12 753, about 32 % less (median 7 253 against 10 692); the gap
  is larger than the spread inside either arm.
- **Cold, CPU time: suggestive only.** `mbx` cost more in all three pairs (median +18 %), but its own
  three cold runs spread over as much as the difference, and the arms were not like for like.
- **Wall time, cold and warm: not meaningful.** The load average sampled from 18 to 486 on 32 cores.
- `mbx` restored 569 compilations in the warm second worktree and still bypassed 1 362, every link of
  a binary or test harness, because the linker is `clang` with `-fuse-ld=mold` in the rustflags,
  which `mbx` cannot describe. `MBX_LINKER=mold@<version>` or `rust-lld` would make links cacheable;
  it was not tried, because it changes the link command.

## The decision

1. **`mbx` is the compiler cache for every plain `cargo` of the agent user.** Its Cargo shim
   (made by `mbx setup`) is first on `PATH` in the agent user's shell start-up file, below the
   Ansible-managed block. `build.rustc-wrapper = "sccache"` is removed from the agent user's Cargo configuration,
   because `mbx` defers to a configured wrapper; the previous file is kept with the orchestration's
   files. One setting is made in `mbx`'s own configuration: `gc.max_total_size = "30GiB"`, the
   budget for the whole of its cache directory (`mbx cache dir`).
2. **The linker stays `clang` with `mold`.** Whether to move to a linker `mbx` can model is the
   report's open question and is not decided here; it is the first thing a quiet-window rerun adds.
3. **The rule about the target directory stays and its reason changes.** ADR 0344 measured that
   `sccache` folds every `CARGO_*` variable into its Rust key, so an exported `CARGO_TARGET_DIR`
   moved the hit rate from 79 % to 0 %. That is not true of `mbx`: a probe crate with one
   dependency, built under a private `MBX_CACHE_DIR` into one directory by `--target-dir` and then
   into two others with `CARGO_TARGET_DIR` exported, restored 2 of 2 units both times
   (`mbx[cache]: 2 hits, 0 misses`). `mbx` records the environment a compilation *read* (its
   dependency information names `OUT_DIR`, `CARGO_PKG_VERSION` and the like), not every
   `CARGO_*` variable. A target directory named by `--target-dir`, by `build.target-dir` or by the
   environment is, to `mbx`, a plain directory it does not manage: it records where one is, and its
   collection removes the directory's unused units (`target.max_age`, units a lockfile no longer
   lists) and never the directory itself; `target.keep` exempts a checkout. What keeps the rule is
   trap 75: one exported variable names one directory for every tree the shell builds in, and a gate
   built there reads the first tree's `CARGO_MANIFEST_DIR`. `tools/round.sh` keeps its check and
   says that.
4. **The build directories are still pruned by hand.** `mbx gc` runs by itself (`gc.auto`, hourly)
   and evicts the store, the managed targets and the learned incremental state to fit the budget, so
   a full cache is still a cache forgetting its oldest objects and is still never pruned by hand. The
   directories under `$PDF_VIEWER_BUILDS` and the main checkout's are plain target directories, which
   `mbx` never removes, so the hundred-gigabyte rule of ADR 1500 and its `rm -rf <dir>/debug` stand,
   and `tools/state.sh disk` keeps printing each directory.
5. **What the tools report.** `tools/state.sh disk` and `tools/main-checkout.py` print the size of
   `mbx`'s cache directory (`MBX_CACHE_DIR`) against the budget (`MBX_GC_MAX_TOTAL_SIZE`, else the
   configuration file's `gc.max_total_size`), and the owner's item, when the cache is within a
   twentieth of it, is to raise `gc.max_total_size` with `mbx settings set` or leave it to evict.

## What was not superseded

The brief of this round named ADR 0264 as the one that made `sccache` the wrapper. It did not:
ADR 0264 is the thirteen fuzz targets and the lesson that `which` answers about `PATH`, not about the
disk, and it never mentions `sccache`. `doc/environment.md` cited it for the wrapper, which was a
mis-citation, and that sentence is gone with the entry; the lesson itself stands, and the
`cargo-fuzz` entry still cites it. ADR 0344 is amended, not superseded: its measurement, its
recommendations for a second checkout and its argument for `build.incremental = false` were
`sccache`'s and stay as the record of that cache.

## What it costs

- **The first cold build refills the store.** `mbx`'s cache held 122 MiB when this was written;
  `sccache`'s held 41 GiB of the old cache and is not read any more.
- **Cold CPU may be 18 % higher** than `sccache`'s (suggestive only), and the wall figures are
  unknown until a quiet window.
- **A bypass is not a miss.** Links of binaries and tests are uncached while the linker is `mold`
  through `clang`; `mbx explain --last` names them by cause. The `sccache` statistics' categories
  (`crate-type`, `multiple input files`) no longer apply and are not carried over.
- **A shell that did not read the start-up file** (a non-login tool shell, a service) resolves `cargo` to
  rustup's, and builds without a cache: `mbx doctor` says "Cargo shim is current but not
  active". A round that wants the cache checks `command -v cargo`.
- **The old server.** An `sccache` server started before the switch stays up for the processes that
  began under it, and is stopped in a quiet window, never by a round.

## Reopening

A quiet-window rerun of round 3054's cold and wall comparisons, with the linker arm added
(`MBX_LINKER=mold@<version>`), reopens decision 1 if `mbx` is slower on a quiet machine, and decision 2
if its links become cacheable.
