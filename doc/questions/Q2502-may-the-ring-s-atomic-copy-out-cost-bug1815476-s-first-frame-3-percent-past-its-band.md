# Q2502 — May the ring's atomic copy out cost `bug1815476.pdf`'s first frame 3.3 % of instructions, past its band?

Source: round 3001 (A2486); ADR 8213 on branch `round-3001`.
Status: **open** — answered when `A2502-may-the-ring-s-atomic-copy-out-cost-bug1815476-s-first-frame-3-percent-past-its-band.md` exists beside this file.

## What the round found

A2486 chose to read the confined ring's shared mapping with relaxed atomic loads instead of a plain
copy. Round 3001 built it (ADR 8213, on branch `round-3001`, commit `1160e8189`) and measured what it
costs:

- In cache, a slot's copy out is 27 to 51 % slower (ADR 8213); a whole frame was not measurably slower on
  the timing rows, which an A/B against `main` at equal load put within 3 % or quicker.
- `launch_path`'s counted, load-free row is past its band: `doc/pdf.js/test/pdfs/bug1815476.pdf`, the
  instructions a first frame executes (`frame_kinstructions`), **44 624.7 k** against `main`'s 43 213.6 k
  (+3.3 %), band 42 368 .. 43 225 (`doc/checks/launch-path.toml`).

A counted row out of its band is a regression, and only the owner widens a band, so **the round is held
off `main`** on its branch.

## The ask

Which of these?

1. **Take it as built** — widen `bug1815476.pdf`'s `frame_kinstructions` band to hold the atomic copy, the
   price of A2486's choice.
2. **Keep the plain copy** — A2486's change is not taken; ADR 8213 records why.
3. **Win the instructions back first** — the copy already loads a 64-bit word at a time (std defines no wider
   atomic load of read-only memory), so a round tries to win the 1.4 M instructions back elsewhere on the
   first frame's path — fewer bytes copied out of the ring — and the band stays as it is.
