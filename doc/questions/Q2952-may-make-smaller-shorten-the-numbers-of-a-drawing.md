# Q2952 — May *Make Smaller* shorten the numbers of a drawing?

Source: round 3468, ADR 11056 (*Make Smaller*), 2026-12-28.
Status: **open** — answered when `A2952-may-make-smaller-shorten-the-numbers-of-a-drawing.md` exists beside this file.
Nothing waits for it before the round that builds the second of the three choices; everything else of *Make Smaller* is built without it.

## The situation

A drawing in a PDF is a long list of points. Some programs write each point with far more digits than any screen or printer can show, for example `104.38271604`.
Written as `104.38`, the list becomes shorter and the drawing looks the same: no point moves by more than 0.005 of a point, which is less than two thousandths of a millimetre.

Your answer A2948 allows a page to be drawn as a picture where a person chooses it. It does not speak of this step. It changes the producer's own drawing, very slightly, so it is asked and not assumed.

## The question

May *Make Smaller* write the points of a drawing with fewer digits, no point moved by more than 0.005 of a point?

| | answer | what follows |
|---|---|---|
| **a** (recommended) | Yes, in the choices *Good for the screen and the office printer* and *As small as can be read*; never in *Lose nothing*; the window says it | More pages become small enough without being drawn as pictures, and their lines stay sharp when enlarged |
| b | No | Such a page stays large, or is drawn as a picture if the person ticks that |

**Quick answer:** *"Q2952 a"*.
