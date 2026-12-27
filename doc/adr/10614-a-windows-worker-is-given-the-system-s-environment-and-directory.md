# 10614 — A Windows worker is given the system's environment and directory, not its starter's

> **Amended by ADR 10690**: a worker that starts in a container is given `LOCALAPPDATA` too, without which the system starts none.

Status: accepted, 2026-12-27. Amends ADR 5285. Context: review 3414. Code: `crates/windows-sandbox/src/windows.rs` (`worker_environment`).

## The question

A worker started by `CreateProcess` takes its starter's variables and working directory unless it is given others. The variables hold
whatever the person's session put there, a token or a password among them, and the directory may be the document's or a share's.

## Decision

**Every worker started through `windows-sandbox` is given `SystemRoot` and `WINDIR` alone, and the system directory to stand in.** It
binds every worker and not the print's only, because the reason is the same for each: none reads a variable or a relative path of its
starter's. That was checked by reading each worker's sources. `HOME` and the arena variable are read off Windows, and Windows' font
folder is named in full.

## What it costs

A variable set to trace a worker does not reach it on Windows. One that a worker comes to need has to be added here by name.
