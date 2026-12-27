# 5159 — The print worker runs in an AppContainer with no capability

> **Amended by ADR 10616**: a print worker that is not in its container is ended, not only reported.

Session 2619. Status: **accepted and built** (`abi::confine`, `confined::Container`,
`examples/confinement_worker.rs`). RFC 0017 section 4.4; `doc/todo/35` phase 4; ADRs 5081, 5157.

## Context

ADR 5081 named the next layer: the job object bounds memory and the policy refuses win32k, but the
worker could still open any file the user can and any socket. Microsoft's AppContainer isolation
(<https://learn.microsoft.com/windows/win32/secauthz/appcontainer-isolation>): "Access to files,
registry, and other resources is restricted", network access "can be granted by capabilities", and
"Inter-process communication with other processes is restricted".

## Decision

1. **The broker starts the worker in the AppContainer `quorra-print-worker` with no capability**:
   `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES` beside ADR 5157's attributes, naming the
   container's SID and an empty capability list. The profile is made once by
   `CreateAppContainerProfile` (or found by `DeriveAppContainerSidFromAppContainerName`) and kept,
   so every worker starts in the same container.
2. **The worker reads `TokenIsAppContainer` from its own token** (`Container::as_started`), the
   hello carries it, and `Installed` says the file system and the network are closed only where it
   reads true.
3. **The worker's program must be readable by the container.** An AppContainer reads what
   `ALL APPLICATION PACKAGES` (`S-1-15-2-1`) may read; an installer grants it read and execute on
   the program's directory. CI grants it on `target/release` and its parents.

## Consequences

- Tested on CI by `confinement_worker`: inside the container it opens a file the broker made in its
  temporary directory and connects to the broker's listener on 127.0.0.1; run 48135688472 refused
  both and gave both to the controls without a container (ADR 5160). The file is refused with
  access denied; the loopback connection is not answered and times out, which is how an
  AppContainer without `internetClient` or a loopback exemption meets 127.0.0.1.
- A restricted token is the layer after this one (`doc/todo/35`).
