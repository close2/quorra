# 10484 — A lock holds up the write that needs it, and nothing else

Status: accepted. Session 3389. Review 3208 finding B15. Extends ADR 4207.

## Context

A commit takes an exclusive lock on the document, and it waited for it without end while it held the mount's own lock. Any program that locked
the document stopped every listing and read of the mount.

## Decision

1. **The lock is asked for, not waited in.** A commit that does not get it at once has written nothing.
2. **The mount's lock is let go while the write waits**, and only then. Afterwards the document is asked again what it is. If it moved, the write is
   decided again by the rules every write has. A deletion is not decided again: a listing in between may have given the name to another page.
3. **The wait is `Config::lock_wait`, ten seconds**, for one close, however often it has to begin again. Then the write is refused as `EBUSY`, and the
   sentence names the lock and the time. The number is chosen: a save takes less, and a person watching a copy does not wait longer.
4. **The Linux mount answers eight of the kernel's questions at once.** With one, a close that waits is a mount that stands still.

What is written while a close waits is filed by the next close, and a second close of the same file files nothing twice.

## Consequences

On Windows a program that locks the whole document also stops others from reading it. That is the system's lock, and the mount can only say it.
