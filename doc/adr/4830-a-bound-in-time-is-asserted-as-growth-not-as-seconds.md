# 4830 — A shape bounded in time is asserted as growth, not as seconds

Session 2578. Status: **accepted**. ADRs 4325, 4455 to 4462; review 2498's R08; review 2496's B11.

**Amended by ADR 7477 (session 2909): the growth is now counted, as comparisons of a key `popup::thread` is generic in, and no longer timed.**

## Context

`pdf-model`'s `hostile_host_reads` asserted that `pdf_model::popup::popups` threads a page of 50 000
replies to one note in under three seconds of wall clock. It took 1.5 s on an idle machine and 3.6 s
while four lanes built beside it, so it failed under load, not because of the shape. A test whose
result depends on the machine's load is a defect. Raising the bound only moves the load at which it
fails.

## Decision

The test measures how the time grows, which is what the finding is about: P² for P replies against
linear. It times the call over 12 500 replies and over 50 000, in turn, three times each, on a
freshly built file each time, and keeps the quickest of each. It asserts that four times the replies
take under eight times the time. Linear reads give about four. P² reads give about sixteen, or
nearer twelve from the times the scan took, because the windows' objects are parsed on first use either way. Eight is the
geometric middle, a factor of two from each answer.

- Load that lasts through both sizes slows both alike and leaves the ratio where it was.
- Load that comes and goes is what the quickest of three leaves out.
- The child's processor bound stays as the hostile-shape harness's guard against a run that never
  ends. It is sixty seconds because the body now builds six files.

Counting the lookups would be immune to load entirely. But `popup` has no counter, and adding one
to library code for a test's sake is the larger change. The ratio needs nothing new from the library.

## Consequences

- The test fails if the threading goes back to a scan, whatever the machine is doing.
- A constant slowdown that keeps the read linear no longer fails it. That was never the finding, and
  the frame gates measure it.
