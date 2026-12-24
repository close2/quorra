# 9943 — The daily run says what it measured, and how much of it

Status: accepted. Session 3264. Review 3263 findings C01 to C06, and the first run (2026-12-24). Amends ADRs 9366, 9415, 9610, 9611.
No band moves. Code: `tools/daily-clocks.sh`, and the four harnesses' last lines.

## Decision

1. **A walk says how many clock rows it printed, behind the last of them**, and the record counts them. A walk that panicked after its
   first row left rows nobody could name, and the record said that every row had been judged. Such a walk is named as stopped halfway,
   and the next range starts where this one did. A figure that was not taken has a row, `not judged`, in each harness: an absent
   document, a failed child, a driver that wrote no shader where it was pointed.
2. **The commit recorded is the one the run began at.** The tree is asked again before and after each walk. If its head or a tracked
   file moved, the walking ends, because the next walk would build the new sources under the clock; the record says so, and the range
   stays open. A tree that moved during the builds is refused, with nothing taken.
3. **Builds run four jobs at a time under 12 GiB**, the ceiling a merge walks the same binaries in. They ran a job a processor under 8,
   and the same builds had been measured at 12 to 17.5. Four at a time, the release build of `launch_path`'s test read 7.63 GiB, the
   largest of the five.
4. **A walk waits 5400 seconds for the graphics device's lock**, or as long as the caller says. The other account holds it for ten
   minutes at a time, and the default gives up at ten. No clock runs meanwhile.
5. **A shell that was handed its text (`-c`) is not a walk.** The call that starts the run names `tools/wait.sh --start`, and the run
   waited for it while it waited for the run. What such a shell starts is a process of its own and is seen as one.
6. **The start of the range is resolved before the drain**, whether `--from` or the newest record names it.

## What the first run showed beside these

- A record said `not judged` and no reason, though the walk's log had one. The row now says it in a few words.
- `Well-Tagged-PDF-WTPDF-1.0.pdf`'s warm open stood below its band and was recorded as `inside`, which ADR 2667 rightly does not fail.
  It is recorded as `BELOW`, as `turn_path`'s are.
- The summary a walk ends with was cut at 600 characters, in the middle of the list of what was outside.
- **Left as it is**: four of the ISO document's rows were declined by their own child's calibration, once, on a drained machine. The
  gate takes a figure again for the machine's load and not for that. One such row a day keeps the range open for good, and changing
  what is sampled is a change to an instrument whose bands are the owner's.
