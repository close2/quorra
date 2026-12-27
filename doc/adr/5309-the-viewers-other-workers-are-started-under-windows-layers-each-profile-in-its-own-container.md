# 5309 — The viewer's other workers are started under Windows' layers, each profile in a container of its own

> **Amended by ADR 10612**: `--install` grants each profile's worker by name.

Session 2638. Status: **accepted and built** (`crates/confined-transport/src/host.rs`'s
`Host::start_under`, `crates/pdf-sandbox/src/windows_start.rs`). ADRs 5078, 5157, 5159, 5197,
5221, 5285, 5286, 5287; `doc/todo/35`.

## Context

ADR 5285 put the decoder's worker under the print worker's layers — win32k refused, a restricted
token, an `AppContainer` with no capability where the program's folder grants one, a job object at
its profile's ceiling — and left the viewer's other workers, every one started by
`confined-transport`'s `Host::start`, as ordinary processes on Windows: a script, a sound or movie,
a transform's document and the confined window's page each read with the user's whole account. On
Windows the starter is the only process that can lay these layers on (ADR 5285), so the start is
where the change has to be, and the start had no way to know which ceiling a worker is owed: on
Linux and macOS the worker applies its own profile and reports the ceiling in its greeting, which
on Windows is too late — the job's ceiling has to hold before the first instruction runs.

## Decision

- **`Host::start_under(program, identity, profile, canceller)`** names the profile. On Linux and
  macOS it is `Host::start`, the worker applying that profile itself; on Windows the worker is
  created by `pdf_sandbox::lockdown::start_under` suspended under every layer, its job object at
  `lockdown::ceiling_of(profile)` — the one number per profile every platform already shares — and
  resumed only once held. `Host::start` stays, for the callers not yet moved, and on Windows its
  worker greets with no layer, which `Confinement::shortfall` names.
- **Each profile has a container of its own** (`lockdown::container_for`): the decoder's
  `quorra-sandbox-worker`, and `quorra-interpreter-worker`, `quorra-script-worker` and
  `quorra-media-worker`. Processes in one container share its object namespace, and a script
  worker has no reason to reach a decoder's; the grant `quorra-print --install` gives a folder is
  `ALL APPLICATION PACKAGES`', so a separate container costs no separate grant. Each profile is
  made once and found after, as ADR 5198's is.
- **One process type for both starts**: the transport's supervision holds a `Worker` that is the
  standard library's child or `pdf-sandbox`'s layered process, and its pipes are
  `std::io::PipeReader` and `PipeWriter` either way, so nothing above the start knows which.
- Moved: `pdf-script-worker`'s client (`Profile::Script`) and `pdf-media-worker`'s
  (`Profile::Media`). `quorra-transform`'s route names `Profile::Interpreter` too, but its route is
  Unix's: off Unix its worker answers `Unsupported` and the suite parses in its own process, so it
  has no Windows worker to confine yet. Not moved, because round 2637 holds their files:
  `viewer-confined`'s `pdf-view-worker` start and `viewer-host`'s archiving runner, each one line,
  named in `doc/todo/35`.

## Probes

`tests/confinement_windows.rs` asks each profile's layers, started by `lockdown::run_under`, the
decoder's pairs — a file, the loopback network, a device context, a privilege, a commit past *that
profile's* ceiling — and a third probe the layers must allow: a commit of half the ceiling, so that
the ceiling is the profile's own and not a smaller one. Each worker crate's own test reads its
greeting: every layer and its profile's ceiling (script), no shortfall note (media), and
the script worker's growth past its 96 MiB ends it with the allocator's sentence.

## Consequences

A worker beside a folder nobody granted starts without its container and says so, as the decoder's
does. The start's cost per worker is measured by `examples/worker_start.rs` with a profile and a
program named. On the two-core notebook, release, two readings of 40 warm starts each, warm median
confined against unconfined: the decoder 13.27 and 13.08 ms against 10.86 and 10.84; the script
worker 13.32 and 13.06 against 11.04 and 10.60; the media worker 12.56 and 12.56 against 10.31 and
10.39; `pdf-view-worker` under the interpreter's layers 15.84 and 15.85 against 12.99 and 12.88. The
layers cost 2.2 to 2.9 ms a warm start, ADR 5287's figure, and a cold start 5 to 20 ms more, the
container's profile found or made; none of these is on the launch path unless page one plays a
sound or runs a script, and the decoder's is already accepted there (ADR 5287).
