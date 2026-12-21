#!/usr/bin/env bash
#
# The perf gates' clock rows, once a day, on `main`, on a machine drained for them (ADR 9366).
#
#   tools/daily-clocks.sh [--tree <dir>] [--wait <s>] [--from <rev>] [--records <dir>]   the day's run
#   tools/daily-clocks.sh --dry-run [--tree <dir>] [--from <rev>]    every check and the plan; nothing built or walked
#   tools/daily-clocks.sh quiet                    what the drain still waits on: exit 0 drained, 1 not
#   tools/daily-clocks.sh record <launch log> <exit> <turn log> <exit> <record> [--from <rev>] [--load <text>]
#
# Every merge judges `launch_path`'s and `turn_path`'s counted rows and takes no clock: a clock row
# beside four building lanes judges the load, not the program. The owner's ADR 9366 moves the clock
# rows to one run a day, at the orchestrator's first handover, with no round running. This is that
# run:
#
#   1. It runs on `main` and nothing else: the tree's (this script's own, or `--tree`'s) HEAD must be
#      the local `main` and its tracked files unchanged, because a verdict about `main` taken on anything else is a verdict about
#      nothing anybody merged.
#   2. It refuses to start while the machine is not drained (`quiet`): a `cargo`, `rustc`, `nextest`,
#      `clippy-driver`, `rustdoc` or valgrind process in the process table, a heavy walk
#      (`tools/bounded.sh`, `tools/wait.sh --start`, `tools/batch.sh gates`), or a one-minute load
#      over this machine's physical cores — the ceiling the walks themselves decline a figure at. It
#      prints each thing it waits on, with its owner: a build of another account's on this machine
#      is load a clock reads like any other. `--wait <s>` re-reads every thirty seconds for that long;
#      without it a busy machine ends the run with status 75 and nothing taken. The shared cache
#      server is not in the list: it builds nothing on its own, and stopping it is no round's to do.
#   3. It builds everything both walks start before the first walk — the sandbox worker, the script
#      worker and its first-run example, the heap counter, both test binaries — so that nothing
#      builds while a clock runs, then asks `quiet` again before each walk, and runs the two walks
#      ONE AT A TIME through `tools/bounded.sh --lock --clock`, the hold a merge's clock gate takes:
#      `launch_path` with `PDFVIEWER_LAUNCH_CLOCKS=1`, then `turn_path` with `PDFVIEWER_TURN_CLOCKS=1`.
#   4. It writes the day's record, `<records>/<date>.md` (default `doc/checks/clock-runs/`, ADR 9415
#      argues the place): the commit, the load it started at, every clock row's figure, band and
#      verdict as the walks print them (their `clock row:` lines), each walk's exit and summary, and
#      the day's merges — from the commit the newest record before it names (or `--from`, or the
#      commit `main` stood at a day ago) to this one — which a red row is bisected within.
#
# Exit 0: every judged clock row inside. Exit 1: a row outside its band, or a walk that failed; the
# merge range is printed for the bisect. Exit 2: refused or broken (not `main`, a changed tree, a
# build that failed). Exit 3: neither walk judged a clock row. Exit 75: the machine was not drained.
#
# `record` is the last step alone, from two walks' saved output, and `quiet` the second alone; the
# conformance test `daily_clocks` plants both (`DAILY_CLOCKS_PS` and `DAILY_CLOCKS_LOADAVG` name a
# process table and a load file to read instead of the machine's).

set -euo pipefail
task_budget=$("$(dirname "${BASH_SOURCE[0]}")/bounded.sh" --task-budget)
ulimit -u "$task_budget"
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
. "$here/places.sh"
logs_root=${DAILY_CLOCKS_LOGS:-$PDF_VIEWER_SCRATCH/daily-clocks}
records=$root/doc/checks/clock-runs

say() { printf 'daily-clocks: %s\n' "$*"; }

# The one-minute load a figure is declined over: the physical cores this process may run on, at
# most as many as the processors it may use — the walks' own `the_load_ceiling`
# (`physical_cores::this_process_may_run_on`). `DAILY_CLOCKS_LOAD_CEILING` overrides it.
load_ceiling() {
    if [ -n "${DAILY_CLOCKS_LOAD_CEILING:-}" ]; then printf '%s\n' "$DAILY_CLOCKS_LOAD_CEILING"; return; fi
    local allowed cpu cores=0 usable
    allowed=$(sed -n 's/^Cpus_allowed_list:[[:space:]]*//p' /proc/self/status)
    cores=$(for cpu in $(tr ',' '\n' <<< "$allowed" | awk -F- '{ for (c = $1; c <= ($2 == "" ? $1 : $2); c++) print c }'); do
                cat "/sys/devices/system/cpu/cpu$cpu/topology/physical_package_id" \
                    "/sys/devices/system/cpu/cpu$cpu/topology/core_id" 2>/dev/null | paste -sd: || printf 'cpu%s\n' "$cpu"
            done | sort -u | grep -c . || true)
    usable=$(nproc)
    if [ "${cores:-0}" -eq 0 ] || [ "$cores" -gt "$usable" ]; then cores=$usable; fi
    printf '%s\n' "$cores"
}

# This process and its ancestors, which are never what the drain waits on.
lineage() {
    local pid=$$
    while [ "$pid" -gt 1 ] 2>/dev/null; do
        printf '%s\n' "$pid"
        pid=$(awk '{ print $4 }' "/proc/$pid/stat" 2>/dev/null) || break
    done
}

# Prints one line per thing the drain waits on and returns 0 where there is none.
quiet() {
    local table load ceiling own blockers
    if [ -n "${DAILY_CLOCKS_PS:-}" ]; then table=$(cat "$DAILY_CLOCKS_PS")
    else table=$(ps -eo pid=,user=,comm=,args=); fi
    own=" $(lineage | tr '\n' ' ') "
    blockers=$(awk -v own="$own" '
        {
            pid = $1; user = $2; comm = $3
            if (index(own, " " pid " ")) next
            args = $0; sub(/^ *[0-9]+ +[^ ]+ +[^ ]+ */, "", args)
            building = comm ~ /^(cargo|rustc|cargo-nextest|clippy-driver|rustdoc|valgrind|callgrind-.*|memcheck-.*|cachegrind-.*)$/
            walking = args ~ /tools\/bounded\.sh|tools\/wait\.sh --start|tools\/batch\.sh gates/
            if (building || walking) printf "pid %s (%s) %s: %s\n", pid, user, comm, substr(args, 1, 130)
        }' <<< "$table")
    load=$(awk '{ print $1 }' "${DAILY_CLOCKS_LOADAVG:-/proc/loadavg}")
    ceiling=$(load_ceiling)
    local status=0
    if [ -n "$blockers" ]; then
        printf '%s\n' "$blockers" | sed 's/^/daily-clocks: waiting on /'
        status=1
    fi
    if awk -v now="$load" -v ceiling="$ceiling" 'BEGIN { exit !(now > ceiling) }'; then
        say "waiting on the load: $load over one minute, against a ceiling of $ceiling physical cores"
        status=1
    fi
    [ "$status" -eq 0 ] && say "drained: nothing building or walking, load $load against $ceiling"
    return "$status"
}

# `quiet`, re-read every thirty seconds for up to `$1` seconds.
drained_within() {
    local deadline=$(( $(date +%s) + $1 ))
    until quiet; do
        if [ "$(date +%s)" -ge "$deadline" ]; then
            say "the machine was not drained in time; nothing taken"
            return 75
        fi
        sleep 30
    done
}

# The commit the newest record names, or the commit `main` stood at a day ago, or the first commit.
default_from() {
    local newest
    newest=$(find "$records" -maxdepth 1 -name '*.md' 2>/dev/null | sort | tail -1)
    if [ -n "$newest" ]; then
        sed -n 's/^Tree: `main` at `\([0-9a-f]*\)`.*/\1/p' "$newest" | head -1
        return
    fi
    local a_day_ago
    a_day_ago=$(git -C "$root" rev-list -1 --before='24 hours ago' HEAD 2>/dev/null || true)
    if [ -n "$a_day_ago" ]; then printf '%s\n' "$a_day_ago"
    else git -C "$root" rev-list --max-parents=0 HEAD | tail -1; fi
}

# The day's record from two walks' output, written to `$5`; returns the verdict's exit status.
record() {
    local launch_log=$1 launch_rc=$2 turn_log=$3 turn_rc=$4 into=$5; shift 5
    local from='' load='not read'
    while [ $# -gt 0 ]; do
        case $1 in
            --from) from=$2; shift 2 ;;
            --load) load=$2; shift 2 ;;
            *) echo "daily-clocks record: no option $1" >&2; return 2 ;;
        esac
    done
    local head subject rows judged outside unjudged count verdict status
    head=$(git -C "$root" rev-parse HEAD)
    subject=$(git -C "$root" log -1 --format=%s HEAD)
    [ -n "$from" ] || from=$(default_from)
    from=$(git -C "$root" rev-parse --verify "$from^{commit}")
    count=$(git -C "$root" rev-list --count "$from..$head")
    rows=$(cat "$launch_log" "$turn_log" | sed -n 's/^clock row: //p')
    judged=$(grep -cE '\| (inside|OUTSIDE|BELOW[^|]*) \|$' <<< "$rows" || true)
    outside=$(grep -cE '\| OUTSIDE \|$' <<< "$rows" || true)
    unjudged=$(grep -cE '\| not judged[^|]*\|$' <<< "$rows" || true)
    # A walk that failed for anything but its clocks — a counted row, a panic — is red too: its
    # clock rows are not a verdict on a program that did not finish (ADR 9415). Status 3 is a walk
    # that judged no clock row, which the walks print as NOT JUDGED.
    if [ "$outside" -gt 0 ] || { [ "$launch_rc" -ne 0 ] && [ "$launch_rc" -ne 3 ]; } ||
        { [ "$turn_rc" -ne 0 ] && [ "$turn_rc" -ne 3 ]; }; then
        verdict=RED status=1
    elif [ "$judged" -eq 0 ]; then
        verdict='NOT JUDGED' status=3
    else
        verdict=GREEN status=0
    fi
    mkdir -p "$(dirname "$into")"
    {
        printf '# The clock rows, %s\n\n' "$(date +%F)"
        printf 'Tree: `main` at `%s` (%s).\n' "$head" "$subject"
        printf 'Taken by `tools/daily-clocks.sh` on a drained machine (ADR 9366, ADR 9415); load at the start: %s.\n' "$load"
        printf 'The merges since the last record, for a bisect: `%s..%s`, %s commit(s).\n\n' \
            "$(git -C "$root" rev-parse --short "$from")" "$(git -C "$root" rev-parse --short "$head")" "$count"
        printf '**%s** — %s clock row(s) judged, %s outside, %s not judged; `launch_path` exit %s, `turn_path` exit %s.\n\n' \
            "$verdict" "$judged" "$outside" "$unjudged" "$launch_rc" "$turn_rc"
        printf '| walk | figure | value | band | verdict |\n|---|---|---|---|---|\n'
        [ -z "$rows" ] || printf '%s\n' "$rows"
        printf '\n## What each walk said last\n\n'
        printf -- '- `launch_path`: %s\n' "$(grep -E '^launch-path: [0-9]+ documents measured' "$launch_log" | tail -1 | cut -c1-600 || true)"
        printf -- '- `turn_path`: %s\n' "$(grep -E 'figures banded|NOT JUDGED' "$turn_log" | tail -1 | cut -c1-600 || true)"
    } > "$into"
    say "$verdict: $judged clock row(s) judged, $outside outside, $unjudged not judged — $into"
    if [ "$status" -eq 1 ]; then
        say "bisect within the day's merges: git log --oneline $from..$head"
        git -C "$root" log --oneline "$from..$head" | sed 's/^/daily-clocks:   /'
    fi
    return "$status"
}

# The builds both walks need, in their order; each is `cargo build` arguments.
builds=(
    "--release -p pdf-sandbox --bins"
    "--release -p pdf-script-worker --features engine --bins --example script_first_run"
    "--release -p viewer-ui --example launch_heap"
)
# Each walk: its name, its clock variable, and its `cargo test` arguments.
walks=(
    "launch_path PDFVIEWER_LAUNCH_CLOCKS -p viewer-ui --test launch_path"
    "turn_path PDFVIEWER_TURN_CLOCKS -p render-raster --test turn_path"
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
    [ -n "$from" ] || from=$(default_from)
    say "main at $(git rev-parse --short HEAD); the day's merges $(git rev-parse --short "$from")..$(git rev-parse --short HEAD), $(git rev-list --count "$from..HEAD") commit(s)"
    local day logs into
    day=$(date +%F)
    logs=$logs_root/$day
    into=$records/$day.md
    [ ! -e "$into" ] || into=$records/$day-$(date +%H%M).md
    if [ -n "$dry" ]; then
        quiet || say "a run now would wait for the above (--wait <s>) or stop with 75"
        local each
        for each in "${builds[@]}"; do say "would build: cargo build $each"; done
        for each in "${walks[@]}"; do
            set -- $each
            say "would build: cargo test --release ${*:3} --no-run"
        done
        for each in "${walks[@]}"; do
            set -- $each
            say "would walk, alone, once drained: tools/bounded.sh --lock --clock --tree 12 --round daily-clocks --nice 0 -- env $2=1 cargo test --release ${*:3} -- --ignored --nocapture > $logs/$1.log"
        done
        say "would write: $into"
        return 0
    fi
    drained_within "$wait" || return $?
    local load_at_start
    load_at_start=$(awk '{ print $1 " " $2 " " $3 }' /proc/loadavg)
    mkdir -p "$logs"
    export CARGO_INCREMENTAL=0
    local each
    for each in "${builds[@]}"; do
        # shellcheck disable=SC2086 # the arguments are separate words
        "$here/bounded.sh" --tree 8 -- cargo build $each >> "$logs/build.log" 2>&1 ||
            { say "refused: cargo build $each failed — $logs/build.log"; return 2; }
    done
    for each in "${walks[@]}"; do
        set -- $each
        "$here/bounded.sh" --tree 8 -- cargo test --release "${@:3}" --no-run >> "$logs/build.log" 2>&1 ||
            { say "refused: the $1 build failed — $logs/build.log"; return 2; }
    done
    local launch_rc=0 turn_rc=0 rc
    for each in "${walks[@]}"; do
        set -- $each
        drained_within "$wait" || return $?
        say "walking $1 alone, its clocks asked for — $logs/$1.log"
        rc=0
        "$here/bounded.sh" --lock --clock --tree 12 --round daily-clocks --nice 0 -- \
            env "$2=1" cargo test --release "${@:3}" -- --ignored --nocapture > "$logs/$1.log" 2>&1 || rc=$?
        # The status a walk that judged nothing has everywhere else (ADR 3958): read off its output,
        # because the harness exits 101 for any failed test.
        if [ "$rc" -ne 0 ] && "$here/state.sh" --judged-nothing < "$logs/$1.log"; then rc=3; fi
        say "$1 exit $rc"
        if [ "$1" = launch_path ]; then launch_rc=$rc; else turn_rc=$rc; fi
    done
    record "$logs/launch_path.log" "$launch_rc" "$logs/turn_path.log" "$turn_rc" "$into" \
        --from "$from" --load "$load_at_start"
}

case "${1:-}" in
    quiet) quiet ;;
    record) shift; record "$@" ;;
    -h|--help) awk 'NR < 3 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "${BASH_SOURCE[0]}" ;;
    *) run "$@" ;;
esac
