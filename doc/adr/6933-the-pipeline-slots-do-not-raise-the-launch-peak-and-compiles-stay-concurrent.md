# 6933 — The pipeline slots do not raise the launch peak, and compiles stay concurrent

Session 2841. Status: **accepted**. Settles round 2834's `launch_path` miss. Context: ADR 6879 (one
slot per pipeline); ADR 6766 (a miss is read before a band moves); ADR 3957 (`peak_anon_mib`, the
median of nine children); CLAUDE.md principle 2.

## The question

Round 2834's gate read `PDF20_AN001-BPC.pdf`'s `peak_anon_mib` at 6.578 against a band of 4.0 to 6.5.
In its whole-gate runs with only the four pipeline files swapped, its two readings (6.578, 6.215) sat
above base's two (5.875, 5.758). The reading it proposed was that compiles which had queued behind
the store's one lock now overlap in the driver, so their working memory adds up. The cure it proposed
was one driver compile at a time: a lock held across each `create_render_pipeline`, which lookups,
layouts and built pipelines never take.

## What was measured

That cure was built, with its test. Three release builds of `launch_path` were made from one tree,
with only the four pipeline files differing: base (`main` after round 2828), round 2834, and the cure.
The gate's own children were then run straight from each build on that document, so the binary was
the only thing that changed. There were six blocks, with the arm order rotated each block. In each
block every arm ran nine memory children (phase `first-page-device-first+small-pages`: the whole
allocation less the child's own device, as the gate takes it) and nine `first-page` children. That is
54 children of each kind per arm, under `walk.lock`, at one-minute loads of 24 to 75.

| arm | peak_anon, median of 54 | q1 .. q3 | block medians of nine | first page, median of 54 |
|---|---|---|---|---|
| base | 6.027 MiB | 5.346 .. 6.250 | 5.484 .. 6.156 | 156.0 ms |
| round 2834 | 6.006 | 5.464 .. 6.439 | 5.727 .. 6.406 | 154.0 |
| one compile at a time | 6.229 | 5.662 .. 6.647 | 5.742 .. 6.727 | 140.3 |

The chance that a child of one arm reads above a child of the other was 0.56 for round 2834 over
base, 0.64 for the cure over base and 0.58 for the cure over round 2834. On first-page time it was
0.51, 0.44 and 0.44. A median of nine moved by 0.7 to 1.0 MiB between blocks within every arm, and one
of the cure's blocks read 6.727, above the band.

## The decision

1. **The slots do not raise the peak.** Base and round 2834 read the same, to 0.02 MiB on the median
   of 54 children. Round 2834's 6.578 is one median of nine from the top of a spread that every arm
   shows. Two whole-gate runs per arm cannot separate trees whose block medians span 0.7 MiB.
2. **The compile lock is not taken.** It did not lower the peak, and it read higher if anything. Its
   cost is the one CLAUDE.md principle 2 forbids: a frame that must compile its own pipeline would wait
   for the warm-up thread's compile of another one. With no gain to pay for that, the store keeps ADR
   6879's shape, and compiles of different pipelines overlap.
3. **No band moves.** In this reading base's block medians stayed under 6.5, so the miss is not shown
   on `main` (ADR 6766's rule). The edge is 0.35 MiB above base's highest block median. A quiet retake
   belongs to `tools/bands.sh retake` on an idle machine, not to this round.

## Consequences

- Round 2834 can merge on this reading. If its gate reads this row at the band's edge again, that is
  the spread recorded here, not a regression.
- The session worked in `~/scratch/agent/r2841/`; every figure the decision rests on is in the table
  above.
