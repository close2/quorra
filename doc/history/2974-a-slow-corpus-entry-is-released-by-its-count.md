# 2974 — A slow corpus entry is released by its count

2026-12-16, `pdf-viewer-lane3`, branch `round-2974` on `main` `c026406ba`. ADR 7997 (7998 to 8004
unused); no question. Lane 3, the owner's A2460 built.

- **The rule** (ADR 7997, A2460): a `slow` entry of `pdf-model`'s corpus walk holds no merge when the walk
  read it at a one-minute load over ten, the document runs under 30 s alone, and `examples/open_one`'s
  user instructions, two runs an arm alternated, are within 0.5 % of `main`'s for every run of the tree.
  No list: `KNOWN_SLOW` stays empty. The 30 s detector is unchanged.
- **The walk** (`tests/corpus.rs`): each `slow` entry carries the load read when it was found
  (`slow: <name>: <s> s at load <l>`); the slow assertion is now the last, and a run it fails prints
  "held by slow entries alone" first, so every other verdict has already passed.
- **The release** (`tools/slow-release.sh`): reads that run (or one `--entry`), refuses any other
  failure, holds a quiet-machine entry without building, builds `main`'s arm from `git archive`
  under `$SLOW_RELEASE_HOME` and the tree's in the walk's target, counts `main`, tree, tree,
  `main` under `perf stat -e instructions:u` and `ulimit -v`, and prints one line an entry and a summary.
  Wired into the merge (`tools/batch.sh`'s `run` for `t2-corpus`, its summary on the gate's line) and
  this round's `final.sh` (`slow_release`). `doc/todo/02`'s corpus line points at it.
- **Shown both ways** (ADR 7997's table): the Type 3 inside Type 3 page at ADR 7877's reading, released
  at −0.03 % (32.17 G both arms, 6.4 s alone); a copy with two hundred million steps planted in
  `CpuRasterizer::rasterize`, held at +2.37 % with 7.7 s alone — the count held what seconds would not.
- **Held by test**: `tools/conformance/tests/slow_release.rs` (a run failed otherwise is not offered, a
  quiet or unread load holds without a build, the walk's lines are the script's pattern).
- **Ledger**: no row (a gate's reading, no clause). No stage stamped: the teaching stamp check passed
  before the gate run, and no stamped stage rests on these files.
- **Left**: nothing of A2460. Lane 3 takes general bottom-up work from `doc/todo/` next.

**Gates.** `final.sh` (`-p pdf-model -p conformance`, with `pdf-archive-convert`'s tests; only a test file of
`pdf-model` changed, so no reverse dependency's library moved), stamps equal: fmt 0, bins 0, Windows lint 0,
rustdoc 0, fuzz 0, corpus 0 (974 documents, 0 slow, so `slow_release` not needed), raster_golden 0,
drawn_while_read 0; clippy 101 (`expect_used` in the new conformance test), nextest 100 (5481 of 5484; the
three were conformance's: the new script without the task budget, a scratch path named in ADR and record,
this paragraph's placeholder), conf 100 (the same). Fixed; rerun on the fixed source: fmt 0, clippy 0
(`pdf-model`, `conformance`), Windows lint 0, conformance 100 (558 of 559, this placeholder alone), then
conformance alone on this record: 0.
