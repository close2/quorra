#!/usr/bin/env bash
#
# A batch of parallel rounds in one worktree, and the merge that follows it.
#
# Six rounds run in ONE worktree on ONE short-lived branch, each briefed with the ledger rows it
# must close, and the merge runs `doc/todo/02` §2's tier 2 and tier 3 once for all of them
# (ADR 1036: the corpus walks caught one self-introduced defect in 98 sessions and raised
# fourteen false alarms at ~25 minutes a round; once per batch they take ~12 minutes and are
# believed). `tools/worktree.sh` is the per-round shape with a build directory each; this one
# has one build directory for every batch, named in the worktree's `.cargo/config.toml`. Not the
# main checkout's: cargo names a path package's artefacts relative to its workspace root, so the
# main checkout and the worktree write the same files, and one built in the main checkout after
# the worktree's sources were written is taken as fresh by the worktree — a `conformance` built
# there reads the main checkout's ledger from every sibling's `cargo test` (trap 50's shape, ADR
# 1440). One directory for every batch rather than one each, because the worktree's path is the
# same every batch, so the second batch finds it warm and a cold build is paid once.
#
#   tools/batch.sh open  batch-1038-1043   # worktree at $BATCH_WORKTREE, guard on
#   tools/batch.sh gates --train           # ONE command for the clerk of a train: every walk its tree owes, each owed
#                                          # until it is green; exit 0 only where none is red, held or due (ADR 10310)
#   tools/batch.sh gates --list            # what `--train` would run and what it would leave out, with the reasons
#   tools/batch.sh gates --week            # the walks of hours whose last green is a week old, and nothing else
#   tools/batch.sh gates --merge           # the merge's tiers 2 and 3, one line per gate, into batch-gates.log
#   tools/batch.sh gates --merge --clocks  # the same, with every clock row taken: launch_path's, turn_path's and the
#                                          # windows' own launches, which a merge otherwise does not run (ADRs 9366, 9782)
#   tools/batch.sh raster-examples         # CI's raster examples with --check under Xvfb (one gate of those)
#   tools/batch.sh arms [<dir>]            # HEAD's six corpus arms, by page, once a batch (open runs it)
#   tools/batch.sh export 1527 [--as head] [--seed dir] [--patch f]... [path]...  # a round's HEAD plus its own hunks
#   tools/batch.sh export-sums 1527 [--as head]  # the export's binaries' SHA-256, after its build
#   tools/batch.sh check                   # what a merge would otherwise look at by hand, one line each
#   tools/batch.sh summary <gate> < <out>  # the summary a gate's line in the log carries, read from its output
#   tools/batch.sh commit /path/message    # stage the whole population by name, count it, commit
#   tools/batch.sh install                 # after the fast-forward: what a person runs, into main's target/
#   tools/batch.sh close batch-1038-1043   # after `git merge --ff-only` on main: remove both
#
# `commit`, the fast-forward and `close` are three commands, run one at a time with each one's
# output read before the next is typed. Chained with `;` or `&&` they are how batch thirty-five's
# worktree was deleted with 128 files in it (ADR 1313): a refused `git add` let a commit of one
# deletion through, the fast-forward took that, and the close removed the tree. `close` now
# refuses a worktree holding anything uncommitted outside `scratchpad/`, and offers no `--force`.
#
# Checked by `cargo test -p conformance --test batch`, which runs this script against a
# throwaway repository (`BATCH_WORKTREE` moves the worktree there; nothing else reads it).
#
# The loop itself is `doc/todo/02` §8. The gitlink guard is the same one `tools/worktree.sh`
# carries, for the same incident: a symlink where git expects a submodule is staged as a blob
# by any blanket `git add`, and `git status` cannot see it because the index already agrees
# with the working tree (doc/habits/tests-gates-and-reports.md).

set -euo pipefail

root=$(dirname "$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --path-format=absolute --git-common-dir)")
# Every machine-local place below is `tools/places.sh`'s, each overridable by the environment
# (ADR 2656).
. "$(dirname "${BASH_SOURCE[0]}")/places.sh"
# Every walk that runs `mutool` as a reference draws on the pinned build `tools/build-mupdf.sh`
# makes, handed over by the one setting `pdfref` reads rather than found on `PATH` (ADR 4309).
export PDFREF_MUTOOL="${PDFREF_MUTOOL:-$PDF_VIEWER_MUPDF/install/bin/mutool}"
wt=$BATCH_WORKTREE
log=$BATCH_GATES_LOG

# Every subcommand runs under the agent's task budget, RLIMIT_NPROC, read from `tools/bounded.sh`,
# where the figure is written once: `gates`, `open`'s warm-up, the raster examples and `install`
# build and walk, and `check` runs cargo. The limit the calling shell held is read first, so that
# `check` can say whether the merge that ran it was under the bound itself (trap 116, ADR 1612). A
# limit already at or under the budget is kept, since a shell may lower its own but not raise it.
tasks_where_called=$(ulimit -u)
task_budget=$("$(dirname "${BASH_SOURCE[0]}")/bounded.sh" --task-budget)
[ "$tasks_where_called" != unlimited ] && [ "$tasks_where_called" -le "$task_budget" ] ||
    ulimit -u "$task_budget"

# The batch directory's `debug` profile against `doc/environment.md`'s hundred-gigabyte rule.
# Printed and never acted on: the prune is the orchestrator's, made between `close` and the next
# `open` with no round running, and `open`'s warm build is the first thing to write there again,
# so `open` says it before the worktree exists and `close` after the worktree is gone. The rule
# is in KiB (`du -sk`) so a test can plant a tree over a smaller one (ADR 1526).
debug_over_the_rule() {
    local target=$BATCH_TARGET_DIR
    local rule=${BATCH_DEBUG_RULE_KIB:-104857600} size
    [ -d "$target/debug" ] || return 0
    size=$(du -sk "$target/debug" 2>/dev/null | cut -f1)
    [ -n "$size" ] && [ "$size" -gt "$rule" ] || return 0
    echo "$target/debug is $(du -sh "$target/debug" 2>/dev/null | cut -f1), over the 100 GB rule in doc/environment.md; the prune, between close and open with no round running:"
    echo "    rm -rf $target/debug"
}

open_batch() {
    local branch=$1
    [ -e "$wt" ] && { echo "$wt exists — close the previous batch first"; return 1; }
    debug_over_the_rule
    git -C "$root" worktree add -q -b "$branch" "$wt" HEAD
    # Only where the tree's own `.gitignore` says the file is a checkout's own, so that it can
    # never become part of a batch's population.
    if git -C "$wt" check-ignore -q .cargo/config.toml; then
        mkdir -p "$wt/.cargo"
        printf '[build]\ntarget-dir = "%s"\n' \
            "$BATCH_TARGET_DIR" > "$wt/.cargo/config.toml"
    fi
    for r in doc/pdfa corpus-cache tmp fuzz/corpus fuzz/artifacts; do
        [ -e "$root/$r" ] || continue
        rm -rf "${wt:?}/$r"; ln -sfn "$root/$r" "$wt/$r"
    done
    # The local-only documents and conversions, ignored. A path the checkout brought is a tracked
    # link into the submodule `doc/specs` (ADR 5429), and stays as it was committed.
    for f in "$root"/doc/*.pdf "$root"/doc/md/*; do
        local here="$wt/${f#"$root"/}"
        [ -e "$f" ] && [ ! -e "$here" ] && [ ! -L "$here" ] || continue
        mkdir -p "$(dirname "$here")"; ln -s "$f" "$here"
    done
    # Submodules: link the content, keep the gitlink, pin it. Population derived from the index.
    while read -r sha path; do
        rm -rf "${wt:?}/$path"; ln -sfn "$root/$path" "$wt/$path"
        git -C "$wt" update-index --cacheinfo "160000,$sha,$path"
        git -C "$wt" update-index --skip-worktree -- "$path"
    done < <(git -C "$wt" ls-files --stage | awk '$1 == "160000" { print $2, $4 }')
    echo "$branch: $wt  (status: $(git -C "$wt" status --short | wc -l) changed; must be 0)"
    warm
    arms_at_open
}

# The batch's first build, started by `open` and left running while the briefs are written, so
# that the rounds find the build directory warm rather than six of them meeting it cold at once:
# cargo's lock on a profile's directory queues every other `dev` build behind the first, and the
# first is the whole workspace (ADR 1451 has the figures). Detached, because its cost is the
# orchestrator's, paid while it writes; a round that arrives first waits on cargo's lock exactly as
# it would wait on a sibling. Skipped where the tree has no workspace manifest (the throwaway
# repository `tests/batch.rs` opens) or `BATCH_WARM=0`. Only `dev`: the directory persists, so the
# `release` and `gates` profiles already hold their dependencies, and what they would rebuild here
# is the merge's workspace crates, which the first sibling to edit a low crate rebuilds again
# (ADR 1463 has the figures).
warm() {
    [ "${BATCH_WARM:-1}" = 0 ] || [ ! -f "$wt/Cargo.toml" ] && return 0
    detach scratchpad/open/build.log "warming the build directory" cargo build --workspace --all-targets
}

# `detach LOG WHAT COMMAND…` starts COMMAND in the worktree in a session of its own, every standard
# stream on LOG (relative to the worktree) or `/dev/null`, prints WHAT with the pid, and returns at
# once. The `;` after `cd` is the construction: `&` binds looser than `&&`, so in `cd … && setsid …
# &` it would put the whole list in a background copy of this shell, and that copy holds the
# caller's standard output open until the command ends — a caller reading the pipe to its end, as a
# command substitution or an agent's shell does, waits out the arms export's half-hour (ADR 1662).
detach() {
    local log=$1 what=$2
    shift 2
    mkdir -p "$wt/$(dirname "$log")"
    (cd "$wt" || exit 1
     setsid nohup "$@" > "$log" 2>&1 < /dev/null &
     echo "$what: pid $!, $log")
}

# HEAD's six corpus arms, exported once per batch so that a pixels round compares its pages against
# them and exports nothing: five pixel rounds in nine batches built and walked HEAD again for that
# comparison (ADR 1638 section 4). An arm is one lane (`cpu`, `gpu`, `compute`) at one scale (1, 4)
# of `render-raster`'s corpus gate, and the export is two files an arm: `<lane>-<scale>x.txt`, the
# gate's own `--nocapture` output, and `<lane>-<scale>x.tsv`, the per-page `PDFVIEWER_RASTER_TIMES`
# file whose fourth column is the frame's digest (ADR 1443) — the gate's printed output names only
# the pages that differ from the oracle, so a comparison by page reads the second. Into
# `$BATCH_ARMS_ROOT/arms-<first>/`, the batch's first session read off the branch name, or the directory
# given; `README`'s first line names the commit, which is what keys the export.
#
# **It is HEAD's only if the tree is.** So it refuses a worktree holding anything uncommitted
# outside `scratchpad/`, and `open` starts it before any round is briefed. The test binary and the
# sandbox worker are built once and copied out of the build directory, and all six arms run the
# copies under one hold of the heavy-walk lock: a sibling's edit, or a sibling's `--bins` rebuild,
# landing between two arms would otherwise be built into the second (trap 109), and the export
# would be of no commit. The copies' digests go into `README` and the copies are deleted. An export
# already complete for this commit is kept; one for another commit is refused, never overwritten.
arms_complete() {
    local out=$1 commit=$2 arm
    [ "$(head -1 "$out/README" 2>/dev/null | awk '{ print $4 }' | tr -d ,)" = "$commit" ] || return 1
    grep -q '^done ' "$out/README" && ! grep -q ' exit [0-9]' "$out/README" || return 1
    for arm in $arm_names; do [ -s "$out/$arm.tsv" ] || return 1; done
}
arm_names="cpu-1x gpu-1x compute-1x cpu-4x gpu-4x compute-4x"

export_arms() {
    cd "$wt" || return 1
    local out=${1:-} commit branch dirty
    commit=$(git -C "$wt" rev-parse HEAD)
    if [ -z "$out" ]; then
        branch=$(git -C "$wt" rev-parse --abbrev-ref HEAD)
        [[ "$branch" =~ ^batch-([0-9]+)-[0-9]+$ ]] ||
            { echo "arms: $branch does not name its first session as batch-<first>-<last>; give the directory"; return 1; }
        out=$BATCH_ARMS_ROOT/arms-${BASH_REMATCH[1]}
    fi
    dirty=$(population | tr '\0' '\n') || { echo "arms: cannot read $wt's status — nothing exported"; return 1; }
    [ -z "$dirty" ] || {
        echo "arms: $wt holds $(printf '%s\n' "$dirty" | grep -c .) uncommitted path(s) outside scratchpad/, so an export from it would be of no commit — export at open, or from a clean checkout of HEAD:"
        printf '%s\n' "$dirty" | head -10 | sed 's/^/    /'
        return 1
    }
    if [ -e "$out/README" ]; then
        local named; named=$(head -1 "$out/README" | awk '{ print $4 }' | tr -d ,)
        [ "$named" = "$commit" ] ||
            { echo "arms: $out holds the arms of ${named:-no commit}, not $commit — move it aside; an export is never overwritten by another commit's"; return 1; }
        arms_complete "$out" "$commit" && { echo "arms: $out holds every arm of $commit already"; return 0; }
    fi
    [ -f "$wt/Cargo.toml" ] || { echo "arms: no workspace at $wt"; return 1; }
    # The lock is the wrapper's, so that the export's queue and its hold are a line of the lock's
    # log as every other walk's are (ADR 1646), and what runs under it is this script's `arms-held`.
    # The lock first and the directory after it, so that a second export of the same directory
    # queues behind the first and then finds it complete rather than writing beside it.
    # A large walk, on the lock's first lane: its two builds run inside the hold and a cold build
    # is not held to a small walk's 6 GiB, and a killed export costs the batch its pixels baseline.
    # A round's small walks run beside it on the second lane (ADR 1684).
    local asked rc=0
    asked=$(date +%s)
    "$wt/tools/bounded.sh" --lock --round arms --tree 12 -- \
        "$wt/tools/batch.sh" arms-held "$out" "$commit" "$asked" || rc=$?
    arms_released "$out" "$commit" "$asked"
    return "$rc"
}

# When the export's hold of the lock ended, in the lock log's own words (ADR 1806). `done` is written
# by `arms-held` inside the hold, so it says when the walking ended and what the README's own clock
# read since the ask; the hold ends after it, when the wrapper writes its line and lets the lanes
# go. So once the wrapper has returned, the line it wrote — the one whose command is this export's
# own `arms-held` with the second it asked at — is copied into the README up to its `cmd=`, after the
# clock's time at the return, which is the release. A README this run did not write — an export the
# hold found complete, whose `released` line is its first hold's — is left as it is, and a hold on
# no line of the log is said rather than left out.
arms_released() {
    local out=$1 commit=$2 asked=$3 log=$HEAVY_WALK_LOG words line
    [ -f "$out/README" ] && ! grep -q '^released ' "$out/README" || return 0
    # The command as the wrapper words it on its line, cut where it cuts it, so a long path matches.
    words=$(printf '%s ' "$wt/tools/batch.sh" arms-held "$out" "$commit" "$asked" | tr '\n\t' '  ' | cut -c1-200)
    line=$(awk -v words="$words" '$3 == "round=arms" && index($0, " cmd=") &&
        substr($0, index($0, " cmd=") + 5) == words' "$log" 2>/dev/null | tail -1)
    if [ -n "$line" ]; then
        echo "released $(date '+%Y-%m-%d %H:%M:%S'), the lock's line: ${line%% cmd=*}" >> "$out/README"
    else
        echo "released $(date '+%Y-%m-%d %H:%M:%S'), on no line of $log" >> "$out/README"
    fi
}

# Whether this process runs under a hold of the heavy-walk lock. The wrapper keeps the lock's
# descriptor and hands its command a marker instead, `HEAVY_WALK_HELD_BY`, so a daemon the walk
# starts does not keep the lock after it (ADR 1674); whether the marker names an ancestor that holds
# the descriptor is the wrapper's question to answer, asked of it rather than answered twice. A
# descriptor this process has itself — a bare `flock <lock>` above it — is a hold as well.
holds_the_lock() { "$(dirname "${BASH_SOURCE[0]}")/bounded.sh" --held; }

# The export itself, run by `arms` under the lock it took: OUT, the commit it is of, and the second
# the lock was asked for. Not a command to type, and it refuses where it runs under no hold,
# since six arms walked beside another walk are what the lock exists to prevent.
arms_held() {
    cd "$wt" || return 1
    local out=$1 commit=$2 queued=$3 bin=$1/bin exe rc arm lane scale
    holds_the_lock ||
        { echo "arms-held: run by \`tools/batch.sh arms\`, under the heavy-walk lock it takes through tools/bounded.sh --lock"; return 1; }
    arms_complete "$out" "$commit" && { echo "arms: $out holds every arm of $commit already"; return 0; }
    mkdir -p "$out"
    printf 'HEAD arms of %s, exported %s from %s\nfiles: <lane>-<scale>x.txt = the corpus gate'"'"'s --nocapture output; <lane>-<scale>x.tsv = its PDFVIEWER_RASTER_TIMES file, one page a line: name, oracle ms, raster ms, frame digest, mean error\n' \
        "$commit" "$(date '+%Y-%m-%d %H:%M')" "$wt" > "$out/README"
    echo "lock: queued $(($(date +%s) - queued)) s, held from $(date '+%H:%M:%S')" >> "$out/README"
    # One build for every arm, and the test binary's path asked of Cargo rather than guessed (trap 15).
    if RAYON_NUM_THREADS=4 "$wt/tools/bounded.sh" --tree 12 -- cargo build --profile gates -p pdf-sandbox --bins > "$out/build.log" 2>&1 &&
        RAYON_NUM_THREADS=4 "$wt/tools/bounded.sh" --tree 12 -- cargo test --profile gates -p render-raster --test corpus --no-run \
            --message-format=json-render-diagnostics > "$out/build.json" 2>> "$out/build.log"; then
        exe=$(grep -o '"executable":"[^"]*"' "$out/build.json" | tail -1 | sed 's/^"executable":"//; s/"$//' || true)
    fi
    rm -f "$out/build.json"
    local worker; worker=$(dirname "${exe:-/nonexistent/x}")/../pdf-sandbox-worker
    if [ -z "${exe:-}" ] || [ ! -x "$exe" ] || [ ! -x "$worker" ]; then
        echo "build exit 1 — no test binary or no worker; build.log says why" >> "$out/README"
        echo "arms: the build failed — $out/build.log"; return 1
    fi
    mkdir -p "$bin"; cp "$exe" "$bin/corpus"; cp "$worker" "$bin/pdf-sandbox-worker"
    (cd "$bin" && sha256sum corpus pdf-sandbox-worker) | sed 's/^/built: /' >> "$out/README"
    if [ -n "$(population | tr '\0' '\n')" ]; then
        echo "tree exit 1 — a path changed in $wt while the build ran, so the binaries are of no commit" >> "$out/README"
        rm -rf "$bin"
        echo "arms: the tree changed under the build — nothing walked"; return 1
    fi
    for arm in $arm_names; do
        lane=${arm%-*}; scale=${arm#*-}; scale=${scale%x}
        (cd "$wt/crates/render-raster" &&
            RAYON_NUM_THREADS=4 PDFVIEWER_RASTER_SCALE=$scale PDFVIEWER_RASTER_COVERAGE=$lane \
            PDFVIEWER_RASTER_TIMES=$out/$arm.tsv PDF_SANDBOX_WORKER=$bin/pdf-sandbox-worker \
            "$wt/tools/bounded.sh" --tree 12 -- "$bin/corpus" --ignored --nocapture) > "$out/$arm.txt" 2>&1 && rc=0 || rc=$?
        if [ "$rc" -eq 0 ] && ! grep -qE 'test result: ok\. [1-9][0-9]* passed' "$out/$arm.txt"; then rc=98; fi
        [ "$rc" -eq 0 ] && [ -s "$out/$arm.tsv" ] || echo "$arm exit $rc" >> "$out/README"
        printf 'arms: %-11s exit=%s  %s page line(s)\n' "$arm" "$rc" "$(wc -l < "$out/$arm.tsv" 2>/dev/null || echo 0)"
    done
    rm -rf "$bin"
    echo "done $(date '+%Y-%m-%d %H:%M'), the lock held $(($(date +%s) - queued)) s from the queue's start" >> "$out/README"
    arms_complete "$out" "$commit" || { echo "arms: $out is incomplete — README names the arm"; return 1; }
    echo "arms: $out holds every arm of $commit"
}

# `open`'s call of the above, detached as `warm` is and for the same reason: its cost is the
# orchestrator's, paid while the briefs are written, and it reads the tree before any round edits it.
# Started second and beside the warm build rather than after it: the warm build is the rounds' and
# runs at the caller's priority, the export's builds and walks at the wrapper's nice 19 behind it,
# and the export's own build — the minute in which a round's first edit would make it refuse — is
# not pushed back by the warm build's two (ADR 1662). Skipped where `warm` is skipped, and by
# `BATCH_ARMS=0`.
arms_at_open() {
    [ "${BATCH_ARMS:-1}" = 0 ] || [ ! -f "$wt/Cargo.toml" ] && return 0
    detach scratchpad/open/arms.log "exporting HEAD's six corpus arms" "$wt/tools/batch.sh" arms
}

# One line per gate: name, exit, the seconds it ran, the seconds it queued for the lock before
# that, and the gate's own summary line. A failure's last thirty lines go beside the log under the
# gate's name, so a merge reads one file and opens one more. The two clocks are apart because they
# answer different questions: `wall` is what the gate costs — its build and its walk, which the
# test's own "finished in" leaves out — and `wait` is what the machine's other walks cost it; a
# dear gate is read off the first and never the second. `tools/state.sh gates-cost` prints them
# (ADR 1476).
#
# Every gate runs behind the heavy-walk lock with four rayon threads: the rounds take the same lock
# for their own corpus walks, so at most one heavy walk is on the machine at a time across the
# batch. On 2026-09-15 six rounds and a merge walked the corpus at once and the whole process was
# killed (raster_golden alone peaks past 7 GiB at twelve threads); the lock costs wall-clock and a
# kill costs the batch. The lock is taken by `tools/bounded.sh --lock`, `--round` the batch's
# branch, so that the merge's holds are lines of the lock's log beside its rounds' and
# `tools/state.sh gates-cost` reads both (ADR 1646, 1662); under the wrapper's ceilings, which are
# the ones every round runs these gates under, and at the caller's priority rather than the
# wrapper's nice 19, because a timing gate's band is a claim about the program a person runs.
#
# The two clocks are the wrapper's: its last line says how long the command ran once the lock was
# granted (`bounded: … after <n>s`, printed after a nested wrapper's own), so `wall` is that and
# `wait` the rest of the time since the lock was asked for. A line with no such sentence is a
# wrapper that never started the command, and its time is all `wall`.
#
# A gate in `clock_gates` is a clock run (`--clock`): its verdict is a time — a band, a floor, or a
# reference program held to a budget, which a loaded machine fails without a defect in either
# (`doc/todo/02` section 2, "Run the sequence on a quiet machine") — so it takes both of the lock's
# lanes and runs alone. Every other gate is a large walk, under the 12 GiB ceiling the gates were
# always run under, on the first lane (ADR 1684).
device_gates="t2-turn_path t2-launch_path t2-raster_examples t3-render_raster t3-raster_adapters"
# The two walks over every document of the crawl that holds a script, which take over an hour each
# because they open ninety thousand files to find them. Their short form, `t2-script_held` and
# `t2-script_held_engine`, walks the documents found the last time and answers for a merge; the whole
# walk, which alone can find a new one, is owed once a week (`--week`, ADR 10311).
weekly_gates="t2-script_corpus t2-script_corpus_engine"
clock_gates="t2-transform-gate t2-turn_path t2-launch_path t2-toolkit_launch t2-window_stages t3-oracle t3-text_extract t3-render_raster t3-foreign_corpus"
#
# `run` is the door: every line of `gates()` goes through it, and what it does with the line is the
# mode's. Under `--plan` it writes the line down and runs nothing, so that the list the owed walks are
# chosen from is this file's own; with a plan made (`--train`, `--week`) it runs the line only where
# the plan says so; and otherwise it runs it.
run() {
    local name=$1 verdict size why
    if [ -n "$planning" ]; then
        shift; printf '%s\t%s\n' "$name" "$(gate_words "$@")" >> "$planning"; return 0
    fi
    [ -n "$plan" ] || { run_gate "$@"; return 0; }
    if [[ "$name" == build-* ]]; then shift; pending_builds+=("$name $*"); return 0; fi
    IFS=$'\t' read -r verdict size why < <(awk -F'\t' -v n="$name" '$1 == n { print $2 "\t" $3 "\t" $4 }' "$plan")
    [ "$verdict" = due ] && [ "$owed_mode" = --week ] && verdict=run
    [ "$verdict" = run ] && [ "$owed_mode" = --week ] && [[ " $weekly_gates " != *" $name "* ]] && return 0
    # A gate that would open the graphics card while the marker of its last hang stands is stopped by
    # `gpu_lock.rs` anyway; not started, it is said to be owed rather than red (ADR 2665).
    if [ "$verdict" = run ] && [[ " $device_gates " == *" $name "* ]] &&
        [ -n "$PDF_VIEWER_GPU_LOCK" ] && [ -e "$PDF_VIEWER_GPU_LOCK.pdf-viewer-hung" ]; then
        verdict=held why="$PDF_VIEWER_GPU_LOCK.pdf-viewer-hung stands; run this command again once it is gone"
    fi
    if [ "$verdict" != run ]; then
        printf '%-24s %-9s %s\n' "$name" "$verdict" "$why" >> "$log"
        return 0
    fi
    build_what_it_starts "$@"
    gate_tree=$size run_gate "$@"
}

# A gate's command as the standing file keys it: its words, with no worktree's path in them, so that
# a green in one lane's worktree is the same gate's green in another's.
gate_words() { local said="$*"; printf '%s' "${said//"$wt/"/}"; }

# The programs a gate starts are built when the first gate of their profile is about to run, not
# where `gates()` lists them: a train that owes no `--release` walk does not pay three release builds.
build_what_it_starts() {
    local each words later=() release=
    [[ " $* " == *" --release "* ]] && release=1
    for each in "${pending_builds[@]}"; do
        if [ "$([[ "$each " == *" --release "* ]] && echo 1)" = "$release" ]; then
            # A `gates` build fits the ceiling a second lane may take; a `--release` link does not.
            read -ra words <<< "$each"; gate_tree=$([ -n "$release" ] && echo 12 || echo 6) run_gate "${words[@]}"
        else
            later+=("$each")
        fi
    done
    pending_builds=("${later[@]}")
}

# What stands in the worktree now, as a git tree object: HEAD with every change and every new file
# that no ignore pattern hides. A submodule keeps HEAD's own link, because a lane's worktree holds a
# symbolic link where it stands. `scratchpad/`, the rounds' own, is hidden by `.gitignore`, and is not
# named here: `git add` ends with 1 where a pathspec names an ignored path that is there, to leave it
# out as much as to take it.
tree_now() {
    local index path leave=()
    index=$(mktemp -u) || return 1
    while IFS= read -r path; do leave+=(":(exclude)$path"); done \
        < <(git -C "$wt" ls-tree -r HEAD | sed -n 's/^160000 [^\t]*\t//p')
    GIT_INDEX_FILE=$index git -C "$wt" read-tree HEAD &&
        GIT_INDEX_FILE=$index git -C "$wt" add -A -- . "${leave[@]}" 2> /dev/null &&
        GIT_INDEX_FILE=$index git -C "$wt" write-tree
    local rc=$?
    rm -f "$index"
    return "$rc"
}

# The plan `--train`, `--week` and `--list` work from: the gate list as `gates --plan` writes it, put
# to `tools/owed-walks.py` with what each walk last came to on this machine.
make_the_plan() {
    local commands weekly=() each
    owed_tree=$(tree_now) || { echo "gates: $wt's tree could not be read, so what it owes is not known"; return 2; }
    commands=$(mktemp); plan=$(mktemp)
    planning=$commands gates --plan
    for each in $weekly_gates; do weekly+=(--weekly "$each"); done
    PYTHONDONTWRITEBYTECODE=1 python3 "$wt/tools/owed-walks.py" --root "$wt" --commands "$commands" \
        --standing "$WALK_STANDING" --tree "$owed_tree" "${weekly[@]}" > "$plan" ||
        { rm -f "$commands" "$plan"; echo "gates: no plan was made, so nothing was run"; return 2; }
    rm -f "$commands"
}

# One line for what a gate came to, in the file every lane's `--train` reads. A run is on record only
# for the tree it began with: a file edited under a walk leaves its green to nothing that stands.
record_standing() {
    local name=$1 rc=$2 wall=$3 peak=$4 tree; shift 4
    [[ "$name" == build-* ]] && return 0
    tree=$(tree_now) || return 0
    [ "$tree" = "$gate_began_on" ] || { echo "$name: the tree changed under it, so its result is on record for no tree" >> "$log"; return 0; }
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$(date '+%Y-%m-%dT%H:%M:%S')" "$name" "$rc" "$tree" \
        "$(gate_words "$@" | tr -s ' \t' '  ' | sed 's/^ //; s/ $//' | tr -d '\n' | sha256sum | cut -c1-16)" "$wall" "${peak:--}" >> "$WALK_STANDING"
}

run_gate() {
    local name=$1; shift; local out rc asked ended wall clock= gate_began_on
    # A train's walks take no clock, as no walk outside the day's own run does (ADR 9366): the four
    # below that hold a reference program to a budget refuse to judge a run the load decided.
    [[ " $clock_gates " == *" $name "* ]] && [ -z "$plan" ] && clock=1
    gate_began_on=$(tree_now) || gate_began_on=
    asked=$(date +%s)
    out=$(RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-4}" "$wt/tools/bounded.sh" --lock ${clock:+--clock} --tree "${gate_tree:-12}" \
        --round "$merge_round" --nice 0 -- "$@" 2>&1) && rc=0 || rc=$?
    ended=$(date +%s)
    wall=$(printf '%s\n' "$out" | sed -n 's/^bounded: .* after \([0-9][0-9]*\)s.*/\1/p' | tail -1)
    [ -n "$wall" ] || wall=$((ended - asked))
    # A test line that ran nothing exits 0: `--ignored` over a file with no ignored test is green
    # while checking nothing. It is a failure here, wherever in the line `cargo test` stands —
    # behind `tools/bounded.sh` as much as at its head — and `tests/batch.rs` holds every line's
    # flag to its file's `#[ignore]` attributes before anything runs (ADR 1392). The output reaches
    # `grep -q` as a here-string, never a pipe: under `pipefail` a writer that `grep -q` stopped
    # reading turns a match into status 141 (ADR 8846, ADR 8870). The same holds below.
    if [ "$rc" -eq 0 ] && [[ " $* " == *" cargo test "* ]] &&
        ! grep -qE 'test result: [a-z]+\. [1-9][0-9]* passed' <<< "$out"; then
        rc=98; out+=$'\nran zero tests — a green line that checked nothing (ADR 1392)'
    fi
    # A clock gate that judged nothing fails one test with a line of its own, so the binary's other
    # tests still run (ADR 8101); where no other test failed, its line says 3, the status a run that
    # judged nothing has always had here (ADR 3958), rather than the harness's failure.
    if [ "$rc" -ne 0 ] && printf '%s\n' "$out" | "$wt/tools/state.sh" --judged-nothing; then
        rc=3
    fi
    # `pdf-model`'s corpus walk held by its `slow` entries alone is read under ADR 7997 (the owner's
    # A2460) before its line is written: each entry released by its user-instruction count against
    # `main`'s build, or held, on a line of its own, and the gate's line ends in their summary. Any
    # other failure of the walk is not offered to it, and the 30 s detector itself is unchanged.
    if [ "$rc" -ne 0 ] && [ "$name" = t2-corpus ] && grep -q '^held by slow entries alone' <<< "$out"; then
        local walk released
        walk=$(mktemp); printf '%s\n' "$out" > "$walk"
        released=$("$wt/tools/bounded.sh" --lock --tree 12 --round "$merge_round" --nice 0 -- \
            "$wt/tools/slow-release.sh" "$walk" 2>&1) && rc=0 || true
        rm -f "$walk"; out+=$'\n'"$released"
    fi
    printf '%-24s exit=%-4s wall=%-6s wait=%-6s %s\n' "$name" "$rc" \
        "${wall}s" "$((ended - asked - wall))s" "$(printf '%s\n' "$out" | gate_summary "$name")" >> "$log"
    [ "$rc" -ne 0 ] && printf '%s\n' "$out" | tail -30 > "$log.fail.$name"
    record_standing "$name" "$rc" "$wall" \
        "$(printf '%s\n' "$out" | sed -n 's/^bounded: .* peak \([0-9.]*\) GiB.*/\1/p' | tail -1)" "$@"
    return 0
}

# The words a gate's line in the log ends with, read from the gate's output on standard input: the
# last line that says what ran, or — for a gate whose report ends in a summary of its own — that
# summary. `t2-launch_path`'s is the line that counts its figures and names each one outside its
# band, so a merge reads which figure moved and by how much off the log's one line rather than "2
# outside" (ADR 1851); where the gate stopped before printing it, the ordinary line stands, and the
# failure's tail is beside the log either way. Its cut is wider because the names are the point.
gate_summary() {
    local output own=
    output=$(cat)
    if [ "$1" = t2-launch_path ]; then
        own=$(printf '%s\n' "$output" | grep -E '^launch-path: [0-9]+ documents measured' | tail -1) || true
    fi
    if [ "$1" = t2-corpus ]; then
        own=$(printf '%s\n' "$output" | grep -E '^slow-release: [0-9]+ released' | tail -1) || true
    fi
    if [ -n "$own" ]; then
        printf '%s\n' "$own" | cut -c1-600
    else
        printf '%s\n' "$output" | grep -iE 'test result|documents|pages|passed|FAILED|panicked|ran zero tests' |
            tail -1 | cut -c1-150 || true
    fi
}

gates() {
    # **The merge judges the counted rows of `launch_path` and `turn_path`, and takes no clock**
    # (ADR 9366, the owner's): their clock rows are a claim about an idle machine, which a merge
    # beside four building lanes is not, and `tools/daily-clocks.sh` takes them once a day instead.
    # Without its variable each walk skips its clock measurements rather than taking them and
    # setting them aside, which is where the merge's wall clock went. `--clocks` asks for them, for
    # a merge run on a machine drained for it. The windows' launches hold no counted row, so without
    # `--clocks` they are not run at all: beside four lanes they printed NOT JUDGED and passed,
    # which read as a window nobody had slowed (ADR 9782). The log says that none was judged.
    local launch_clocks=() turn_clocks=() transform_clocks=() clocks=
    if [ "${1:-}" = --clocks ]; then
        launch_clocks=(PDFVIEWER_LAUNCH_CLOCKS=1) turn_clocks=(PDFVIEWER_TURN_CLOCKS=1)
        transform_clocks=(PDFVIEWER_TRANSFORM_CLOCKS=1)
        clocks=1
    fi
    local owed_mode= owed_tree= pending_builds=()
    if [ "${1:-}" != --plan ]; then
        local planning= plan= rc=0
        case "${1:-}" in
            --train | --week | --list)
                owed_mode=$1
                make_the_plan || return
                if [ "$1" = --list ]; then
                    awk -F'\t' '{ printf "%-26s %-5s %s\n", $1, $2, $4 }' "$plan"; rm -f "$plan"; return 0
                fi ;;
        esac
        cd "$wt"; : > "$log"; rm -f "$log".fail.* 2>/dev/null || true
    fi
    merge_round=$(git -C "$wt" rev-parse --abbrev-ref HEAD)
    # `tools/batch.sh gates > <the log>` makes this script's standard output the log itself at
    # offset nought, so the summary printed last lands over the first gate's line and that gate is
    # missing from every reading of the log. The summary is in the log already; it is printed only
    # where standard output is somewhere else. The comparison is `test -ef` in this shell, because
    # `/dev/stdout` inside a command substitution is the substitution's own pipe and never the log.
    local onto_the_log=
    [ /dev/stdout -ef "$log" ] && onto_the_log=1
    # The programs a gate spawns from another package, which Cargo does not build for its test
    # (trap 10): the sandbox worker every image-decoding gate asks, and the oracle's `pdfref-hayro`.
    # A package's own program — `pdf-vfs-worker`, `pdf-view-worker` — is built by the gate's own
    # test build, and `tests/bounded.rs` names a build here that no gate after it spawns as well as
    # a gate whose program no build here makes (ADR 1718).
    run build-sandbox  cargo build --profile gates -p pdf-sandbox --bins
    run build-hayro    cargo build --profile gates -p hayro-compare --bin pdfref-hayro
    for t in corpus raster_golden drawn_while_read script_corpus dates xmp; do
        run "t2-$t" cargo test --profile gates -p pdf-model --test "$t" -- --ignored --nocapture; done
    # ADR 1896's walk lives in `viewer-host`, the crate that draws a page ahead; the corpus gate's
    # population, its binary built by this test's own build.
    run t2-drawn_ahead_in_strips cargo test --profile gates -p viewer-host --test drawn_ahead_in_strips -- --ignored --nocapture
    # The Tier 1 column of RFC 0008 section 6.7: every script Tier 0 does not run, run in its
    # document's realm with the `engine` feature built for this test binary alone, held to its
    # column's own constants. Bounded as a walk is, because a script's heap is the engine's to bound
    # and the walk is ninety thousand documents of them (ADR 1625).
    run t2-script_corpus_engine tools/bounded.sh --data 8 --tree 12 -- \
        cargo test --profile gates -p pdf-script --features engine --test script_corpus -- --ignored --nocapture
    # The two walks' short form: the documents the held file names, minutes where the whole walk takes
    # over an hour a form (ADR 3471). `--train` answers for a merge with these and leaves the whole
    # walks, and the confined worker's own, to the week (ADR 10311).
    run t2-script_held    env PDFVIEWER_SCRIPT_CORPUS_HELD=1 \
        cargo test --profile gates -p pdf-model --test script_corpus -- --ignored --nocapture
    run t2-script_held_engine env PDFVIEWER_SCRIPT_CORPUS_HELD=1 tools/bounded.sh --data 8 --tree 12 -- \
        cargo test --profile gates -p pdf-script --features engine --test script_corpus -- --ignored --nocapture
    run t2-jpeg2000       cargo test --profile gates -p pdf-model --test jpeg2000 -- --nocapture
    run t2-transform-gate env "${transform_clocks[@]}" \
        cargo test --profile gates -p quorra-transform --test gate -- --ignored --nocapture
    run t2-on_disk        cargo test --profile gates -p pdf-syntax --test on_disk -- --ignored --nocapture
    # The script engine's own tests and its worker's, which no member's default features compile: the
    # workspace's test run builds each of their files to nothing. CI's own line (ADR 4519), and in
    # its profile: under `gates` each of the engine's test programs is linked by thin LTO (ADR 9784).
    run t2-script_engine  cargo test -p pdf-script -p pdf-script-worker --features engine --no-fail-fast
    # The sandbox worker in the profile of the three gates after it: the page-turn walk decodes its
    # pages' images, the launch and the windows theirs, and each asks `require_the_sandbox` first.
    run build-launch-sandbox cargo build --release -p pdf-sandbox --bins
    # `release`, not `gates`: the bands in `doc/checks/turn-path.toml` are a claim about the
    # profile a person runs, and the gate refuses to run under any other (ADRs 1513, 9455).
    run t2-turn_path      env "${turn_clocks[@]}" \
        cargo test --release -p render-raster --test turn_path -- --ignored --nocapture
    # Principle 2's launch path: `--release` for the reason `turn_path` is, its counted figures
    # judged on every merge and its clocks only under `--clocks` (ADR 9366, which retires ADR
    # 1851's clock run at every merge). Ahead of it, in its own profile, the script stage's worker
    # (ADR 1620) and the program that counts the launch's live heap (ADR 4533).
    run build-launch-script  cargo build --release -p pdf-script-worker --features engine --bins --example script_first_run
    run build-launch-heap    cargo build --release -p viewer-ui --example launch_heap
    run t2-launch_path    env "${launch_clocks[@]}" \
        cargo test --release -p viewer-ui --test launch_path -- --ignored --nocapture
    # What the confined boundary costs a window, counted: round trips, bytes and instructions, with no
    # clock among them, so it is no clock gate and brings up no device (ADRs 10426 to 10429). Ahead of
    # it the worker it asks and the program that counts that worker.
    run build-launch-confined cargo build --release -p viewer-confined --bins --example confined_count
    run t2-confined_path  cargo test --release -p viewer-ui --test confined_path -- --ignored --nocapture
    # The windows' own launches, which are clocks and nothing else: `--clocks` runs them, and the
    # day's run (`tools/daily-clocks.sh`) judges them on `main` (ADR 9782).
    #
    # The toolkit windows' launch, banded on both lanes by the harness the two crates share; its band
    # file `doc/checks/toolkit-launch.toml` spells this command line (ADR 2125). `--no-fail-fast`, so
    # that a red GTK window does not leave Qt's unmeasured. Then `quorra`'s own window stages and the
    # panel's lists, read off its launch table on a display of the harness's own; its band file
    # `doc/checks/window-stages.toml` spells this line (ADR 6238).
    #
    # The two clock gates above and the two here judge this machine's bands, from the directory
    # under `doc/checks/machines` whose fingerprint is this machine's; a machine with none fails them
    # by name, and `tools/bands.sh retake` takes its bands (ADR 2662).
    if [ -n "$clocks" ]; then
        run t2-toolkit_launch cargo test --release --no-fail-fast -p viewer-qt -p viewer-gtk --test launch_path -- --ignored --nocapture
        run t2-window_stages cargo test --release -p viewer-ui --test window_stages -- --ignored --nocapture
    else
        [ -n "$planning" ] ||
            echo "NO CLOCK ROW JUDGED by this merge: toolkit_launch and window_stages were not run, and" \
            "launch_path and turn_path were held to their counted rows. tools/daily-clocks.sh judges" \
            "the clocks of all of them once a day (ADRs 9366, 9782)" >> "$log"
    fi
    # `release`, as CI's job builds them. The tree ceiling is a walk's 12 GiB, not a build's 8: the
    # release build of `raster-gpu`'s examples peaked at 7.85 GiB over the tree when it was measured,
    # inside a build's ceiling by too little to survive a heavier dependency (ADR 1575).
    run t2-raster_examples tools/bounded.sh --tree 12 -- "$wt/tools/batch.sh" raster-examples
    run t3-oracle         cargo test --profile gates -p pdf-model --test oracle -- --ignored --nocapture
    run t3-text_extract   cargo test --profile gates -p pdf-model --test text_extraction -- --ignored --nocapture
    run t3-selection      cargo test --profile gates -p viewer-core --test selection_census -- --ignored --nocapture
    run t3-accessibility  cargo test --profile gates -p viewer-core --test accessibility_census -- --ignored --nocapture
    run t3-save_round     env GI_TYPELIB_PATH="$PDF_VIEWER_POPPLER_GIR/girepository-1.0" LD_LIBRARY_PATH="$PDF_VIEWER_POPPLER_GIR" \
        cargo test --profile gates -p pdf-model --test save_round_trip -- --ignored --nocapture
    run t3-actions        cargo test --profile gates -p pdf-model --test actions -- --ignored --nocapture
    run t3-render_raster  cargo test --profile gates -p render-raster --test corpus -- --ignored --nocapture
    # A frame of the compositor across two adapters, which needs the card (ADR 9302).
    run t3-raster_adapters cargo test --profile gates -p raster-gpu --test m6 -- --ignored --nocapture
    run t3-fixed_docs     cargo test --profile gates -p pdf-model --test fixed_documents -- --ignored --nocapture
    for t in writer_corpus split_corpus merge_corpus pages_corpus optimize_corpus repair_corpus foreign_corpus; do
        run "t3-$t" cargo test --profile gates -p pdf-transform --test "$t" -- --ignored --nocapture; done
    run t3-archive_corpus cargo test --profile gates -p pdf-archive-convert --test archive_corpus -- --ignored --nocapture
    run t3-archive_held   cargo test --profile gates -p pdf-archive-convert --test archive_held_face_corpus -- --ignored --nocapture
    run t3-archive-val    cargo test --profile gates -p pdf-archive --test corpus -- --ignored --nocapture
    # Below here to the `vfs` pair, walks that stood in no list a merge ran, each found by
    # `tests/ignored_tests.rs` (ADR 10312): the two over the PDF/UA samples, which `doc/todo/02` named
    # and this did not, and the ignored tests of a suite or of a crate's own unit tests, which no
    # `--test` line reaches under their file's name. The two font packs are built by hand, by
    # `tools/cjk-pack.py` and `tools/lgc-pack.py`; without one its tests fail and say which.
    run t3-pdf_ua_transform cargo test --profile gates -p pdf-transform --test pdf_ua_claim -- --ignored --nocapture
    run t3-pdf_ua_archive cargo test --profile gates -p pdf-archive-convert --test pdf_ua_claim -- --ignored --nocapture
    run t3-archive_cases  env QUORRA_CJK_PACK="$QUORRA_CJK_PACK" QUORRA_LGC_PACK="$QUORRA_LGC_PACK" \
        cargo test --profile gates -p pdf-archive-convert --test archive -- --ignored --nocapture --skip machine_face:: --skip beside_a_machine_face --skip a_glyph_only_a_field_shows
    # Those that need a face of this machine, in a process of their own: tests of the line above take
    # the machine's faces from theirs, for good.
    run t3-archive_faces  env QUORRA_CJK_PACK="$QUORRA_CJK_PACK" QUORRA_LGC_PACK="$QUORRA_LGC_PACK" \
        cargo test --profile gates -p pdf-archive-convert --test archive -- --ignored --nocapture machine_face:: beside_a_machine_face a_glyph_only_a_field_shows
    run t3-archive_packs  env QUORRA_CJK_PACK="$QUORRA_CJK_PACK" QUORRA_LGC_PACK="$QUORRA_LGC_PACK" \
        cargo test --profile gates -p pdf-archive-convert --lib -- --ignored --nocapture
    run t3-archive_witnesses cargo test --profile gates -p pdf-archive --test witnesses -- --ignored --nocapture
    run t3-archive_reads  cargo test --profile gates -p pdf-archive --lib -- --ignored --nocapture
    run t3-font_faces     cargo test --profile gates -p pdf-font --lib -- --ignored --nocapture
    run t3-signature_bounds cargo test --profile gates -p pdf-signature --lib -- --ignored --nocapture hostile
    run t3-signature_crawl cargo test --profile gates -p pdf-signature --test signatures -- --ignored --nocapture
    run t3-cross-check    cargo test --profile gates -p pdf-archive --test cross_check -- --ignored --nocapture
    run t3-vfs_write      cargo test --profile gates -p pdf-vfs --test write_corpus -- --ignored --nocapture
    run t3-vfs_read       cargo test --profile gates -p pdf-vfs --test read_corpus -- --ignored --nocapture
    run t3-awkward        cargo test --profile gates -p viewer-confined --test awkward_classes -- --ignored --nocapture
    [ -z "$planning" ] || return 0
    if [ -n "$plan" ]; then rm -f "$plan"; the_trains_verdict; return; fi
    echo "ALL GATES DONE — $(grep -c 'exit=0' "$log") of $(grep -cE 'exit=' "$log") green," \
        "$(awk '{ for (i = 1; i <= NF; i++) if ($i ~ /^wall=/) { sub(/^wall=/, "", $i); sub(/s$/, "", $i); t += $i } }
                END { print t + 0 }' "$log") s of gate wall time;" \
        "$([ -n "$clocks" ] && echo 'clock rows asked for' || echo 'no clock row judged (tools/daily-clocks.sh)')" >> "$log"
    [ -n "$onto_the_log" ] || tail -1 "$log"
}

# What a train's walks came to, and the exit status its clerk reads: 1 where one is red, 3 where none
# is and one is still owed (held by the graphics card's marker, or a walk of the week that is due), 0
# where the tree owes nothing. Every line that is not green is printed, because a clerk who reads a
# count reads past the walk it left out, which is how five walks went red unseen (ADR 10310).
the_trains_verdict() {
    local red owed left
    red=$(grep -E ' exit=([1-9]|-)' "$log" || true)
    owed=$(grep -E '^[a-z0-9_-]+ +(held|due) ' "$log" || true)
    left=$(grep -cE '^[a-z0-9_-]+ +left ' "$log" || true)
    {
        [ -z "$red" ] || printf 'RED, a landing waits for each:\n%s\n' "$red"
        [ -z "$owed" ] || printf 'STILL OWED (%s):\n%s\n' "\`tools/batch.sh gates --week\` runs what is due, this command again what is held" "$owed"
        printf 'THE TRAIN OWES: %s red, %s still owed, %s green, %s left out with a reason; every line: %s\n' \
            "$(printf '%s' "$red" | grep -c . || true)" "$(printf '%s' "$owed" | grep -c . || true)" \
            "$(grep -c ' exit=0 ' "$log" || true)" "$left" "$log"
    } | tee -a "$log.verdict.part"
    cat "$log.verdict.part" >> "$log"; rm -f "$log.verdict.part"
    [ -z "$red" ] || return 1
    [ -z "$owed" ] || return 3
}

# The examples `.github/workflows/ci.yml` runs with `--check`, read out of that step's `for` loop
# so that this gate and the owner's CI run one list; `raster-gpu`'s `tests/example_checks.rs` holds
# the step to `examples/`, and `tests/batch.rs` holds this reading to the same directory.
raster_example_names() {
    awk '/for example in/ { want = 1; next } want && /^ *do *$/ { exit }
         want { gsub(/\\/, ""); print }' "$wt/.github/workflows/ci.yml" | tr -s ' \t' '\n' | sed '/^$/d'
}

# Every raster example's `--check` under Xvfb, as CI's `raster-examples` job runs it: `cargo test`
# builds no example, so an assertion in one is a comment until something executes it, and two had
# gone stale where only the owner's CI ran them (ADR 1563). One line per example — its exit, its
# seconds, its log — and a summary the gate log reads; a failing example's lines are what `run`
# leaves in the `.fail.` file. The build is bounded apart from the runs, so a slow build is not read
# as a hung example, and each run is bounded by `timeout`, which signals the whole process group:
# `xvfb-run`, its server and the example go together. The exit status is the answer (ADR 1575).
raster_examples() {
    cd "$wt" || return 1
    local logs=${RASTER_EXAMPLES_LOGS:-$log.raster-examples} names name rc began passed=0 failed=0
    names=$(raster_example_names)
    if [ "${1:-}" = --list ]; then printf '%s\n' "$names"; return 0; fi
    [ -n "$names" ] || { echo "raster examples: no example read from ci.yml's --check step"; return 1; }
    command -v xvfb-run > /dev/null || { echo "raster examples: no xvfb-run on this machine"; return 1; }
    rm -rf "$logs"; mkdir -p "$logs"
    began=$(date +%s)
    timeout -k 30 "${RASTER_EXAMPLES_BUILD_SECONDS:-2400}" \
        cargo build --release -p raster-gpu --examples > "$logs/build.log" 2>&1 && rc=0 || rc=$?
    printf '%-18s exit=%-4s %5ss  %s\n' "(build)" "$rc" "$(($(date +%s) - began))" "$logs/build.log"
    [ "$rc" -eq 0 ] || { echo "raster examples: the build FAILED, no example ran"; return 1; }
    for name in $names; do
        began=$(date +%s)
        timeout -k 10 "${RASTER_EXAMPLE_SECONDS:-600}" \
            xvfb-run -a cargo run --release -p raster-gpu --example "$name" -- --check \
            > "$logs/$name.log" 2>&1 && rc=0 || rc=$?
        printf '%-18s exit=%-4s %5ss  %s\n' "$name" "$rc" "$(($(date +%s) - began))" "$logs/$name.log"
        if [ "$rc" -eq 0 ]; then passed=$((passed + 1)); else failed=$((failed + 1)); fi
    done
    if [ "$failed" -eq 0 ]; then
        echo "raster examples: $passed passed, 0 failed"
    else
        echo "raster examples: $passed passed, $failed FAILED"
        return 1
    fi
}

# What a merge checks by hand before it commits, one line each, from inside the worktree.
#
# Every one of them has bitten a merge, and every one was a command somebody had to remember: a
# stray file with no place in the tree, a specification written into a worktree that dies with it
# (sessions 1071, 1079), a `\uXXXX` in a ledger note that blocks tier 1 for all six rounds, a record
# over `doc/todo/02` section 8's budget, a record numbered as one already committed, an escaped
# section sign that hides a clause citation from the gate that reads them, a symlink staged where
# git expects a submodule, and a formatting difference that fails tier 1 after the commit. Each is a
# command remembered and therefore a command forgotten; this is one command, and its exit status is
# the answer.
#
# **It reports a sibling's in-flight files as findings, and that is the instrument working.** Run
# mid-batch it says what is there now; run at the merge, after every round is in, what it says is
# what the commit would carry.
check_batch() {
    cd "$wt" || return 1
    local bad=0 found

    # The owner's answers that landed in the main checkout and no commit holds yet, newest first,
    # and what is open once they are counted: `tools/main-checkout.py`'s first two lines, repeated
    # here because a merge runs this and a list of tracked files calls every such question open
    # (ADR 1588). Read-only against the main checkout, and never a finding: they are the owner's.
    PYTHONDONTWRITEBYTECODE=1 python3 tools/main-checkout.py --answers | sed -n '2,$p' || true

    # The agent's tasks now, every process and thread of this user, and the limit the shell that
    # ran this held: a merge made without `ulimit -u` reads here as the system's figure above the
    # budget. Never a finding — this script holds itself to the budget whatever it was given — but
    # the gates and builds the merge runs beside it were not (trap 116, ADR 1612).
    local held where
    held=$(ps -u "$(id -un)" -o nlwp= | awk '{ s += $1 } END { print s + 0 }')
    where="ulimit -u $tasks_where_called where called"
    if [ "$tasks_where_called" = unlimited ] || [ "$tasks_where_called" -gt "$task_budget" ]; then
        where+=", ABOVE the budget of $task_budget"
    fi
    printf 'tasks of %s now, and the bound   %s; %s\n' "$(id -un)" "$held" "$where"

    # A file this tree has no place for. The extensions are what a round legitimately adds; a
    # binary, an archive, an editor's leavings and a regenerated header are none of them, and the
    # last is the one that looks innocent — a tracked `include/quorra.h` is fine and an untracked
    # `.h` is somebody's copy. An ICC profile is the one binary a round does legitimately add, and
    # it is admitted **by path rather than by extension**: `data/icc/` is the only place one
    # belongs, `NOTICE` and `data/icc/PROVENANCE.md` are what it owes, and a `.icc` anywhere else
    # is still somebody's copy. `scratchpad/` is the rounds' and never committed (`commit`
    # refuses it), so it is not a finding here either — and it is left out by `population`, the
    # function `commit` stages from, so a path git would print quoted (a space, a non-ASCII
    # character) is excluded by its real directory rather than by the spelling of its quotes. A
    # workspace's `Cargo.lock` is admitted by name: every workspace here tracks its lock (ADR 1439).
    # The CIE's illuminant and observer tables are admitted the same way as a profile, by path:
    # `data/cie/` holds them as the CSV the CIE publishes, `NOTICE` section 6 and
    # `data/cie/PROVENANCE.md` are what they owe, and a `.csv` anywhere else is somebody's export (ADR 1713).
    # Adobe's Core 14 AFM files and the notice that must travel with them are admitted by path too:
    # `data/standard-fonts/afm/` holds them as Adobe publishes them, and `NOTICE` section 1c and
    # `data/standard-fonts/PROVENANCE.md` are what they owe (ADR 1916).
    found=$(untracked_paths |
        grep -vE '\.(rs|md|toml|tsv|txt|py|pem|der|crt|xfdf|j2k|jp2|sh|jpg|patch|wgsl)$' |
        grep -vE '^data/icc/[^/]+\.icc$' | grep -vE '^data/cie/[^/]+\.csv$' |
        grep -vE '^data/standard-fonts/afm/([^/]+\.afm|MustRead\.html|SHA256SUMS)$' |
        grep -vE '(^|/)Cargo\.lock$' || true)
    printf 'untracked, unexpected extension  %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) file(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; bad=1; }

    # A regular PDF under this checkout's doc/ dies with the worktree, and the next merge sees the
    # corpus shrink for a cause nobody made. `close` refuses on the same population.
    found=$(find "$wt/doc" -maxdepth 1 -name '*.pdf' -type f 2>/dev/null || true)
    printf 'regular PDF under doc/           %s\n' "$([ -z "$found" ] && echo none || echo present)"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; printf '    move each to %s/doc/ and symlink it here\n' "$root"; bad=1; }

    # A ledger note is a TOML basic string: `\uXXXX` is not in the subset this tree writes, and one
    # of them blocks tier 1 for every round in the worktree at once.
    found=$(grep -nE '\\u[0-9a-fA-F]{4}' doc/conformance/ledger.toml 2>/dev/null || true)
    printf 'ledger \\uXXXX escapes            %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) line(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | cut -c1-120 | sed 's/^/    /'; bad=1; }

    # A record over budget. The count and the bound are the conformance crate's, so there is one
    # copy of the figure and it is the one that fails.
    local records
    # The test fails for a record without its `**Gates.**` paragraph too, so the verdict says
    # which, and the listing is every record line the test names — a grep that matched none would
    # end the whole check under `set -e` with the lines after it never printed.
    records=$(cargo test -q -p conformance --test records -- --nocapture 2>&1) && found= || found=$records
    local verdict=none
    if [ -n "$found" ]; then
        verdict="failing, not on the budget"
        grep -q 'over the budget' <<<"$found" && verdict=over
    fi
    printf 'records over budget              %s\n' "$verdict"
    [ -z "$found" ] || {
        printf '%s\n' "$found" | grep -E '^doc/history/' | sed 's/^/    /' || true
        bad=1
    }

    # A record numbered as one that is already committed. `doc/history/` is read by `ls`
    # order, so a record whose number a committed one already carries sorts into somebody else's
    # round and is invisible where it belongs — and the number is the only thing in the file that
    # says which round wrote it. The comparison is against the committed numbers themselves, not
    # the newest of them: a round the owner asks for outside the batches (round 1521, CI) is
    # committed ahead of the batch whose sessions were numbered before it, and those records carry
    # numbers no committed record has, which is the whole claim this line makes.
    #
    # **Untracked records only**, which is what a round adds: a tracked one's number is committed
    # by definition, so including it would fire on every run and stop being a signal (trap 39).
    # The leading `<n>-` and nothing else is the number — a file name carrying `19005` reads as a
    # record from the twenty-thousandth session to a grep that takes any digits in the path.
    local committed
    committed=$(git ls-files doc/history |
        sed -n 's|^doc/history/\([0-9]\{1,\}\)-.*\.md$|\1|p' | sort -n | tr '\n' ' ')
    found=$(untracked_paths | grep '^doc/history/' |
        sed -n 's|^\(doc/history/\([0-9]\{1,\}\)-.*\.md\)$|\2 \1|p' |
        awk -v committed=" ${committed:-} " 'index(committed, " " $1 " ") { printf "%s is numbered %s, which a committed record already carries\n", $2, $1 }' || true)
    printf 'record numbered as a merged one   %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) record(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; bad=1; }

    # An escaped section sign in a doc comment of a file this batch changed. `tools/conformance`'s
    # `citation.rs` finds a clause citation by looking for `§` **as a character** on every line, so
    # `\u{a7}7.11.5` is a citation no gate can see, no ratchet counts, and rustdoc prints literally.
    #
    # **The section sign and no other escape**, and that is calibrated rather than chosen: of the
    # fifteen `\u{...}` escapes in `crates/`'s doc comments, five are escaped section signs and
    # every one of them names a real ISO 32000-2 clause that is invisible to the scan; the other
    # ten name a character that is invisible on the page — a soft hyphen, an ESCAPE, a replacement
    # character — or an ellipsis, and no gate reads any of those. A rule wide enough to take in the
    # ten would fire on every run.
    #
    # **Scoped to the lines this batch added**, for the same reason, and to added lines rather than
    # to changed files: scoped by file it reported one of the five against the round that happened
    # to be editing that file for something else, which is a finding addressed to the wrong person.
    # What this catches is a round writing one now, which is what batch 28 lost an hour to.
    local untracked
    untracked=$(untracked_paths | grep -E '^crates/.*\.rs$' || true)
    found=$( { git diff -U0 -- 'crates/*.rs'; git diff -U0 main...HEAD -- 'crates/*.rs'
               printf '%s\n' "$untracked" | while IFS= read -r path; do
                   [ -z "$path" ] || sed 's/^/+/' "$path"
               done; } 2>/dev/null |
        grep -E '^\+\s*(///|//!).*\\u\{[aA]7\}' || true)
    printf 'escaped section sign in a doc comment %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) line(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | cut -c1-140 | sed 's/^/    /'; bad=1; }

    # A symlink staged where git expects a submodule. `git status` cannot see it, because the index
    # already agrees with the working tree.
    found=$(git ls-files --stage -- $(git config -f .gitmodules --get-regexp '\.path$' | awk '{print $2}') |
        awk '$1 != "160000" { print $4 }' || true)
    printf 'submodules staged as gitlinks    %s\n' "$([ -z "$found" ] && echo "all $(git config -f .gitmodules --get-regexp '\.path$' | wc -l)" || echo "$(printf '%s\n' "$found" | wc -l) staged as a blob")"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; bad=1; }

    # A symlink at the worktree's root that is not one of the two the worktree is opened with. A
    # round that links a scratch tree in to run something leaves a path every later round and the
    # merge can follow into a directory that is about to be deleted; two were left last batch and
    # removed by hand. `corpus-cache` and `tmp` are the standing set.
    found=$(find "$wt" -mindepth 1 -maxdepth 1 -type l -printf '%f -> %l\n' 2>/dev/null |
        grep -vE '^(corpus-cache|tmp) -> ' || true)
    printf 'symlink at the root, not standing %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) link(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; bad=1; }

    # A round's scratch instrumentation left in a source a sibling builds: a `TMPFRAME`-shaped
    # timer, or a name carrying a round's own number (`r1234`, `r1234_timer`), whatever its first
    # digit. One stayed in a sibling's path for a whole round last batch and broke three clippy runs.
    # `TMPDIR` is the environment's own name and `OFlags::TMPFILE` the kernel's, and neither is
    # scratch. Left out by path, each because it has to spell the shape: this file; the conformance crate's four that plant a round's scratch
    # path; and the three of `pdf-signature` whose certificates carry such a name in the bytes their
    # issuer signed.
    found=$(grep -rnIE '\bTMP[A-Z]+\b|(^|[^[:alnum:]])r[1-9][0-9]{3}([^[:alnum:]]|$)' crates raster tools --exclude-dir=target 2>/dev/null |
        grep -vE '^(tools/batch\.sh|tools/conformance/(src/pointers|tests/(batch|evidence|state_sections))\.rs|crates/pdf-signature/src/(timestamp|trusted_list/(determination|time_stamp))/tests\.rs):' |
        grep -vE '\b(TMPDIR|OFlags::TMPFILE)\b' || true)
    printf 'scratch identifier in a source    %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) line(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | cut -c1-140 | sed 's/^/    /'; bad=1; }

    # A workspace member that is not a crate this tree tracks (trap 114). `cargo new` under
    # `scratchpad/r<n>/` writes its directory into the root `Cargo.toml`'s `members`, and a
    # directory a glob matches is read as a crate whether or not it holds a manifest — so a crate a
    # round made, or a `__pycache__` beside `tools/`'s crates, stops every sibling's cargo at once.
    # Each entry of `members`, a glob expanded the way cargo expands it, must be a directory whose
    # `Cargo.toml` git tracks, and none may be under `scratchpad/`. A worktree with no root manifest
    # has no workspace to break.
    found=
    if [ -f Cargo.toml ]; then
        found=$(git ls-files -z -- '*Cargo.toml' | tr '\0' '\n' |
            PYTHONDONTWRITEBYTECODE=1 python3 -c '
import glob, os, sys, tomllib
tracked = set(line.rstrip("\n") for line in sys.stdin)
with open("Cargo.toml", "rb") as manifest:
    members = tomllib.load(manifest).get("workspace", {}).get("members", [])
for entry in members:
    paths = sorted(glob.glob(entry)) if glob.has_magic(entry) else [entry]
    for path in paths:
        path = os.path.normpath(path)
        if glob.has_magic(entry) and not os.path.isdir(path):
            continue
        if path == "scratchpad" or path.startswith("scratchpad/"):
            print(f"{path}: under scratchpad/ (members entry {entry!r})")
        elif f"{path}/Cargo.toml" not in tracked:
            print(f"{path}: no tracked Cargo.toml (members entry {entry!r})")
' 2>&1 || true)
    fi
    printf 'workspace member not a tracked crate %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) member(s)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; bad=1; }

    # A `__pycache__` where a member glob or a crate's own tree would read it, which is what a
    # Python run without `PYTHONDONTWRITEBYTECODE=1` leaves behind (trap 114). Deeper than the
    # globs on purpose: one inside a crate is not a member, but it is the same run's leavings.
    found=$(find tools crates raster -name target -prune -o -name __pycache__ -type d -print 2>/dev/null || true)
    printf '__pycache__ under tools/ or crates/ %s\n' "$([ -z "$found" ] && echo none || echo "$(printf '%s\n' "$found" | wc -l) director(ies)")"
    [ -z "$found" ] || { printf '%s\n' "$found" | sed 's/^/    /'; bad=1; }

    # The fuzz workspace against the batch's tree. `fuzz/Cargo.toml` is a workspace of its own, so no
    # tier-1 line a round runs builds it, and a public type that moved under a target goes unseen: the
    # `script` target stopped compiling for a whole batch that way (ADR 1694). A `cargo check` wants
    # no nightly and no sanitiser; a cold one builds the targets' dependencies under the fuzz
    # workspace's own lock file, and stays inside the second lane's 6 GiB. A build is not a walk, so
    # it is a small one behind the lock, the line naming it `check`: as a large walk it waited for
    # the first lane behind the arms export and every walk asked after it (ADR 1766). A tree with no
    # fuzz manifest has no fuzz workspace to check.
    local fuzz
    if [ -f fuzz/Cargo.toml ]; then
        # `--color never`: the lines are read by the grep below and not by a person, and CI sets
        # `CARGO_TERM_COLOR=always`, under which `error[E0308]` begins with an escape and the grep
        # matched nothing (ADR 1879 section 5).
        fuzz=$("$wt/tools/bounded.sh" --lock --round check --tree 6 -- cargo check -q --color never --manifest-path fuzz/Cargo.toml 2>&1) && found= || found=$fuzz
        printf 'cargo check of the fuzz workspace %s\n' "$([ -z "$found" ] && echo clean || echo fails)"
        [ -z "$found" ] || { printf '%s\n' "$found" | grep -E '^(error|warning)(\[|:)' | sort | uniq -c | head -20 | sed 's/^/    /'; bad=1; }
    else
        printf 'cargo check of the fuzz workspace %s\n' "none (no fuzz/Cargo.toml)"
    fi

    # And the one tier-1 line that fails after a commit rather than before it.
    local fmt
    fmt=$(cargo fmt --all --check 2>&1) && found= || found=$fmt
    printf 'cargo fmt --all --check          %s\n' "$([ -z "$found" ] && echo clean || echo differs)"
    [ -z "$found" ] || { printf '%s\n' "$found" | grep -E '^Diff in' | sort -u | sed 's/^/    /'; bad=1; }

    return "$bad"
}

# The population a merge commits and a close would destroy: every path `git status` reports in
# the worktree — modified, deleted, untracked, both sides of a rename — and every new path
# `shared_pattern_paths` finds under an ignore pattern, except `scratchpad/`, which is the rounds'
# and never committed. One record per path, `XY<TAB>path`, NUL-terminated, read from `-z`'s
# listing, where a path is its bytes and never git's quoted, escaped spelling of them. `check`
# reads this function too (through `untracked_paths`), so what it reports and what `commit` stages
# are one population.
population() {
    local entry
    git -C "$wt" status --porcelain=v1 -z --untracked-files=all --no-renames |
        while IFS= read -r -d '' entry; do
            case "${entry:3}" in scratchpad/*) continue ;; esac
            printf '%s\t%s\0' "${entry:0:2}" "${entry:3}"
        done
    shared_pattern_paths
}

# The new paths `git status` hides because an ignore pattern matches them, where that pattern also
# matches a tracked path, as `/doc/*.pdf` matches the tracked specification links (ADR 5429): such
# a pattern does not decide alone, so what is new under it is the batch's (ADR 5453). Two kinds stay out: a path under
# a pattern no tracked path matches (a build directory, `.cargo/`), and a link `open` or
# `worktree.sh` made to the main checkout's copy of the same path (a local-only document). Each
# record is `!!<TAB>path`, git's own code for an ignored path. A change to or the deletion of a
# tracked path under such a pattern needs nothing here: `git status` reports a tracked path whatever
# the patterns say.
shared_pattern_paths() {
    local shared entry path
    # `check-ignore` exits 1 when it matched nothing, which is an answer, not a failure.
    shared=$(git -C "$wt" ls-files -z -ci --exclude-standard |
        { git -C "$wt" check-ignore -z -v --no-index --stdin || [ $? -eq 1 ]; } |
        awk 'BEGIN { RS = "\0" } NR % 4 == 1 { source = $0 } NR % 4 == 2 { print source ":" $0 }' |
        sort -u)
    [ -n "$shared" ] || return 0
    # `matching` names an ignored directory once instead of walking it.
    git -C "$wt" status --porcelain=v1 -z --ignored=matching --untracked-files=all --no-renames |
        while IFS= read -r -d '' entry; do
            [ "${entry:0:3}" = '!! ' ] || continue
            path=${entry:3}
            case "$path" in scratchpad/*) continue ;; esac
            [ -L "$wt/$path" ] && [ "$(readlink "$wt/$path")" = "$root/$path" ] && continue
            printf '%s\0' "$path"
        done |
        { git -C "$wt" check-ignore -z -v --no-index --stdin || [ $? -eq 1 ]; } |
        awk -v shared="$shared" '
            BEGIN { RS = "\0"; n = split(shared, line, "\n"); for (i = 1; i <= n; i++) keep[line[i]] }
            NR % 4 == 1 { source = $0 }
            NR % 4 == 2 { number = $0 }
            NR % 4 == 0 && (source ":" number) in keep { printf "!!\t%s\0", $0 }'
}

# The untracked part of `population`, ignored or not, one real path per line: what `check`'s findings about added
# files read. A path holding a newline is the one spelling this cannot carry, and no round writes one.
untracked_paths() {
    local entry
    population | while IFS= read -r -d '' entry; do
        case "${entry%%$'\t'*}" in "??" | "!!") printf '%s\n' "${entry#*$'\t'}" ;; esac
    done
    return 0
}

# Stage the population by name, prove the index holds exactly it, and commit. It never
# fast-forwards and never closes: those are the next two commands, each run on its own after this
# one's output has been read (`doc/todo/02` section 8 step 5, ADR 1313).
commit_batch() {
    local message=$1
    [ -s "$message" ] || { echo "$message: no commit message there"; return 1; }
    message=$(realpath "$message")
    case "$message" in
        "$wt"/scratchpad/*) ;;
        "$wt"/*) echo "$message is in the worktree outside scratchpad/, so it would be committed with the batch — put it under scratchpad/ or outside the tree"; return 1 ;;
    esac
    cd "$wt" || return 1
    local entry code path listing
    local -a to_add=()
    listing=$(population | tr '\0' '\n') || { echo "cannot read $wt's status — nothing staged"; return 1; }
    [ -n "$listing" ] || { echo "nothing to commit outside scratchpad/"; return 1; }
    while IFS= read -r -d '' entry; do
        code=${entry%%$'\t'*}; path=${entry#*$'\t'}
        # A deletion already staged is in the population and on no disk, and `git add` refuses a
        # pathspec that matches nothing — for the whole list, which is how batch thirty-five's
        # commit came to carry one deletion and nothing else. It is staged already: count it,
        # never name it to `git add`.
        [ "$code" = "D " ] || to_add+=("$path")
    done < <(population)
    # `-f` because a population path may be under an ignore pattern (`shared_pattern_paths`), and
    # every pathspec is one literal path of the population, so it lets nothing else in.
    if [ "${#to_add[@]}" -gt 0 ]; then
        printf '%s\0' "${to_add[@]}" |
            git --literal-pathspecs add -A -f --pathspec-from-file=- --pathspec-file-nul ||
            { echo "git add refused (above) — nothing committed; the index may be partly staged, read git status"; return 1; }
    fi
    local want got
    want=$(printf '%s\n' "$listing" | cut -f2- | sort -u)
    got=$(git diff --cached --no-renames --name-only -z | tr '\0' '\n' | sort -u)
    printf 'population %s path(s), staged %s path(s)\n' "$(printf '%s\n' "$want" | grep -c .)" "$(printf '%s\n' "$got" | grep -c .)"
    if [ "$want" != "$got" ]; then
        echo "the index is not the population — nothing committed:"
        comm -23 <(printf '%s\n' "$want") <(printf '%s\n' "$got") | sed 's/^/    not staged: /'
        comm -13 <(printf '%s\n' "$want") <(printf '%s\n' "$got") | sed 's/^/    staged, not in the population: /'
        return 1
    fi
    # A here-string, not a pipe, for the reason `run` gives (ADR 8846, ADR 8870).
    if grep -q '^scratchpad/' <<< "$got"; then
        echo "a path under scratchpad/ is staged — nothing committed:"
        printf '%s\n' "$got" | grep '^scratchpad/' | sed 's/^/    /'
        return 1
    fi
    if [ -f .gitmodules ]; then
        local blobs
        blobs=$(git ls-files --stage -- $(git config -f .gitmodules --get-regexp '\.path$' | awk '{print $2}') |
            awk '$1 != "160000" { print $4 }' || true)
        [ -z "$blobs" ] || { echo "a submodule is staged as a blob — nothing committed:"; printf '%s\n' "$blobs" | sed 's/^/    /'; return 1; }
    fi
    git commit -q -F "$message" || { echo "git commit failed — the index is staged, nothing is committed"; return 1; }
    local left; left=$(population | tr '\0' '\n')
    printf 'committed %s; uncommitted outside scratchpad/ now %s (must be 0)\n' \
        "$(git log --oneline -1 | cut -c1-80)" "$(printf '%s' "$left" | grep -c . || true)"
    [ -z "$left" ] || return 1
    printf 'next, as its own command, from %s: git merge --ff-only %s — read it; then tools/batch.sh close %s\n' \
        "$root" "$(git rev-parse --abbrev-ref HEAD)" "$(git rev-parse --abbrev-ref HEAD)"
}

# What a person runs, built once from the commit `main` now names and installed into the main
# checkout's own `target/` — the one place this script writes outside the worktree, because it is
# where `doc/running-the-viewer.md` tells a person to look and it is gitignored. Run at the batch
# boundary, after the fast-forward and before `close` (`doc/todo/02` section 8 step 5, ADR 1511).
#
# **It refuses rather than install a binary of a commit `main` does not name**: a worktree holding
# anything uncommitted, or a branch whose HEAD is not `main`'s, would put a program under `target/`
# that no commit describes. The binaries carry no hash of their own (`quorra --version` opens a file
# called `--version`), so the commit they were built from is written beside them, in
# `target/installed-from`, with each file's SHA-256 — `tools/state.sh binaries` reads it back and
# says how far `main` has moved since.
#
# The names are `doc/todo/02` section 5's, and `tests/batch.rs` holds the two lists equal: the
# programs a person runs, each worker beside the program that looks for it there (a viewer that
# cannot find `pdf-sandbox-worker` refuses JBIG2 and JPEG 2000 rather than decoding them in
# process), and the two C libraries a person links against. One invocation for the programs,
# because each is a whole-graph fat link and Cargo runs them beside each other where separate
# commands run them one after another (ADR 0222); a second for the libraries, which `--bin` cannot
# name. The build directory is asked of Cargo in the worktree, never written down (trap 15).
install_binaries="quorra quorra-confined quorra-gtk quorra-qt pdf-sandbox-worker pdf-view-worker quorra-retrieve quorra-retrieve-worker quorra-transform quorra-draw quorra-transform-worker quorrafs quorrafs-projected pdf-vfs-worker pdf-media-worker pdf-difference-worker quorra-print quorra-print-worker"
install_libraries="viewer-ffi pdf-vfs-ffi"
# A program behind a feature no window is built with, as `name:features`: each is built in a Cargo
# run of its own, so that feature unification puts nothing of it into a window's build. The script
# worker links the engine and a window links only the client that spawns it, and it is looked for
# beside the window that spawns it, so it is installed with them (ADRs 1616, 1625). The sound helper
# is the one program that links an audio library, behind `device`, which a window leaves off so that
# it links only the client; it too is looked for beside the window (ADR 3317). Each is built with
# `-p` and the package its feature names, for `install_alone`'s reason below: `--bin` with no `-p`
# selects every member, and the script worker that runs a document's scripts would carry features
# only the windows ask for (ADRs 1616, 1714, 7735).
install_featured="pdf-script-worker:pdf-script-worker/engine quorra-sound:quorra-sound/device"
# A program built in a Cargo run that selects its own package and nothing else, as `name:package`,
# and left out of the one invocation above it: Cargo unifies a dependency's features over every
# package a build selects, and `--bin` with no `-p` selects every member, so the sandbox worker's
# dependencies would carry features only other members ask for — `bytemuck` with `derive` and
# `extern_crate_alloc` from the windows' graph, inside the process that decodes and encodes a
# document's images. Built alone, it is built with what its own manifest asks for, and
# `tools/conformance/tests/worker_features.rs` holds this line and the build below it (ADRs 1714,
# 2138). It stays in `install_binaries`, which is the list of what a person gets.
# The media worker decodes a document's sounds, so it is built from its own manifest for the sandbox
# worker's reason (ADR 3297).
install_alone="pdf-sandbox-worker:pdf-sandbox pdf-media-worker:pdf-media-worker"

install_batch() {
    [ -d "$wt" ] || { echo "$wt does not exist — install runs while the batch is open, before close"; return 1; }
    local dirty head on_main
    dirty=$(population | tr '\0' '\n') || { echo "cannot read $wt's status — nothing installed"; return 1; }
    [ -z "$dirty" ] || {
        echo "$wt holds $(printf '%s\n' "$dirty" | grep -c .) uncommitted path(s) outside scratchpad/ — a binary built from them is of no commit; commit first (tools/batch.sh commit), then fast-forward main:"
        printf '%s\n' "$dirty" | head -20 | sed 's/^/    /'
        return 1
    }
    head=$(git -C "$wt" rev-parse HEAD)
    on_main=$(git -C "$root" rev-parse main)
    [ "$head" = "$on_main" ] || {
        echo "main is at $(git -C "$root" rev-parse --short main) and the batch at $(git -C "$wt" rev-parse --short HEAD) — fast-forward main first (from $root: git merge --ff-only $(git -C "$wt" rev-parse --abbrev-ref HEAD)), so that what is installed is what main names"
        return 1
    }
    cd "$wt" || return 1
    local built name source target="$root/target" programs=() packages=() sums
    built=$(cargo metadata --no-deps --format-version 1 |
            grep -oE '"target_directory":"[^"]+"' | head -1 | cut -d'"' -f4)
    [ -n "$built" ] || { echo "cargo metadata named no target directory — nothing installed"; return 1; }
    built=$built/release
    local alone
    for name in $install_binaries; do
        for alone in $install_alone; do [ "$name" = "${alone%%:*}" ] && continue 2; done
        programs+=(--bin "$name")
    done
    for name in $install_libraries; do packages+=(-p "$name"); done
    echo "building ${install_binaries// /, } and the libraries of ${install_libraries// /, } (--release) in $built"
    cargo build --release "${programs[@]}" || { echo "the release build of the programs failed (above) — nothing installed"; return 1; }
    cargo build --release "${packages[@]}" --lib || { echo "the release build of the libraries failed (above) — nothing installed"; return 1; }
    local entry features
    for entry in $install_alone; do
        cargo build --release -p "${entry#*:}" --bin "${entry%%:*}" || { echo "the release build of ${entry%%:*}, alone, failed (above) — nothing installed"; return 1; }
    done
    for entry in $install_featured; do
        features=${entry#*:}
        cargo build --release -p "${features%%/*}" --bin "${entry%%:*}" --features "$features" || { echo "the release build of ${entry%%:*} with ${entry#*:} failed (above) — nothing installed"; return 1; }
    done
    local -a files=()
    for name in $install_binaries; do files+=("$name"); done
    for entry in $install_featured; do files+=("${entry%%:*}"); done
    for name in $install_libraries; do files+=("lib${name//-/_}.so"); done
    for name in "${files[@]}"; do
        [ -f "$built/$name" ] || { echo "$built/$name was not produced — nothing installed"; return 1; }
    done
    # Mode 775: the main checkout is shared through the `coders` group, and a file only its
    # installer could replace would stop the owner rebuilding over it.
    for name in "${files[@]}"; do
        install -Dm775 "$built/$name" "$target/$name" || { echo "install of $name into $target failed — target/ is part-installed; run install again"; return 1; }
    done
    sums=$(cd "$target" && sha256sum "${files[@]}")
    {
        printf '# commit %s\n' "$head"
        printf '# subject %s\n' "$(git -C "$wt" log -1 --format=%s | cut -c1-120)"
        printf '# installed %s from %s by tools/batch.sh install\n' "$(date -Iseconds)" "$built"
        printf '%s\n' "$sums"
    } > "$target/installed-from"
    source=$(git -C "$wt" log -1 --format='%h %cs')
    for name in "${files[@]}"; do
        printf '%-44s %10s bytes  built from %s\n' "$target/$name" "$(stat -c %s "$target/$name")" "$source"
    done
    # What `target/` holds that this did not put there: a program a person may still run, and
    # older than what was just installed.
    local left; left=$(find "$target" -maxdepth 1 -type f -perm -u+x ! -newer "$target/installed-from" -printf '%f\n' |
        grep -vxF -f <(printf '%s\n' "${files[@]}") | sort || true)
    [ -z "$left" ] || printf 'also in %s and not installed by this (older): %s\n' "$target" "$(printf '%s\n' "$left" | paste -sd' ')"
    printf 'installed %s file(s) from %s into %s; the record is %s/installed-from\n' "${#files[@]}" "$source" "$target" "$target"
}

close_batch() {
    # There is no `--force`, and a spelling of one is refused rather than read as a branch name.
    # The fix for a refusal is to commit the work or to move it; discarding it blind is the one
    # answer this command does not offer (ADR 1313).
    case "$1" in -*) echo "close takes a branch name and no options — commit the work (tools/batch.sh commit) or move it; nothing here discards it (ADR 1313)"; return 1 ;; esac
    # A shell whose working directory is the worktree loses it when the worktree goes: every
    # command after the close then fails with "getcwd: cannot access parent directories", which is
    # what happened to the merge of sessions 1038-1043 half a line after the fast-forward. Refuse.
    case "$PWD/" in "$wt"/*) echo "close from outside $wt — your shell is inside it"; return 1 ;; esac
    if [ -d "$wt" ]; then
        # Work nobody committed. `worktree remove --force` below deletes it without a word, and
        # batch thirty-five lost 128 files that way after a chained commit carried one deletion
        # (ADR 1313). Refuse, and say what is there.
        local dirty
        dirty=$(population | tr '\0' '\n') || { echo "cannot read $wt's status — not closing"; return 1; }
        [ -z "$dirty" ] || {
            echo "$wt holds $(printf '%s\n' "$dirty" | grep -c .) uncommitted path(s) outside scratchpad/ — commit them (tools/batch.sh commit) or move them; close would delete them:"
            printf '%s\n' "$dirty" | head -40 | sed 's/^/    /'
            return 1
        }
        # The branch named is the branch the worktree is on: the checks below read the name, and a
        # typed name that matches nothing read as "no commits main lacks".
        local on; on=$(git -C "$wt" rev-parse --abbrev-ref HEAD)
        [ "$on" = "$1" ] || { echo "$wt is on $on, not $1 — not closing"; return 1; }
    fi
    # And a branch with commits main lacks is not finished: the merge of sessions 1038-1043 ran
    # `git merge --ff-only` from inside the worktree, which merged the branch into itself and
    # exited 0, then closed it — deleting the only ref to the batch. The commit was recovered
    # from the object store, but only because nothing had run `gc` yet. Refuse instead.
    # A specification fetched for reading is a corpus document (the oracle and the accessibility
    # census walk page one of every doc/*.pdf). One written into THIS checkout's doc/ rather than
    # the main checkout's dies with the worktree, and the next merge sees the corpus shrink and its
    # floors fail for a cause nobody made — sessions 1071 and 1079. Refuse, and say where it goes.
    local stray; stray=$(find "$wt/doc" -maxdepth 1 -name "*.pdf" -type f 2>/dev/null || true)
    [ -z "$stray" ] || { echo "regular PDF(s) under the worktree's doc/ — move each to $root/doc/ and symlink it here, then close:"; echo "$stray"; return 1; }
    local ahead
    ahead=$(git -C "$root" rev-list --count "main..$1") || { echo "$1 is not a branch main can be compared with — not closing"; return 1; }
    [ "$ahead" = 0 ] || { echo "$1 has $ahead commit(s) main lacks — fast-forward main first (from the main checkout, not from inside the worktree)"; return 1; }
    # `--force` here is for `scratchpad/` and the symlinked data, which the checks above have
    # already shown to be the only things left in the tree.
    if [ -d "$wt" ]; then
        git -C "$root" worktree remove --force "$wt" || { echo "git worktree remove failed (above) — branch kept"; return 1; }
    fi
    git -C "$root" branch -D "$1" 2>/dev/null || true
    git -C "$root" worktree prune
    echo "$1: worktree and branch gone"
    debug_over_the_rule
}

# `--seed <dir>` copies a build directory of the batch (`release`, `debug`, `gates`) into the export's
# own target by reflink, which spares the dependencies' cold build. Only a directory the target does
# not already hold is seeded: a re-export keeps the target, and a second copy over a build the round
# made would put the batch's older artefacts over the round's newer ones. The copy is `--reflink=always`
# so that a filesystem without reflinks refuses rather than copies a build directory of tens of
# gigabytes in silence; `BATCH_SEED_REFLINK=auto` is for a test on a temporary filesystem. Prints
# what it did, one line, for the export's record.
seed_export_target() {
    local seed=$1 target=$2 name; name=$(basename "$seed")
    if [ -e "$target/$name" ]; then
        echo "$target/$name already held, not seeded again"
        return 0
    fi
    mkdir -p "$target"
    cp -a --reflink="${BATCH_SEED_REFLINK:-always}" -- "$seed" "$target/$name" ||
        { echo "export: the seed $seed could not be copied by reflink into $target — nothing is built from it" >&2; return 1; }
    echo "$seed copied by reflink into $target/$name"
}

# Stamps every regular file the export extracted with a time later than anything the seed holds
# (ADR 2467, trap 281). The export's sources are today's (`tar -m`), but the seed is copied *after*
# them, and its artefacts were built by whichever sibling last rebuilt the batch's directory, from
# that sibling's edited sources: artefacts newer than the sources are fresh to cargo, and the export
# compiled HEAD's crates against a mid-edit neighbour. After this stamp every workspace crate
# rebuilds from the export's own sources and every dependency, whose sources lie outside the export,
# stays fresh. The stamp is now, or one second past the newest file of a seed whose clock ran ahead.
# Symbolic links (the linked corpora) are not files here and are left alone, and so is `.cargo/`.
stamp_sources() {
    local out=$1 seed=${2:-} stamp newest
    stamp=$(date +%s)
    if [ -n "$seed" ]; then
        newest=$(find "$seed" -type f -printf '%T@\n' | sort -n | tail -n 1)
        newest=${newest%.*}
        [ -z "$newest" ] || [ "$newest" -lt "$stamp" ] || stamp=$((newest + 1))
    fi
    find "$out" -path "$out/.cargo" -prune -o -type f -exec touch -d "@$stamp" -- {} +
}

# A round's own export: HEAD plus the paths and patches it names, in `scratchpad/r<session>/export/`
# (or `--as <name>`'s directory beside it), for the clock holds and gates a round runs on its change
# alone while five siblings edit the same worktree (ADR 1890). Each trap an export built by hand
# can spring is a step here:
#
#   - **HEAD's tracked files from `git archive`, extracted with today's time** (`tar -m`): an
#     archive's files carry the commit's time, older than the artefacts of the export's last build,
#     so a rebuild over a re-export would hand back a binary of the previous one (trap 114).
#   - **Every path `git status --ignored` names in the worktree is linked in, and every submodule**:
#     the corpora, `doc/specs` behind the tracked specification links (`doc/PDF20_AN001-BPC.pdf`
#     is `turn_path`'s), the local-only documents in `doc/` and `doc/md/` — an archive leaves all of them out and a gate run there skips their pages
#     or measures nothing (traps 150, 162). The population is the worktree's, never a list (trap
#     25). Three kinds are not linked, each for its trap: `.cargo/`, whose `target-dir` is the
#     batch's shared build directory (trap 129); a `target` directory; and `__pycache__` (trap 114).
#   - **A named path is the worktree's file whole, and a shared file is a patch**: a path argument
#     takes every changed path at or under it, and must name at least one, since a name that matches
#     nothing exports HEAD and reads as the change (trap 25); a file another slot also edits goes in
#     as `--patch <file>`, the round's own hunks of it applied to HEAD's copy, never the worktree's
#     copy with a sibling's edits in it (trap 153). Every other changed path stays HEAD's, and the
#     record counts them.
#   - **Its own target directory**, `$BATCH_EXPORT_TARGET_ROOT/r<session>-<name>`, named in the export's
#     own `.cargo/config.toml`, which cargo reads before the worktree's (traps 50, 129).
#   - **A seed, if asked for, copied before the sources are stamped** (`--seed <build directory>`):
#     the artefacts of a directory the batch's siblings rebuilt are newer than sources extracted
#     before the copy, and cargo calls such a crate fresh and compiles HEAD against a neighbour's
#     edit; every extracted file is stamped after the seed and before the first build (trap 281).
#   - **The binaries' hashes**: `export-sums` writes the SHA-256 of every executable the export's
#     target directory holds into the record, so two exports' binaries are compared by digest
#     before a difference between them is quoted (trap 50).
#
# The record is `scratchpad/r<session>/<name>.export`, beside the tree rather than in it, where a
# sweep of the tree would read it. A second export of the same name replaces the tree and keeps the
# target directory, which the fresh times make rebuild what changed. Nothing here walks or builds,
# so nothing here takes the lock; the build in the export is the round's, behind the lock.
export_round() {
    local session=${1:-} name=export path entry patch found seed=
    local -a patches=() paths=() taken=() patched_paths=()
    [[ "$session" =~ ^[0-9]+$ ]] || { echo "export: give the session number first, then [--as <name>] [--seed <build directory>] [--patch <file>]... [<path>...]"; return 1; }
    shift
    while [ $# -gt 0 ]; do
        case $1 in
            --as) name=${2:-}; shift 2 || { echo "export: --as needs a name"; return 1; } ;;
            --patch)
                [ -s "${2:-}" ] || { echo "export: --patch ${2:-} is not a patch file"; return 1; }
                patches+=("$(realpath "$2")"); shift 2 ;;
            --seed)
                [ -d "${2:-}" ] || { echo "export: --seed ${2:-} is not a build directory"; return 1; }
                seed=$(realpath "$2"); shift 2 ;;
            --) shift; paths+=("$@"); break ;;
            -*) echo "export: no option $1"; return 1 ;;
            *) paths+=("$1"); shift ;;
        esac
    done
    [[ "$name" =~ ^[a-z0-9][a-z0-9-]*$ ]] || { echo "export: --as $name is not a name of lower-case letters, digits and dashes"; return 1; }
    local out="$wt/scratchpad/r$session/$name" record="$wt/scratchpad/r$session/$name.export"
    local target="$BATCH_EXPORT_TARGET_ROOT/r$session-$name"
    local commit; commit=$(git -C "$wt" rev-parse HEAD)
    local changed; changed=$(population | tr '\0' '\n') || { echo "export: cannot read $wt's status — nothing exported"; return 1; }
    # Every named path is checked before anything is written, so a refusal leaves the last export.
    for path in "${paths[@]}"; do
        path=${path%/}
        found=$(printf '%s\n' "$changed" | awk -F'\t' -v p="$path" 'NF > 1 && ($2 == p || index($2, p "/") == 1)')
        [ -n "$found" ] || { echo "export: $path names no changed path of $wt, so it would export HEAD's and read as the change — nothing exported"; return 1; }
        while IFS= read -r entry; do taken+=("$entry"); done <<< "$found"
    done
    # And every patch against HEAD itself, in an index of its own read from HEAD, so a patch made
    # against the worktree's copy — a sibling's hunks in its context — is refused before anything
    # is written; and a file is taken whole or patched, never both.
    local index="$wt/scratchpad/r$session/.$name.index" patched
    mkdir -p "$(dirname "$index")"
    for patch in "${patches[@]}"; do
        GIT_INDEX_FILE=$index git -C "$wt" read-tree HEAD
        GIT_INDEX_FILE=$index git -C "$wt" apply --cached --check "$patch" 2>/dev/null ||
            { rm -f "$index"; echo "export: $patch does not apply to HEAD — nothing exported"; return 1; }
        while IFS= read -r patched; do
            patched_paths+=("$patched")
            for entry in "${taken[@]}"; do
                [ "${entry#*$'\t'}" != "$patched" ] && continue
                rm -f "$index"; echo "export: $patched is named whole and patched by $patch — take it one way; nothing exported"; return 1
            done
        done < <(GIT_INDEX_FILE=$index git -C "$wt" apply --cached --numstat "$patch" | cut -f3-)
    done
    rm -f "$index"
    rm -rf -- "$out"
    mkdir -p "$out"
    git -C "$wt" archive HEAD | tar -x -m -C "$out"
    local linked=0 submodules=0
    while read -r path; do
        rm -rf -- "${out:?}/$path"; ln -sfn "$(realpath "$wt/$path")" "$out/$path"
        submodules=$((submodules + 1))
    done < <(git -C "$wt" ls-files --stage | awk '$1 == "160000" { print $4 }')
    while IFS= read -r -d '' entry; do
        [ "${entry:0:3}" = '!! ' ] || continue
        path=${entry:3}; path=${path%/}
        case "/$path/" in
            /scratchpad/*|/.cargo/*|*/target/*|*/__pycache__/*) continue ;;
        esac
        mkdir -p "$out/$(dirname "$path")"
        rm -rf -- "${out:?}/$path"; ln -sfn "$(realpath "$wt/$path")" "$out/$path"
        linked=$((linked + 1))
    done < <(git -C "$wt" status --ignored --porcelain=v1 -z)
    # The named paths, whole, at today's time (`cp` without `-p`), and a deletion as a deletion.
    for entry in "${taken[@]}"; do
        path=${entry#*$'\t'}
        if [ -e "$wt/$path" ] || [ -L "$wt/$path" ]; then
            mkdir -p "$out/$(dirname "$path")"
            cp --no-dereference --preserve=mode --remove-destination -- "$wt/$path" "$out/$path"
        else
            rm -f -- "${out:?}/$path"
        fi
    done
    # A patch applies to HEAD's copy, with git's own repository search stopped at the export, so
    # `git apply` treats the export as a plain directory rather than as a subdirectory of the
    # worktree, where it would skip every path outside it without a word.
    local numstat=
    for patch in "${patches[@]}"; do
        (cd "$out" && GIT_CEILING_DIRECTORIES=$(dirname "$out") git apply "$patch") ||
            { echo "export: $patch did not apply in $out, though it applies to HEAD — $out holds HEAD and the named paths only"; return 1; }
        numstat+=$(cd "$out" && GIT_CEILING_DIRECTORIES=$(dirname "$out") git apply --numstat "$patch" | sed "s|^|patch: |; s|\$| ($(basename "$patch"))|")$'\n'
    done
    mkdir -p "$out/.cargo"
    printf '[build]\ntarget-dir = "%s"\n' "$target" > "$out/.cargo/config.toml"
    local seeded=none
    [ -z "$seed" ] || seeded=$(seed_export_target "$seed" "$target") || return 1
    stamp_sources "$out" "$seed"
    # What stays HEAD's: the worktree's changed paths that are neither taken nor patched.
    local left; left=$( { printf 'taken\t%s\n' "${taken[@]#*$'\t'}" "${patched_paths[@]}"; printf '%s\n' "$changed"; } |
        awk -F'\t' '$1 == "taken" { own[$2] = 1; next } NF > 1 && !($2 in own) { n++ } END { print n + 0 }')
    {
        printf 'HEAD plus %s path(s) and %s patch(es), of %s, exported %s from %s into %s\n' \
            "${#taken[@]}" "${#patches[@]}" "$commit" "$(date '+%Y-%m-%d %H:%M')" "$wt" "$out"
        printf 'target-dir: %s, named in the export'"'"'s own .cargo/config.toml (traps 50, 129)\n' "$target"
        printf 'seed: %s\n' "$seeded"
        for entry in "${taken[@]}"; do printf 'taken: %s\n' "$entry"; done
        printf '%s' "$numstat"
        printf 'left at HEAD: %s changed path(s) of the worktree that no path or patch named (trap 153)\n' "$left"
        printf 'linked: %s gitignored path(s) of the worktree and %s submodule(s), not .cargo/, target or __pycache__ (traps 129, 150, 162)\n' \
            "$linked" "$submodules"
    } > "$record"
    echo "export: $out — HEAD $commit plus ${#taken[@]} path(s) and ${#patches[@]} patch(es), $left changed path(s) left at HEAD, $linked ignored path(s) and $submodules submodule(s) linked; target $target; $record"
}

# The SHA-256 of every executable the export's target directory holds — each profile's binaries,
# examples and test binaries, the files cargo writes with no extension and the executable bit —
# into the export's record in place of the last summing, so the record says which binaries the
# figures taken in it came from (trap 50). Run after the round's build, beside it in the lock or
# after it; it reads and hashes and builds nothing. A test binary is `<profile>/deps/<test>-<hash>`
# up to Cargo 1.99 and `<profile>/build/<package>/<hash>/out/<test>-<hash>` from 1.100, and both
# are summed; that directory's other executables are a build script (`build_script_build`) and
# each program's copy before Cargo puts it in `<profile>/`, neither of which carries the hash
# (ADR 2914).
export_sums() {
    local session=${1:-} name=export
    [[ "$session" =~ ^[0-9]+$ ]] || { echo "export-sums: give the session number first, then [--as <name>]"; return 1; }
    [ "${2:-}" = --as ] && name=${3:-}
    local record="$wt/scratchpad/r$session/$name.export" target sums
    [ -s "$record" ] || { echo "export-sums: no export record at $record — run tools/batch.sh export $session first"; return 1; }
    target=$(sed -n 's/^target-dir: \([^,]*\),.*/\1/p' "$record" | head -1)
    [ -d "$target" ] || { echo "export-sums: $target holds no build yet"; return 1; }
    sums=$(cd "$target" && find . -mindepth 2 -maxdepth 6 -type f -perm -u+x ! -name '*.*' -regextype posix-extended \
            \( -regex '\./[^/]+/(deps|examples)/[^/]+' -o -regex '\./[^/]+/[^/]+' \
            -o -regex '\./[^/]+/build/[^/]+/[0-9a-f]{16}/out/[^/]+-[0-9a-f]{16}' \) -printf '%P\0' |
        sort -z | xargs -0 -r sha256sum)
    sed -i '/^built: /d; /^summed /d' "$record"
    {
        printf 'summed %s: %s executable(s) in %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$(printf '%s' "$sums" | grep -c . || true)" "$target"
        [ -z "$sums" ] || printf '%s\n' "$sums" | sed 's/^/built: /'
    } >> "$record"
    echo "export-sums: $(printf '%s' "$sums" | grep -c . || true) executable(s) of $target into $record"
}

case "${1:-}" in
    open)  open_batch "${2:?branch name}" ;;
    # The merge's whole gate run, whose first act empties the shared gate log: a round that took it
    # for a list of the gates cut the merge's log short, so the run is asked for by the one caller
    # it is for, and anyone else is pointed at the lists (trap 270, ADR 2387).
    gates)
        case "${2:-}" in
            --train | --week | --list)
                [ -z "${3:-}" ] || { echo "tools/batch.sh gates $2 takes no further word, not ${3}" >&2; exit 2; }
                gates "$2"; exit ;;
        esac
        if [ "${2:-}" != --merge ]; then
            printf '%s\n' "tools/batch.sh gates is the merge's whole gate run, and its first act empties $log." \
                "A round runs a gate by its own command: doc/todo/02 section 2's map and tools/round.sh <kind> name them (trap 270)." \
                "The merge runs it as: tools/batch.sh gates --train, which runs what its tree owes, or gates --merge, which runs all" >&2
            exit 2
        fi
        case "${3:-}" in
            ''|--clocks) ;;
            *) echo "tools/batch.sh gates --merge takes --clocks and nothing else, not ${3}" >&2; exit 2 ;;
        esac
        gates "${3:-}" ;;
    raster-examples) raster_examples "${2:-}" ;;
    arms)  export_arms "${2:-}" ;;
    arms-held) arms_held "${2:?}" "${3:?}" "${4:?}" ;;
    export) shift; export_round "$@" ;;
    export-sums) shift; export_sums "$@" ;;
    check) check_batch ;;
    summary) gate_summary "${2:?a gate name}" ;;
    commit) commit_batch "${2:?a commit message file}" ;;
    install) install_batch ;;
    close) close_batch "${2:?branch name}" ;;
    *) awk 'NR < 3 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "${BASH_SOURCE[0]}"; exit 1 ;;
esac
