# 7573 — A lock the caller took is not handed on, and a holder outside any walk is named

Session 2921. Status: **accepted** and **built**. Amends ADR 1674 section 3's "a bare `flock` round a
command hands the descriptor down as it always did; that is the caller's lock", and ADR 1659's
holder word. Supersedes nothing.
Context: ADRs 1646, 1659, 1674; trap 131.
Code: `tools/bounded.sh` (`held_lock_fds`, `lock_holders`, `inside_a_walk`, `lock_holder`,
`lock_queued`, `without_lanes`, the command's subshell's marker, self-test cases 8a and 8b).
Tests: `tools/conformance/tests/bounded.rs` (`the_bounded_wrappers_self_test_holds`).

## 1. What the open door cost

ADR 1674 closed the lanes' descriptors in the command, and recognised a bare `flock` above the
wrapper only where its file was the wrapper's own lock. The orchestration's briefs had walks take a
lock file of their own, `walk.lock`, with a bare `flock` around a `--lock` run of `cargo test`. That
descriptor was no lane, so it reached `cargo`, and the `sccache` server the build
started held `walk.lock` from 02:10 to 05:06 UTC on 2026-12-15, while two rounds' walks, an archive
corpus run and a merge's recheck queued behind it. The queue's line said `behind unknown`:
`/proc/locks` keeps the pid that *took* a `flock` lock, here the `flock` that had exited, and no
wrapper had written a `.holder` file. Reading it took `fuser -v` by hand.

## 2. Decision

- **The command runs with every lock-holding descriptor closed, whatever the file.** A descriptor
  holds a lock where the kernel lists one under its `/proc/<pid>/fdinfo/<n>` — `FLOCK`, or `OFDLCK`,
  the same kind of lock taken through `fcntl` — and the kernel lists it there only for the open file
  description that took it. So the test is exact: a descriptor on a lock file the process merely has
  open, as a queued walk has, is not closed, and nothing is matched by name. The caller's process
  still holds the lock for exactly as long as the command runs, because the wrapper runs under it.
  This covers a bare `flock` of the heavy-walk lock with no `--lock`, which handed the descriptor down
  before as well.
- **The marker follows the descriptor.** Where the subshell holds a lane — its own, or one handed
  down — it exports `HEAVY_WALK_HELD_BY`, so `--held` inside a bare `flock` of the lock still answers
  yes once the command no longer has the descriptor.
- **The holder's pid is believed only while it holds the lock.** Where neither `/proc/locks` nor a
  `.holder` file names a live holder, the processes that hold it are found by their descriptors (one
  `find -lname` over `/proc/*/fd`, about 35 ms here). One with no `flock` command and no wrapper in its
  parent chain is `held_by_a_process_outside_any_walk:_<pid>_<comm>` on the line, and the queue says
  `held by a process outside any walk: <pid> <comm>` in a sentence of its own the first time it finds
  each, which may be after the walk it queued behind has ended.

**Calibrated** (trap 13), each half taken out of a copy of the wrapper: without the closing, case 8a
fails ("a sleep the command left running kept its caller's flock after the wrapper returned"); without
the search, case 8b fails on `behind unknown`, the incident's own line. `main`'s wrapper leaves the
caller's lock held by the planted daemon in the same probe.

## 3. What stays

A command that means to hand a lock to its children cannot do it through this wrapper; nothing does.
A lock taken by a bare `flock` around anything *but* the wrapper still hands its descriptor down, and
the rule for that is `flock -o` (trap 131). Short-lived helpers the wrapper itself
starts (`ps`, `git`, `python3`) still inherit the caller's descriptor while they run; none outlives
the wrapper. The parent-chain test reads `flock` and `bounded.sh` as a walk, so a shell that locked a
descriptor itself (`exec 9>…; flock 9`) and left it to a child is named as outside, which is true of
the lock if not of the shell's intent.
