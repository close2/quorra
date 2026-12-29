#!/usr/bin/env bash
#
# What the numbers are today.
#
# This script exists so that no instruction document has to carry a count. A fact that can
# be counted is not written down; what is written down is the command that counts it, and
# this is that command. Every figure it prints is a *gate's own output*, filtered — nothing
# here performs arithmetic on a gate's numbers, because arithmetic beside a gate's figure is
# exactly the thing that goes stale while the figure beside it is current.
#
# It is a shell script rather than a Rust binary on purpose: its whole job is to run other
# programs and show what they said, so a build step in front of it would put a compile
# between a question and its answer, and its source would stop being a readable list of the
# commands the documents used to state in prose. ADR 0281.
#
#   tools/state.sh                 # every section, in cost order (minutes)
#   tools/state.sh quick           # only the sections that need no corpus run (seconds)
#   tools/state.sh ledger oracle   # named sections, in the order given
#   tools/state.sh --list          # the section names
#   tools/state.sh --round 1431 save   # the walks' lock lines name the round
#   TURN_WATCH="22060 personwithdog" tools/state.sh turn   # and those rows' in-band figures too
#
# Exit status is the worst of the commands it ran, so a round may trust a zero. A clock gate that
# judged none of its figures fails that one test with a line of its own (`not_judged.rs`, ADR 3958,
# ADR 8101), which `judged_nothing` below reads; this script exits 3 only when that is the worst it
# saw, so a 3 says "nothing failed, and something judged nothing".
#
# Every section reads and none writes: a command that counts may not write, because six rounds edit
# one worktree at once and the merge fast-forwards from it (ADR 1487, `tools/conformance/tests/
# read_only.rs`). The one line a walk adds is its lock's, to `$HEAVY_WALK_LOG`, outside every
# tree (`walk` below).

set -u -o pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root" || exit 1
root_of_tree=$root
# The machine-local places, `tools/places.sh`'s, each overridable by the environment (ADR 2656).
. "$root/tools/places.sh"
# Every walk that runs `mutool` as a reference draws on the pinned build `tools/build-mupdf.sh`
# makes, handed over by the one setting `pdfref` reads rather than found on `PATH` (ADR 4309).
export PDFREF_MUTOOL="${PDFREF_MUTOOL:-$PDF_VIEWER_MUPDF/install/bin/mutool}"
# Under the agent's task budget, the figure `tools/bounded.sh` writes once (trap 116, ADR 1612); a
# limit already at or under it is kept.
task_budget=$("$root/tools/bounded.sh" --task-budget) || exit 1
[ "$(ulimit -u)" != unlimited ] && [ "$(ulimit -u)" -le "$task_budget" ] || ulimit -u "$task_budget" || exit 1

status=0
not_judged=0

heading() { printf '\n== %s ==\n%s\n\n' "$1" "$2"; }

# Whether a test run's output, on standard input, is a run that judged nothing and failed nothing
# else (ADR 8101): at least one test failed with `not_judged.rs`'s `<gate>: the run is NOT JUDGED —`
# message, and the harness's `test result:` lines count no more failed tests than there are such
# messages. A gate's unjudged run is a failed test rather than an exit, so the binary's other tests
# ran and are counted here, and one of them failing makes the run a failure (review 2387, Y24).
# `tools/batch.sh` asks the same question through `--judged-nothing`.
judged_nothing() {
    local output marked failed
    output=$(cat)
    marked=$(printf '%s\n' "$output" | grep -c ': the run is NOT JUDGED — ') || true
    failed=$(printf '%s\n' "$output" | sed -n 's/^test result: FAILED\. [0-9]* passed; \([0-9]*\) failed;.*/\1/p' |
        awk '{ sum += $1 } END { print sum + 0 }')
    [ "$marked" -gt 0 ] && [ "$failed" -le "$marked" ]
}

# Runs a command, remembers a failure, and prints the lines matching an extended regexp.
# The regexp is the only editorialising this script does: it chooses which of the gate's own
# lines are the summary, and it never rewrites one.
run() {
    local title=$1 filter=$2
    shift 2
    heading "$title" "$*"
    local output
    output=$("$@" 2>&1)
    local code=$? failed=0
    # A gate that fails is named where it failed, not only in the script's exit status: a
    # non-zero exit that set `status` and printed nothing would let a reader of the printed state
    # see every gate's summary line and not the one that had failed.
    #
    # A clock gate's run that judged nothing, and failed nothing besides, is neither a pass nor a
    # failure of the program: it is said by name on the section's own line, and kept apart from
    # `status` so that a later section's real failure is not hidden behind it, nor it behind a later
    # pass (review 2346, Q03). Read only from a failed run (ADR 8101).
    if [ $code -ne 0 ] && printf '%s\n' "$output" | judged_nothing; then
        not_judged=1
        printf '  ✗ the gate exited %s: NOT JUDGED — it judged none of its figures\n' "$code"
    elif [ $code -ne 0 ]; then
        status=$code
        failed=1
        printf '  ✗ the gate exited %s\n' "$code"
    fi
    printf '%s\n' "$output" | grep -E "$filter" || {
        printf 'no line matched %s — the gate said:\n' "$filter"
        printf '%s\n' "$output" | tail -20
        status=1
        return 0
    }
    # A gate that failed is also said *why*, whatever its filter keeps (ADR 4749). A filter is chosen
    # for the summary of a run that went to its end, so a failure the gate did not turn into a summary
    # line — a test's panic under a `test result` filter, an assertion beside a report's own lines, a
    # build that stopped — kept the status and dropped the reason. The lines that say why are the
    # program's own, found by their shape, and only on a failure: a green section reads as it did.
    if [ $failed -eq 1 ]; then
        local reasons
        reasons=$(printf '%s\n' "$output" | grep -vE "$filter" | failure_reasons)
        if [ -n "$reasons" ]; then
            printf '  the gate said why:\n%s\n' "$reasons"
        else
            printf '  no line says why — the gate ended:\n'
            printf '%s\n' "$output" | tail -20
        fi
    fi
    return 0
}

# The lines of a failed command's output that name why it failed, in the order it printed them, each
# once, and at most `failure_reason_lines` of them (ADR 4749): a Rust panic's `panicked at` line and
# the message lines under it, a test runner's line naming a failed test (nextest's `FAIL [`,
# `TIMEOUT [` and the signals', libtest's `test … FAILED`), and Cargo's or rustc's `error:` line. A
# shape and not a gate's vocabulary, because every gate here is a Rust program or Cargo, and those are
# the three ways they say a thing went wrong when the gate's own report did not.
failure_reason_lines=16
failure_reasons() {
    awk -v cap="$failure_reason_lines" '
        function keep(line) {
            if (seen[line]++) return
            if (++kept <= cap) print line
        }
        message > 0 {
            if ($0 ~ /^[[:space:]]*$/ || $0 ~ /^(note: |stack backtrace:)/ || $0 ~ /panicked at /) {
                message = 0
            } else {
                keep($0)
                message--
                next
            }
        }
        /panicked at / { keep($0); message = 3; next }
        /^[[:space:]]*(FAIL|TIMEOUT|SIGSEGV|SIGABRT|SIGBUS|SIGKILL|SIGILL|ABORT|LEAK-FAIL) +\[/ { keep($0); next }
        /^test .* \.\.\. FAILED$/ { keep($0); next }
        /^error(\[E[0-9]+\])?: / { keep($0); next }
        END { if (kept > cap) printf "  … and %d more such line(s)\n", kept - cap }
    '
}

# A corpus walk, behind the heavy-walk lock in the lane its kind takes: `walk <kind>
# [<tools/bounded.sh option>…] -- <command>`, an option being `--build '<cargo build arguments>'` for
# a program the walk spawns beyond the sandbox worker. **A section may not walk unlocked**, because
# `doc/environment.md`'s first rule is one heavy walk on each of the lock's lanes and a section is
# run by a round as often as by a person; a walk this script ran bare was a walk beside whatever
# held the lock, on no line of its log (ADR 1698). The kind is declared, never measured, because a
# lane is granted before the walk starts (ADR 1684):
#
# - `small` — the second lane, killed at 6 GiB: a walk the merge's lines show peaking at half that
#   or less;
# - `large` — the first lane and 12 GiB: every other walk;
# - `clock` — both lanes, alone: a walk whose verdict is a time, which a neighbour's load can move —
#   every gate `tools/batch.sh`'s `clock_gates` names, and the launch and frame figures beside them;
# - `long` — the second lane only, killed at 6 GiB: a census whose length is its population's, which
#   holds its lane for as long as it runs and so may not take the first (ADR 1756).
#
# Four threads unless the caller set its own, as the merge's gates run, because a walk's peak is the
# documents it holds in flight (ADR 0798) and the kinds were read off the merge's lines. A walk run
# inside a hold of the lock — the merge's, or a round's own `--lock` line around this script — runs
# under that hold rather than queueing behind it; a `clock` walk there is refused, and the cure is to
# run the section bare. `--round <session>`, the script's first argument, names the round on the
# walk's line.
#
# **What a walk spawns is built inside its hold** (trap 109, ADR 1710). `pdf-sandbox-worker` is
# another package's binary, so Cargo does not build it for a test (trap 10), and one built before the
# lock is as old as the moment the walk stopped queueing — five siblings edit the tree meanwhile. So
# the walk's own `--build` rebuilds it for the profile the command names, before the command and in
# the same hold and bound, and the line's `cmd=` stays the gate's. A package's own binaries need no
# line, because Cargo builds them for that package's integration tests: `pdf-vfs-worker` and
# `pdf-view-worker` are in the unit graph of the walks that spawn them.
walk() {
    local kind=$1 tree=12 declared= options=() worker builds=()
    shift
    case $kind in
    small) tree=6 ;;
    large) ;;
    clock) declared=--clock ;;
    long) declared=--long tree=6 ;;
    *)
        printf 'walk: no such kind %s (small, large, clock or long)\n' "$kind" >&2
        return 64
        ;;
    esac
    while [ $# -gt 0 ] && [ "$1" != -- ]; do
        options+=("$1")
        shift
    done
    worker=$(walk_worker "${@:2}")
    [ -z "$worker" ] || builds=(--build "$worker")
    RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-4}" \
        tools/bounded.sh --lock $declared --round "$walk_round" --tree "$tree" "${builds[@]}" "${options[@]}" "$@"
}

# The `cargo build` arguments for the sandbox worker a walk's command spawns, under the command's own
# profile — `--release`, `--profile <name>` or the dev profile's none — and nothing for a command that
# is not cargo's, or that runs over the whole `--workspace`, which builds every package's binaries and
# the worker with them. The command's own `--` ends the words read. `tools/state.sh --walk-worker
# <command>` prints it, which is what `tools/conformance/tests/bounded.rs` asks.
walk_worker() {
    local word previous= profile=
    case ${1-} in *cargo) ;; *) return 0 ;; esac
    for word in "${@:2}"; do
        [ "$word" != -- ] || break
        case $word in
        --workspace) return 0 ;;
        --release) profile=--release ;;
        esac
        [ "$previous" != --profile ] || profile="--profile $word"
        previous=$word
    done
    printf '%s\n' "${profile:+$profile }-p pdf-sandbox --bins"
}

section_ledger() {
    # Every status the ledger has, `departed` among them and counted as itself: the word the owner
    # added in answer to doc/questions/Q63 says a requirement was decided against with its cost
    # recorded, and folding it into `implemented` would hide the sentence while folding it into
    # `partial` would go on counting a decision as debt. ADR 1119. The binary runs without `--write`,
    # so it counts and writes nothing: a state section is read-only, and this file is the one six
    # rounds edit at once (ADR 1487). Its first line says whether the ledger is in generated form.
    # Its `held by` lines count, per status, the rows a fixture holds, the rows held only by walks
    # or corpus witnesses, and the rows naming no test (ADR 1497).
    run "ledger" '.' cargo run -q -p conformance --bin ledger
}

# The reading list behind every `departed` row. The status says a requirement was decided against
# with its cost recorded in an ADR, and the gate can check that the ADR exists but not that its
# premise still holds — so this prints, per row, the argument its first sentence names and how many
# later ADRs cite that argument or the clause. Whether a premise has expired is a person's to read
# (ADR 1166); the whole reading list is one command away, `--bin departures`.
section_departures() {
    run "the argument behind every departed row" \
        '^[0-9]+ departed row|^§|^  (nothing later cites|since, to re-read)' \
        cargo run -q -p conformance --bin departures
}

# Every mention of a command-line flag, against the flags the program named actually accepts.
# Both populations are derived — the binaries from the workspace's manifests, the accepted set
# from each binary's own source — so a program added or a flag renamed is counted without this
# script being edited (ADR 1213). The filter keeps the run's denominators, the per-binary line and
# every finding; `cargo test -p conformance --test flags` is the gate, and its second test is the
# calibration.
section_flags() {
    run "flags a message names against the flags the program accepts" \
        '^[0-9]+ binary\(ies\)|mention\(s\) of a flag|^  [a-z]' \
        cargo run -q -p conformance --bin flags
}

# Every Rust path a doc comment names, against the items this workspace declares. A `§` is checked
# against the standard and a file path against the tree; a path in prose — `Interpreter::run`,
# `crate::edit::apply` — was read by nothing, and rustdoc resolves only the linked form and only
# under `cargo doc`, which no tier runs (ADR 1273). The filter keeps the run's denominators, each
# finding and the count on every rung; `cargo test -p conformance --test names` is the gate, and
# its second test is the calibration.
section_names() {
    run "a Rust path a doc comment names against the items this tree declares" \
        'path\(s\) in |name\(s\) this workspace declares|whose prefix this tree declares|^  [a-z]|^ *[0-9]+  ' \
        cargo run -q -p conformance --bin names
}

# Every clause a source file cites, against the `code` list of the row for that clause. A `code`
# list is the ledger's index into the tree and it decays in one direction only: a round adding a
# reader cites the clause beside the code, because principle 5 requires it, and editing a row in
# another file is the step it forgets (ADR 1274). It ranks rather than fails — a citation may point
# at a neighbour rather than implement anything — so the filter keeps the denominators and the top
# rung; `cargo test -p conformance --test cited` gates the calibration alone. A checker citing the
# clause it checks has a rung of its own, printed as a count per named crate (`cited::CHECKERS`).
# A citation of a heading the ledger rows nothing under by design — an informative annex, a whole
# clause — is counted per class (`cited::Unrowed`) with the numbers it holds; every other no-row
# pair is listed and read first, because it is zero on a clean tree and rises only for a real gap:
# a `§` that meant a section of an ADR, an RFC or a `doc/todo` file named at the end of the line
# before is written "section N". Those under `raster/` are counted apart. ADR 1355.
section_cited() {
    run "a clause a file cites against that clause's own code list" \
        'pair\(s\) over |a row claiming work|a checker cites|^  crates/|pair\(s\) the row already names|pair\(s\) cite |no class that says why|no-row pair\(s\) lie under|^  §' \
        cargo run -q -p conformance --bin cited
}

# Whether the four navigational documents — `doc/PLAN.md`, `doc/crate-map.md`,
# `doc/state-of-play.md`, `doc/HANDOVER.md` — are still true of the tree, asked of the three sweeps
# that count their own population and of the history `CLAUDE.md`'s comment rule keeps out of them.
# `pointers` prints its counts and every absent pointer those four documents hold; `overtaken` and
# `unread` print the counts over the page-list notes and the ledger, which the four documents point
# into, and `unread` names each confirmed claim — an entry a note calls unread that no source
# quotes, which only the clause can settle. `retired` is not run here, because its nouns are the caller's — the string a correction
# retired — and a list of them written into this script would be the stale copy it exists to find.
# A hit is a reading list and not a verdict: each sweep's own last line says what its noise is.
section_navigation() {
    run "the four navigational documents' pointers into the tree" \
        '^[0-9]+ path pointer|— doc/(PLAN|crate-map|state-of-play|HANDOVER)\.md:[0-9]+$' \
        cargo run -q -p conformance --bin pointers
    run "page-list notes a later decision overtook" \
        '^[0-9]+ page-list note' \
        cargo run -q -p conformance --bin overtaken
    run "ledger entries claimed unread that the tree quotes" \
        '^[0-9]+ rows claim|^confirmed: ' \
        cargo run -q -p conformance --bin unread
    # `grep -c` exits 1 when no file matches, which is the clean answer, so only 2 is a failure.
    run "history the comment rule keeps out of the four documents" \
        ':[0-9]+$' \
        bash -c 'grep -cE "hundred-and-|one round later|round [0-9]{3,4}|session [0-9]{3,4}|used to (reach|read|be|draw|name|hold|refuse)" "$@"; [ $? -le 1 ]' \
        history doc/PLAN.md doc/crate-map.md doc/state-of-play.md doc/HANDOVER.md
}

# How much of `CLAUDE.md`'s comment rule is still owed: its own grep, run as written, and each hit
# sorted by shape into code, a session this program or the desktop has, a round's session by
# ordinal or number, and the lines neither list decides. `raster/` is counted apart, because
# `CLAUDE.md`'s grep does not reach it. A count and a reading list, never a gate: whether "a session
# that reads it" is advice or history is a question about English (ADR 1403).
section_comments() {
    run "history in Rust comments, by shape" \
        '^[0-9]+ lines match|^(crates and tools|raster): ' \
        env PYTHONDONTWRITEBYTECODE=1 python3 tools/comment-history.py
}

# Every superlative the corpus gates' notes, `raster_golden`'s and the ledger's notes scope to a
# population that grows — "the tightest limit this bucket has measured" — with the numbers each
# sentence asserts. The population grows after the sentence is written, so a later row overtakes it
# and nothing points back; each hit is read against the table it claims and an overtaken one is
# rewritten as what is, usually as a comparison with a named member, which does not decay. A hit read
# and kept goes into the tool's `READ` list with its reason, and conformance's `superlatives` test holds
# the unread at zero (ADR 1427, ADR 6229).
section_superlatives() {
    run "superlatives scoped to a growing population" \
        '^[0-9]+ superlative|^  (oracle\.rs|corpus\.rs|raster_golden|ledger|read and kept) ' \
        env PYTHONDONTWRITEBYTECODE=1 python3 tools/superlatives.py --count
}

# Where one file, one type or one function carries too much: the four tables of
# `tools/god-census.py` (files, impl blocks, types, functions), each at its default top. A reading
# list for `doc/todo/74-the-god-classes.md`, never a gate; the census counts and the todo file
# orders what it counts.
section_gods() {
    run "god-class census (largest files, impl blocks, types, functions)" \
        '^[0-9]+ files|^[a-z].* by |^ +[0-9]+ ' \
        env PYTHONDONTWRITEBYTECODE=1 python3 -I -B tools/god-census.py --top 5
}

# Whether the prose is true, as one answer: the eight sweeps that read what this tree writes about
# itself, each run as its own section runs it, each reduced to the one line that is its count, and
# each followed by the command that lists what it counted. No logic of its own — a round asked "is
# the prose true" needs one command, and the sweeps stay where they are argued: comment history
# (ADR 1403), superlatives (ADR 1427), overtaken page-list notes and unread-entry claims (the
# navigation section's two ledger sweeps), a Rust path a doc comment names (ADR 1273), an
# environment variable a document names (`tests/variables.rs`), a cargo target or `tools/` script
# a document's command names (`tests/commands.rs`, ADR 1475), and a crate or program a ledger
# note names (ADR 1437, which is inside the ledger gate, so its line is that gate's verdict and
# whatever the gate found prints beneath it). ADR 1451.
prose_line() {
    local label=$1 filter=$2 lists=$3 output code line
    shift 3
    output=$("$@" 2>&1)
    code=$?
    line=$(printf '%s\n' "$output" | grep -E "$filter" | head -1)
    [ $code -ne 0 ] && status=$code
    [ -z "$line" ] && { status=1; line="no line matched — run the command below"; }
    printf '%-10s %s\n%-10s   lists: %s\n' "$label" "$line" "" "$lists"
    # The ledger gate holds more than the program-name sweep, so a failure prints what it found:
    # a line naming no program is another of the gate's problems, read before this line is.
    [ $code -ne 0 ] && printf '%s\n' "$output" | grep -E '^  §' | head -10
    # And, as `run` does, the lines that say why a sweep failed beyond its findings (ADR 4749).
    [ $code -ne 0 ] && printf '%s\n' "$output" | grep -vE "$filter|^  §" | failure_reasons
    return 0
}

section_prose() {
    heading "whether the prose is true: eight sweeps, one count each" "tools/state.sh prose"
    prose_line comments '^crates and tools: ' 'tools/state.sh comments' \
        env PYTHONDONTWRITEBYTECODE=1 python3 tools/comment-history.py
    prose_line superlat. '^[0-9]+ superlative' 'tools/state.sh superlatives' \
        env PYTHONDONTWRITEBYTECODE=1 python3 tools/superlatives.py --count
    prose_line overtaken '^[0-9]+ page-list note' 'cargo run -q -p conformance --bin overtaken' \
        cargo run -q -p conformance --bin overtaken
    prose_line unread '^[0-9]+ rows claim' 'cargo run -q -p conformance --bin unread' \
        cargo run -q -p conformance --bin unread
    prose_line names '^no doc comment names|path\(s\) whose prefix this tree declares' 'tools/state.sh names' \
        cargo run -q -p conformance --bin names
    prose_line variables 'variable\(s\) read by the code' 'cargo test -p conformance --test variables -- --nocapture' \
        cargo test -p conformance --test variables -- --nocapture
    prose_line commands 'cargo command\(s\) in' 'cargo test -p conformance --test commands -- --nocapture' \
        cargo test -p conformance --test commands -- --nocapture
    prose_line programs '^test result' 'cargo test -p conformance --test conformance the_ledger_agrees_with_the_standard_and_with_the_tree' \
        cargo test -p conformance --test conformance the_ledger_agrees_with_the_standard_and_with_the_tree -- --exact
}

# Every ledger note's opening and closing sentence, against the row's own `status` field. A note's
# last sentence is the "what keeps this row `partial`" clause and every later round appends above
# it; its first sentence is what a round that moves a status rewrites around. Both are inside the
# row, so no other sweep compares them with the field beside them (ADR 1249). It prints a reading
# list rather than failing: whether a sentence is about this row is a question about English.
section_last_sentences() {
    run "a note's opening and closing sentence against its own status" \
        'row\(s\) carry a note|^doc/conformance/ledger.toml' \
        cargo run -q -p conformance --bin last_sentences
}

# The frontier map's membership against the ledger's own open rows. `doc/todo/65` states its
# population in its opening lines — the `partial` and `reported` rows and only those — and both
# sides are lists, so this is the one comparison in this family that fails rather than prints
# (ADR 1250). `conformance` runs the same test; this is the line that shows its summary alone.
section_frontier() {
    run "the frontier map against the ledger's open rows" \
        'open row\(s\), each placed once|places §|is §' \
        cargo test -q -p conformance --test conformance -- --nocapture the_frontier_map
}

section_conformance() {
    run "conformance (citations, quotations, tables, ledger rows)" \
        '^[0-9]+ (citations|quotations)|naming a section of one of this|instruction documents, every one|owe a review|^conformance ledger|^  (implemented|partial|departed|reported|silent|inapplicable|writer-side|out-of-scope) |unsettled rows owe a debt|name .* distinct tables|name a test file' \
        cargo test -p conformance -- --nocapture
}

# The documentation build, warnings denied, of the whole workspace: every item, private ones
# included, as `--document-private-items` builds it — so a link to an item that moved or is compiled
# only for tests, a bracketed letter rustdoc reads as a link, an ambiguous name and a public page
# linking a private item fail here rather than on a reader's page (ADR 1938). Cargo's workspace
# membership is the population, so a new member cannot be skipped.
# A large walk, because an edit rebuilds dependencies as well as documenting the workspace. Two
# Cargo jobs keep that rebuilding graph within the large lane; four crossed its 12 GiB ceiling
# (ADR 2190). A warm documentation build alone does not measure that rebuilding cost.
# `--keep-going`, because without it the first crate that fails ends the build and the crates after
# it report nothing: one failing crate would hide the next one's errors (ADR 1938).
# The walk's data bound is the step's own, not the corpus walks' 12 GiB: rustdoc rewrites the
# workspace's shared search index for every crate (trap 280, ADR 2466), and the address space it
# asks for passed 15 GiB beside a resident peak under 8 — `RLIMIT_DATA` counts the first, and the
# tree ceiling of 12 GiB resident, which stays, bounds the second. DOCS_DATA_GIB is about half again over
# the address-space peak sampled from the rustdoc processes' `VmData` through a whole run.
DOCS_DATA_GIB=24
section_docs() {
    run "rustdoc with warnings denied, over the whole workspace (ADRs 1938, 2190, 2466)" \
        '^(error|warning)|Generated|Finished|^bounded: (exit|STOPPED|KILLED)' \
        walk large --data "$DOCS_DATA_GIB" -- env RUSTDOCFLAGS="-D warnings" cargo doc -j 2 --keep-going --no-deps \
        --document-private-items --workspace
}

section_tests() {
    run "tests" 'Summary|tests run|test result' walk large -- cargo nextest run --workspace
    # Only the crate that has one; two dozen "0 passed" lines are not a summary.
    run "doctests" 'test result: ok\. [1-9]' walk large -- cargo test --workspace --doc
}

section_corpus() {
    run "corpus (974 pdf.js documents, page one)" \
        '^[0-9]+ documents in|^  codes ' \
        walk small -- cargo test --profile gates -p pdf-model --test corpus -- --ignored --nocapture
}

section_golden() {
    run "our own output held by name — the raster golden over the tracked corpus, a change detector and not a verdict (ADR 1016)" \
        '^[0-9]+ tracked documents on disk|^held [0-9]+|^  (moved|unheld|left):|^[0-9]+ first pages drawn whole|^  (past|can leave)' \
        walk large -- cargo test --profile gates -p pdf-model --test raster_golden -- --ignored --nocapture
}

# Page one drawn while it is read (ADR 1855): over the tracked corpus, every first page that finishes
# from the parts the reader hands over is, byte for byte, the page drawn whole, and every page that
# is drawn whole instead says why. The filter keeps the one line that counts and the reasons' census.
section_ahead() {
    run "page one drawn while it is read, over the tracked corpus (ADR 1855)" \
        '^[0-9]+ documents: ' \
        walk small -- cargo test --profile gates -p pdf-model --test drawn_while_read -- --ignored --nocapture
}

# A page drawn ahead is finished in strips on the pool (ADR 1896): over the tracked corpus, every first
# page finished from its parts in strips is the page drawn whole at those cuts, and a page drawn whole
# instead says why. The filter keeps the one line that counts and the reasons' census.
section_ahead_strips() {
    run "page one drawn ahead in strips, over the tracked corpus (ADR 1896)" \
        '^[0-9]+ (first pages|documents)' \
        walk small -- cargo test --profile gates -p viewer-host --test drawn_ahead_in_strips -- --ignored --nocapture
}

# `pdfref-hayro` is the oracle's fourth reading (`Reference::Hayro`) and another package's binary, so
# the walk builds it beside the sandbox worker (trap 10's second program, ADR 0222). The filter keeps
# the census of which bound keeps the references apart on the dense-text groups, because those groups'
# notes cite its line rather than restating its figures (ADR 1802).
section_oracle() {
    run "oracle (poppler, mupdf, ghostscript)" \
        '^[0-9]+ pages in|^  (agrees|contradicted|ambiguous|our geometry|reference geometry|not comparable|no render) |undiagnosed|^  which bound keeps|^    AMBIGUOUS_(DENSE_)?TEXT_AT_[A-Z_]+: ' \
        walk clock --build '--profile gates -p hayro-compare --bin pdfref-hayro' -- \
        cargo test --profile gates -p pdf-model --test oracle -- --ignored --nocapture
}

# The oracle's held pages, from its own constants and without the walk: per verdict the count, the
# groups by size, and the candidates for the next page to take (ADRs 1483, 1512). The section above
# is the walk and its verdicts are the gate's; this is the standing fact a robustness round reads
# before it chooses a page, and it costs no corpus.
section_oracle_held() {
    run "the oracle's held pages, by verdict and group (its constants, not a run)" '.' \
        cargo run -q -p conformance --bin held
}

section_text() {
    # Three gates in one binary since ADR 0333: two about which characters a page reads back as,
    # and one about *where* its words are — whose verdict and judged set are ratcheted since ADR
    # 0424 and are therefore two lines worth keeping.
    run "text (pdftotext, PDFBox's frozen extraction, and where the words are)" \
        '^[0-9]+ documents in|^[0-9]+ of [0-9]+ documents judged|^verdict:' \
        walk clock -- cargo test --profile gates -p pdf-model --test text_extraction -- --ignored --nocapture
}

# ADR 0323's instrument 1, composed half: the loop from a press to a selection, which the line
# above cannot see — it judges where the text layer *says* the words are and this drags across
# poppler's boxes in device pixels. The filter keeps the three properties and the refusal classes.
section_selection() {
    run "the selection loop (a drag across poppler's word boxes)" \
        '^[0-9]+ documents in|^the (drag|readback|caret)|^[0-9]+ of [0-9]+ documents refused|^ +[0-9]+ +[a-z/]|^  [a-z]' \
        walk small -- cargo test --profile gates -p viewer-core --test selection_census -- --ignored --nocapture
}

# ADR 0323's third instrument, and the only one of the three with no reference to disagree with
# it: nobody else puts a comparable tree on AT-SPI. So it is a ratchet, and the filter keeps its
# counts and the *classes* of silence rather than the per-page witnesses, which the run prints
# under each class for whoever is reading it rather than watching it.
section_accessibility() {
    run "the accessibility tree (§14.7–§14.9, a ratchet: no reference to disagree with)" \
        '^[0-9]+ documents in|^(structure|pages that answer|elements reached|untagged pages)|^  [a-z§]' \
        walk small -- cargo test --profile gates -p viewer-core --test accessibility_census -- --ignored --nocapture
}

# The adapter crate is `render-raster` (`doc/questions/A05`: the rendering library is named for
# what it is, and `render-raster` is this tree's adapter for it). A package name `cargo` does not
# know is not a failing gate but one that does not run — `run` reports only that no line matched —
# so this line and `doc/todo/02` §2's are two statements of one command, and only this one is
# executed.
section_quorra() {
    run "raster against the CPU oracle" \
        '^[0-9]+ pages compared|^  (rasterisation|median page)' \
        walk clock -- cargo test --profile gates -p render-raster --test corpus -- --ignored --nocapture
}

section_fixed() {
    run "documents a round fixed outside the gates (doc/checks/fixed-documents.toml)" \
        '^fixed-documents:|no longer do what' \
        walk small -- cargo test --profile gates -p pdf-model --test fixed_documents -- --ignored --nocapture
}

section_transform() {
    run "the transform suite (RFC 0002 section 12's floor, and inventories held to the document)" \
        '^transform:' \
        walk clock -- env PDFVIEWER_TRANSFORM_CLOCKS=1 cargo test --profile gates -p quorra-transform --test gate -- --ignored --nocapture
}

# RFC 0002 section 9's walk for the writer: every corpus document the suite opens, a file
# attached, read back and removed, the input's bytes under every update. The filter keeps the
# counts and the census lists' headings; the per-document lines under each are for a reader.
section_writer() {
    run "the transform writer over the corpus (attach, read back, remove)" \
        '^transform-writer:' \
        walk small -- cargo test --profile gates -p pdf-transform --test writer_corpus -- --ignored --nocapture
    run "split over the corpus (RFC 0002 section 9's layers 2 and 3, first page)" \
        '^transform-split:' \
        walk small -- cargo test --profile gates -p pdf-transform --test split_corpus -- --ignored --nocapture
    run "merge over the corpus (RFC 0002 section 9's layers 2 and 3, plus each reconciliation)" \
        '^transform-merge:' \
        walk small -- cargo test --profile gates -p pdf-transform --test merge_corpus -- --ignored --nocapture
    run "pages over the corpus (a quarter turn and a page out, RFC 0002 section 9's layers 2 and 3)" \
        '^transform-pages:' \
        walk small -- cargo test --profile gates -p pdf-transform --test pages_corpus -- --ignored --nocapture
    run "optimize over the corpus (RFC 0002 section 9's layers 2 and 3, and its idempotence gate)" \
        '^transform-optimize:' \
        walk small -- cargo test --profile gates -p pdf-transform --test optimize_corpus -- --ignored --nocapture
    run "repair over the corpus (damaged files saved whole, and whole ones damaged here; ADR 11220)" \
        '^repair' \
        walk small -- cargo test --profile gates -p pdf-transform --test repair_corpus -- --ignored --nocapture
    # RFC 0002 section 9's fourth layer, and the only gate here that asks somebody else: the five
    # writers' output read by poppler, mupdf and qpdf, each foreign reading compared with that
    # same reader's reading of the source. It prints a skip line under its own prefix where the
    # readers are not installed, so this line stays green on a machine without them.
    run "the five writers' output read by poppler, mupdf and qpdf (RFC 0002 section 9's foreign readback)" \
        '^transform-foreign:' \
        walk clock -- cargo test --profile gates -p pdf-transform --test foreign_corpus -- --ignored --nocapture
    # doc/todo/81's corpus gate: every operation over the PDF/UA samples `tools/places.sh` names
    # either keeps the claim, read as met by `pdfua::check` and by veraPDF, or drops it and names
    # the loss (ADR 4581). It prints a skip line under its own prefix where the samples or veraPDF
    # are absent; the per-input disagreements under its count line are for a reader. It is a large
    # walk, not a long one: the second lane's 6 GiB ceiling killed it at a 6.74 GiB peak.
    run "every operation over the PDF/UA samples keeps the claim or names the loss (doc/todo/81)" \
        '^pdf-ua-corpus:' \
        walk large --build '--profile gates -p pdf-sandbox --bins' -- cargo test --profile gates -p pdf-transform --test pdf_ua_claim -- --ignored --nocapture
    run "every archive conversion of the PDF/UA samples keeps the claim or names the loss (doc/todo/81)" \
        '^pdf-ua-corpus:' \
        walk large --build '--profile gates -p pdf-sandbox --bins' -- cargo test --profile gates -p pdf-archive-convert --test pdf_ua_claim -- --ignored --nocapture
}

# `CLAUDE.md` principle 2's four numbers, plus the fifth it makes a gate of its own — and the
# three figures on the launch path that have no clock in them at all.
#
# **`--release` rather than `--profile gates`, and this is the only section that says so.** The
# two profiles differ by 4.06% to 12.30% on `Document::open` (`Cargo.toml`'s own table, ADR
# 0666), which is wider than the bands this gate holds; a launch figure is a claim about the
# program a person runs, so it is taken under the profile that produces one. The worker beside it
# has to be the release build for the same reason and for trap 10's.
#
# The filter keeps every `launch-path:` line, which is the whole report: it is four documents deep
# and a reader wants the table rather than a total. `NOT JUDGED` is one of those lines — see ADR
# 0884 for why a wall-clock gate on this machine says that rather than failing — and so is each
# figure outside its band, by name, with the summary naming them again (ADR 1851). Every other
# reason the gate fails is a `launch-path: FAILED` line and a count in the summary (ADR 4730), and the
# filter keeps a panic's `panicked at` line as well, so that a failure the test did not foresee names
# its place: four runs exited 101 printing a table in which every figure held its band.
#
# **This is the counted half, the one a round and a merge run**: with no `PDFVIEWER_LAUNCH_CLOCKS`
# in the environment the clock figures are not taken (`doc/questions/A29`). `tools/daily-clocks.sh`
# runs the same command with the variable set once a day, on `main` on a drained machine, so the
# clocks are judged where nothing else is running (ADR 9366).
section_launch() {
    # The script stage's worker, trap 10's shape once more (ADR 1620), the example that counts
    # its first run (ADR 3934), and the one that counts the launch's live heap (ADR 4533).
    run "the launch path (principle 2's four numbers, doc/checks/launch-path.toml)" \
        '^launch-path:| panicked at ' \
        walk clock --build '--release -p pdf-script-worker --features engine --bins --example script_first_run' \
        --build '--release -p viewer-ui --example launch_heap' -- \
        cargo test --release -p viewer-ui --test launch_path -- --ignored --nocapture
}

# What the confined boundary costs a window, counted, with no clock in it: round trips, bytes and
# instructions of an open, a turn, a move of the pointer, a letter, a step of a search and a save
# (ADRs 10426 to 10429). The build makes the worker asked and the program that counts it.
section_confined_path() {
    run "what the confined worker costs a window (doc/checks/confined-path.toml)" \
        '^confined path:| panicked at ' \
        walk large --build '--release -p viewer-confined --bins --example confined_count' -- \
        cargo test --release -p viewer-ui --test confined_path -- --ignored --nocapture
}

# The toolkit windows' launch on both lanes, banded in doc/checks/toolkit-launch.toml by the harness
# the two crates share (ADR 2125); `tools/daily-clocks.sh` judges both once a day, and `quorra`'s window
# beside them (ADR 9782). On a machine over the load ceiling each prints its figures and fails as NOT
# JUDGED. The harness starts its own X server.
section_toolkit_launch() {
    run "the Qt window's launch (both lanes, doc/checks/toolkit-launch.toml)" \
        '^toolkit launch' \
        walk clock -- \
        cargo test --release -p viewer-qt --test launch_path -- --ignored --nocapture
    run "the GTK window's launch (both lanes, doc/checks/toolkit-launch.toml)" \
        '^toolkit launch' \
        walk clock -- \
        cargo test --release -p viewer-gtk --test launch_path -- --ignored --nocapture
    run "quorra's own window stages (doc/checks/window-stages.toml, ADR 6238)" \
        '^window stages' \
        walk clock -- \
        cargo test --release -p viewer-ui --test window_stages -- --ignored --nocapture
}

# Principle 2's fifth number, which is the one a person feels after the launch: what a *frame*
# costs, stage by stage, against the 8.333 ms `doc/todo/36` asks for. `section_launch` above times
# a page turn end to end; this says where the time inside one goes — interpretation, this crate's
# scene walk, raster's encode, the transfer, the device's own passes — for a text page, a page of
# vector artwork and a page that is one photograph, at 1x and at 2x.
#
# **It needs the graphics device and it takes about a minute**, which is why it is not in `quick`:
# every row is the minimum of three rounds on a device of its own. On a machine with no adapter it
# fails loudly rather than skipping, exactly as the corpus comparison beside it does.
section_frame() {
    run "what a frame costs, stage by stage (doc/todo/36's budget)" \
        '^frame budget|minima of|^the budget is|page [0-9]+ —|^  (turn|warm|seventh|step) |of one refresh' \
        walk clock -- cargo run --release -q -p render-raster --example frame_budget
}

# The same rows held to bands: every `turn` and `step` figure of `doc/performance.md` section 3e
# against `doc/checks/turn-path.toml`, out of either end, in `release` because the bands are a
# claim about that profile (ADR 1513). A few minutes on the graphics device, so not in `quick`.
# The filter keeps the gate's own line for each figure outside its band: the panic lists them too,
# but `failure_reasons` keeps three message lines under a panic (ADR 4749), so a fourth miss was
# counted in "N outside" and printed nowhere (ADR 5373). A row a round is watching is named in
# `TURN_WATCH`, space-separated, each name the start of a document's file name (`22060`), and every
# figure line of it is kept, inside its band as well as out: a quiet walk's in-band reading of a row
# that missed before is the evidence a record cites, and the misses-only filter dropped it (ADR 5454).
# A figure under its band is a `BELOW` line and holds nothing (ADR 7397); it is kept so a record can cite it.
# **Without `PDFVIEWER_TURN_CLOCKS` the walk takes no clock** and holds each row's two counts, its
# commands and the instructions its interpretation executes (ADRs 9366, 9609); a round measuring a
# turn it changed exports the variable before this section, and the walk's children inherit it.
section_turn() {
    local filter='^turn path:|figures banded|witnesses counted|: OUTSIDE$|: BELOW \(holds nothing' watched
    for watched in ${TURN_WATCH-}; do
        filter="$filter|^  $(printf '%s' "$watched" | sed 's/[][\.*^$+?(){}|/]/\\&/g')[^ ]* p[0-9]+ .*: inside$"
    done
    run "the turn path (doc/performance.md 3e's rows, doc/checks/turn-path.toml)" \
        "$filter" \
        walk clock -- cargo test --release -p render-raster --test turn_path -- --ignored --nocapture
    turn_provenance
}

# Beside each of `doc/performance.md` 3e's rows, the ADR that last took its figure — because a
# comparison figure older than a few rounds is re-taken before it decides anything (trap 105), and
# a band held against an old figure is the place that goes unnoticed. The table is read, never
# judged: a column whose header names an ADR or a sitting is printed per row; with no such column,
# the one sentence the section opens its figures with is printed instead, and the absence is said.
# Only the section's first table is read: it is the one `turn_path` bands.
turn_provenance() {
    heading "where each 3e row's figure was taken (trap 105)" "doc/performance.md 3e"
    awk '
        /^### 3e\./ { inside = 1; next }
        inside && /^### / { inside = 0 }
        !inside { next }
        /^\*\*The figures, re-taken on/ && sitting == "" { sitting = $0; collecting = 1; next }
        collecting && /^$/ { collecting = 0 }
        collecting && sitting !~ /ADR [0-9]+/ { sitting = sitting " " $0 }
        rows && !/^\| / { inside = 0; next }
        /^\| page \|/ {
            for (i = 2; i < NF; i++) if ($i ~ /ADR|taken|sitting/) column = i
            next
        }
        /^\|---/ { next }
        /^\| / {
            split($0, cell, "|")
            if (cell[2] ~ /[^ ]/) page = cell[2]
            gsub(/^ +| +$/, "", page); kind = cell[3]; gsub(/^ +| +$/, "", kind)
            rows++
            label[rows] = sprintf("  %-6s %s", kind, page)
            if (column) { taken[rows] = cell[column] }
        }
        END {
            if (rows == 0) { print "  no table found under 3e"; exit 1 }
            if (column) {
                for (r = 1; r <= rows; r++) printf "%s — %s\n", label[r], taken[r]
                exit 0
            }
            adr = "no ADR named"
            if (match(sitting, /ADR [0-9]+/)) adr = substr(sitting, RSTART, RLENGTH)
            date = sitting; sub(/.*re-taken on /, "", date); sub(/\*\*.*/, "", date)
            printf "  the table states no ADR per row: its %d rows share one sitting, %s (%s);\n", rows, date, adr
            print  "  a row re-taken since is named in the prose under the table and not in it"
            for (r = 1; r <= rows; r++) printf "%s — %s, %s (table-wide)\n", label[r], adr, date
        }
    ' doc/performance.md || status=1
}

# The window path on one heavy document, timed end to end in all four windows (ADR 1815): step 80 of
# `tools/drive-windows.sh` under Xvfb — launch to window, the window's own first-frame stamp, each
# process's peak memory, what the page crossed the confined boundary as, and the longest a key
# waited while the page loaded — and then what ADR 0607's rule says the page would cross as, in
# bytes. `HEAVY_FILE` names the document, by default the owner's drawing that asked for this
# section; a file that is not there is the step's `not offered`, said rather than skipped.
#
# **A clock walk, at the caller's priority.** The figures are times, so the walk holds both lanes,
# and it runs at nice 0 rather than the wrapper's 19, because a window timed behind every build on
# the machine measures the builds (trap 122). `HEAVY_BIN` names binaries built elsewhere — an export
# of another commit, for a before and after — which are measured as they are; otherwise this tree's
# four windows and their workers are built inside the hold (trap 109). The second line's example
# is always this tree's, so under `HEAVY_BIN` it is said and not run.
#
# **The second line is a byte count, so it is a small walk** — the owner's page peaks near half of
# the lane's 6 GiB — **and a bound in one direction.** It prices the page at scale 1, a raster larger
# than a default window asks for, and a display list is the same size at every scale: a list larger
# than that raster is larger than the window's, so the page crosses as pixels; a list smaller than
# it decides nothing, and the confined window's own `crossed-as` line above is then the answer.
section_heavy() {
    local out file=${HEAVY_FILE:-/tmp/demo_heavy_engineering_A1.pdf} builds=() bins=()
    out=$(mktemp -d)
    if [ -n "${HEAVY_BIN:-}" ]; then
        bins=(--bin "$HEAVY_BIN")
    else
        builds=(--build '--release -p viewer-ui --bin quorra --bin quorra-confined -p viewer-gtk --bin quorra-gtk -p viewer-qt --bin quorra-qt -p viewer-confined --bin pdf-view-worker'
            --build '--release -p pdf-sandbox --bins')
    fi
    run "a heavy document through the four windows (tools/drive-windows.sh step 80, ADR 1815)" \
        '^heavy	|^80-heavy-open	|^drive-windows: ' \
        walk clock --nice 0 "${builds[@]}" -- env HEAVY_FILE="$file" \
        tools/drive-windows.sh --out "$out" --step heavy_open --display "${HEAVY_DISPLAY:-:95}" "${bins[@]}"
    # The temporary directory is kept: its photographs are the only witness that the page drawn was
    # the page (trap 1), and the drive's last line names it.
    if [ -n "${HEAVY_BIN:-}" ]; then
        heading "what the page would cross as (ADR 0607's rule)" "not run: HEAVY_BIN names binaries this tree's example is not"
        return 0
    fi
    run "what the page would cross as, at scale 1 (ADR 0607's rule; a list is the same size at every scale)" \
        '^[^#]|^# [0-9]+ page' \
        walk small -- cargo run --release -q -p viewer-confined --example list_over_the_wire -- "$file"
}

# RFC 0003 section 5.2's six write verbs and section 4's whole layout, over every corpus document
# the core opens. `pdf-vfs-worker` is this package's own binary, so the test's build builds it
# (trap 10 is about another package's). There is no third line here: `awkward_classes` is the read
# walk's population (ADR 0878), and the walk of the *other* confined program that carries the name
# is `section_confined` below, a `doc/todo/02` §2 line (ADR 1015).
section_vfs() {
    run "the six write verbs over the corpus, through the core (RFC 0003 section 5.2)" \
        '^vfs-write:' \
        walk small -- cargo test --profile gates -p pdf-vfs --test write_corpus -- --ignored --nocapture
    run "the whole layout listed, stat'd and read over the corpus (RFC 0003 section 4)" \
        '^vfs-read:' \
        walk small -- cargo test --profile gates -p pdf-vfs --test read_corpus -- --ignored --nocapture
}

# The other confined program — `pdf-view-worker`, the process a person reads pages in — over a
# document of each awkward class from every corpus on the disk (ADR 0879), and a `doc/todo/02` §2
# line (ADR 1015). What fails it is a death, and the filter
# keeps the per-root and per-class counts and the `killed:` line; the reasons listed under them
# are for a reader. `pdf-view-worker` is this crate's own binary, which the test's build builds.
section_confined() {
    run "the confined viewer over every awkward class on the disk (what fails it is a death)" \
        '^view-awkward:   [a-z]|^view-awkward: killed|^bounded:' \
        walk small -- cargo test --profile gates -p viewer-confined --test awkward_classes -- --ignored --nocapture
    # The third confined program, the transform suite's worker (ADR 2140): its greeting says what
    # the kernel granted, and every verb's run through it is held to the in-process route's files,
    # report and status, byte for byte. Small, and no corpus walk: the fixtures are committed ones
    # and four corpus documents where the corpus is checked out.
    run "the transform suite's worker: confined, and every verb's bytes the in-process route's" \
        '^transform-worker: confined|^test result' \
        walk small -- cargo test --profile gates -p quorra-transform --test confined -- --nocapture --test-threads 1
}

# The mitigation catalogue's own gap, which `doc/todo/66` names as an instrument gap rather than
# leaving as a number in prose. The item's done condition has two halves — no site left saying its
# catalogued remedy is not built, and no shipped profile left producing a `does not carry out yet`
# note — and `--remedy-sites` now prints a total for each of them, so this section filters two
# sentences the program wrote rather than counting its lines. The header's rule is kept exactly:
# nothing here adds anything up.
#
# **The profile half needs no corpus, and that is the finding rather than a shortcut.** The note it
# counts comes from `Configuration::unbuilt`, which reads the answers a profile gives and asks
# which of them have code behind them; both are properties of the profile and the target, so a
# conversion prints the same notes whatever document it is handed. Walking a corpus for them would
# have counted the corpus. The corpus half of `doc/todo/66` is `section_archive` below, which keeps
# the walk's per-target conversion counts — a different question, and that one does need the walk.
#
# **The census is the section's second half, so that a brief's premise is one command** (ADR 1983).
# The listing says which sites have no remedy and needs no document; `examples/archive_unbuilt`
# says, over the corpora `doc/todo/72` names, how many documents fail each of them per target, with
# its kind, and that ranking is what an archive slot is chosen from. It is a walk of thirteen to
# twenty-eight minutes and about a gibibyte, declared long because it runs past ADR 1869's 600 s
# (ADR 3826), so the section is not in `quick`; `section_archive` calls it so that a run of that
# section alone prints the whole item.
section_remedies() {
    heading "the mitigation catalogue's gap, per PDF/A target" \
        "quorra-transform archive --remedy-sites --to <target> [--config <profile>]"
    # The targets come from the program rather than from a list here, so that a target added to
    # `pdf_archive::Target::ALL` is counted without this script being edited: `--to ""` is refused
    # with a sentence naming every one of them.
    local target listing code trailer targets profile answered name absent
    targets=$(cargo run -q -p quorra-transform --bin quorra-transform -- \
        archive --remedy-sites --to '' 2>&1 |
        sed -n 's/^error: --to .*: the targets are //p' | tr -d ',')
    if [ -z "$targets" ]; then
        printf '  \xe2\x9c\x97 --remedy-sites names no targets; the sentence it is read from has moved\n'
        status=1
        return 0
    fi
    for target in $targets; do
        listing=$(cargo run -q -p quorra-transform --bin quorra-transform -- \
            archive --remedy-sites --to "$target" 2>&1)
        code=$?
        if [ $code -ne 0 ]; then
            printf '  \xe2\x9c\x97 --remedy-sites --to %s exited %s\n' "$target" "$code"
            printf '%s\n' "$listing" | tail -5
            status=$code
            continue
        fi
        trailer=$(printf '%s\n' "$listing" |
            sed -n 's/^\([0-9]* of [0-9]*\) sites not built yet\..*/\1/p')
        if [ -z "$trailer" ]; then
            printf '  \xe2\x9c\x97 --remedy-sites --to %s printed no total; its trailer has moved\n' "$target"
            status=1
            continue
        fi
        printf '  %-3s %s sites with the catalogued remedy not built yet\n' "$target" "$trailer"
    done
    # The profiles come from the directory rather than from a list here, for the same reason the
    # targets come from the program: a profile added to `doc/profiles/` is asked about without this
    # script being edited. A profile a target refuses to read is data, not a broken instrument —
    # the remedy words a target admits are its own — so it is printed and does not fail the run.
    heading "what a shipped profile answers that this version does not carry out" \
        "quorra-transform archive --remedy-sites --to <target> --config doc/profiles/<profile>.toml"
    for profile in doc/profiles/*.toml; do
        name=$(basename "$profile" .toml)
        for target in $targets; do
            listing=$(cargo run -q -p quorra-transform --bin quorra-transform -- \
                archive --remedy-sites --to "$target" --config "$profile" 2>&1)
            answered=$(printf '%s\n' "$listing" |
                sed -n 's/^\([0-9]* of [0-9]*\) sites answered with a remedy not carried out yet.*/\1/p')
            if [ -z "$answered" ]; then
                printf '  %-22s %-3s refused: %s\n' "$name" "$target" \
                    "$(printf '%s\n' "$listing" | sed -n 's/^error: //p' | head -1)"
                continue
            fi
            # **ADR 1199's wrinkle, made visible.** A site whose answer is conditional on data the
            # caller supplies can drop off the target's own listing while a profile still answers
            # it with a remedy this version does not carry out — so the two halves of this section
            # can disagree, and the disagreement is exactly what the catalogue's gap is made of.
            # Counted in one pass over the same output, because the `--config` run prints the
            # listing above the answers; a non-zero count is a finding to read, not a broken
            # instrument, and `--remedy-sites --to <target> --config <profile>` names each.
            absent=$(printf '%s\n' "$listing" | awk '
                /^  [a-z][a-z0-9\/-]* \(/ { listed[$1] = 1; next }
                /^  "/ {
                    site = $0
                    sub(/^  "/, "", site)
                    sub(/".*/, "", site)
                    if (!(site in listed)) { missing++ }
                }
                END { print missing + 0 }')
            printf '  %-22s %-3s %s answers not carried out yet, %s at a site the listing does not name\n' \
                "$name" "$target" "$answered" "$absent"
        done
    done
    # The filter keeps the opened count, each target's heading and every site a document fails; a
    # site no document reaches is still owed, and the first half above counts it.
    run "the census: the documents failing each unbuilt site, per target, ranked (doc/todo/72)" \
        '^[0-9]+ of [0-9]+ documents opened|^PDF/A-[0-9a-z]+: [0-9]+ unbuilt site|^ +[1-9][0-9]* +' \
        walk long -- cargo run --release -q -p pdf-archive-convert --example archive_unbuilt -- doc/pdf.js/test/pdfs doc/corpora
}

# ISO 19005's two readings, clause by clause: the validator against every witness the veraPDF
# corpus holds, per target (`crates/pdf-archive/tests/corpus.rs`), and the converter over the same
# corpus held to that validator run twice (`crates/pdf-archive-convert/tests/archive_corpus.rs`). The
# first filter keeps each target's heading, the column names and its `all` row — `over` is the
# column that matters, and every one of it is a question for doc/pdfa/ before it is a bug; the
# per-clause rows under each heading are for a reader. The second keeps the converter's own
# summary line per target and what a user who answers nothing gets. Both say so, loudly, without
# `doc/veraPDF-corpus`, and the filters keep that line too (ADR 1015). The converter's walk keeps
# every output the census of real producers' files writes, and `tools/verapdf-census.py` puts each
# through veraPDF at the flavour it was written for: its two lines count the outputs this tree wrote
# as conforming and veraPDF does not, and the rules it fails them on (ADR 2652). The outputs are
# about two gigabytes, in a `mktemp` directory removed when the section ends; where `/tmp` is memory,
# `TMPDIR` names a disk.
# The converter's walk and the cross-check run past ADR 1869's 600 s, so they declare long (ADR 3826).
section_archive() {
    section_remedies
    run "the validator against the veraPDF corpus (ISO 19005, clause by clause per target)" \
        '^== PDF_A|^  clause |^  all |not here|^bounded:' \
        walk small -- cargo test --profile gates -p pdf-archive --test corpus -- --ignored --nocapture
    local outputs
    outputs=$(mktemp -d) || return 1
    run "the converter over the veraPDF corpus (conforms in, conforms out, no glyph moves)" \
        '^(archive |profile |pdf.js profile |corpora profile |    )|not here|^bounded:' \
        walk long --build '--profile gates -p pdf-sandbox --bins' -- env QUORRA_CENSUS_OUTPUTS="$outputs" \
        cargo test --profile gates -p pdf-archive-convert --test archive_corpus -- --ignored --nocapture
    run "veraPDF over every output the census of real producers' files wrote as conforming (ADR 2652)" \
        '^veraPDF census: |^disagreements: |^bounded:' \
        walk long -- env PYTHONDONTWRITEBYTECODE=1 python3 -I -B tools/verapdf-census.py "$outputs"
    rm -rf "$outputs"
    run "the converter over real files with the machine's face, a face held in the tree (ADR 10103)" \
        '^held face |^    |not here|^bounded:' \
        walk long --build '--profile gates -p pdf-sandbox --bins' -- \
        cargo test --profile gates -p pdf-archive-convert --test archive_held_face_corpus -- --ignored --nocapture
    run "the survey's resource selections held to the interpreter's (A61, ADR 1055)" \
        '^cross-check: |not here|^bounded:' \
        walk long -- cargo test --profile gates -p pdf-archive --test cross_check -- --ignored --nocapture
}

section_dates() {
    run "dates (§7.9.4)" '^[0-9]+ date strings' \
        walk small -- cargo test --profile gates -p pdf-model --test dates -- --ignored --nocapture
}

# RFC 0008 section 6.7's two columns over the census population. Tier 0's form: every field script
# at a Table 199 site committed once, each displayed value held by name (ADR 1579). Tier 1's: every
# script Tier 0 does not run, run in its document's realm with the `engine` feature, its endings
# counted and held to the column's own ceilings, which the `held:` line prints (ADR 1625). Two
# corpus walks, behind the lock, each over an hour and so declared long: a small walk is one that ends
# within ADR 1869's 600 s, and one that does not keeps a waiting clock run off the second lane (ADR 3826).
section_scripts() {
    run "field scripts, Tier 0 (RFC 0008)" '^[0-9]+ (PDF\(s\) walked|held)' \
        walk long -- cargo test --profile gates -p pdf-model --test script_corpus -- --ignored --nocapture
    run "field scripts, Tier 1 in the engine (RFC 0008 section 6.7, ADR 1625)" \
        '^[0-9]+ PDF\(s\) walked|^held: |^ratchet: |^budgets exceeded|^bounded:' \
        walk long --data 8 -- \
        cargo test --profile gates -p pdf-script --features engine --test script_corpus -- --ignored --nocapture
}

section_xmp() {
    run "XMP (§14.3.2)" "^[0-9]+ documents carry" \
        walk small -- cargo test --profile gates -p pdf-model --test xmp -- --ignored --nocapture
}

# §7.5.6's incremental update over the corpus, read back by this tree and by poppler and mupdf
# (ADR 0334); its counts ratchet since ADR 1011. A save written as a whole
# copy has every page compared with the page before the save (ADR 10241).
section_save() {
    run "save round-trip (§7.5.6)" \
        '^[0-9]+ documents in|^Restrict\((On|Off)\)|^  (prefix failed|readback failed|reference disagreed|reference would not answer|panicked)|ratchet' \
        walk small -- cargo test --profile gates -p pdf-model --test save_round_trip -- --ignored --nocapture
}

# §12.6.3's page-scoped triggers counted over the corpus and held in both directions, and
# §12.6.4's embedded go-to opened inside the document that carries it. An object-graph walk
# that costs a second, `#[ignore]`d only for the submodule it needs (ADR 1015).
section_actions() {
    run "actions (§12.6.3's triggers over the corpus, held both ways; §12.6.4's embedded go-to)" \
        '^/[A-Z]+: [0-9]+ in|skipping|^bounded:' \
        walk small -- cargo test --profile gates -p pdf-model --test actions -- --ignored --nocapture
}

# ADR 0809's argument, run: every corpus document opened from disk and from memory and every
# object the cross-reference table names compared. Two seconds, and it fails on one object.
section_on_disk() {
    run "on disk against in memory (ADR 0809: every corpus object read both ways)" \
        'documents agree on|nothing walked|^bounded:' \
        walk small -- cargo test --profile gates -p pdf-syntax --test on_disk -- --ignored --nocapture
}

section_jpeg2000() {
    run "JPEG 2000 against ISO/IEC 15444-5's reference software" \
        '^[0-9]+ (codestreams|differing|not comparable)' \
        walk large -- cargo test --profile gates -p pdf-model --test jpeg2000 -- --nocapture
}

# Annex O's parameters. `Parameter::unhonoured` is the program's own answer rather than a count in
# a document: the variants that reach `return None` are carried out, and each arm after it names a
# parameter and the reason it is only reported (ADR 0281).
section_annex_o() {
    local source=crates/pdf-model/src/fragment.rs
    heading "Annex O's fragment parameters" \
        "sed -n '/pub fn unhonoured/,/^    }\$/p' $source"
    local body
    body=$(sed -n '/pub fn unhonoured/,/^    }$/p' "$source")
    printf 'carried out: %s\n' \
        "$(printf '%s\n' "$body" | sed -n '1,/return None/p' | grep -oE 'Self::[A-Za-z]+' | sed 's/Self:://' | paste -sd' ')"
    local reported
    reported=$(printf '%s\n' "$body" | sed -n '/return None/,$p' | tail -n +2 | grep -oE 'Self::[A-Za-z]+' | sed 's/Self:://' | paste -sd' ')
    printf 'reported:    %s\n' "${reported:-none}"
    # A heading with nothing under it reads as an instrument that found nothing to say rather
    # than as a program with nothing left to report, so the empty case says which it is.
    if [ -z "$reported" ]; then
        printf '\nevery parameter Annex O names is carried out; nothing is only reported\n'
    else
        printf '\nwhy each of the reported ones is reported — the arms, verbatim:\n'
        printf '%s\n' "$body" | sed -n '/return None/,$p' | tail -n +2 | head -n -2 | sed 's/^        //'
    fi
}

# The other populations a document used to state. Each is a `find` or a `ls`, which is the
# whole point: the answer is on the disk rather than in a sentence about the disk.
section_governing() {
    heading "quotations of CLAUDE.md, against CLAUDE.md" \
        "tools/governing-quotations.py"
    # The other half of `--bin quotations`. That one reads a quotation against `doc/md/` and
    # reports the ones that match a specification and then diverge, so a quotation of this
    # project's *own* governing document matches nothing and is invisible to it, so a ledger row
    # quoting a retired sentence of CLAUDE.md is invisible too (ADR 0989). It reports rather than
    # fails: attribution is a proximity rule, so
    # part of what it prints is correct prose saying what CLAUDE.md *used* to state.
    PYTHONDONTWRITEBYTECODE=1 python3 tools/governing-quotations.py || status=1
}

# The last twelve rounds' records, beside the budget `doc/todo/02` section 8 states, and every
# record since the gates were first listed that does not state them (ADR 1499).
#
# A budget nothing counts is exceeded unnoticed, so the figure lives in the check rather than here:
# there is one copy of it and it is the one that fails. One test thread, so the two lists print
# apart rather than interleaved.
section_records() {
    run "records (the last twelve against doc/todo/02 section 8's budget, and whose gates are unstated)" \
        'against a budget of|do not state their gates|^  1[0-9]{3} |records, [0-9]+ of them counted' \
        cargo test -q -p conformance --test records -- --nocapture --test-threads=1
}

# Every fuzz target, what this disk holds for it, and what its runs left behind. `fuzz/corpus` and
# `fuzz/artifacts` are gitignored, so both are facts about the disk: a target with no seeds fuzzes
# nothing it exists for (ADR 0742), and a file in `fuzz/artifacts/<target>/` is an input libFuzzer
# stopped on — `crash-` a panic, `timeout-` past `-timeout`, `oom-` past `-rss_limit_mb`, `slow-unit-`
# a warning only — which principle 3 makes a regression test once it is read, and which the
# campaign recipe in `doc/verify.md` writes to a scratch prefix instead (ADR 1423). `newest` is the
# date of the latest artefact, so a count left from an old run reads as old.
#
# Beside the seed count, the corpus's size and its newest seed's date, so that a corpus
# grown past what a campaign can read, or one no seeder has touched since its target grew, is
# legible here rather than discovered by a campaign that rediscovers it. Both come out of the one
# `find` pass that counts the seeds, the size in the bytes the seeds hold rather than the blocks the
# disk spends on them. Neither says the corpus is *stale* — a date says when a seed
# last arrived, not what the target now reaches; that is `fuzz/seeds.sh check`'s question, a census
# over the corpora and therefore `fuzz-stale`'s section rather than this one's.
section_fuzz() {
    heading "fuzz targets: seeds, their size and newest date, doc/verify.md line, and artefacts on this disk" \
        "fuzz/Cargo.toml [[bin]]s; find fuzz/corpus/<t> fuzz/artifacts/<t>"
    local targets t seeds bytes seeded line kind counts newest
    targets=$(awk '/^\[\[bin\]\]/ { want = 1; next }
                   want && /^name *= *"/ { gsub(/^name *= *"|"$/, ""); print; want = 0 }' fuzz/Cargo.toml)
    printf '%-14s %7s %9s %-10s %-6s %6s %8s %4s %6s  %s\n' \
        target seeds size seeded line crash timeout oom slow newest
    for t in $targets; do
        # One pass: the count, the bytes, and the newest modification time, which `-L` follows
        # because the worktree's corpus is a symbolic link into the main checkout.
        read -r seeds bytes seeded < <(find -L "fuzz/corpus/$t" -maxdepth 1 -type f -printf '%s %T@\n' \
            2>/dev/null | awk '{ n++; b += $1; if ($2 > m) m = $2 }
                               END { printf "%d %d %d\n", n, b, m }')
        if [ "$seeds" -gt 0 ]; then
            seeded=$(date -d "@$seeded" +%Y-%m-%d)
        else
            seeded=-
        fi
        line=no
        grep -qE "cargo \+nightly fuzz run +${t}( |\$)" doc/verify.md && line=yes
        counts=
        for kind in crash timeout oom slow-unit; do
            counts="$counts $(find "fuzz/artifacts/$t" -maxdepth 1 -name "$kind-*" 2>/dev/null | wc -l)"
        done
        newest=$(find "fuzz/artifacts/$t" -maxdepth 1 -type f -printf '%TY-%Tm-%Td\n' 2>/dev/null \
            | sort | tail -1)
        # shellcheck disable=SC2086
        printf '%-14s %7s %9s %-10s %-6s %6s %8s %4s %6s  %s\n' "$t" "$seeds" \
            "$(human_bytes "$bytes")" "$seeded" "$line" $counts "${newest:--}"
    done
    printf 'whether a corpus is stale is a coverage question: tools/state.sh fuzz-stale, behind the lock\n'
}

# A byte count as a reader takes it in, in binary units, one decimal.
human_bytes() {
    awk -v b="$1" 'BEGIN { split("B KiB MiB GiB TiB", unit, " "); i = 1
                           while (b >= 1024 && i < 5) { b /= 1024; i++ }
                           printf (i == 1 ? "%d %s" : "%.1f %s"), b, unit[i] }'
}

# Whether each target's corpus on disk is stale: `fuzz/seeds.sh check`'s answer, which seeds every
# target afresh into a scratch directory and compares libFuzzer's `INITED cov` over the disk corpus
# with the fresh seeds' (trap 107, ADR 1559). A census over the corpora, so it is in `all` and not
# in `quick`; it writes nothing under `fuzz/corpus`. It takes the lock as the header of
# `fuzz/seeds.sh` says a census does: every target a `long` walk on the second lane, which the
# census holds for as long as its population takes (ADR 1756), but `jbig2` and `jpx`, whose census
# peaked within half a gibibyte of that lane's kill and is a `large` walk on the first (ADR 1710).
section_fuzz_stale() {
    local targets lane2=
    heading "fuzz corpora: stale by coverage, fresh seeds against the disk (a census)" \
        "fuzz/seeds.sh check"
    if [ -x fuzz/seeds.sh ] && grep -q '"${1:-}" = check' fuzz/seeds.sh; then
        targets=$(awk '/^\[\[bin\]\]/ { want = 1; next }
                       want && /^name *= *"/ { gsub(/^name *= *"|"$/, ""); print; want = 0 }' fuzz/Cargo.toml)
        for target in $targets; do
            case $target in jbig2|jpx) ;; *) lane2="${lane2:+$lane2 }$target" ;; esac
        done
        # shellcheck disable=SC2086 # the targets are separate words by design
        walk long -- fuzz/seeds.sh check $lane2 || printf 'fuzz/seeds.sh check exited %s\n' "$?"
        walk large -- fuzz/seeds.sh check jbig2 jpx || printf 'fuzz/seeds.sh check jbig2 jpx exited %s\n' "$?"
    else
        printf 'fuzz/seeds.sh has no check mode in this tree\n'
    fi
}

# Which gate is dear: each gate's last run out of the merge's own log, dearest first, and the
# total the log's last line states. The log is the orchestrator's — `tools/batch.sh gates` writes
# it and nothing else does — so this section reads it and never writes it, and prints nothing of
# its own beyond the order: `wall` is the gate's build and walk, `wait` its queue on the heavy-walk
# lock, and the total is `batch.sh`'s sum, not this script's. A line from before the clocks were
# recorded carries only the test's own "finished in", which leaves the build out and is said to.
# ADR 1476.
section_gates_cost() {
    local log=$BATCH_GATES_LOG
    heading "which gate is dear: the merge's last gate run, read-only" "$log"
    [ -r "$log" ] || { printf 'no gate log at %s — no merge has run `tools/batch.sh gates` on this machine\n' "$log"; return 0; }
    printf 'last run: %s\n' "$(date -r "$log" '+%Y-%m-%d %H:%M')"
    if grep -q ' wall=' "$log"; then
        grep -E '^[a-z0-9_-]+ +exit=' "$log" \
            | sed -E 's/^([^ ]+) +exit=([^ ]+) +wall=([0-9]+)s +wait=([0-9]+)s.*/\3\t\4\t\2\t\1/' \
            | sort -t$'\t' -k1,1nr \
            | awk -F'\t' '{ printf "  %-24s wall %6ss  wait %6ss  exit %s\n", $4, $1, $2, $3 }'
    else
        printf 'this log predates the per-gate clocks (ADR 1476): the test-only time each line printed,\n'
        printf 'which leaves out the build, dearest first\n'
        grep -E '^[a-z0-9_-]+ +exit=' "$log" \
            | sed -nE 's/^([^ ]+) +exit=([^ ]+) .*finished in ([0-9.]+)s.*/\3\t\2\t\1/p' \
            | sort -t$'\t' -k1,1gr \
            | awk -F'\t' '{ printf "  %-24s finished in %8ss  exit %s\n", $3, $1, $2 }'
    fi
    grep -E '^ALL GATES DONE' "$log" | tail -1
    # A gate `gates()` names that this log has no line for has no cost to rank yet — one added
    # since the merge last ran, such as `t2-raster_examples` (ADR 1575) — and is said rather than
    # left out, so the count above is read against the list it is a count of.
    local named unrun=
    named=$(gate_names)
    for name in $named; do
        grep -qE "^$name +exit=" "$log" || unrun="$unrun $name"
    done
    # A merge without `--clocks` leaves the windows' launches out by rule, and its log says so.
    grep -E '^NO CLOCK ROW JUDGED' "$log" | tail -1 || true
    for name in $unrun; do
        printf '  %-24s no line in this log\n' "$name"
    done
    printf '%s gate(s) in tools/batch.sh gates(), %s with no line in this log%s\n' \
        "$(printf '%s\n' "$named" | grep -c .)" "$(printf '%s' "$unrun" | wc -w)" "${unrun:+:$unrun}"
    # The summary as the log's first line is the run's own standard output written onto the log at
    # offset nought, over the first gate's line — `tools/batch.sh gates` now declines to print it
    # there, and an older log is read for what it is.
    if head -1 "$log" | grep -q '^ALL GATES DONE'; then
        printf "the log's first line is the summary: that run's standard output was the log itself, and it\n"
        printf "overwrote the first gate's line, so its gate ran and its clock is lost, not its verdict\n"
    fi
    lock_cost
}

# What the rounds paid for the heavy-walk lock: every line `tools/bounded.sh --lock` appended for
# the log's last batch — or the batch `LOCK_COST_BATCH` names, `batch-<first>-<last>`, since the next
# batch's first line makes it the last before anyone has read it — then each round's runs, queue and
# hold summed. The sums are this section's,
# taken from the lines printed above them in the same run, so they cannot drift from what they add
# up; the log is the wrapper's and is read, never written (ADR 1646). A run that took the lock with
# a bare `flock` is on no line, which is why every lock is taken through `--lock`: the rounds'
# walks, the merge's gates (`round=` the batch's branch) and the arms export (`round=arms`), held so
# by `tests/bounded.rs` (ADR 1662).
#
# **A line's batch is the branch it names, or else the batch its round is in.** The wrapper writes
# the branch of the tree it lives in, and a wrapper run from a detached export of HEAD writes
# `batch=HEAD`: two of round 1405's runs, 1 921.9 s of its queue, were read as no batch's. So a line
# whose branch is not `batch-<first>-<last>` is counted for the batch whose sessions hold its round,
# and is marked so where it is printed; one whose round no batch on the log holds is counted for
# none and said once. The last batch is the last branch of that shape on the log (ADR 1675).
#
# **A suspend is taken off the line it was inside** (trap 164, ADR 1903). `wait=` and `hold=` are wall
# clocks, and the wrapper says where the machine slept through either — `slept_queued=` and `slept=`,
# from `CLOCK_BOOTTIME` less `CLOCK_MONOTONIC` — so each is subtracted where it is read, the line is
# marked, and the batch's sum of them is printed once.
#
# A line names the lane it held, `1`, `2` or `1+2` for a clock run's both; a line written before the
# lock had two lanes names none and held the only one, the first (ADR 1684). `lane=-` is a run that
# stopped while it queued — a `timeout`, a round that gave up — and held nothing; its queue is a
# round's like any other, and the batch's are listed and summed once more on their own (ADR 1790).
#
# **And a run the rule line says is not a walk is named.** `doc/environment.md`'s rule line says
# `cargo test -p conformance` and crate-scoped unit tests are not walks, and one round queued 1 820.8 s
# behind the arms export and a campaign to run the first (ADR 1706). Such a run is a `cargo test` or
# `cargo nextest run` of named packages under the dev profile that asks no `--ignored` test: tier 1's
# shape, since every walk the gates and the sections run states `--profile`, `--release`, `--ignored`
# or `--workspace`. Each is
# printed with its queue, and the batch's are summed; the line is not refused, because the lock is
# not this section's to give (ADR 1718).
#
# **And a long hold is listed with what queued behind it** (ADR 1756). A `--long` run holds the
# second lane for as long as it chooses, so the batch's `kind=long` lines are printed each with the
# runs whose `behind=` names it — the holder's word `tools/bounded.sh` writes, `round=<N>_<command>`
# cut where the wrapper cuts it — and whose ask fell inside its hold, so that a second run of the
# same command at another hour is not counted against it. A run's wait is its whole queue, and a run
# that waited for both lanes names both holders, so the sum is what those runs paid while a long
# hold was one of the things in front of them, not what the long hold alone cost.
#
# **And a walk granted before one that asked first is named** (ADR 1790 section 6, ADR 1806). A walk
# is granted lane N only where no live ticket asked before its own takes N — a small walk's ticket
# takes both lanes, a large one's the first, a long one's the second — so two lines whose asks are
# whole seconds apart, the later granted (ask plus `wait=`) a lane the earlier takes more than a
# second before the earlier was, are a defect of that rule where both wrappers took a ticket, and the
# pollers' race where either did not. A clock run takes no ticket and is not read. The re-take of
# ADR 1756 section 5 and ADR 1790 section 6, which replays the same lines under each rule, is the
# command the section's last line prints with the batch filled in; its script is kept outside the
# tree, beside the replays it was built from.
#
# **And the small walks' queue while the second lane stood free is summed** (ADR 1869). A small walk
# takes either lane, so a second it queued with nothing holding the second lane is a second some rule
# kept it off a free lane: the gate did, while a clock run waited for the first lane behind a large
# walk, 1 130–9 179 s a batch. Each small walk's wait (ask to ask plus `wait=`) is read against the
# batch's holds of the second lane (`lane=2` and `lane=1+2`, grant to grant plus `hold=`), which the
# lane's own lock keeps disjoint; what of the wait no hold covers is the figure. Under ADR 1869's rule
# it is a poll a walk, half a second, and the clock run's look; a larger one is the rule failing.
lock_cost() {
    local log=$HEAVY_WALK_LOG
    heading "what the heavy-walk lock cost: the last batch's runs under tools/bounded.sh --lock, or LOCK_COST_BATCH's" "$log"
    [ -r "$log" ] || { printf 'no lock log at %s — no run on this machine has taken the lock through --lock\n' "$log"; return 0; }
    awk -v want="${LOCK_COST_BATCH:-}" -v replay="$HEAVY_WALK_REPLAY" '
        function named(field) { return field ~ /^batch=batch-[0-9]+-[0-9]+$/ }
        # Seconds from a fixed origin for a stamp `YYYY-MM-DDTHH:MM:SS` of the log, by the civil calendar
        # rather than `mktime`, which not every awk has; only differences are taken.
        function epoch(stamp,   y, m, d) {
            y = substr(stamp, 1, 4) + 0; m = substr(stamp, 6, 2) + 0; d = substr(stamp, 9, 2) + 0
            if (m <= 2) { y--; m += 12 }
            d = 365 * y + int(y / 4) - int(y / 100) + int(y / 400) + int((153 * (m - 3) + 2) / 5) + d
            return ((d * 24 + substr(stamp, 12, 2)) * 60 + substr(stamp, 15, 2)) * 60 + substr(stamp, 18, 2)
        }
        # Whether a `behind=` word names KEY as one of the holders it joins with `+`.
        function names(behind, key) {
            return behind == key || index(behind, key "+") == 1 ||
                   (length(behind) > length(key) && substr(behind, length(behind) - length(key)) == "+" key) ||
                   index(behind, "+" key "+") > 0
        }
        FNR == NR {
            if (named($2)) {
                b = $2; sub(/^batch=/, "", b); last = b
                split(b, at, "-"); first[b] = at[2] + 0; final[b] = at[3] + 0
            }
            next
        }
        FNR == 1 && last == "" { print "the lock log holds no line naming a batch-<first>-<last> branch"; exit }
        FNR == 1 && want != "" {
            if (!(want in first)) { printf "the lock log holds no line naming batch=%s\n", want; last = ""; exit }
            last = want
        }
        $2 ~ /^batch=/ && $3 ~ /^round=/ {
            batch = $2; sub(/^batch=/, "", batch)
            round = $3; sub(/^round=/, "", round)
            by_round = ""
            if (!named($2)) {
                by_round = "?"
                if (round ~ /^[0-9]+$/) for (b in first) if (round + 0 >= first[b] && round + 0 <= final[b]) by_round = b
                if (by_round == "?") { unplaced++; next }
                batch = by_round
            }
            if (batch != last) next
            wait = $4; sub(/^wait=/, "", wait); sub(/s$/, "", wait)
            hold = $5; sub(/^hold=/, "", hold); sub(/s$/, "", hold)
            code = $6; sub(/^exit=/, "", code)
            cmd = $0; sub(/.* cmd=/, "", cmd)
            lane = "1"; if (match($0, / lane=[^ ]+/)) lane = substr($0, RSTART + 6, RLENGTH - 6)
            mark = (by_round == "") ? "" : "[" $2 ", by its round] "
            # A suspend belongs to the machine and to no run: off the wait and the hold it was inside.
            slept = 0; if (match($0, / slept=[0-9.]+s/)) slept = substr($0, RSTART + 7, RLENGTH - 8) + 0
            slept_queued = 0; if (match($0, / slept_queued=[0-9.]+s/)) slept_queued = substr($0, RSTART + 14, RLENGTH - 15) + 0
            if (slept + slept_queued > 0) {
                mark = mark sprintf("[slept %.1fs, taken off] ", slept + slept_queued)
                hold -= slept; wait -= slept_queued; asleep += slept + slept_queued; asleep_lines++
            }
            if (lane == "-") {
                mark = mark "[stopped before a grant] "
                gave_up[++stopped] = sprintf("  stopped before a grant: %s  round %-5s wait %8.1fs  exit %-3s %s", $1, round, wait, code, substr(cmd, 1, 60))
                stopped_wait += wait
            }
            kind = ""; if (match($0, / kind=[^ ]+/)) kind = substr($0, RSTART + 6, RLENGTH - 6)
            behind = ""; if (match($0, / behind=[^ ]+/)) behind = substr($0, RSTART + 8, RLENGTH - 8)
            seen++; at[seen] = epoch($1); waits[seen] = wait + 0; holds[seen] = hold + 0
            kinds[seen] = kind; lanes[seen] = lane; behinds[seen] = behind; rounds_of[seen] = round
            stamps[seen] = $1; cmds[seen] = cmd
            printf "  %s  round %-5s wait %8.1fs  hold %8.1fs  exit %-3s lane %-3s %s%s\n", $1, round, wait, hold, code, lane, mark, substr(cmd, 1, 82 - length(mark))
            if (!(round in runs)) order[++rounds] = round
            runs[round]++; waited[round] += wait; held[round] += hold
            if (by_round != "") { relabelled++; relabelled_wait += wait }
            if (cmd ~ /(^|[ \/])cargo( \+[^ ]+)? (test|nextest run)( |$)/ && cmd !~ / --ignored( |$)/ && cmd !~ / --(profile|release|workspace)( |=|$)/) {
                not_walks[++unwalked] = sprintf("  not a walk: %s  round %-5s wait %8.1fs  %s", $1, round, wait, substr(cmd, 1, 70))
                unwalked_wait += wait
            }
        }
        END {
            if (last == "") exit
            printf "batch %s, by round:\n", last
            for (i = 1; i <= rounds; i++) {
                r = order[i]
                printf "  round %-5s %3d run(s)  queued %8.1fs  held %8.1fs\n", r, runs[r], waited[r], held[r]
            }
            if (relabelled) printf "%d of those line(s) name no batch branch and are counted by their round, %.1fs of queue\n", relabelled, relabelled_wait
            if (asleep_lines) printf "%d of those line(s) say the machine was suspended inside them, %.1fs taken off their waits and holds (trap 164)\n", asleep_lines, asleep
            if (unplaced) printf "%d line(s) of the log name no batch branch and a round no batch on the log holds, counted for none\n", unplaced
            for (i = 1; i <= unwalked; i++) print not_walks[i]
            printf "%d run(s) of batch %s took the lock for a dev-profile test asking no --ignored, which the rule line says is not a walk: %.1fs of queue\n", unwalked, last, unwalked_wait
            for (i = 1; i <= stopped; i++) print gave_up[i]
            printf "%d run(s) of batch %s stopped while they queued, before a grant: %.1fs of queue\n", stopped, last, stopped_wait
            for (i = 1; i <= seen; i++) {
                if (kinds[i] != "long") continue
                longs++; long_held += holds[i]
                key = cmds[i]; sub(/ +$/, "", key); key = "round=" rounds_of[i] " " key
                gsub(/[ \t]/, "_", key); key = substr(key, 1, 120)
                from = at[i] + int(waits[i]); until = from + int(holds[i]) + 1
                printf "  long: %s  round %-5s hold %8.1fs  lane %-3s %s\n", stamps[i], rounds_of[i], holds[i], lanes[i], substr(cmds[i], 1, 70)
                for (j = 1; j <= seen; j++) {
                    if (j == i || !names(behinds[j], key) || at[j] < from - 1 || at[j] > until) continue
                    if (!(j in queued_behind)) { queued_behind[j] = 1; behind_long++; behind_wait += waits[j] }
                    printf "    queued behind it: %s  round %-5s wait %8.1fs  kind %-5s lane %-3s %s\n", stamps[j], rounds_of[j], waits[j], kinds[j], lanes[j], substr(cmds[j], 1, 50)
                }
            }
            printf "%d long hold(s) of batch %s, %.1fs held; %d run(s) queued behind one or more of them, %.1fs of their queue\n", longs, last, long_held, behind_long, behind_wait
            takes["small"] = " 1 2 "; takes["large"] = " 1 "; takes["long"] = " 2 "
            for (i = 1; i <= seen; i++) {
                if (!(kinds[i] in takes) || lanes[i] !~ /^[12]$/) continue
                for (j = 1; j <= seen; j++) {
                    if (!(kinds[j] in takes) || lanes[j] !~ /^[12]$/ || at[i] >= at[j]) continue
                    if (at[j] + waits[j] >= at[i] + waits[i] - 1 || index(takes[kinds[i]], " " lanes[j] " ") == 0) continue
                    out_of_order++
                    printf "  out of ask order: %s  round %-5s %-5s granted lane %s after %.1fs, before %s  round %-5s %-5s which asked first and waited %.1fs\n", stamps[j], rounds_of[j], kinds[j], lanes[j], waits[j], stamps[i], rounds_of[i], kinds[i], waits[i]
                }
            }
            printf "%d pair(s) of batch %s granted out of ask order, the later ask taking a lane the earlier takes while it waited\n", out_of_order, last
            for (i = 1; i <= seen; i++) {
                if (kinds[i] != "small" || waits[i] <= 0) continue
                small_waits++; free_for = waits[i]
                for (j = 1; j <= seen; j++) {
                    if (lanes[j] != "2" && lanes[j] != "1+2") continue
                    from = at[j] + waits[j]; until = from + holds[j]
                    lo = (from > at[i]) ? from : at[i]; hi = (until < at[i] + waits[i]) ? until : at[i] + waits[i]
                    if (hi > lo) free_for -= hi - lo
                }
                if (free_for < 0) free_for = 0
                lane2_free += free_for; if (free_for > lane2_free_max) lane2_free_max = free_for
            }
            printf "%d small walk(s) of batch %s queued; %.1fs of their queue passed while the second lane stood free, the longest %.1fs\n", small_waits, last, lane2_free, lane2_free_max
            printf "the re-take of ADR 1756 section 5 and ADR 1790 section 6 over these lines: cd %s && PYTHONDONTWRITEBYTECODE=1 python3 retake.py %s\n", replay, last
        }' "$log" "$log"
}

# Every gate name `tools/batch.sh`'s `gates()` runs, its two loops expanded, in its order.
gate_names() {
    awk '/^gates\(\) \{/ { in_g = 1; next } in_g && /^\}/ { exit }
         in_g && /for t in / { l = $0; sub(/.*for t in /, "", l); sub(/;.*/, "", l); n = split(l, loop, " ") }
         in_g && /^ +(for t in .*; do )?run / { sub(/.*run /, ""); name = $1; gsub(/"/, "", name)
             if (name ~ /\$t/) { for (i = 1; i <= n; i++) { x = name; sub(/\$t/, loop[i], x); print x } }
             else print name }' tools/batch.sh
}

# What the main checkout holds that a merge does not carry, read and never written: first, the
# owner's answers no commit holds yet, each dated, and the questions still open once they are
# counted, which a list of tracked files cannot see (ADR 1588); then a local edit
# the fast-forward would refuse over, whether `fuzz/Cargo.lock` agrees with the root lock, which
# fuzz artefacts the tree has read (it names them) and which it has not, the targets with no seeds
# there, every `§` after another standard's name in an
# uncommitted instruction document there, which the main checkout's own `cargo test -p conformance`
# fails on and no worktree's run can see (ADR 1452), and the build directory and `mbx`'s cache
# against their rules, the agent's cgroup against the task and memory limits that would have held
# trap 116's incident (ADR 1612); and last the owner's list, each thing found to do once, numbered in the order
# a person does it, with its command or its files (ADR 1601). `doc/environment.md`'s *After a merge*
# is what each line means; this is which of them has anything to do (ADR 1440).
section_main_checkout() {
    heading "the main checkout: what a merge does not carry" "tools/main-checkout.py"
    PYTHONDONTWRITEBYTECODE=1 python3 tools/main-checkout.py || status=1
    ci_on_main
}

# What CI's last run on `main` says, job by job, read from GitHub's public interface with no token:
# the repository is public, so the runs, their jobs, each job's failed steps and each check run's
# annotations are readable by anybody, and a round needs no credential to learn which job failed
# and on what. The logs themselves are not public — the step's output is behind a token — which is
# why the annotation is printed: it is the line that tells a step that failed (`Process completed
# with exit code`) from a job GitHub never ran (`not acquired by Runner`), which is a runner, a
# quota or a bill and therefore the owner's rather than the tree's (ADR 1563). A report like
# `tools/round.sh`'s CI line, never a failure of this script: no network is said, not counted.
ci_on_main() {
    local remote
    remote=$(git remote get-url origin 2>/dev/null)
    PYTHONDONTWRITEBYTECODE=1 timeout 60 python3 - "$remote" <<'PY' ||
import json, re, sys, urllib.request
match = re.search(r"github\.com[:/]([^/]+)/([^/.]+)", sys.argv[1])
if not match:
    print("CI on main: origin is not a GitHub repository, so there is no run to read")
    sys.exit(0)
api = "https://api.github.com/repos/%s/%s" % match.groups()
def get(path):
    request = urllib.request.Request(api + path, headers={"Accept": "application/vnd.github+json"})
    with urllib.request.urlopen(request, timeout=20) as answer:
        return json.load(answer)
# CI's workflow by its file: `snapshot.yml` runs on main after each CI run as well (ADR 2374).
runs = get("/actions/workflows/ci.yml/runs?branch=main&per_page=1")["workflow_runs"]
if not runs:
    print("CI on main: no run")
    sys.exit(0)
run = runs[0]
print("CI on main: run %s, %s at %s, %s %s" % (run["id"], run["name"], run["head_sha"][:8],
      run["status"], run["conclusion"] or "-"))
for job in get("/actions/runs/%s/jobs?per_page=100" % run["id"])["jobs"]:
    if job["conclusion"] in ("success", "skipped", None):
        continue
    steps = [s["name"] for s in job["steps"] if s["conclusion"] not in ("success", "skipped", None)]
    notes = sorted({a["message"].splitlines()[0] for a in get("/check-runs/%s/annotations" % job["id"])
                    if a["annotation_level"] == "failure"})
    print("  %-22s %-10s step: %s" % (job["name"], job["conclusion"], "; ".join(steps) or "-"))
    for note in notes:
        print("  %-22s %-10s says: %s" % ("", "", note))
PY
        printf 'CI on main was not asked (no network, or GitHub refused) — unknown, not green\n'
}

# Each batch's clock, out of the batch commits that carry it (ADR 1476): one line per commit since
# the orchestrator began writing round durations into the body — the gates line's figure, and the
# round durations the body states. Read from `git log`, never from a document. The one sum here is
# of the round durations the message writes as `<n> s`, beside how many figures it summed and how
# many rounds the paragraph names (a session number opening a `;`-separated entry), so a cut round
# reads as two figures for one round and a figure written another way is visible rather than
# silently left out: a round entry with no `<n> s` is named, and so is a `<n> s + <m>` whose second
# half carries no unit, which the sum cannot take. `doc/todo/02` section 8 item 4 is the shape the
# orchestrator writes; the gate figure is the message's own, the sum `tools/batch.sh gates` made
# (ADRs 1487, 1500).
section_batches() {
    heading "each batch's clock, from its commit message (ADRs 1476, 1500)" \
        "git log --grep 'Round durations'"
    local commits commit
    commits=$(git log --grep='Round durations' --format=%h)
    if [ -z "$commits" ]; then
        printf 'no batch commit carries round durations yet\n'
        return 0
    fi
    for commit in $commits; do
        printf '%s %s  %s\n' "$commit" "$(git log -1 --format=%cs "$commit")" \
            "$(git log -1 --format=%B "$commit" | batch_figures)"
        printf '                   %s\n' "$(git log -1 --format=%B "$commit" | outside_paths)"
    done
}

# What one batch commit's body says of its clock, read on standard input: the gate line and the sum
# of its "Round durations". **A figure is read whole however its digits are grouped**: since batch
# sixty-four the bodies group a number's digits in threes — `47 135 s`, `1 755 s` — with a space or a
# thin space (U+2009), and a reader of `[0-9]+ s` took the last group alone. So a number of one to
# three digits that no digit precedes, followed by groups of exactly three, is joined into one before
# anything is read; a session number has four digits, so `1450 7 000 s` is a round and its 7 000 s,
# and `1435 974 s` stays a round and 974 s. The gate line is read in each shape the bodies have used:
# `33 of 33 green, 1 755 s of gate wall time`, `32 of 33 green at the run (1 783 s …`, `… green in
# the batch run, 1576 s …`, and from batch seventy-four `33 of 33 gates green, 1 836 s of gate wall
# time` and `34 of 36 gates green at the run, 2 248 s …`, which a pattern without the word `gates`
# read as no gate line for eight batches (review 1513 section 1, ADR 1869). `tools/state.sh --batch-figures` is this function, which
# `tools/conformance/tests/state_sections.rs` asks of planted bodies (ADR 1756).
batch_figures() {
    local body gates rounds seconds figures named unsummed bare
    body=$(tr '\n' ' ' | tr -s ' ' |
        perl -CSD -pe 's/(?<![0-9])([0-9]{1,3}(?:[ \x{2009}][0-9]{3})+)(?![0-9])/$1 =~ s{[ \x{2009}]}{}gr/ge')
    gates=$(printf '%s' "$body" | grep -oE '[0-9]+ of [0-9]+ (gates )?green[^0-9]{0,24}[0-9]+ s of gate wall time' | tail -1)
    rounds=$(printf '%s' "$body" | sed -n 's/.*Round durations[^:]*: *//p' | sed 's/ *Co-Authored-By.*//')
    seconds=$(printf '%s' "$rounds" | grep -oE '[0-9]+ s\b' | awk '{ t += $1 } END { print t + 0 }')
    figures=$(printf '%s' "$rounds" | grep -oE '[0-9]+ s\b' | grep -c .)
    named=$(printf '%s' "$rounds" | tr ';' '\n' | grep -cE '^ *[0-9]{3,5}\b')
    bare=$(printf '%s' "$rounds" | tr ';' '\n' | grep -E '^ *[0-9]{3,5}\b' |
        grep -vE '[0-9]+ s\b' | grep -oE '^ *[0-9]{3,5}' | tr -d ' ' | tr '\n' ' ')
    unsummed=$(printf '%s' "$rounds" | grep -oE '[0-9]+ s \+ [0-9]+( [^s]|[,;.]|$)' |
        sed -E 's/( [^s]|[,;.])$//' | paste -sd, -)
    printf 'gates: %s  rounds: %s s over %s figure(s) for %s round(s)%s%s\n' \
        "${gates:-no gate wall-time line}" "$seconds" "$figures" "$named" "${bare:+  no <n> s: $bare}" \
        "${unsummed:+  not summed, no unit: $unsummed}"
}

# What one batch commit's body names outside the tree, read on standard input: ADR 2242 decision 4
# puts a batch commit under the rule a record is under — a path under a machine's own directories or
# under `scratchpad/` is a pointer for the session that wrote it and never the evidence — and the
# body is not in the tree for `tools/conformance/tests/evidence.rs` to read, so this counts it
# instead, with that test's newest markers (ADR 2656): a home or scratch directory, `~/`, `$HOME/`
# and the roots `tools/places.sh` defines, each `${NAME}` read as `$NAME`. A path is counted as that
# test counts one: a whitespace-separated word holding a marker, the quoting around it trimmed, and
# a marker on its own not one, because it names a kind of place and points at nothing; a word
# holding both kinds is one path, counted under the machine's. `tools/state.sh --outside-paths` is
# this function, which `tools/conformance/tests/state_sections.rs` asks of a planted body.
outside_paths() {
    perl -CSD -ne '
        BEGIN {
            @machine = ("/home/", "/scratch/", "~/", "\$HOME/", "\$PDF_VIEWER_SCRATCH/",
                        "\$PDF_VIEWER_AGENT/", "\$PDF_VIEWER_BUILDS/", "\$BATCH_ARMS_ROOT/");
            %marker = map { $_ => 1 } @machine, "scratchpad/";
        }
        for my $word (split /\s+/) {
            $word =~ s/^[`\x27"()\[\]{},.;:*\x{201c}\x{201d}]+//;
            $word =~ s/[`\x27"()\[\]{},.;:*\x{201c}\x{201d}]+$//;
            $word =~ s/\$\{(\w+)\}/\$$1/g;
            next if $marker{$word};
            if (grep { index($word, $_) >= 0 } @machine) { $home++ }
            elsif (index($word, "scratchpad/") >= 0) { $scratch++ }
        }
        END {
            printf "outside the tree: %d path(s) named, %d under a machine\x27s own directories and %d under scratchpad/\n",
                $home + $scratch, $home, $scratch;
        }'
}

# What the last drive of the three windows found (`tools/drive-windows.sh`): its `results.tsv`'s
# verdict column counted, read-only. A counted fact is printed and never written down, so there is
# no copy under `doc/`; the file is the script's own, at its default `--out`
# (`scratchpad/drive-windows/results.tsv`) unless `DRIVE_RESULTS` names another, and otherwise the
# newest `results.tsv` under `scratchpad/` — a round driving into `scratchpad/r<session>/` is found
# there. `manual` is the script's word for a step whose photograph a person has to look at (ADR 1487).
# The fifth column is each verdict's seconds since the one before it, the first step of a window
# carrying that window's launch, so its sum is the drive's wall-clock from the first launch to the
# last verdict; it is summed per window and per step group — the step's leading number, which names
# one thing a reader does whichever window does it — slowest first, and the slowest single steps are
# named, because the drive's length is what a merge pays and a fixed `sleep` is legible only there.
section_drive() {
    local file=${DRIVE_RESULTS:-}
    if [ -z "$file" ]; then
        file=$(find scratchpad -name results.tsv -printf '%T@ %p\n' 2>/dev/null | sort -nr | head -1 | cut -d' ' -f2-)
    fi
    heading "the last drive of the three windows, read-only" "${file:-scratchpad/**/results.tsv}"
    if [ -z "$file" ] || [ ! -r "$file" ]; then
        if [ -n "$file" ]; then
            printf 'no readable results file at %s\n' "$file"
        else
            printf 'no results.tsv under scratchpad/ — tools/drive-windows.sh has not run in this checkout\n'
        fi
        return 0
    fi
    printf 'run: %s\n' "$(date -r "$file" '+%Y-%m-%d %H:%M')"
    awk -F'\t' '{ n[$3]++ }
        END { printf "%d works, %d wrong, %d not offered, %d to look at\n",
                     n["works"], n["wrong"], n["not offered"], n["manual"]
              for (v in n) if (v != "works" && v != "wrong" && v != "not offered" && v != "manual")
                  printf "  and %d with the verdict %s, which this section does not know\n", n[v], v }' "$file"
    awk -F'\t' '
        NF < 5 || $5 !~ /^[0-9.]+$/ { unstamped++; next }
        { total += $5; steps++; window[$2] += $5; in_window[$2]++
          group = $1; sub(/-.*/, "", group); grouped[group] += $5; in_group[group]++
          if (!(group in named)) { named[group] = $1; sub(/^[0-9]+-/, "", named[group]) }
          step[$1 "  " $2] += $5 }
        END {
            if (unstamped) printf "%d verdict(s) with no time column: a run of tools/drive-windows.sh from before it stamped one\n", unstamped
            if (!steps) exit
            printf "time: %.0f s over %d verdict(s), from the first launch to the last verdict\n", total, steps
            printf "per window:\n"
            for (w in window) printf "  %8.1f s  %3d verdict(s)  %s\n", window[w], in_window[w], w | "sort -k1,1nr"
            close("sort -k1,1nr")
            printf "per step group, every window together (the step number, and its first step):\n"
            for (g in grouped) printf "  %8.1f s  %3d verdict(s)  %s %s\n", grouped[g], in_group[g], g, named[g] | "sort -k1,1nr"
            close("sort -k1,1nr")
            printf "the ten slowest steps:\n"
            for (k in step) printf "  %8.1f s  %s\n", step[k], k | "sort -k1,1nr | head -10"
            close("sort -k1,1nr | head -10")
        }' "$file"
}

section_counts() {
    heading "populations on disk" "find / ls"
    printf 'fuzz targets:        %s\n' "$(ls fuzz/fuzz_targets/*.rs 2>/dev/null | wc -l)"
    # And how many of them have nothing to fuzz *here*, which is a fact about the disk and not
    # about the tree: `fuzz/corpus` is gitignored. An unseeded target still exits 0 — on `page` it
    # reaches 182 features where its corpus reaches 169 360 — so a count of zero here is the
    # difference between fuzzing and appearing to. `tools/fuzz.sh --list` names them (ADR 0742).
    printf 'fuzz targets unseeded here: %s\n' \
        "$(for t in fuzz/fuzz_targets/*.rs; do
               [ -n "$(ls -A "fuzz/corpus/$(basename "$t" .rs)" 2>/dev/null)" ] || echo x
           done 2>/dev/null | wc -l)"
    printf 'ADRs:                %s\n' "$(ls doc/adr/*.md 2>/dev/null | wc -l)"
    printf 'open todo items:     %s\n' "$(ls doc/todo/[0-9]*.md 2>/dev/null | wc -l)"
    printf 'specification docs:  %s pdf, %s markdown\n' \
        "$(ls doc/*.pdf 2>/dev/null | wc -l)" "$(ls doc/md/*.md 2>/dev/null | wc -l)"
    printf 'pdf.js corpus:       %s\n' "$(find doc/pdf.js/test/pdfs -maxdepth 1 -name '*.pdf' 2>/dev/null | wc -l)"
    # `-L`: in a parallel worktree each corpus under doc/corpora is a *symlink* into the main
    # checkout (tools/worktree.sh), and find does not follow symlinks it discovers — so without
    # it every worktree round read "0" here while the main tree held hundreds of documents.
    printf 'doc/corpora:         %s\n' "$(find -L doc/corpora -name '*.pdf' 2>/dev/null | wc -l)"
    printf 'SafeDocs:            never in this tree — `target/safedocs list --dir <path>` counts\n'
    printf '                     whatever has been fetched, and `survey --dir <path>` re-baselines it\n'
}

# How many traps there are, how long the group files a round opens have grown, and which traps the
# rounds actually cite. `doc/reviews/1012-where-the-effort-goes.md` counted once that a handful of
# traps carry most citations; that is a fact about `doc/history/` and it moves every round, so it is
# counted here rather than carried. A citation is the word `trap` or `traps` followed by a number,
# and a list after `traps` (`traps 12 and 13`, `traps 53, 54`) counts each member; a range written
# with a dash counts its two ends. The index's row count is the population; a number cited that has
# no row is printed rather than dropped, because it is either a citation that resolves to nothing or
# prose the pattern mistook for one (a round's number after the word "trap"), and either is a
# person's to read.
section_traps() {
    heading "traps: the index, the group files, and what the rounds cite" \
        "doc/traps/README.md rows; wc -l doc/traps/*.md; trap citations across doc/history/"
    local rows
    rows=$(grep -oE '^\| [0-9]+[a-z]? \|' doc/traps/README.md | tr -d '| ' | sort -u)
    printf 'traps in the index:  %s\n' "$(printf '%s\n' "$rows" | grep -c .)"
    printf 'group files:\n'
    wc -l doc/traps/*.md | sed 's/^/  /'
    grep -rhoE '\btraps? [0-9]+[a-z]?(( ?[,–-] ?| and | or )[0-9]+[a-z]?)*' doc/history/ |
        sed -E 's/^traps? //; s/ and | or |,|–|-/ /g' | tr -s ' ' '\n' | grep -E '^[0-9]+[a-z]?$' |
        sort | uniq -c | sort -k1,1nr -k2,2n |
        awk -v rows="$rows" '
            BEGIN { n = split(rows, r, "\n"); for (i = 1; i <= n; i++) known[r[i]] = 1 }
            { count[NR] = $1; number[NR] = $2; total += $1
              if (!($2 in known)) { strays++; unknown = unknown (strays > 1 ? ", " : "") "trap " $2 } }
            END {
                printf "citations in doc/history/: %d, of %d distinct traps\n", total, NR
                running = 0
                for (i = 1; i <= NR; i++) {
                    running += count[i]
                    if (i <= 10) printf "  trap %-4s %5d   %3d%% cumulative\n", number[i], count[i], 100 * running / total
                    if (!reached && running * 5 >= total * 4) { reached = i }
                }
                printf "traps carrying 80%% of citations: %d\n", reached
                # A count, then the numbers as citations: a bare "0 632" read as one figure.
                if (strays == 0) printf "cited with no row in the index: none\n"
                else printf "cited with no row in the index: %d (%s)\n", strays, unknown
            }'
}

# Which of the tree's examples `doc/verify.md` does not name. That file is the catalogue a round
# opens to find an instrument, and it grows only when the round that writes an example remembers
# to add a line — so how complete it is was a claim, and this counts it instead. An example is a
# file or a directory under a package's `examples/`, in this workspace or raster's; it counts as
# named where its stem appears in the catalogue at all. Each unnamed one is printed with the first
# line of its own `//!` header, which says what it measures: that is the reading list for the
# next round that writes catalogue lines, and it is printed rather than failed, because an example
# may be a one-off probe that a record already describes.
section_instruments() {
    heading "instruments: the examples doc/verify.md does not name" \
        "ls {crates,raster/crates}/*/examples; grep -c <stem> doc/verify.md"
    local path stem header named=0 unnamed=0 listing=
    for path in crates/*/examples/* raster/crates/*/examples/*; do
        [ -e "$path" ] || continue
        stem=$(basename -- "$path" .rs)
        if grep -qF -- "$stem" doc/verify.md; then
            named=$((named + 1))
            continue
        fi
        unnamed=$((unnamed + 1))
        if [ -d "$path" ]; then
            header=$(grep -hm1 '^//!' "$path"/main.rs 2>/dev/null)
        else
            header=$(grep -m1 '^//!' "$path")
        fi
        listing+=$(printf '  %s — %s' "$path" "${header#//! }")$'\n'
    done
    printf 'examples named in doc/verify.md: %d; not named: %d\n' "$named" "$unnamed"
    printf '%s' "$listing"
}

# How much of `viewer-core`'s vocabulary a C caller can reach.
#
# `doc/ui-boundary.md` and `doc/todo/30` both said the ABI's entry points were "the whole
# vocabulary", which was true when ADR 0346 wrote it and decayed as the vocabulary grew —
# eight messages have been added or reshaped since. The claim is countable, so this counts it
# rather than any document restating it (ADR 0509).
#
# **Only `viewer-ffi` is asked, deliberately.** Every `Command::` and `Query::` in that crate
# is a call: it has no trace module and no wire protocol, so naming a variant there means
# offering it. `viewer-ui` names all of them in `trace.rs` and `viewer-confined` in its
# protocol, so the same grep over those two would answer 100% and mean nothing — trap 11's
# shape, a count whose condition is not the question.
# The `Kind::Variant` names a set of crates uses **in code**, with comments removed first and a
# **word boundary** in front of the name.
#
# **The strip is not fussiness; it is trap 11 caught in the act.** The first run of
# `section_windows` reported both native hosts reaching §12.3.5's collection, on the evidence of
# one line in `viewer-host/src/panel.rs` that read *"a different answer ([`Query::Collection`])
# that this host does not yet ask"*. A rustdoc link is a sentence about a question, not a call —
# so a count whose condition is "the name appears" reported the exact opposite of what the
# sentence said. Both sections below strip `//` to end of line before matching. (That sentence is
# gone since ADR 0711, which made it true the other way; the trap is not, and it is why the strip
# stays.)
#
# **And the `\b` is the same trap a second time, one round on** (ADR 0603). Without it
# `Command::[A-Za-z]+` matches the *tail* of `PathCommand::Close` — `pdf_render`'s path-closing
# display-list command, which `viewer-ui` writes on every rounded rectangle it draws — so the
# question "does this window ever close a document?" was answered by a piece of chrome geometry.
# A grep for an enumeration's variant is a claim about a *path* through the source, and a suffix
# is not one.
#
# **`trace.rs` is excluded for the reason `section_hosts` gives one paragraph up**, and it is the
# third face of the same mistake: `viewer-ui`'s trace formatter matches `Command` exhaustively in
# order to *print* a command's name, so it named every variant of an enumeration that host sends
# twenty-two of. `section_hosts` wrote that down as its reason for asking `viewer-ffi` alone, and
# `section_windows` was then built over `viewer-ui` anyway — the condition was documented and not
# applied, sixty lines apart in one file. A match arm that formats a name is a name printed, not a
# question asked.
#
# **And `quorra-confined` is excluded because it is a different window in the same crate**
# (ADR 0713): it sits on `viewer-confined`'s boundary, where `Query::Frame` is the payload and the
# render events never cross, so counting its sources under `viewer-ui` made this section report
# the tier-2 window asking a question that host's own reading row correctly says it never asks —
# the `SPENT` check fired on a reason that had not been spent. What the confined window reaches is
# its own scope statement (its module documentation and ADR 0713), not yet a column here; it
# becomes one when the established windows move onto that boundary and there is a population to
# rank.
names_in_code() {
    local kind=$1
    shift
    find "$@" -name '*.rs' ! -name trace.rs ! -path '*quorra-confined*' -exec cat {} + \
        | sed 's|//.*||' \
        | grep -oE "\b$kind::[A-Za-z]+" \
        | sed "s/$kind:://" \
        | sort -u
}

# **A question can reach a C caller without its name**, and `Query::LogicalSelection` is the one
# that does: a copy is `quorra_copy`, `viewer-core` puts the same answer on `Event::Copied`'s
# `logical` (one function, `logical_selection`, answers both), and `quorra_selection_copy_text`
# reads it back with an `order` out-parameter saying which of §14.8.2.5's two orders it is (ADR
# 0519). An entry point asking the query again would walk the structure tree a second time for a
# string the event already holds, so there is none. Each pair below is `Variant:Event`, and it is
# checked rather than trusted: the event has to be named in `viewer-ffi`'s code, or the variant is
# printed with the ones a C caller cannot ask for (trap 25).
carried_by_an_event='LogicalSelection:Copied'

section_hosts() {
    heading "viewer-core's vocabulary, and how much of it the C ABI offers" \
        "Command:: and Query:: named in crates/viewer-ffi/src code (comments stripped), against the two enums"
    local kind file all named missing
    for kind in Command Query; do
        file=crates/viewer-core/src/$(printf '%s' "$kind" | tr '[:upper:]' '[:lower:]').rs
        all=$(sed -n "/^pub enum $kind/,/^}/p" "$file" | grep -oE '^    [A-Z][A-Za-z]*' | tr -d ' ' | sort -u)
        named=$(names_in_code "$kind" crates/viewer-ffi/src)
        missing=$(comm -23 <(printf '%s\n' "$all") <(printf '%s\n' "$named" | grep -Fx -f <(printf '%s\n' "$all")))
        carried=''
        if [ "$kind" = Query ] && [ -n "$missing" ]; then
            local events variant event unreached=''
            events=$(names_in_code Event crates/viewer-ffi/src)
            for variant in $missing; do
                event=$(printf '%s\n' $carried_by_an_event | sed -n "s/^$variant://p")
                # A here-string: under `pipefail` a pipe into `grep -q` can fail a match (ADR 8870).
                if [ -n "$event" ] && grep -qx "$event" <<< "$events"; then
                    carried="$carried $variant (Event::$event)"
                else
                    unreached="$unreached $variant"
                fi
            done
            missing=$(printf '%s\n' $unreached)
        fi
        printf '%-8s %s of %s reach the ABI\n' "$kind:" \
            "$(($(printf '%s\n' "$all" | grep -c .) - $(printf '%s\n' "$missing" | grep -c .)))" \
            "$(printf '%s\n' "$all" | grep -c .)"
        if [ -n "$carried" ]; then
            printf '         carried by an event rather than asked:%s\n' "$carried"
        fi
        if [ -n "$missing" ]; then
            printf '         a C caller cannot ask for: %s\n' "$(printf '%s\n' "$missing" | paste -sd' ')"
        fi
    done
    printf '%-8s %s\n' "symbols:" "$(cat crates/viewer-ffi/src/abi.rs crates/viewer-ffi/src/abi/*.rs | grep -c 'unsafe(no_mangle)') entry points in abi.rs and abi/"
}


# What a *window* reaches, which is the other half of the question `hosts` asks.
#
# **A parity claim between windows needs an instrument**, the way this script counts what a C
# caller cannot ask (ADR 0564): with none, it decays exactly the way a ledger row does, which is
# the whole argument of ADR 0509's third criterion.
#
# The population is the three hosts that put something on a screen, and **`viewer-host` and
# `viewer-accessibility` are added to each of them** rather than counted on their own: they are the
# crates all three depend on precisely because a host's non-toolkit half lives there, so a window
# that calls `viewer_host::page_entry` reaches §12.3.4 and §12.4.2 without naming either. Counting
# the host crates alone would report three windows blind to a panel all three draw — trap 11's
# shape.
#
# **`viewer-accessibility` is in that list** because the six queries §14.7's tree is built from
# live in `viewer_accessibility::Reading`, so that all three windows publish the same tree rather
# than derive a second one; left out, `AccessibilityTree` and `Readback` would be credited to no
# window at all. The population is the crates a window's non-toolkit half lives in. ADR 0623.
#
# `viewer-confined` is deliberately **not** here, for the reason `hosts` gives about `trace.rs`: it
# puts every variant on a wire, so the same grep would answer 100% and mean nothing.
#
# # The reading, which is the half this section did not have
#
# **A count of what a window does not reach is not a list of debts, and printing it without saying
# which is which is how a parity claim decays quietly** (ADR 0603). ADR 0577 wrote that down as a
# note and left the sorting to a later round; two rounds then read the number, wrote "eleven
# queries", and moved on — which is exactly what an uninterpreted figure invites.
#
# So the reasons are below, one per variant, each saying *debt* or *not a debt* and why. They are
# a **reading** rather than a count, which is what `CLAUDE.md` permits to be written down: no
# command can decide whether a `GtkEntry` owning its own caret is a gap or a delegation.
#
# What keeps it from going stale is that the section checks it in **both** directions — a variant
# with no reason is named as owing one, and a reason for a variant every window now reaches is
# named as spent. A round that closes one of these deletes its line and the check says so if it
# did not.
reading() {
    cat <<'READING'
Command:Delegate|not a debt|viewer-ui alone, and by construction. §6.3.2.2's instruction takes the widget appearances *out* of the page so that a host can put real controls there; a tier-2 host that draws its own chrome places none, so delegating would leave a form with holes. viewer_ui::chrome::ChoiceList is the drawn counterpart (ADR 0596).
Query:Dirty|not a debt|all three windows learn that a document has been edited from Event::Dirty and mark their titles from it. The question is for a host that did not keep the event.
Query:Frame|not a debt|viewer-ui alone, and it is the tier rather than a gap: a tier-2 host draws its own pixels onto its own surface and hands the viewer none, so there is no frame of the viewer's to ask about. The answer would be Answer::None, which its own documentation says.
Query:Caret|not a debt|a delegation. Both native hosts place a real GtkEntry or QLineEdit over §12.7's field, and a toolkit's own entry owns its caret; §12.7.4.3's layout question arises only for a host that draws the field itself.
Query:Offset|not a debt|the same delegation: a click placing the cursor inside a toolkit's own entry is the toolkit's arithmetic.
Query:FieldSelection|not a debt|the same delegation: a drag selecting inside a toolkit's own entry is the toolkit's, and Ctrl+C in it is the toolkit's binding (ADR 0519).
Query:FreeTextAt|a debt, named and refused out loud|§12.5.6.6's free-text drag is `t` in viewer_host::keys and both native hosts refuse it by name (ADR 0526), because authoring that annotation is a drag mode plus an editor. doc/todo/33's, not this file's.
Command:View|not a debt, and the reason is this section's own exclusion|a window that keeps the viewer in its own process never loses the view, so it has nothing to put back. The pair exists for a host whose worker can die under it: quorra-confined asks Query::View per frame and echoes the answer back as this, so that a restarted worker resumes where the reader was rather than at page one (ADRs 0734, 0737). That window is deliberately not in this section's population — it is a second window in viewer-ui's crate — which is why a variant one real window does reach reads here as reached by nobody. Closing this line means a *counted* window gaining a worker it can lose.
Query:LogicalSelection|not a debt|a copy is Command::Copy, and Event::Copied carries both of §14.8.2.5's orders to all three windows (ADR 1144), which choose between them with viewer_host::copied. A C caller's copy is the same command and the same event, and quorra_selection_copy_text reads back what it released (ADR 2087), so no host asks the query.
Query:PrintPage|a debt, named|quorra shows what would print and says it has no printer of its own (ADR 1180 section 6); quorra-gtk prints through GtkPrintOperation and quorra-qt through a QPrinter, each asking this per sheet.
READING
}

section_windows() {
    heading "viewer-core's vocabulary, and how much of it each window reaches" \
        "Command:: and Query:: named in each host's code and viewer-host's (comments stripped)"
    local kind file all host named missing everywhere total sorted
    sorted=$(mktemp)
    for kind in Command Query; do
        file=crates/viewer-core/src/$(printf '%s' "$kind" | tr '[:upper:]' '[:lower:]').rs
        all=$(sed -n "/^pub enum $kind/,/^}/p" "$file" | grep -oE '^    [A-Z][A-Za-z]*' | tr -d ' ' | sort -u)
        total=$(printf '%s\n' "$all" | grep -c .)
        everywhere=""
        for host in viewer-ui viewer-gtk viewer-qt; do
            named=$(names_in_code "$kind" "crates/$host/src" crates/viewer-host/src \
                                  crates/viewer-accessibility/src)
            missing=$(comm -23 <(printf '%s\n' "$all") <(printf '%s\n' "$named" | grep -Fx -f <(printf '%s\n' "$all")))
            printf '%-12s %s reaches %s of %s\n' "$kind:" "$host" \
                "$((total - $(printf '%s\n' "$missing" | grep -c .)))" "$total"
            if [ -n "$missing" ]; then
                printf '             it does not ask for: %s\n' "$(printf '%s\n' "$missing" | paste -sd' ')"
            fi
            everywhere="$everywhere$missing
"
        done
        # A variant missing from all three is the one this section was built to name: a question
        # the boundary answers and no window on any toolkit puts in front of a reader.
        missing=$(printf '%s' "$everywhere" | grep -v '^$' | sort | uniq -c | awk '$1 == 3 {print $2}')
        if [ -n "$missing" ]; then
            printf '             NO WINDOW asks for: %s\n' "$(printf '%s\n' "$missing" | paste -sd' ')"
        else
            printf '             every %s reaches at least one window\n' "$kind"
        fi
        printf '%s' "$everywhere" | grep -v '^$' | sed "s/^/$kind:/" >> "$sorted"
    done
    say_the_reading "$sorted"
    rm -f "$sorted"
}

# The reading beside the count, checked in both directions.
#
# `$1` holds one `Kind:Variant` line per host that does not reach it, so a variant three windows
# miss appears three times and the count of them is printed: *which* windows is what turns a
# reason into a claim somebody can check.
say_the_reading() {
    local unreached line variant hosts verdict why
    unreached=$(sort -u "$1")
    printf '\nthe reading — which of those are debts, and why (ADR 0603, doc/todo/30)\n'
    while IFS= read -r variant; do
        [ -n "$variant" ] || continue
        hosts=$(grep -c "^$variant\$" "$1")
        line=$(reading | grep -F "$variant|" || true)
        if [ -z "$line" ]; then
            printf '  %-28s UNREAD — %s window(s) do not reach it and nothing here says whether\n' \
                "${variant#*:}" "$hosts"
            printf '  %-28s that is a debt. This round owes a reading, in this table.\n' ""
            continue
        fi
        verdict=$(printf '%s' "$line" | cut -d'|' -f2)
        why=$(printf '%s' "$line" | cut -d'|' -f3)
        printf '  %-18s %-2s %s\n' "${variant#*:}" "$hosts" "$verdict"
        printf '%s\n' "$why" | fold -s -w 84 | sed -e 's/[[:space:]]*$//' -e 's/^/                        /'
    done <<EOF
$unreached
EOF
    # And the other direction: a reason kept for something every window now reaches is a sentence
    # about a debt somebody closed, which is exactly how a document goes stale while a count stays
    # right. The round that closes one deletes its line, and this is what says it did not.
    reading | cut -d'|' -f1 | while IFS= read -r variant; do
        [ -n "$variant" ] || continue
        grep -qx -- "$variant" "$1" && continue
        printf '  %-18s SPENT — every window reaches it now, so this reason has outlived it\n' \
            "${variant#*:}"
    done
}

# What a person can actually run, and which commit it is. The main checkout's `target/` and never
# this tree's: a worktree's `target/` is nobody's, and the main checkout's is where
# `doc/running-the-viewer.md` sends a person. `tools/batch.sh install` fills it at a batch boundary
# and writes `target/installed-from` beside the files — the commit and each file's SHA-256 — so this
# says how far `main` has moved since and whether every file is still the one installed (ADR 1511).
section_binaries() {
    local main record installed
    main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
    record=$main/target/installed-from
    heading "binaries a person can run" "ls -l $main/target/; $record"
    ls -l "$main/target/" 2>/dev/null | grep -vE '^total|^d' || printf 'nothing installed\n'
    if [ ! -r "$record" ]; then
        printf '\nno %s — nothing there was installed by tools/batch.sh install, so no commit names it\n' "$record"
        return 0
    fi
    installed=$(sed -n 's/^# commit //p' "$record" | head -1)
    printf '\n'
    sed -n 's/^# //p' "$record"
    if git cat-file -e "$installed^{commit}" 2>/dev/null; then
        printf 'main is %s commit(s) past it\n' "$(git rev-list --count "$installed..main" 2>/dev/null)"
    else
        printf 'the commit it names is not in this repository\n'
    fi
    if (cd "$main/target" && grep -v '^#' "$record" | sha256sum --quiet -c - 2>/dev/null); then
        printf 'every file it lists is the one installed\n'
    else
        printf 'a file it lists has changed or gone since it was installed (above)\n'
    fi
}

# The disk the builds fill, read-only (ADR 1500): the round's own build directory and the root it
# sits in, every directory under that root with its profiles, the main checkout's directory beside
# the worktree's, `mbx`'s cache against its budget, the free space where the builds and the
# checkout live, and `scratchpad/`. `doc/environment.md`'s build-directory entry says what to prune
# when, written as the commands; this section prunes nothing.
section_disk() {
    heading "the disk: build directories, mbx, free space, scratchpad" "du -sh; df -h"
    # Asked for rather than written down: a worktree round has a `target-dir` of its own, and the
    # literal path this used to carry reported the *main* tree's directory from inside every one of
    # them (trap 15). `tools/round.sh` has derived it all along.
    local built root main main_built dir profile cache ceiling
    built=$(cargo metadata --no-deps --format-version 1 2>/dev/null |
            grep -oE '"target_directory":"[^"]+"' | head -1 | cut -d'"' -f4)
    [ -n "$built" ] || built=target
    printf 'this tree builds in   %s\n' "$built"
    du -sh "$built" 2>/dev/null
    du -sh "$built/tmp/pdfref-cache" 2>/dev/null
    # The main checkout's directory is read from the configuration Cargo would read there — its own
    # `.cargo/config.toml`, else this user's — rather than by running `cargo` in the owner's checkout.
    main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir 2>/dev/null)")
    if [ -n "$main" ] && [ "$main" != "$root_of_tree" ]; then
        main_built=
        for config in "$main/.cargo/config.toml" "$HOME/.cargo/config.toml"; do
            [ -r "$config" ] || continue
            main_built=$(sed -nE 's/^ *target-dir *= *"([^"]+)".*/\1/p' "$config" | head -1)
            [ -n "$main_built" ] && break
        done
        [ -n "$main_built" ] || main_built=$main/target
        printf 'the main checkout     %s builds in %s\n' "$main" "$main_built"
    fi
    # And the root all of them sit in, because that is what `doc/todo/02` §5a's hundred gigabytes
    # is about. The round's own line above stays — from a worktree it answers "what did I build",
    # which reads, wrongly, as an answer to "is the disk full" when the root is not beside it
    # (ADR 0752). The root is the parent of the round's own directory, a convention rather than a
    # derivation, so it is printed only when the build directory sits outside the checkout and the
    # parent holds more than the one directory. Each directory under it is printed with its
    # profiles and the day it was last written, so a directory no live tree builds in is legible as
    # one; `tools/worktree.sh list` says whose each is.
    root=$(dirname "$built")
    if [ "$root" != "." ] && [ "$root" != "$root_of_tree" ] &&
       [ "$(find "$root" -maxdepth 1 -mindepth 1 2>/dev/null | wc -l)" -gt 1 ]; then
        printf '\nthe root, and each directory under it (last written on the date shown):\n'
        du -sh "$root" 2>/dev/null
        for dir in "$root"/*/; do
            dir=${dir%/}
            printf '  %-7s %s  %s\n' "$(du -sh "$dir" 2>/dev/null | cut -f1)" \
                "$(find "$dir" -maxdepth 2 -printf '%TF\n' 2>/dev/null | sort | tail -1)" "$dir"
            for profile in debug release gates tmp; do
                [ -d "$dir/$profile" ] || continue
                printf '  %9s %-7s %s\n' '' "$(du -sh "$dir/$profile" 2>/dev/null | cut -f1)" "$profile"
            done
        done
    fi
    # `mbx` evicts by age once `~/.cache/mbx` reaches its budget, so a full cache is a cache that is
    # forgetting (ADR 1463, ADR 8990). Read off the disk rather than out of `mbx cache stats`: the
    # directory is `MBX_CACHE_DIR` or the default, the budget is `MBX_GC_MAX_TOTAL_SIZE` or the
    # configuration file's `gc.max_total_size`, and `mbx`'s default when neither is set is a share of
    # the disk, which a shell script does not derive. Printed where `mbx` is installed or its
    # directory exists.
    cache=${MBX_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/mbx}
    if command -v mbx >/dev/null 2>&1 || [ -d "$cache" ]; then
        ceiling=${MBX_GC_MAX_TOTAL_SIZE:-$(sed -nE 's/^ *max_total_size *= *"([^"]+)".*/\1/p' \
            "${XDG_CONFIG_HOME:-$HOME/.config}/mbx/config.toml" 2>/dev/null | head -1)}
        printf '\nmbx: %s in %s, budget %s\n' "$(du -sh "$cache" 2>/dev/null | cut -f1)" \
            "$cache" "${ceiling:-a share of the cache disk, the default}"
    fi
    printf '\nfree space (one line each, so two paths on one filesystem read as such):\n'
    for dir in "$HOME" "${main:-$root_of_tree}"; do
        printf '  %-32s %s\n' "$dir" "$(df -h --output=avail,size,pcent,target "$dir" 2>/dev/null |
            sed -n '2{s/^ *//;s/  */ /g;s/^\([^ ]*\) \([^ ]*\) \([^ ]*\) \(.*\)/\1 free of \2 (\3 used) on \4/;p}')"
    done
    printf '\nscratchpad: %s\n' "$(du -sh scratchpad 2>/dev/null | cut -f1)"
}

section_questions() {
    run "questions (the owner's word, and what each answer left open)" \
        '^doc/questions/ holds|^  A[0-9]|^owed by ' \
        cargo test -q -p conformance --test questions -- --nocapture
}

# Every bound in the tree, printed beside the population or the figure it bounds, off one run
# (ADR 1075, ADR 1081). It answers the question no single gate can: **is any gate about to stop
# being able to fire** — a ceiling drifted above its population, a floor below it, a named
# population that moved, a band a figure is creeping toward the edge of.
#
# **A composed section**: every line it runs is a line another section already runs, with the
# ratchet table kept instead of that gate's own summary, so it is not in `all` — a full run pays
# for these walks once. It is the most expensive thing here that is not `oracle`, because the
# bounds are spread over eight gates and two of them read a reference renderer.
#
# **The population is derived, because a hand-written list of gate files is trap 25's shape** —
# ADR 1075's own tier-1 check found three files carrying bounds nobody had listed. Every tracked
# test file under `crates/` or `tools/` that calls into `gate-ratchet` is a line here, and *how*
# to run it comes from `doc/todo/02` §2, which owns the sequence: a gate the sequence runs under
# `--release` is run under `--release` and this script states no second opinion about it. The
# tier-1 check goes first, because its own line says how many bounds are routed through the
# crate, which is the count the table below has to fill.
section_ratchets() {
    # The command is assembled through a variable on purpose: `state_sections.rs` reads every
    # `cargo test` line in this script as a gate line, and a loop written literally would tell it
    # this script runs a gate called `"$package"`.
    local cargo=cargo file line package target profile ignored builds
    run "bounds routed through gate-ratchet (the count the table below has to fill)" \
        '^ratchets: ' \
        "$cargo" test -p conformance --test ratchets -- --nocapture
    for file in $(git ls-files 'crates/*/tests/*.rs' 'tools/*/tests/*.rs' |
        awk -F/ 'NF == 4' | xargs grep -l 'gate_ratchet::' | sort); do
        package=$(printf '%s\n' "$file" | cut -d/ -f2)
        target=$(basename "$file" .rs)
        [ "$package/$target" = conformance/ratchets ] && continue
        line=$(grep -E "^cargo test .*-p +$package .*--test +$target " doc/todo/02-every-round.md | head -1)
        profile=$(printf '%s\n' "$line" | grep -oE -- '--profile [a-z]+|--release')
        # `--ignored` and not `--include-ignored`, from the sequence's own line. The difference is
        # not cosmetic: `save_round_trip.rs` holds an ignored corpus walk *and* an unignored
        # single-document check over the same document in the same temporary directory, and
        # libtest runs the two in parallel threads — one deletes the file the other's `mupdf` is
        # reading, and the gate fails naming a document that is fine.
        ignored=$(printf '%s\n' "$line" | grep -oE -- '--ignored')
        [ -z "$profile" ] &&
            printf 'doc/todo/02 §2 names no line for %s --test %s, so it runs under the default profile\n' \
                "$package" "$target"
        # A test that asks `Reference::Hayro` spawns `pdfref-hayro`, so its walk builds it beside the
        # worker, as `section_oracle`'s does.
        builds=()
        grep -q 'Reference::Hayro' "$file" && builds=(--build "${profile:+$profile }-p hayro-compare --bin pdfref-hayro")
        # A `clock` walk each, alone on both lanes: the loop's population holds gates whose verdict is
        # a time (`tools/batch.sh`'s `clock_gates`), it is derived rather than listed, and a composed
        # section nobody runs beside the merge pays nothing for running alone.
        run "$package --test $target" '^ratchet: ' \
            walk clock "${builds[@]}" -- "$cargo" test $profile -p "$package" --test "$target" -- $ignored --nocapture
    done
}

all="ledger departures flags names cited last-sentences navigation superlatives gods comments prose conformance docs annex-o governing questions records counts fuzz main-checkout gates-cost batches drive traps hosts windows binaries disk oracle-held fuzz-stale tests corpus golden ahead ahead-strips oracle text selection accessibility quorra fixed transform writer archive vfs confined launch confined-path toolkit-launch frame turn heavy dates xmp scripts save actions on-disk jpeg2000 instruments"
quick="ledger departures flags names cited last-sentences navigation superlatives gods comments prose conformance docs annex-o governing questions records counts fuzz main-checkout gates-cost batches drive traps hosts windows binaries disk oracle-held instruments"

# Sections another section already runs. Not in `all`, because a full run pays for every line
# they run — `ratchets` through the gates it composes, `remedies` inside `archive` — and named by
# `--list`, because a section a reader cannot discover is a section nobody runs.
composed="ratchets remedies frontier"

# The round a walk's lock line names (`walk` above); `-`, the wrapper's own default, where none is
# given.
walk_round=-
if [ "${1-}" = --round ]; then
    walk_round=${2:?--round takes the session number}
    shift 2
fi

case ${1-} in
--list) printf '%s\n' $all $composed; exit 0 ;;
--walk-worker) shift; walk_worker "$@"; exit 0 ;;
--batch-figures) batch_figures; exit 0 ;;
--outside-paths) outside_paths; exit 0 ;;
# A test run's output on standard input: exit 0 where it judged nothing and failed nothing else.
--judged-nothing) judged_nothing; exit $? ;;
# One `run` of a command, exiting as the script would after it: how
# `tools/conformance/tests/state_sections.rs` asks what a run that judged nothing becomes (ADR
# 3958, ADR 8101).
--run-one)
    shift
    run "${1:?--run-one takes a title}" "${2:?and a filter}" "${@:4}"
    [ "$status" -eq 0 ] && [ "$not_judged" -eq 1 ] && status=3
    exit "$status"
    ;;
esac

case ${1-all} in
all) sections=$all ;;
quick) sections=$quick ;;
*) sections=$* ;;
esac

for section in $sections; do
    case $section in
    ledger) section_ledger ;;
    departures) section_departures ;;
    flags) section_flags ;;
    names) section_names ;;
    cited) section_cited ;;
    last-sentences) section_last_sentences ;;
    navigation) section_navigation ;;
    comments) section_comments ;;
    superlatives) section_superlatives ;;
    gods) section_gods ;;
    prose) section_prose ;;
    frontier) section_frontier ;;
    conformance) section_conformance ;;
    docs) section_docs ;;
    tests) section_tests ;;
    corpus) section_corpus ;;
    golden) section_golden ;;
    ahead) section_ahead ;;
    ahead-strips) section_ahead_strips ;;
    oracle) section_oracle ;;
    oracle-held) section_oracle_held ;;
    text) section_text ;;
    selection) section_selection ;;
    accessibility) section_accessibility ;;
    quorra) section_quorra ;;
    fixed) section_fixed ;;
    transform) section_transform ;;
    writer) section_writer ;;
    vfs) section_vfs ;;
    launch) section_launch ;;
    confined-path) section_confined_path ;;
    toolkit-launch) section_toolkit_launch ;;
    frame) section_frame ;;
    turn) section_turn ;;
    heavy) section_heavy ;;
    dates) section_dates ;;
    xmp) section_xmp ;;
    scripts) section_scripts ;;
    save) section_save ;;
    actions) section_actions ;;
    on-disk) section_on_disk ;;
    archive) section_archive ;;
    confined) section_confined ;;
    jpeg2000) section_jpeg2000 ;;
    annex-o) section_annex_o ;;
    governing) section_governing ;;
    questions) section_questions ;;
    records) section_records ;;
    counts) section_counts ;;
    batches) section_batches ;;
    drive) section_drive ;;
    fuzz) section_fuzz ;;
    fuzz-stale) section_fuzz_stale ;;
    main-checkout) section_main_checkout ;;
    gates-cost) section_gates_cost ;;
    traps) section_traps ;;
    instruments) section_instruments ;;
    hosts) section_hosts ;;
    windows) section_windows ;;
    binaries) section_binaries ;;
    disk) section_disk ;;
    ratchets) section_ratchets ;;
    remedies) section_remedies ;;
    *)
        printf 'no such section: %s (tools/state.sh --list)\n' "$section" >&2
        status=1
        ;;
    esac
done

[ "$status" -eq 0 ] && [ "$not_judged" -eq 1 ] && status=3
exit $status
