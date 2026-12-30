# 11306 — A validator that stands still is ended, and a file without a verdict fails the walk

Status: accepted, 2026-12-29. Code: `crates/pdf-transform/tests/pdf_ua_claim/verapdf.rs`, which `pdf-archive-convert`'s walk includes too.

## The question

The walk over the PDF/UA samples asks veraPDF about two hundred files at a time. Its JVMs have stood still over files they read in seconds the next time, and the walk then waited for ever. How long may one
process take, and what is a file it said nothing of?

## Decision

1. **A quarter of an hour for a process.** Two hundred files take half a minute to two minutes here; the rest is room for a machine that is busy with other work.
2. **The process ends with everything it started.** veraPDF is a script that starts a JVM that starts more. They are given a group of their own, and the group is ended.
3. **Once more, then failure by name.** What stands still once by chance is answered at the second try. What stands still twice fails the walk with the files it was asked about.
4. **A file without a verdict fails the walk.** The walk prints how many inputs and outputs had none, for each part of the standard. All 526 samples have one for both parts, so the number allowed is
   none and no list of exceptions is kept. Before, such an input was judged by this program's own check alone, and nobody was told.

## Not chosen

*Asking the files of a chunk one by one after the second failure*, to name the one that stands still: a start costs seconds, and a file that does it is found from the list by hand. *A bound for each
file, times their number*: a chunk's time is mostly the JVM's start and the machine's load.
