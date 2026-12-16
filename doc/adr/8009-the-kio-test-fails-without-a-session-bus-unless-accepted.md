# 8009 — The KIO test fails without a session bus, unless a variable accepts it

Session 2975. Status: **accepted**. Finding 2488-X04 (the KDirNotify site). Context: ADR 0004 (no test passes by
skipping), review 2395's F08.

## Decision

`the_kio_worker` dropped its KDirNotify assertions when `dbus-run-session` was absent and still passed. Once the
plugin has built, KIO is on the machine and its packages bring the bus, so the absence is now a failure naming
the package (Debian's `dbus-daemon`). A machine where it is known and accepted sets `PDFVIEWER_KIO_WITHOUT_BUS`,
and the run prints "not judged: KDirNotify's announcements"; the absence is said either way.

The whole-toolchain skip (no `cmake`, no KF6) is unchanged: it is the file's own argued shape for a machine
without KDE, which `doc/todo/02` §2 must stay green on.

## Left of X04

The finding's other four sites — `viewer-confined/tests/confined.rs` (absent pdf.js corpus), `viewer-ui`'s
`launch_path` under `PDFVIEWER_LAUNCH_XFA_READ`, `viewer-host`'s `every_warning_is_told` source walk,
`pdf-vfs/tests/a_replace.rs` — are other crates' and stay with 2311-T06's family, to be taken by the same
construction (an absent prerequisite fails unless a named variable accepts it).
