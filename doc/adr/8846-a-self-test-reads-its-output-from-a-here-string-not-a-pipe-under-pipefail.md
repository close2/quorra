# 8846 — A self-test reads its output from a here-string, not a pipe under `pipefail`

Session 3081. Status: **accepted, built** (`tools/wait.sh`'s `self_test`, its `check`). ADRs 1976,
2025, 3134, 3151 (the self-test's cases), 4998, 5014, 5070, 7885 (a flake is a defect).

## The failure

`conformance::wait::the_waiters_self_test_holds` failed once, at a load near 300, in round 3078's
gate rerun, and passed alone. The case it named was "and it is still queued at the wait after it":
status 75, as wanted, and an output holding `queued for the heavy-walk lock`, as wanted — and still
`FAIL`.

## The cause

`check` asked `printf '%s\n' "$4" | grep -q -E -- "$5"`, and `wait.sh` runs under `set -o pipefail`.
Bash's `printf` writes its output a line a call (`strace` shows two `write`s for two lines), and
`grep -q` exits at its first match. Where the match is on the first line and the reader runs between
the writer's two calls, the writer's second `write` meets a closed pipe, takes SIGPIPE, and the
pipeline's status is 141: the case fails on an output that matched. The failing case is the one
whose match is on the first of two lines. A loaded machine is what puts the reader between the two
writes, so the flake's rate is the load's.

Reproduced with the writer pinned to a core holding a hundred busy loops and `grep` on an idle one:
2 failures in 400 runs. Shown deterministically with an output longer than a pipe's buffer and the
match on its first line: the pipe fails 20 times in 20, every one with status 141.

## The decision

`check` hands `grep` the output as a here-string, `grep -q -E -- "$5" <<< "$4"`. There is no pipeline,
so `pipefail` has nothing to judge but `grep`'s own status, and when `grep` stops reading decides
nothing. The same deterministic case passes 20 times in 20. The case's claim was never a time, and
now its check depends on none.

## Found, not changed

The construction is in three places in `tools/batch.sh` (`set -euo pipefail`; lines 340, 353 and
844) and one in `tools/state.sh` (line 1742). Each matches an output of a test run or a list read
back, so each can misjudge in the same way on a long or a slowly written value. They are outside
this round's files, and are recorded for the round that owns them.
