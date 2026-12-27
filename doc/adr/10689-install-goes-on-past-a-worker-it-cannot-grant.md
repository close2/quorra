# 10689 — `--install` goes on past a worker it cannot grant, and an archive says how its worker is granted

Status: accepted, 2026-12-27. Amends ADR 10612. Context: review 3433, C07 and C08. Code: `crates/print-windows/src/bin/quorra-print/install.rs`,
`.github/workflows/ci.yml`, step *Package* of `snapshot-window`. Tests: `install.rs`; `tools/conformance/tests/workflow_platforms.rs`,
`each_windows_archive_that_ships_a_worker_says_how_to_grant_it`.

## The question

`--install` stopped at the first worker it could not grant, so one file in use kept the grant from all that came after it, and the
person read about one. The archive of the Windows window ships `pdf-sandbox-worker.exe` and no `quorra-print`, so it had no way to
grant it, and did not say that one is needed.

## Decision

1. **`--install` tries every worker of the list and says of each what became of it.** One that is granted already is left as it is.
   When any could not be granted the status is 7, after all the lines.
2. **The window's archive gives the one command in its README**: `icacls` with read and execute for `ALL APPLICATION PACKAGES`, by its
   number, `S-1-15-2-1`, because the name is translated on a Windows of another language.
3. **A test holds every Windows archive that ships a worker to one of the two ways.**

Shipping `quorra-print` in the window's archive was the other way. It is a program with a worker of its own that the window never
starts, for one command that Windows already has.

## What it costs

The command is typed by hand, once after each unpacking.
