# 9455 — A perf gate built under another profile than its bands' is refused before it measures

Session 3157. Status: **accepted** (2026-12-21). Amends ADR 1513's "prints without judging under
any other" for both perf gates. Code: `crates/viewer-ui/tests/launch_path.rs` and
`crates/render-raster/tests/turn_path.rs` (`refuse_another_profile`).

## The question

Round 3152 read main's counted `launch_path` with seven rows out of band and `turn_path`'s
command-count witnesses five out of twelve under the `test` profile, against twelve of twelve under
`release`, while the merge's clerk read three of the seven in band. Which profile were the bands
taken under, which does each runner build, and can a counted row be read under the wrong one?

## What each side reads

Both check files say `profile = "release"`. Every runner builds that: `tools/batch.sh gates`
(`t2-turn_path`, `t2-launch_path` and their three programs, all `--release`), the round's
`final.sh` template, `tools/state.sh`'s `launch` and `turn`, `tools/bands.sh` and `doc/verify.md`.
Round 3152's own launch walk ran under `release` too (its log: "this run is `release`"); only its
hand-run `turn_path` was a `test` build.

But nothing *stopped* the wrong one. `launch_path` checked the profile for its clock figures alone;
its counted rows were judged under any profile. `turn_path` declined its clocks under another
profile and still judged every witness. A `cargo test` without `--release` was therefore a verdict
on a program nobody runs.

## Why the readings differed

- **The witnesses: the sandbox's worker, not the optimiser.** A test binary finds
  `pdf-sandbox-worker` beside itself, in its own profile's directory, and `cargo test` builds no
  other package's binary. Round 3152's `test` binary was linked at 14:51, and the `debug/` worker
  there now was linked at 15:06, by the round's later `bins` stage: what the walk found was an
  older tree's worker or none. The same `test` binary, run by hand as the gate's child: with a worker
  from its own tree, `issue12841_reduced` drew 2 commands and `22060_A1_01_Plans` 70 — the
  `release` witnesses exactly; copied where no worker sits beside it, 1 and 54 — round 3152's
  readings exactly. Every confined decode refused, so each image was a command fewer.
- **The three `frame_kinstructions` rows: a commit, not a profile.** Round 3152's tree was
  `635ee64c8`; ADR 9246's fix (round 3131) landed in the train after it, so the clerk's `release`
  run on that train read 9952.6, 3258.7 and 2912.7 in band and round 3152's read 9986.5, 3294.2 and
  2942.2 out — both under `release`.
- **An instruction count does move with the profile**, by the optimiser: `Cargo.toml`'s table above
  `[profile.release]` measured `callgrind_open` 4.06% to 12.30% higher under thin LTO (ADR 0666),
  wider than any counted band here.

## The decision

Each gate compares the profile its binary sits in (`pdf_sandbox::beside`, ADR 2914) with the check
file's and fails before it measures anything when they differ, naming the command that runs it
right. The branches that used to decline under another profile are gone, since nothing reaches
them. `release` and `bench` share Cargo's `release/` directory and are both accepted.

## What it costs

A hand-run `cargo test` of either gate without `--release` now fails in under a second instead of
printing figures nobody judges. Those figures were a different program's; `doc/verify.md` and
every runner already spell `--release`.
