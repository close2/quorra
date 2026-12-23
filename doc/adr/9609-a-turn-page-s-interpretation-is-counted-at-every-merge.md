# 9609 — A turn page's interpretation is counted at every merge

Status: accepted. Session 3189. Review 3185 finding K13. Amends ADRs 9366 and 9415. No existing band moves. Code:
`crates/render-raster/tests/turn_path.rs` (`count_the_turns`), `crates/render-raster/tests/support/frame_cost.rs` (`arrive`),
`tools/conformance/test-support/callgrind.rs`, `doc/checks/turn-path.toml` (`interpret_kinstructions`).

## Context

ADR 9366 took the clock rows out of the merge because the counted rows stay there: an instruction count does not move
with the machine's load. `launch_path` has such rows. `turn_path`'s only counted figure was how many commands the page's list
holds, so a change that made the same list ten times dearer passed every merge until a day's clock run, and those runs
have had no idle machine (Q2684).

## Decision

1. **Every row of `turn-path.toml` states `interpret_kinstructions`**, the thousands of instructions the interpretation of its
   page executes in this program's own object (ADR 2666), and the merge's run holds it. Out of either end fails, as
   `launch_path`'s counts do.
2. **The figure is a difference of two children under callgrind**: one opens the document, interprets the page before, and
   interprets the page; the other stops before the page. What is left is the turn's interpretation on every thread.
3. **The environment is the launch gate's**: cleared, with rayon's pool at one thread (ADRs 0917, 2944).
4. **Both halves count.** A run with clocks takes the counts first, as `launch_path` does.
5. **Without `valgrind` the run ends `NOT JUDGED`** (ADR 8102), after every failure it did find.
6. **One reader of callgrind's profile**, `callgrind.rs`, for the two gates; it was `launch_path`'s.

## Why a difference

callgrind can collect inside one function (`--toggle-collect`), which is how the script stage is counted (ADR 3934), in one
child instead of two. It collects on the thread that entered the function and on no other, and an interpretation gives work
to rayon's pool, which has a thread of its own even at one. Read on the same binary, in millions:

| page | collected in the function | the whole child |
|---|---|---|
| `issue13931.pdf` | 34.5 | 127.7 |
| `22060_A1_01_Plans.pdf` | 415.0 | 512.4 |
| `bug1721218_reduced.pdf` | 778.6 | 2127.7 |

The open is a few millions of the last column at most. A figure that leaves out three quarters of a page's work is worse than
none, because it reads as if it held the page. The whole child alone was the other choice. It counts the page before too: 1272 million
of the shared-resources row's, where the turn itself is under a tenth of a million.

## What stays uncounted

- **The sandbox's worker.** It decodes `DCTDecode`, `JPXDecode`, `JBIG2Decode` and `CCITTFaxDecode` images as a program of its own,
  which callgrind does not follow, and confined it does not run under valgrind (ADR 3934). `issue12841_reduced.pdf`'s photograph is
  the row this leaves most of.
- **Everything after the list**: the scene walk, raster's encode, the upload, the device's passes, the present. They need a
  device, and a child under callgrind has none. The turn, seventh and step clocks hold them, once a day.


## The first bands

Five runs of the gate on 2026-12-23, at loads of 100 to 185, all inside one hold of the walk's lock. The spread of eleven rows
is 0.13 % at most (`issue12841_reduced.pdf`, 4683.8 to 4689.9) and under 0.02 % on the other ten, so each takes
`launch-path.toml`'s rule for a count: the observed range widened by one per cent on each side, rounded outwards.

**The shared-resources row is widened by a tenth**: 82.9 to 88.6. It is the remainder of two children of 1272 million each, so a
scatter of three parts in a million is 6 % of it. One per cent would fail on noise. A tenth still fails a
turn that costs a fifth more, and what the row is for, a lost memo (ADR 3999), is a change of hundreds of millions.

A band of one per cent on a row of 2127 million lets 21 million pass. That is the rule's price, and the same as on the launch rows.

## What it costs a merge

Two children a row, eight at once. Of processor time, 2 min 45 s to 2 min 54 s a run. Of wall time, 1 min 37 s to 2 min 51 s in
four runs and 6 min 23 s in the first, at a load of 185 on 32 processors; the longest child, `bug1721218_reduced.pdf`'s,
sets the floor. Two gate runs later the same day took 61 s and 59 s, on the bands and inside all of them. Fewer rows would be cheaper and would leave the rows without a count open to what K13 named.

## Tests

- `a_dearer_interpretation_is_named_and_an_unmoved_one_is_not`, `a_count_that_was_not_taken_is_not_a_pass`,
  `every_row_is_banded` (a row without the key fails).
- The proof the finding asks for: a second interpretation of the page, planted inside `frame_cost::read`'s timed closure, turned
  the merge's gate red (exit 101) on eleven rows of twelve, with every `commands` still inside. `personwithdog.pdf` read
  40756 against 20377 .. 20789, `bug1743245.pdf` 110103 against 54516 .. 55618, the shared-resources turn 171.9 against 74 .. 98.
- **`images.pdf` stayed inside**, 416594 against 412062 .. 420393: its cost is its images' decode, and a second interpretation
  finds them in the document's memo. The row holds the decode and does not see the page read twice.
