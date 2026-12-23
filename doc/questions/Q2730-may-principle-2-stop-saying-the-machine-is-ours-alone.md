# Q2730 — May `CLAUDE.md` principle 2 stop saying the machine is this project's alone?

Source: round 3229, 2026-12-22; ADRs 9366, 9805.
Status: **open** — answered when `A2730-may-principle-2-stop-saying-the-machine-is-ours-alone.md` exists beside this file. No merge
waits for it: `tools/daily-clocks.sh` already does what the proposed sentence says.

## The situation

Principle 2 says of the daily clock run:

> The machine is this project's alone, so no hour is quiet by itself: once a day the orchestrator makes one, letting the running
> rounds finish without launching new ones, runs the clock rows on `main` on the idle machine, then relaunches the lanes.

On 2026-12-22 you said of the processor cores that "some are shared now". Draining our own lanes therefore no longer makes the
machine idle: that day's run waited thirty minutes on the other account's work and measured nothing. Since ADR 9805 the clock
rows run on the processors no other account can use, worked out afresh each time. The last-level cache, the memory and the disk
stay shared, and the day's record says so.

`CLAUDE.md` is yours, so the round left it as it is.

## The question

1. **Replace that one sentence** with:

   > Another account shares some of the machine's processors, and no hour is quiet by itself: once a day the orchestrator makes one,
   > letting the running rounds finish without launching new ones, runs the clock rows on `main` on the processors no other account
   > reaches (ADR 9805), then relaunches the lanes.

   The rest of the paragraph stays, your date of 2026-12-21 and ADR 9366 included. No gate and no band changes.
2. **Leave it.** If the sharing is temporary, the sentence becomes true again when it ends, and until then the principle and the
   script disagree.

Recommended: 1. The new sentence stays right if the split changes, because it names no processor and no count.
