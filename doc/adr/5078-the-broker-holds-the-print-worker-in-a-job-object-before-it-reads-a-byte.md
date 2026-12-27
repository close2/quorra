# 5078 — The broker holds the print worker in a job object before it is sent a byte

> **Amended by ADR 10610**: the print worker's job object also holds a budget of processor time.

Session 2609. Status: **accepted and built** (`print-windows`' `abi::confine::hold`, `peak`;
`confined::Confined::start`). RFC 0017 section 4.4; ADRs 4521, 5077.

## Context

RFC 0017 section 4.4 names `JOB_OBJECT_LIMIT_PROCESS_MEMORY` for the worker's ceiling. Microsoft's
documentation (<https://learn.microsoft.com/windows/win32/procthread/job-objects>, and the pages of
`JOBOBJECT_EXTENDED_LIMIT_INFORMATION`, `JOBOBJECT_BASIC_LIMIT_INFORMATION` and
`AssignProcessToJobObject`) states: `ProcessMemoryLimit` "specifies the limit for the virtual memory
that can be committed by a process"; "Memory operations performed by a process associated with a
job that has a memory limit are subject to the memory limit", and those before the association
are not examined; `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` "Causes all processes associated with the
job to terminate when the last handle to the job is closed"; a child is associated with its
parent's job by default.

## Decision

1. **The worker is started by `std::process::Command` and assigned afterwards**, not created
   suspended: it reads nothing but its standard input, and the broker writes to it only once
   `AssignProcessToJobObject` has succeeded. A failed assignment ends the worker unread
   (`ConfinedError::Held`), never runs it unheld. This keeps the `abi` to four calls and no
   `CreateProcessW` — the `AppContainer` step (ADR 5081) will need its own.
2. **Limits**: `JOB_OBJECT_LIMIT_PROCESS_MEMORY` at `confined::MEMORY_CEILING`, 5 GiB — the
   confined interpreter's 4 GiB (`pdf_sandbox::INTERPRETER_ADDRESS_SPACE_LIMIT`) and one more for a
   package at the default 512 MB budget held while it is written out; `KILL_ON_JOB_CLOSE`, so no
   worker outlives its broker; `DIE_ON_UNHANDLED_EXCEPTION`, so a crash is read at once. No active
   process limit: the worker's decoders (`pdf-sandbox`) are its children and share the job and its
   per-process ceiling.
3. **A death is said with the job's `PeakProcessMemoryUsed`** beside the ceiling.

## Consequences

- Tested on CI's `windows-latest` by `examples/confinement_probe.rs`: in a 256 MiB job a worker is
  refused 512 MiB and given 16 MiB. Not testable on this VM (no Windows, no Wine).
- The ceiling is on committed memory, not address space; it is the bound Windows enforces at the
  allocation, as Linux's `RLIMIT_AS` is, rather than macOS's watched footprint (ADR 4521).
