# Q2644 — May ISO 32000-2's launch row be retaken now that its open is cheaper?

Asked by session 3144. **Not a blocker**: the code is right either way, and only the launch walk's
ISO 32000-2 row stays red until this is answered. ADR 9350 has the measurement.

## What the row reads

| figure | band | `6c8c7b458` | main (`04b25a283`) | with ADR 9350 |
|---|---|---|---|---|
| `open_kinstructions` | 18 503 .. 18 878 | 18 701.7 | 19 038.3 | 18 365.1 |
| `peak_anon_mib` | 13.5 .. 17.5 | in band | 13.45 | 13.45 on 3131's tree, 13.7 in the gate run (a high-water; within its band there) |
| `open_heap_mib` | 1.99 .. 2.44 | in band | 1.58 | 1.58 (unchanged) |

Main's open was 336.9 thousand instructions over the ceiling: `552df04f5` (ADR 9128) made the PNG
predictor's output the `Arc` handed on, and the fat-LTO build of the function the predictor is inlined
into spent three more instructions on each of the 112 269 rows. ADR 9350 gives the row loop a function
of its own, which spends 33 a row where `6c8c7b458` spent 38: the open is now under the floor by 137.9.
The heap's floor fell with `552df04f5` itself — the stream is held once rather than copied out
of a `Vec` — and ADR 9350 does not touch them.

## The question

All three figures are the program doing less than the band was taken on. The file's rule retakes a band
when that happens ("Moved for ADR …", as ADRs 7486, 7526 and 7703 did for this row), but this round was
told to move no band. **May the row's `open_kinstructions` and `open_heap_mib` (and `peak_anon_mib`, should it
fall under its floor again) be
retaken by `doc/checks/launch-path.toml`'s rule on the tree that carries ADR 9350?** If yes, the next
perf round retakes the three and the row is green; if no, the row stays red low and the bands say what
the open used to cost.
