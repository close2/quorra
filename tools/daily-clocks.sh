#!/usr/bin/env bash
#
# Every clock gate's rows, once a day, on `main`, on a machine drained for them (ADR 9366).
#
#   tools/daily-clocks.sh [--tree <dir>] [--wait <s>] [--from <rev>] [--records <dir>]   the day's run
#   tools/daily-clocks.sh --dry-run [--tree <dir>] [--from <rev>]    every check and the plan; nothing built or walked
#   tools/daily-clocks.sh quiet                    what the drain still waits on: exit 0 drained, 1 not
#   tools/daily-clocks.sh record <record> --walk <name> <log> <exit> [--walk …] [--from <rev>] [--of <rev>] [--moved <how>] [--load <text>] [--on <text>] [--not-walked <name>]…
#
# Every merge judges `launch_path`'s and `turn_path`'s counted rows and takes no clock, and does not
# run the three windows' own launches, which are clocks and nothing else (ADR 9782): a clock row beside
# four building lanes judges the load, not the program. The owner's ADR 9366 moves the clock
# rows to one run a day, at the orchestrator's first handover, with no round running. This is that
# run:
#
#   1. It runs on `main` and nothing else: the tree's (this script's own, or `--tree`'s) HEAD must be
#      the local `main` and its tracked files unchanged, because a verdict about `main` taken on anything else is a verdict about
#      nothing anybody merged. The start of the day's range, `--from` or the newest record's, is
#      resolved here too, before anything is built. The tree is asked again before and after each
#      walk: one that moved ends the walking, and the record names the commit the run began at and
#      says that it moved (ADR 9943).
#   2. It runs the walks on the processors no other account's cpuset reaches, read afresh each time
#      from `/sys/fs/cgroup/user.slice` (ADR 9805), and refuses to start while they are not drained
#      (`quiet`): a `cargo`, `rustc`, `nextest`, `clippy-driver`, `rustdoc` or valgrind process of
#      this account's, or a heavy walk of its (`tools/bounded.sh`, `tools/wait.sh --start`,
#      `tools/batch.sh gates`), on any processor; or those processors busier over ten seconds of
#      `/proc/stat` than a quarter of their physical cores, the ceiling the walks are handed with
#      them. Another account's build is not waited on: it cannot run where the walks do. **The
#      last-level cache, the memory and the disk stay shared**, and the day's record says so.
#      Where there are no such processors, or the cpusets cannot be read, it says why and judges the
#      whole machine: every account's builds and walks, and a one-minute load over the physical
#      cores this process may run on.
#      It prints each thing it waits on, with its owner. `--wait <s>` re-reads every thirty seconds
#      for that long; without it a machine busy at the start ends the run with status 75 and nothing
#      taken. The
#      shared cache server is not in the list: it builds nothing on its own, and stopping it is no
#      round's to do.
#   3. It builds everything the walks start before the first walk — the sandbox worker, the script
#      worker and its first-run example, the heap counter, every test binary — with a stated number of
#      jobs under the ceiling a merge builds them in, so that nothing builds while a clock runs, then asks `quiet` again before each walk — waiting five minutes at
#      the least, because the load it reads then holds its own builds' — and runs the walks
#      ONE AT A TIME through `tools/bounded.sh --lock --clock`, the hold a merge's clock gate takes:
#      `launch_path` with `PDFVIEWER_LAUNCH_CLOCKS=1`, `turn_path` with `PDFVIEWER_TURN_CLOCKS=1`, then
#      the windows, whose every row is a clock: Qt's and GTK's `launch_path` (`toolkit-launch.toml`)
#      and `quorra`'s `window_stages` (`window-stages.toml`), each on an X server of its own. These
#      are every gate `tools/bands.sh` retakes the bands of. A machine busy again before a walk ends
#      the walking there: the walks already made are recorded and the others are named (ADR 9611).
#   4. It writes the day's record, `<records>/<date>.md` (default `doc/checks/clock-runs/`, ADR 9415
#      argues the place): the commit, the load it started at, the processors walked on, every clock row's figure, band and
#      verdict as the walks print them (their `clock row:` lines), each walk's exit and summary, and
#      the day's merges — from the start the newest record before it states (or `--from`, or the
#      commit `main` stood at a day ago) to this one — which a red row is bisected within. A record
#      states its own commit as the next start where every walk printed the rows it said it would and
#      each was judged, and otherwise the start it had itself, so that what a day left unjudged stays in the next day's range (ADR 9610).
#
# Exit 0: every walk judged clock rows, and every judged row was inside. Exit 1: a row outside its band, or a walk that failed; the
# merge range is printed for the bisect. Exit 2: refused or broken (not `main`, a changed tree, a
# build that failed). Exit 3: nothing red, and a walk judged no clock row, named; the record says NOT
# JUDGED where none did and PARTLY JUDGED where some did. Exit 75: the machine was not drained
# before the first walk, and nothing was taken.
#
# `record` is the last step alone, from the walks' saved output, and `quiet` the second alone; the
# conformance test `daily_clocks` plants both. `DAILY_CLOCKS_PS` and `DAILY_CLOCKS_LOADAVG` name a
# process table and a load file to read instead of the machine's, `DAILY_CLOCKS_SLICES` a
# directory of `user-<uid>.slice` cpusets, `DAILY_CLOCKS_ALLOWED` the processors this process may run
# on, and `DAILY_CLOCKS_STAT` a directory whose `before` and `after` are two readings of `/proc/stat`.
# `DAILY_CLOCKS_SETTLE` is the least a run waits before a walk, in seconds, in place of 300.
# `DAILY_CLOCKS_CLOCK` names a program the drain asks the time of (`now`, answered in seconds) and
# waits through (`wait <s>`), in place of `date` and `sleep` (ADR 10416).

set -euo pipefail
task_budget=$("$(dirname "${BASH_SOURCE[0]}")/bounded.sh" --task-budget)
ulimit -u "$task_budget"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
. "$here/places.sh"
logs_root=${DAILY_CLOCKS_LOGS:-$PDF_VIEWER_SCRATCH/daily-clocks}
records=$root/doc/checks/clock-runs

say() { printf 'daily-clocks: %s\n' "$*"; }

# The processors a kernel CPU list (`0-3,8`) names, one a line; fails where it is not such a list.
expand_cpus() {
    [[ $1 =~ ^[0-9]+(-[0-9]+)?(,[0-9]+(-[0-9]+)?)*$ ]] || return 1
    tr ',' '\n' <<< "$1" | awk -F- '{ for (c = $1; c <= ($2 == "" ? $1 : $2); c++) print c }'
}

# The processors this process may run on, as a kernel CPU list.
allowed_cpus() {
    printf '%s\n' "${DAILY_CLOCKS_ALLOWED:-$(sed -n 's/^Cpus_allowed_list:[[:space:]]*//p' /proc/self/status)}"
}

# How many physical cores the processors of the CPU list `$1` fall on; one whose placement is unread
# is a core of its own.
physical_cores() {
    local cpu
    for cpu in $(expand_cpus "$1"); do
        cat "/sys/devices/system/cpu/cpu$cpu/topology/physical_package_id" \
            "/sys/devices/system/cpu/cpu$cpu/topology/core_id" 2>/dev/null | paste -sd: || printf 'cpu%s\n' "$cpu"
    done | sort -u | grep -c . || true
}

# The one-minute load a figure is declined over on the whole machine: the physical cores this process
# may run on, at most as many as the processors it may use — the walks' own `the_load_ceiling`
# (`physical_cores::this_process_may_run_on`). `DAILY_CLOCKS_LOAD_CEILING` overrides it.
load_ceiling() {
    if [ -n "${DAILY_CLOCKS_LOAD_CEILING:-}" ]; then printf '%s\n' "$DAILY_CLOCKS_LOAD_CEILING"; return; fi
    local cores usable
    cores=$(physical_cores "$(allowed_cpus)")
    usable=$(nproc)
    if [ "${cores:-0}" -eq 0 ] || [ "$cores" -gt "$usable" ]; then cores=$usable; fi
    printf '%s\n' "$cores"
}

# Sets `own_cpus` to the CPU list of the processors this process may run on and no other account's
# cpuset reaches, or leaves it empty and sets `own_why` to the reason there is none (ADR 9805). An
# account is a `user-<uid>.slice`, whose `cpuset.cpus.effective` is where its processes may run; one
# whose cpuset is unread may run anywhere, so nothing is claimed beside it.
find_own_processors() {
    own_cpus='' own_why=''
    local slices=${DAILY_CLOCKS_SLICES:-/sys/fs/cgroup/user.slice} slice account reach theirs=''
    command -v taskset > /dev/null || { own_why='taskset is not installed'; return; }
    [ -d "$slices" ] || { own_why="there is no $slices to read the accounts' cpusets from"; return; }
    for slice in "$slices"/user-*.slice; do
        [ -d "$slice" ] || continue
        account=${slice##*/user-} account=${account%.slice}
        [ "$account" != "$(id -u)" ] || continue
        reach=$(cat "$slice/cpuset.cpus.effective" 2>/dev/null || true)
        reach=$(expand_cpus "$reach") || { own_why="the cpuset of account $account cannot be read"; return; }
        theirs+=$reach$'\n'
    done
    own_cpus=$(expand_cpus "$(allowed_cpus)" | awk -v theirs="$theirs" '
        BEGIN { count = split(theirs, list, "\n"); for (i = 1; i <= count; i++) if (list[i] != "") taken[list[i]] = 1 }
        $1 in taken { next }
        first == "" { first = last = $1; next }
        $1 == last + 1 { last = $1; next }
        { put(); first = last = $1 }
        END { if (first != "") { put(); print line } }
        function put() { line = line (line == "" ? "" : ",") (first == last ? first : first "-" last) }')
    [ -n "$own_cpus" ] || own_why="other accounts' cpusets reach every processor this one may run on"
}

# How many of the processors of the CPU list `$1` were busy, on average, over ten seconds of
# `/proc/stat`. Time the hypervisor took (`steal`) is busy: a walk could not have had it.
busy_processors() {
    local before after
    if [ -n "${DAILY_CLOCKS_STAT:-}" ]; then before=$(cat "$DAILY_CLOCKS_STAT/before") after=$(cat "$DAILY_CLOCKS_STAT/after")
    else before=$(cat /proc/stat); sleep 10; after=$(cat /proc/stat); fi
    awk -v cpus="$(expand_cpus "$1" | tr '\n' ' ')" '
        BEGIN { count = split(cpus, list, " "); for (i = 1; i <= count; i++) wanted["cpu" list[i]] = 1 }
        !($1 in wanted) { next }
        {
            sign = ($1 in seen) ? 1 : -1; seen[$1]++
            for (field = 2; field <= 9; field++) all += sign * $field
            idle += sign * ($5 + $6)
        }
        END {
            for (cpu in wanted) if (seen[cpu] != 2) exit 1
            if (all <= 0) exit 1
            printf "%.2f\n", count * (all - idle) / all
        }' <<< "$before"$'\n'"$after"
}

# This process and its ancestors, which are never what the drain waits on.
lineage() {
    local pid=$$
    while [ "$pid" -gt 1 ] 2>/dev/null; do
        printf '%s\n' "$pid"
        pid=$(awk '{ print $4 }' "/proc/$pid/stat" 2>/dev/null) || break
    done
}

# Prints one line per thing the drain waits on and returns 0 where there is none. Leaves `own_cpus`,
# `own_why` and `own_ceiling` as it read them, and `reading` the load it judged, in words.
quiet() {
    local table load ceiling own blockers me='' elsewhere status=0
    find_own_processors
    if [ -n "$own_cpus" ]; then me=$(id -un)
    else say "judging the whole machine: $own_why"; fi
    if [ -n "${DAILY_CLOCKS_PS:-}" ]; then table=$(cat "$DAILY_CLOCKS_PS")
    else table=$(ps -eo pid=,user:32=,comm=,args=); fi
    own=" $(lineage | tr '\n' ' ') "
    blockers=$(awk -v own="$own" '
        {
            pid = $1; user = $2; comm = $3
            if (index(own, " " pid " ")) next
            args = $0; sub(/^ *[0-9]+ +[^ ]+ +[^ ]+ */, "", args)
            # A shell handed its text names what it will start or has started, the call that started
            # this run among them; what runs is a process of its own in this table.
            text = args ~ /^([^ ]*\/)?(ba|da|z)?sh +(-[^ ]+ +)*-[a-zA-Z]*c( |$)/
            building = comm ~ /^(cargo|rustc|cargo-nextest|clippy-driver|rustdoc|valgrind|callgrind-.*|memcheck-.*|cachegrind-.*)$/
            walking = args ~ /tools\/bounded\.sh|tools\/wait\.sh --start|tools\/batch\.sh gates/
            if (building || (walking && !text)) printf "pid %s (%s) %s: %s\n", pid, user, comm, substr(args, 1, 130)
        }' <<< "$table")
    if [ -n "$me" ]; then
        elsewhere=$(awk -v me="($me)" 'NF && $3 != me' <<< "$blockers" | grep -c . || true)
        blockers=$(awk -v me="($me)" '$3 == me' <<< "$blockers")
        [ "$elsewhere" -eq 0 ] ||
            say "not waiting on $elsewhere process(es) of other accounts, whose cpusets do not reach processors $own_cpus"
    fi
    if [ -n "$blockers" ]; then
        printf '%s\n' "$blockers" | sed 's/^/daily-clocks: waiting on /'
        status=1
    fi
    if [ -n "$own_cpus" ]; then
        own_ceiling=$(physical_cores "$own_cpus" | awk '{ quarter = $1 / 4; print (quarter < 1 ? 1 : quarter) }')
        load=$(busy_processors "$own_cpus") || { say "refused: /proc/stat does not say how busy processors $own_cpus are"; return 1; }
        reading="$load busy of processors $own_cpus"
        if awk -v now="$load" -v ceiling="$own_ceiling" 'BEGIN { exit !(now > ceiling) }'; then
            say "waiting on processors $own_cpus: $load of them busy over ten seconds, against a ceiling of $own_ceiling"
            status=1
        fi
        [ "$status" -eq 0 ] && say "drained: nothing of $me's building or walking, $load of processors $own_cpus busy against $own_ceiling"
        return "$status"
    fi
    load=$(awk '{ print $1 }' "${DAILY_CLOCKS_LOADAVG:-/proc/loadavg}")
    reading=$(awk '{ print $1 " " $2 " " $3 }' "${DAILY_CLOCKS_LOADAVG:-/proc/loadavg}")
    ceiling=$(load_ceiling)
    if awk -v now="$load" -v ceiling="$ceiling" 'BEGIN { exit !(now > ceiling) }'; then
        say "waiting on the load: $load over one minute, against a ceiling of $ceiling physical cores"
        status=1
    fi
    [ "$status" -eq 0 ] && say "drained: nothing building or walking, load $load against $ceiling"
    return "$status"
}

# Where a walk started now runs, in words, for the record.
where_it_walks() {
    if [ -n "$own_cpus" ]; then
        printf '%s\n' "processors $own_cpus, which no other account's cpuset reached (ADR 9805); the last-level cache, the memory and the disk were shared with the whole machine"
    else printf '%s\n' "the whole machine, because $own_why"; fi
}

# The words in front of a walk's `cargo test`: `taskset` onto this account's own processors, and the
# variables that have the walk read its load there, against the ceiling `quiet` judged by
# (`own_processors.rs`), and say how many processors the account may run on, which `taskset` hides from
# it: the walk then names its own out of that many and is judged by the bands taken there, or by none
# (`machine_bands.rs`, ADR 10074). Nothing on the whole machine, whose own bands judge it.
walk_prefix() {
    [ -z "$own_cpus" ] ||
        printf '%s ' "PDFVIEWER_CLOCK_PROCESSORS=$own_cpus" "PDFVIEWER_CLOCK_BUSY_CEILING=$own_ceiling" \
            "PDFVIEWER_CLOCK_MACHINE_PROCESSORS=$(expand_cpus "$(allowed_cpus)" | grep -c .)" taskset -c "$own_cpus"
}

# The setting that asks a walk for its clocks, from its variable's name; nothing for `-`.
asking() { [ "$1" = - ] || printf '%s=1 ' "$1"; }

# The time in seconds, and a wait of `$1` of them: the machine's, or a planted clock's.
now() { if [ -n "${DAILY_CLOCKS_CLOCK:-}" ]; then "$DAILY_CLOCKS_CLOCK" now; else date +%s; fi; }
wait_for() { if [ -n "${DAILY_CLOCKS_CLOCK:-}" ]; then "$DAILY_CLOCKS_CLOCK" wait "$1"; else sleep "$1"; fi; }

# `quiet`, re-read every thirty seconds for up to `$1` seconds.
drained_within() {
    local deadline=$(( $(now) + $1 )) left
    until quiet; do
        left=$(( deadline - $(now) ))
        if [ "$left" -le 0 ]; then
            say "the machine was not drained in time"
            return 75
        fi
        wait_for "$(( left < 30 ? left : 30 ))"
    done
}

# The start the newest record states for the range after it — a day's second record carries its time
# behind the date, so the names are ordered without their extension, by bytes — or the commit `main`
# stood at a day ago, or the first commit.
default_from() {
    local newest
    newest=$(find "$records" -maxdepth 1 -name '[0-9]*.md' -printf '%f\n' 2>/dev/null |
        sed 's/\.md$//' | LC_ALL=C sort | tail -1 || true)
    if [ -n "$newest" ]; then
        # A record that states no next start is taken to have left its own range open.
        sed -n -e 's/^The next range starts at `\([0-9a-f]*\)`.*/\1/p;t' \
            -e 's/^The merges since the last record[^`]*`\([0-9a-f]*\)\.\..*/\1/p' "$records/$newest.md" | tail -1
        return
    fi
    local a_day_ago
    a_day_ago=$(git -C "$root" rev-list -1 --before='24 hours ago' HEAD 2>/dev/null || true)
    if [ -n "$a_day_ago" ]; then printf '%s\n' "$a_day_ago"
    else git -C "$root" rev-list --max-parents=0 HEAD | tail -1; fi
}

# The clock rows a walk printed into the log `$1`.
clock_rows() { sed -n 's/^clock row: //p' "$1"; }

# How many lines of `$2` end in the verdict `$1`, an extended regular expression.
verdicts() { grep -cE "\\| ($1) \\|\$" <<< "$2" || true; }

# Whether the walk whose log is `$1` printed every clock row it takes: a walk says how many it printed
# behind the last of them, so one that stopped before that line, or lost a row on the way, has rows
# nobody can name from its log.
printed_every_row() {
    local said
    said=$(sed -n 's/^clock rows printed: \([0-9][0-9]*\)$/\1/p' "$1" | awk '{ all += $1 } END { if (NR) print all }')
    [ -n "$said" ] && [ "$said" -eq "$(clock_rows "$1" | grep -c . || true)" ]
}

# The full name of the commit `$1` names, or a refusal that says where the name is from (`$2`): asked
# before anything is built, because a range nobody can resolve is found otherwise with the record.
resolved() {
    git -C "$root" rev-parse --verify --quiet "$1^{commit}" ||
        { say "refused: this repository holds no commit $1, which $2 names as the start of the range" >&2; return 1; }
}

# Why the tree is no longer the one at the commit `$1`, or nothing where it is.
moved_from() {
    local now
    now=$(git -C "$root" rev-parse HEAD)
    if [ "$now" != "$1" ]; then printf 'its head is %s now' "$(git -C "$root" rev-parse --short "$now")"
    elif ! git -C "$root" diff --quiet --ignore-submodules HEAD -- . ':(exclude)doc/specs'; then
        printf 'its tracked files changed'
    fi
}

# What the walk whose log is `$1` said last of the whole of itself: its summary, or why it judged
# nothing.
said_last() {
    grep -E '^launch-path: [0-9]+ documents measured|figures banded|^(toolkit launch|window stages): load|the run is NOT JUDGED' "$1" |
        tail -1 || true
}

# The day's record, written to `$1`, from each `--walk`'s output; returns the verdict's exit status.
record() {
    local into=$1; shift
    local from='' load='not read' on='not said' of=HEAD moved='' names=() logs=() exits=() unwalked=
    while [ $# -gt 0 ]; do
        case $1 in
            --walk) names+=("${2:?a walk}"); logs+=("${3:?its log}"); exits+=("${4:?its exit}"); shift 4 ;;
            --from) from=$2; shift 2 ;;
            --load) load=$2; shift 2 ;;
            --on) on=$2; shift 2 ;;
            --of) of=$2; shift 2 ;;
            --moved) moved=${2:?how the tree moved}; shift 2 ;;
            --not-walked) unwalked+=" ${2:?a walk}"; shift 2 ;;
            *) echo "daily-clocks record: no option $1" >&2; return 2 ;;
        esac
    done
    [ "${#names[@]}" -gt 0 ] || { echo "daily-clocks record: no --walk" >&2; return 2; }
    local head subject rows judged outside unjudged count verdict status at said='' failed='' silent='' halfway='' next why
    head=$(git -C "$root" rev-parse --verify "$of^{commit}")
    subject=$(git -C "$root" log -1 --format=%s "$head")
    if [ -n "$from" ]; then from=$(resolved "$from" --from) || return 2
    else from=$(resolved "$(default_from)" "the newest record") || return 2; fi
    count=$(git -C "$root" rev-list --count "$from..$head")
    # A walk that failed for anything but its clocks — a counted row, a panic — is red too: its
    # clock rows are not a verdict on a program that did not finish (ADR 9415). Status 3 is a walk
    # that left unjudged what it was asked to judge, which the walks print as NOT JUDGED. A walk that
    # printed no judged row at all says as little, whatever it exited with, and so does one not made.
    # One that stopped before its last row judged some and left the others, which no row names.
    for at in "${!names[@]}"; do
        said+="${said:+, }\`${names[at]}\` exit ${exits[at]}"
        case ${exits[at]} in 0|3) ;; *) failed+=" ${names[at]}" ;; esac
        if [ "${exits[at]}" -eq 3 ] ||
            [ "$(verdicts "$judged_verdicts" "$(clock_rows "${logs[at]}")")" -eq 0 ]; then silent+=" ${names[at]}"
        elif ! printed_every_row "${logs[at]}"; then halfway+=" ${names[at]}"; fi
    done
    silent+=$unwalked
    rows=$(for at in "${!names[@]}"; do clock_rows "${logs[at]}"; done)
    judged=$(verdicts "$judged_verdicts" "$rows")
    outside=$(verdicts OUTSIDE "$rows")
    unjudged=$(verdicts 'not judged[^|]*' "$rows")
    if [ "$outside" -gt 0 ] || [ -n "$failed" ]; then
        verdict=RED status=1
    elif [ "$judged" -eq 0 ]; then
        verdict='NOT JUDGED' status=3
    elif [ -n "$silent$halfway$moved" ]; then
        verdict='PARTLY JUDGED' status=3
    else
        verdict=GREEN status=0
    fi
    # A row this day left unjudged may be red tomorrow for a merge of today, so the next range starts
    # past today only where today judged every row (ADR 9610).
    if [ "$unjudged" -eq 0 ] && [ -z "$silent$halfway$moved" ]; then next=$head why='every clock row was judged here'
    else next=$from why='a clock row was left unjudged here, so this range is still open'; fi
    mkdir -p "$(dirname "$into")"
    {
        printf '# The clock rows, %s\n\n' "$(date +%F)"
        printf 'Tree: `main` at `%s` (%s).\n' "$head" "$subject"
        printf 'Taken by `tools/daily-clocks.sh` on a drained machine (ADR 9366, ADR 9415); load at the start: %s.\n' "$load"
        printf 'Walked on %s.\n' "$on"
        printf 'The merges since the last record, for a bisect: `%s..%s`, %s commit(s).\n' \
            "$(git -C "$root" rev-parse --short "$from")" "$(git -C "$root" rev-parse --short "$head")" "$count"
        printf 'The next range starts at `%s`: %s.\n\n' "$next" "$why"
        printf '**%s** — %s clock row(s) judged, %s outside, %s not judged; %s.\n\n' \
            "$verdict" "$judged" "$outside" "$unjudged" "$said"
        [ -z "$silent" ] || printf 'Left unjudged, so nothing is said of it today:%s.\n\n' "$silent"
        [ -z "$halfway" ] || printf 'Stopped before their last clock row, so the rows below are not all of theirs:%s.\n\n' "$halfway"
        [ -z "$moved" ] || printf 'The tree moved while this was taken, and the commit above is the one it began at: %s.\n\n' "$moved"
        [ -z "$unwalked" ] || printf 'Not walked, because the %s before them:%s.\n\n' \
            "$([ -n "$moved" ] && printf 'tree had moved' || printf 'machine was busy again')" "$unwalked"
        printf '| walk | figure | value | band | verdict |\n|---|---|---|---|---|\n'
        [ -z "$rows" ] || printf '%s\n' "$rows"
        printf '\n## What each walk said last\n\n'
        for at in "${!names[@]}"; do printf -- '- `%s`: %s\n' "${names[at]}" "$(said_last "${logs[at]}")"; done
    } > "$into"
    say "$verdict: $judged clock row(s) judged, $outside outside, $unjudged not judged${silent:+; left unjudged:$silent}${halfway:+; stopped halfway:$halfway}${moved:+; the tree moved: $moved}${failed:+; failed:$failed} — $into"
    if [ "$status" -eq 1 ]; then
        say "bisect within the day's merges: git log --oneline $from..$head"
        git -C "$root" log --oneline "$from..$head" | sed 's/^/daily-clocks:   /'
    fi
    return "$status"
}

# The verdicts of a clock row that was judged, as the walks spell them.
judged_verdicts='inside|OUTSIDE|BELOW[^|]*'

# The hold a build runs in: the ceiling a merge builds the same binaries under, and few enough jobs
# to stay below it. A cold release build of them at a job a processor passes 12 GiB (ADR 9943).
build_jobs=4
build_ceiling=12

# How long a walk waits for the graphics device's lock, in seconds, where the caller does not say. The
# other account on the device holds it for ten minutes at a time, and a wait given up ends the walk
# with its rows untaken; no clock runs while it waits.
export GPU_LOCK_TIMEOUT=${GPU_LOCK_TIMEOUT:-5400}

# The builds the walks need, in their order; each is `cargo build` arguments.
builds=(
    "--release -p pdf-sandbox --bins"
    "--release -p pdf-script-worker --features engine --bins --example script_first_run"
    "--release -p viewer-ui --example launch_heap"
)
# Each walk: its name, the variable that asks for its clocks — `-` for a walk that is nothing else —
# and its `cargo test` arguments. Every gate of `tools/bands.sh`'s `gate_args` is one, or two.
walks=(
    "launch_path PDFVIEWER_LAUNCH_CLOCKS -p viewer-ui --test launch_path"
    "turn_path PDFVIEWER_TURN_CLOCKS -p render-raster --test turn_path"
    "toolkit_launch_qt - -p viewer-qt --test launch_path"
    "toolkit_launch_gtk - -p viewer-gtk --test launch_path"
    "window_stages - -p viewer-ui --test window_stages"
    "transform_gate PDFVIEWER_TRANSFORM_CLOCKS -p quorra-transform --test gate"
)

run() {
    local dry='' wait=0 from=''
    while [ $# -gt 0 ]; do
        case $1 in
            --dry-run) dry=1; shift ;;
            --wait) wait=$2; shift 2 ;;
            --from) from=$2; shift 2 ;;
            --records) records=$2; shift 2 ;;
            --tree) root=$(git -C "$2" rev-parse --show-toplevel); records=$root/doc/checks/clock-runs; shift 2 ;;
            *) echo "daily-clocks: no option $1" >&2; return 2 ;;
        esac
    done
    cd "$root"
    local head main
    head=$(git rev-parse HEAD)
    main=$(git rev-parse --verify main)
    if [ "$head" != "$main" ]; then
        say "refused: $root is at $(git rev-parse --short HEAD), and the clock rows are a verdict about main ($(git rev-parse --short main))"
        return 2
    fi
    if ! git diff --quiet --ignore-submodules HEAD -- . ':(exclude)doc/specs'; then
        say "refused: $root has tracked changes, so what would be measured is not main"
        git diff --ignore-submodules HEAD --stat -- . ':(exclude)doc/specs' | sed 's/^/daily-clocks:   /'
        return 2
    fi
    if [ -n "$from" ]; then from=$(resolved "$from" --from) || return 2
    else from=$(resolved "$(default_from)" "the newest record of $records") || return 2; fi
    say "main at $(git rev-parse --short HEAD); the day's merges $(git rev-parse --short "$from")..$(git rev-parse --short HEAD), $(git rev-list --count "$from..HEAD") commit(s)"
    local day logs into
    day=$(date +%F)
    into=$records/$day.md
    [ ! -e "$into" ] || into=$records/$day-$(date +%H%M).md
    # Named as the record is, so that a day's second run leaves the first one's readings to be taken
    # as bands from (`tools/bands.sh retake --days`).
    logs=$logs_root/$(basename "$into" .md)
    local build=(env "CARGO_BUILD_JOBS=$build_jobs" "$here/bounded.sh" --tree "$build_ceiling" --)
    if [ -n "$dry" ]; then
        quiet || say "a run now would wait for the above (--wait <s>) or stop with 75"
        local each
        for each in "${builds[@]}"; do say "would build: ${build[*]} cargo build $each"; done
        for each in "${walks[@]}"; do
            set -- $each
            say "would build: ${build[*]} cargo test --release ${*:3} --no-run"
        done
        for each in "${walks[@]}"; do
            set -- $each
            say "would walk, alone, once drained: tools/bounded.sh --lock --clock --tree 12 --round daily-clocks --nice 0 -- env GPU_LOCK_TIMEOUT=$GPU_LOCK_TIMEOUT $(asking "$2")$(walk_prefix)cargo test --release ${*:3} -- --ignored --nocapture > $logs/$1.log"
        done
        say "would write: $into"
        return 0
    fi
    drained_within "$wait" || { say "nothing taken"; return 75; }
    local load_at_start=$reading
    # Between the walks the load is this run's own, a minute's average of what it built and walked,
    # so it is waited out whatever `--wait` says.
    local settle=${DAILY_CLOCKS_SETTLE:-300}
    [ "$wait" -le "$settle" ] || settle=$wait
    mkdir -p "$logs"
    export CARGO_INCREMENTAL=0
    local each
    # What an earlier run that ended before its record left here is no reading of this one's.
    rm -f -- "$logs/commit"
    for each in "${walks[@]}"; do rm -f -- "$logs/${each%% *}.log"; done
    for each in "${builds[@]}"; do
        # shellcheck disable=SC2086 # the arguments are separate words
        "${build[@]}" cargo build $each >> "$logs/build.log" 2>&1 ||
            { say "refused: cargo build $each failed — $logs/build.log"; return 2; }
    done
    for each in "${walks[@]}"; do
        set -- $each
        "${build[@]}" cargo test --release "${@:3}" --no-run >> "$logs/build.log" 2>&1 ||
            { say "refused: the $1 build failed — $logs/build.log"; return 2; }
    done
    local rc on='' walked taken=() busy= moved=
    for each in "${walks[@]}"; do
        set -- $each
        # What was taken is recorded whatever stopped the rest: a row judged is a row judged.
        [ -n "$busy$moved" ] || drained_within "$settle" || busy=1
        # A walk's own `cargo test` would build whatever the tree holds by now, under the clock.
        [ -n "$moved" ] || moved=$(moved_from "$head")
        if [ -n "$busy$moved" ]; then
            [ -z "$moved" ] || [ "${#taken[@]}" -gt 0 ] || { say "refused: $root moved while the walks were built: $moved"; return 2; }
            [ "${#taken[@]}" -gt 0 ] || { say "nothing taken"; return 75; }
            taken+=(--not-walked "$1")
            continue
        fi
        walked=$(where_it_walks)
        [ "$walked" = "$on" ] || on=${on:+$on; then, for $1, }$walked
        say "walking $1 alone, for its clocks, on $walked — $logs/$1.log"
        rc=0
        # shellcheck disable=SC2046 # the prefix is separate words
        "$here/bounded.sh" --lock --clock --tree 12 --round daily-clocks --nice 0 -- \
            env $(asking "$2") $(walk_prefix) cargo test --release "${@:3}" -- --ignored --nocapture > "$logs/$1.log" 2>&1 || rc=$?
        # The status a walk that judged nothing has everywhere else (ADR 3958): read off its output,
        # because the harness exits 101 for any failed test.
        if [ "$rc" -ne 0 ] && "$here/state.sh" --judged-nothing < "$logs/$1.log"; then rc=3; fi
        say "$1 exit $rc"
        taken+=(--walk "$1" "$logs/$1.log" "$rc")
        moved=$(moved_from "$head")
        [ -z "$moved" ] || moved="$moved, seen after \`$1\`"
    done
    # The commit every reading here is of, which `tools/bands.sh retake --days` asks for: a run whose
    # tree moved under it has none.
    if [ -z "$moved" ]; then printf '%s\n' "$head" > "$logs/commit"
    else taken+=(--moved "$moved"); fi
    record "$into" "${taken[@]}" --of "$head" --from "$from" --load "$load_at_start" --on "$on"
}

case "${1:-}" in
    quiet) quiet ;;
    record) shift; record "$@" ;;
    -h|--help) awk 'NR < 3 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "${BASH_SOURCE[0]}" ;;
    *) run "$@" ;;
esac
