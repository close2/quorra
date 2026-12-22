# 9805 — The daily clock run walks on the processors no other account reaches

Status: accepted. Session 3232. Builds the owner's `doc/questions/A2684` ("you have already reserved
cores"). Amends ADRs 9366 and 9415. Code: `tools/daily-clocks.sh`,
`tools/conformance/test-support/own_processors.rs`, and the load each of `launch_path` and `turn_path` reads.

## Context

ADR 9366 gets an idle machine by draining this project's lanes, and that rested on the processors
being this project's alone. Another account builds on the machine. On 2026-12-22 the drained run
waited thirty minutes on that account's processes and on a load of 35 to 60, and measured nothing.
The accounts' cpusets overlap without being equal: read that day from
`/sys/fs/cgroup/user.slice/user-<uid>.slice/cpuset.cpus.effective`, this account may run on 0-31 and the other on
16-47, so 0-15 are out of the other's reach. The split had changed once already that day.

## Decision

1. **The processors are worked out, never written down.** They are the ones this process may run on
   less every processor another `user-<uid>.slice` reaches, read again at each `quiet`. The walk is
   started on them with `taskset`, which its children inherit.
2. **`quiet` judges those processors.** It waits on this account's builds and walks wherever they run,
   because one started elsewhere may be moved onto the walk's processors, and on how many of the
   processors were busy over ten seconds of `/proc/stat`. Another account's processes are counted in one
   line and not waited on. The one-minute load is not read: it is the whole machine's.
3. **The ceiling is a quarter of those processors' physical cores**, at least one. That is a choice. A
   load average over the core count means tasks are queueing; a count of busy processors can never
   pass the core count, so the old ceiling carried over would decline nothing. At a quarter, three
   processors in four are free for a walk's child, and a build of ours at any width a round uses is over it.
4. **The walks are handed both** (`PDFVIEWER_CLOCK_PROCESSORS`, `PDFVIEWER_CLOCK_BUSY_CEILING`) and
   judge a figure by the same reading over a quarter of a second, taken before and after each child and
   never while one runs. They derive neither, so a walk cannot decline what the script allowed.
   A walk running outside the processors named ignores them and reads the whole machine's load. The
   pinning to the fastest class of core chooses among the processors the walk may run on.
5. **Without such processors nothing changes.** Where the other cpusets cover this account's, or one
   cannot be read, or there is no `taskset` or no `user.slice`, the script does what ADR 9415 says and
   prints why.

## What stays shared, and what is not known

- **The last-level cache, the memory, the disk and the graphics device are the whole machine's.** A
  neighbour can slow a walk through any of them with every processor of ours idle. The walks'
  calibration and disk probes and the device's busy share are the guards on those, and the day's
  record says on which processors it walked and what was shared.
- An account is a user slice. A system service may run anywhere; it shows in how busy the processors
  are, not in the list of processes waited on.
- **No band is moved.** The bands were taken on the whole of this account's processors, and a pool
  sized by `available_parallelism` is half as wide on sixteen. Whether they hold there is what the first
  run on `main` says; if a row reads outside with nothing merged to explain it, the question is the
  owner's.

## Tests

`conformance --test daily_clocks`: two accounts with a machine-wide load of forty, drained; the same with
this account's build, and with nine of the sixteen busy, both waited on; the other account covering
every processor, or its cpuset unread, judged as a whole machine with the reason printed; and both
harnesses reading the variables the script sets. `own_processors.rs` holds the reading itself.
