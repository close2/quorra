# 10690 — A Windows worker in a container is given `LOCALAPPDATA` too

Status: accepted, 2026-12-27. Amends ADR 10614. Context: CI run 52155219261, the first on Windows after ADR 10614. Code:
`crates/windows-sandbox/src/windows.rs` (`worker_environment`). Tests: the ones that were red there, every test that starts a worker in a
container on Windows.

## The question

ADR 10614 gave a worker `SystemRoot` and `WINDIR` alone, after reading what the workers read. The system reads one more, before the worker
is there: while `CreateProcess` makes a process in an `AppContainer` it looks for `LOCALAPPDATA` in the block it was given, and without
one it fails with `ERROR_ENVVAR_NOT_FOUND`. So no worker started in a container: no print, and no page, decoder or script worker of
the viewer. In the same run each start without a container succeeded. Microsoft's pages do not say this; Chromium's sandbox keeps the
variable for its `AppContainer` processes and gives that as the reason.

## Decision

**A worker that is to start in a container is given the starter's `LOCALAPPDATA` beside the two; any other worker is not.** Nothing else is
added: `TEMP` and `TMP` were not needed for a start.

## What it costs

The variable names the person's profile folder. The system is reported to put the container's own folder in its place, which is inside
that profile, so the worker can learn the account's name. The container still refuses it the folder. A starter without the variable, as
some services are, starts no contained worker; that was so before ADR 10614 as well.
