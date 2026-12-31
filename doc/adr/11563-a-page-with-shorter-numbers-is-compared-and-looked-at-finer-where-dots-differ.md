# 11563 — A page with shorter numbers is compared, and looked at finer where dots differ

Status: accepted and built. Session 3536. How ADR 11561's output is checked and said, and where it stands among the other losses.
Clauses: ISO 32000-2 §10.7.4.

## Context

ADR 11561's bound follows from the matrices. The page is compared all the same, as ADR 11141 point 4 does: a proof is about the reading of the file, and a mistake in that reading would pass it.

At 200 dots an inch 0.005 of a point is a seventieth of a dot. Yet on 10 of 26 pages between 1 and 137 dots differed by more than 16 of 255. On three of them a second reader, written apart from this program
(`pikepdf` and thirty lines), found every point within 0.0043 and every other operator as before. The cause is ours: the processor's rasteriser looks at a few heights within a dot, so a shape thinner than
their distance is there or not there by a hair's breadth.

## Decision

1. **Compared at 200 dots an inch**, one dot off by more than 16 of 255 being one too many, as in ADR 11141.
2. **Where dots differ, both pages are drawn four times finer on each side**, or twice where that would be too large, and each dot is the mean of its finer ones. The rule for a dot is the same. This is nearer to the area
   covered, and no softer: what differs in it is a real difference of the page.
3. **A page that still differs keeps its numbers and is named**, with how many dots. So does one this reader cannot draw whole. A stream that several pages share is dropped with one of them, and the others are looked at again.
4. **A page that would save under 256 bytes** is not drawn and not named.
5. **What is said**: how many numbers of how many have fewer digits, what that saved, the bound, the pages kept and why; also as JSON. `--what` says what it would give.
6. **The order.** Numbers are shortened first; whether a page is heavy with paint (ADR 11141) is weighed on what is then left. `--at-most` tries it as the first loss, before any picture loses a dot, and keeps it in the later tries.

## Measured

The 26 heavy pages of session 3474, each a file of its own, in MB:

| page | before | packed again | numbers shortened | less |
|---|---|---|---|---|
| 2637428, 7 | 8.37 | 8.35 | 7.08 | 15 % |
| 1899748, 14 | 2.12 | 2.09 | 1.67 | 20 % |
| 2637075, 14 | 1.17 | 1.16 | 0.77 | 33 % |
| 2550014, 3 | 1.54 | 1.53 | 1.20 | 22 % |
| 1899917, 2 | 1.49 | 1.47 | 1.15 | 22 % |
| 1899253, 3 | 3.08 | 3.07 | 2.81 | 8 % |
| 2637783, 4 | 1.00 | 0.99 | 0.78 | 22 % |
| 2637792, 12 | 2.28 | 2.28 | 2.10 | 8 % |
| 1899077, 6 | 1.83 | 0.57 | 0.40 | 29 % |
| 0792370, 11 | 1.29 | 1.30 | 1.17 | 10 % |
| 2637987, 175 | 1.59 | 1.41 | 1.29 | 9 % |
| 1899134, 2 | 0.80 | 0.78 | 0.68 | 13 % |
| 2637967, 1 | 2.82 | 2.53 | 2.43 | 4 % |
| 0792052, 1 | 0.85 | 0.60 | 0.53 | 13 % |
| 0792842, 1 | 1.11 | 1.09 | 1.07 | 2 % |
| 0792585, 1 | 1.42 | 1.38 | 1.38 | 0 % |
| 2637352, 7 | 3.23 | 2.59 | 2.59 | 0 % |
| **these 17** | 36.0 | 33.2 | 29.1 | 12 % |
| all 26 | 79.6 | 74.2 | 70.1 | 6 % |
On the 17 the second reader's check was made of seven: the furthest point moved by 0.00495, and no other operator changed. Of the rest, seven differ by 2 to 137 dots, one holds a picture past our limit, and
one had nothing to shorten. ADR 11056's crude script had promised 16 % over 25 pages; it rounded to one count of digits, clips and all, and compared nothing.

## What it costs

- Between 1 and 48 s a page, 146 for the largest (13 MB): nearly all is drawing it finer.
- Two dots keep a page of 7 MB as it was. Taking back only the paths beneath those dots would save it, and is not built.
- Asked for again on its own output, it can move points once more, by 0.005 from where they then stand. Few move, since most numbers have no digit left to lose.
