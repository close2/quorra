# 8415 — A save is counted when the disk holds it, checked against what the worker read

Session 3026. Status: **accepted**, built in `crates/viewer-core/src/{command.rs,open.rs,open/edits.rs,viewer/editing.rs}`
(`Command::Written`, `Open::handed_at`), `crates/viewer-host/src/saving.rs` (`written`, `synced_directory`,
`saved_update`), `crates/viewer-host/src/native_window.rs`, and the hosts that write a save: `quorra` (`files.rs`,
`dispatch.rs`), `quorra-confined` (`typing.rs`, `worker.rs`), `viewer-gtk`'s confined window (`confined/saving.rs`,
`confined/archiving.rs`), and `viewer-ffi` (`quorra_written`). Answers review 2470's V01, V02 and V03, one
construction: the reader's work counts as saved only once the bytes it was checked against are on disk.

## Context

The core cleared the unsaved mark when it handed the bytes to the host (V01). The host wrote them afterwards and could
fail, and no command could put the mark back, so a reader who closed the window after a failed save lost their edits
without a prompt. `write_new` counted a save after `write_all` and a `flush` that does nothing for a file, with no
`sync_all` (V02). `ENOSPC` or `EDQUOT` met at writeback was lost, which ADR 4377 had already fixed for the command line
only. The confined save checked the worker's update against the path reopened at save time (V03). After an atomic
replace, the path names another file than the worker's descriptor, and every save was refused.

## Decision

- **V01.** `Viewer::write` records `Open::handed_at` and leaves the mark on. `Command::Written { document }` is the
  host's word that the bytes it was last handed are on disk. Only then does `saved_at` move and `Event::Dirty` fire. Every host
  that writes a save sends it on success and nothing on failure: the toolkit windows through `NativeWindow::written`,
  `quorra`, `quorra-confined` and the GTK confined window to their workers over the wire (`kind::WRITTEN`), and a C
  caller through `quorra_written`. `NativeWindow` also writes beside the event's own document, in front or parked,
  not beside whichever is in front.
- **V02.** `write_new` writes through `written`, which calls `sync_all` and takes the file back on any error. The
  directory is then synced on Unix, and a failure there takes the file back too (ADR 4377's second half).
- **V03.** `saved_update` takes the `FileBytes` the broker handed the worker. Both brokers keep that value, and
  replace it on a restart or a password retry.

## Consequences

- A host that never sends `Command::Written` keeps the mark on after every save. That is the safe direction, and it is
  stated on the command and on `quorra_written`.
- One `fsync` of the file and one of its directory per save: a reader's save, not a launch or a turn path.
