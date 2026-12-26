# 10427 — The confined worker is counted as a second program running its loop

Status: accepted. Session 3377.

Code: `serve_unconfined` (`crates/viewer-confined/src/worker.rs`), `crates/viewer-confined/examples/confined_count.rs`, `Measured::executed`
(`crates/viewer-ui/tests/confined_path.rs`).

## Context

The other two gates count instructions with callgrind in the program itself. The confined worker cannot be run that way. Callgrind executes the
program inside its own process, so it opens files, maps memory and keeps descriptors where the confinement permits none: the worker ends
before its greeting. `--trace-children` meets the same end.

Three ways were open. A switch that has the shipped worker skip its confinement would put a door in the program principle 3 is about. A
recorded exchange played back to the loop has to be recorded again whenever the wire moves, and until then counts frames no host sends.
`perf stat` counts the shipped worker as it is, but its number holds the C library, the kernel's effect on it and every thread together,
and cannot be kept to the program's own code as the other gates' numbers are.

## Decision

**`serve` is split into its confinement and its loop, and `examples/confined_count.rs` runs the loop alone.** `serve_unconfined` settles
what the worker settles before its confinement (images decoded here, no font files, faces asked of the host), then answers frames with
the same function `serve` does. A live host starts it in the worker's place and sends it real frames.

**The shipped worker is unchanged and has no way there.** `pdf-view-worker` calls `serve`, which returns an error where the confinement fails.
The counting program is an example, is not installed, and says in its greeting that it is not confined; the gate checks that greeting both ways.

**Host and worker are counted in separate runs**: the host under callgrind against the shipped, confined worker, and the worker under
callgrind with the host outside it. A mark ends a part of the profile before and after each gesture in the host, and after each
answer in the worker.

**Threads are kept apart.** The serving thread's instructions are the gesture's, because the window waits for them. Those of every other
thread, up to the last turn, are one figure, `beside_worker_kinstructions`: a page read ahead and the document's preparation belong to no one gesture.
Callgrind writes theirs only as the program ends, so the counting child asks its worker to end there instead of killing it. No instruction
is counted of the gestures after the last turn, which are judged by what crosses.

## What the count includes and leaves out

- In: decoding the frame, the document, the interpreter, encoding the answer. In the binary's own object, as in `launch-path.toml`.
- Out: applying the confinement, and what the filter adds to each system call. Those are time, not instructions of ours.
- Out: the C library and the loader, as in the other gates.
- **The pool is one thread wide**, as the launch gate's counted first frame has it (ADR 2944). The shipped worker's is as wide as the
  machine (ADR 1554), so work divided among threads is counted once and its division not at all.
- The message budget is unlimited, because the shipped one is a share of an address-space ceiling that valgrind itself would fill.

Memory and everything that crosses are taken from the shipped worker, not from this one.
