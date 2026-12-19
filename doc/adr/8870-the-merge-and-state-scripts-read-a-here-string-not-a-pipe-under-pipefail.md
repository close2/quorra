# 8870 — The merge and state scripts hand `grep -q` a here-string, not a pipe under `pipefail`

Session 3084. Status: **accepted, built** (`tools/batch.sh`'s `run` and its commit's population
check, `tools/state.sh`'s `section_hosts`). ADR 8846 (the construction, found in `tools/wait.sh`, and
the four places it listed as found, not changed); ADRs 1392 (the zero-test check), 7997 (the slow
entries' release).

## The construction

`printf '%s\n' "$value" | grep -q …` under `set -o pipefail` asks two things — whether `grep` matched
and whether `printf` finished writing — and only the first is the question. Bash's `printf` writes a
line a call (`strace` of `printf '%s\n'` over three lines shows three `write`s to the pipe), and
`grep -q` exits at its first match, so a writer with lines still to write after the match takes
SIGPIPE and the pipeline's status is 141: a match judged a miss. The value need not be long; it
needs a match before its last line and a reader scheduled between two writes, which load supplies.

## The four places, each changed

- `tools/batch.sh` `run`, the zero-test check (`! … | grep -qE 'test result: …passed'`): a test run's
  output is long and its first `test result` line comes before every other binary's, so a green
  line was turned into status 98, "ran zero tests".
- `tools/batch.sh` `run`, the corpus walk's slow entries (`… | grep -q '^held by slow entries alone'`):
  a miss skips ADR 7997's release and leaves the gate failed.
- `tools/batch.sh`'s commit, a staged path under the round's scratch directory (a `grep -q` for that
  prefix over the staged list): a miss commits the path the check exists to refuse.
- `tools/state.sh` `section_hosts`, a query carried by an event (`… | grep -qx "$event"`): a miss
  prints the query among those a C caller cannot reach. `state.sh` runs under `set -u -o pipefail`.

Each now reads `grep -q … <<< "$value"`: no pipeline, so `pipefail` judges `grep`'s status alone.
`tools/state.sh`'s `head -1 "$log" | grep -q '^ALL GATES DONE'` is left as it is: `head -1` writes
once, and `grep` cannot exit before that one write has landed.

## Proved

A reproduction of each site, the old line against the new over a value of 200 000 bytes whose match
is on its first line (ADR 8846's deterministic case): the pipe misjudged 20 runs in 20 at each of the
four, the here-string none. `tools/state.sh hosts` prints the same bytes before and after.
`tools/batch.sh` has no self-test of these lines.
