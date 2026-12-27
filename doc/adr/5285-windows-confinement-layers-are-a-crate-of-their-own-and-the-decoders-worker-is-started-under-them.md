# 5285 — Windows' confinement layers are a crate of their own, and the decoder's worker is started under them

> **Amended by ADR 10614**: a worker has the system's environment and directory.

Session 2635. Status: **accepted and built** (`crates/windows-sandbox`, `pdf_sandbox::lockdown`'s
Windows start in `src/windows_start.rs` and read-back in `src/lockdown_windows.rs`,
`print-windows`' `abi::confine`). ADRs 0194, 4521, 4522, 5078, 5079, 5157, 5159, 5197, 5221;
`doc/todo/35` option 1.

## Context

`pdf-sandbox`'s worker on Windows ran with nothing but the process boundary (ADR 0194). The print
worker had every layer Windows offers a starter: a job object's committed-memory ceiling (ADR
5078), win32k's system calls refused at creation (ADR 5157), an `AppContainer` with no capability
(ADR 5159) and a restricted token made one with the container's (ADR 5221), each read back from
inside (ADR 5079). Its calls were `print-windows`' `abi/confine.rs`, an `unsafe` module.

Three constraints decide where the shared layers can live:

- `pdf-sandbox` reads untrusted bytes and is `#![forbid(unsafe_code)]`; that is not negotiable.
- `pdf-sandbox` cannot depend on `print-windows`: `print-windows` reads a document through
  `pdf-model`, which depends on `pdf-sandbox`. The raw calls cannot stay in `print-windows` and be
  reached from the decoder.
- Two copies of one set of foreign calls is two places a contract can drift.

macOS met the same question in ADR 4522: its two calls are `darwin-sandbox`, a crate whose root
denies `unsafe` and whose one platform module lifts it, reading no PDF byte.

## Decision

1. **`windows-sandbox` is that crate for Windows**, a sibling of `darwin-sandbox`: the calls of
   `print-windows`' `abi/confine.rs` moved into its `windows` module unchanged but for their error
   type (`CallError`, which `print-windows` converts into its own `Error::Call`), and three added
   for the decoder — `process_id`, `exited` (a wait of no length) and `job_memory_ceiling`, the
   ceiling of the job a process is in, read from inside it. The device-context probe takes its
   driver, so the print worker asks `WINSPOOL` and a test asks `DISPLAY`. It is the eighth name on
   `crates/viewer-qt/tests/unsafe_position.rs`'s list of crates that lift the denial; it reads no
   PDF byte. `print-windows`' `abi::confine` is its face in that crate's error type and makes no
   call of its own; `tests/unsafe_position.rs` counts 46 `unsafe fn` and 10 blocks there now.
2. **The decoder's worker is created under the same layers**, by `pdf-sandbox` through that crate,
   with its profile's ceiling — the gigabyte, or the one a whole decode's budget states (ADR 1333) —
   as the job's per-process committed-memory ceiling. The container is asked for only where the
   program's own access-control list lets a container run it (ADR 5197), so a worker beside an
   ungranted program starts without it and says so rather than failing every decode. The container
   is `quorra-sandbox-worker`. A process already in a container can start no worker at all — it may
   make no pipe — so the print worker decodes in itself (ADR 5289).
3. **The worker reads each layer back** before it reads a byte (`lockdown_windows`), and greets with
   what the system answered, never with what was asked (ADR 5079). A read that fails reads as the
   layer missing.
4. **Each refused thing has a probe pair** in `tests/confinement_windows.rs`: the test binary started
   as a worker is (`lockdown::run_as_a_worker`, the start the decoder gets) and as an ordinary process,
   the second the control. A file of this user's opened, a loopback connection, a device context, a
   privilege enabled, a commit past the ceiling. On Linux and macOS a probe confines itself; on
   Windows only the starter can, so the probe is started.

## Consequences

- `pdf_sandbox::lockdown::ENFORCED_BY_THIS_BUILD` stays false on Windows and now says why: it asks
  whether every worker confines itself, and a Windows worker cannot — its layers are its starter's,
  and only the decoder's starter lays them on. Whether the container holds depends on the
  installation, so `quorra`'s startup sentence on Windows names the layers the decoder's worker gets
  and the condition the container needs, and the worker's greeting says which held.
- A worker's standard error is a pipe on Windows, copied to this process's on a thread, because the
  handle list the worker is created with names only its three pipes.
- Every other worker `pdf-sandbox`'s `lockdown` serves (the interpreter's, the script's, the
  media's, the transform's) is still started unconfined on Windows; each reads its layers back and
  so reports none. Confining them is the same start with their own ceilings, and `doc/todo/35`
  carries it.
- The start's cost is measured by `examples/worker_start.rs` (ADR 5287).
