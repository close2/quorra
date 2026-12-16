# 7997 — A slow corpus entry, with `main`'s instruction count, holds no merge

Session 2974. Status: **accepted**. The owner's A2460 ("Q2460 agreed", 2026-12-16), built. Context: ADR 7877
(the page that raised it), ADR 7061 (the `turn_path` precedent), ADR 5021 (counts claim, clocks guard). No ledger
row: this is a gate's reading, not a clause.

## The rule

`pdf-model`'s corpus walk (`tests/corpus.rs`) times each document by the wall clock beside every other
document on the same cores, and calls one past `PER_DOCUMENT_BUDGET` (30 s, unchanged) `slow`. A `slow` entry
**does not hold a merge** when all three are read; any other holds, as before:

1. the walk read it at a one-minute load **over ten** (a quiet machine has no load to blame);
2. the document runs **under 30 s alone** — the least wall of this tree's counted runs;
3. `examples/open_one` (the walk's work for one document: open, page one, interpret, the CPU raster), in the
   walk's `gates` profile, **two runs an arm alternated** `main`, tree, tree, `main`, each under
   `perf stat -e instructions:u` and `ulimit -v`, counts for every run of the tree **within 0.5 %** of the mean
   of `main`'s — ADR 7061's width for a child that waits on nothing.

**No list of documents.** `KNOWN_SLOW` stays empty and is not where a release goes: a new slow page is a
regression until its count says otherwise, run by run. A machine that refuses `perf stat`, a counted run
that fails and a load the walk could not read all hold.

## Where it is applied

- **The walk** records the load beside each `slow` entry (`Slow`, read from `/proc/loadavg` when the entry is
  found) and prints `slow: <name>: <s> s at load <l>`. Its slow assertion is now the **last** of the test, so
  a run it fails was held by slow entries alone, and it says so on a line of its own ("held by slow entries
  alone") before panicking. Every population and every other assertion has spoken first.
- **`tools/slow-release.sh`** reads such a run's output (or one `--entry`): it refuses a run without that line
  (exit 2), holds a quiet-machine entry without building anything, and otherwise builds `main`'s arm from
  `git archive` under `$SLOW_RELEASE_HOME`, kept for the next reading of that commit, and the
  tree's arm in the walk's own target. One line an entry — verdict, the walk's time and load, the least wall
  alone, both arms' counts, the worst deviation — and a summary `slow-release: N released, M held`. Exit 0
  only when every entry is released.
- **The merge** (`tools/batch.sh`'s `run`): a `t2-corpus` failure that carries the line is handed to the
  script under the walk lock before the gate's line is written; released, the line is green and ends in the
  script's summary; held, the script's lines are in the gate's failure tail.
- **The round's recheck** (`final.sh`): the same, as a `slow_release` stage after the `corpus` stage.
- `tools/conformance/tests/slow_release.rs` holds the half decided before counting, and the two lines'
  shared shape between the walk and the script.

## Cost, written down

`main`'s arm links this tree's checked-out submodules rather than fetching its own pins, so a round that
moves a pin reads both arms at the new one. A cold build of `main`'s arm is about eight minutes; a merge pays
it once per `main`. Wall in the two-arm reading is the page's own cost four times (Type 3: about 30 s).

## Shown both ways

`ContentStreamNoCycleType3insideType3.pdf` with ADR 7877's reading (45.8 s at a load of 52.30), `main`
`c026406ba` against the tree, `--entry`, at loads of 30 to 120 (other lanes' builds):

| arm | `main` (two runs) | tree (two runs) | worst | alone | verdict |
|---|---|---|---|---|---|
| this tree | 32.168 / 32.171 G | 32.161 / 32.166 G | −0.03 % | 6.4 s | released |
| a copy with two hundred million steps planted in `CpuRasterizer::rasterize` | 32.143 / 32.182 G | 32.911 / 32.924 G | +2.37 % | 7.7 s | held |

The planted copy ran under the same `ulimit -v` (16 GiB) and the same script; its arm's wall stayed under
30 s, so the count alone held it — which is the point: seconds would have released it.
