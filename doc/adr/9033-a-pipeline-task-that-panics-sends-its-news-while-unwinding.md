# 9033 — A task of the divided pipeline that panics says so while it unwinds

Session 3104. Status: **accepted, built** (`pdf-model`'s `content/divide/pipeline.rs`: `Unwinding`,
`Event::Panicked`, `PANICKED`; tests `content::divide::pipeline::tests::a_task_that_panics_ends_the_read_and_carries_the_panic`
and `the_fixture_is_read_by_the_pipeline_in_pieces`). Review 2317's C06. Context: ADRs 1888, 1894, 7885.

## The question

The divided read with the inflate pipelined into it runs three kinds of task on rayon's pool — the
producer, each segment's lex, each later piece — and the calling thread waits in `hear` for the event
each owes it (`First`, `Produced`, `Folded`, `Ran`). The sender is a field of `Shared`, which outlives
the scope, so it never disconnects. A task that panicked sent nothing, the calling thread waited for
ever, and rayon carries a task's panic on only once the scope's body has returned. The fuzz profile
unwinds (`panic = unwind`), so there a panic finding became a timeout. The review named the producer
and asked for the lexes' and pieces' spawns to be checked: they had the same shape.

## The decision

- **Every spawned task holds an `Unwinding` guard** for the length of its work. Its `Drop` sends
  `Event::Panicked` where `std::thread::panicking()` says the task is unwinding, and nothing
  otherwise, so a task that returns sends exactly what it did before.
- **`Event::Panicked` ends every wait.** `take_pieces` gives up on it before the first segment as
  after, and `Joining::give`, which waits for the producer's end, counts it as the end; the read is
  given up with `PANICKED`, the scope's body returns, and rayon re-raises the task's panic to the
  caller. The declined reason is never seen: the panic is what reaches the caller.
- **The test hook is test-only and per thread.** `tests::FAULT`, a thread-local read on the calling
  thread when `Shared` is made, names the task to panic, so no other test's read is touched
  (ADR 7885). The tests read a two-mebibyte page through the pipeline in four pieces: once as the
  control (`Reading::Divided`, no pipeline decline), and once each with the producer, the lexes and
  the pieces panicking, each answered as a panic within the thirty-second guard. Before the change
  the producer's case waited the guard out.

## Cost

A guard per task (one `panicking()` read in its drop) and one event variant; three `#[cfg(test)]`
lines at the spawns, which compile to nothing in the product.
