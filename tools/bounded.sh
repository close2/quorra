#!/usr/bin/env bash
#
# Run one corpus walk, census, sweep, fuzz run or survey shard under a memory bound, at idle
# priority, and say afterwards what it cost — or what stopped it.
#
# On 2026-09-01 a corpus campaign — eight survey shards over one directory, a census over five
# batches, gates and builds beside them — took the machine from 43 GB of anonymous memory to a
# 90 GB working set against 63 GB of RAM, into 47 GB of swap, and into a soft lockup that ended in
# a hard power-off. No process was under any limit and nothing on the owner's side was acting.
# The eight-hundred-and-sixty-sixth round measured whether that was a leak and it was not: one
# shard's peak is the same whether it walks 340 documents or 680, and a single-threaded walk is
# flat from the first document to the last. What it is instead is **concurrency**: a shard runs
# its documents through a rayon pool of one thread per core, so eight shards on a 24-core machine
# are 192 documents in flight, each with its bytes, its display list and its raster, and the
# figure grows with the documents in flight rather than with the documents walked. Eight shards
# of a slice that peaks at 12.9 GB each is the campaign that was observed. ADR 0798 has the
# measurements.
#
# So the bound here is the *walk's*, and a shard takes a share of it:
#
#   tools/bounded.sh [--lock [--clock | --long] [--round N]] [--build '<cargo build arguments>']… [--shards N] [--data GiB] [--tree GiB] [--tasks N] [--nice n] -- <command> [args…]
#   tools/bounded.sh --held
#
#   --shards N   this process is one of N run side by side (default 1). It gets nproc/N rayon
#                threads and (walk budget)/N of data, so the walk as a whole never exceeds the
#                budget or the machine's cores — eight shards of 24 threads each was the mistake.
#                A run under --lock gets four rayon threads instead, whatever N: the figure the
#                merge runs every gate at, and the one each lane's ceiling was measured at.
#   --data GiB   RLIMIT_DATA for the command and everything it spawns, overriding the share.
#                On Linux ≥ 4.7 this counts every private anonymous mapping, which is what the
#                allocator hands out; RLIMIT_AS would count the file mappings and thread stacks a
#                rasteriser has and refuse programs that are not using memory at all.
#   --tree GiB   a ceiling on the *sum* of resident memory over the command's whole process tree,
#                sampled once a second; the tree is killed if it is crossed. For a `cargo build`,
#                whose memory is spread over many `rustc` processes no single RLIMIT sees.
#   --tasks N    RLIMIT_NPROC for the command and everything it spawns (default and ceiling: the
#                agent's task budget below). The kernel counts it against every task of the user,
#                so it bounds the agent as a whole, not this command alone.
#   --task-budget  print the agent's task budget and exit: `tools/*.sh` ask for the figure here,
#                so it is written down once (`ulimit -u "$(tools/bounded.sh --task-budget)"`).
#   --nice n     the niceness (default 19: everything here runs behind the owner's desktop and
#                behind any round's gates).
#   --lock       take the heavy-walk lock ($HEAVY_WALK_LOCK) before the command starts, hold
#                it until the wrapper ends, and append one line to $HEAVY_WALK_LOG saying how
#                long the run queued for it, behind what, how long it held it, the tree's peak, the
#                run's kind and its lane (below) — a run stopped while it queued writes its line too,
#                with `lane=-`. Walks are granted in the order they asked. The lock has two lanes: a run whose `--tree` is 6
#                GiB or less takes either, any larger one the first, a `--clock` run both and a `--long` run
#                the second only. An
#                ancestor that holds the lock already — `flock <lock> tools/bounded.sh --lock …`, or
#                a `--lock` wrapper this command runs under — is found and used, never queued
#                behind. The command runs without the lanes' descriptors and with
#                `HEAVY_WALK_HELD_BY` naming the process that holds them for the command.
#   --clock      with --lock: this run's figure is a time — a gate with a band on a clock, an A/B
#                pair, a launch measured with its clocks — so it takes both lanes, the first and then
#                the second. While it waits for the first, no walk is granted the first and a small
#                walk is still granted the second; once it has the first, no walk is granted either
#                (ADR 1869). A run that holds a clock run anywhere
#                inside it declares this itself; a `--clock` run inside a hold of one lane is refused.
#   --long       with --lock: this run holds its lane for as long as it chooses — a fuzz campaign, a
#                seed census over the corpora — so it takes the second lane and only the second, and
#                waits for it rather than take the first while the first is free; the first stays
#                a walk's. Its `--tree` is the second lane's, 6 GiB, and is refused above that; a
#                `--long` run inside a hold of the first lane is refused (ADR 1756).
#   --held       exit 0 if the caller runs under a hold of the lock — it has a lane's descriptor
#                open, or `HEAVY_WALK_HELD_BY` names an ancestor that has — and 1 otherwise. What a
#                script that must run under the lock asks before it walks (`tools/batch.sh arms-held`).
#   --round N    the round's session number, written on that line so a round's lock time can be
#                read off the log (default `-`).
#   --build ARGS `cargo build ARGS` before the command, inside the same hold and the same bound, each
#                in the order given; a build that fails ends the run with its status and the
#                command is not started. ARGS are separate words (`--profile gates -p pdf-sandbox
#                --bins`). What a walk spawns and Cargo will not build for it — the sandbox worker of
#                the walk's profile above all — is rebuilt here rather than before the lock, because a
#                walk that queued behind the lock spawns whatever the tree was when the build ran,
#                and five siblings edit it meanwhile (trap 109). The line's `cmd=` is the command's,
#                so a gate keeps its name on the log (ADR 1710).
#   --self-test  run the sampler against synthetic process tables and against live trees — one
#                that fans out, one that crosses the ceiling, one whose sampler stalls, one that
#                forks past a task limit of its own, the lock's lanes, a build inside a hold, a long
#                run pinned to the second lane, the second lane granted while a clock run waits
#                for the first, walks granted in the order they asked, a wait
#                stopped before its grant, a clock run behind thirty waiting walks and a pipe that
#                reaches the command — and
#                exit 0 only if every case holds. `tools/conformance/tests/bounded.rs` runs it under
#                `cargo test -p conformance`, so the sequence's last line exercises the bound.
#
# The walk budget is 12 GiB a round, and the figure was 32 until 2026-09-02, when 32 turned out to
# be sized for a machine running one walk and this machine was running three rounds. The timeline,
# from the user slice's own accounting: at 09:03:14 the eight-hundred-and-seventy-fourth round
# launched `bounded.sh --data 32 -- safedocs survey --dir …/MOZILLA` in the background — the whole
# walk budget for one 24-thread process, no `--tree` — beside the owner's desktop, the Claude
# process, sccache and two other rounds' gates and builds; the slice's memory.peak reached
# 61.09 GB of 61.9; from 09:05 every shell call of that round and its neighbour's stalled; the
# survey was killed at 09:07:23; and at 09:08:04 the Claude process aborted (its own abort(), not
# oomd and not the kernel's OOM killer, whose oom_kill count is 0 in every cgroup). RLIMIT_DATA is
# **per process**, so `--data 32` bounded nothing the machine cared about: what mattered was the
# sum over every round, and no single limit sees that. So four rules, the owner's and binding on
# every round (`doc/environment.md`'s parallel-round agreements carry them too):
#
#   1. one corpus walk at a time across ALL rounds, not one per round;
#   2. `--data` never above 12 GiB for a round, except the docs step's own bound (ADR 2466, `tools/state.sh`);
#   3. every bounded run also carries `--tree` — 12 GiB for a walk, 8 for a build — and this
#      script defaults it to 12 where the caller gave none, so that a run without a tree ceiling
#      cannot be started by omission;
#   4. the sum of what a round has in flight stays under 16 GiB.
#
# This script enforces the half of that it can see: `--data` above 12 GiB is refused unless `--tree`
# is given as well, because a data limit above the round's share is exactly the invocation that
# needs the ceiling most. **One walk on the machine at a time** is the same agreement as
# `doc/todo/02` §2's "run nothing beside the sequence".
#
# What a limit does to the channel that reports it is `doc/traps/instruments-and-reports.md`'s
# trap 18, and this script is written against it. RLIMIT_DATA touches no descriptor, so a program
# that runs out of it says so on its own standard error — Rust's allocation failure is one line and
# an abort — and this script pipes that channel through `tee` rather than pointing it at a file,
# keeps a copy, and reads it back afterwards so that the *last* line printed names the bound and
# not the document. The tree ceiling is the wrapper's own kill, and the wrapper says so itself. The
# command's exit status is passed through unchanged; nothing here turns a refusal into a success.
#
# The tree ceiling is only as good as the sampler that measures it, and the sampler used to be
# able to stall. Until the eight-hundred-and-eightieth round it walked the process table with an
# inner loop over *every* process for *every* node of the tree — quadratic, 6 s a sample over a
# tree of 8 000 processes and 16 s over 16 000, measured on a synthetic table — with no guard
# against visiting a pid twice, and no bound at all on how long `ps` might take under exactly the
# memory pressure the ceiling exists to prevent; round 874 watched one such sample hang for
# minutes and killed it by pid. A bound that is not being measured is a bound that is not there.
# So now: one `ps` a second, read into per-parent child lists and walked once (linear in the
# table: the self-test's hundred-thousand-row case is about a hundred milliseconds), each pid
# counted once; the sample runs in the background against a deadline, and a sample that misses
# it is abandoned rather than waited for; and a run of missed samples — the wrapper *blind* for
# that long — kills the tree and says so, because that is the machine going down and the walk is
# the one thing on it this wrapper can stop. ADR 0807.
#
# **And no memory bound sees a process count.** On 2026-10-06 one tool forked a task per package
# and never waited: the agent's scope climbed about 3 400 tasks a minute to 52 259, and their
# stacks — 50 GB resident and 91 GB of swap — are what the system's OOM daemon killed the whole
# agent for, every round with it (trap 116). Each of those tasks was small, so neither RLIMIT_DATA
# nor the tree ceiling, which a stalled `ps` cannot sample anyway, was the bound that could act.
# RLIMIT_NPROC is: `fork` and `clone` fail with EAGAIN once the user holds that many tasks, at the
# call, with nothing to sample. ADR 1612.
#
# **And the lock's cost was nobody's number.** One heavy walk on the machine at a time is rule 1
# above, kept by `flock` on one file; three records put a round's queue for it at 350 to 3 900 s,
# each by hand, and the question whether the machine wants a second lock was declined for want of
# a count (doc/reviews/1401, section 3). So `--lock` takes the lock here and writes one line per run
# when the wrapper ends — `<asked> batch=<branch> round=<N> wait=<s> hold=<s> exit=<status>
# cmd=<command>`, the branch being the batch's (that of the tree this script is in) —
# and `tools/state.sh gates-cost` prints the last batch's lines and each round's sum. ADR 1646.
# `wait=` and `hold=` are wall clocks, so where the machine was suspended during either the line
# says how long, `slept_queued=<s>` and `slept=<s>` before `cmd=`, and `gates-cost` takes it off
# (trap 164, ADR 1903).
#
# **The descriptor stays with the wrapper and is not handed to the command.** Handed down, as
# `flock <lock> <command>` leaves it, the lock was held by anything the walk started for as long as
# that thing lived, and a build inside the lock starts `sccache`'s server, which outlives the build
# by design: on 2026-10-07 one held the machine's lock for about eighteen minutes after the walk
# that started it had ended, while two rounds queued (ADR 1659 section 4, trap 131).
# So the command and the `tee` beside it run with the descriptor closed, and the subshell that
# waits for them keeps it: the lock is held exactly while the command runs, and still while it
# runs after the wrapper above it was killed. What a script under the lock reads instead of the
# descriptor is `HEAVY_WALK_HELD_BY`, that subshell's pid, which `--held` accepts only while that
# process is an ancestor of the caller and has the descriptor open — so a daemon the walk left
# behind, reparented away from it, is under no hold. ADR 1674.
# **And a lock the caller took was still handed on.** A bare `flock` of another file above the
# wrapper — the orchestration's own `walk.lock` — opened a descriptor the wrapper did not know as a
# lane, and it reached `cargo`; the `sccache` server it started held that lock from 02:10 to 05:06 on
# 2026-12-15 while four walks queued behind a holder the line called `unknown`. So the command runs
# with every descriptor closed whose open file description holds a lock, whatever the file — the
# caller's process keeps the lock exactly as long as the command runs — and a holder no walk is
# above is named on the queue's line as outside any walk, by pid and name. ADR 7573, trap 131.
#
# **And one lock was one lane for a machine with room for two.** Every walk queued behind every
# other, whatever either would peak at, and the rounds of one batch queued 10 759 s behind holds
# that a second lane of 6 GiB could have run beside them (ADR 1671 section 3). So the lock has a
# second lane for walks declared at `--tree 6` or less; a clock run takes both, because a time
# measured beside another walk is the busy end of trap 110, and a claim on each lane lets a waiting
# clock run stop the grants of that lane rather than wait for two holds to end together. ADR 1684.
#
# **And a clock run waiting for the first lane froze the second.** The gate stopped every grant while a
# clock run waited, so behind a large walk of 1 000–1 700 s the second lane stood free while small
# walks queued for it: 1 130–9 179 s a batch over batches seventy-seven to eighty-one, and a 42 s walk
# waited 7 005 s (review 1513 section 1.1.1). So the clock run claims the first lane while it waits for
# it, and the second only once it has the first; a small walk is granted the second meanwhile, and one
# that runs past the ceiling a small walk is stated to end within says so if it cost the clock run.
# ADR 1869.
#
# **And a small walk was the same kind whether it held its lane for a minute or an hour.** A small
# walk takes the second lane, or the first when the second is busy, so two campaigns of an hour each
# held both lanes between them while a 25 s corpus gate queued 4 289 s behind them. So a run whose
# length is its own choice declares `--long` and is pinned to the second lane: a second long run
# queues behind the first, every walk keeps the first lane, and a clock run waiting for a long run
# stops no walk while it waits (below). ADR 1756.
#
# **And a walk asked first was not granted first, and a walk that stopped waiting left no line.** Walks
# polled for a freed lane with no order among them, so round 1470's small walk queued 4 339.7 s while
# one asked eleven minutes after it queued 490.8 s behind the same holds; and the line was written at
# a hold's end, so a run stopped while it queued paid its queue on no line. So a walk leaves a ticket
# when it asks and is granted a lane only where no earlier ask takes that lane, and a wait that ends
# before a grant writes its line with `lane=-` (below). ADR 1790.

set -u -o pipefail

usage() {
    sed -n '2,/^$/p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
    exit 64
}

walk_budget_gib=12
round_share_gib=12
shards=1
data_gib=
tree_gib=
niceness=19
self_test=

# The sampler's cadence: one sample a second, each abandoned after `sample_deadline` seconds,
# and `blind_limit` abandoned samples in a row kill the tree. Half a minute of blindness is the
# figure: on 2026-09-02 every shell call on the machine stalled for three minutes before the
# session was lost, and a wrapper that had noticed within thirty seconds would have ended the
# walk that caused it. The self-test lowers both to keep its stall case short.
sample_interval=1
sample_deadline=5
blind_limit=6

# The agent's task budget: RLIMIT_NPROC is checked against the count of **every** task — process
# and thread — the user holds, not against this command's, so whatever figure is set is the budget
# of all six rounds, the orchestrator and their builds together. 8192 is eight times what they hold
# at work: six rounds' builds, test pools and Xvfb servers sit under 1 000 tasks, and the incident
# this answers was a spawner at 52 259. A command that needs more is a fork loop, not a workload.
# Every heavy line in `tools/*.sh` reads this figure through `--task-budget`; no other copy exists.
task_budget=8192
tasks=$task_budget

# The lock every round's walks queue on, and the log of what they paid for it, where
# `tools/places.sh` puts them (ADR 2656). A caller's `HEAVY_WALK_LOCK` and `HEAVY_WALK_LOG` win,
# which is what the self-test does: it takes a lock of its own and must never queue behind a real walk.
. "$(dirname -- "${BASH_SOURCE[0]}")/places.sh"
lock_path=$HEAVY_WALK_LOCK
lock_log=$HEAVY_WALK_LOG
take_lock=
clock=
long=
held_query=
round=-
lane_fds=
lanes=
builds=()

while [ $# -gt 0 ]; do
    case "$1" in
        --shards) shards=$2; shift 2 ;;
        --data) data_gib=$2; shift 2 ;;
        --tree) tree_gib=$2; shift 2 ;;
        --tasks) tasks=$2; shift 2 ;;
        --task-budget) echo "$task_budget"; exit 0 ;;
        --nice) niceness=$2; shift 2 ;;
        --lock) take_lock=1; shift ;;
        --clock) clock=1; shift ;;
        --long) long=1; shift ;;
        --held) held_query=1; shift ;;
        --round) round=$2; shift 2 ;;
        --build) builds+=("$2"); shift 2 ;;
        --self-test) self_test=1; shift ;;
        --) shift; break ;;
        -h|--help) usage ;;
        *) echo "bounded: unknown option $1" >&2; usage ;;
    esac
done

# ---------------------------------------------------------------------------------------------
# The sampler.
#
# `walk_table ROOT` reads `pid ppid rss` rows on standard input and prints the tree under ROOT:
# the resident total in KiB on the first line, then one descendant pid per line. Children are
# gathered per parent in one pass — indexed, not concatenated: a string of a hundred thousand
# pids grown one at a time was a second and a half by itself — and the tree is walked once from
# the root, so the cost is the table's size and not its size times the tree's; `seen` makes a pid that appears twice — a
# cycle assembled from pids reused while `ps` was reading `/proc`, or a duplicated row — cost
# one visit rather than a loop that never ends.
walk_table() {
    awk -v root="$1" '
        { rss[$1] = $3; kid[$2, ++kids[$2]] = $1 }
        END {
            n = 0; queue[n++] = root; seen[root] = 1; total = 0
            for (i = 0; i < n; i++) {
                p = queue[i]; total += rss[p]
                for (j = 1; j <= kids[p]; j++) {
                    c = kid[p, j]
                    if (!(c in seen)) { seen[c] = 1; queue[n++] = c }
                }
            }
            print total
            for (i = 1; i < n; i++) print queue[i]
        }'
}

# The process table, as `walk_table` reads it. A function rather than a string so that the
# self-test can stand a stalling one in its place.
process_table() { ps -eo pid=,ppid=,rss=; }

# `sample_tree ROOT FILE` writes `walk_table`'s output for the live table into FILE, in the
# background, and waits for it no longer than `sample_deadline` seconds. Returns 0 when the
# sample landed and 1 when it was abandoned — a sampler stuck inside the kernel does not die on
# SIGKILL either, so the abandoned one is left to finish or not on its own and never waited for.
sample_tree() {
    local root=$1 file=$2 sampler waited=0
    ( process_table | walk_table "$root" > "$file.partial" && mv "$file.partial" "$file" ) &
    sampler=$!
    while kill -0 "$sampler" 2>/dev/null; do
        if [ "$waited" -ge $(( sample_deadline * 10 )) ]; then
            # Disowned first, so that the shell reports nothing when the kill lands — or does
            # not: a `ps` blocked inside the kernel ignores SIGKILL until it returns.
            disown "$sampler" 2>/dev/null
            kill -KILL "$sampler" 2>/dev/null
            return 1
        fi
        sleep 0.1
        waited=$(( waited + 1 ))
    done
    wait "$sampler" 2>/dev/null
    [ -s "$file" ]
}

# `watch_tree LEADER KIB` samples the tree under LEADER once an interval until it exits or the
# resident sum crosses KIB, and sets `peak_kib`, `ceiling_hit` and `blind` for the caller. The
# kill list is the pids of the sample that crossed the ceiling — by pid and never by name,
# because the process table is shared with parallel rounds (doc/environment.md) — TERM first so
# a build can leave its directory consistent, then KILL.
watch_tree() {
    local leader=$1 ceiling=$2 sample="$scratch/sample" now misses=0 victims
    peak_kib=0; ceiling_hit=; blind=
    while kill -0 "$leader" 2>/dev/null; do
        if sample_tree "$leader" "$sample"; then
            misses=0
            now=$(head -n 1 "$sample")
            [ "$now" -gt "$peak_kib" ] && peak_kib=$now
            if [ "$now" -gt "$ceiling" ]; then
                ceiling_hit=$now
                victims=$(tail -n +2 "$sample")
                # shellcheck disable=SC2086
                kill -TERM $victims 2>/dev/null
                sleep 2
                # shellcheck disable=SC2086
                kill -KILL $victims 2>/dev/null
                return
            fi
        else
            misses=$(( misses + 1 ))
            echo "bounded: a sample of the process tree did not return within ${sample_deadline}s ($misses of $blind_limit before the tree is stopped)" >&2
            if [ "$misses" -ge "$blind_limit" ]; then
                blind=$misses
                # No fresh list can be had — that is the condition — so the last good sample's.
                victims=$( [ -s "$sample" ] && tail -n +2 "$sample" )
                # shellcheck disable=SC2086
                kill -TERM $victims "$leader" 2>/dev/null
                sleep 2
                # shellcheck disable=SC2086
                kill -KILL $victims "$leader" 2>/dev/null
                return
            fi
        fi
        sleep "$sample_interval"
    done
}

# ---------------------------------------------------------------------------------------------
# The lock, in two lanes (ADR 1684).
#
# Three files: the first lane is the lock file itself, the second is `<lock>.lane2`, and `<lock>.gate`
# is the order. A run's kind is what it declared: `--clock` is a clock run and takes both lanes; a
# `--tree` of `small_lane_gib` or less is a small walk and takes either, the second first so that the
# first stays free for a large one; any other walk is large and takes the first; and a `--long` run
# takes the second only, so that however long it holds, the first is never held by a run whose
# length it chose (ADR 1756). Two lanes are at
# most 12 + 6 GiB of walks, which ADR 1659 section 2 found room for beside everything else the machine
# runs, and only because `--tree` is a kill and not a promise.
#
# `flock` gives a waiting exclusive holder no priority, so a clock run waiting for two lanes would
# wait until two holds happened to end together, while small walks took each lane as it freed. Two
# files are that priority, one per lane, and a clock run takes the first lane before the second —
# always in that order, so no two takers each hold the lane the other waits for (ADR 1684).
# `<lock>.first` says the first lane is owed: a clock run holds it from the moment it waits for the
# first lane, and no walk is granted the first lane while it is held, the ones queued before the clock
# run included. `<lock>.gate` says the second is owed too: the clock run takes it with the first lane
# and keeps it until it has the second, and no walk is granted either lane while it is held. **While
# the clock run waits for the first lane, a small walk is still granted the second** (ADR 1869): the
# gate froze it behind a large walk for 1 130–9 179 s a batch (review 1513 section 1.1.1), and a
# walk granted there delays the clock run only by what of it is left when the first lane frees. The
# clock run looks for the first lane under the gate, which it holds for that look only, and a walk
# looks and is granted under the gate held shared, so that no walk is granted the second lane once the
# clock run has the first: the two never look at once. **A walk takes the queue's lock before the
# gate** (ADR 9933), so that one walk at a time holds the gate, for its own look, and gives it back
# before the queue's lock: a clock run waiting for it is woken while the next walk still waits for its
# turn. Where each held the gate shared while it queued for the queue's lock, the holds of some twenty
# waiting walks overlapped, the gate was never free, and nobody was granted the first lane for an hour
# and a half. The clock turn and the first lane's claim are tested in the same turn, for the same
# reason. The cost is the clock run's look, a poll
# (half a second) at most after the first lane frees, where the kernel handed it over at once. A walk
# polls rather than blocks, twice a second, because it waits for the gate and a lane at once and
# `flock` waits for one file.
#
# A small walk is one that ends within `small_walk_ceiling` (600 s); one whose length may be longer
# declares `--long`, which a clock run's wait never grants. That ceiling is what bounds the side
# lane's cost to a clock run, and it is stated rather than enforced, because the wrapper cannot know a
# walk's length before it ends: a small walk that held the second lane past it while a clock run waited
# for that lane says so when it ends, with the two figures (ADR 1869).
#
# A long run is the one hold a clock run may not wait for behind the gate: it ends when it chose to,
# an hour on, and the gate would stop the first lane for all of it (ADR 1756). So a clock run takes a
# fourth file first, `<lock>.clock`, the clock turn, which orders the clock runs and stops every long
# run's grant; while the second lane's holder is a long run — `<lock>.lane2.long` names its live
# wrapper — the clock run waits holding the turn and not the gate, and the first lane grants walks;
# then it takes the gate and the lanes as before.
#
# A walk's grant follows its ask (ADR 1790). Pollers raced for a freed lane, so a walk asked later
# could take it first: round 1470's small walk asked at 23:01 queued 4 339.7 s while round 1468's,
# asked eleven minutes after it, queued 490.8 s behind the same holds. So every walk — small, large
# and long — leaves a ticket in a fifth file, `<lock>.queue`, when it asks, one line in ask order:
# its wrapper's pid, that process's start time, the lanes it takes and its holder word. A walk is
# granted lane N only where no live ticket asked before its own takes N; a small walk behind a large
# one keeps the second lane, which the large one does not take. The file is read and written under
# its own `flock`, held for one poll's look and grant and never across a wait, and a ticket whose
# process is gone — or whose pid now names a process started at another time — is dropped by the
# next look. Clock runs take no ticket: the clock turn and the gate order them as before.
#
# `lock_take` sets `lane_fds` (the descriptors this wrapper holds, one per lane), `lanes` (as the log
# line names them), `asked_ms`, `held_ms` and `behind`. A descriptor this process already has open on
# the first lane is a bare `flock` ancestor's — `flock <lock> tools/bounded.sh --lock …` — and is
# locked again rather than a second one opened: `flock` locks an open file description, so a second
# description of the same file would queue behind the caller's own lock for ever, while the
# inherited one is granted at once. The wait is printed when there is one, so a round watching its
# shell knows what it is waiting for, and so is the run it found holding the lock (ADR 1659).
lane2_path=$lock_path.lane2
first_path=$lock_path.first
gate_path=$lock_path.gate
clock_turn_path=$lock_path.clock
queue_path=$lock_path.queue
small_lane_gib=6
# Seconds a small walk is stated to end within (ADR 1869). The variable exists for the self-test, which
# lowers it to see the sentence said.
small_walk_ceiling=${HEAVY_WALK_SMALL_CEILING:-600}
locked_threads=4
# How often a walk looks at its lanes. The variable exists for the self-test, whose order case gives
# its earlier asks a slow look so that a lane they are owed is free while a later ask looks first.
poll_interval=${HEAVY_WALK_POLL:-0.5}
lock_waiting=
lock_waiter=
queue_fd=
# How long a look waits for the queue's lock, which every taker holds for one look of a few
# milliseconds. Past it the look is given up and tried at the next poll, so that a wrapper stopped
# inside its look stops the grants and not the waiting process: it stays interruptible, and says so.
queue_patience=2
declare -A ahead_of_me=()

now_ms() { echo $(( $(date +%s%N) / 1000000 )); }

# `slept_ms` prints how long this machine has been suspended since it booted, in milliseconds:
# `CLOCK_BOOTTIME` less `CLOCK_MONOTONIC`, which only a suspend moves. A lock line's `wait=` and
# `hold=` are wall clocks and a suspend is inside them, so a build cargo timed at 350 s has read
# `hold=10178s` (trap 164); this is read at the ask, the grant and the end, and the line says what
# of each the machine slept (ADR 1903). Neither clock is in `date`, or readable in `/proc` as
# this user, so python3 is asked; `-` where there is none, and the line then says nothing of it.
# `HEAVY_WALK_SLEPT_FILE` exists for the self-test, which cannot suspend the machine: a file whose
# number stands in for the reading.
slept_ms() {
    if [ -n "${HEAVY_WALK_SLEPT_FILE:-}" ]; then
        cat -- "$HEAVY_WALK_SLEPT_FILE" 2>/dev/null || echo -
        return
    fi
    PYTHONDONTWRITEBYTECODE=1 python3 -I -c 'import time; print(round((time.clock_gettime_ns(time.CLOCK_BOOTTIME) - time.clock_gettime_ns(time.CLOCK_MONOTONIC)) / 1e6))' 2>/dev/null || echo -
}

# `slept_field NAME FROM TO` prints ` NAME=<s>s` where the machine slept a tenth of a second or more
# between two readings, and nothing otherwise — a reading that is not a number included.
slept_field() {
    [ -n "$2" ] && [ -n "$3" ] || return 0
    case "$2$3" in *[!0-9-]*|*-|-*) return 0 ;; esac
    [ $(( $3 - $2 )) -ge 100 ] || return 0
    printf ' %s=%ss' "$1" "$(seconds $(( $3 - $2 )))"
}

# `lock_holder FILE` prints the run holding FILE's lock as one word: its command line, blanks made
# `_`, or `unknown`. Two kinds of holder need two sources. A bare `flock <lock> <command>` keeps the
# `flock` process alive as the command's parent, and `/proc/locks` names its pid. A `--lock`
# wrapper's lock was taken by a `flock -n <fd>` that has already exited — `/proc/locks` keeps the
# taker's pid, not the holder's — so the wrapper leaves its own line in `<FILE>.holder` while it
# holds, and that file is read when the pid is gone.
#
# Neither source names a holder that is no run at all. `/proc/locks` keeps the pid that *took* the
# lock, so where a bare `flock` handed its descriptor to a daemon and exited, that pid is gone, or is
# some later process's, and no wrapper wrote a file. So the pid is believed only while that process
# holds the lock itself, and where neither source answers, the processes that do hold it are looked
# for by their descriptors (`lock_holders`). A holder with no walk above it — no `flock` and no
# wrapper in its parent chain, a daemon reparented away from the walk that started it — is said as
# such, `held_by_a_process_outside_any_walk:_<pid>_<comm>`, and `lock_queued` says it in a sentence of
# its own, so that a queue behind one is read in one line (trap 131, ADR 7573).
#
# A process may end between being found and being read. That is no error to print, so its standard error
# is turned away before its file is opened: the shell says a redirection that failed where the
# redirections to its left have put it.
lock_holder() {
    local file=$1 inode pid said= holder
    inode=$(stat -L -c %i -- "$file" 2>/dev/null) || { echo unknown; return; }
    pid=$(awk -v ino="$inode" '$2 == "FLOCK" { n = split($6, at, ":"); if (at[n] == ino) { print $5; exit } }' /proc/locks 2>/dev/null)
    if [ -n "$pid" ] && [ -n "$(held_lock_fds "$pid" "$file")" ]; then
        said=$(tr '\0' ' ' 2>/dev/null < "/proc/$pid/cmdline")
    fi
    if [ -z "$said" ] && [ -s "$file.holder" ]; then
        read -r pid said < "$file.holder"
        kill -0 "$pid" 2>/dev/null || said=
    fi
    if [ -z "$said" ]; then
        for holder in $(lock_holders "$file"); do
            if inside_a_walk "$holder"; then
                said=$(tr '\0' ' ' 2>/dev/null < "/proc/$holder/cmdline")
            else
                said="held by a process outside any walk: $holder $(cat "/proc/$holder/comm" 2>/dev/null)"
                break
            fi
        done
    fi
    [ -n "$said" ] || said=unknown
    printf '%s' "$said" | tr ' \t\n' '___' | cut -c1-120
}

# `held_lock_fds PID [FILE]` prints each descriptor of PID whose open file description holds a
# `flock` lock — on FILE, where one is named. The kernel lists a lock under `/proc/PID/fdinfo/N`
# only for the description that took it, never for another description of the same file, so a
# walk still queued with the file open is not a holder (`OFDLCK` is the same kind of lock, taken
# through `fcntl`, and is inherited the same way).
held_lock_fds() {
    local link target=
    if [ -n "${2:-}" ]; then target=$(readlink -f -- "$2") || return 0; fi
    for link in /proc/"$1"/fd/*; do
        [ -z "$target" ] || [ "$(readlink -- "$link" 2>/dev/null)" = "$target" ] || continue
        grep -qE '^lock:.*[[:space:]](FLOCK|OFDLCK)[[:space:]]' "/proc/$1/fdinfo/${link##*/}" 2>/dev/null && echo "${link##*/}"
    done
    return 0
}

# `lock_holders FILE` prints the pid of every process of this user that holds FILE's lock on a
# descriptor of its own, one `find` over every process's descriptors and a look at the few that
# name the file: about 35 ms on the server VM, and paid only where `/proc/locks` and the wrappers'
# files named nobody.
lock_holders() {
    local target link pid
    target=$(readlink -f -- "$1") || return 0
    find /proc/[0-9]*/fd -maxdepth 1 -lname "$(printf '%s' "$target" | sed 's/[][*?\\]/\\&/g')" 2>/dev/null |
        while read -r link; do
            pid=${link#/proc/} pid=${pid%%/*}
            grep -qE '^lock:.*[[:space:]](FLOCK|OFDLCK)[[:space:]]' "/proc/$pid/fdinfo/${link##*/}" 2>/dev/null && echo "$pid"
        done | sort -un
}

# `inside_a_walk PID` succeeds where PID or one of its ancestors is a walk's own process — a `flock`
# command, which holds its lock for the command under it, or a `tools/bounded.sh` wrapper — and fails
# where its parent chain reaches the init process, or a subreaper, through neither.
inside_a_walk() {
    local pid=$1
    while [ "$pid" -gt 1 ]; do
        [ "$(cat "/proc/$pid/comm" 2>/dev/null)" != flock ] || return 0
        case "$(tr '\0' ' ' 2>/dev/null < "/proc/$pid/cmdline")" in *bounded.sh\ *) return 0 ;; esac
        pid=$(awk '$1 == "PPid:" { print $2; exit }' "/proc/$pid/status" 2>/dev/null)
        [ -n "$pid" ] || return 1
    done
    return 1
}

# `lane_path N` is lane N's file.
lane_path() { if [ "$1" = 1 ]; then echo "$lock_path"; else echo "$lane2_path"; fi; }

# `lock_open_in PID FILE` prints the number of a descriptor PID has open on FILE, and fails where it
# has none.
lock_open_in() {
    local target link
    [ -e "$2" ] || return 1
    target=$(readlink -f -- "$2") || return 1
    for link in /proc/"$1"/fd/*; do
        if [ "$(readlink -- "$link" 2>/dev/null)" = "$target" ]; then
            echo "${link##*/}"
            return 0
        fi
    done
    return 1
}

# `lanes_open_in PID` prints the lanes PID has a descriptor open on, `1`, `2` or `1 2`, and fails
# where it has none.
lanes_open_in() {
    local held=
    lock_open_in "$1" "$lock_path" > /dev/null && held=1
    lock_open_in "$1" "$lane2_path" > /dev/null && held="${held:+$held }2"
    [ -n "$held" ] && echo "$held"
}

# `marked_ancestor_lanes` prints the lanes held by the process `HEAVY_WALK_HELD_BY` names, where that
# process is an ancestor of this one: the subshell of a `--lock` wrapper this process runs under. The
# marker alone is only an inherited word — a daemon the walk started keeps it after the walk — so the
# parent chain is what makes it a hold.
marked_ancestor_lanes() {
    local holder=${HEAVY_WALK_HELD_BY:-} pid=$$
    case "$holder" in ''|*[!0-9]*) return 1 ;; esac
    while [ "$pid" -gt 1 ]; do
        pid=$(awk '$1 == "PPid:" { print $2; exit }' "/proc/$pid/status" 2>/dev/null)
        [ -n "$pid" ] || return 1
        [ "$pid" != "$holder" ] || { lanes_open_in "$pid"; return; }
    done
    return 1
}

# What `--held` answers: this process has a lane's descriptor open — handed down by a bare
# `flock <lock>` — or a marked ancestor holds a lane.
lock_held_here() { lanes_open_in $$ > /dev/null || marked_ancestor_lanes > /dev/null; }

# `lock_queued WHAT HOLDERS` says the wait once, and keeps the holders it found as `behind`. A holder
# outside any walk is said in a sentence of its own the first time each is found, whenever that is:
# a walk queued behind a live run may see the run end and its daemon keep the lock.
said_outside=
lock_queued() {
    local word pid
    for word in ${2//+/ }; do
        case "$word" in held_by_a_process_outside_any_walk:_*) ;; *) continue ;; esac
        pid=${word#held_by_a_process_outside_any_walk:_} pid=${pid%%_*}
        case " $said_outside " in *" $pid "*) continue ;; esac
        said_outside="$said_outside $pid"
        echo "bounded: the heavy-walk lock ($1) is held by a process outside any walk: $pid $(cat "/proc/$pid/comm" 2>/dev/null) — a daemon that was handed a lock descriptor and outlived the walk that started it; it holds the lock for as long as it lives (trap 131)" >&2
    done
    [ "$behind" = - ] || return 0
    behind=$2
    echo "bounded: queued for the heavy-walk lock ($1) at $(date '+%H:%M:%S'), behind $behind" >&2
}

# `lock_wait FD` takes FD's lock, waiting in the kernel, and stays interruptible while it waits. A
# `flock` in the foreground holds back every trap of this shell until it returns, so a clock run
# stopped while it queued ended only once it was granted, and then on no line. In the background,
# `wait` returns at the signal and the trap runs at once; the lock the background `flock` takes is
# this wrapper's all the same, because a `flock` lock belongs to the open file description, which
# both processes share. The exit trap ends the waiter, which holds a copy of every lane this wrapper
# was granted already.
lock_wait() {
    local status
    flock "$1" & lock_waiter=$!
    wait "$lock_waiter"; status=$?
    lock_waiter=
    return "$status"
}

# `lane_hold N FD` takes lane N on FD, waiting in the kernel: a clock run's way, behind the gate.
lane_hold() {
    flock -n "$2" || { lock_queued "lane $1" "$(lock_holder "$(lane_path "$1")")"; lock_wait "$2"; }
}

# `proc_start PID NAME [STATE]` sets NAME to PID's start time in clock ticks since boot, the 22nd
# field of `/proc/PID/stat`, and STATE to its state letter, the third, and fails where PID is no
# process or a zombie. The fields are counted after the command's closing parenthesis, because the
# command may hold blanks and parentheses of its own. A pid alone names a ticket's process only until
# the kernel hands the number to another one.
proc_start() {
    local stat name=$2 state_name=${3:-}
    read -r stat 2>/dev/null < "/proc/$1/stat" || return 1
    stat=${stat##*) }
    # shellcheck disable=SC2086
    set -- $stat
    [ $# -ge 20 ] && [ "$1" != Z ] || return 1
    printf -v "$name" '%s' "${20}"
    [ -z "$state_name" ] || printf -v "$state_name" '%s' "$1"
}

# `queue_ask` appends this walk's ticket, `<pid> <start> <lanes, comma-joined> <holder word>`, under
# the queue's lock. The word is the one `lock_holder` prints for a holder, so a run queued behind an
# earlier ask names it on its line as it would name the ask once it held the lane.
queue_ask() {
    local start
    proc_start $$ start || return 1
    queue_word=$(printf 'round=%s %s' "$round" "$command_words" | sed 's/[[:space:]]*$//' | tr ' \t\n' '___' | cut -c1-120)
    queue_line="$$ $start ${wanted// /,} $queue_word"
    # A ticket that could not be written now is written by the first look that has the lock.
    flock -w "$queue_patience" "$queue_fd" || return 0
    printf '%s\n' "$queue_line" >> "$queue_path"
    flock -u "$queue_fd"
}

# `queue_look` reads the tickets under the queue's lock, which the caller holds, and sets
# `ahead_of_me[N]` to the word of the first live ticket asked before this walk's that takes lane N.
# A dead ticket is dropped and the file written again in place — its inode is the one every taker
# locks — and this walk's own ticket is written back if it was lost, after every other. A stopped
# process's ticket is kept and holds back nobody while it is stopped: it could not take a lane it
# was owed, and a job suspended in a terminal would otherwise stop every walk behind it. With an
# argument — a clock run holds the clock turn — a long run's ticket holds back nobody either: no long
# run is granted while the turn is held, and its ticket would keep the second lane idle behind a
# clock run that waits for the first (ADR 1869).
queue_look() {
    local pid start want word now state kept= mine= dropped= lane skip_long=${1:-}
    ahead_of_me=()
    while read -r pid start want word; do
        [ -n "$pid" ] || continue
        if ! proc_start "$pid" now state || [ "$now" != "$start" ]; then dropped=1; continue; fi
        kept+="$pid $start $want $word"$'\n'
        if [ "$pid" = $$ ]; then mine=1; continue; fi
        [ -z "$mine" ] || continue
        case $state in T|t) continue ;; esac
        [ -z "$skip_long" ] || [ "$want" != 2 ] || continue
        for lane in ${want//,/ }; do
            [ -n "${ahead_of_me[$lane]:-}" ] || ahead_of_me[$lane]=$word
        done
    done < "$queue_path"
    [ -n "$mine" ] || { kept+="$queue_line"$'\n'; dropped=1; }
    [ -z "$dropped" ] || printf '%s' "$kept" > "$queue_path"
}

# `queue_leave` takes this walk's ticket out, under the queue's lock: at its grant, which holds the
# lock already, and from the exit trap of a walk that stopped waiting.
queue_leave() {
    local pid rest kept=
    [ -n "$queue_fd" ] || return 0
    # Past the patience, the ticket stays: the walk that left it is ending, and the next look drops it.
    flock -w "$queue_patience" "$queue_fd" || return 0
    while read -r pid rest; do
        [ -z "$pid" ] || [ "$pid" = $$ ] || kept+="$pid $rest"$'\n'
    done < "$queue_path"
    printf '%s' "$kept" > "$queue_path"
    flock -u "$queue_fd"
}

# `lock_take` returns at once, taking nothing and writing no line, where a `--lock` wrapper above
# this one holds the lock already: that wrapper's line is the hold, and a second one would count it
# twice. A clock run under an ancestor that holds one lane only would measure beside whatever walk
# took the other, so it is refused, with the cure: the outermost run declares `--clock`. A long run
# under an ancestor that holds the first lane, or under a bare `flock` of it, would keep the first
# lane for the length the long run chose, so it is refused too: the outermost run declares `--long`.
lock_take() {
    local inherited ancestor gate_fd first_fd turn_fd fd lane earlier owed turn_held why wanted=
    asked_ms=$(now_ms) asked_slept=$(slept_ms)
    behind=-
    inherited=$(lock_open_in $$ "$lock_path") || inherited=
    if [ -z "$inherited" ] && ancestor=$(marked_ancestor_lanes); then
        if [ "$kind" = clock ] && [ "$ancestor" != "1 2" ]; then
            echo "bounded: a --clock run inside a hold of lane $ancestor only would be timed beside the walk on the other lane; declare the outermost --lock run --clock" >&2
            return 64
        fi
        if [ "$kind" = long ] && [ "$ancestor" != 2 ]; then
            echo "bounded: a --long run inside a hold of lane ${ancestor// / and } would keep the first lane for as long as it runs; declare the outermost --lock run --long" >&2
            return 64
        fi
        return 0
    fi
    if [ -n "$inherited" ] && [ "$kind" = long ]; then
        echo "bounded: a --long run under its caller's flock of the first lane would keep that lane for as long as it runs; run it under tools/bounded.sh --lock --long alone" >&2
        return 64
    fi
    # From here the run waits for a grant, and a wait that ends before one is still a line.
    lock_waiting=1
    if [ -n "$inherited" ]; then
        # The caller's own `flock` holds the first lane; a clock run takes the second after it, the
        # order the gate's holder keeps, and not the gate, which a clock run waiting for the first
        # lane may hold.
        flock "$inherited" || return 1
        lane_fds=$inherited lanes=1
        if [ "$kind" = clock ]; then
            exec {fd}>>"$lane2_path" || return 1
            lane_hold 2 "$fd" || return 1
            lane_fds="$lane_fds $fd" lanes=1+2
        fi
    elif [ "$kind" = clock ]; then
        # The clock turn first: it orders the clock runs among themselves and stops every long run's
        # grant, so that no long run takes the second lane while this run waits for it.
        exec {turn_fd}>>"$clock_turn_path" || return 1
        flock -n "$turn_fd" || { lock_queued "the clock turn, behind an earlier clock run" "$(lock_holder "$clock_turn_path")"; lock_wait "$turn_fd" || return 1; }
        printf '%s round=%s %s\n' "$$" "$round" "$command_words" > "$clock_turn_path.holder" 2>/dev/null
        # A long run on the second lane holds it for as long as it chose, and waiting for it behind the
        # gate would stop the first lane for as long too. So the gate is taken once the second lane is
        # no long run's, and until then the first keeps granting walks.
        while long_holds_lane2; do
            lock_queued "lane 2, held by a long run; the first lane grants walks meanwhile" "$(lock_holder "$lane2_path")"
            sleep "$poll_interval"
        done
        # The first lane is owed from here. The turn orders the clock runs, so no other holds this
        # file; a walk's look holds the gate shared for a few milliseconds, and the gate is waited for.
        exec {first_fd}>>"$first_path" {gate_fd}>>"$gate_path" || return 1
        flock -n "$first_fd" || lock_wait "$first_fd" || return 1
        printf '%s round=%s %s\n' "$$" "$round" "$command_words" > "$first_path.holder" 2>/dev/null
        exec {fd}>>"$lock_path" || return 1
        # Each look for the first lane is made under the gate, so no walk looks at once; one that
        # finds the lane held gives the gate back, and small walks are granted the second meanwhile.
        while :; do
            flock -n "$gate_fd" || lock_wait "$gate_fd" || return 1
            flock -n "$fd" && break
            flock -u "$gate_fd"
            lock_queued "lane 1; the second grants small walks meanwhile" "$(lock_holder "$lock_path")"
            sleep "$poll_interval"
        done
        lane_fds=$fd
        # The first lane is this run's and the gate with it: nothing is granted the second lane now.
        printf '%s round=%s %s\n' "$$" "$round" "$command_words" > "$gate_path.holder" 2>/dev/null
        exec {fd}>>"$lane2_path" || return 1
        lane_hold 2 "$fd" || return 1
        lane_fds="$lane_fds $fd"
        lanes=1+2
        for fd in "$gate_path" "$first_path" "$clock_turn_path"; do
            [ "$(cut -d' ' -f1 "$fd.holder" 2>/dev/null)" != "$$" ] || rm -f -- "$fd.holder"
        done
        exec {gate_fd}>&- {first_fd}>&- {turn_fd}>&-
    else
        exec {gate_fd}>>"$gate_path" {first_fd}>>"$first_path" {turn_fd}>>"$clock_turn_path" || return 1
        case $kind in small) wanted="2 1" ;; long) wanted=2 ;; *) wanted=1 ;; esac
        declare -A lane_fd=()
        for lane in $wanted; do exec {fd}>>"$(lane_path "$lane")" || return 1; lane_fd[$lane]=$fd; done
        exec {queue_fd}>>"$queue_path" || return 1
        queue_ask || return 1
        while [ -z "$lanes" ]; do
            # One walk looks at a time, under the queue's lock: no two each read themselves first for
            # the same lane, and no two hold the gate, the turn or the first lane's claim at once, so
            # that a clock run waiting for one of those is let in between two looks (ADR 9933).
            if ! flock -w "$queue_patience" "$queue_fd"; then
                lock_queued "the queue's lock, held past ${queue_patience}s by a look that has not ended" "$(lock_holder "$queue_path")"
                continue
            fi
            # The files are tested shared, so a bare reader of one is not read as a clock run.
            turn_held= why= fd=
            { flock -s -n "$turn_fd" && flock -u "$turn_fd"; } || turn_held=1
            if [ "$kind" = long ] && [ -n "$turn_held" ]; then
                why="a clock run waits for the second lane, and no long run is granted it meanwhile"
                fd=$(lock_holder "$clock_turn_path")
            elif flock -s -n "$gate_fd"; then
                # The gate is held shared through the look and the grant, so a clock run's look for
                # the first lane never falls inside it. While a clock run owes the first lane, only
                # the second is granted, and only to a small walk: a large walk takes no other.
                owed= earlier=
                { flock -s -n "$first_fd" && flock -u "$first_fd"; } || owed=1
                queue_look "$turn_held"
                for lane in $wanted; do
                    if [ "$lane" = 1 ] && [ -n "$owed" ]; then
                        fd="${fd:+$fd+}$(lock_holder "$first_path")"
                    elif [ -n "${ahead_of_me[$lane]:-}" ]; then
                        fd="${fd:+$fd+}${ahead_of_me[$lane]}" earlier=1
                    elif flock -n "${lane_fd[$lane]}"; then
                        lanes=$lane
                        queue_leave
                        break
                    else
                        fd="${fd:+$fd+}$(lock_holder "$(lane_path "$lane")")"
                    fi
                done
                flock -u "$gate_fd"
                why="lane ${wanted// / or }${long:+, the only lane a long run takes}${owed:+, the first owed to a clock run that waits for it}${earlier:+, behind an earlier ask}"
            else
                # The clock run's claim on the first lane names it in both its phases, where the gate's
                # own file is written only once the first lane is the clock run's.
                why="a clock run holds the gate while it waits for the second lane"
                fd=$(lock_holder "$first_path")
            fi
            flock -u "$queue_fd"
            [ -z "$lanes" ] || break
            lock_queued "$why" "$fd"
            sleep "$poll_interval"
        done
        for lane in $wanted; do
            if [ "$lane" = "$lanes" ]; then lane_fds=${lane_fd[$lane]}; else eval "exec ${lane_fd[$lane]}>&-"; fi
        done
        exec {gate_fd}>&- {first_fd}>&- {turn_fd}>&- {queue_fd}>&-
        queue_fd=
    fi
    held_ms=$(now_ms) held_slept=$(slept_ms)
    for lane in ${lanes//+/ }; do
        printf '%s round=%s %s\n' "$$" "$round" "$command_words" > "$(lane_path "$lane").holder" 2>/dev/null
    done
    [ "$kind" != long ] || echo "$$" > "$lane2_path.long" 2>/dev/null
}

# Whether the second lane is held by a long run: the pid the long run's wrapper leaves in
# `<lock>.lane2.long` while it holds the lane is alive. A wrapper killed before it could remove the
# file leaves a pid that is not, and that is no hold.
long_holds_lane2() {
    local pid
    [ -s "$lane2_path.long" ] && read -r pid 2>/dev/null < "$lane2_path.long" && kill -0 "$pid" 2>/dev/null
}

# `lock_record STATUS` appends the run's one line, if it held the lock or waited for it. Shorter than
# `PIPE_BUF` and written with `O_APPEND`, so two wrappers cannot interleave one. `kind=` is what the run
# declared and `lane=` what it was granted, so that ADR 1671's re-ask can replay a batch's lines under
# either rule. **A wait that ended before a grant is a line too** (ADR 1790): a run stopped while it
# queued — a `timeout`, a round that gave up — paid its queue and held nothing, and on no line its
# queue was nobody's figure; round 1469 stopped a small walk after about ten minutes and round 1472's
# check died at its `timeout` behind the first lane, and neither is on the log. Such a line says
# `hold=0.0s`, the wrapper's own status and `lane=-`. A `SIGKILL` leaves no line, and its ticket is
# dropped by the next walk's look.
lock_record() {
    local ended_ms lane holder
    if [ -n "$lock_waiter" ]; then kill "$lock_waiter" 2>/dev/null; wait "$lock_waiter" 2>/dev/null; lock_waiter=; fi
    if [ -z "${held_ms:-}" ]; then
        [ -n "$lock_waiting" ] || return 0
        queue_leave
        for holder in "$gate_path.holder" "$first_path.holder" "$clock_turn_path.holder"; do
            [ "$(cut -d' ' -f1 "$holder" 2>/dev/null)" != "$$" ] || rm -f -- "$holder"
        done
        held_ms=$(now_ms) held_slept=$(slept_ms) lanes=-
    fi
    # A run that held nothing held it for no time, and its line says `hold=0.0s` because it is so,
    # not because two clock readings fell close: between them is a `python3`, which a loaded machine
    # can keep a tenth of a second (ADR 1982).
    if [ "$lanes" = - ]; then
        ended_ms=$held_ms ended_slept=$held_slept
    else
        ended_ms=$(now_ms) ended_slept=$(slept_ms)
    fi
    small_walk_overran
    # The two sleeps go after `lane=` and before `cmd=`, which is the line's last field and has
    # blanks in it, so that every reader that takes the first six fields by position still can.
    printf '%s batch=%s round=%s wait=%ss hold=%ss exit=%s peak=%sGiB behind=%s kind=%s lane=%s%s%s cmd=%s\n' \
        "$(date -d "@$(( asked_ms / 1000 ))" '+%Y-%m-%dT%H:%M:%S')" "$batch" "$round" \
        "$(seconds $(( held_ms - asked_ms )))" "$(seconds $(( ended_ms - held_ms )))" "$1" \
        "$(awk -v k="${peak_kib:-0}" 'BEGIN { printf "%.2f", k / 1048576 }')" "${behind:--}" \
        "$kind" "$lanes" "$(slept_field slept_queued "${asked_slept:--}" "${held_slept:--}")" \
        "$(slept_field slept "${held_slept:--}" "$ended_slept")" "$command_words" >> "$lock_log" ||
        echo "bounded: the lock was held or waited for, and its line could not be appended to $lock_log" >&2
    [ "$lanes" != - ] || return 0
    for lane in ${lanes//+/ }; do
        holder=$(lane_path "$lane").holder
        [ "$(cut -d' ' -f1 "$holder" 2>/dev/null)" != "$$" ] || rm -f -- "$holder"
    done
    [ "$kind" != long ] || [ "$(cat "$lane2_path.long" 2>/dev/null)" != "$$" ] || rm -f -- "$lane2_path.long"
}
seconds() { awk -v ms="$1" 'BEGIN { printf "%.1f", ms / 1000 }'; }

# `small_walk_overran` says it when a small walk held the second lane past `small_walk_ceiling` and a
# clock run is waiting for that lane now: the clock run's gate is held by a live wrapper, which took it
# with the first lane. That is the one condition in which a small walk's length cost a clock run, so
# it is the one the sentence fires on (trap 11), with how long the clock run has waited and the cure.
small_walk_overran() {
    local pid since
    [ "$kind" = small ] && [ "$lanes" = 2 ] || return 0
    [ $(( (ended_ms - held_ms) / 1000 )) -ge "$small_walk_ceiling" ] || return 0
    [ -s "$gate_path.holder" ] && read -r pid _ 2>/dev/null < "$gate_path.holder" && kill -0 "$pid" 2>/dev/null || return 0
    since=$(stat -c %Y -- "$gate_path.holder" 2>/dev/null) || return 0
    echo "bounded: this small walk held the second lane $(seconds $(( ended_ms - held_ms ))) s, past the ${small_walk_ceiling} s a small walk is stated to end within, and a clock run waited $(( ended_ms / 1000 - since )) s of it for that lane ($(lock_holder "$gate_path")); a walk this long declares --long (ADR 1869)" >&2
}

[ -z "$held_query" ] || { lock_held_here; exit; }

# ---------------------------------------------------------------------------------------------
# The self-test: each case prints one line, and the script exits 1 on the first that fails.
if [ -n "$self_test" ]; then
    scratch=$(mktemp -d "${TMPDIR:-/tmp}/bounded-self-test.XXXXXX") || exit 1
    trap 'rm -rf "$scratch"' EXIT
    fail() { echo "bounded --self-test: FAILED — $*" >&2; exit 1; }
    self=${BASH_SOURCE[0]}
    # **Every hand-off between a case's runs waits for an event, never for a time.** A holder holds
    # until the case releases it, and the case releases it once the run it is about has said what it
    # was asked to say; the bound on each wait is a minute, and it is only the bound. Holds of two and
    # five seconds that an idle machine always outlasted failed under the merge's whole-workspace test
    # run at a load of 16, and failed every time with six busy loops on the two processors the test
    # ran on (ADR 1710). `appears FILE PATTERN WHY` waits for FILE to exist, or with a PATTERN for a
    # line of it to match; `hold_until` is the command of a holder, which ends once `<its file>.go`
    # exists.
    appears() {
        local _
        for _ in $(seq 600); do
            if [ -z "$2" ]; then [ -e "$1" ] && return 0; else grep -q -- "$2" "$1" 2>/dev/null && return 0; fi
            sleep 0.1
        done
        fail "$3"
    }
    hold_until='for _ in $(seq 600); do [ -e "$0.go" ] && exit 0; sleep 0.1; done; exit 9'
    # **"It was granted at once" is read off the lock's own account, never off a clock** (ADR 1982).
    # A look that finds its lane held names the holder in `behind=` before the run sleeps a poll, so a
    # line that says `behind=-` is a run whose first look was granted. Its `wait=` is not that fact: it
    # is the wrapper's own work from the ask to the grant — some twenty processes and an interpreter —
    # and that is the processor's to give, half a second with six busy loops on two processors and five
    # to fourteen at nice 19 beside loops at nice 0, where a lane's poll is half a second.
    # `granted_at_once LINE` reads the field.
    granted_at_once() { [ -n "$1" ] && [ "$(printf '%s\n' "$1" | sed -n 's/.* behind=\([^ ]*\) kind=.*/\1/p')" = - ]; }

    # 1. A flat tree of 100 000 children under the root, beside 500 strangers: the total is the
    #    root's 100 plus 100 000 tens, and every child is listed once. **What the cost is held to is
    #    the walk's shape, read as two ratios of processor times taken side by side, never a count of
    #    milliseconds** (ADR 3277). A sample's absolute cost is the machine's: 1195 ms of processor
    #    time at a merge's load, 350 ms idle, for the same walk. The two defects this case exists for
    #    are each a ratio: a walk that costs the table's size times the tree's — the quadratic one
    #    this replaced, minutes here — costs about a hundred times a tenth of the table where a
    #    linear walk costs about ten, and a per-row cost that grows with the table — the
    #    concatenated pid string, a second and a half by itself — costs tens of times one plain read
    #    of the same rows where the indexed walk costs about six. Each pair runs back to back, three
    #    times, and the least of each is compared, so that a load that rises between two runs makes
    #    neither the verdict; the absolute figures are printed beside it.
    flat_rows() {
        awk -v n="$1" 'BEGIN { print 1000, 1, 100; for (i = 1; i <= n; i++) print 1000 + i, 1000, 10
                               for (i = 1; i <= 500; i++) print 200000 + i, 1, 5 }'
    }
    flat_rows 100000 > "$scratch/flat"
    flat_rows 10000 > "$scratch/flat-tenth"
    # `processor_ms COMMAND...` runs COMMAND with standard output discarded and prints the user and
    # system time it took, in milliseconds.
    processor_ms() {
        local t
        t=$( { TIMEFORMAT='%3U %3S'; time "$@" > /dev/null; } 2>&1 )
        awk -v t="$t" 'BEGIN { split(t, f, " "); printf "%d", (f[1] + f[2]) * 1000 }'
    }
    walk_table 1000 < "$scratch/flat" > "$scratch/flat.out"
    [ "$(head -n 1 "$scratch/flat.out")" = 1000100 ] || fail "flat tree: total $(head -n 1 "$scratch/flat.out"), wanted 1000100"
    [ "$(tail -n +2 "$scratch/flat.out" | wc -l)" = 100000 ] || fail "flat tree: $(tail -n +2 "$scratch/flat.out" | wc -l) descendants listed, wanted 100000"
    whole_ms= tenth_ms= read_ms=
    for _ in 1 2 3; do
        w=$(processor_ms walk_table 1000 < "$scratch/flat")
        t=$(processor_ms walk_table 1000 < "$scratch/flat-tenth")
        r=$(processor_ms awk '{ rss[$1] = $3 } END { print NR }' < "$scratch/flat")
        [ -z "$whole_ms" ] || [ "$w" -lt "$whole_ms" ] && whole_ms=$w
        [ -z "$tenth_ms" ] || [ "$t" -lt "$tenth_ms" ] && tenth_ms=$t
        [ -z "$read_ms" ] || [ "$r" -lt "$read_ms" ] && read_ms=$r
    done
    # A clock's tick is a millisecond here; a run under one reads as one, so neither ratio divides by
    # nothing.
    [ "$tenth_ms" -ge 1 ] || tenth_ms=1
    [ "$read_ms" -ge 1 ] || read_ms=1
    [ "$whole_ms" -le $(( 30 * tenth_ms )) ] || fail "flat tree: 100000 children cost ${whole_ms} ms of processor time and 10000 cost ${tenth_ms} ms — more than thirty times a tenth of the table, which is a walk that grows faster than the table"
    [ "$whole_ms" -le $(( 20 * read_ms )) ] || fail "flat tree: the walk cost ${whole_ms} ms of processor time and one plain read of the same rows ${read_ms} ms — more than twenty reads, which is work per row that walking an index does not need"
    echo "bounded --self-test: a flat tree of 100000 sampled correctly in ${whole_ms} ms of processor time, against ${tenth_ms} ms for a tenth of it and ${read_ms} ms for one read of its rows"

    # 2. A chain 50 000 deep, and a table holding a cycle and a duplicated row: the walk ends,
    #    and every pid counts once.
    awk 'BEGIN { print 1000, 1, 1; for (i = 1; i <= 50000; i++) print 1000 + i, 1000 + i - 1, 1 }' > "$scratch/chain"
    [ "$(walk_table 1000 < "$scratch/chain" | head -n 1)" = 50001 ] || fail "chain: total $(walk_table 1000 < "$scratch/chain" | head -n 1), wanted 50001"
    printf '1000 1 1\n1001 1000 2\n1002 1001 4\n1001 1002 2\n1002 1001 4\n' > "$scratch/cycle"
    [ "$(walk_table 1000 < "$scratch/cycle" | head -n 1)" = 7 ] || fail "cycle: total $(walk_table 1000 < "$scratch/cycle" | head -n 1), wanted 7"
    [ "$(walk_table 1000 < "$scratch/cycle" | tail -n +2 | sort | tr '\n' ' ')" = "1001 1002 " ] || fail "cycle: descendants $(walk_table 1000 < "$scratch/cycle" | tail -n +2 | tr '\n' ' ')"
    echo "bounded --self-test: a chain of 50000, a cycle and a duplicate walked once each"

    # 3. A live tree that fans out into two hundred children under the wrapper itself:
    #    exit 0, and the peak is a positive figure.
    #
    #    **The children live for three seconds and not for a third of one**, and the
    #    difference is the whole case. The sampler ticks once a second, so a tree that is
    #    gone before the first tick leaves a peak of 0.00 and this case fails for a reason
    #    that is the machine's speed rather than the wrapper's behaviour — which is what it
    #    did on every CI runner from the session that wrote it until the ninth of September,
    #    while passing on the machine it was written on. A self-test whose verdict depends
    #    on losing a race is not a self-test.
    #    The ceiling is eight gibibytes and not one: two hundred shells that are alive
    #    when the sampler walks them cost 1.22 GiB of resident memory here, so the case as
    #    first written would now be killed by its own bound — which is the sampler working
    #    and the case's ceiling being a figure nobody had measured.
    "$self" --tree 8 --data 1 --nice 0 -- bash -c 'for i in $(seq 200); do sleep 3 & done; wait' \
        > "$scratch/fan.out" 2> "$scratch/fan.err"
    status=$?
    [ "$status" -eq 0 ] || fail "fan-out: exit $status: $(tail -n 1 "$scratch/fan.err")"
    grep -q 'bounded: exit 0 after [0-9]*s; peak [0-9]*\.[0-9]* GiB resident' "$scratch/fan.err" || fail "fan-out: $(tail -n 1 "$scratch/fan.err")"
    grep -q 'peak 0\.00 GiB' "$scratch/fan.err" && fail "fan-out: the peak is 0.00 GiB, so the sampler saw nothing: $(tail -n 1 "$scratch/fan.err")"
    echo "bounded --self-test: a live tree of 200 children: $(tail -n 1 "$scratch/fan.err" | sed 's/^bounded: //')"

    # 4. A child that holds 1.5 GiB resident under a ceiling of 1 GiB is killed by the ceiling —
    #    exit 137 and the line that names it — and not by the data limit, which is above it.
    if command -v python3 > /dev/null; then
        "$self" --tree 1 --data 3 --nice 0 -- env PYTHONDONTWRITEBYTECODE=1 python3 -c 'import time; b = b"x" * (1536 << 20); time.sleep(20)' \
            > "$scratch/ceiling.out" 2> "$scratch/ceiling.err"
        status=$?
        [ "$status" -eq 137 ] || fail "ceiling: exit $status, wanted 137: $(tail -n 1 "$scratch/ceiling.err")"
        grep -q 'KILLED BY THE TREE CEILING' "$scratch/ceiling.err" || fail "ceiling: $(tail -n 1 "$scratch/ceiling.err")"
        echo "bounded --self-test: a child over the ceiling was stopped: $(tail -n 1 "$scratch/ceiling.err" | cut -c1-110)…"
    else
        echo "bounded --self-test: NOT RUN — the ceiling case wants python3 to hold 1.5 GiB resident, and there is none" >&2
    fi

    # 5. A sampler that never returns: with the deadline at a second and the limit at three,
    #    the wrapper goes blind, stops the tree within a few seconds and names the reason.
    #    The stalled samplers and the leader's child outlive the case on purpose — a sampler stuck
    #    in the kernel is abandoned, never waited for — so the case runs in a subshell whose
    #    standard output and error are set with `exec` and its verdict comes back in a file. A
    #    redirection on the call would leave the outer descriptors saved in every forked sampler,
    #    and a caller reading this script through a pipe, as `cargo test` does, would wait out
    #    their sleeps, a minute after the last case had printed.
    (
        exec > /dev/null 2> "$scratch/blind.err" < /dev/null
        process_table() { sleep 60; }
        sample_deadline=1; blind_limit=3
        (
            exec 3>&1
            sleep 30 2>&1 1>&3 &
            wait $!
        ) &
        leader=$!
        started=$(date +%s)
        watch_tree "$leader" $(( 1024 * 1024 ))
        alive=$(kill -0 "$leader" 2>/dev/null && echo alive)
        echo "${blind:-sighted} $(( $(date +%s) - started )) ${alive:-stopped}" > "$scratch/blind.verdict"
    )
    read -r blind elapsed alive < "$scratch/blind.verdict" || fail "blind: the case left no verdict"
    [ "$blind" != sighted ] || fail "blind: the watch returned without going blind"
    [ "$alive" = stopped ] || fail "blind: the leader is still running after the watch stopped it"
    # Under the leader's own thirty seconds, which is when a watch that stopped nothing would return:
    # the three misses take about six seconds idle and twice that on a loaded machine.
    [ "$elapsed" -lt 25 ] || fail "blind: took ${elapsed}s to stop a tree whose sampler stalled"
    [ "$(grep -c 'did not return within' "$scratch/blind.err")" = 3 ] || fail "blind: $(cat "$scratch/blind.err")"
    echo "bounded --self-test: a stalled sampler stopped the tree in ${elapsed}s after 3 missed samples"

    # 6. A fork loop under a task limit of 64: the limit counts the user's tasks, which already
    #    number more than 64 on a working machine and fewer on a fresh runner, so the loop is
    #    refused at its first fork or within its first 64 — and it is bounded by its own count of
    #    128 as well, so a wrapper that failed to apply the limit costs 128 sleeping children for
    #    two seconds rather than a fork bomb. Exit 75 is the loop's own word that a fork was
    #    refused; the wrapper's last line must name the task limit. Root is exempt from
    #    RLIMIT_NPROC, so there the case cannot be run and says so.
    if [ "$(id -u)" = 0 ]; then
        echo "bounded --self-test: NOT RUN — root is exempt from RLIMIT_NPROC, so the task-limit case cannot be seen to hold" >&2
    elif command -v python3 > /dev/null; then
        "$self" --tasks 64 --data 1 --nice 0 -- env PYTHONDONTWRITEBYTECODE=1 python3 -c '
import os, sys, time
born = 0
try:
    for _ in range(128):
        if os.fork() == 0:
            time.sleep(2)
            os._exit(0)
        born += 1
except BlockingIOError as refusal:
    print(f"fork refused after {born} children: {refusal}", file=sys.stderr)
    sys.exit(75)
print(f"all {born} forks succeeded", file=sys.stderr)
' > "$scratch/tasks.out" 2> "$scratch/tasks.err"
        status=$?
        [ "$status" -eq 75 ] || fail "task limit: exit $status, wanted 75 (a refused fork): $(tail -n 2 "$scratch/tasks.err" | tr '\n' ' ')"
        grep -q 'STOPPED BY THE TASK LIMIT' "$scratch/tasks.err" || fail "task limit: $(tail -n 1 "$scratch/tasks.err")"
        echo "bounded --self-test: a fork loop under --tasks 64 was refused: $(grep -o 'fork refused after [0-9]* children' "$scratch/tasks.err")"
    else
        echo "bounded --self-test: NOT RUN — the task-limit case wants python3 for its fork loop, and there is none" >&2
    fi

    # 7. The lock, on a file of the case's own. A holder keeps it until the case lets it go: a `--lock`
    #    run queues behind it, passes its command's status through, and writes one line whose wait is
    #    at least a second — the calibration, since a wrapper that did not take the lock reads 0.0.
    #    A second run finds it free and is granted at its first look, `behind=-`; a third runs under
    #    `flock` on the same file and must finish rather than queue behind its own caller; and the lock
    #    is free afterwards.
    #    The queued line names its holder: the bare `flock`'s command from `/proc/locks`, and then a
    #    `--lock` holder's round from the file it leaves, the source `/proc/locks` cannot be.
    #    The holder releases a second after the run has said it queued, so the run's wait is at least
    #    that second however long it took to start.
    lock_case() { HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/lock.log" "$self" "$@"; }
    ( flock "$scratch/lock" sh -c ': > "$0"; '"$hold_until" "$scratch/held" ) &
    holder=$!
    appears "$scratch/held" "" "lock: the case's own holder never took its lock"
    lock_case --lock --round 7 --tree 12 --data 1 --nice 0 -- sh -c 'exit 3' > /dev/null 2> "$scratch/lock.err" &
    queued=$!
    appears "$scratch/lock.err" 'queued for the heavy-walk lock' "lock: the run behind the holder never said it queued"
    sleep 1
    : > "$scratch/held.go"
    wait "$queued"
    status=$?
    wait "$holder"
    [ "$status" -eq 3 ] || fail "lock: exit $status, wanted the command's 3: $(tail -n 1 "$scratch/lock.err")"
    grep -q 'queued for the heavy-walk lock' "$scratch/lock.err" || fail "lock: the wait was not said: $(cat "$scratch/lock.err")"
    lock_case --lock --round 7 --tree 12 --data 1 --nice 0 -- true > /dev/null 2>&1 || fail "lock: a free lock's run failed"
    timeout 60 flock "$scratch/lock" env HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/lock.log" \
        "$self" --lock --round 7 --tree 12 --data 1 --nice 0 -- true > /dev/null 2>&1 ||
        fail "lock: a run under its caller's flock did not finish (exit $?): it queued behind its own caller"
    flock -n "$scratch/lock" true || fail "lock: the lock is still held after every run ended"
    [ "$(wc -l < "$scratch/lock.log")" = 3 ] || fail "lock: $(wc -l < "$scratch/lock.log") lines logged, wanted 3: $(cat "$scratch/lock.log")"
    first_wait=$(sed -n '1s/.* wait=\([0-9.]*\)s .*/\1/p' "$scratch/lock.log")
    awk -v w="$first_wait" 'BEGIN { exit !(w >= 1.0) }' || fail "lock: the queued run logged wait=${first_wait}s, wanted at least a second: $(head -n 1 "$scratch/lock.log")"
    grep -q '^[0-9T:-]* batch=[^ ]* round=7 wait=[0-9.]*s hold=[0-9.]*s exit=3 peak=[0-9.]*GiB behind=flock_[^ ]* kind=large lane=1 cmd=sh -c exit 3 *$' "$scratch/lock.log" ||
        fail "lock: the line is not the shape the header states: $(head -n 1 "$scratch/lock.log")"
    for line in 2 3; do
        granted_at_once "$(sed -n "${line}p" "$scratch/lock.log")" ||
            fail "lock: run $line found the lock free or its caller's and still queued: $(sed -n "${line}p" "$scratch/lock.log")"
    done
    # And a suspend is on the line rather than inside its clocks (trap 164). The machine cannot be
    #    suspended here, so the reading stands in a file: a bare `flock` holds the lock while the
    #    run queues, the reading moves 4 s before the holder lets go, and the run's command moves
    #    it 9 800 s more — the line says `slept_queued=4.0s slept=9800.0s` before `cmd=`, which stays
    #    its last field. A run that moved nothing says neither.
    printf '1000\n' > "$scratch/slept"
    ( flock "$scratch/lock" sh -c ': > "$0"; '"$hold_until" "$scratch/held78" ) &
    holder=$!
    appears "$scratch/held78" "" "slept: the case's own holder never took its lock"
    HEAVY_WALK_SLEPT_FILE="$scratch/slept" HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/slept.log" \
        "$self" --lock --round 78 --tree 12 --data 1 --nice 0 -- sh -c 'printf "9805000\n" > "$0"' "$scratch/slept" > /dev/null 2> "$scratch/slept.err" &
    queued=$!
    appears "$scratch/slept.err" 'queued for the heavy-walk lock' "slept: the run behind the holder never said it queued"
    printf '5000\n' > "$scratch/slept"
    : > "$scratch/held78.go"
    wait "$queued" || fail "slept: the queued run failed: $(tail -n 1 "$scratch/slept.err")"
    wait "$holder"
    HEAVY_WALK_SLEPT_FILE="$scratch/slept" HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/slept.log" \
        "$self" --lock --round 79 --tree 12 --data 1 --nice 0 -- true > /dev/null 2>&1 || fail "slept: a run with no sleep in it failed"
    grep -q ' round=78 .* lane=1 slept_queued=4\.0s slept=9800\.0s cmd=sh -c ' "$scratch/slept.log" ||
        fail "slept: the slept run's line: $(grep ' round=78 ' "$scratch/slept.log")"
    if grep ' round=79 ' "$scratch/slept.log" | grep -q 'slept'; then
        fail "slept: a run the machine did not sleep through says it did: $(grep ' round=79 ' "$scratch/slept.log")"
    fi
    echo "bounded --self-test: a run the machine slept 4 s of its queue and 9800 s of its hold through says so before its command, and one it did not says nothing"
    HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/held.log" \
        "$self" --lock --round 77 --tree 12 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/held77" > /dev/null 2>&1 &
    holder=$!
    appears "$scratch/lock.holder" . "lock: the --lock holder never wrote its file"
    lock_case --lock --round 7 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/lock77.err" &
    queued=$!
    appears "$scratch/lock77.err" 'queued for the heavy-walk lock' "lock: the run behind a --lock holder never said it queued"
    : > "$scratch/held77.go"
    wait "$queued"
    wait "$holder"
    tail -n 1 "$scratch/lock.log" | grep -q ' behind=[^ ]*round=77_sh_-c' ||
        fail "lock: a run queued behind a --lock holder did not name its round: $(tail -n 1 "$scratch/lock.log")"
    [ -e "$scratch/lock.holder" ] && fail "lock: the holder's file outlived the holder: $(cat "$scratch/lock.holder")"
    echo "bounded --self-test: a run queued ${first_wait}s behind a holder, one found the lock free and one its caller's, each logged, each holder named"

    # 8. The lock stays with the wrapper (ADR 1674). A daemon planted inside a hold — a `sleep` the
    #    command starts and leaves running, as a build leaves `sccache`'s server — must not keep the
    #    lock once the wrapper has ended; the command must not have the lock's descriptor; `--held`
    #    must answer yes inside the hold, through the marker, and no outside it and in the daemon
    #    once the hold is over; and a `--lock` run nested inside a hold must run under it rather
    #    than queue behind its own ancestor, writing no line of its own.
    held_case() { HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/held8.log" "$self" "$@"; }
    held_case --held && fail "held: --held said yes outside any hold"
    held_case --lock --round 8 --tree 1 --data 1 --nice 0 -- sh -c '
        "$0" --held && echo yes > "$1.inside"
        ls -l /proc/$$/fd | grep -q "/lock\(\.lane2\)\{0,1\}\$" && echo yes > "$1.descriptor"
        (for _ in $(seq 200); do [ -e "$1.over" ] && break; sleep 0.1; done
         "$0" --held && echo yes > "$1.daemon"; : > "$1.asked"; exec sleep 30) > /dev/null 2>&1 < /dev/null &
        echo $! > "$1.pid"
        timeout 60 "$0" --lock --round 88 --tree 1 --data 1 --nice 0 -- true > /dev/null 2>&1 && echo yes > "$1.nested"
        exit 0
    ' "$self" "$scratch/held8" > /dev/null 2>&1 || fail "held: the hold's own run failed"
    daemon=$(cat "$scratch/held8.pid" 2>/dev/null)
    flock -n "$scratch/lock" true && flock -n "$scratch/lock.lane2" true; free=$?
    : > "$scratch/held8.over"
    appears "$scratch/held8.asked" "" "held: the daemon never asked --held"
    [ -n "$daemon" ] && kill "$daemon" 2>/dev/null
    [ "$free" -eq 0 ] || fail "held: a sleep the command left running kept the lock after the wrapper ended"
    [ -e "$scratch/held8.inside" ] || fail "held: --held said no inside a hold, so the marker is not read"
    [ -e "$scratch/held8.descriptor" ] && fail "held: the command was handed the lock's descriptor"
    [ -e "$scratch/held8.daemon" ] && fail "held: --held said yes in a daemon after the hold had ended"
    [ -e "$scratch/held8.nested" ] || fail "held: a --lock run inside a hold did not finish: it queued behind its own ancestor"
    [ "$(wc -l < "$scratch/held8.log")" = 1 ] || fail "held: $(wc -l < "$scratch/held8.log") lines logged for one hold and one nested run, wanted 1"
    echo "bounded --self-test: a daemon left by the command did not keep the lock; --held read the marker inside, no outside and none in the daemon; a nested --lock ran under its ancestor"

    # 8a. A lock the caller hands down is not handed on (ADR 7573). A bare `flock` of a file that is not
    #    the wrapper's lock — the orchestration's own lock file above a `--lock` run, or above a run with
    #    no `--lock` at all — opens a descriptor the wrapper does not recognise as a lane, and a daemon
    #    the command leaves running, as a build leaves `sccache`'s server, must still not keep that
    #    file's lock once the wrapper has returned. The case's own `sleep` is the daemon, and `flock -n`
    #    on the caller's file right after the return is the test; the daemon is asked for the
    #    descriptor too. `--held` under a bare `flock` of the lock itself, with no `--lock`, still answers
    #    yes from inside the command, which no longer has the descriptor.
    for mode in --lock none; do
        flags=
        [ "$mode" = none ] || flags="--lock --round 81"
        rm -f "$scratch/outer8a.pid"
        # shellcheck disable=SC2086 # `flags` is no words or two, by design
        HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/outer8a.log" timeout 60 flock "$scratch/outer8a" \
            "$self" $flags --tree 1 --data 1 --nice 0 -- \
            sh -c 'sleep 30 < /dev/null > /dev/null 2>&1 & echo $! > "$0"' "$scratch/outer8a.pid" > /dev/null 2>&1 ||
            fail "handed down ($mode): the run under its caller's flock failed"
        flock -n "$scratch/outer8a" true; free=$?
        daemon=$(cat "$scratch/outer8a.pid" 2>/dev/null)
        kept=
        [ -n "$daemon" ] && ls -l "/proc/$daemon/fd" 2>/dev/null | grep -q '/outer8a$' && kept=1
        [ -n "$daemon" ] && kill "$daemon" 2>/dev/null
        [ -n "$daemon" ] || fail "handed down ($mode): the command never left its daemon"
        [ "$free" -eq 0 ] || fail "handed down ($mode): a sleep the command left running kept its caller's flock after the wrapper returned"
        [ -z "$kept" ] || fail "handed down ($mode): the daemon was handed its caller's lock descriptor"
    done
    HEAVY_WALK_LOCK="$scratch/lock" HEAVY_WALK_LOG="$scratch/outer8a.log" timeout 60 flock "$scratch/lock" \
        "$self" --tree 1 --data 1 --nice 0 -- sh -c '"$0" --held' "$self" > /dev/null 2>&1 ||
        fail "handed down: --held said no inside a bare flock of the lock once the command no longer had its descriptor"
    echo "bounded --self-test: a daemon left under a caller's flock of another file, with --lock and without, kept neither the lock nor its descriptor; --held still read a bare flock of the lock"

    # 8b. A holder outside any walk is said as one (trap 131, ADR 7573). A bare `flock` hands its
    #    descriptor to a `sleep` and exits, which is the incident's shape: `/proc/locks` names a pid that
    #    is gone and no wrapper wrote a file, so the line said `unknown`. A large walk asked on that file
    #    must name the `sleep` by pid in a sentence of its own and in `behind=`, and be granted once the
    #    daemon is gone.
    rm -f "$scratch/stray8b.pid"
    flock "$scratch/stray8b" sh -c 'sleep 60 < /dev/null > /dev/null 2>&1 & echo $! > "$0"' "$scratch/stray8b.pid"
    daemon=$(cat "$scratch/stray8b.pid" 2>/dev/null)
    [ -n "$daemon" ] || fail "outside: the case's own daemon never started"
    HEAVY_WALK_LOCK="$scratch/stray8b" HEAVY_WALK_LOG="$scratch/stray8b.log" \
        "$self" --lock --round 82 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/stray8b.err" &
    queued=$!
    appears "$scratch/stray8b.err" 'queued for the heavy-walk lock' "outside: the run behind a stray holder never said it queued"
    kill "$daemon" 2>/dev/null
    wait "$queued" || fail "outside: the run behind a stray holder failed once the holder was gone: $(tail -n 1 "$scratch/stray8b.err")"
    grep -q "held by a process outside any walk: $daemon sleep" "$scratch/stray8b.err" ||
        fail "outside: the queue did not say its holder is outside any walk: $(cat "$scratch/stray8b.err")"
    grep -q " behind=held_by_a_process_outside_any_walk:_${daemon}_sleep " "$scratch/stray8b.log" ||
        fail "outside: the line does not name the stray holder: $(cat "$scratch/stray8b.log")"
    echo "bounded --self-test: a walk queued behind a daemon no walk holds said so, by pid and name, and was granted once it was gone"

    # 9. The two lanes, the gate and the side lane (ADRs 1684, 1869), on files of the case's own. A
    #    large walk, 91, holds the first lane, and a small walk asked beside it, 92, is granted the
    #    second at once. A clock run, 93, asked next waits for the first lane, and while it does:
    #    a large walk asked after it, 96, is not granted the first lane before the clock run has ended,
    #    though it looks five times as often (the calibration of the first lane's claim: without it, 96
    #    takes the lane its holder frees); a long run asked after it, 99, is not granted the second
    #    lane, and its ticket holds back nobody; and a small walk asked after both, 94, is granted the
    #    second lane when 92 frees it while 91 still holds the first (the calibration of the side lane:
    #    the gate as ADR 1684 built it grants 94 nothing until the clock run has ended, and a long
    #    ticket that held back the walks behind it grants 94 nothing either). Then 91 frees the
    #    first lane, the clock run takes it and the gate, and a small walk asked now, 95, is not
    #    granted the second lane when 94 frees it, but only once the clock run has ended. The clock
    #    run's own command finds both lanes held; each line names its kind, its lane and, for a
    #    queued run, whom it queued behind. 94 held the second lane past a ceiling lowered to nought
    #    while the clock run waited for it, and says so when it ends; 92, which ended before the clock
    #    run had the first lane, says nothing. A `--clock` with no `--lock`, and one inside a hold of
    #    a single lane, are refused.
    lane_case() { HEAVY_WALK_LOCK="$scratch/lane" HEAVY_WALK_LOG="$scratch/lane.log" "$self" "$@"; }
    starts_then_holds='date +%s%N > "$0.start"; '"$hold_until"
    lane_case --lock --round 91 --tree 12 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/lane91" > /dev/null 2>&1 &
    large=$!
    appears "$scratch/lane.holder" . "lanes: the large walk never took the first lane"
    HEAVY_WALK_SMALL_CEILING=0 lane_case --lock --round 92 --tree 1 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/lane92" > /dev/null 2> "$scratch/lane92.err" &
    small=$!
    appears "$scratch/lane.lane2.holder" . "lanes: the small walk never took the second lane"
    HEAVY_WALK_POLL=1 lane_case --lock --clock --round 93 --tree 1 --data 1 --nice 0 -- sh -c '
        flock -n "$1" true || echo held > "$0.1"; flock -n "$1.lane2" true || echo held > "$0.2"
        sleep 1; date +%s%N > "$0.end"' "$scratch/clock" "$scratch/lane" > /dev/null 2> "$scratch/clock.err" &
    timed=$!
    appears "$scratch/clock.err" 'queued for the heavy-walk lock (lane 1' "lanes: the clock run never queued for the first lane"
    HEAVY_WALK_POLL=0.2 lane_case --lock --round 96 --tree 12 --data 1 --nice 0 -- sh -c 'date +%s%N > "$0"' "$scratch/late96" > /dev/null 2> "$scratch/late96.err" &
    owed=$!
    appears "$scratch/late96.err" 'queued for the heavy-walk lock' "lanes: the large walk asked behind a waiting clock run never queued"
    lane_case --lock --long --round 99 --data 1 --nice 0 -- sh -c 'date +%s%N > "$0"' "$scratch/late99" > /dev/null 2> "$scratch/late99.err" &
    held_long=$!
    appears "$scratch/late99.err" 'a clock run waits for the second lane' "lanes: the long run asked behind a waiting clock run never queued at the turn"
    HEAVY_WALK_SMALL_CEILING=0 lane_case --lock --round 94 --tree 1 --data 1 --nice 0 -- sh -c "$starts_then_holds" "$scratch/lane94" > /dev/null 2> "$scratch/lane94.err" &
    side=$!
    appears "$scratch/lane94.err" 'queued for the heavy-walk lock' "lanes: the small walk asked behind a waiting clock run never queued"
    : > "$scratch/lane92.go"
    appears "$scratch/lane94.start" '' "lanes: a small walk asked while a clock run waited for the first lane was not granted the second when it freed"
    [ -e "$scratch/clock.end" ] && fail "lanes: the clock run ended before the side lane's walk was granted, so the case did not test the side lane"
    : > "$scratch/lane91.go"
    appears "$scratch/lane.gate.holder" . "lanes: the clock run never took the first lane and the gate when the large walk freed it"
    lane_case --lock --round 95 --tree 1 --data 1 --nice 0 -- sh -c 'date +%s%N > "$0"' "$scratch/late" > /dev/null 2> "$scratch/late.err" &
    late=$!
    appears "$scratch/late.err" 'a clock run holds the gate' "lanes: the walk asked behind a clock run holding the first lane never queued at the gate"
    sleep 1
    : > "$scratch/lane94.go"
    wait "$large" "$small" "$timed" "$owed" "$held_long" "$side" "$late"
    lane_line() { grep " round=$1 " "$scratch/lane.log"; }
    lane_line 91 | grep -q ' kind=large lane=1 ' || fail "lanes: the large walk's line: $(lane_line 91)"
    lane_line 92 | grep -q ' kind=small lane=2 ' && granted_at_once "$(lane_line 92)" ||
        fail "lanes: a small walk beside a large one was not granted the second lane at once: $(lane_line 92)"
    lane_line 93 | grep -q ' behind=[^ ]*round=91[^ ]* kind=clock lane=1+2 ' || fail "lanes: the clock run's line: $(lane_line 93)"
    lane_line 94 | grep -q ' kind=small lane=2 ' || fail "lanes: the side lane's walk: $(lane_line 94)"
    clock_end=$(cat "$scratch/clock.end" 2>/dev/null)
    for walk in late late96 late99; do
        late_start=$(cat "$scratch/$walk" 2>/dev/null)
        [ -n "$clock_end" ] && [ -n "$late_start" ] && [ "$late_start" -ge "$clock_end" ] ||
            fail "lanes: a walk asked while a clock run waited ($walk) was granted a lane before the clock run ended (${late_start:-never} against ${clock_end:-never} ns)"
    done
    lane_line 95 | grep -q ' behind=[^ ]*round=93[^ ]* kind=small lane=[12] ' || fail "lanes: the walk asked behind a clock run holding the gate does not name it: $(lane_line 95)"
    lane_line 99 | grep -q ' kind=long lane=2 ' || fail "lanes: the long run asked behind a clock run: $(lane_line 99)"
    lane_line 96 | grep -q ' behind=[^ ]*round=93[^ ]* kind=large lane=1 ' || fail "lanes: the large walk asked behind a clock run owed the first lane does not name it: $(lane_line 96)"
    [ -e "$scratch/clock.1" ] && [ -e "$scratch/clock.2" ] || fail "lanes: the clock run's command found a lane free under it"
    grep -q 'past the 0 s a small walk is stated to end within, and a clock run waited [0-9]* s of it' "$scratch/lane94.err" ||
        fail "lanes: the side lane's walk held the second lane while the clock run waited for it and did not say so: $(cat "$scratch/lane94.err")"
    grep -q 'stated to end within' "$scratch/lane92.err" && fail "lanes: a small walk that ended before the clock run held the first lane said it cost the clock run: $(cat "$scratch/lane92.err")"
    lane_case --clock --tree 1 --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "lanes: --clock without --lock exited $status, wanted 64"
    lane_case --lock --round 97 --tree 1 --data 1 --nice 0 -- "$self" --lock --clock --round 98 --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "lanes: a --clock run inside a hold of one lane exited $status, wanted 64"
    flock -n "$scratch/lane" true && flock -n "$scratch/lane.lane2" true && flock -n "$scratch/lane.gate" true && flock -n "$scratch/lane.first" true ||
        fail "lanes: a lane, the first lane's claim or the gate is still held after every run ended"
    [ -e "$scratch/lane.first.holder" ] || [ -e "$scratch/lane.gate.holder" ] && fail "lanes: the clock run's holder files outlived it"
    echo "bounded --self-test: a small walk ran beside a large one; a clock run waited $(lane_line 93 | sed 's/.* wait=\([0-9.]*s\) .*/\1/') for both lanes, a small walk took the second while it waited for the first past a long run's earlier ask, and the walks asked for the first lane, for the second as a long run, or behind its grant, ran after it; --clock alone and inside one lane refused"

    # 10. A build inside the hold (ADR 1710), with a `cargo` of the case's own first on the path: it
    #     writes its arguments, whether `--held` says yes and whether it was handed a lane's
    #     descriptor. Two builds run in their order, under the hold and without a descriptor, before
    #     the command, which sees both; the line's `cmd=` is the command's. A build that fails ends
    #     the run with its status, and its command never starts.
    mkdir -p "$scratch/bin"
    printf '%s\n' '#!/usr/bin/env bash' \
        '[ "$1" = build ] || exit 64; shift' 'echo "build $*" >> "$BUILD_CASE_LOG"' \
        '"$BUILD_CASE_SELF" --held && echo "held $*" >> "$BUILD_CASE_LOG"' \
        'ls -l /proc/$$/fd | grep -q "/build\(\.lane2\)\{0,1\}\$" && echo "descriptor $*" >> "$BUILD_CASE_LOG"' \
        'case "$*" in *fails*) exit 101 ;; esac' > "$scratch/bin/cargo"
    chmod +x "$scratch/bin/cargo"
    build_case() {
        PATH="$scratch/bin:$PATH" BUILD_CASE_LOG="$scratch/build.calls" BUILD_CASE_SELF="$self" \
            HEAVY_WALK_LOCK="$scratch/build" HEAVY_WALK_LOG="$scratch/build.log" "$self" "$@"
    }
    build_case --lock --round 101 --tree 1 --data 1 --nice 0 --build '--profile gates -p first --bins' --build '-p second' \
        -- sh -c 'cp "$0" "$0.seen"' "$scratch/build.calls" > /dev/null 2> "$scratch/build.err" ||
        fail "build: a run whose builds succeeded exited $?: $(tail -n 3 "$scratch/build.err")"
    [ "$(cat "$scratch/build.calls.seen" 2>/dev/null)" = "$(printf '%s\n' 'build --profile gates -p first --bins' 'held --profile gates -p first --bins' 'build -p second' 'held -p second')" ] ||
        fail "build: the builds did not run in order, under the hold and without a lane, before the command: $(cat "$scratch/build.calls" 2>/dev/null)"
    grep -q ' round=101 .* exit=0 .* cmd=sh -c cp ' "$scratch/build.log" || fail "build: the line does not name the command: $(cat "$scratch/build.log")"
    build_case --lock --round 102 --tree 1 --data 1 --nice 0 --build 'fails' -- touch "$scratch/build.ran" > /dev/null 2> "$scratch/build.err"
    status=$?
    [ "$status" -eq 101 ] || fail "build: a failed build's run exited $status, wanted the build's 101"
    [ -e "$scratch/build.ran" ] && fail "build: the command ran after its build failed"
    grep -q 'failed (exit 101) inside the hold, so the command was not started' "$scratch/build.err" || fail "build: the refusal was not said: $(tail -n 2 "$scratch/build.err")"
    grep -q ' round=102 .* exit=101 ' "$scratch/build.log" || fail "build: the failed run's line: $(cat "$scratch/build.log")"
    echo "bounded --self-test: two builds ran in order inside the hold, without a lane, before their command; a failed build ended its run with exit 101 and the command unstarted"

    # 11. A long run is pinned to the second lane (ADR 1756), on files of the case's own. A long run
    #     takes the second lane; a second long run asked beside it finds the first lane free and must
    #     not take it, but queue behind the first long run; a small walk asked while it queues is
    #     granted the first lane at once and ends before either long run is released. Calibrated by
    #     the first lane itself: while the second long run queues, the case takes the first lane with
    #     `flock -n`, which fails if that run took it — the defect this kind exists to prevent, and
    #     what the run did when it was a small walk. Each line names `kind=long lane=2`. `--long`
    #     with no `--lock`, beside `--clock`, above the second lane's 6 GiB, inside a hold of the
    #     first lane and under a bare `flock` of it are refused.
    long_case() { HEAVY_WALK_LOCK="$scratch/long" HEAVY_WALK_LOG="$scratch/long.log" "$self" "$@"; }
    long_case --lock --long --round 111 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/long111" > /dev/null 2>&1 &
    first_long=$!
    appears "$scratch/long.lane2.holder" . "long: the first long run never took the second lane"
    long_case --lock --long --round 112 --data 1 --nice 0 -- sh -c 'date +%s%N > "$0"' "$scratch/long112" > /dev/null 2> "$scratch/long112.err" &
    second_long=$!
    appears "$scratch/long112.err" 'queued for the heavy-walk lock (lane 2' "long: the second long run never queued for the second lane, so it took the first"
    flock -n "$scratch/long" true || fail "long: the second long run took the first lane while the second was held"
    long_case --lock --round 113 --tree 1 --data 1 --nice 0 -- true > /dev/null 2>&1 || fail "long: the small walk beside two long runs failed"
    [ -e "$scratch/long112" ] && fail "long: the second long run ran before the first was released"
    : > "$scratch/long111.go"
    wait "$first_long" "$second_long"
    long_line() { grep " round=$1 " "$scratch/long.log"; }
    long_line 111 | grep -q ' kind=long lane=2 ' || fail "long: the first long run's line: $(long_line 111)"
    long_line 112 | grep -q ' behind=[^ ]*round=111[^ ]* kind=long lane=2 ' || fail "long: the second long run's line does not name the first: $(long_line 112)"
    long_line 113 | grep -q ' kind=small lane=1 ' && granted_at_once "$(long_line 113)" ||
        fail "long: a small walk beside a long run was not granted the first lane at once: $(long_line 113)"
    long_case --long --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "long: --long without --lock exited $status, wanted 64"
    long_case --lock --long --clock --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "long: --long beside --clock exited $status, wanted 64"
    long_case --lock --long --tree 12 --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "long: --long --tree 12 exited $status, wanted 64"
    long_case --lock --round 114 --tree 12 --data 1 --nice 0 -- "$self" --lock --long --round 115 --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "long: a --long run inside a hold of the first lane exited $status, wanted 64"
    long_case --lock --round 116 --tree 1 --data 1 --nice 0 -- "$self" --lock --long --round 117 --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 0 ] || fail "long: a --long run inside a hold of the second lane exited $status, wanted 0"
    timeout 60 flock "$scratch/long" env HEAVY_WALK_LOCK="$scratch/long" HEAVY_WALK_LOG="$scratch/long.log" \
        "$self" --lock --long --round 118 --data 1 --nice 0 -- true > /dev/null 2>&1; status=$?
    [ "$status" -eq 64 ] || fail "long: a --long run under a bare flock of the first lane exited $status, wanted 64"
    flock -n "$scratch/long" true && flock -n "$scratch/long.lane2" true && flock -n "$scratch/long.gate" true ||
        fail "long: a lane or the gate is still held after every run ended"
    echo "bounded --self-test: a second long run queued $(long_line 112 | sed 's/.* wait=\([0-9.]*s\) .*/\1/') for the second lane with the first free, and a small walk took the first beside them at once; --long alone, with --clock, above 6 GiB, inside the first lane and under its flock refused"

    # 12. A clock run behind a long run (ADR 1756), on files of the case's own. A long run holds the
    #     second lane. A clock run asked next waits for it holding the clock turn and not the gate, so
    #     a small walk asked while it waits is granted the first lane at once — the calibration, since
    #     a clock run that took the gate first stops that walk until the long run ends. A second long
    #     run asked while the clock run waits is not granted the second lane when the first frees it,
    #     but only once the clock run has ended.
    turn_case() { HEAVY_WALK_LOCK="$scratch/turn" HEAVY_WALK_LOG="$scratch/turn.log" "$self" "$@"; }
    turn_case --lock --long --round 121 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/turn121" > /dev/null 2>&1 &
    first_long=$!
    appears "$scratch/turn.lane2.long" . "turn: the long run never marked the second lane"
    turn_case --lock --clock --round 122 --tree 1 --data 1 --nice 0 -- sh -c 'sleep 1; date +%s%N > "$0"' "$scratch/turn122" > /dev/null 2> "$scratch/turn122.err" &
    timed=$!
    appears "$scratch/turn122.err" 'held by a long run' "turn: the clock run never said it waits for the long run"
    turn_case --lock --round 123 --tree 1 --data 1 --nice 0 -- true > /dev/null 2>&1 || fail "turn: the small walk beside a waiting clock run failed"
    granted_at_once "$(grep ' round=123 ' "$scratch/turn.log")" ||
        fail "turn: a small walk asked while a clock run waited for a long run was not granted the first lane at once: $(grep ' round=123 ' "$scratch/turn.log")"
    turn_case --lock --long --round 124 --data 1 --nice 0 -- sh -c 'date +%s%N > "$0"' "$scratch/turn124" > /dev/null 2> "$scratch/turn124.err" &
    second_long=$!
    appears "$scratch/turn124.err" 'a clock run waits for the second lane' "turn: the long run asked behind a waiting clock run never queued at the turn"
    : > "$scratch/turn121.go"
    wait "$first_long" "$timed" "$second_long"
    clock_end=$(cat "$scratch/turn122" 2>/dev/null) late_start=$(cat "$scratch/turn124" 2>/dev/null)
    [ -n "$clock_end" ] && [ -n "$late_start" ] && [ "$late_start" -ge "$clock_end" ] ||
        fail "turn: a long run asked while a clock run waited took the second lane before the clock run ended (${late_start:-never} against ${clock_end:-never} ns)"
    grep ' round=122 ' "$scratch/turn.log" | grep -q ' behind=[^ ]*round=121[^ ]* kind=clock lane=1+2 ' ||
        fail "turn: the clock run's line does not name the long run: $(grep ' round=122 ' "$scratch/turn.log")"
    [ -e "$scratch/turn.lane2.long" ] && fail "turn: the long run's mark outlived it"
    flock -n "$scratch/turn" true && flock -n "$scratch/turn.lane2" true && flock -n "$scratch/turn.gate" true && flock -n "$scratch/turn.clock" true ||
        fail "turn: a lane, the gate or the clock turn is still held after every run ended"
    echo "bounded --self-test: a clock run waited $(grep ' round=122 ' "$scratch/turn.log" | sed 's/.* wait=\([0-9.]*s\) .*/\1/') for a long run without stopping the first lane, where a small walk ran at once, and the long run asked behind it ran after it"

    # 13. A walk's grant follows its ask (ADR 1790), on files of the case's own. A large walk holds the
    #     first lane and a small one the second. Two small walks, 133 and 134, ask in that order and
    #     look at their lanes every two seconds; the second lane is freed and a third, 135, asks at once
    #     and looks every half second, so the freed lane is under the last ask's look while the earlier
    #     two sleep — the race a poll without order loses, and the calibration: with the queue's look
    #     planted out, 135 took the lane first. 133 must be granted the second lane, 134 once 133 ends
    #     and 135 once 134 ends, and 135's line names an earlier ask. Then a large walk asks for the
    #     first lane, still held, and a small walk asked after it is granted the second at once: an
    #     earlier ask holds back only the lanes it takes. No ticket outlives its walk.
    order_case() { HEAVY_WALK_LOCK="$scratch/order" HEAVY_WALK_LOG="$scratch/order.log" "$self" "$@"; }
    order_case --lock --round 131 --tree 12 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/order131" > /dev/null 2>&1 &
    first_holder=$!
    appears "$scratch/order.holder" . "order: the large walk never took the first lane"
    order_case --lock --round 132 --tree 1 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/order132" > /dev/null 2>&1 &
    second_holder=$!
    appears "$scratch/order.lane2.holder" . "order: the small walk never took the second lane"
    starts_then_holds='date +%s%N > "$0.start"; '"$hold_until"
    for walk in 133 134; do
        HEAVY_WALK_POLL=2 order_case --lock --round "$walk" --tree 1 --data 1 --nice 0 -- sh -c "$starts_then_holds" "$scratch/order$walk" \
            > /dev/null 2> "$scratch/order$walk.err" &
        eval "order_pid_$walk=\$!"
        appears "$scratch/order$walk.err" 'queued for the heavy-walk lock' "order: walk $walk never said it queued"
    done
    : > "$scratch/order132.go"
    wait "$second_holder"
    order_case --lock --round 135 --tree 1 --data 1 --nice 0 -- sh -c "$starts_then_holds" "$scratch/order135" \
        > /dev/null 2> "$scratch/order135.err" &
    order_pid_135=$!
    for _ in $(seq 600); do
        { [ -e "$scratch/order135.start" ] || grep -q 'queued for the heavy-walk lock' "$scratch/order135.err" 2>/dev/null; } && break
        sleep 0.1
    done
    # Only the second lane is free to them, so one walk at a time holds it: the one started and not
    # yet released is the one granted.
    for walk in 133 134 135; do
        granted=
        for _ in $(seq 600); do
            for any in 133 134 135; do
                [ -e "$scratch/order$any.start" ] && [ ! -e "$scratch/order$any.go" ] && granted=$any
            done
            [ -n "$granted" ] && break
            sleep 0.1
        done
        [ -n "$granted" ] || fail "order: no walk was granted the second lane, which walk $walk was owed"
        [ "$granted" = "$walk" ] || fail "order: walk $granted was granted the second lane while walk $walk, which asked before it, still waited"
        : > "$scratch/order$walk.go"
    done
    wait "$order_pid_133" "$order_pid_134" "$order_pid_135"
    order_case --lock --round 136 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/order136.err" &
    large=$!
    appears "$scratch/order136.err" 'queued for the heavy-walk lock' "order: the large walk behind the first lane's holder never queued"
    order_case --lock --round 137 --tree 1 --data 1 --nice 0 -- true > /dev/null 2>&1 || fail "order: the small walk behind a waiting large one failed"
    : > "$scratch/order131.go"
    appears "$scratch/order.log" ' round=136 ' "order: the large walk was never granted the first lane its holder freed"
    wait "$first_holder" "$large"
    order_line() { grep " round=$1 " "$scratch/order.log"; }
    for walk in 133 134 135; do
        order_line "$walk" | grep -q ' kind=small lane=2 ' || fail "order: walk $walk's line: $(order_line "$walk")"
    done
    order_line 135 | grep -q ' behind=[^ ]*round=13[34]' || fail "order: the last ask's line does not name the asks ahead of it: $(order_line 135)"
    granted_at_once "$(order_line 137)" && order_line 137 | grep -q ' kind=small lane=2 ' ||
        fail "order: a small walk behind a large walk's ask was not granted the free second lane at once: $(order_line 137)"
    order_line 136 | grep -q ' kind=large lane=1 ' || fail "order: the large walk's line: $(order_line 136)"
    [ -s "$scratch/order.queue" ] && fail "order: a ticket outlived its walk: $(cat "$scratch/order.queue")"
    echo "bounded --self-test: three small walks were granted the second lane in the order they asked, the last asked when the lane was free; a large walk's ask held back the first lane only"

    # 14. A wait that ends before a grant is a line (ADR 1790), on files of the case's own. A large walk
    #     holds the first lane. A large walk queued behind it and stopped with TERM leaves a line with
    #     its wrapper's 143, `hold=0.0s` and `lane=-`, and takes its ticket with it. A clock run queued
    #     behind the same holder, in the kernel, and stopped with TERM leaves its line while the holder
    #     still holds — the calibration, since a `flock` in the foreground held back the trap until the
    #     grant and the run then ended on no line. A walk killed with KILL writes nothing and leaves its
    #     ticket, a walk suspended with STOP keeps its own, and the walk asked after both is granted the
    #     lane when the holder ends all the same; the suspended one, continued, is granted it next.
    stop_lock="$scratch/stop" stop_log="$scratch/stop.log"
    HEAVY_WALK_LOCK=$stop_lock HEAVY_WALK_LOG=$stop_log "$self" --lock --round 141 --tree 12 --data 1 --nice 0 -- sh -c "$hold_until" "$scratch/stop141" > /dev/null 2>&1 &
    stop_holder=$!
    appears "$scratch/stop.holder" . "stop: the holder never took the first lane"
    HEAVY_WALK_LOCK=$stop_lock HEAVY_WALK_LOG=$stop_log "$self" --lock --round 142 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/stop142.err" &
    stopped=$!
    appears "$scratch/stop142.err" 'queued for the heavy-walk lock' "stop: the walk behind the holder never queued"
    kill -TERM "$stopped"
    wait "$stopped"; status=$?
    [ "$status" -eq 143 ] || fail "stop: a walk stopped while it queued exited $status, wanted 143"
    grep ' round=142 ' "$stop_log" | grep -q ' hold=0\.0s exit=143 .* behind=[^ ]*round=141[^ ]* kind=large lane=- cmd=true' ||
        fail "stop: a walk stopped while it queued left no line, or not this one: $(cat "$stop_log" 2>/dev/null)"
    grep -q "^$stopped " "$scratch/stop.queue" && fail "stop: the stopped walk's ticket outlived it: $(cat "$scratch/stop.queue")"
    HEAVY_WALK_LOCK=$stop_lock HEAVY_WALK_LOG=$stop_log "$self" --lock --clock --round 143 --tree 1 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/stop143.err" &
    stopped=$!
    appears "$scratch/stop143.err" 'queued for the heavy-walk lock (lane 1' "stop: the clock run behind the holder never queued for the first lane"
    kill -TERM "$stopped"
    appears "$stop_log" ' round=143 ' "stop: a clock run stopped while it waited in the kernel left no line"
    grep -q ' round=141 ' "$stop_log" && fail "stop: a clock run stopped while it waited in the kernel wrote its line only once the holder had ended, so the trap waited for the grant"
    wait "$stopped"; status=$?
    [ "$status" -eq 143 ] || fail "stop: a clock run stopped while it queued exited $status, wanted 143"
    grep ' round=143 ' "$stop_log" | grep -q ' hold=0\.0s exit=143 .* kind=clock lane=- cmd=true' || fail "stop: the clock run's line: $(grep ' round=143 ' "$stop_log")"
    flock -n "$scratch/stop.lane2" true && flock -n "$scratch/stop.gate" true && flock -n "$scratch/stop.first" true && flock -n "$scratch/stop.clock" true ||
        fail "stop: the stopped clock run left the second lane, the gate, the first lane's claim or the clock turn held"
    [ -e "$scratch/stop.first.holder" ] && fail "stop: the stopped clock run's claim on the first lane outlived it: $(cat "$scratch/stop.first.holder")"
    HEAVY_WALK_LOCK=$stop_lock HEAVY_WALK_LOG=$stop_log "$self" --lock --round 144 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/stop144.err" &
    stopped=$!
    appears "$scratch/stop144.err" 'queued for the heavy-walk lock' "stop: the walk to be killed never queued"
    kill -KILL "$stopped"
    wait "$stopped" 2>/dev/null
    grep -q "^$stopped " "$scratch/stop.queue" || fail "stop: a walk killed with KILL left no ticket, so the case does not test its drop"
    HEAVY_WALK_LOCK=$stop_lock HEAVY_WALK_LOG=$stop_log "$self" --lock --round 145 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/stop145.err" &
    suspended=$!
    appears "$scratch/stop145.err" 'queued for the heavy-walk lock' "stop: the walk to be suspended never queued"
    kill -STOP "$suspended"
    HEAVY_WALK_LOCK=$stop_lock HEAVY_WALK_LOG=$stop_log "$self" --lock --round 146 --tree 12 --data 1 --nice 0 -- true > /dev/null 2> "$scratch/stop146.err" &
    after=$!
    appears "$scratch/stop146.err" 'queued for the heavy-walk lock' "stop: the walk after the killed and the suspended one never queued"
    : > "$scratch/stop141.go"
    appears "$stop_log" ' round=146 ' "stop: the walk asked after a killed and a suspended one was never granted the lane, so a ticket of theirs held it back"
    kill -CONT "$suspended"
    appears "$stop_log" ' round=145 ' "stop: the suspended walk, continued, was never granted the lane"
    wait "$stop_holder" "$after" "$suspended"; status=$?
    [ "$status" -eq 0 ] || fail "stop: the suspended walk exited $status"
    grep ' round=146 ' "$stop_log" | grep -q ' kind=large lane=1 ' || fail "stop: the walk asked after a killed one: $(grep ' round=146 ' "$stop_log")"
    grep ' round=145 ' "$stop_log" | grep -q ' kind=large lane=1 ' || fail "stop: the suspended walk: $(grep ' round=145 ' "$stop_log")"
    grep -q ' round=144 ' "$stop_log" && fail "stop: a walk killed with KILL wrote a line, which it cannot"
    [ -s "$scratch/stop.queue" ] && fail "stop: a ticket outlived its walk: $(cat "$scratch/stop.queue")"
    echo "bounded --self-test: a walk and a clock run stopped while they queued each left a line with lane=- at once; a killed and a suspended walk's tickets held back nobody"

    # 15. The caller's standard input is the command's (trap 207, ADR 2044): two lines piped into the
    #     wrapper are the two lines `cat` prints, in order. Without the subshell's `<&0`, bash hands
    #     the asynchronous list `/dev/null`, and this case reads nothing.
    printf 'the first line of the pipe\nthe second\n' | "$self" --tree 1 --data 1 --nice 0 -- cat \
        > "$scratch/stdin.out" 2> "$scratch/stdin.err"
    status=$?
    [ "$status" -eq 0 ] || fail "stdin: exit $status: $(tail -n 1 "$scratch/stdin.err")"
    [ "$(tr '\n' '|' < "$scratch/stdin.out")" = 'the first line of the pipe|the second|' ] ||
        fail "stdin: the command read \"$(tr '\n' '|' < "$scratch/stdin.out")\" of a two-line pipe"
    echo "bounded --self-test: a two-line pipe into the wrapper was the command's standard input, both lines in order"

    # 16. Many waiting walks do not keep a clock run out (ADR 9933), on files of the case's own. A
    #     large walk holds the first lane and thirty more wait for it, each looking twice a second. A
    #     clock run asked behind them is granted both lanes once the holder ends: a waiter that holds
    #     the gate shared while it queues for the queue's lock overlaps the next one, so that the gate
    #     is never free, the clock run never looks, and nobody else is granted the lane it is owed. The
    #     wait is bounded at a minute, against a grant in seconds.
    crowd_case() { HEAVY_WALK_LOCK="$scratch/crowd" HEAVY_WALK_LOG="$scratch/crowd.log" "$self" --lock --data 1 --nice 0 "$@"; }
    crowd_case --round 161 --tree 12 -- sh -c "$hold_until" "$scratch/crowd161" > /dev/null 2>&1 &
    crowd_holder=$!
    appears "$scratch/crowd.holder" . "crowd: the holder never took the first lane"
    crowd=
    for waiter in $(seq 30); do
        HEAVY_WALK_LOCK="$scratch/crowd" HEAVY_WALK_LOG="$scratch/crowd.log" "$self" --lock --data 1 --nice 0 --round 162 --tree 12 -- true \
            > /dev/null 2> "$scratch/crowd162.$waiter.err" &
        crowd="$crowd $!"
    done
    trap 'kill $crowd 2>/dev/null; rm -rf "$scratch"' EXIT
    for waiter in $(seq 30); do
        appears "$scratch/crowd162.$waiter.err" 'queued for the heavy-walk lock' "crowd: a waiting walk never queued"
    done
    crowd_case --clock --round 163 --tree 1 -- sh -c ': > "$0"' "$scratch/crowd163" > /dev/null 2> "$scratch/crowd163.err" &
    crowd_clock=$!
    trap 'kill $crowd "$crowd_clock" 2>/dev/null; rm -rf "$scratch"' EXIT
    appears "$scratch/crowd.first.holder" . "crowd: the clock run never claimed the first lane"
    : > "$scratch/crowd161.go"
    released_ms=$(now_ms)
    appears "$scratch/crowd163" '' "crowd: a clock run behind thirty waiting walks was not granted the lanes within a minute of the first one's end"
    granted_ms=$(( $(now_ms) - released_ms ))
    wait "$crowd_clock"
    # shellcheck disable=SC2086
    kill $crowd 2>/dev/null
    # shellcheck disable=SC2086
    wait $crowd "$crowd_holder"
    trap 'rm -rf "$scratch"' EXIT
    grep ' round=163 ' "$scratch/crowd.log" | grep -q ' kind=clock lane=1+2 ' || fail "crowd: the clock run's line: $(grep ' round=163 ' "$scratch/crowd.log")"
    echo "bounded --self-test: a clock run behind thirty waiting walks had both lanes $(seconds "$granted_ms") s after the first was free"

    # 17. A process that ends between being found and being read is no error to print (ADR 9933). The
    #     pid is of a child that has ended and been waited for.
    true & gone=$!
    wait "$gone"
    said=$( { inside_a_walk "$gone"; proc_start "$gone" ended; lock_holder "$scratch/crowd" > /dev/null; } 2>&1 )
    [ -z "$said" ] || fail "gone: a process that had ended was reported as an error: $said"
    echo "bounded --self-test: a holder that has just ended is read without a word"

    echo "bounded --self-test: every case holds"
    exit 0
fi

[ $# -gt 0 ] || usage
case "$shards" in ''|*[!0-9]*|0) echo "bounded: --shards wants a positive integer" >&2; exit 64 ;; esac

cores=$(nproc)
threads=$(( cores / shards ))
[ "$threads" -ge 1 ] || threads=1
# A walk's peak is the documents in flight, one a thread (ADR 0798), so the lanes' ceilings and the
# kind a walk declares were measured at the merge's four threads (ADR 1698). A locked run takes that
# figure rather than the machine's cores: a small walk at 24 threads is not the walk its kind priced,
# and the rule line no longer has to spell the four for the run to be the one it declared (ADR 1766).
[ -n "$take_lock" ] && threads=$locked_threads
if [ -z "$data_gib" ]; then
    data_gib=$(( walk_budget_gib / shards ))
    [ "$data_gib" -ge 1 ] || data_gib=1
fi
case "$data_gib" in ''|*[!0-9]*|0) echo "bounded: --data wants a positive integer of GiB" >&2; exit 64 ;; esac
if [ "$data_gib" -gt "$round_share_gib" ] && [ -z "$tree_gib" ]; then
    echo "bounded: --data $data_gib GiB is above a round's share of $round_share_gib, and no --tree ceiling was given — see the header for 2026-09-02, when exactly this invocation took the machine down; pass --tree as well, or a smaller --data" >&2
    exit 64
fi
# Rule 3 of the header: a run without a tree ceiling is not started by omission. A long run's
# default is the second lane's ceiling, the only lane it takes.
if [ -z "$tree_gib" ]; then
    if [ -n "$long" ]; then tree_gib=$small_lane_gib; else tree_gib=$round_share_gib; fi
fi
case "$tree_gib" in ''|*[!0-9]*|0) echo "bounded: --tree wants a positive integer of GiB" >&2; exit 64 ;; esac
case "$tasks" in ''|*[!0-9]*|0) echo "bounded: --tasks wants a positive integer" >&2; exit 64 ;; esac
if [ -n "$clock" ] && [ -z "$take_lock" ]; then
    echo "bounded: --clock declares how a run takes the heavy-walk lock, and this run takes none; pass --lock as well" >&2
    exit 64
fi
if [ -n "$long" ] && [ -z "$take_lock" ]; then
    echo "bounded: --long declares how a run takes the heavy-walk lock, and this run takes none; pass --lock as well" >&2
    exit 64
fi
if [ -n "$long" ] && [ -n "$clock" ]; then
    echo "bounded: --long and --clock together: a clock run takes both lanes for a time it measures, a long run one lane for a time it chooses; a campaign is not timed, so declare --long" >&2
    exit 64
fi
if [ -n "$long" ] && [ "$tree_gib" -gt "$small_lane_gib" ]; then
    echo "bounded: --long holds the second lane, whose ceiling is $small_lane_gib GiB, and this run asks --tree $tree_gib; a run that needs more is a large walk on the first lane and does not declare --long (ADR 1756)" >&2
    exit 64
fi
# The run's kind, which decides its lanes (the lock's section above): what it declared, never what it
# turns out to peak at, because the lane is granted before the walk starts.
if [ -n "$long" ]; then kind=long
elif [ -n "$clock" ]; then kind=clock
elif [ "$tree_gib" -le "$small_lane_gib" ]; then kind=small
else kind=large
fi
if [ "$tasks" -gt "$task_budget" ]; then
    echo "bounded: --tasks $tasks is above the agent's task budget of $task_budget, and the limit counts every task of the user, so it would lend this command the other rounds' share — see trap 116" >&2
    exit 64
fi
data_bytes=$(( data_gib * 1024 * 1024 * 1024 ))
tree_kib=$(( tree_gib * 1024 * 1024 ))

# rayon reads this once, at pool creation, and every walk in this tree uses the global pool. A
# caller that has set it already knows better than the share.
export RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-$threads}"

# A signal ends the wrapper through `exit`, so the trap below still writes the lock's line; the
# command is a child and keeps its own dispositions.
scratch=
trap 'code=$?; lock_record "$code"; [ -z "$scratch" ] || rm -rf "$scratch"' EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

if [ -n "$take_lock" ]; then
    # The first walk on a new machine makes the directory the lock and its log live in.
    mkdir -p -- "$(dirname -- "$lock_path")" "$(dirname -- "$lock_log")" ||
        { echo "bounded: could not make the directory of the heavy-walk lock $lock_path" >&2; exit 75; }
    command_words=$(printf '%s ' "$@" | tr '\n\t' '  ' | cut -c1-200)
    # The branch of the tree this script is in, not of the directory it was called from: a round
    # measuring in a private export of HEAD calls the batch worktree's wrapper from there, and its
    # line is still the batch's.
    batch=$(git -C "$(dirname -- "${BASH_SOURCE[0]}")" rev-parse --abbrev-ref HEAD 2>/dev/null) || batch=-
    lock_take; taken=$?
    if [ "$taken" -eq 64 ]; then exit 64; fi
    [ "$taken" -eq 0 ] || { echo "bounded: could not take the heavy-walk lock $lock_path" >&2; exit 75; }
fi

scratch=$(mktemp -d "${TMPDIR:-/tmp}/bounded.XXXXXX") || exit 1
errlog="$scratch/stderr"

# The command's standard error goes through a pipe and `tee`, never straight to a file: a file
# is what a limit can reach (trap 18) and a pipe is not. Its standard output stays its own —
# fd 3 carries it around the pipeline — because a survey's report is that stream. The subshell
# exits with the *command's* status rather than `tee`'s.
# The command and its `tee` run with every descriptor that holds a lock closed — each lane's this
# wrapper took, and any its caller handed down, a bare `flock` of the heavy-walk lock or of any other
# file — and the subshell keeps them, so the lock ends with the command and not with what the command
# left running (the header, ADRs 1674 and 7573). A caller's lock is still held for as long as the
# command runs, by the caller's own process, which this wrapper runs under. Where the subshell holds a
# lane, the marker names it, the process that holds them for the command, so `--held` answers inside
# a bare `flock` of the lock as it did when the command had the descriptor. `without_lanes` closes
# them in its own process, one side of the pipeline, and becomes the program. The output's copy is a descriptor of its own number for the same reason: an inherited
# lock is on whatever number its `flock` opened, often 3.
# The command reads its caller's standard input. Bash gives an asynchronous list `/dev/null` where
# job control is off, as it is in a script, unless the list redirects its input itself, which is
# what the `<&0` after the subshell is for: without it a probe fed through a pipe reads an empty
# input and reports a clean result (trap 207, ADR 2044). A `--build` reads none, so a piped input
# reaches the command whole.
started=$(date +%s)
without_lanes() {
    local fd
    for fd in $lane_fds $(held_lock_fds "$BASHPID"); do eval "exec $fd>&-"; done
    exec "$@"
}
(
    exec {out_fd}>&1
    ! lanes_open_in "$BASHPID" > /dev/null || export HEAVY_WALK_HELD_BY=$BASHPID
    # Each `--build` in the leader's own tree, so the ceiling sees it, and with the lanes' descriptors
    # closed as the command's are: a build starts `sccache`'s server, which would keep a descriptor it
    # was handed for as long as it idles (trap 131). Its output goes to a file and is shown only when
    # it fails, so a survey's standard output is still only the survey's.
    for build in "${builds[@]}"; do
        build_started=$(date +%s)
        # shellcheck disable=SC2086 # the arguments are separate words by design (the header)
        ( without_lanes prlimit --data="$data_bytes" --nproc="$tasks" nice -n "$niceness" cargo build $build ) \
            < /dev/null > "$scratch/build.log" 2>&1 {out_fd}>&-
        built=$?
        if [ "$built" -ne 0 ]; then
            tail -n 20 "$scratch/build.log" >&2
            echo "bounded: \`cargo build $build\` failed (exit $built) inside the hold, so the command was not started" >&2
            exit "$built"
        fi
        echo "bounded: built \`cargo build $build\` inside the hold in $(( $(date +%s) - build_started ))s" >&2
    done
    without_lanes prlimit --data="$data_bytes" --nproc="$tasks" nice -n "$niceness" "$@" \
        2>&1 1>&"$out_fd" {out_fd}>&- | without_lanes tee "$errlog" {out_fd}>&- >&2
    exit "${PIPESTATUS[0]}"
) <&0 &
leader=$!

watch_tree "$leader" "$tree_kib"
wait "$leader"
status=$?
elapsed=$(( $(date +%s) - started ))

gib() { awk -v k="$1" 'BEGIN { printf "%.2f", k / 1048576 }'; }

# The last line names the bound where the bound is what ended the run, and the cost otherwise.
# Rust's allocator prints `memory allocation of N bytes failed` and aborts (status 134); a C
# program under the same limit says something else or nothing, and the status carries it.
if [ -n "$ceiling_hit" ]; then
    echo "bounded: KILLED BY THE TREE CEILING — the process tree reached $(gib "$ceiling_hit") GiB" \
         "resident against --tree $tree_gib GiB after ${elapsed}s. That is this wrapper's bound," \
         "not a fault in the command; a build wants a smaller -j, a walk more shards." >&2
    exit 137
fi
if [ -n "$blind" ]; then
    echo "bounded: KILLED BLIND — $blind samples of the process tree in a row did not return within" \
         "${sample_deadline}s each, so for the last $(( blind * (sample_deadline + sample_interval) ))s the" \
         "--tree $tree_gib GiB ceiling was not being measured; the tree was stopped after ${elapsed}s" \
         "rather than run unbounded. Peak seen before that: $(gib "$peak_kib") GiB. A stalled \`ps\` is" \
         "the machine under memory pressure: look at what else is running before running this again." >&2
    exit 137
fi
if grep -q "memory allocation of .* failed\|MemoryError\|Cannot allocate memory" "$errlog"; then
    echo "bounded: STOPPED BY THE DATA LIMIT — exit $status after ${elapsed}s, the process" \
         "tree peaked at $(gib "$peak_kib") GiB resident under an RLIMIT_DATA of $data_gib GiB" \
         "with $RAYON_NUM_THREADS rayon thread(s). The command's own last words are above; the" \
         "bound is the reason, and the document it was on is what to look at only if the same" \
         "run passes with fewer threads and fails again with more (--shards divides both)." >&2
    exit "$status"
fi
# A refused `fork` or thread spawn reads EAGAIN on every path: bash prints `fork: retry: Resource
# temporarily unavailable`, Rust's `failed to spawn thread` carries `(os error 11)`, Python raises
# `BlockingIOError`. The line names the limit and the user's count beside it, since the count is
# the agent's and not this command's alone. Only for a run that failed: a program that met EAGAIN
# on a non-blocking descriptor and carried on prints the same words.
if [ "$status" -ne 0 ] && grep -q "Resource temporarily unavailable\|BlockingIOError" "$errlog"; then
    echo "bounded: STOPPED BY THE TASK LIMIT — exit $status after ${elapsed}s: a fork or a thread" \
         "spawn was refused under an RLIMIT_NPROC of $tasks, which counts every task of $(id -un)" \
         "($(ps -u "$(id -un)" -o nlwp= | awk '{ s += $1 } END { print s + 0 }') now). The command's own" \
         "last words are above; a command that meets this bound is spawning without waiting (trap 116)." >&2
    exit "$status"
fi
if [ "$status" -eq 134 ]; then
    # A Rust program built with `panic = "abort"` ends a panic this way too, and a panic is not
    # the bound: saying "the data limit" here would be a report firing on a condition it does not
    # state (trap 11). The program's own words are above; this line only refuses to name a cause.
    echo "bounded: ABORTED (status 134) after ${elapsed}s with no allocation failure on its" \
         "standard error — a panic under panic = \"abort\", not the bound. Peak $(gib "$peak_kib") GiB" \
         "resident, RLIMIT_DATA $data_gib GiB, $RAYON_NUM_THREADS rayon thread(s)." >&2
    exit "$status"
fi
echo "bounded: exit $status after ${elapsed}s; peak $(gib "$peak_kib") GiB resident over the" \
     "process tree, under RLIMIT_DATA $data_gib GiB, RLIMIT_NPROC $tasks, $RAYON_NUM_THREADS rayon thread(s), nice $niceness" >&2
exit "$status"
