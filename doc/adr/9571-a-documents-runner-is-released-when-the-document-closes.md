# 9571 — A document's script runner is released when the document closes

Session 3180. Status: **accepted**, built in `crates/viewer-confined/src/relay.rs` (`Relay`'s `Drop`,
`release_the_closed`), `window_runners.rs` and `protocol/script_calls.rs` (`Call::Release`, `Answered::Released`). The
greeting is `PDFVCF30`. Answers review 3170's C21; completes ADR 5397, whose runners are numbered by document.

## Context

`MAX_RUNNERS` is the documents one worker runs scripts for *at once*, and the window freed a runner only on
`Command::Scripts`. A session that followed links through scripted documents was refused at the sixty-fifth, and held
sixty-four script workers until then.

## Decision

A relay that asked for a run notes its number when it is dropped. After each command and before its answer, while the
window is still reading, the worker names the numbers to let go, and the window drops those runners.

- **Not sent from the drop itself**: a document's last handle may go on a thread that outlives the exchange, and a call
  is written only to a window that is reading for one.
- A relay that ran nothing has no runner and says nothing, so a document without scripts costs no message.
- A number the window does not hold is released in silence: the worker may only shrink what the window keeps.
