# 9782 — Every clock gate is the day's, and a merge says it judged none

Status: accepted. Session 3229. Review 3213 findings E01, E02 and E07, and a defect found while
answering them. Amends ADRs 9366, 9415 and 9805. No band moves. Code: `tools/daily-clocks.sh`,
`tools/batch.sh`, `crates/viewer-host/tests/toolkit_launch/`, `crates/viewer-ui/tests/window_stages.rs`,
`tools/conformance/test-support/machine_bands.rs`.

## Context

ADR 9366 moved clock rows to one run a day because a merge runs beside building lanes. It named two
walks, `launch_path` and `turn_path`. Two more gates hold nothing but clocks: the toolkit windows'
launch (`doc/checks/toolkit-launch.toml`) and `quorra`'s own window stages
(`doc/checks/window-stages.toml`). They stayed in the merge, where a load over the ceiling made them
print every figure as not judged, add no failure and return success. The merge recorded exit 0. So
how long a window takes to open was held by no run that was sure to judge it, and nothing said so.

The same two gates counted every core `/sys` lists as their ceiling. ADR 3959 had found that count
wrong on a machine whose account may run on fewer, and corrected it for the other two walks only.

**The day's run could not have judged anything either.** ADR 9805 starts each walk under `taskset`. A
machine's bands are found by a fingerprint that includes how many processors the process may run on,
read from its affinity mask. The bands of this machine are filed under 32. `turn_path` started as the
script starts it, on processors 0 to 15, reads `processors=16` and fails after eight seconds with "no
clock bands for this machine", before it opens a page.

## Decision

1. **The day's run walks every gate `tools/bands.sh` retakes the bands of**: `launch_path`,
   `turn_path`, Qt's and GTK's window launches, and `window_stages`. The last three have no counted
   half, so no variable asks for their clocks.
2. **A merge does not run the three windows' launches**, except under `--clocks`. Its log has a line
   saying that it judged no clock row and which run does, and its last line says so again.
3. **A window run that judged nothing fails as `NOT JUDGED`** (ADR 3958), whether for the load or
   because no figure has a band on the machine. A figure that was not printed at all is a failure
   under any load. Load and ceiling are read as the other two walks read them.
4. **A day on which one walk judged nothing is not green.** Its record says `PARTLY JUDGED`, names the
   walk, and the script ends in 3, as it does where none judged. A walk that failed otherwise, or a
   row outside its band, is still red.
5. **The script states the account's processor count to the walk**
   (`PDFVIEWER_CLOCK_MACHINE_PROCESSORS`), read before `taskset`, and the fingerprint uses it. The
   machine is the same one; the mask is a fact about the hour.
6. **The newest record is found by name without its extension, compared by bytes.** A second record
   of a day carries its time after the date, and sorted below the first by the extension's full stop.

## What this costs

The day's run is longer by three walks and two test builds. A window's launch that a merge slowed
is seen the same day rather than at the merge, which is what ADR 9366 already accepted for the other
clock rows; before this it might not have been seen at all.

The bands were taken with every processor of the account available. A walk on half of them has
fewer threads to rasterise with, and whether its clocks stay inside those bands is not known until
the first run. If they do not, that is a question about where bands are taken, and is not to be
answered by widening one.

The figures that are no clock were measured both ways. `turn_path`'s twelve command counts are the
same number on 16 processors and on 32. Of `launch_path`'s forty-nine banded figures, forty-eight are
inside on 16, and every instruction count, read and heap figure is within the spread of two runs on
one mask. **One leaves its band: `bug1815476.pdf`'s `peak_anon_mib`**, whose floor is 22.0. It read
21.04, 21.56, 21.88 and 22.05 on 16 processors, and 22.20 and 22.79 on 32. So a day's run on 16 can be
red for that row with no change to the program. The band is the owner's, and this record does not move it.

## Tests

`tools/conformance/tests/daily_clocks.rs` runs `--dry-run` over a planted repository, account and
process table: it holds the plan to the gates of `tools/bands.sh`, the stated count to the planted 32
beside a mask of 16, and the range to a day's second record. It records a day with one unjudged walk.
`tools/conformance/tests/batch.rs` holds the windows' lines to the `--clocks` branch and the sentence to
the other. `launch_machine.rs` holds the verdict of a run over the ceiling, and its ceiling to the
processors this process may run on; `machine_bands.rs` holds the count.
