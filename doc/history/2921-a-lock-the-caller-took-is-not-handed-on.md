# 2921 — A lock the caller took is not handed on, and a holder outside any walk is named

2026-12-15, `pdf-viewer-lane7`, branch `round-2921` on `main` `04b772af8`. ADR 7573; ADRs 7574 to 7580 and Q2422 are
unused.

- **The incident** (02:10–05:06 UTC): a `--lock` run of `cargo test` under a bare `flock` of the orchestration's
  `walk.lock`, not of `heavy-walk.lock`, so `lock_take` did not know its descriptor as a
  lane and `without_lanes` handed it to `cargo`; the `sccache` server held it for three hours, and the queue said
  `behind unknown`, `/proc/locks` naming the `flock` that had exited.
- **Closed** (`tools/bounded.sh`): `without_lanes` closes every descriptor `held_lock_fds` finds — one whose
  `/proc/<pid>/fdinfo/<n>` lists a `FLOCK` or `OFDLCK` lock, which the kernel lists only for the description that
  took it — so a caller's lock of any file, under `--lock` or without it, ends with the command; the caller's
  process holds it meanwhile. The subshell exports `HEAVY_WALK_HELD_BY` wherever it holds a lane, so `--held` under
  a bare `flock` of the lock still answers yes. `tools/batch.sh`'s gates and `arms` run through the wrapper and
  need nothing of their own; `tools/places.sh` only names the files.
- **Named**: `lock_holder` believes `/proc/locks`' pid only while that process holds the lock; failing it and the
  `.holder` file, `lock_holders` finds the holders by their descriptors and `inside_a_walk` reads each parent chain
  for a `flock` or a wrapper. One with neither is `held_by_a_process_outside_any_walk:_<pid>_<comm>` on the line,
  and `lock_queued` says `held by a process outside any walk: <pid> <comm>` once per holder, whenever found.
- **Tests**: self-test cases 8a (a daemon left under a caller's `flock` of another file, with `--lock` and
  without: `flock -n` succeeds after the return, the daemon has no descriptor; `--held` under a bare `flock` of the
  lock) and 8b (the incident's shape: a `sleep` holding a lock its `flock` left; the queue names it by pid and is
  granted once it is gone), run by `conformance`'s `the_bounded_wrappers_self_test_holds`. Calibrated: with the
  closing taken out 8a fails, with the search taken out 8b fails on `behind unknown`; `main`'s wrapper leaves the
  caller's lock held by the planted daemon.
- **Docs**: trap 131's body and row (the inheritance path, the fix, `flock -o` outside the wrapper); the
  wrapper's header; ADR 7573 amends ADR 1674 section 3.
- **Left**: the orchestration's gate template still puts its walks under a bare `flock` of `walk.lock`, safe now
  through the wrapper; `flock -o` is the form for a lock taken around anything else.

**Gates.** `final.sh` (`-p conformance`, no crate touched; stamps equal at its start and end): fmt 0, clippy 0,
worker bins 0, Windows lint 0, doc 0, `tools/bounded.sh --self-test` alone 0; nextest and conf 100, the same three
conformance tests (audit-diff: 3 failed, 0 expected): this paragraph's placeholder, the trap spelling a `--lock` run
with no kind, the ADR naming a path outside the tree. Wording fixed in the ADR, trap and record, this paragraph
written, then conf rerun on the final source: conf 0.
