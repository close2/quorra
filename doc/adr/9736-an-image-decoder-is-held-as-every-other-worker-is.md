# 9736 — An image decoder is held as every other worker is

Session 3221. Status: **accepted**, built in `crates/pdf-sandbox/src/{lib,last_words,piped,windows_start}.rs` and
`crates/confined-transport/src/supervision.rs`. Context: review 3208's B02, B03 and B19; ADRs 3133, 3943, 4040, 5285.

`confined-transport` listens to its workers' standard error through a pipe, ends a worker before it waits for it, and holds each
request to a clock. The image decoder has a connection of its own in `pdf-sandbox`, and it did none of the three. A decoder a
codestream has taken over could write escapes to the person's terminal, or read what is typed there; stop reading, and hold the
parent in a write no clock ran against; or close its output and run on, and hold the parent in a wait. On Windows the thread that
read its output put every chunk into a channel without a bound.

- **One listener for a worker's words.** `LastWords` moves from `confined-transport` to `pdf-sandbox`, the lower of the two, and
  both ask it. A decoder's standard error is a pipe of its own, escaped on its way out, and its last words go into the refusal.
- **A request is written under the request's allowance.** On Unix the parent's end does not block, and where a write cannot go on
  the parent waits for room under the same clock that then waits for the answer. On Windows a thread owns the pipe and the parent
  waits for it under that clock. A worker that reads nothing is refused as `Stalled`, and dropped.
- **A worker whose output or input ends is killed, then waited for.** This is ADR 3943's remedy at the site that ADR names as not
  done. A worker already on its way out keeps the status it is exiting with. A write that found the worker's input closed sampled
  the status instead, so a worker that died while it was written to was now and then reported as a broken pipe and no more.
- **No send raises `SIGPIPE`.** The standard library's socket write asks for the error in the signal's place, and the `sendmsg` that
  carries a frame's region, or `confined-transport`'s document, did not. A Rust `main` ignores the signal and a C one does not, so a
  decoder that closed its input ended a window built on the C interface. Darwin has no such flag, and its hosts keep that case.
- **What waits to be read is bounded.** On Windows the reading thread holds four chunks and then waits, so an unread output fills
  the pipe and holds the worker, as it does where the parent reads the pipe itself.

Bytes a worker sends before it is asked are not refused as such. The channel holds them to four chunks, and they are read as the
answer to the next request, which its header and its size are then held to. A worker that has been taken over can answer falsely
after the question as easily as before it, so a check for early bytes would refuse no more than the reader does.
