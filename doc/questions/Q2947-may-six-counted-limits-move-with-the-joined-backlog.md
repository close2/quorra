# Q2947 — May six counted limits move when the joined backlog lands?

Source: the joined backlog (branch `join`, 2026-12-28), its first counted runs; rounds 3427 and 3407 to 3456.
Status: **open** — answered when `A2947-may-six-counted-limits-move-with-the-joined-backlog.md` exists beside this file.
The backlog's other test runs go on without it; the landing waits for it.

## The situation

The gates count instructions, not time, and hold each figure to a band of about one per cent to either side. A figure below its band fails too,
so that a gain is written down and cannot be lost again unseen. On the joined tree 48 of the start's figures were read and two are outside, both
cheaper. Of the page turn's, four are outside: two cheaper, two dearer. All are thousands of instructions.

| what is counted | band today | read now | proposed band |
|---|---|---|---|
| start, `xfa_filled_imm1344e`, first frame | 3194 .. 3260 | 3163 | 3131 .. 3195 |
| start, `opt_demo`, first frame | 2860 .. 2918 | 2845 | 2817 .. 2874 |
| turn, ISO 32000-2 page 101 | 18784 .. 19167 | 18621 | 18435 .. 18807 |
| turn, `issue19802` page 1 | 4826 .. 4925 | 4694 | 4647 .. 4742 |
| turn, `bug1743245` page 1 | 54516 .. 55618 | 55676 | 55119 .. 56233 |
| finding page 4000 of a flat page tree | 15.41 .. 15.84 | 16.06 | 15.84 .. 16.28 |

The gains come mostly from round 3427, which loads a font once for a page. The two costs:

- `bug1743245` is 0.1 % over its top. The page shows no text; round 3427 reads the difference as the compiler laying out the operator loop
  otherwise, and changed nothing the page asks for.
- Finding page 4000 is 0.2 thousand instructions, 1.4 %, over its top. The likely cause, read from the change and not measured, is that a page now
  also reads its bleed, trim and art boxes when it is found.

## The questions

1. **May the four bands that are too high go down** to the proposed ones? Recommended: yes.
2. **May the two others go up** to the proposed ones? Recommended: yes. Otherwise a round looks for the two costs first, and the backlog waits
   for it.
