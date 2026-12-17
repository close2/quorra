# Q2517 — May `PDF20_AN001-BPC.pdf`'s `peak_anon_mib` band take the high-water this machine now reads?

Source: round 3016 (A2502); `doc/checks/launch-path.toml`.
Status: **open** — answered when `A2517-may-pdf20-an001s-peak-anon-mib-band-take-the-high-water-this-machine-now-reads.md` exists beside this file.

## What the round found

Measuring `launch_path` for A2502, the round found a second counted row out of its band, one it was not
asked to move: `doc/PDF20_AN001-BPC.pdf`'s `peak_anon_mib` read **6.527** and then **6.594** MiB in two
runs of `round-3016`, against the band 4.0 .. 6.5. In each run the figure is the median of nine children,
and the children spread 5.21 to 7.49 MiB within a single run.

The round changed nothing that allocates on that page's path. The ring's copy out reads the same bytes
into the same buffer. The `loca` repair (ADR 8109) builds a small table map once per TrueType load and
keeps nothing unless it repairs. The archive change is not on the launch path. `main`'s own runs today, in
round 3000's A/B (`~/scratch/agent/r3000/ab/B*.log`), read 5.99 to 6.41. Round 3000's branch read up to
6.516, also past the ceiling. Rounds 3001 and 3002 read 6.00 to 6.43. The band's comment derives it from
4.879 to 5.785 MiB over five runs in rounds 2259 to 2266. So the figure has risen on `main` since the band
was set, and it now sits at the ceiling.

A third run, `final.sh`'s on the final source, read this row in band at 6.043. In that run
`doc/ISO_32000-2_sponsored_EC3.pdf`'s `peak_anon_mib` fell below its floor instead: 13.359 against
13.5 .. 17.5. Every instruction, byte and call count but the one A2502 moves stayed in its band in all three runs. The memory
rows move by a few tenths of a mebibyte from run to run on this machine and under this load (a one-minute
load average of 89 in the first run).

A counted row out of its band is a stop, and only the owner widens a band. The round did not widen it, and
its `launch_path` gate fails on whichever memory row a run puts past its edge.

## The ask

Which of these?

1. **Widen it to the figure as read now**: five runs of `main` at a quiet load, this file's allocation
   rule. The band would be about 5.5 .. 7.0.
2. **Find what raised it first**: a round bisects the rise from the 5.8 MiB the band was set on to the
   6.2 MiB `main` reads now, and the band stays where it is.
3. **Hold the round's merge** until a run of `main` reads this row inside its band.

*Recommendation: 2, then 1 if the rise is accounted for.* A band that a whole run's median crosses on
an unchanged `main` now measures the machine's spread. But the rise came from somewhere, and no round
has said where.
