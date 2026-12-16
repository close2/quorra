#!/usr/bin/env bash
#
# Reads a corpus walk's `slow` entries under the owner's A2460 (ADR 7997), and says of each, on one
# line, whether it holds a merge.
#
#   tools/slow-release.sh <walk output>      every entry of a run of `pdf-model`'s corpus test
#   tools/slow-release.sh --entry '<line>'   one `slow: <name>: <s> s at load <l>` line, as the walk prints it
#
# `pdf-model`'s corpus walk times each document by the wall clock while every other document runs
# beside it, and calls one past thirty seconds `slow` (`tests/corpus.rs`, `PER_DOCUMENT_BUDGET`).
# That clock is a detector: at a load of fifty it reads the machine as much as the page (ADR 7877).
# So an entry is released — it holds no merge — when all three of these are read, and held otherwise:
#
#   1. the walk read it at a one-minute load over ten (a quiet machine has no load to blame);
#   2. the document runs under the walk's thirty seconds alone: the least wall of this tree's runs;
#   3. `examples/open_one` (the walk's work for one document: open, page one, interpret, the CPU
#      raster), two runs an arm alternated `main`, tree, tree, `main`, each under `perf stat -e
#      instructions:u` and `ulimit -v`, counts for every run of this tree within 0.5 % of the mean of
#      `main`'s. Counts, never seconds, decide what the change did (ADR 5021); 0.5 % is ADR 7061's
#      width for a child that waits on nothing, and a CPU draw waits on nothing.
#
# There is no list of documents: a new slow page is a regression until its count says otherwise.
# A machine that refuses `perf stat`, a run that fails, and a load the walk could not read all hold.
#
# Reading a whole walk's output, the script first asks for the line the test prints only when every
# other assertion of the run has passed ("held by slow entries alone"); without it the run failed for
# something else and nothing here can release it. Exit 0: every entry released. Exit 1: one or more
# held. Exit 2: nothing to read.
#
# `main`'s arm is built from `git archive` of `$SLOW_RELEASE_BASE` (default `main`) under
# `$SLOW_RELEASE_HOME/<commit>` (default `~/scratch/slow-release`), in the walk's `gates` profile,
# with this tree's checked-out submodules linked in rather than fetched: a change that moves a
# submodule's pin is therefore read in both arms at the new pin, a cost written down here. The build
# is kept for the next reading of the same commit, and a build of any other commit is deleted.
# This tree's arm is built in `$SLOW_RELEASE_TREE` (default: this repository; a copy of it with a
# change planted is how the script's own refusal is shown) into
# `$SLOW_RELEASE_TARGET` (default `$CARGO_TARGET_DIR`, else `<tree>/target`), the walk's own.
set -euo pipefail
task_budget=$("$(dirname "${BASH_SOURCE[0]}")/bounded.sh" --task-budget)
ulimit -u "$task_budget"

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
tree=${SLOW_RELEASE_TREE:-$repo}
base=${SLOW_RELEASE_BASE:-main}
home=${SLOW_RELEASE_HOME:-$HOME/scratch/slow-release}
target=${SLOW_RELEASE_TARGET:-${CARGO_TARGET_DIR:-$tree/target}}
vmem_gib=${SLOW_RELEASE_VMEM_GIB:-16}

# The owner's three figures (A2460), each in its own unit.
LOAD_OVER=10
ALONE_UNDER_S=30
WITHIN_PERCENT=0.5

entries=()
case "${1:-}" in
    --entry)
        [ $# -eq 2 ] || { echo "usage: tools/slow-release.sh --entry '<slow line>'" >&2; exit 2; }
        entries=("$2")
        ;;
    ""|-h|--help)
        sed -n '3,6p' "$0" >&2; exit 2
        ;;
    *)
        [ -r "$1" ] || { echo "slow-release: cannot read $1" >&2; exit 2; }
        if ! grep -q '^held by slow entries alone' "$1"; then
            echo "slow-release: $1 was not held by slow entries alone; nothing here releases it (ADR 7997)"
            exit 2
        fi
        mapfile -t entries < <(grep -oE 'slow: .+: [0-9.]+ s at load [^ ]+$' "$1" | sort -u)
        ;;
esac
if [ ${#entries[@]} -eq 0 ]; then
    echo "slow-release: no slow entry to read (ADR 7997)"; exit 2
fi

export CARGO_INCREMENTAL=0
build() { # <source tree> <target dir>
    (cd "$1" && CARGO_TARGET_DIR=$2 nice -n 19 cargo build --profile gates -q -p pdf-model --example open_one &&
        CARGO_TARGET_DIR=$2 nice -n 19 cargo build --profile gates -q -p pdf-sandbox --bins) >&2
}

# Built on the first entry that needs counting, so an entry held by its load costs no build.
built=
arms() {
    [ -n "$built" ] && return 0
    commit=$(git -C "$repo" rev-parse --verify "$base^{commit}")
    main_src=$home/$commit/src
    main_bin=$home/$commit/target/gates/examples/open_one
    if [ ! -x "$main_bin" ]; then
        rm -rf "$main_src"; mkdir -p "$main_src"
        git -C "$repo" archive "$commit" | tar -x -C "$main_src"
        git -C "$repo" config -f .gitmodules --get-regexp '\.path$' | while read -r _ path; do
            if [ -e "$repo/$path" ]; then mkdir -p "$(dirname "$main_src/$path")"; rmdir "$main_src/$path" 2>/dev/null || true; ln -sfn "$repo/$path" "$main_src/$path"; fi
        done
        echo "slow-release: building $base ($commit) under $home/$commit" >&2
        build "$main_src" "$home/$commit/target"
    fi
    find "$home" -mindepth 1 -maxdepth 1 -type d ! -name "$commit" -exec rm -rf {} +
    branch_bin=$target/gates/examples/open_one
    echo "slow-release: building this tree's arm into $target" >&2
    build "$tree" "$target"
    built=1
}

# One child: prints "<user instructions> <wall ms>", or fails.
count() { # <binary> <document>
    local stat start end
    stat=$(mktemp)
    start=$(date +%s%N)
    if ! (ulimit -v $((vmem_gib << 20)) && perf stat -x, -e instructions:u -o "$stat" -- "$1" "$2" > /dev/null 2>&1); then
        rm -f "$stat"; return 1
    fi
    end=$(date +%s%N)
    local instructions
    instructions=$(awk -F, '$3 ~ /^instructions/ { print $1 }' "$stat"); rm -f "$stat"
    [[ "$instructions" =~ ^[0-9]+$ ]] || return 1
    echo "$instructions $(((end - start) / 1000000))"
}

released=0 held=0
for entry in "${entries[@]}"; do
    if ! [[ "$entry" =~ ^slow:\ (.+):\ ([0-9.]+)\ s\ at\ load\ ([^ ]+)$ ]]; then
        echo "slow-release: held — an entry this script cannot read: $entry (ADR 7997)"; held=$((held + 1)); continue
    fi
    name=${BASH_REMATCH[1]} taken=${BASH_REMATCH[2]} load=${BASH_REMATCH[3]}
    say() { echo "slow-release: $name: $1 — walk $taken s at load $load; $2 (ADR 7997)"; }
    if ! [[ "$load" =~ ^[0-9.]+$ ]] || ! awk -v l="$load" -v o=$LOAD_OVER 'BEGIN { exit !(l > o) }'; then
        say held "a load of $LOAD_OVER or under, or none read: a quiet machine has no load to blame"; held=$((held + 1)); continue
    fi
    document=$tree/doc/pdf.js/test/pdfs/$name
    if [ ! -r "$document" ]; then
        say held "$document is not on disk"; held=$((held + 1)); continue
    fi
    arms
    # Alternated, the order flipped in the second pair, so a load that rises through the reading
    # falls on both arms alike (ADR 7061).
    m1=$(count "$main_bin" "$document") && b1=$(count "$branch_bin" "$document") &&
        b2=$(count "$branch_bin" "$document") && m2=$(count "$main_bin" "$document") || {
        say held "a counted run failed, or perf stat was refused"; held=$((held + 1)); continue
    }
    verdict=$(awk -v m1="$m1" -v m2="$m2" -v b1="$b1" -v b2="$b2" -v over=$ALONE_UNDER_S -v within=$WITHIN_PERCENT '
        BEGIN {
            split(m1, a, " "); split(m2, b, " "); split(b1, c, " "); split(b2, d, " ")
            mean = (a[1] + b[1]) / 2
            e1 = (c[1] - mean) / mean * 100; e2 = (d[1] - mean) / mean * 100
            worst = (e1 < 0 ? -e1 : e1) > (e2 < 0 ? -e2 : e2) ? e1 : e2
            alone = (c[2] < d[2] ? c[2] : d[2]) / 1000
            ok_count = (worst < 0 ? -worst : worst) <= within
            ok_alone = alone < over
            printf "%s alone %.1f s %s %d s; user instructions main %.3f/%.3f G, this tree %.3f/%.3f G, worst %+.2f %% %s %s %%\n",
                (ok_count && ok_alone) ? "released" : "held", alone, ok_alone ? "<" : "not under", over,
                a[1] / 1e9, b[1] / 1e9, c[1] / 1e9, d[1] / 1e9, worst, ok_count ? "within" : "past", within
        }')
    word=${verdict%% *}
    say "$word" "${verdict#* }"
    if [ "$word" = released ]; then released=$((released + 1)); else held=$((held + 1)); fi
done
echo "slow-release: $released released, $held held (ADR 7997)"
[ "$held" -eq 0 ]
