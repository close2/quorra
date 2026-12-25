# 10074 — A walk is judged by the bands of the processors it runs on

Status: accepted. Session 3294. Builds the owner's `doc/questions/A2768`. Amends ADR 9782's point 5 and
answers what ADR 9805 left open. Code: `tools/conformance/test-support/machine_bands.rs`,
`tools/bands.sh`, `tools/bands.py`, `tools/daily-clocks.sh` and the four clock gates.

## Context

The daily clock run walks on the processors no other account reaches, sixteen of thirty-two, and was
judged by bands taken on all of them, because the script stated the account's whole count to the walk
and the fingerprint used it. On the first day six rows read outside for the processors alone, and about
half of the nineteen rows outside were faster than their bands (`doc/questions/Q2768`). The owner
answered: a set of bands for this machine on sixteen processors, beside the ones there.

## Decision

1. **A set is a machine directory, and its fingerprint says for which processors.** A walk on some of
   the processors its account may use states them out of how many, `processors=0-15 of 32`; a walk on all
   of them states the count, `processors=32`, as before. The walk reads its own list from its affinity
   mask; the count it cannot see is what `tools/daily-clocks.sh` hands it. Nothing else chooses: each gate
   finds the directory whose fingerprint is its own, so neither set can judge the other's walk.
2. **Which processors, and not how many.** Sixteen others share other caches and may be the second
   threads of the same cores. If the split between the accounts moves, the walk is on processors with no
   set, and says so.
3. **A set is taken from three daily runs, on three days.** Three is ADR 1969's own count of runs.
   Three days and not three runs of one, because the windows' launches moved by a third within minutes
   and a set has to hold what the days do. Every figure needs three kept readings; one a day declined
   for the load is a reading short, and a fourth day then supplies it. The set's `runs` file names each
   run and the commit it is of.
4. **Until its set is there and full, a walk on some of the processors judges no clock**, prints every
   figure under unbounded bands, and ends as a run that judged nothing. The day's record is then
   `NOT JUDGED`, each row says why, and the range for the bisect stays open. The counted rows are judged
   as ever. A walk on the whole machine without a directory still fails.
5. **`tools/bands.sh retake --days <run>…` takes the set** from the logs those runs left. It builds and
   walks nothing. It refuses fewer than three days, two runs of one day, a run whose tree moved, and
   runs that name different processors; and `retake` proper cannot write such a set, nor `--days` the
   whole machine's.
6. **A split by the device's clock level stays with the machine it was taken on.** A retake that starts
   from another directory's rows used to carry that directory's split over as its own.
7. **A run with no bands measures what the fullest directory states.** The harness took its rows from the
   first directory by name, which states `none` for two turns, so a retake could not have read them; it
   now takes the directory `tools/bands.sh template` does (ADR 4255).

## What the orchestrator types

Each day, on `main` with the lanes drained, as before:

```sh
tools/daily-clocks.sh --wait 1800
```

It keeps its logs under the name of its record, `<date>`, or `<date>-<time>` for a day's second run,
each with the `commit` it is of. After the third day, in a tree at `main`, with the three names:

```sh
tools/bands.sh retake --days 2026-12-25 2026-12-26 2026-12-27
```

If it answers that a figure has two readings of three, name a fourth day as well. It writes one
directory under `doc/checks/machines/`, which is committed as it stands. Then, in that tree:

```sh
cargo nextest run -p viewer-ui -p viewer-qt -p viewer-gtk -p render-raster -E 'test(bands) | test(both_windows_rows) | test(the_check_file)'
```

A later retake over the same set is the same command with newer days. It names each upper bound that
rises and writes nothing unless `--widen` says the rise is meant (ADR 8513).

The run of 2026-12-24 is not one of the three: it was judged by the whole machine's bands and its logs
name the whole machine.

## What this costs

Three days with no clock verdict. A slowing already in the tree on those days becomes the starting
point, which the question named. The whole machine's bands are judged only by a walk somebody
starts on every processor.
