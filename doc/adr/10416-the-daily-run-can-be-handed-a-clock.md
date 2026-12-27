# 10416 — The daily run can be handed a clock

Status: accepted. Session 3373. Extends ADR 9611.

`tools/daily-clocks.sh` waits for what its own builds left busy. The test of that let a build be busy for one second and gave
the run four. On a loaded machine four seconds pass before the script has looked twice, so the test was red for the load.

`DAILY_CLOCKS_CLOCK` names a program the drain asks the time of and waits through. The test hands it one that moves only when it
is waited on, so what is judged is how long the run waits and not how fast the machine is. It also shows the other side: a run
given less time than the build takes stops. Without the variable the script reads `date` and calls `sleep`.
