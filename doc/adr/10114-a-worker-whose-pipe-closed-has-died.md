# 10114 — A worker whose pipe closed has died, whenever its status arrives

Status: **accepted**. `CLAUDE.md` principles 1 and 3; ADRs 3943, 4123, 9821; record 3287, which found it.

## Context

A confined worker is asked over a socket. When the worker is killed, the kernel closes its files before its exit status can be read.
`confined_transport::Host` handled the two directions differently. A closed output was waited on (`died`). A closed input was only
sampled: `explain` asked once whether the worker had ended, was told no, and answered `TransportError::Connection`.

`viewer_confined::resume` starts another worker for `WorkerDied` and for nothing else. So a worker killed while its window was idle, whose
death the next message finds, cost the window its document and its unsaved edits, depending on how a few microseconds fell.
`pdf-sandbox` had the same fault and mended it (its `explain`).

## Decision

- **`EPIPE` and `ECONNRESET` on the way in are answered as an end of file on the way out is**: the worker is killed, waited for, and
  reported as `WorkerDied` with its status, the watch's sentence and its last words. A worker that has closed its input can be asked
  nothing more, so nothing is lost by ending one that was still running.
- **The wait is bounded by the kill.** A worker that closes its pipe and stays is answered in the time a dead process takes to be reaped,
  and the lock a canceller needs is not held meanwhile (ADR 3943).
- **Any other error** stays `Connection`, unless the worker is seen to have ended; that death now carries its last words too.
- **The print broker** (`print_windows::confined`) already took a closed pipe for a death, and then waited for as long as the worker
  liked. It ends the worker first now, there and after the worker's last report.

## The other places that read a closed pipe

The script worker's client, the media worker's, `pdf-vfs`'s and the transform worker's all go through `Host`, and each ends its worker on
any transport error, so the fault cost them a less exact sentence and no work. `quorra-sound` waits two seconds for the status where a
reply is missing, and after a failed write says the pipe failed; its caller treats both the same way. `pdf-transform`'s executor waits on
the process and reads no pipe.

## Consequences

`tests/a_closed_input.rs` holds the moment still: its worker closes its input and stays, so the write fails while no status exists,
whatever the scheduler does. Both its tests fail on `Connection` with the old `explain`.
A worker that closes its input early on purpose would now be killed; no worker of this tree does.
