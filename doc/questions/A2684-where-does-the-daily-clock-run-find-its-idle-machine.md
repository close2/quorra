Status: complete
Given: 2026-12-22, in conversation — transcribed by the round
Owes: verify the host's existing core reservation for this project's account, update `tools/daily-clocks.sh` and the perf walks' quiet/load check so another account's processes on other cores and whole-machine `/proc/loadavg` do not block the drained daily clock run, and re-baseline clock bands on the reserved cores if needed (orchestrator / perf round)

> Q2684: you have already reserved cores

Reading: the owner notes that reserved cores are already allocated to this project on the host (matching option 2's premise at the machine level). The reason `tools/daily-clocks.sh` saw load 35–60 and ended `NOT QUIET` is that its `quiet` check inspects the whole machine's process table and system-wide `/proc/loadavg` rather than scoping to this account's processes and reserved cpuset. The orchestrator / perf round should confirm the cpuset configuration on the agent host, scope the quiet/load check to the reserved cores (and this account's processes), and re-measure any affected clock bands if needed.
