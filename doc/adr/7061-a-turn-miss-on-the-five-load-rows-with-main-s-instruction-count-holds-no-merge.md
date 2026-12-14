# 7061 — A turn miss on the five load rows, with `main`'s instruction count, holds no merge

> **Amended by ADR 7397**: `issue14415.pdf` p1's turn and seventh join the list, and a figure below its band holds nothing.

Session 2857. Status: **accepted**. The owner's rule of 2026-12-12: a `turn_path` miss on Type 3 tiling's three
rows, ISO page 101's step, `issue19802`'s step and Plans does not hold a merge when the gate's child executes the
instructions `main`'s does; a miss on any other row still holds. Data:
`doc/checks/machines/epyc-7301-32-rx580-vulkan/turn-path.toml`. Evidence: ADRs 6766, 6837, 6909, 7013 and round 2857's own pairs.

## What the five rows have in common

Each of the readings below ended the same way: the tree's work was equal to `main`'s and the figure followed
the one-minute load. ADR 6766 read Type 3's user instructions at 1091.4 to 1093.6 thousand million on both trees, with walls
of 2648 to 4059 ms by load. ADR 6837 read ISO p101 and `issue19802` under the base beside it in every pair. ADR 6909 read the
Type 3 page at +0.03 % and Plans at 198.3 ms on `main` against 197.7. ADR 7013 read Plans symbol by symbol, within 1 %, and
`main`'s own gate logs at 120 to 404 ms against a band of 105.6 .. 216.3. Each of them held a merge until it was made.

Round 2857 read it once more on `main` `c77eaffe7` and the held branch, which differ in `viewer-ui` only: the gate's own
child (`turn_probe`, five rounds), the arms alternating with the order flipped every pair, each child under
`perf stat -e instructions:u` and the walk lock, the load beside it. User instructions, thousand millions:

| row | children an arm | `main` least / median / greatest | branch least / median / greatest | loads |
|---|---|---|---|---|
| ISO p101 | 12 | 9.505 / 10.595 / 12.376 | 9.624 / 10.821 / 11.978 | 30 to 46 |
| `issue19802` p1 | 6 | 8.358 / 8.494 / 9.966 | 8.138 / 8.517 / 9.398 | 42 to 126 |
| Plans p1 | 6 | 32.349 / 32.519 / 33.111 | 31.832 / 32.323 / 33.534 | 80 to 113 |
| Type 3 tiling p1 | 2 | 1091.524 / 1091.767 / 1092.010 | 1091.620 / 1091.947 / 1092.274 | 46 to 127 |

The figures the child prints that no clock touches were equal in every child of both arms: `commands` 3007, 1032, 70 and
12 224, and `step_bytes` 7 969 904, 2 623 728, 13 534 128 and 1 221 643, with `step_uploads` 0.

## The decision

1. **The rule.** A `turn_path` run whose outside figures are all on these rows — Type 3 tiling
   (`ContentStreamNoCycleType3insideType3.pdf` p1) turn, seventh and step; ISO 32000-2 p101 **step**; `issue19802.pdf` p1
   **step**; `22060_A1_01_Plans.pdf` p1 turn, seventh and step — read at a one-minute load over ten, does not hold a merge,
   provided the record gives the counts below. A miss on any other figure holds, **including those pages' other figures**
   (p101's turn and seventh, `issue19802`'s turn and seventh), and so does any miss at a load under ten: a quiet machine
   has no load to blame. `launch_path` is not covered.
2. **The counts.** The gate's child for that row, from `main`'s binary built in its own target directory and from the
   branch's, alternating, under `perf stat -e instructions:u`: at least six children an arm for ISO p101, `issue19802` and
   Plans, two for Type 3 (a child there is a minute or more). The row is released when the branch's least **and** its
   median are each within 3 % of `main`'s, or, for Type 3, when every branch child is within 0.5 % of `main`'s mean; and
   `commands`, `step_bytes` and `step_uploads` are equal. A count above the tolerance holds the merge and is read by symbol (callgrind or
   `perf record`) before anything else. A machine that refuses `perf stat` holds it too.
3. **The tolerance, and why.** One tree's own children spread by 30 % on the short rows (ISO p101: 9.505 to 12.376 on
   `main`), because a child that waits on the device spins and the waits grow with the load; Type 3 spreads by 0.03 to 0.2 %,
   because it waits for nothing. Medians of six to twelve children of two trees with identical sources differed by 0.3 to
   2.1 % here, and least counts by 1.3 to 2.6 % either way. So 3 % is the width the noise needs. It is far inside what a
   miss needs: a band is the least × 0.85 to the greatest × 1.20 (ADR 1969), so a change that moves a figure out of it is
   many times 3 % of the child's work, and work the counts cannot see (a device pass, a transfer) shows in the equal
   `step_bytes` and `commands` or is a regression the counts' rule leaves held.
4. **The record's words.** It names each row and figure, its band and reading, the load, both arms' counts and this rule's
   number. No band moves from such a record (ADR 6766 allows a retake only at a load under ten).
5. **What stays.** The habit that a miss is a regression until a reading against `main` says otherwise holds for every
   other row, for every figure of these pages not named above, and for `launch_path`.

## The gate's own run found two rows the rule does not name

Round 2857's `turn_path` run, on the final source at loads 15 to 20, read eight figures outside: Type 3 tiling's three (on the
list), `issue12841_reduced`'s three (turn 70.19, seventh 70.18 and step 4.40 ms, each **below** its band, which holds a busier
machine's readings and is retaken only at a load under ten) and `issue14415.pdf` p1's turn 43.42 and seventh 44.08 ms, above
26.1 .. 41.0 and 24.6 .. 37.9. Neither of those two pages is on this rule's list, so by this rule the run still holds.
The gate's child for `issue14415` read, in six children an arm with the order flipped each pair, under the walk lock at loads 170
to 222 (other rounds' builds): user instructions 18.776 / 18.934 / 20.029 thousand million on `main` and 18.385 / 19.049 / 19.541
on the branch, least ratio 0.979 and median ratio 1.006, `commands` 959 and `step_bytes` 1 767 084 in all twelve. The counts are
equal inside this rule's 3 %. `doc/questions/Q2358` asks whether the list is extended; until the owner answers, this
rule is not.

## Consequences

- ADRs 6766, 6909 and 7013 are the records of the readings this rule generalises; their own consequences are not rewritten.
- `doc/HANDOVER.md`, `doc/todo/02-every-round.md`, `doc/verify.md` and habit 197 point here.
