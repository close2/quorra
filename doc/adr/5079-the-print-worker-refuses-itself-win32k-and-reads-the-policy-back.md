# 5079 — The print worker refuses itself win32k, and reads the policy back

> **Amended by ADR 10616**: a print worker whose policy does not read back as refused is ended.

Session 2609. Status: **accepted and built** (`abi::confine::disallow_win32k`,
`confined::Win32k::lock_down`). RFC 0017 section 4.4; ADRs 4521, 5077.

## Context

`PROCESS_MITIGATION_SYSTEM_CALL_DISABLE_POLICY`'s `DisallowWin32kSystemCalls`: "When set to 1, the
process is not permitted to perform GUI system calls"
(<https://learn.microsoft.com/windows/win32/api/winnt/ns-winnt-process_mitigation_system_call_disable_policy>).
`SetProcessMitigationPolicy`'s `ProcessSystemCallDisablePolicy` "Disables the ability to use
NTUser/GDI functions at the lowest layer". The policy can also be given at creation
(`PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY`), but then a program importing `user32.dll` — which
`quorra-print` does, statically, for its dialog and question — fails to load.

## Decision

1. **The worker sets the policy on itself**, first, before it greets its broker or reads a byte of
   the document — the place Linux installs seccomp and macOS enters Seatbelt (ADR 4521).
2. **It reads the policy back** with `GetProcessMitigationPolicy`; a policy the system accepted
   and does not report set is `Win32k::NotRefused`, with the reason, and the report's confinement
   line says win32k is not refused. The hello carries the state, so the broker's line is the
   worker's own reading.

## Consequences

- Tested on CI by `examples/confinement_probe.rs`: under the policy `CreateDCW` on "Microsoft Print
  to PDF" (through `takes_png`) is refused, and the control worker without it is given a device
  context. Whether the system takes the policy at run time in a process that loaded `user32.dll` is
  the probe's first answer; if it does not, the line says so on every run until the worker is a
  program of its own that does not import it (`doc/todo/35`).
