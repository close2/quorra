# 9610 — The next day's range starts where every clock row was judged

Status: accepted. Session 3189. Review 3185 finding K14. Amends ADR 9415 decision 4 and ADR 9782 decision 6. No band moves.
Code: `tools/daily-clocks.sh` (`record`, `default_from`).

## Context

A red clock row is bisected between the start of the day's range and `main`. The start was the commit the newest record
names, whatever that record judged. After a day that judged nothing, a merge of that day which slowed a page is red the
day after, and the printed range does not hold it: the bisect looks through merges that did not do it. A day on which one
walk judged nothing, or one row was printed as not judged, skips that much in the same way. Round 3229 gave such a day a
verdict of its own (ADR 9782) and left the start as it was.

## Decision

1. **A record states the next range's start itself**: `The next range starts at <commit>`. It is the day's own commit
   where every clock row was judged and every walk judged some, and otherwise the start the day had, so that what is open
   is carried over any number of days.
2. **`default_from` reads that line.** A record that has none, written before this decision, is taken to have left its own
   range open.
3. **A walk that printed no judged row leaves the day open whatever it exited with.** One that did not compile exits 101
   and prints nothing: the day is red, and its clocks were still not judged.

## What this costs

A row that a machine never judges keeps the range open for good, and the bisect then walks more merges than it has to: one
more build for each doubling. That is the cheap side to be wrong on. A start for each figure would be exact; it needs the
rows of every earlier record matched by name, and is worth building only if a row turns out to be unjudged for weeks. A
person who has looked passes `--from`, which the next record carries on.

## Test

`tools/conformance/tests/daily_clocks.rs`, `a_day_that_left_a_row_unjudged_does_not_move_the_start_of_the_next_range`: records
of three days over two commits, for a walk that judged nothing, one unjudged row in a walk that judged another, and a walk that
did not compile.
