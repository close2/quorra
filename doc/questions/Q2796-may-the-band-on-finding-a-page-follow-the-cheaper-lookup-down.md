# Q2796 — May the band on finding a page follow the cheaper lookup down?

Source: round 3275, 2026-12-24; ADRs 9944, 9985; `doc/checks/turn-path.toml`. Asked in chat on the same day.
Status: **open** — answered when `A2796-may-the-band-on-finding-a-page-follow-the-cheaper-lookup-down.md` exists beside this file. The
next train of merges waits for it.

## What was found

`find_page_kinstructions` counts the thousands of instructions one page lookup executes, for the last of 4000 pages in a flat tree. Its
band is 6303 .. 6432. Finding a page read every page before it, at each of the five or more lookups of a turn.

Round 3275 notes beside the document what a lookup passed, so the next one steps over it. Six readings are now 16.094 to 16.202. The
answers were compared for every page of 8194 documents and are the same in all of them. The cost is at most 8 MiB of notes, and none at
the opening.

The figure is far below its band's floor, so the gate is red. No band moves without you, in either direction.

## The ask

1. **Take 15.93 .. 16.37** (recommended): the six readings widened by one per cent, as every counted band is made. A lookup that walks
   the pages again would then fail the gate, which is what the row is for.
2. **Keep 6303 .. 6432.** The row then stays red, or is judged by nothing, and the gain can be lost without a word.
