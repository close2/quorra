# Q2821 — May the band on finding a page follow a cheaper object load down?

Source: round 3322, 2026-12-25; ADR 10184; `doc/checks/turn-path.toml`.
Status: **open** — answered when `A2821-may-the-band-on-finding-a-page-follow-a-cheaper-object-load-down.md` exists beside this file.
The train that carries round 3322 waits for it.

## What was found

`find_page_kinstructions` counts the thousands of instructions one page lookup executes, for the last of 4000 pages in a flat tree. Its
band is 15.93 .. 16.37 (Q2796 asked for it).

Round 3322 made the loading of every object cheaper, to win back what the opening of `opt_demo.pdf` had crept up by. A page lookup loads
one object, so it became cheaper by the same amount. Five
readings taken by hand are 15.572 to 15.675, and the gate's own two are 15.62; at the round's base it was 16.17. It finds the same page.

The figure is below its band's floor, so the gate is red. No band moves without you, in either direction.

## The ask

1. **Take 15.41 .. 15.84** (recommended): the readings widened by one per cent, as every counted band is made.
2. **Keep 15.93 .. 16.37.** The row then stays red, or the cheaper load is taken out and `opt_demo.pdf` opens above its ceiling again.
