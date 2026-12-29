# 11174 — One process at a time makes a container's profile

Status: **accepted and built** (`crates/windows-sandbox/src/windows.rs`, `Turn`). Replaces point 1 of [5391](5391-a-container-s-profile-is-found-and-made-one-at-a-time.md);
its point 2 stands.

## Context

A confined worker on Windows starts in an `AppContainer`, whose profile the first worker makes. ADR 5391 found that a profile being made by one call is seen half made by another, and put a lock
of the process around the look and the make. Two processes it left to a second look after a failed make.

On CI two tests of `print-windows`, each starting the print program, met there: one program's `CreateAppContainerProfile` answered "The environment is incorrect" and the second look found nothing yet;
the other found the profile while it was being made, and `CreateProcessAsUserW` answered that it cannot find the file. No second look helps the second one, which never failed to look. A person who
starts two print jobs after an install starts the same two programs.

## Decision

1. **The turn is a named mutex**, `Local\quorra-container-<the container's name>`, taken before the look and given on after the make. It holds threads of one process apart as well, so the lock of
   the process is gone.
2. **It is waited for ten seconds and no longer.** A make takes tens of milliseconds. After ten seconds, or where the system refuses the mutex, the worker is tried without a turn.
3. **A mutex left by a process that ended is a turn like another**: the profile is looked for afresh.

## Consequences

Every start of a confined worker makes and closes one mutex. The turn is one for a session: the same person signed in twice at once, or a program run as administrator beside one that is not, may
still meet, and has ADR 5391's second look.

`started_together` starts eight processes at a word, six times, each time in a container nobody has made. On a Windows 11 notebook it failed on every run without the turn and passed on every run with it.

## Refused

*Trying again after a failure*: the process that finds a half made profile fails later and elsewhere, with an error that has other causes too.
*A profile made by the install*: the program also runs without one.
