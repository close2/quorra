# Q2949 — May two counted limits go down, now that a font's data is read once?

Source: round 3471, ADR 11157; finding 3407-N01.
Status: **open** — answered when `A2949-may-two-counted-limits-go-down-with-a-font-read-once.md` exists beside this file.
The change goes on without it; the launch gate fails on these two rows until it is answered.

## The situation

The gate counts instructions, not time, and holds each figure to a band of about one per cent to either side. A figure below its band fails too,
so that a gain is written down and cannot be lost again unseen. A part of each font used to be read again for every letter drawn, and is now read
once. Of the six documents counted, two start more cheaply than their band allows. All are thousands of instructions.

| what is counted | band today | read now | proposed band |
|---|---|---|---|
| start, `PDF20_AN001-BPC`, first frame | 9764 .. 9962 | 9451 | 9356 .. 9546 |
| start, `xfa_filled_imm1344e`, first frame | 3131 .. 3195 | 3031 | 3000 .. 3062 |

Nothing became dearer in the start. The page turn was not counted by this round; a row there can fall under its band for the same reason.

## The question

**May these two bands go down** to the proposed ones, and any page-turn row that this same change alone takes below its band? Recommended: yes.
