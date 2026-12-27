# 5197 — The install grants the print worker's AppContainer, and the broker reads the grant first

> **Amended by ADR 10612**: the grant is on each shipped worker by name, not on the folder, and is made again after each unpacking.

Session 2624. Status: **accepted and built** (`quorra-print --install`, `confined::container_may_run`,
`abi::confine::container_may_run`, the Windows snapshot's `quorra-print` and its README). RFC 0017
section 4.4; `doc/todo/35`'s printer item 1; ADRs 2374, 5159, 5160.

## Context

ADR 5160 left the default on one condition: an `AppContainer` starts only a program that
`ALL APPLICATION PACKAGES` (`S-1-15-2-1`) or the container itself may read and execute, CI granted
that by hand, and nothing a person installs did. This project installs nothing on Windows: it ships
an unpacked, unsigned folder in a zip (ADR 2374; an MSIX waits on Q636's signing). A zip carries no
access-control entries, and a folder unpacked into a person's profile inherits the profile's, which
name the user, `SYSTEM` and the administrators and no package. `quorra-print` was not in the
Windows snapshot at all.

## Decision

1. **The grant is the program's own step**: `quorra-print --install` runs Windows' `icacls`
   (from `%SystemRoot%\System32`, never from `PATH`) on the folder that holds it, granting
   `*S-1-15-2-1:(OI)(CI)(RX)`: read and execute, inherited by every file in the folder, those there
   now and those a later unpacking replaces. The folder is the reader's own, so no elevation is
   asked for, and nothing outside it changes. It then reads the grant back with the check of
   point 2 and says both; its status is 0 where the worker may start, 7 where the grant was not
   made or does not read back, 2 on another system. `icacls` rather than `SetEntriesInAclW` and
   `SetNamedSecurityInfoW`: the same effect with no `unsafe` function, and the command CI used
   since ADR 5159, so the step CI takes and the step a person takes are one.
2. **The broker reads the grant before it creates anything**: `container_may_run` reads the
   worker's (and, where it is beside it, `pdf-sandbox-worker`'s) own discretionary access-control
   list and decides each right the way the system reads a list in canonical order — the first
   entry naming a right decides it — over the entries for `S-1-15-2-1` and the container's own SID
   only, since a container is matched by no other group (an `Everyone` entry does not reach it).
   Generic rights are mapped as `winnt.h`'s file mapping does; an inherit-only entry is skipped; a
   null list grants everything. Where read and execute are not both granted, the job stops with
   status 3 before a process exists, naming the container, the program, the SID, `--install`
   and `--unconfined`. The system's own answer, `CreateProcessW`'s access denied, says no reason.
3. **The Windows snapshot ships `quorra-print` and `quorra-print-worker`**, its MANIFEST describes
   both, and its README says the one step: `quorra-print.exe --install` once in the unpacked folder.
4. **No grant on the parents.** CI granted every folder above `target/release` traverse; a test
   on the Windows 11 notebook started the worker from a folder under the user's profile, whose
   parents grant no package anything, once the folder alone was granted (record 2624): an
   `AppContainer` token holds `SeChangeNotifyPrivilege`, which bypasses the traverse check.

## Consequences

- CI's `print-windows` job makes the grant with `--install` right after its build, so every print
  in it goes through the worker, and its confinement step copies the two programs into a folder
  that grants no package, expects the refusal by name and status 3, then `--install` and a run.
- An install under Program Files (an MSIX, or a future installer) is granted by the system's own
  entries, and `--install` there is not needed; it would ask for elevation, which it does not do.
